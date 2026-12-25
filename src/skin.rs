//! Skin tokens: palettes (light and dark), fonts, egui visuals and menu
//! styles for the Windows 10, Luna and Mac looks. All colours are original
//! approximations; no assets of the imitated systems are used.
use crate::config::Theme;
use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Shadow, Stroke, Style,
    TextStyle, style::StyleModifier,
};
use std::{fs, path::PathBuf, process::Command, sync::Arc};

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    /// Window face behind panels.
    pub chrome: Color32,
    pub menu_bar: Color32,
    /// Image viewer canvas behind the active image.
    pub canvas_bg: Color32,
    /// Secondary panel / sidebar / inspector surface.
    pub panel_bg: Color32,
    pub text: Color32,
    pub subtle: Color32,
    pub border: Color32,
    pub sel_bg: Color32,
    pub sel_fg: Color32,
    /// Top-level menu / tool button hover.
    pub hover: Color32,
    pub hover_border: Color32,
    pub menu_bg: Color32,
    pub menu_hl: Color32,
    pub menu_hl_text: Color32,
    pub status_bg: Color32,
    pub error: Color32,
    pub radius: u8,
    /// Hard-contour noir-comic styling (Phantom skin).
    pub phantom: bool,
}

/// Phantom accent and hover accent.
pub const PHANTOM_RED: Color32 = Color32::from_rgb(0xD9, 0x04, 0x16);
pub const PHANTOM_RED_HOVER: Color32 = Color32::from_rgb(0xFF, 0x1F, 0x33);

/// Panel / bar outline: hard 2 px for Phantom, 1 px otherwise.
pub fn edge(p: Palette) -> Stroke {
    Stroke::new(if p.phantom { 2.0_f32 } else { 1.0_f32 }, p.border)
}

pub fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// XP had no dark mode, so the Luna skin stays light.
pub fn supports_dark(skin: Theme) -> bool {
    skin != Theme::Luna
}

pub fn palette(skin: Theme, dark: bool) -> Palette {
    let dark = dark && supports_dark(skin);
    match (skin, dark) {
        (Theme::Phantom, true) => Palette {
            dark: true,
            chrome: rgb(0x0A0A0C),
            menu_bar: rgb(0x141418),
            canvas_bg: rgb(0x0A0A0C),
            panel_bg: rgb(0x141418),
            text: rgb(0xFFFFFF),
            subtle: rgb(0xB8B8C0),
            border: rgb(0xFFFFFF),
            sel_bg: PHANTOM_RED,
            sel_fg: Color32::WHITE,
            hover: PHANTOM_RED_HOVER,
            hover_border: rgb(0xFFFFFF),
            menu_bg: rgb(0x141418),
            menu_hl: PHANTOM_RED,
            menu_hl_text: Color32::WHITE,
            status_bg: rgb(0x141418),
            error: rgb(0xFF1F33),
            radius: 0,
            phantom: true,
        },
        (Theme::Phantom, false) => Palette {
            dark: false,
            chrome: rgb(0xF5F5F5),
            menu_bar: rgb(0xFFFFFF),
            canvas_bg: rgb(0xF5F5F5),
            panel_bg: rgb(0xFFFFFF),
            text: rgb(0x0A0A0C),
            subtle: rgb(0x4A4A52),
            border: rgb(0x0A0A0C),
            sel_bg: PHANTOM_RED,
            sel_fg: Color32::WHITE,
            hover: PHANTOM_RED_HOVER,
            hover_border: rgb(0x0A0A0C),
            menu_bg: rgb(0xFFFFFF),
            menu_hl: PHANTOM_RED,
            menu_hl_text: Color32::WHITE,
            status_bg: rgb(0xFFFFFF),
            error: PHANTOM_RED,
            radius: 0,
            phantom: true,
        },
        (Theme::Luna, _) => Palette {
            dark: false,
            chrome: rgb(0xECE9D8),
            menu_bar: rgb(0xECE9D8),
            canvas_bg: rgb(0xFFFFFF),
            panel_bg: rgb(0xF4F3EE),
            text: Color32::BLACK,
            subtle: rgb(0x3C3C3C),
            border: rgb(0xACA899),
            sel_bg: rgb(0x316AC5),
            sel_fg: Color32::WHITE,
            hover: rgb(0x316AC5),
            hover_border: rgb(0x316AC5),
            menu_bg: Color32::WHITE,
            menu_hl: rgb(0x316AC5),
            menu_hl_text: Color32::WHITE,
            status_bg: rgb(0xECE9D8),
            error: rgb(0xB00020),
            radius: 3,
            phantom: false,
        },
        (Theme::Macos, false) => Palette {
            dark: false,
            chrome: rgb(0xECECEC),
            menu_bar: rgb(0xF4F4F5),
            canvas_bg: rgb(0xD8D8DC),
            panel_bg: rgb(0xE8E8EC),
            text: rgb(0x1D1D1F),
            subtle: rgb(0x6E6E73),
            border: rgb(0xD1D1D6),
            sel_bg: rgb(0x2D6FE4),
            sel_fg: Color32::WHITE,
            hover: rgb(0x2D6FE4),
            hover_border: rgb(0x2D6FE4),
            menu_bg: rgb(0xF2F2F3),
            menu_hl: rgb(0x2D6FE4),
            menu_hl_text: Color32::WHITE,
            status_bg: rgb(0xF4F4F5),
            error: rgb(0xD70015),
            radius: 6,
            phantom: false,
        },
        (Theme::Macos, true) => Palette {
            dark: true,
            chrome: rgb(0x2A2A2C),
            menu_bar: rgb(0x2C2C2E),
            canvas_bg: rgb(0x1A1A1C),
            panel_bg: rgb(0x242426),
            text: rgb(0xE8E8EA),
            subtle: rgb(0x98989D),
            border: rgb(0x3D3D40),
            sel_bg: rgb(0x3F638B),
            sel_fg: Color32::WHITE,
            hover: rgb(0x2D6FE4),
            hover_border: rgb(0x2D6FE4),
            menu_bg: rgb(0x323234),
            menu_hl: rgb(0x2D6FE4),
            menu_hl_text: Color32::WHITE,
            status_bg: rgb(0x252527),
            error: rgb(0xFF6961),
            radius: 6,
            phantom: false,
        },
        (_, true) => Palette {
            dark: true,
            chrome: rgb(0x202020),
            menu_bar: rgb(0x1F1F1F),
            canvas_bg: rgb(0x141414),
            panel_bg: rgb(0x262626),
            text: rgb(0xE6E6E6),
            subtle: rgb(0xA8A8A8),
            border: rgb(0x3A3A3A),
            sel_bg: rgb(0x0078D7),
            sel_fg: Color32::WHITE,
            hover: rgb(0x363636),
            hover_border: rgb(0x525252),
            menu_bg: rgb(0x2B2B2B),
            menu_hl: rgb(0x414141),
            menu_hl_text: Color32::WHITE,
            status_bg: rgb(0x1F1F1F),
            error: rgb(0xFF99A4),
            radius: 0,
            phantom: false,
        },
        (_, false) => Palette {
            dark: false,
            chrome: rgb(0xF3F3F3),
            menu_bar: rgb(0x2B2B2B),
            canvas_bg: rgb(0xEBEBEB),
            panel_bg: rgb(0xF9F9F9),
            text: rgb(0x1A1A1A),
            subtle: rgb(0x555555),
            border: rgb(0xD7D7D7),
            sel_bg: rgb(0x0078D7),
            sel_fg: Color32::WHITE,
            hover: rgb(0xE5F3FF),
            hover_border: rgb(0xCCE8FF),
            menu_bg: rgb(0xF2F2F2),
            menu_hl: rgb(0x91C9F7),
            menu_hl_text: Color32::BLACK,
            status_bg: rgb(0xF0F0F0),
            error: rgb(0xB00020),
            radius: 0,
            phantom: false,
        },
    }
}

/// UI text size per skin: Segoe UI 9 pt, Tahoma 8 pt, the Mac system font.
pub fn ui_text_size(skin: Theme) -> f32 {
    match skin {
        Theme::Luna => 12.0,
        Theme::Macos => 13.0,
        _ => 13.0,
    }
}

/// Resolve system fonts off the UI thread so the first frame paints immediately.
pub fn load_fonts_async(ctx: egui::Context, skin: Theme) {
    std::thread::spawn(move || {
        load_fonts(&ctx, skin);
        ctx.request_repaint();
    });
}

pub fn load_fonts(ctx: &egui::Context, skin: Theme) {
    let mut fonts = FontDefinitions::default();
    let pattern = match skin {
        Theme::Luna => "Tahoma,Verdana,DejaVu Sans",
        Theme::Macos => "SF Pro Text,Inter,Cantarell,Noto Sans",
        _ => "Segoe UI,Selawik,Noto Sans",
    };
    if let Some(bytes) = system_font(pattern) {
        fonts
            .font_data
            .insert("skin-ui".into(), Arc::new(FontData::from_owned(bytes)));
        if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
            family.insert(0, "skin-ui".into());
        }
    }
    let mut bold = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    if let Some(bytes) = system_font(&format!("{pattern}:bold")) {
        fonts
            .font_data
            .insert("skin-bold".into(), Arc::new(FontData::from_owned(bytes)));
        bold.insert(0, "skin-bold".into());
    }
    fonts.families.insert(bold_family(), bold);
    let mono = match skin {
        Theme::Luna => "Lucida Console,DejaVu Sans Mono,monospace",
        Theme::Macos => "Menlo,DejaVu Sans Mono,monospace",
        _ => "Consolas,Cascadia Mono,DejaVu Sans Mono,monospace",
    };
    if let Some(bytes) = system_font(mono) {
        fonts
            .font_data
            .insert("skin-mono".into(), Arc::new(FontData::from_owned(bytes)));
        if let Some(family) = fonts.families.get_mut(&FontFamily::Monospace) {
            family.insert(0, "skin-mono".into());
        }
    }
    if skin == Theme::Phantom {
        crate::phantom::add_font(&mut fonts);
    }
    ctx.set_fonts(fonts);
}

/// Font family with a bold face (falls back to the regular UI font).
pub fn bold_family() -> FontFamily {
    FontFamily::Name("skin-bold".into())
}

/// Ask fontconfig for a system font; only plain `.ttf`/`.otf` files are used.
fn system_font(pattern: &str) -> Option<Vec<u8>> {
    let out = Command::new("fc-match")
        .args(["-f", "%{file}", pattern])
        .output()
        .ok()?;
    let path = PathBuf::from(String::from_utf8(out.stdout).ok()?);
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    if ext != "ttf" && ext != "otf" {
        return None;
    }
    if fs::metadata(&path).ok()?.len() > 20 * 1024 * 1024 {
        return None;
    }
    fs::read(path).ok()
}

fn set_fg(visuals: &mut egui::Visuals, color: Color32) {
    for w in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        w.fg_stroke.color = color;
    }
}

pub fn palette_with_override(
    skin: Theme,
    dark: bool,
    custom: Option<&crate::active_theme::ActiveTheme>,
) -> Palette {
    let mut p = palette(skin, dark);
    let Some(active) = custom.filter(|t| t.use_custom_palette) else {
        return p;
    };
    let c = |s: &str, fallback: Color32| {
        crate::active_theme::parse_hex_color(s)
            .map(|[r, g, b]| Color32::from_rgb(r, g, b))
            .unwrap_or(fallback)
    };
    p.dark = active.color_mode == "dark";
    p.chrome = c(&active.palette.surface, p.chrome);
    p.menu_bar = c(&active.palette.surface_alt, p.menu_bar);
    p.panel_bg = p.menu_bar;
    p.menu_bg = p.menu_bar;
    p.status_bg = p.menu_bar;
    p.canvas_bg = c(&active.palette.canvas, p.canvas_bg);
    p.text = c(&active.palette.text, p.text);
    p.subtle = c(&active.palette.subtle, p.subtle);
    p.border = c(&active.palette.border, p.border);
    p.hover_border = p.border;
    p.sel_bg = c(&active.palette.accent, p.sel_bg);
    p.hover = p.sel_bg;
    p.menu_hl = p.sel_bg;
    p.sel_fg = c(&active.palette.accent_text, p.sel_fg);
    p.menu_hl_text = p.sel_fg;
    p.error = c(&active.palette.error, p.error);
    p.radius = active.palette.corner_radius;
    p
}

pub fn apply_visuals(ctx: &egui::Context, skin: Theme, dark: bool) {
    apply_visuals_with_palette(ctx, skin, palette(skin, dark));
}

pub fn apply_visuals_with_palette(ctx: &egui::Context, skin: Theme, p: Palette) {
    let mut visuals = if p.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let radius = CornerRadius::same(p.radius);
    visuals.override_text_color = None;
    set_fg(&mut visuals, p.text);
    visuals.panel_fill = p.chrome;
    visuals.window_fill = p.panel_bg;
    visuals.extreme_bg_color = p.canvas_bg;
    visuals.faint_bg_color = p.status_bg;
    visuals.selection.bg_fill = p.sel_bg;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.sel_fg);
    visuals.window_corner_radius =
        CornerRadius::same(if skin == Theme::Macos { 10 } else { p.radius });
    visuals.menu_corner_radius = radius;
    visuals.window_stroke = Stroke::new(1.0_f32, p.border);
    visuals.hyperlink_color = p.sel_bg;
    visuals.window_shadow = Shadow {
        offset: [0, 4],
        blur: 16,
        spread: 0,
        color: Color32::from_black_alpha(if p.dark { 120 } else { 50 }),
    };
    visuals.popup_shadow = Shadow {
        offset: [2, 3],
        blur: 6,
        spread: 0,
        color: Color32::from_black_alpha(if p.dark { 110 } else { 45 }),
    };
    for w in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        w.corner_radius = radius;
        w.expansion = 0.0;
    }
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    let wv = &mut visuals.widgets;
    let set = |w: &mut egui::style::WidgetVisuals, fill: u32, stroke: u32| {
        w.weak_bg_fill = rgb(fill);
        w.bg_fill = rgb(fill);
        w.bg_stroke = Stroke::new(1.0_f32, rgb(stroke));
    };
    match (skin, p.dark) {
        (Theme::Phantom, _) => {
            let panel = p.panel_bg;
            let border = Stroke::new(1.0_f32, p.border);
            let red_edge = Stroke::new(2.0_f32, p.border);
            wv.inactive.weak_bg_fill = panel;
            wv.inactive.bg_fill = panel;
            wv.inactive.bg_stroke = border;
            wv.hovered.weak_bg_fill = PHANTOM_RED_HOVER;
            wv.hovered.bg_fill = PHANTOM_RED_HOVER;
            wv.hovered.bg_stroke = red_edge;
            for w in [&mut wv.active, &mut wv.open] {
                w.weak_bg_fill = PHANTOM_RED;
                w.bg_fill = PHANTOM_RED;
                w.bg_stroke = red_edge;
            }
            for w in [&mut wv.hovered, &mut wv.active, &mut wv.open] {
                w.fg_stroke.color = Color32::WHITE;
            }
            visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
            visuals.window_stroke = Stroke::new(2.0_f32, p.border);
            visuals.window_shadow = Shadow {
                offset: [6, 6],
                blur: 0,
                spread: 0,
                color: p.sel_bg,
            };
            visuals.popup_shadow = Shadow::NONE;
        }
        (Theme::Luna, _) => {
            set(&mut wv.inactive, 0xF4F3EE, 0x003C74);
            set(&mut wv.hovered, 0xFFF1C9, 0xE5A92A);
            set(&mut wv.active, 0xE2DFD2, 0x003C74);
            set(&mut wv.open, 0xE2DFD2, 0x003C74);
        }
        (Theme::Macos, false) => {
            set(&mut wv.inactive, 0xFFFFFF, 0xC9C9CE);
            set(&mut wv.hovered, 0xF7F7F8, 0xB9B9BF);
            set(&mut wv.active, 0xE3E3E6, 0xB0B0B6);
            set(&mut wv.open, 0xE3E3E6, 0xB0B0B6);
        }
        (Theme::Macos, true) => {
            set(&mut wv.inactive, 0x5A5A5E, 0x5A5A5E);
            set(&mut wv.hovered, 0x68686C, 0x68686C);
            set(&mut wv.active, 0x7A7A7E, 0x7A7A7E);
            set(&mut wv.open, 0x7A7A7E, 0x7A7A7E);
        }
        (_, false) => {
            set(&mut wv.inactive, 0xE1E1E1, 0xADADAD);
            set(&mut wv.hovered, 0xE5F1FB, 0x0078D7);
            set(&mut wv.active, 0xCCE4F7, 0x005499);
            set(&mut wv.open, 0xCCE4F7, 0x005499);
        }
        (_, true) => {
            set(&mut wv.inactive, 0x333333, 0x5A5A5A);
            set(&mut wv.hovered, 0x454545, 0x7A7A7A);
            set(&mut wv.active, 0x666666, 0x8A8A8A);
            set(&mut wv.open, 0x666666, 0x8A8A8A);
        }
    }
    ctx.set_visuals(visuals);
    let size = ui_text_size(skin);
    ctx.style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(if skin == Theme::Macos { 8.0 } else { 6.0 }, 4.0);
        style.spacing.button_padding = egui::vec2(10.0, 3.0);
        style.spacing.interact_size.y = 22.0;
        style.interaction.selectable_labels = false;
        for (text_style, font) in style.text_styles.iter_mut() {
            match text_style {
                TextStyle::Body | TextStyle::Button => font.size = size,
                TextStyle::Small => font.size = size - 2.0,
                TextStyle::Heading => font.size = size + 3.0,
                _ => {}
            }
        }
    });
}

/// Style of the top-level menu titles (used in Luna skin).
pub fn menu_bar_style(skin: Theme, dark: bool) -> StyleModifier {
    let p = palette(skin, dark);
    StyleModifier::from(move |style: &mut Style| {
        egui::containers::menu::menu_style(style);
        style.spacing.button_padding = egui::vec2(6.0, 2.0);
        style.spacing.item_spacing.x = 0.0;
        let w = &mut style.visuals.widgets;
        for v in [&mut w.hovered, &mut w.open, &mut w.active] {
            v.weak_bg_fill = p.menu_hl;
            v.bg_fill = p.menu_hl;
            v.bg_stroke = Stroke::NONE;
            v.fg_stroke.color = p.menu_hl_text;
            v.corner_radius = CornerRadius::same(0);
        }
        w.inactive.fg_stroke.color = p.text;
    })
}

/// Style of drop-down menus (popups).
pub fn menu_popup_style(skin: Theme, dark: bool) -> StyleModifier {
    let p = palette(skin, dark);
    StyleModifier::from(move |style: &mut Style| {
        egui::containers::menu::menu_style(style);
        style.visuals.window_fill = p.menu_bg;
        style.visuals.window_stroke = edge(p);
        style.visuals.menu_corner_radius =
            CornerRadius::same(if skin == Theme::Macos { 7 } else { 0 });
        style.spacing.menu_margin = match skin {
            Theme::Macos => egui::Margin::symmetric(5, 5),
            Theme::Luna => egui::Margin::same(2),
            _ => egui::Margin::symmetric(2, 3),
        };
        style.spacing.button_padding = match skin {
            Theme::Macos => egui::vec2(9.0, 2.0),
            _ => egui::vec2(18.0, 3.0),
        };
        style.spacing.item_spacing.y = 0.0;
        style.spacing.menu_width = 200.0;
        let w = &mut style.visuals.widgets;
        for v in [&mut w.hovered, &mut w.open, &mut w.active] {
            v.weak_bg_fill = p.menu_hl;
            v.bg_fill = p.menu_hl;
            v.bg_stroke = Stroke::NONE;
            v.fg_stroke.color = p.menu_hl_text;
            v.corner_radius = CornerRadius::same(if skin == Theme::Macos { 4 } else { 0 });
        }
        w.inactive.fg_stroke.color = p.text;
        w.noninteractive.fg_stroke.color = p.text;
        w.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_palettes_only_where_supported() {
        assert!(palette(Theme::Windows10, true).dark);
        assert!(palette(Theme::Macos, true).dark);
        assert!(!palette(Theme::Luna, true).dark, "XP had no dark mode");
        assert!(!palette(Theme::Windows10, false).dark);
    }

    #[test]
    fn skins_are_not_just_recolours() {
        let ten = palette(Theme::Windows10, false);
        let luna = palette(Theme::Luna, false);
        let mac = palette(Theme::Macos, false);
        assert_ne!(ten.menu_bar, luna.menu_bar);
        assert_ne!(ten.radius, mac.radius);
        assert_ne!(luna.menu_hl, ten.menu_hl);
        assert_ne!(ten.canvas_bg, mac.canvas_bg);
    }

    #[test]
    fn phantom_palette_matches_spec() {
        let dark = palette(Theme::Phantom, true);
        assert!(dark.dark && dark.phantom);
        assert_eq!(dark.chrome, rgb(0x0A0A0C));
        assert_eq!(dark.panel_bg, rgb(0x141418));
        assert_eq!(dark.border, rgb(0xFFFFFF));
        assert_eq!(dark.sel_bg, rgb(0xD90416));
        assert_eq!(dark.hover, rgb(0xFF1F33));
        assert_eq!(dark.text, rgb(0xFFFFFF));
        assert_eq!(dark.subtle, rgb(0xB8B8C0));
        let light = palette(Theme::Phantom, false);
        assert!(!light.dark);
        assert_eq!(light.chrome, rgb(0xF5F5F5));
        assert_eq!(light.panel_bg, rgb(0xFFFFFF));
        assert_eq!(light.border, rgb(0x0A0A0C));
        assert_eq!(light.sel_bg, rgb(0xD90416));
        assert_eq!(light.text, rgb(0x0A0A0C));
        assert_eq!(light.subtle, rgb(0x4A4A52));
        assert_eq!(dark.radius, 0);
        assert_eq!(light.radius, 0);
        assert!(supports_dark(Theme::Phantom));
    }

    #[test]
    fn phantom_visuals_are_square_with_red_selection() {
        for dark in [true, false] {
            let ctx = egui::Context::default();
            apply_visuals(&ctx, Theme::Phantom, dark);
            let v = ctx.style().visuals.clone();
            assert_eq!(v.window_corner_radius, CornerRadius::ZERO);
            assert_eq!(v.menu_corner_radius, CornerRadius::ZERO);
            assert_eq!(v.widgets.inactive.corner_radius, CornerRadius::ZERO);
            assert_eq!(v.widgets.active.corner_radius, CornerRadius::ZERO);
            assert_eq!(v.selection.bg_fill, rgb(0xD90416));
            assert_eq!(v.widgets.active.bg_fill, rgb(0xD90416));
            assert_eq!(v.widgets.active.fg_stroke.color, Color32::WHITE);
            assert_eq!(v.panel_fill, palette(Theme::Phantom, dark).chrome);
        }
    }
}
