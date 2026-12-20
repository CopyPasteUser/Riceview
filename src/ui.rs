//! Minimal RiceView application shell (Task 1 scaffold).
//! Full image loading, viewport math and three distinct skins follow in Tasks 2-4.
use crate::{
    config::{self, Appearance, Settings, Theme},
    i18n::{Lang, tr},
    skin, system_scheme,
};
use eframe::egui;
use std::path::PathBuf;

pub struct RiceviewApp {
    pub settings: Settings,
    pub lang: Lang,
    pub skin: Theme,
    pub dark: bool,
    system_dark: Option<bool>,
    _scheme_watcher: system_scheme::Watcher,
    initial_file: Option<PathBuf>,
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
        skin::load_fonts(ctx, skin);
        let system_dark = system_scheme::current();
        let dark = Self::compute_dark(skin, settings.appearance, system_dark, ctx);
        skin::apply_visuals(ctx, skin, dark);
        Self {
            settings,
            lang,
            skin,
            dark,
            system_dark,
            _scheme_watcher: system_scheme::Watcher::start(ctx.clone()),
            initial_file: file,
        }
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

    fn poll_system_scheme(&mut self, ctx: &egui::Context) {
        if let Some(dark) = self._scheme_watcher.take_change() {
            self.system_dark = Some(dark);
            let next =
                Self::compute_dark(self.skin, self.settings.appearance, self.system_dark, ctx);
            if next != self.dark {
                self.dark = next;
                skin::apply_visuals(ctx, self.skin, self.dark);
            }
        }
    }
}

impl eframe::App for RiceviewApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_system_scheme(ctx);
        let p = skin::palette(self.skin, self.dark);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(p.canvas_bg))
            .show(ctx, |ui| {
                ui.centered_and_justified(|ui| {
                    let message = if let Some(path) = &self.initial_file {
                        path.display().to_string()
                    } else {
                        self.t("Open an image to view it here.").to_owned()
                    };
                    ui.label(egui::RichText::new(message).color(p.subtle));
                });
            });
    }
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
        for theme in Theme::OFFERED {
            if !crate::i18n::has_german(theme.label()) {
                missing.push(theme.label().to_owned());
            }
        }
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "untranslated: {missing:?}");
    }
}
