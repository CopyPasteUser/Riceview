//! The egui front end: three skins with genuinely distinct chrome.
//!
//! * Windows 10: Photos-style dark/flat top bar with flat icons and floating edge arrows.
//! * Luna: Windows Picture and Fax Viewer style with a centered bottom bar of round buttons.
//! * Meridian (Mac): Preview-style unified title/toolbar and collapsible thumbnail sidebar.
use crate::{
    config::{
        self, Appearance, Language, MAX_RECENT, SLIDESHOW_MAX_SECS, SLIDESHOW_MIN_SECS, Settings,
        Theme,
    },
    i18n::{Lang, shortcut_label, tr},
    image_io::{self, ImageFormatKind, LoadedImage, Rotation},
    phantom::{self, Tone},
    skin::{self, Palette, rgb},
    system_scheme,
    viewer::{Slideshow, ViewState, ZOOM_STEP, ZoomMode},
};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Key, Margin, Modifiers, Pos2, Rect,
    RichText, Sense, Stroke, StrokeKind, Vec2, WidgetInfo, WidgetType,
};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};

const THUMB_MAX_EDGE: u32 = 128;
const THUMB_CACHE_LIMIT: usize = 64;
const THUMBS_PER_FRAME: usize = 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Icon {
    Prev,
    Next,
    ZoomIn,
    ZoomOut,
    Fit,
    Actual,
    RotateLeft,
    RotateRight,
    Rotate180,
    Fullscreen,
    Play,
    Stop,
    Info,
    Sidebar,
    Open,
    Save,
    More,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ButtonShape {
    Flat,
    Round,
    Pill,
}

enum Dialog {
    Open(FileDialog),
    About,
    Shortcuts,
    Message { title: &'static str, text: String },
}

struct FileDialog {
    dir: PathBuf,
    dir_text: String,
    entries: Vec<(String, bool)>,
    error: Option<String>,
}

impl FileDialog {
    fn new(dir: PathBuf) -> Self {
        let mut d = Self {
            dir_text: String::new(),
            dir,
            entries: Vec::new(),
            error: None,
        };
        d.refresh();
        d
    }

    fn refresh(&mut self) {
        self.dir_text = self.dir.display().to_string();
        match list_image_dir(&self.dir) {
            Ok(entries) => {
                self.entries = entries;
                self.error = None;
            }
            Err(err) => {
                self.entries.clear();
                self.error = Some(err.to_string());
            }
        }
    }

    fn enter(&mut self, dir: PathBuf) {
        self.dir = dir;
        self.refresh();
    }
}

fn list_image_dir(dir: &Path) -> std::io::Result<Vec<(String, bool)>> {
    let mut entries: Vec<(String, bool)> = fs::read_dir(dir)?
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                return None;
            }
            let path = e.path();
            let is_dir = path.is_dir();
            (is_dir || ImageFormatKind::from_path(&path).is_some()).then_some((name, is_dir))
        })
        .collect();
    entries.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
    });
    Ok(entries)
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum Action {
    OpenDialog,
    OpenPath(PathBuf),
    Prev,
    Next,
    First,
    Last,
    ZoomIn,
    ZoomOut,
    Fit,
    Actual,
    RotateLeft,
    RotateRight,
    Rotate180,
    SaveRotated,
    ToggleSlideshow,
    ToggleFullscreen,
    ToggleInfo,
    ToggleSidebar,
    SetTheme(Theme),
    SetAppearance(Appearance),
    SetLanguage(Language),
    SetSlideshowSecs(u32),
    ShowShortcuts,
    ShowAbout,
    Quit,
}

pub struct RiceviewApp {
    pub settings: Settings,
    pub lang: Lang,
    pub skin: Theme,
    pub dark: bool,
    system_dark: Option<bool>,
    initial_scheme_rx: Option<mpsc::Receiver<Option<bool>>>,
    _scheme_watcher: system_scheme::Watcher,
    active_theme: Option<crate::active_theme::ActiveTheme>,
    theme_watcher: Option<crate::active_theme::Watcher>,

    image: Option<LoadedImage>,
    texture: Option<egui::TextureHandle>,
    tex_key: Option<(PathBuf, Rotation)>,

    folder: Vec<PathBuf>,
    folder_idx: usize,
    thumbs: HashMap<PathBuf, Option<egui::TextureHandle>>,

    view: ViewState,
    slideshow: Slideshow,
    fullscreen: bool,
    dialog: Option<Dialog>,
    toast: Option<(String, Instant)>,
    last_title: String,
    was_focused: bool,
    actions: Vec<Action>,
    last_canvas_size: Vec2,
    icon_tex: Option<egui::TextureHandle>,
    bench_started: Option<Instant>,
}

/// The 128 px app icon, for the window/taskbar and the About box.
pub fn app_icon() -> Option<egui::IconData> {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/icons/riceview-128.png")).ok()
}

impl RiceviewApp {
    pub fn new(ctx: &egui::Context, settings: Settings, file: Option<PathBuf>) -> Self {
        let lang = Lang::resolve(settings.language);
        let skin = settings.theme.resolve(config::detect_rice());
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        skin::load_fonts_async(ctx.clone(), skin);
        let system_dark = config::env_prefers_dark(|k| std::env::var(k).ok());
        let (scheme_tx, initial_scheme_rx) = mpsc::channel();
        let scheme_ctx = ctx.clone();
        std::thread::spawn(move || {
            let detected = system_scheme::current();
            let _ = scheme_tx.send(detected);
            scheme_ctx.request_repaint();
        });
        let dark = Self::compute_dark(skin, settings.appearance, system_dark, ctx);
        skin::apply_visuals(ctx, skin, dark);
        let slideshow = Slideshow::new(settings.slideshow_secs);
        let mut app = Self {
            settings,
            lang,
            skin,
            dark,
            system_dark,
            initial_scheme_rx: Some(initial_scheme_rx),
            _scheme_watcher: system_scheme::Watcher::start(ctx.clone()),
            active_theme: crate::active_theme::load(),
            theme_watcher: crate::active_theme::Watcher::start(ctx.clone()),
            image: None,
            texture: None,
            tex_key: None,
            folder: Vec::new(),
            folder_idx: 0,
            thumbs: HashMap::new(),
            view: ViewState::default(),
            slideshow,
            fullscreen: false,
            dialog: None,
            toast: None,
            last_title: String::new(),
            was_focused: true,
            actions: Vec::new(),
            last_canvas_size: Vec2::new(800.0, 600.0),
            icon_tex: None,
            bench_started: None,
        };
        if let Some(path) = file {
            app.open_path(ctx, path, true);
        }
        app
    }

    pub fn enable_first_frame_bench(&mut self, started_at: Instant) {
        self.bench_started = Some(started_at);
    }

    fn compute_dark(
        skin: Theme,
        appearance: Appearance,
        system_dark: Option<bool>,
        ctx: &egui::Context,
    ) -> bool {
        if !skin::supports_dark(skin) {
            return false;
        }
        config::resolve_dark(appearance, system_dark, || {
            ctx.system_theme().is_some_and(|t| t == egui::Theme::Dark)
        })
    }

    fn t(&self, key: &'static str) -> &'static str {
        tr(self.lang, key)
    }

    /// Section title; the Phantom skin sets headings in uppercase.
    fn heading(&self, key: &'static str) -> String {
        let text = self.t(key);
        if self.skin == Theme::Phantom {
            text.to_uppercase()
        } else {
            text.to_owned()
        }
    }

    fn sc(&self, shortcut: &str) -> String {
        shortcut_label(shortcut, self.lang == Lang::De)
    }

    fn save_settings(&self) {
        let _ = self.settings.save();
    }

    fn show_toast(&mut self, msg: String) {
        self.toast = Some((msg, Instant::now() + Duration::from_secs(3)));
    }

    fn open_path(&mut self, ctx: &egui::Context, path: PathBuf, rescan: bool) {
        match image_io::load_image(&path) {
            Ok(loaded) => {
                if rescan {
                    let (entries, idx) = image_io::scan_folder(&loaded.path);
                    self.folder = entries;
                    self.folder_idx = idx;
                    self.thumbs.clear();
                } else if let Some(pos) = self.folder.iter().position(|p| p == &loaded.path) {
                    self.folder_idx = pos;
                }
                let s = loaded.path.display().to_string();
                self.settings.recent.retain(|r| r != &s);
                self.settings.recent.insert(0, s);
                self.settings.recent.truncate(MAX_RECENT);
                self.save_settings();

                self.image = Some(loaded);
                self.texture = None;
                self.tex_key = None;
                self.view.reset();
                self.upload_texture_if_needed(ctx);
            }
            Err(err) => {
                self.dialog = Some(Dialog::Message {
                    title: "Could not open image",
                    text: format!("{}\n{err}", path.display()),
                });
            }
        }
    }

    fn upload_texture_if_needed(&mut self, ctx: &egui::Context) {
        let Some(img) = &self.image else {
            return;
        };
        let key = (img.path.clone(), self.view.rotation);
        if self.tex_key.as_ref() == Some(&key) && self.texture.is_some() {
            return;
        }
        let (rgba, w, h) =
            image_io::rotate_rgba(&img.rgba, img.width, img.height, self.view.rotation);
        let color = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
        self.texture = Some(ctx.load_texture("active-image", color, egui::TextureOptions::LINEAR));
        self.tex_key = Some(key);
    }

    fn rotated_dims(&self) -> (f32, f32) {
        match &self.image {
            Some(img) => match self.view.rotation {
                Rotation::Deg90 | Rotation::Deg270 => (img.height as f32, img.width as f32),
                Rotation::Deg0 | Rotation::Deg180 => (img.width as f32, img.height as f32),
            },
            None => (0.0, 0.0),
        }
    }

    fn can_nav(&self) -> bool {
        self.folder.len() > 1
    }

    fn save_rotated_state(&self) -> (bool, Option<&'static str>) {
        let Some(img) = &self.image else {
            return (false, Some("No image open"));
        };
        if !img.format.can_save_rotated() {
            return (
                false,
                Some("Saving rotated images is not supported for SVG or GIF."),
            );
        }
        if self.view.rotation == Rotation::Deg0 {
            return (false, Some("Rotate the image first to save it."));
        }
        (true, None)
    }

    fn update_title(&mut self, ctx: &egui::Context) {
        let title = match &self.image {
            Some(img) => {
                let name = img
                    .path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("RiceView");
                format!("{name} — RiceView")
            }
            None => "RiceView".to_owned(),
        };
        if title != self.last_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
    }

    fn apply_theme_and_dark(&mut self, ctx: &egui::Context) {
        self.dark = Self::compute_dark(self.skin, self.settings.appearance, self.system_dark, ctx);
        skin::load_fonts_async(ctx.clone(), self.skin);
        let custom = (self.settings.theme == Theme::System)
            .then_some(self.active_theme.as_ref())
            .flatten();
        skin::apply_visuals_with_palette(
            ctx,
            self.skin,
            skin::palette_with_override(self.skin, self.dark, custom),
        );
    }

    /// Re-detect the active rice (cheap file reads) when the skin follows the
    /// system. Visuals are re-applied only if the resolved skin changed.
    fn refresh_skin(&mut self, ctx: &egui::Context) {
        if self.settings.theme != Theme::System {
            return;
        }
        let next_active = crate::active_theme::load();
        let next = self.settings.theme.resolve(config::detect_rice());
        if next != self.skin || next_active != self.active_theme {
            self.active_theme = next_active;
            self.skin = next;
            self.apply_theme_and_dark(ctx);
            ctx.request_repaint();
        }
    }

    fn poll_system_scheme(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.initial_scheme_rx {
            match rx.try_recv() {
                Ok(detected) => {
                    self.initial_scheme_rx = None;
                    if let Some(dark) = detected {
                        self.system_dark = Some(dark);
                        let next = Self::compute_dark(
                            self.skin,
                            self.settings.appearance,
                            self.system_dark,
                            ctx,
                        );
                        if next != self.dark {
                            self.dark = next;
                            skin::apply_visuals(ctx, self.skin, self.dark);
                        }
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => self.initial_scheme_rx = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if self.theme_watcher.as_ref().is_some_and(|w| w.take_changed()) {
            self.refresh_skin(ctx);
        }
        if let Some(dark) = self._scheme_watcher.take_change() {
            self.refresh_skin(ctx);
            self.system_dark = Some(dark);
            let next =
                Self::compute_dark(self.skin, self.settings.appearance, self.system_dark, ctx);
            if next != self.dark {
                self.dark = next;
                skin::apply_visuals(ctx, self.skin, self.dark);
            }
        }
    }

    fn handle_actions(&mut self, ctx: &egui::Context) {
        let actions = std::mem::take(&mut self.actions);
        for action in actions {
            match action {
                Action::OpenDialog => {
                    let start_dir = self
                        .image
                        .as_ref()
                        .and_then(|i| i.path.parent().map(Path::to_path_buf))
                        .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
                        .unwrap_or_else(|| PathBuf::from("."));
                    self.dialog = Some(Dialog::Open(FileDialog::new(start_dir)));
                }
                Action::OpenPath(path) => {
                    let same_folder = self
                        .image
                        .as_ref()
                        .and_then(|i| i.path.parent())
                        .is_some_and(|p| Some(p) == path.parent());
                    self.open_path(ctx, path, !same_folder);
                }
                Action::Prev => {
                    if self.folder.len() > 1 {
                        self.folder_idx = if self.folder_idx == 0 {
                            self.folder.len() - 1
                        } else {
                            self.folder_idx - 1
                        };
                        let path = self.folder[self.folder_idx].clone();
                        self.open_path(ctx, path, false);
                    }
                }
                Action::Next => {
                    if self.folder.len() > 1 {
                        self.folder_idx = (self.folder_idx + 1) % self.folder.len();
                        let path = self.folder[self.folder_idx].clone();
                        self.open_path(ctx, path, false);
                    }
                }
                Action::First => {
                    if !self.folder.is_empty() {
                        self.folder_idx = 0;
                        let path = self.folder[0].clone();
                        self.open_path(ctx, path, false);
                    }
                }
                Action::Last => {
                    if !self.folder.is_empty() {
                        self.folder_idx = self.folder.len() - 1;
                        let path = self.folder[self.folder_idx].clone();
                        self.open_path(ctx, path, false);
                    }
                }
                Action::ZoomIn => {
                    let (iw, ih) = self.rotated_dims();
                    self.view.zoom_by(
                        ZOOM_STEP,
                        iw,
                        ih,
                        self.last_canvas_size.x,
                        self.last_canvas_size.y,
                        [0.0, 0.0],
                    );
                }
                Action::ZoomOut => {
                    let (iw, ih) = self.rotated_dims();
                    self.view.zoom_by(
                        1.0 / ZOOM_STEP,
                        iw,
                        ih,
                        self.last_canvas_size.x,
                        self.last_canvas_size.y,
                        [0.0, 0.0],
                    );
                }
                Action::Fit => self.view.set_fit(),
                Action::Actual => self.view.set_actual_size(),
                Action::RotateLeft => {
                    if self.image.is_some() {
                        self.view.rotation = self.view.rotation.ccw();
                        self.upload_texture_if_needed(ctx);
                    }
                }
                Action::RotateRight => {
                    if self.image.is_some() {
                        self.view.rotation = self.view.rotation.cw();
                        self.upload_texture_if_needed(ctx);
                    }
                }
                Action::Rotate180 => {
                    if self.image.is_some() {
                        self.view.rotation = self.view.rotation.flip_180();
                        self.upload_texture_if_needed(ctx);
                    }
                }
                Action::SaveRotated => {
                    if let Some(img) = &self.image {
                        let path = img.path.clone();
                        let rot = self.view.rotation;
                        match image_io::save_rotated(&path, rot) {
                            Ok(()) => {
                                self.thumbs.remove(&path);
                                self.open_path(ctx, path, false);
                                self.show_toast(self.t("Saved rotated image.").to_owned());
                            }
                            Err(err) => {
                                self.dialog = Some(Dialog::Message {
                                    title: "Could not save image",
                                    text: format!("{err}"),
                                });
                            }
                        }
                    }
                }
                Action::ToggleSlideshow => {
                    if self.can_nav() {
                        self.slideshow.toggle(Instant::now());
                    }
                }
                Action::ToggleFullscreen => {
                    self.fullscreen = !self.fullscreen;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
                }
                Action::ToggleInfo => {
                    self.settings.show_info = !self.settings.show_info;
                    self.save_settings();
                }
                Action::ToggleSidebar => {
                    self.settings.show_sidebar = !self.settings.show_sidebar;
                    self.save_settings();
                }
                Action::SetTheme(theme) => {
                    self.settings.theme = theme;
                    self.skin = theme.resolve(config::detect_rice());
                    self.apply_theme_and_dark(ctx);
                    self.save_settings();
                }
                Action::SetAppearance(appearance) => {
                    self.settings.appearance = appearance;
                    self.apply_theme_and_dark(ctx);
                    self.save_settings();
                }
                Action::SetLanguage(language) => {
                    self.settings.language = language;
                    self.lang = Lang::resolve(language);
                    self.save_settings();
                }
                Action::SetSlideshowSecs(secs) => {
                    let clamped = secs.clamp(SLIDESHOW_MIN_SECS, SLIDESHOW_MAX_SECS);
                    self.settings.slideshow_secs = clamped;
                    self.slideshow.set_interval(clamped);
                    self.save_settings();
                }
                Action::ShowShortcuts => self.dialog = Some(Dialog::Shortcuts),
                Action::ShowAbout => self.dialog = Some(Dialog::About),
                Action::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            }
        }
    }

    fn handle_keyboard(&mut self, ctx: &egui::Context) {
        if self.dialog.is_some() {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.dialog = None;
            }
            return;
        }
        let mut out = Vec::new();
        ctx.input_mut(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.command;
            let shift = i.modifiers.shift;
            if i.consume_key(Modifiers::NONE, Key::Escape) {
                if self.fullscreen {
                    out.push(Action::ToggleFullscreen);
                } else if self.slideshow.active {
                    out.push(Action::ToggleSlideshow);
                }
            }
            if i.consume_key(Modifiers::CTRL, Key::Q) {
                out.push(Action::Quit);
            }
            if i.consume_key(Modifiers::CTRL, Key::O) {
                out.push(Action::OpenDialog);
            }
            if i.consume_key(Modifiers::CTRL, Key::S) {
                out.push(Action::SaveRotated);
            }
            if i.consume_key(Modifiers::CTRL, Key::B) {
                out.push(Action::ToggleSidebar);
            }
            if i.consume_key(Modifiers::CTRL, Key::I)
                || (!ctrl && i.consume_key(Modifiers::NONE, Key::I))
            {
                out.push(Action::ToggleInfo);
            }
            if i.consume_key(Modifiers::NONE, Key::F1) {
                out.push(Action::ShowShortcuts);
            }
            if i.consume_key(Modifiers::NONE, Key::F11)
                || (!ctrl && i.consume_key(Modifiers::NONE, Key::F))
            {
                out.push(Action::ToggleFullscreen);
            }
            if i.consume_key(Modifiers::NONE, Key::F5) || i.consume_key(Modifiers::NONE, Key::Space)
            {
                out.push(Action::ToggleSlideshow);
            }
            if i.consume_key(Modifiers::NONE, Key::ArrowLeft)
                || i.consume_key(Modifiers::NONE, Key::PageUp)
            {
                out.push(Action::Prev);
            }
            if i.consume_key(Modifiers::NONE, Key::ArrowRight)
                || i.consume_key(Modifiers::NONE, Key::PageDown)
            {
                out.push(Action::Next);
            }
            if i.consume_key(Modifiers::NONE, Key::Home) {
                out.push(Action::First);
            }
            if i.consume_key(Modifiers::NONE, Key::End) {
                out.push(Action::Last);
            }
            if i.consume_key(Modifiers::CTRL, Key::Plus)
                || i.consume_key(Modifiers::CTRL, Key::Equals)
                || (!ctrl
                    && (i.consume_key(Modifiers::NONE, Key::Plus)
                        || i.consume_key(Modifiers::NONE, Key::Equals)))
            {
                out.push(Action::ZoomIn);
            }
            if i.consume_key(Modifiers::CTRL, Key::Minus)
                || (!ctrl && i.consume_key(Modifiers::NONE, Key::Minus))
            {
                out.push(Action::ZoomOut);
            }
            if i.consume_key(Modifiers::CTRL, Key::Num0)
                || (!ctrl && i.consume_key(Modifiers::NONE, Key::Num0))
            {
                out.push(Action::Fit);
            }
            if i.consume_key(Modifiers::CTRL, Key::Num1)
                || (!ctrl && i.consume_key(Modifiers::NONE, Key::Num1))
            {
                out.push(Action::Actual);
            }
            if i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::U) {
                out.push(Action::Rotate180);
            } else if i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::R)
                || (!ctrl && !shift && i.consume_key(Modifiers::NONE, Key::L))
            {
                out.push(Action::RotateLeft);
            } else if i.consume_key(Modifiers::CTRL, Key::R)
                || (!ctrl && !shift && i.consume_key(Modifiers::NONE, Key::R))
            {
                out.push(Action::RotateRight);
            }
        });
        self.actions.extend(out);
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if let Some(path) = dropped.into_iter().next() {
            self.actions.push(Action::OpenPath(path));
        }
    }

    fn settings_menu_contents(&mut self, ui: &mut egui::Ui) {
        ui.menu_button(self.t("Skin"), |ui| {
            for theme in Theme::OFFERED {
                let selected = self.settings.theme == theme;
                if ui
                    .selectable_label(selected, self.t(theme.label()))
                    .clicked()
                {
                    self.actions.push(Action::SetTheme(theme));
                    ui.close();
                }
            }
        });
        ui.menu_button(self.t("Appearance"), |ui| {
            let luna = !skin::supports_dark(self.skin);
            for (app, key) in [
                (Appearance::Auto, "Automatic (follow desktop)"),
                (Appearance::Light, "Light"),
                (Appearance::Dark, "Dark"),
            ] {
                let disabled = luna && app == Appearance::Dark;
                let resp = ui.add_enabled(
                    !disabled,
                    egui::Button::selectable(self.settings.appearance == app, self.t(key)),
                );
                if disabled {
                    resp.on_disabled_hover_text(
                        self.t("The Luna skin has no dark variant, like Windows XP."),
                    );
                } else if resp.clicked() {
                    self.actions.push(Action::SetAppearance(app));
                    ui.close();
                }
            }
        });
        ui.menu_button(self.t("Language"), |ui| {
            for (lang, key) in [
                (Language::Auto, "Automatic"),
                (Language::English, "English"),
                (Language::German, "German"),
            ] {
                if ui
                    .selectable_label(self.settings.language == lang, self.t(key))
                    .clicked()
                {
                    self.actions.push(Action::SetLanguage(lang));
                    ui.close();
                }
            }
        });
        ui.menu_button(self.t("Slideshow interval"), |ui| {
            for secs in [2u32, 3, 5, 10, 15, 30] {
                let label = format!("{secs} {}", self.t("seconds"));
                if ui
                    .selectable_label(self.settings.slideshow_secs == secs, label)
                    .clicked()
                {
                    self.actions.push(Action::SetSlideshowSecs(secs));
                    ui.close();
                }
            }
        });
        ui.separator();
        if ui
            .button(format!(
                "{}   {}",
                self.t("Keyboard shortcuts"),
                self.sc("F1")
            ))
            .clicked()
        {
            self.actions.push(Action::ShowShortcuts);
            ui.close();
        }
        if ui.button(self.t("About RiceView")).clicked() {
            self.actions.push(Action::ShowAbout);
            ui.close();
        }
        ui.separator();
        if ui
            .button(format!("{}   {}", self.t("Quit"), self.sc("Ctrl+Q")))
            .clicked()
        {
            self.actions.push(Action::Quit);
            ui.close();
        }
    }

    fn show_win10_top_bar(&mut self, ctx: &egui::Context, p: Palette) {
        let bar_bg = if p.dark { p.menu_bar } else { rgb(0xF3F3F3) };
        let fg = p.text;
        let subtle = p.subtle;
        let (save_ok, save_why) = self.save_rotated_state();
        let can_nav = self.can_nav();
        let has_img = self.image.is_some();
        let zoom_pct = self.current_zoom_pct();
        let title_text = self.short_filename();
        let pos_text = self.folder_position_text();

        egui::TopBottomPanel::top("win10-bar")
            .exact_height(42.0)
            .frame(
                egui::Frame::NONE
                    .fill(bar_bg)
                    .inner_margin(Margin::symmetric(10, 4))
                    .stroke(skin::edge(p)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    // Left: file title + folder index
                    ui.label(RichText::new(title_text).color(fg).strong());
                    if !pos_text.is_empty() {
                        ui.label(RichText::new(pos_text).color(subtle).small());
                    }

                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let menu_resp = icon_menu_button(
                            ui,
                            Icon::More,
                            ButtonShape::Flat,
                            p,
                            self.t("More"),
                            |ui| self.settings_menu_contents(ui),
                        );
                        let _ = menu_resp;

                        let save_tip = match save_why {
                            Some(reason) => self.t(reason).to_owned(),
                            None => format!("{} ({})", self.t("Save rotated"), self.sc("Ctrl+S")),
                        };
                        if icon_btn(
                            ui,
                            Icon::Save,
                            ButtonShape::Flat,
                            p,
                            save_ok,
                            false,
                            self.t("Save rotated"),
                            &save_tip,
                        )
                        .clicked()
                        {
                            self.actions.push(Action::SaveRotated);
                        }
                        if icon_btn(
                            ui,
                            Icon::Open,
                            ButtonShape::Flat,
                            p,
                            true,
                            false,
                            self.t("Open"),
                            &format!("{} ({})", self.t("Open"), self.sc("Ctrl+O")),
                        )
                        .clicked()
                        {
                            self.actions.push(Action::OpenDialog);
                        }
                        if icon_btn(
                            ui,
                            Icon::Info,
                            ButtonShape::Flat,
                            p,
                            true,
                            self.settings.show_info,
                            self.t("Info"),
                            &format!("{} ({})", self.t("Info"), self.sc("I")),
                        )
                        .clicked()
                        {
                            self.actions.push(Action::ToggleInfo);
                        }
                        ui.separator();
                        if icon_btn(
                            ui,
                            Icon::Fullscreen,
                            ButtonShape::Flat,
                            p,
                            true,
                            self.fullscreen,
                            self.t("Fullscreen"),
                            &format!("{} ({})", self.t("Fullscreen"), self.sc("F11")),
                        )
                        .clicked()
                        {
                            self.actions.push(Action::ToggleFullscreen);
                        }
                        let ss_icon = if self.slideshow.active {
                            Icon::Stop
                        } else {
                            Icon::Play
                        };
                        let ss_label = if self.slideshow.active {
                            self.t("Stop slideshow")
                        } else {
                            self.t("Start slideshow")
                        };
                        if icon_btn(
                            ui,
                            ss_icon,
                            ButtonShape::Flat,
                            p,
                            can_nav,
                            self.slideshow.active,
                            ss_label,
                            if can_nav {
                                ss_label
                            } else {
                                self.t("Only one image in folder")
                            },
                        )
                        .clicked()
                        {
                            self.actions.push(Action::ToggleSlideshow);
                        }
                        ui.separator();
                        if icon_btn(
                            ui,
                            Icon::Rotate180,
                            ButtonShape::Flat,
                            p,
                            has_img,
                            false,
                            self.t("Rotate 180°"),
                            &format!("{} ({})", self.t("Rotate 180°"), self.sc("Ctrl+Shift+U")),
                        )
                        .clicked()
                        {
                            self.actions.push(Action::Rotate180);
                        }
                        if icon_btn(
                            ui,
                            Icon::RotateRight,
                            ButtonShape::Flat,
                            p,
                            has_img,
                            false,
                            self.t("Rotate right"),
                            &format!("{} ({})", self.t("Rotate right"), self.sc("R")),
                        )
                        .clicked()
                        {
                            self.actions.push(Action::RotateRight);
                        }
                        if icon_btn(
                            ui,
                            Icon::RotateLeft,
                            ButtonShape::Flat,
                            p,
                            has_img,
                            false,
                            self.t("Rotate left"),
                            &format!("{} ({})", self.t("Rotate left"), self.sc("L")),
                        )
                        .clicked()
                        {
                            self.actions.push(Action::RotateLeft);
                        }
                        ui.separator();
                        if icon_btn(
                            ui,
                            Icon::Actual,
                            ButtonShape::Flat,
                            p,
                            has_img,
                            matches!(self.view.zoom, ZoomMode::Manual(s) if (s - 1.0).abs() < 0.01),
                            self.t("Actual size (100%)"),
                            &format!("{} ({})", self.t("Actual size (100%)"), self.sc("1")),
                        )
                        .clicked()
                        {
                            self.actions.push(Action::Actual);
                        }
                        if icon_btn(
                            ui,
                            Icon::Fit,
                            ButtonShape::Flat,
                            p,
                            has_img,
                            self.view.zoom == ZoomMode::Fit,
                            self.t("Fit to window"),
                            &format!("{} ({})", self.t("Fit to window"), self.sc("0")),
                        )
                        .clicked()
                        {
                            self.actions.push(Action::Fit);
                        }
                        if icon_btn(
                            ui,
                            Icon::ZoomIn,
                            ButtonShape::Flat,
                            p,
                            has_img,
                            false,
                            self.t("Zoom in"),
                            &format!("{} ({})", self.t("Zoom in"), self.sc("+")),
                        )
                        .clicked()
                        {
                            self.actions.push(Action::ZoomIn);
                        }
                        if has_img {
                            ui.label(
                                RichText::new(format!("{zoom_pct}%"))
                                    .color(subtle)
                                    .monospace()
                                    .small(),
                            );
                        }
                        if icon_btn(
                            ui,
                            Icon::ZoomOut,
                            ButtonShape::Flat,
                            p,
                            has_img,
                            false,
                            self.t("Zoom out"),
                            &format!("{} ({})", self.t("Zoom out"), self.sc("-")),
                        )
                        .clicked()
                        {
                            self.actions.push(Action::ZoomOut);
                        }
                    });
                });
            });
    }

    fn show_luna_chrome(&mut self, ctx: &egui::Context, p: Palette) {
        let (save_ok, save_why) = self.save_rotated_state();
        let can_nav = self.can_nav();
        let has_img = self.image.is_some();

        // Classic XP beige menu bar
        egui::TopBottomPanel::top("luna-menu")
            .exact_height(24.0)
            .frame(
                egui::Frame::NONE
                    .fill(p.menu_bar)
                    .inner_margin(Margin::symmetric(4, 1))
                    .stroke(skin::edge(p)),
            )
            .show(ctx, |ui| {
                ui.style_mut().visuals.widgets.inactive.fg_stroke.color = p.text;
                let bar_mod = skin::menu_bar_style(self.skin, self.dark);
                let pop_mod = skin::menu_popup_style(self.skin, self.dark);
                egui::MenuBar::new().ui(ui, |ui| {
                    bar_mod.apply(ui.style_mut());
                    ui.menu_button(self.t("File"), |ui| {
                        pop_mod.apply(ui.style_mut());
                        if ui
                            .button(format!("{}   {}", self.t("Open..."), self.sc("Ctrl+O")))
                            .clicked()
                        {
                            self.actions.push(Action::OpenDialog);
                            ui.close();
                        }
                        let resp = ui.add_enabled(
                            save_ok,
                            egui::Button::new(format!(
                                "{}   {}",
                                self.t("Save rotated..."),
                                self.sc("Ctrl+S")
                            )),
                        );
                        if let Some(reason) = save_why {
                            resp.on_disabled_hover_text(self.t(reason));
                        } else if resp.clicked() {
                            self.actions.push(Action::SaveRotated);
                            ui.close();
                        }
                        ui.separator();
                        if ui
                            .button(format!("{}   {}", self.t("Quit"), self.sc("Ctrl+Q")))
                            .clicked()
                        {
                            self.actions.push(Action::Quit);
                            ui.close();
                        }
                    });
                    ui.menu_button(self.t("View"), |ui| {
                        pop_mod.apply(ui.style_mut());
                        if ui
                            .button(format!("{}   {}", self.t("Zoom in"), self.sc("+")))
                            .clicked()
                        {
                            self.actions.push(Action::ZoomIn);
                            ui.close();
                        }
                        if ui
                            .button(format!("{}   {}", self.t("Zoom out"), self.sc("-")))
                            .clicked()
                        {
                            self.actions.push(Action::ZoomOut);
                            ui.close();
                        }
                        if ui
                            .button(format!("{}   {}", self.t("Fit to window"), self.sc("0")))
                            .clicked()
                        {
                            self.actions.push(Action::Fit);
                            ui.close();
                        }
                        if ui
                            .button(format!(
                                "{}   {}",
                                self.t("Actual size (100%)"),
                                self.sc("1")
                            ))
                            .clicked()
                        {
                            self.actions.push(Action::Actual);
                            ui.close();
                        }
                        ui.separator();
                        if ui
                            .button(format!("{}   {}", self.t("Fullscreen"), self.sc("F11")))
                            .clicked()
                        {
                            self.actions.push(Action::ToggleFullscreen);
                            ui.close();
                        }
                        if ui
                            .button(format!("{}   {}", self.t("Info"), self.sc("I")))
                            .clicked()
                        {
                            self.actions.push(Action::ToggleInfo);
                            ui.close();
                        }
                        ui.separator();
                        self.settings_menu_contents(ui);
                    });
                    ui.menu_button(self.t("Image"), |ui| {
                        pop_mod.apply(ui.style_mut());
                        if ui
                            .button(format!("{}   {}", self.t("Rotate right"), self.sc("R")))
                            .clicked()
                        {
                            self.actions.push(Action::RotateRight);
                            ui.close();
                        }
                        if ui
                            .button(format!("{}   {}", self.t("Rotate left"), self.sc("L")))
                            .clicked()
                        {
                            self.actions.push(Action::RotateLeft);
                            ui.close();
                        }
                        if ui
                            .button(format!(
                                "{}   {}",
                                self.t("Rotate 180°"),
                                self.sc("Ctrl+Shift+U")
                            ))
                            .clicked()
                        {
                            self.actions.push(Action::Rotate180);
                            ui.close();
                        }
                        ui.separator();
                        if ui
                            .add_enabled(
                                can_nav,
                                egui::Button::new(format!(
                                    "{}   {}",
                                    self.t("Slideshow"),
                                    self.sc("F5")
                                )),
                            )
                            .clicked()
                        {
                            self.actions.push(Action::ToggleSlideshow);
                            ui.close();
                        }
                    });
                    ui.menu_button(self.t("Help"), |ui| {
                        pop_mod.apply(ui.style_mut());
                        if ui
                            .button(format!(
                                "{}   {}",
                                self.t("Keyboard shortcuts"),
                                self.sc("F1")
                            ))
                            .clicked()
                        {
                            self.actions.push(Action::ShowShortcuts);
                            ui.close();
                        }
                        if ui.button(self.t("About RiceView")).clicked() {
                            self.actions.push(Action::ShowAbout);
                            ui.close();
                        }
                    });
                });
            });

        // XP beige status bar
        egui::TopBottomPanel::bottom("luna-status")
            .exact_height(22.0)
            .frame(
                egui::Frame::NONE
                    .fill(p.status_bg)
                    .inner_margin(Margin::symmetric(8, 2))
                    .stroke(skin::edge(p)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(RichText::new(self.short_filename()).color(p.text).small());
                    let pos = self.folder_position_text();
                    if !pos.is_empty() {
                        ui.separator();
                        ui.label(RichText::new(pos).color(p.subtle).small());
                    }
                    if let Some(img) = &self.image {
                        ui.separator();
                        ui.label(
                            RichText::new(format!("{} × {} px", img.width, img.height))
                                .color(p.subtle)
                                .small(),
                        );
                        ui.separator();
                        ui.label(
                            RichText::new(format!("{}%", self.current_zoom_pct()))
                                .color(p.subtle)
                                .small(),
                        );
                    }
                });
            });

        // Signature centered bottom toolbar of round XP buttons
        egui::TopBottomPanel::bottom("luna-toolbar")
            .exact_height(46.0)
            .frame(
                egui::Frame::NONE
                    .fill(p.chrome)
                    .inner_margin(Margin::symmetric(8, 6)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let count = 12.0;
                    let approx_w = count * 34.0 + 40.0;
                    let pad = ((ui.available_width() - approx_w) * 0.5).max(0.0);
                    ui.add_space(pad);
                    ui.spacing_mut().item_spacing.x = 6.0;

                    if icon_btn(
                        ui,
                        Icon::Prev,
                        ButtonShape::Round,
                        p,
                        can_nav,
                        false,
                        self.t("Previous image"),
                        self.t("Previous image"),
                    )
                    .clicked()
                    {
                        self.actions.push(Action::Prev);
                    }
                    if icon_btn(
                        ui,
                        Icon::Next,
                        ButtonShape::Round,
                        p,
                        can_nav,
                        false,
                        self.t("Next image"),
                        self.t("Next image"),
                    )
                    .clicked()
                    {
                        self.actions.push(Action::Next);
                    }
                    ui.separator();
                    if icon_btn(
                        ui,
                        Icon::Fit,
                        ButtonShape::Round,
                        p,
                        has_img,
                        self.view.zoom == ZoomMode::Fit,
                        self.t("Fit to window"),
                        self.t("Fit to window"),
                    )
                    .clicked()
                    {
                        self.actions.push(Action::Fit);
                    }
                    if icon_btn(
                        ui,
                        Icon::Actual,
                        ButtonShape::Round,
                        p,
                        has_img,
                        matches!(self.view.zoom, ZoomMode::Manual(s) if (s - 1.0).abs() < 0.01),
                        self.t("Actual size (100%)"),
                        self.t("Actual size (100%)"),
                    )
                    .clicked()
                    {
                        self.actions.push(Action::Actual);
                    }
                    let ss_icon = if self.slideshow.active {
                        Icon::Stop
                    } else {
                        Icon::Play
                    };
                    if icon_btn(
                        ui,
                        ss_icon,
                        ButtonShape::Round,
                        p,
                        can_nav,
                        self.slideshow.active,
                        self.t("Slideshow"),
                        if can_nav {
                            self.t("Slideshow")
                        } else {
                            self.t("Only one image in folder")
                        },
                    )
                    .clicked()
                    {
                        self.actions.push(Action::ToggleSlideshow);
                    }
                    ui.separator();
                    if icon_btn(
                        ui,
                        Icon::ZoomIn,
                        ButtonShape::Round,
                        p,
                        has_img,
                        false,
                        self.t("Zoom in"),
                        self.t("Zoom in"),
                    )
                    .clicked()
                    {
                        self.actions.push(Action::ZoomIn);
                    }
                    if icon_btn(
                        ui,
                        Icon::ZoomOut,
                        ButtonShape::Round,
                        p,
                        has_img,
                        false,
                        self.t("Zoom out"),
                        self.t("Zoom out"),
                    )
                    .clicked()
                    {
                        self.actions.push(Action::ZoomOut);
                    }
                    ui.separator();
                    if icon_btn(
                        ui,
                        Icon::RotateRight,
                        ButtonShape::Round,
                        p,
                        has_img,
                        false,
                        self.t("Rotate right"),
                        self.t("Rotate right"),
                    )
                    .clicked()
                    {
                        self.actions.push(Action::RotateRight);
                    }
                    if icon_btn(
                        ui,
                        Icon::RotateLeft,
                        ButtonShape::Round,
                        p,
                        has_img,
                        false,
                        self.t("Rotate left"),
                        self.t("Rotate left"),
                    )
                    .clicked()
                    {
                        self.actions.push(Action::RotateLeft);
                    }
                    ui.separator();
                    let save_tip = match save_why {
                        Some(r) => self.t(r),
                        None => self.t("Save rotated"),
                    };
                    if icon_btn(
                        ui,
                        Icon::Save,
                        ButtonShape::Round,
                        p,
                        save_ok,
                        false,
                        self.t("Save rotated"),
                        save_tip,
                    )
                    .clicked()
                    {
                        self.actions.push(Action::SaveRotated);
                    }
                    if icon_btn(
                        ui,
                        Icon::Info,
                        ButtonShape::Round,
                        p,
                        true,
                        self.settings.show_info,
                        self.t("Info"),
                        self.t("Info"),
                    )
                    .clicked()
                    {
                        self.actions.push(Action::ToggleInfo);
                    }
                    if icon_btn(
                        ui,
                        Icon::Open,
                        ButtonShape::Round,
                        p,
                        true,
                        false,
                        self.t("Open"),
                        self.t("Open"),
                    )
                    .clicked()
                    {
                        self.actions.push(Action::OpenDialog);
                    }
                });
            });
    }

    fn show_meridian_top_bar(&mut self, ctx: &egui::Context, p: Palette) {
        let (save_ok, save_why) = self.save_rotated_state();
        let can_nav = self.can_nav();
        let has_img = self.image.is_some();
        let title_text = self.short_filename();
        let subtitle = match &self.image {
            Some(img) => {
                let pos = self.folder_position_text();
                if pos.is_empty() {
                    format!(
                        "{} × {}  •  {}%",
                        img.width,
                        img.height,
                        self.current_zoom_pct()
                    )
                } else {
                    format!(
                        "{} × {}  •  {}%  •  {pos}",
                        img.width,
                        img.height,
                        self.current_zoom_pct()
                    )
                }
            }
            None => String::new(),
        };

        egui::TopBottomPanel::top("meridian-bar")
            .exact_height(46.0)
            .frame(
                egui::Frame::NONE
                    .fill(p.menu_bar)
                    .inner_margin(Margin::symmetric(12, 6))
                    .stroke(skin::edge(p)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if icon_btn(
                        ui,
                        Icon::Sidebar,
                        ButtonShape::Pill,
                        p,
                        true,
                        self.settings.show_sidebar,
                        self.t("Toggle thumbnails"),
                        &format!("{} ({})", self.t("Thumbnails"), self.sc("Ctrl+B")),
                    )
                    .clicked()
                    {
                        self.actions.push(Action::ToggleSidebar);
                    }
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(RichText::new(title_text).color(p.text).strong());
                        if !subtitle.is_empty() {
                            ui.label(RichText::new(subtitle).color(p.subtle).small());
                        }
                    });

                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        icon_menu_button(
                            ui,
                            Icon::More,
                            ButtonShape::Pill,
                            p,
                            self.t("More"),
                            |ui| self.settings_menu_contents(ui),
                        );
                        let save_tip = match save_why {
                            Some(r) => self.t(r).to_owned(),
                            None => format!("{} ({})", self.t("Save rotated"), self.sc("Ctrl+S")),
                        };
                        if icon_btn(
                            ui,
                            Icon::Save,
                            ButtonShape::Pill,
                            p,
                            save_ok,
                            false,
                            self.t("Save rotated"),
                            &save_tip,
                        )
                        .clicked()
                        {
                            self.actions.push(Action::SaveRotated);
                        }
                        if icon_btn(
                            ui,
                            Icon::Open,
                            ButtonShape::Pill,
                            p,
                            true,
                            false,
                            self.t("Open"),
                            &format!("{} ({})", self.t("Open"), self.sc("Ctrl+O")),
                        )
                        .clicked()
                        {
                            self.actions.push(Action::OpenDialog);
                        }
                        if icon_btn(
                            ui,
                            Icon::Info,
                            ButtonShape::Pill,
                            p,
                            true,
                            self.settings.show_info,
                            self.t("Info"),
                            &format!("{} ({})", self.t("Info"), self.sc("I")),
                        )
                        .clicked()
                        {
                            self.actions.push(Action::ToggleInfo);
                        }
                        if icon_btn(
                            ui,
                            Icon::Fullscreen,
                            ButtonShape::Pill,
                            p,
                            true,
                            self.fullscreen,
                            self.t("Fullscreen"),
                            &format!("{} ({})", self.t("Fullscreen"), self.sc("F11")),
                        )
                        .clicked()
                        {
                            self.actions.push(Action::ToggleFullscreen);
                        }
                        let ss_icon = if self.slideshow.active {
                            Icon::Stop
                        } else {
                            Icon::Play
                        };
                        if icon_btn(
                            ui,
                            ss_icon,
                            ButtonShape::Pill,
                            p,
                            can_nav,
                            self.slideshow.active,
                            self.t("Slideshow"),
                            if can_nav {
                                self.t("Slideshow")
                            } else {
                                self.t("Only one image in folder")
                            },
                        )
                        .clicked()
                        {
                            self.actions.push(Action::ToggleSlideshow);
                        }
                        if icon_btn(
                            ui,
                            Icon::RotateRight,
                            ButtonShape::Pill,
                            p,
                            has_img,
                            false,
                            self.t("Rotate right"),
                            &format!("{} ({})", self.t("Rotate right"), self.sc("R")),
                        )
                        .clicked()
                        {
                            self.actions.push(Action::RotateRight);
                        }
                        if icon_btn(
                            ui,
                            Icon::RotateLeft,
                            ButtonShape::Pill,
                            p,
                            has_img,
                            false,
                            self.t("Rotate left"),
                            &format!("{} ({})", self.t("Rotate left"), self.sc("L")),
                        )
                        .clicked()
                        {
                            self.actions.push(Action::RotateLeft);
                        }
                        if icon_btn(
                            ui,
                            Icon::Actual,
                            ButtonShape::Pill,
                            p,
                            has_img,
                            matches!(self.view.zoom, ZoomMode::Manual(s) if (s - 1.0).abs() < 0.01),
                            self.t("Actual size (100%)"),
                            &format!("{} ({})", self.t("Actual size (100%)"), self.sc("1")),
                        )
                        .clicked()
                        {
                            self.actions.push(Action::Actual);
                        }
                        if icon_btn(
                            ui,
                            Icon::Fit,
                            ButtonShape::Pill,
                            p,
                            has_img,
                            self.view.zoom == ZoomMode::Fit,
                            self.t("Fit to window"),
                            &format!("{} ({})", self.t("Fit to window"), self.sc("0")),
                        )
                        .clicked()
                        {
                            self.actions.push(Action::Fit);
                        }
                        if icon_btn(
                            ui,
                            Icon::ZoomIn,
                            ButtonShape::Pill,
                            p,
                            has_img,
                            false,
                            self.t("Zoom in"),
                            &format!("{} ({})", self.t("Zoom in"), self.sc("+")),
                        )
                        .clicked()
                        {
                            self.actions.push(Action::ZoomIn);
                        }
                        if icon_btn(
                            ui,
                            Icon::ZoomOut,
                            ButtonShape::Pill,
                            p,
                            has_img,
                            false,
                            self.t("Zoom out"),
                            &format!("{} ({})", self.t("Zoom out"), self.sc("-")),
                        )
                        .clicked()
                        {
                            self.actions.push(Action::ZoomOut);
                        }
                        if icon_btn(
                            ui,
                            Icon::Next,
                            ButtonShape::Pill,
                            p,
                            can_nav,
                            false,
                            self.t("Next image"),
                            self.t("Next image"),
                        )
                        .clicked()
                        {
                            self.actions.push(Action::Next);
                        }
                        if icon_btn(
                            ui,
                            Icon::Prev,
                            ButtonShape::Pill,
                            p,
                            can_nav,
                            false,
                            self.t("Previous image"),
                            self.t("Previous image"),
                        )
                        .clicked()
                        {
                            self.actions.push(Action::Prev);
                        }
                    });
                });
            });
    }

    fn show_meridian_sidebar(&mut self, ctx: &egui::Context, p: Palette) {
        let mut loaded_this_frame = 0usize;
        let folder = self.folder.clone();
        let active_idx = self.folder_idx;

        egui::SidePanel::left("meridian-sidebar")
            .exact_width(156.0)
            .resizable(false)
            .frame(
                egui::Frame::NONE
                    .fill(p.panel_bg)
                    .inner_margin(Margin::symmetric(10, 10))
                    .stroke(skin::edge(p)),
            )
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(self.heading("Thumbnails"))
                        .color(p.subtle)
                        .small()
                        .strong(),
                );
                ui.add_space(6.0);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (idx, path) in folder.iter().enumerate() {
                            if !self.thumbs.contains_key(path)
                                && loaded_this_frame < THUMBS_PER_FRAME
                            {
                                loaded_this_frame += 1;
                                if self.thumbs.len() >= THUMB_CACHE_LIMIT {
                                    self.thumbs.clear();
                                }
                                let tex = image_io::load_thumbnail(path, THUMB_MAX_EDGE).map(
                                    |(w, h, rgba)| {
                                        let img = egui::ColorImage::from_rgba_unmultiplied(
                                            [w as usize, h as usize],
                                            &rgba,
                                        );
                                        ctx.load_texture(
                                            format!("thumb-{}", path.display()),
                                            img,
                                            egui::TextureOptions::LINEAR,
                                        )
                                    },
                                );
                                self.thumbs.insert(path.clone(), tex);
                            }

                            let selected = idx == active_idx;
                            let (card_rect, resp) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 98.0),
                                Sense::click(),
                            );
                            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("image");
                            resp.widget_info(|| {
                                WidgetInfo::labeled(WidgetType::Button, true, name.to_owned())
                            });

                            let thumb_box = Rect::from_min_size(
                                card_rect.min + Vec2::new(6.0, 4.0),
                                Vec2::new(card_rect.width() - 12.0, 72.0),
                            );
                            let painter = ui.painter();
                            let bg = if selected {
                                p.sel_bg.gamma_multiply(0.18)
                            } else if resp.hovered() {
                                p.hover.gamma_multiply(0.12)
                            } else {
                                Color32::TRANSPARENT
                            };
                            painter.rect_filled(card_rect, CornerRadius::same(6), bg);
                            painter.rect_filled(thumb_box, CornerRadius::same(4), p.canvas_bg);

                            if let Some(Some(tex)) = self.thumbs.get(path) {
                                let ts = tex.size_vec2();
                                let fit = (thumb_box.width() / ts.x.max(1.0))
                                    .min(thumb_box.height() / ts.y.max(1.0))
                                    .min(1.0);
                                let draw = ts * fit;
                                let img_rect = Rect::from_center_size(thumb_box.center(), draw);
                                painter.image(
                                    tex.id(),
                                    img_rect,
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            }
                            if selected {
                                painter.rect_stroke(
                                    thumb_box,
                                    CornerRadius::same(4),
                                    Stroke::new(2.0_f32, rgb(0x2D6FE4)),
                                    StrokeKind::Outside,
                                );
                            } else {
                                painter.rect_stroke(
                                    thumb_box,
                                    CornerRadius::same(4),
                                    Stroke::new(1.0_f32, p.border),
                                    StrokeKind::Inside,
                                );
                            }
                            let label = truncate_name(name, 18);
                            painter.text(
                                Pos2::new(card_rect.center().x, card_rect.bottom() - 10.0),
                                Align2::CENTER_CENTER,
                                label,
                                FontId::proportional(11.0),
                                if selected { p.text } else { p.subtle },
                            );

                            if resp.clicked() {
                                self.actions.push(Action::OpenPath(path.clone()));
                            }
                            ui.add_space(6.0);
                        }
                    });
                if loaded_this_frame > 0
                    && folder.iter().any(|path| !self.thumbs.contains_key(path))
                {
                    ctx.request_repaint();
                }
            });
    }

    fn show_info_panel(&self, ctx: &egui::Context, p: Palette) {
        egui::SidePanel::right("info-panel")
            .exact_width(248.0)
            .resizable(false)
            .frame(
                egui::Frame::NONE
                    .fill(p.panel_bg)
                    .inner_margin(Margin::symmetric(14, 12))
                    .stroke(skin::edge(p)),
            )
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(self.heading("Image info"))
                        .color(p.text)
                        .strong(),
                );
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);
                if let Some(img) = &self.image {
                    for (k, v) in self.info_rows(img) {
                        ui.label(RichText::new(k).color(p.subtle).small());
                        ui.label(RichText::new(v).color(p.text));
                        ui.add_space(6.0);
                    }
                } else {
                    ui.label(RichText::new(self.t("No image open")).color(p.subtle));
                }
            });
    }

    fn info_rows(&self, img: &LoadedImage) -> [(&'static str, String); 8] {
        let name = img.path.file_name().and_then(|n| n.to_str()).unwrap_or("—");
        let size = image_io::format_file_size(img.file_size, self.lang == Lang::De);
        [
            (self.t("File name"), name.to_owned()),
            (self.t("Format"), img.format.label().to_owned()),
            (
                self.t("Dimensions"),
                format!("{} × {} px", img.width, img.height),
            ),
            (self.t("File size"), size),
            (self.t("Zoom"), format!("{}%", self.current_zoom_pct())),
            (
                self.t("Rotation"),
                format!("{}°", self.view.rotation.degrees()),
            ),
            (
                self.t("Date taken"),
                img.exif.date_taken.as_deref().unwrap_or("—").to_owned(),
            ),
            (
                self.t("Camera"),
                img.exif.camera.as_deref().unwrap_or("—").to_owned(),
            ),
        ]
    }

    fn show_canvas(&mut self, ctx: &egui::Context, p: Palette) {
        let canvas_bg = if self.fullscreen {
            rgb(0x101010)
        } else {
            p.canvas_bg
        };
        let noir = self.skin == Theme::Phantom && !self.fullscreen;
        let frame = egui::Frame::NONE.fill(canvas_bg).stroke(
            if self.skin == Theme::Luna && !self.fullscreen {
                Stroke::new(1.0_f32, p.border)
            } else {
                Stroke::NONE
            },
        );

        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            let rect = ui.available_rect_before_wrap();
            // Phantom keeps room for the photo's edge and the arrow plates.
            let area = if noir {
                let side = if self.can_nav() { 64.0 } else { 20.0 };
                rect.shrink2(Vec2::new(side, 20.0))
            } else {
                rect
            };
            self.last_canvas_size = area.size();
            let resp = ui.allocate_rect(rect, Sense::click_and_drag());
            if noir {
                phantom::backdrop(ui.painter(), rect, p.dark);
            }

            if self.image.is_some() {
                let (iw, ih) = self.rotated_dims();
                // Mouse wheel zoom
                let scroll_y = ctx.input(|i| i.raw_scroll_delta.y);
                let pinch = ctx.input(|i| i.zoom_delta());
                let pointer_offset = ctx
                    .input(|i| i.pointer.hover_pos())
                    .filter(|pos| rect.contains(*pos))
                    .map(|pos| [pos.x - rect.center().x, pos.y - rect.center().y])
                    .unwrap_or([0.0, 0.0]);
                if scroll_y.abs() > 0.1
                    && rect.contains(
                        ctx.input(|i| i.pointer.hover_pos().unwrap_or(Pos2::new(-1.0, -1.0))),
                    )
                {
                    let factor = if scroll_y > 0.0 {
                        ZOOM_STEP
                    } else {
                        1.0 / ZOOM_STEP
                    };
                    self.view
                        .zoom_by(factor, iw, ih, area.width(), area.height(), pointer_offset);
                } else if (pinch - 1.0).abs() > 0.005 {
                    self.view
                        .zoom_by(pinch, iw, ih, area.width(), area.height(), pointer_offset);
                }
                if resp.dragged() {
                    let d = resp.drag_delta();
                    self.view.pan_by(d.x, d.y);
                }
                if resp.double_clicked() {
                    if self.view.zoom == ZoomMode::Fit {
                        self.view.set_actual_size();
                    } else {
                        self.view.set_fit();
                    }
                }

                let scale = self
                    .view
                    .effective_scale(iw, ih, area.width(), area.height());
                let draw_size = Vec2::new(iw * scale, ih * scale);
                let center = rect.center() + Vec2::new(self.view.pan[0], self.view.pan[1]);
                let img_rect = Rect::from_center_size(center, draw_size);
                if let Some(tex) = &self.texture {
                    if noir && !self.slideshow.active && rect.contains_rect(img_rect.expand(10.0)) {
                        photo_edge(ui.painter(), img_rect);
                    }
                    ui.painter().with_clip_rect(rect).image(
                        tex.id(),
                        img_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }

                // Floating Prev/Next arrows on Windows 10 skin
                if self.skin == Theme::Windows10 && !self.fullscreen && self.can_nav() {
                    let left_rect = Rect::from_center_size(
                        Pos2::new(rect.left() + 28.0, rect.center().y),
                        Vec2::new(36.0, 56.0),
                    );
                    let right_rect = Rect::from_center_size(
                        Pos2::new(rect.right() - 28.0, rect.center().y),
                        Vec2::new(36.0, 56.0),
                    );
                    if floating_arrow(ui, left_rect, true, p, self.t("Previous image")).clicked() {
                        self.actions.push(Action::Prev);
                    }
                    if floating_arrow(ui, right_rect, false, p, self.t("Next image")).clicked() {
                        self.actions.push(Action::Next);
                    }
                }
                if noir && self.can_nav() {
                    let y = rect.center().y;
                    for (x, left, key, action) in [
                        (rect.left() + 34.0, true, "Previous image", Action::Prev),
                        (rect.right() - 34.0, false, "Next image", Action::Next),
                    ] {
                        let at = Rect::from_center_size(Pos2::new(x, y), Vec2::new(40.0, 92.0));
                        if arrow_plate(ui, at, left, self.t(key)).clicked() {
                            self.actions.push(action);
                        }
                    }
                }
            } else if noir {
                self.show_phantom_empty(ui, rect, p);
            } else {
                let painter = ui.painter();
                painter.text(
                    rect.center() - Vec2::new(0.0, 12.0),
                    Align2::CENTER_CENTER,
                    self.t("No image open"),
                    FontId::proportional(17.0),
                    p.text,
                );
                painter.text(
                    rect.center() + Vec2::new(0.0, 14.0),
                    Align2::CENTER_CENTER,
                    self.t("Drop an image file or click Open."),
                    FontId::proportional(13.0),
                    p.subtle,
                );
            }

            // Toast notification
            if let Some((msg, until)) = &self.toast {
                if Instant::now() < *until {
                    let pill_w = (msg.len() as f32 * 7.5 + 28.0).min(rect.width() - 32.0);
                    let pill = Rect::from_center_size(
                        Pos2::new(rect.center().x, rect.bottom() - 28.0),
                        Vec2::new(pill_w, 30.0),
                    );
                    if noir {
                        phantom::card(ui.painter(), pill.expand(4.0), phantom::INK, phantom::PAPER);
                    } else {
                        ui.painter().rect_filled(
                            pill,
                            CornerRadius::same(6),
                            Color32::from_black_alpha(190),
                        );
                    }
                    ui.painter().text(
                        pill.center(),
                        Align2::CENTER_CENTER,
                        msg,
                        FontId::proportional(12.5),
                        Color32::WHITE,
                    );
                } else {
                    self.toast = None;
                }
            }
        });
    }

    fn show_dialogs(&mut self, ctx: &egui::Context, p: Palette) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let mut keep = true;
        match &mut dialog {
            Dialog::Open(fd) => {
                egui::Window::new(self.heading("Open image"))
                    .collapsible(false)
                    .resizable(true)
                    .default_size([520.0, 380.0])
                    .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                    .frame(
                        egui::Frame::window(&ctx.style())
                            .fill(p.panel_bg)
                            .stroke(skin::edge(p)),
                    )
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(self.t("Folder")).color(p.subtle));
                            let te = ui.add(
                                egui::TextEdit::singleline(&mut fd.dir_text)
                                    .desired_width(ui.available_width() - 60.0),
                            );
                            if te.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                                fd.enter(PathBuf::from(fd.dir_text.clone()));
                            }
                            if ui.button(self.t("Up")).clicked()
                                && let Some(parent) = fd.dir.parent()
                            {
                                fd.enter(parent.to_path_buf());
                            }
                        });
                        if let Some(err) = &fd.error {
                            ui.label(RichText::new(err).color(p.error));
                        }
                        ui.separator();
                        egui::ScrollArea::vertical()
                            .max_height(260.0)
                            .show(ui, |ui| {
                                for (name, is_dir) in fd.entries.clone() {
                                    let prefix = if is_dir { "[DIR] " } else { "" };
                                    if ui
                                        .selectable_label(false, format!("{prefix}{name}"))
                                        .clicked()
                                    {
                                        let next = fd.dir.join(&name);
                                        if is_dir {
                                            fd.enter(next);
                                        } else {
                                            self.actions.push(Action::OpenPath(next));
                                            keep = false;
                                        }
                                    }
                                }
                            });
                        ui.separator();
                        ui.horizontal(|ui| {
                            if phantom::dialog_button(
                                ui,
                                self.skin == Theme::Phantom,
                                self.t("Cancel"),
                                false,
                            )
                            .clicked()
                            {
                                keep = false;
                            }
                        });
                    });
            }
            Dialog::About => {
                if self.icon_tex.is_none() {
                    self.icon_tex = app_icon().map(|icon| {
                        let image = egui::ColorImage::from_rgba_unmultiplied(
                            [icon.width as usize, icon.height as usize],
                            &icon.rgba,
                        );
                        ctx.load_texture("riceview-icon", image, egui::TextureOptions::LINEAR)
                    });
                }
                egui::Window::new(self.heading("About RiceView"))
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                    .frame(
                        egui::Frame::window(&ctx.style())
                            .fill(p.panel_bg)
                            .stroke(skin::edge(p)),
                    )
                    .show(ctx, |ui| {
                        ui.vertical_centered(|ui| {
                            if let Some(tex) = &self.icon_tex {
                                ui.image((tex.id(), Vec2::splat(72.0)));
                            }
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(format!("RiceView {}", env!("CARGO_PKG_VERSION")))
                                    .color(p.text)
                                    .strong()
                                    .size(16.0),
                            );
                            ui.label(self.t("A small riceable image viewer for RiceBowl."));
                            ui.add_space(10.0);
                            if phantom::dialog_button(
                                ui,
                                self.skin == Theme::Phantom,
                                self.t("OK"),
                                true,
                            )
                            .clicked()
                            {
                                keep = false;
                            }
                        });
                    });
            }
            Dialog::Shortcuts => {
                egui::Window::new(self.heading("Keyboard shortcuts"))
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                    .frame(
                        egui::Frame::window(&ctx.style())
                            .fill(p.panel_bg)
                            .stroke(skin::edge(p)),
                    )
                    .show(ctx, |ui| {
                        egui::Grid::new("shortcuts-grid")
                            .num_columns(2)
                            .spacing([24.0, 5.0])
                            .show(ui, |ui| {
                                for (k, desc) in [
                                    ("Ctrl+O", "Open image"),
                                    ("Ctrl+S", "Save rotated"),
                                    ("Left / Right", "Previous image"),
                                    ("Home / End", "First image"),
                                    ("+ / -", "Zoom in"),
                                    ("0", "Fit to window"),
                                    ("1", "Actual size (100%)"),
                                    ("R", "Rotate right"),
                                    ("L", "Rotate left"),
                                    ("Ctrl+Shift+U", "Rotate 180°"),
                                    ("F11 / F", "Fullscreen"),
                                    ("F5 / Space", "Slideshow"),
                                    ("I / Ctrl+I", "Toggle info panel"),
                                    ("Ctrl+B", "Toggle thumbnails"),
                                    ("Esc", "Exit fullscreen / stop slideshow"),
                                    ("Ctrl+Q", "Quit"),
                                ] {
                                    ui.label(
                                        RichText::new(self.sc(k))
                                            .monospace()
                                            .color(p.text)
                                            .strong(),
                                    );
                                    ui.label(self.t(desc));
                                    ui.end_row();
                                }
                                ui.label(
                                    RichText::new(self.t("Mouse wheel / pinch"))
                                        .color(p.text)
                                        .strong(),
                                );
                                ui.label(self.t("Zoom at cursor"));
                                ui.end_row();
                                ui.label(
                                    RichText::new(self.t("Double-click")).color(p.text).strong(),
                                );
                                ui.label(self.t("Toggle fit / 100%"));
                                ui.end_row();
                            });
                        ui.add_space(10.0);
                        if phantom::dialog_button(
                            ui,
                            self.skin == Theme::Phantom,
                            self.t("Close"),
                            false,
                        )
                        .clicked()
                        {
                            keep = false;
                        }
                    });
            }
            Dialog::Message { title, text } => {
                egui::Window::new(self.heading(title))
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                    .frame(
                        egui::Frame::window(&ctx.style())
                            .fill(p.panel_bg)
                            .stroke(skin::edge(p)),
                    )
                    .show(ctx, |ui| {
                        ui.label(text.as_str());
                        ui.add_space(10.0);
                        if phantom::dialog_button(
                            ui,
                            self.skin == Theme::Phantom,
                            self.t("OK"),
                            true,
                        )
                        .clicked()
                        {
                            keep = false;
                        }
                    });
            }
        }
        if keep {
            self.dialog = Some(dialog);
        }
    }

    /// Caption, toolbar band and info column of the Phantom surface.
    fn show_phantom_chrome(&mut self, ctx: &egui::Context, p: Palette) {
        let name = self.image.as_ref().and_then(|i| i.path.file_name());
        let name = name.map(|n| n.to_string_lossy().into_owned());
        phantom::caption(
            ctx,
            "RiceView",
            name.as_deref().unwrap_or(""),
            self.lang == Lang::De,
        );
        self.show_phantom_toolbar(ctx, p);
        if self.settings.show_info {
            self.show_phantom_info(ctx);
        }
    }

    fn phantom_tools(&self) -> Vec<Tool> {
        let has_img = self.image.is_some();
        let can_nav = self.can_nav();
        let (save_ok, save_why) = self.save_rotated_state();
        let tool = |icon, key: &'static str, shortcut: &str, action, rank| Tool {
            icon,
            name: self.t(key),
            tip: format!("{} ({})", self.t(key), self.sc(shortcut)),
            action,
            enabled: has_img,
            active: false,
            gap: false,
            rank,
        };
        let actual = matches!(self.view.zoom, ZoomMode::Manual(s) if (s - 1.0).abs() < 0.01);
        let mut slide = tool(
            Icon::Play,
            "Start slideshow",
            "F5",
            Action::ToggleSlideshow,
            4,
        );
        if self.slideshow.active {
            (slide.icon, slide.name, slide.rank) = (Icon::Stop, self.t("Stop slideshow"), 1);
            slide.tip = slide.name.to_owned();
        }
        if !can_nav {
            slide.tip = self.t("Only one image in folder").to_owned();
        }
        (slide.enabled, slide.active, slide.gap) = (can_nav, self.slideshow.active, true);
        let mut save = tool(Icon::Save, "Save rotated", "Ctrl+S", Action::SaveRotated, 2);
        save.enabled = save_ok;
        if let Some(reason) = save_why {
            save.tip = self.t(reason).to_owned();
        }
        let mut list = vec![
            tool(Icon::ZoomOut, "Zoom out", "-", Action::ZoomOut, 0),
            tool(Icon::ZoomIn, "Zoom in", "+", Action::ZoomIn, 0),
            Tool {
                active: has_img && self.view.zoom == ZoomMode::Fit,
                ..tool(Icon::Fit, "Fit to window", "0", Action::Fit, 1)
            },
            Tool {
                active: actual,
                ..tool(Icon::Actual, "Actual size (100%)", "1", Action::Actual, 5)
            },
            Tool {
                gap: true,
                ..tool(Icon::RotateLeft, "Rotate left", "L", Action::RotateLeft, 3)
            },
            tool(
                Icon::RotateRight,
                "Rotate right",
                "R",
                Action::RotateRight,
                2,
            ),
            tool(
                Icon::Rotate180,
                "Rotate 180°",
                "Ctrl+Shift+U",
                Action::Rotate180,
                7,
            ),
            slide,
            Tool {
                enabled: true,
                active: self.fullscreen,
                ..tool(
                    Icon::Fullscreen,
                    "Fullscreen",
                    "F11",
                    Action::ToggleFullscreen,
                    3,
                )
            },
            Tool {
                enabled: true,
                active: self.settings.show_info,
                ..tool(Icon::Info, "Info", "I", Action::ToggleInfo, 2)
            },
            Tool {
                enabled: true,
                gap: true,
                ..tool(Icon::Open, "Open", "Ctrl+O", Action::OpenDialog, 0)
            },
            save,
        ];
        for t in &mut list {
            // "Fit" and "1:1" have nothing to show without a picture.
            t.active &= t.enabled;
        }
        list
    }

    fn show_phantom_toolbar(&mut self, ctx: &egui::Context, p: Palette) {
        let tools = self.phantom_tools();
        let position = self.folder_position_text();
        let zoom = self
            .image
            .as_ref()
            .map(|_| format!("{}%", self.current_zoom_pct()));
        egui::TopBottomPanel::bottom("phantom-toolbar")
            .exact_height(54.0)
            .show_separator_line(false)
            .frame(
                egui::Frame::NONE
                    .fill(phantom::INK)
                    .inner_margin(Margin::symmetric(14, 0)),
            )
            .show(ctx, |ui| {
                let band = ui.max_rect().expand2(Vec2::new(14.0, 0.0));
                ui.painter().hline(
                    band.x_range(),
                    band.top() + 1.5,
                    Stroke::new(3.0_f32, phantom::RED),
                );
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let full = ui.available_width();
                    let mut left = 0.0;
                    if !position.is_empty() {
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::new(64.0, 30.0), Sense::hover());
                        phantom::tag(
                            ui.painter(),
                            rect.left_center(),
                            &position,
                            13.0,
                            phantom::PAPER,
                            phantom::INK,
                        );
                        left = 64.0;
                    }
                    let widths: Vec<(f32, u8)> =
                        tools.iter().map(|t| (t.width(), t.rank)).collect();
                    // "More" is always there; the percentage goes first.
                    let room = full - left - TOOL_W;
                    let wanted: f32 = widths.iter().map(|w| w.0).sum();
                    let percent = zoom.as_ref().filter(|_| wanted + PERCENT_W <= room);
                    let percent_w = percent.map_or(0.0, |_| PERCENT_W);
                    let shown = fitting(&widths, room - percent_w);
                    let used: f32 = widths
                        .iter()
                        .zip(&shown)
                        .filter(|(_, on)| **on)
                        .map(|(w, _)| w.0)
                        .sum();
                    ui.add_space((room - percent_w - used).max(0.0));
                    for (tool, _) in tools.iter().zip(&shown).filter(|(_, on)| **on) {
                        if tool.gap {
                            ui.add_space(TOOL_GAP);
                        }
                        if phantom_tool(ui, tool.icon, tool.enabled, tool.active, tool.name)
                            .on_hover_text(&tool.tip)
                            .on_disabled_hover_text(&tool.tip)
                            .clicked()
                        {
                            self.actions.push(tool.action.clone());
                        }
                        if tool.icon == Icon::ZoomOut
                            && let Some(text) = percent
                        {
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::new(PERCENT_W, 30.0), Sense::hover());
                            ui.painter().text(
                                rect.center(),
                                Align2::CENTER_CENTER,
                                text,
                                FontId::monospace(11.5),
                                phantom::PAPER,
                            );
                        }
                    }
                    let more = phantom_tool(ui, Icon::More, true, false, self.t("More"))
                        .on_hover_text(self.t("More"));
                    let style = skin::menu_popup_style(Theme::Phantom, p.dark);
                    egui::Popup::menu(&more)
                        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                        .show(|ui| {
                            style.apply(ui.style_mut());
                            let mut any = false;
                            for (tool, _) in tools.iter().zip(&shown).filter(|(_, on)| !**on) {
                                any = true;
                                let entry =
                                    ui.add_enabled(tool.enabled, egui::Button::new(tool.name));
                                if entry.on_disabled_hover_text(&tool.tip).clicked() {
                                    self.actions.push(tool.action.clone());
                                    ui.close();
                                }
                            }
                            if any {
                                ui.separator();
                            }
                            self.settings_menu_contents(ui);
                        });
                });
            });
    }

    fn show_phantom_info(&self, ctx: &egui::Context) {
        egui::SidePanel::right("phantom-info")
            .exact_width(232.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                egui::Frame::NONE
                    .fill(phantom::INK)
                    .inner_margin(Margin::symmetric(14, 10)),
            )
            .show(ctx, |ui| {
                let (head, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), Sense::hover());
                phantom::tag(
                    ui.painter(),
                    head.left_center(),
                    self.t("Image info"),
                    14.0,
                    phantom::RED,
                    phantom::PAPER,
                );
                ui.add_space(10.0);
                let Some(img) = &self.image else {
                    ui.label(RichText::new(self.t("No image open")).color(phantom::MUTED));
                    return;
                };
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (k, v) in self.info_rows(img) {
                        ui.label(RichText::new(k).color(phantom::MUTED).small());
                        ui.label(RichText::new(v).color(phantom::PAPER));
                        ui.add_space(5.0);
                    }
                });
            });
    }

    fn show_phantom_empty(&mut self, ui: &mut egui::Ui, rect: Rect, p: Palette) {
        let size = Vec2::new(400.0_f32.min(rect.width() - 28.0), 196.0);
        let card = Rect::from_center_size(rect.center(), size);
        let line = if p.dark { phantom::PAPER } else { phantom::INK };
        phantom::card(ui.painter(), card, p.panel_bg, line);
        let mid = card.center().x - 2.5;
        let inner = card.width() - 32.0;
        let painter = ui.painter();
        let star = Pos2::new(mid, card.top() + 36.0);
        phantom::star(
            painter,
            star,
            22.0,
            phantom::RED,
            Stroke::new(2.0_f32, line),
        );
        let head = self.heading("No image open");
        phantom::text(
            painter,
            Pos2::new(mid, card.top() + 76.0),
            Align2::CENTER_CENTER,
            &head,
            phantom::fitted(ui.ctx(), &head, 24.0, inner),
            p.text,
            inner,
        );
        let hint = painter.layout(
            self.t("Drop an image file or click Open.").to_owned(),
            FontId::proportional(13.0),
            p.subtle,
            inner,
        );
        let at = Pos2::new(mid - hint.size().x / 2.0, card.top() + 96.0);
        painter.galley(at, hint, p.subtle);
        let slot =
            Rect::from_center_size(Pos2::new(mid, card.bottom() - 32.0), Vec2::new(inner, 30.0));
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(slot)
                .layout(egui::Layout::top_down(Align::Center)),
            |ui| {
                let open = self.t("Open");
                if phantom::button(ui, open, open, Tone::Main, true)
                    .on_hover_text(format!("{open} ({})", self.sc("Ctrl+O")))
                    .clicked()
                {
                    self.actions.push(Action::OpenDialog);
                }
            },
        );
    }

    fn current_zoom_pct(&self) -> u32 {
        let (iw, ih) = self.rotated_dims();
        self.view
            .zoom_percent(iw, ih, self.last_canvas_size.x, self.last_canvas_size.y)
    }

    fn short_filename(&self) -> String {
        self.image
            .as_ref()
            .and_then(|i| i.path.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or(self.t("No image open"))
            .to_owned()
    }

    fn folder_position_text(&self) -> String {
        if self.folder.len() > 1 {
            format!("{} / {}", self.folder_idx + 1, self.folder.len())
        } else {
            String::new()
        }
    }
}

impl eframe::App for RiceviewApp {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        phantom::fix_input(ctx, raw);
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_system_scheme(ctx);
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        if focused && !self.was_focused {
            self.refresh_skin(ctx);
        }
        self.was_focused = focused;
        self.handle_dropped_files(ctx);
        self.handle_keyboard(ctx);

        // Event-driven slideshow tick (no polling when inactive).
        if let Some(wait) = self.slideshow.poll(Instant::now()) {
            if wait.is_zero() {
                self.actions.push(Action::Next);
            } else {
                ctx.request_repaint_after(wait);
            }
        }

        self.handle_actions(ctx);
        self.update_title(ctx);

        let noir = self.skin == Theme::Phantom;
        phantom::sync_frame(ctx, noir);
        let custom = (self.settings.theme == Theme::System)
            .then_some(self.active_theme.as_ref())
            .flatten();
        let p = skin::palette_with_override(self.skin, self.dark, custom);
        if !self.fullscreen && noir {
            self.show_phantom_chrome(ctx, p);
        } else if !self.fullscreen {
            match self.skin {
                Theme::Luna => self.show_luna_chrome(ctx, p),
                Theme::Macos => {
                    self.show_meridian_top_bar(ctx, p);
                    if self.settings.show_sidebar && !self.folder.is_empty() {
                        self.show_meridian_sidebar(ctx, p);
                    }
                }
                _ => self.show_win10_top_bar(ctx, p),
            }
            if self.settings.show_info {
                self.show_info_panel(ctx, p);
            }
        }
        self.show_canvas(ctx, p);
        self.show_dialogs(ctx, p);
        if noir && !self.fullscreen {
            phantom::edges(ctx);
        }
        if let Some(started) = self.bench_started.take() {
            eprintln!("first_frame_ms={}", started.elapsed().as_millis());
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

const TOOL_W: f32 = 34.0;
const TOOL_GAP: f32 = 8.0;
const PERCENT_W: f32 = 44.0;

/// One toolbar entry of the Phantom surface; `rank` 0 is never moved to More.
struct Tool {
    icon: Icon,
    name: &'static str,
    tip: String,
    action: Action,
    enabled: bool,
    active: bool,
    gap: bool,
    rank: u8,
}

impl Tool {
    fn width(&self) -> f32 {
        TOOL_W + if self.gap { TOOL_GAP } else { 0.0 }
    }
}

/// Which `(width, rank)` entries stay visible: the highest ranks leave first.
fn fitting(items: &[(f32, u8)], room: f32) -> Vec<bool> {
    let mut shown = vec![true; items.len()];
    let mut used: f32 = items.iter().map(|i| i.0).sum();
    while used > room {
        let next = (0..items.len())
            .filter(|&i| shown[i] && items[i].1 > 0)
            .max_by_key(|&i| items[i].1);
        let Some(i) = next else { break };
        shown[i] = false;
        used -= items[i].0;
    }
    shown
}

fn phantom_tool(
    ui: &mut egui::Ui,
    icon: Icon,
    enabled: bool,
    active: bool,
    name: &str,
) -> egui::Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(TOOL_W, 32.0), sense);
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, name.to_owned()));
    let tone = if active { Tone::Main } else { Tone::Dark };
    let plate = Rect::from_min_max(rect.min, rect.max - Vec2::new(1.0, 0.0));
    let (body, ink) = phantom::plate(ui.painter(), plate, &resp, tone, enabled);
    let glyph = Rect::from_center_size(body.center(), Vec2::splat(17.0));
    paint_icon(ui.painter(), glyph, icon, Stroke::new(2.0_f32, ink), ink);
    resp
}

/// Tall slanted previous/next plate with a bold chevron.
fn arrow_plate(ui: &mut egui::Ui, rect: Rect, left: bool, label: &str) -> egui::Response {
    let resp = ui.allocate_rect(rect, Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label.to_owned()));
    let (body, ink) = phantom::plate(ui.painter(), rect, &resp, Tone::Dark, true);
    let (c, d) = (body.center(), if left { -1.0 } else { 1.0 });
    let chevron = [
        (-5.0, -15.0),
        (7.0, 0.0),
        (-5.0, 15.0),
        (-9.0, 9.0),
        (-2.0, 0.0),
        (-9.0, -9.0),
    ]
    .map(|(x, y)| c + Vec2::new(x * d, y));
    // Two convex halves of one solid chevron.
    for half in [[0, 1, 4, 5], [1, 2, 3, 4]] {
        let points = half.map(|i| chevron[i]).to_vec();
        phantom::quad(ui.painter(), points, ink, Stroke::NONE);
    }
    resp.on_hover_text(label)
}

/// White print border and crimson offset shadow, painted only outside `image`.
fn photo_edge(painter: &egui::Painter, image: Rect) {
    let border = image.expand(4.0);
    let shadow = border.translate(Vec2::splat(6.0));
    for strip in [
        Rect::from_min_max(Pos2::new(border.right(), shadow.top()), shadow.max),
        Rect::from_min_max(Pos2::new(shadow.left(), border.bottom()), shadow.max),
    ] {
        painter.rect_filled(strip, 0.0, phantom::RED);
    }
    painter.rect_stroke(
        image,
        0.0,
        Stroke::new(4.0_f32, phantom::PAPER),
        StrokeKind::Outside,
    );
}

#[allow(clippy::too_many_arguments)]
fn icon_btn(
    ui: &mut egui::Ui,
    icon: Icon,
    shape: ButtonShape,
    p: Palette,
    enabled: bool,
    active: bool,
    a11y_label: &str,
    tooltip: &str,
) -> egui::Response {
    let size = match shape {
        ButtonShape::Round => Vec2::splat(28.0),
        ButtonShape::Pill => Vec2::new(28.0, 26.0),
        ButtonShape::Flat => Vec2::new(30.0, 28.0),
    };
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, a11y_label.to_owned()));

    let painter = ui.painter();
    let hovered = enabled && resp.hovered();
    let pressed = enabled && resp.is_pointer_button_down_on();
    match shape {
        ButtonShape::Round => {
            let fill = if !enabled {
                rgb(0xECE9D8)
            } else if pressed {
                rgb(0xE2DFD2)
            } else if hovered || active {
                rgb(0xFFF1C9)
            } else {
                rgb(0xF4F3EE)
            };
            let stroke = if !enabled {
                p.border
            } else if hovered || active {
                rgb(0xE5A92A)
            } else {
                rgb(0x003C74)
            };
            painter.circle_filled(rect.center(), rect.height() * 0.5 - 1.0, fill);
            painter.circle_stroke(
                rect.center(),
                rect.height() * 0.5 - 1.0,
                Stroke::new(1.0_f32, stroke),
            );
        }
        ButtonShape::Pill => {
            let fill = if active {
                p.sel_bg.gamma_multiply(0.22)
            } else if pressed {
                p.hover.gamma_multiply(0.28)
            } else if hovered {
                if p.dark { rgb(0x3D3D40) } else { rgb(0xE5E5EA) }
            } else if p.dark {
                rgb(0x363638)
            } else {
                Color32::WHITE
            };
            painter.rect_filled(rect, CornerRadius::same(6), fill);
            painter.rect_stroke(
                rect,
                CornerRadius::same(6),
                Stroke::new(1.0_f32, p.border),
                StrokeKind::Inside,
            );
        }
        ButtonShape::Flat => {
            let fill = if active {
                p.sel_bg.gamma_multiply(0.28)
            } else if pressed {
                p.hover.gamma_multiply(0.8)
            } else if hovered {
                p.hover
            } else {
                Color32::TRANSPARENT
            };
            if fill != Color32::TRANSPARENT {
                painter.rect_filled(rect, CornerRadius::same(2), fill);
            }
        }
    }

    let fg = if !enabled {
        p.subtle.gamma_multiply(0.45)
    } else if active && shape == ButtonShape::Pill {
        rgb(0x2D6FE4)
    } else {
        p.text
    };
    paint_icon(
        painter,
        rect.shrink(6.0),
        icon,
        Stroke::new(1.6_f32, fg),
        fg,
    );

    if enabled {
        resp.on_hover_text(tooltip)
    } else {
        resp.on_disabled_hover_text(tooltip)
    }
}

fn icon_menu_button(
    ui: &mut egui::Ui,
    icon: Icon,
    shape: ButtonShape,
    p: Palette,
    a11y_label: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let resp = icon_btn(ui, icon, shape, p, true, false, a11y_label, a11y_label);
    let pop_mod = skin::menu_popup_style(
        match shape {
            ButtonShape::Round => Theme::Luna,
            ButtonShape::Pill => Theme::Macos,
            ButtonShape::Flat => Theme::Windows10,
        },
        p.dark,
    );
    egui::Popup::menu(&resp)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            pop_mod.apply(ui.style_mut());
            add_contents(ui);
        });
    resp
}

fn floating_arrow(
    ui: &mut egui::Ui,
    rect: Rect,
    left: bool,
    p: Palette,
    label: &str,
) -> egui::Response {
    let resp = ui.allocate_rect(rect, Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label.to_owned()));
    let bg = if resp.hovered() {
        Color32::from_black_alpha(if p.dark { 170 } else { 110 })
    } else {
        Color32::from_black_alpha(if p.dark { 110 } else { 65 })
    };
    ui.painter().rect_filled(rect, CornerRadius::same(4), bg);
    paint_icon(
        ui.painter(),
        rect.shrink(9.0),
        if left { Icon::Prev } else { Icon::Next },
        Stroke::new(2.0_f32, Color32::WHITE),
        Color32::WHITE,
    );
    resp.on_hover_text(label)
}

fn paint_icon(painter: &egui::Painter, r: Rect, icon: Icon, stroke: Stroke, fill: Color32) {
    let c = r.center();
    let hw = r.width() * 0.42;
    let hh = r.height() * 0.42;
    match icon {
        Icon::Prev => {
            painter.line_segment(
                [
                    Pos2::new(c.x + hw * 0.4, c.y - hh),
                    Pos2::new(c.x - hw * 0.5, c.y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - hw * 0.5, c.y),
                    Pos2::new(c.x + hw * 0.4, c.y + hh),
                ],
                stroke,
            );
        }
        Icon::Next => {
            painter.line_segment(
                [
                    Pos2::new(c.x - hw * 0.4, c.y - hh),
                    Pos2::new(c.x + hw * 0.5, c.y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + hw * 0.5, c.y),
                    Pos2::new(c.x - hw * 0.4, c.y + hh),
                ],
                stroke,
            );
        }
        Icon::ZoomIn => {
            painter.line_segment([Pos2::new(c.x - hw, c.y), Pos2::new(c.x + hw, c.y)], stroke);
            painter.line_segment([Pos2::new(c.x, c.y - hh), Pos2::new(c.x, c.y + hh)], stroke);
        }
        Icon::ZoomOut => {
            painter.line_segment([Pos2::new(c.x - hw, c.y), Pos2::new(c.x + hw, c.y)], stroke);
        }
        Icon::Fit => {
            let b = Rect::from_center_size(c, Vec2::new(hw * 2.0, hh * 1.6));
            painter.rect_stroke(b, CornerRadius::same(1), stroke, StrokeKind::Middle);
            painter.rect_filled(
                b.shrink(3.5),
                CornerRadius::same(0),
                fill.gamma_multiply(0.35),
            );
        }
        Icon::Actual => {
            painter.text(
                c,
                Align2::CENTER_CENTER,
                "1:1",
                FontId::proportional(9.5),
                fill,
            );
        }
        Icon::RotateLeft => {
            let rad = hw * 0.85;
            let pts: Vec<Pos2> = (0..=10)
                .map(|i| {
                    let a = std::f32::consts::PI * (-0.25 + 1.35 * i as f32 / 10.0);
                    Pos2::new(c.x + rad * a.cos(), c.y + rad * a.sin())
                })
                .collect();
            painter.add(egui::Shape::line(pts, stroke));
            let tip = Pos2::new(c.x - rad * 0.7, c.y - rad * 0.7);
            painter.line_segment([tip, tip + Vec2::new(4.0, 0.0)], stroke);
            painter.line_segment([tip, tip + Vec2::new(0.0, 4.0)], stroke);
        }
        Icon::RotateRight => {
            let rad = hw * 0.85;
            let pts: Vec<Pos2> = (0..=10)
                .map(|i| {
                    let a = std::f32::consts::PI * (1.25 - 1.35 * i as f32 / 10.0);
                    Pos2::new(c.x + rad * a.cos(), c.y + rad * a.sin())
                })
                .collect();
            painter.add(egui::Shape::line(pts, stroke));
            let tip = Pos2::new(c.x + rad * 0.7, c.y - rad * 0.7);
            painter.line_segment([tip, tip + Vec2::new(-4.0, 0.0)], stroke);
            painter.line_segment([tip, tip + Vec2::new(0.0, 4.0)], stroke);
        }
        Icon::Rotate180 => {
            painter.line_segment(
                [
                    Pos2::new(c.x - hw, c.y - hh * 0.35),
                    Pos2::new(c.x + hw, c.y - hh * 0.35),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + hw - 3.0, c.y - hh * 0.35 - 3.0),
                    Pos2::new(c.x + hw, c.y - hh * 0.35),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + hw, c.y + hh * 0.35),
                    Pos2::new(c.x - hw, c.y + hh * 0.35),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - hw + 3.0, c.y + hh * 0.35 + 3.0),
                    Pos2::new(c.x - hw, c.y + hh * 0.35),
                ],
                stroke,
            );
        }
        Icon::Fullscreen => {
            let x0 = c.x - hw;
            let x1 = c.x + hw;
            let y0 = c.y - hh;
            let y1 = c.y + hh;
            let l = 4.0;
            painter.line_segment([Pos2::new(x0, y0 + l), Pos2::new(x0, y0)], stroke);
            painter.line_segment([Pos2::new(x0, y0), Pos2::new(x0 + l, y0)], stroke);
            painter.line_segment([Pos2::new(x1 - l, y0), Pos2::new(x1, y0)], stroke);
            painter.line_segment([Pos2::new(x1, y0), Pos2::new(x1, y0 + l)], stroke);
            painter.line_segment([Pos2::new(x0, y1 - l), Pos2::new(x0, y1)], stroke);
            painter.line_segment([Pos2::new(x0, y1), Pos2::new(x0 + l, y1)], stroke);
            painter.line_segment([Pos2::new(x1 - l, y1), Pos2::new(x1, y1)], stroke);
            painter.line_segment([Pos2::new(x1, y1), Pos2::new(x1, y1 - l)], stroke);
        }
        Icon::Play => {
            let pts = vec![
                Pos2::new(c.x - hw * 0.55, c.y - hh),
                Pos2::new(c.x + hw * 0.85, c.y),
                Pos2::new(c.x - hw * 0.55, c.y + hh),
            ];
            painter.add(egui::Shape::convex_polygon(pts, fill, Stroke::NONE));
        }
        Icon::Stop => {
            painter.rect_filled(
                Rect::from_center_size(c, Vec2::new(hw * 1.4, hh * 1.4)),
                CornerRadius::same(1),
                fill,
            );
        }
        Icon::Info => {
            painter.circle_stroke(c, hw.min(hh) * 1.05, stroke);
            painter.circle_filled(Pos2::new(c.x, c.y - hh * 0.45), 1.1, fill);
            painter.line_segment(
                [
                    Pos2::new(c.x, c.y - hh * 0.05),
                    Pos2::new(c.x, c.y + hh * 0.55),
                ],
                stroke,
            );
        }
        Icon::Sidebar => {
            let b = Rect::from_center_size(c, Vec2::new(hw * 2.0, hh * 1.65));
            painter.rect_stroke(b, CornerRadius::same(1), stroke, StrokeKind::Middle);
            let x = b.left() + b.width() * 0.36;
            painter.line_segment([Pos2::new(x, b.top()), Pos2::new(x, b.bottom())], stroke);
        }
        Icon::Open => {
            let b = Rect::from_center_size(c + Vec2::new(0.0, 1.0), Vec2::new(hw * 2.0, hh * 1.45));
            painter.rect_stroke(b, CornerRadius::same(1), stroke, StrokeKind::Middle);
            painter.line_segment(
                [
                    Pos2::new(b.left(), b.top()),
                    Pos2::new(b.left() + b.width() * 0.42, b.top() - 2.5),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(b.left() + b.width() * 0.42, b.top() - 2.5),
                    Pos2::new(b.left() + b.width() * 0.55, b.top()),
                ],
                stroke,
            );
        }
        Icon::Save => {
            let b = Rect::from_center_size(c, Vec2::new(hw * 1.8, hh * 1.8));
            painter.rect_stroke(b, CornerRadius::same(1), stroke, StrokeKind::Middle);
            painter.rect_filled(
                Rect::from_min_size(b.min + Vec2::new(3.0, 1.5), Vec2::new(b.width() - 6.0, 4.0)),
                CornerRadius::same(0),
                fill.gamma_multiply(0.55),
            );
        }
        Icon::More => {
            for dx in [-4.5, 0.0, 4.5] {
                painter.circle_filled(Pos2::new(c.x + dx, c.y), 1.4, fill);
            }
        }
    }
}

fn truncate_name(name: &str, max_chars: usize) -> String {
    if name.chars().count() <= max_chars {
        return name.to_owned();
    }
    let keep = max_chars.saturating_sub(1);
    let mut s: String = name.chars().take(keep).collect();
    s.push('…');
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every literal passed to `tr(..)` or `self.t(..)` in this file has a German entry.
    #[test]
    fn every_ui_string_has_a_german_translation() {
        let full = include_str!("ui.rs");
        let source = &full[..full.find("#[cfg(test)]").unwrap()];
        let mut missing = Vec::new();
        for marker in ["tr(", "self.t("] {
            let mut rest = source;
            while let Some(pos) = rest.find(marker) {
                rest = &rest[pos + marker.len()..];
                let head: String = rest
                    .chars()
                    .take_while(|c| *c != '"' && *c != ')')
                    .collect();
                let is_call = head
                    .chars()
                    .all(|c| c.is_alphanumeric() || c.is_whitespace() || "_.,".contains(c));
                let needs_lang = marker == "tr(";
                if !is_call
                    || rest[head.len()..].starts_with(')')
                    || (needs_lang && !head.contains(','))
                {
                    continue;
                }
                let literal = &rest[head.len() + 1..];
                let key = &literal[..literal.find('"').unwrap()];
                if key.is_empty() || key.contains('\\') {
                    continue;
                }
                if !crate::i18n::has_german(key) {
                    missing.push(key.to_owned());
                }
            }
        }
        // Table-driven keys checked explicitly.
        for key in [
            "Automatic (follow desktop)",
            "Light",
            "Dark",
            "Automatic",
            "English",
            "German",
            "Could not open image",
            "Could not save image",
            "Rotate the image first to save it.",
            "Saving rotated images is not supported for SVG or GIF.",
            "Open image",
            "Save rotated",
            "Previous image",
            "First image",
            "Zoom in",
            "Fit to window",
            "Actual size (100%)",
            "Rotate right",
            "Rotate left",
            "Rotate 180°",
            "Fullscreen",
            "Slideshow",
            "Toggle info panel",
            "Toggle thumbnails",
            "Exit fullscreen / stop slideshow",
            "Quit",
            "Zoom at cursor",
            "Toggle fit / 100%",
        ] {
            if !crate::i18n::has_german(key) {
                missing.push(key.to_owned());
            }
        }
        for theme in Theme::OFFERED {
            if !crate::i18n::has_german(theme.label()) {
                missing.push(theme.label().to_owned());
            }
        }
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "untranslated: {missing:?}");
    }

    #[test]
    fn narrow_toolbar_moves_the_least_important_tools_first() {
        let items = [(10.0, 0), (10.0, 1), (10.0, 5), (10.0, 3)];
        assert_eq!(fitting(&items, 40.0), [true; 4]);
        assert_eq!(fitting(&items, 25.0), [true, true, false, false]);
        assert_eq!(fitting(&items, 0.0), [true, false, false, false]);
    }

    #[test]
    fn truncate_name_respects_unicode_limit() {
        assert_eq!(truncate_name("photo.png", 18), "photo.png");
        assert_eq!(truncate_name("a-very-long-filename.png", 10), "a-very-lo…");
    }
}
