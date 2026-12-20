//! Image loading (PNG, JPEG, WebP, GIF first frame, BMP, SVG), EXIF metadata,
//! folder scanning, pixel rotation and atomic "save rotated".
use image::{
    DynamicImage, ImageFormat, RgbaImage,
    imageops::{self, FilterType},
};
use std::{
    fmt, fs,
    io::{self, Cursor},
    path::{Path, PathBuf},
};

pub const MAX_FILE_BYTES: u64 = 100 * 1024 * 1024;
pub const MAX_IMAGE_SIDE: u32 = 16_384;
const SVG_MIN_LONG_EDGE: f32 = 1024.0;
const SVG_MAX_LONG_EDGE: f32 = 2048.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ImageFormatKind {
    Png,
    Jpeg,
    WebP,
    Gif,
    Bmp,
    Svg,
}

impl ImageFormatKind {
    pub fn from_path(path: &Path) -> Option<Self> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        match ext.as_str() {
            "png" => Some(Self::Png),
            "jpg" | "jpeg" => Some(Self::Jpeg),
            "webp" => Some(Self::WebP),
            "gif" => Some(Self::Gif),
            "bmp" => Some(Self::Bmp),
            "svg" => Some(Self::Svg),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Jpeg => "JPEG",
            Self::WebP => "WebP",
            Self::Gif => "GIF",
            Self::Bmp => "BMP",
            Self::Svg => "SVG",
        }
    }

    pub fn can_save_rotated(self) -> bool {
        matches!(self, Self::Png | Self::Jpeg | Self::WebP | Self::Bmp)
    }

    fn to_image_format(self) -> Option<ImageFormat> {
        match self {
            Self::Png => Some(ImageFormat::Png),
            Self::Jpeg => Some(ImageFormat::Jpeg),
            Self::WebP => Some(ImageFormat::WebP),
            Self::Gif => Some(ImageFormat::Gif),
            Self::Bmp => Some(ImageFormat::Bmp),
            Self::Svg => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Rotation {
    #[default]
    Deg0,
    Deg90,
    Deg180,
    Deg270,
}

impl Rotation {
    pub fn cw(self) -> Self {
        match self {
            Self::Deg0 => Self::Deg90,
            Self::Deg90 => Self::Deg180,
            Self::Deg180 => Self::Deg270,
            Self::Deg270 => Self::Deg0,
        }
    }

    pub fn ccw(self) -> Self {
        match self {
            Self::Deg0 => Self::Deg270,
            Self::Deg90 => Self::Deg0,
            Self::Deg180 => Self::Deg90,
            Self::Deg270 => Self::Deg180,
        }
    }

    pub fn flip_180(self) -> Self {
        self.cw().cw()
    }

    pub fn degrees(self) -> u16 {
        match self {
            Self::Deg0 => 0,
            Self::Deg90 => 90,
            Self::Deg180 => 180,
            Self::Deg270 => 270,
        }
    }
}

/// Rotate unmultiplied RGBA pixels clockwise by `rot`.
pub fn rotate_rgba(rgba: &[u8], width: u32, height: u32, rot: Rotation) -> (Vec<u8>, u32, u32) {
    if rot == Rotation::Deg0 || width == 0 || height == 0 {
        return (rgba.to_vec(), width, height);
    }
    let w = width as usize;
    let h = height as usize;
    let (nw, nh) = match rot {
        Rotation::Deg90 | Rotation::Deg270 => (h, w),
        Rotation::Deg0 | Rotation::Deg180 => (w, h),
    };
    let mut out = vec![0u8; nw * nh * 4];
    for y in 0..h {
        for x in 0..w {
            let (dx, dy) = match rot {
                Rotation::Deg0 => (x, y),
                Rotation::Deg90 => (h - 1 - y, x),
                Rotation::Deg180 => (w - 1 - x, h - 1 - y),
                Rotation::Deg270 => (y, w - 1 - x),
            };
            let src = (y * w + x) * 4;
            let dst = (dy * nw + dx) * 4;
            out[dst..dst + 4].copy_from_slice(&rgba[src..src + 4]);
        }
    }
    (out, nw as u32, nh as u32)
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ExifInfo {
    pub date_taken: Option<String>,
    pub camera: Option<String>,
    pub orientation: u16,
}

fn clean_exif_text(raw: String) -> Option<String> {
    let trimmed = raw.trim().trim_matches('"').trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

/// Combine EXIF Make and Model without duplicating Make when Model already starts with it.
pub fn format_camera(make: Option<&str>, model: Option<&str>) -> Option<String> {
    let make = make.map(str::trim).filter(|s| !s.is_empty());
    let model = model.map(str::trim).filter(|s| !s.is_empty());
    match (make, model) {
        (Some(mk), Some(md)) => {
            if md
                .to_ascii_lowercase()
                .starts_with(&mk.to_ascii_lowercase())
            {
                Some(md.to_owned())
            } else {
                Some(format!("{mk} {md}"))
            }
        }
        (Some(mk), None) => Some(mk.to_owned()),
        (None, Some(md)) => Some(md.to_owned()),
        (None, None) => None,
    }
}

/// Read EXIF date, camera and orientation from raw image bytes.
/// Never fails image loading when EXIF is missing or malformed.
pub fn read_exif(bytes: &[u8]) -> ExifInfo {
    let Ok(exif) = exif::Reader::new().read_from_container(&mut Cursor::new(bytes)) else {
        return ExifInfo {
            orientation: 1,
            ..ExifInfo::default()
        };
    };
    let get_str = |tag| {
        exif.get_field(tag, exif::In::PRIMARY)
            .and_then(|f| clean_exif_text(f.display_value().to_string()))
    };
    let date_taken = get_str(exif::Tag::DateTimeOriginal).or_else(|| get_str(exif::Tag::DateTime));
    let make = get_str(exif::Tag::Make);
    let model = get_str(exif::Tag::Model);
    let camera = format_camera(make.as_deref(), model.as_deref());
    let orientation = exif
        .get_field(exif::Tag::Orientation, exif::In::PRIMARY)
        .and_then(|f| f.value.get_uint(0))
        .filter(|v| (1..=8).contains(v))
        .map_or(1, |v| v as u16);
    ExifInfo {
        date_taken,
        camera,
        orientation,
    }
}

fn apply_orientation(img: DynamicImage, orientation: u16) -> DynamicImage {
    match orientation {
        2 => img.fliph(),
        3 => img.rotate180(),
        4 => img.flipv(),
        5 => img.rotate90().fliph(),
        6 => img.rotate90(),
        7 => img.rotate270().fliph(),
        8 => img.rotate270(),
        _ => img,
    }
}

#[derive(Clone, Debug)]
pub struct LoadedImage {
    pub path: PathBuf,
    pub format: ImageFormatKind,
    pub width: u32,
    pub height: u32,
    pub file_size: u64,
    /// Unmultiplied RGBA8 pixels.
    pub rgba: Vec<u8>,
    pub exif: ExifInfo,
}

#[derive(Debug)]
pub enum LoadError {
    Io(io::Error),
    TooLarge,
    UnsupportedFormat,
    Decode(String),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => write!(f, "{err}"),
            Self::TooLarge => write!(f, "Image exceeds size limits"),
            Self::UnsupportedFormat => write!(f, "Unsupported image format"),
            Self::Decode(msg) => write!(f, "{msg}"),
        }
    }
}

impl From<io::Error> for LoadError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

#[derive(Debug)]
pub enum SaveError {
    NotRotated,
    UnsupportedFormat,
    Load(LoadError),
    Encode(String),
    Io(io::Error),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotRotated => write!(f, "Image is not rotated"),
            Self::UnsupportedFormat => {
                write!(f, "Saving rotated images is not supported for this format")
            }
            Self::Load(err) => write!(f, "{err}"),
            Self::Encode(msg) => write!(f, "{msg}"),
            Self::Io(err) => write!(f, "{err}"),
        }
    }
}

impl From<io::Error> for SaveError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<LoadError> for SaveError {
    fn from(value: LoadError) -> Self {
        Self::Load(value)
    }
}

fn premultiplied_to_unmultiplied(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    for px in data.as_chunks::<4>().0 {
        let a = px[3];
        if a == 0 || a == 255 {
            out.extend_from_slice(px);
        } else {
            let af = a as f32 / 255.0;
            out.push(((px[0] as f32 / af).round().min(255.0)) as u8);
            out.push(((px[1] as f32 / af).round().min(255.0)) as u8);
            out.push(((px[2] as f32 / af).round().min(255.0)) as u8);
            out.push(a);
        }
    }
    out
}

fn rasterize_svg(
    bytes: &[u8],
    target_long_edge: Option<f32>,
) -> Result<(u32, u32, Vec<u8>), LoadError> {
    let opts = resvg::usvg::Options::default();
    let tree =
        resvg::usvg::Tree::from_data(bytes, &opts).map_err(|e| LoadError::Decode(e.to_string()))?;
    let size = tree.size();
    let raw_w = size.width().max(1.0);
    let raw_h = size.height().max(1.0);
    let long_edge = raw_w.max(raw_h);
    let desired = match target_long_edge {
        Some(edge) => edge,
        None => long_edge.clamp(SVG_MIN_LONG_EDGE, SVG_MAX_LONG_EDGE),
    };
    let scale = desired / long_edge;
    let w = (raw_w * scale).round().clamp(1.0, MAX_IMAGE_SIDE as f32) as u32;
    let h = (raw_h * scale).round().clamp(1.0, MAX_IMAGE_SIDE as f32) as u32;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h)
        .ok_or_else(|| LoadError::Decode("Failed to allocate SVG pixmap".into()))?;
    let transform = resvg::tiny_skia::Transform::from_scale(w as f32 / raw_w, h as f32 / raw_h);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Ok((w, h, premultiplied_to_unmultiplied(pixmap.data())))
}

fn detect_format(path: &Path, bytes: &[u8]) -> Option<ImageFormatKind> {
    if let Some(ext_fmt) = ImageFormatKind::from_path(path) {
        return Some(ext_fmt);
    }
    match image::guess_format(bytes).ok()? {
        ImageFormat::Png => Some(ImageFormatKind::Png),
        ImageFormat::Jpeg => Some(ImageFormatKind::Jpeg),
        ImageFormat::WebP => Some(ImageFormatKind::WebP),
        ImageFormat::Gif => Some(ImageFormatKind::Gif),
        ImageFormat::Bmp => Some(ImageFormatKind::Bmp),
        _ => None,
    }
}

pub fn load_image(path: &Path) -> Result<LoadedImage, LoadError> {
    let meta = fs::metadata(path)?;
    if meta.len() > MAX_FILE_BYTES {
        return Err(LoadError::TooLarge);
    }
    let bytes = fs::read(path)?;
    let format = detect_format(path, &bytes).ok_or(LoadError::UnsupportedFormat)?;
    if format == ImageFormatKind::Svg {
        let (width, height, rgba) = rasterize_svg(&bytes, None)?;
        return Ok(LoadedImage {
            path: path.to_path_buf(),
            format,
            width,
            height,
            file_size: meta.len(),
            rgba,
            exif: ExifInfo {
                orientation: 1,
                ..ExifInfo::default()
            },
        });
    }
    let exif = read_exif(&bytes);
    let img = image::load_from_memory(&bytes).map_err(|e| LoadError::Decode(e.to_string()))?;
    let img = apply_orientation(img, exif.orientation);
    let rgba_img = img.to_rgba8();
    let (width, height) = rgba_img.dimensions();
    if width > MAX_IMAGE_SIDE || height > MAX_IMAGE_SIDE {
        return Err(LoadError::TooLarge);
    }
    Ok(LoadedImage {
        path: path.to_path_buf(),
        format,
        width,
        height,
        file_size: meta.len(),
        rgba: rgba_img.into_raw(),
        exif,
    })
}

/// Fast thumbnail loader for the Meridian sidebar.
pub fn load_thumbnail(path: &Path, max_edge: u32) -> Option<(u32, u32, Vec<u8>)> {
    let meta = fs::metadata(path).ok()?;
    if meta.len() > MAX_FILE_BYTES {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    let format = detect_format(path, &bytes)?;
    if format == ImageFormatKind::Svg {
        return rasterize_svg(&bytes, Some(max_edge as f32)).ok();
    }
    let exif = read_exif(&bytes);
    let img = image::load_from_memory(&bytes).ok()?;
    let img = apply_orientation(img, exif.orientation);
    let (w, h) = (img.width(), img.height());
    let (tw, th) = if w.max(h) > max_edge {
        let scale = max_edge as f32 / w.max(h) as f32;
        (
            (w as f32 * scale).round().max(1.0) as u32,
            (h as f32 * scale).round().max(1.0) as u32,
        )
    } else {
        (w, h)
    };
    let thumb = if (tw, th) == (w, h) {
        img.to_rgba8()
    } else {
        imageops::resize(&img.to_rgba8(), tw, th, FilterType::Triangle)
    };
    let (rw, rh) = thumb.dimensions();
    Some((rw, rh, thumb.into_raw()))
}

/// Scan the parent folder of `path` for supported images, sorted case-insensitively.
pub fn scan_folder(path: &Path) -> (Vec<PathBuf>, usize) {
    let Some(parent) = path.parent() else {
        return (vec![path.to_path_buf()], 0);
    };
    let dir = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    let active_is_hidden = path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with('.'));
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            if !p.is_file() {
                return false;
            }
            if !active_is_hidden
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with('.'))
            {
                return false;
            }
            ImageFormatKind::from_path(p).is_some()
        })
        .collect();
    entries.sort_by(|a, b| {
        let na = a.file_name().unwrap_or_default().to_string_lossy();
        let nb = b.file_name().unwrap_or_default().to_string_lossy();
        na.to_lowercase()
            .cmp(&nb.to_lowercase())
            .then_with(|| na.cmp(&nb))
    });
    let canonical_target = fs::canonicalize(path).ok();
    let idx = entries
        .iter()
        .position(|p| {
            p == path
                || (canonical_target.is_some() && fs::canonicalize(p).ok() == canonical_target)
        })
        .unwrap_or(0);
    if entries.is_empty() {
        (vec![path.to_path_buf()], 0)
    } else {
        (entries, idx)
    }
}

/// Atomically save a rotated copy over `path`.
pub fn save_rotated(path: &Path, rot: Rotation) -> Result<(), SaveError> {
    if rot == Rotation::Deg0 {
        return Err(SaveError::NotRotated);
    }
    let loaded = load_image(path)?;
    if !loaded.format.can_save_rotated() {
        return Err(SaveError::UnsupportedFormat);
    }
    let out_fmt = loaded
        .format
        .to_image_format()
        .ok_or(SaveError::UnsupportedFormat)?;
    let (rot_rgba, rw, rh) = rotate_rgba(&loaded.rgba, loaded.width, loaded.height, rot);
    let img = RgbaImage::from_raw(rw, rh, rot_rgba)
        .ok_or_else(|| SaveError::Encode("Invalid image buffer".into()))?;
    let dyn_img = match loaded.format {
        ImageFormatKind::Jpeg | ImageFormatKind::Bmp => {
            DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(img).to_rgb8())
        }
        _ => DynamicImage::ImageRgba8(img),
    };
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("image");
    let tmp_path = parent.join(format!(".riceview-tmp-{}-{name}", std::process::id()));
    let mut file = fs::File::create(&tmp_path)?;
    if let Err(err) = dyn_img.write_to(&mut file, out_fmt) {
        drop(file);
        let _ = fs::remove_file(&tmp_path);
        return Err(SaveError::Encode(err.to_string()));
    }
    drop(file);
    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(SaveError::Io(err));
    }
    Ok(())
}

/// Human-readable file size (e.g. "420 B", "12.4 KB" / "12,4 KB", "2.10 MB" / "2,10 MB").
pub fn format_file_size(bytes: u64, german: bool) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    let fmt = if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / KB)
    } else {
        format!("{:.2} MB", bytes as f64 / MB)
    };
    if german { fmt.replace('.', ",") } else { fmt }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "riceview-test-{tag}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sample_rgb(w: u32, h: u32) -> DynamicImage {
        let mut img = image::RgbImage::new(w, h);
        for (x, y, px) in img.enumerate_pixels_mut() {
            *px = image::Rgb([
                ((x * 255) / w.max(1)) as u8,
                ((y * 255) / h.max(1)) as u8,
                128,
            ]);
        }
        DynamicImage::ImageRgb8(img)
    }

    #[test]
    fn loads_all_supported_formats() {
        let dir = temp_dir("formats");
        let img = sample_rgb(32, 20);
        for (name, fmt, expected) in [
            ("a.png", ImageFormat::Png, ImageFormatKind::Png),
            ("b.jpg", ImageFormat::Jpeg, ImageFormatKind::Jpeg),
            ("c.webp", ImageFormat::WebP, ImageFormatKind::WebP),
            ("d.gif", ImageFormat::Gif, ImageFormatKind::Gif),
            ("e.bmp", ImageFormat::Bmp, ImageFormatKind::Bmp),
        ] {
            let path = dir.join(name);
            img.save_with_format(&path, fmt).unwrap();
            let loaded = load_image(&path).unwrap();
            assert_eq!(loaded.format, expected);
            assert_eq!((loaded.width, loaded.height), (32, 20));
        }

        let svg_path = dir.join("f.svg");
        fs::write(
            &svg_path,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><rect width="100" height="50" fill="blue"/></svg>"#,
        )
        .unwrap();
        let svg = load_image(&svg_path).unwrap();
        assert_eq!(svg.format, ImageFormatKind::Svg);
        assert_eq!((svg.width, svg.height), (1024, 512));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_corrupt_image() {
        let dir = temp_dir("corrupt");
        let path = dir.join("broken.png");
        fs::write(&path, b"not a real png").unwrap();
        assert!(matches!(load_image(&path), Err(LoadError::Decode(_))));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rotates_rgba_corners_and_dimensions() {
        // 2x3 image: pixels labeled by R channel 1..=6.
        let rgba: Vec<u8> = vec![
            1, 0, 0, 255, 2, 0, 0, 255, // row 0
            3, 0, 0, 255, 4, 0, 0, 255, // row 1
            5, 0, 0, 255, 6, 0, 0, 255, // row 2
        ];
        let (r90, w90, h90) = rotate_rgba(&rgba, 2, 3, Rotation::Deg90);
        assert_eq!((w90, h90), (3, 2));
        // Top-left after 90° CW is old bottom-left (5).
        assert_eq!(r90[0], 5);

        let (r180, w180, h180) = rotate_rgba(&rgba, 2, 3, Rotation::Deg180);
        assert_eq!((w180, h180), (2, 3));
        assert_eq!(r180[0], 6);

        let (r270, w270, h270) = rotate_rgba(&rgba, 2, 3, Rotation::Deg270);
        assert_eq!((w270, h270), (3, 2));
        assert_eq!(r270[0], 2);
    }

    #[test]
    fn scan_folder_sorts_and_filters() {
        let dir = temp_dir("scan");
        fs::write(dir.join("notes.txt"), "skip").unwrap();
        fs::write(dir.join(".hidden.png"), "skip").unwrap();
        let b = dir.join("B.png");
        let a = dir.join("a.jpg");
        let c = dir.join("c.svg");
        fs::write(&b, "").unwrap();
        fs::write(&a, "").unwrap();
        fs::write(&c, "").unwrap();
        let (list, idx) = scan_folder(&b);
        assert_eq!(list, vec![a, b, c]);
        assert_eq!(idx, 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_rotated_updates_png_and_rejects_svg_and_deg0() {
        let dir = temp_dir("saverot");
        let png = dir.join("rect.png");
        sample_rgb(30, 10)
            .save_with_format(&png, ImageFormat::Png)
            .unwrap();
        assert!(matches!(
            save_rotated(&png, Rotation::Deg0),
            Err(SaveError::NotRotated)
        ));
        save_rotated(&png, Rotation::Deg90).unwrap();
        let reloaded = load_image(&png).unwrap();
        assert_eq!((reloaded.width, reloaded.height), (10, 30));

        let svg = dir.join("vec.svg");
        fs::write(
            &svg,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20"></svg>"#,
        )
        .unwrap();
        assert!(matches!(
            save_rotated(&svg, Rotation::Deg90),
            Err(SaveError::UnsupportedFormat)
        ));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn camera_formatting_deduplicates_make() {
        assert_eq!(
            format_camera(Some("Canon"), Some("Canon EOS R8")).as_deref(),
            Some("Canon EOS R8")
        );
        assert_eq!(
            format_camera(Some("RiceCam"), Some("Model 1")).as_deref(),
            Some("RiceCam Model 1")
        );
        assert_eq!(format_camera(None, None), None);
    }

    #[test]
    fn file_size_formatting_respects_locale() {
        assert_eq!(format_file_size(420, false), "420 B");
        assert_eq!(format_file_size(81_305, false), "79.4 KB");
        assert_eq!(format_file_size(81_305, true), "79,4 KB");
        assert_eq!(format_file_size(1_310_720, true), "1,25 MB");
    }
}
