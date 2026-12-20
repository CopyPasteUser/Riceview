//! Settings (`~/.config/riceview/config.toml`) and rice/skin selection.
use serde::{Deserialize, Serialize};
use std::{env, fs, io, path::PathBuf};

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Theme {
    /// Follow the active RiceBowl rice.
    #[default]
    System,
    Windows10,
    Luna,
    Macos,
}

impl Theme {
    pub const OFFERED: [Self; 4] = [Self::System, Self::Windows10, Self::Luna, Self::Macos];

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System (follow rice)",
            Self::Windows10 => "Windows 10",
            Self::Luna => "Luna",
            Self::Macos => "Mac",
        }
    }

    /// Parse rice or skin names; unknown names return `None`.
    pub fn parse(name: &str) -> Option<Self> {
        match name
            .trim()
            .to_ascii_lowercase()
            .replace(['_', ' '], "-")
            .as_str()
        {
            "system" | "default" => Some(Self::System),
            "windows10" | "windows-10" | "win10" | "10" | "cobalt" => Some(Self::Windows10),
            "xp" | "xp-luna" | "windows-xp" | "windowsxp" | "luna" => Some(Self::Luna),
            "macos" | "mac-os" | "mac" | "macrice" | "meridian" => Some(Self::Macos),
            _ => None,
        }
    }

    /// Resolve `System` to a concrete skin using the detected rice. Without a
    /// recognised rice the neutral Windows 10 chrome is used.
    pub fn resolve(self, detected: Option<Self>) -> Self {
        match self {
            Self::System => detected
                .filter(|t| *t != Self::System)
                .unwrap_or(Self::Windows10),
            concrete => concrete,
        }
    }
}

/// Detect the active RiceBowl rice:
/// 1. Explicit overrides `RICEBOWL_RICE` / `RICEBOWL_THEME`.
/// 2. Live `base_theme` from `RICEBOWL_RICEFIELD_THEME_FILE` (updated on runtime switches).
/// 3. Fallback `RICEBOWL_DE_RECIPE` (exported at login; may be stale after a runtime switch).
pub fn detect_rice() -> Option<Theme> {
    detect_rice_from(
        |key| env::var(key).ok(),
        |path| fs::read_to_string(path).ok(),
    )
}

pub fn detect_rice_from(
    var: impl Fn(&str) -> Option<String>,
    read: impl Fn(&str) -> Option<String>,
) -> Option<Theme> {
    for key in ["RICEBOWL_RICE", "RICEBOWL_THEME"] {
        if let Some(theme) = var(key)
            .and_then(|v| Theme::parse(&v))
            .filter(|t| *t != Theme::System)
        {
            return Some(theme);
        }
    }
    if let Some(theme) = var("RICEBOWL_RICEFIELD_THEME_FILE")
        .and_then(|file| read(&file))
        .and_then(|source| {
            source.lines().find_map(|line| {
                let (key, value) = line.split_once('=')?;
                (key.trim() == "base_theme")
                    .then(|| Theme::parse(value.trim().trim_matches('"')))
                    .flatten()
                    .filter(|t| *t != Theme::System)
            })
        })
    {
        return Some(theme);
    }
    var("RICEBOWL_DE_RECIPE")
        .and_then(|v| Theme::parse(&v))
        .filter(|t| *t != Theme::System)
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Language {
    #[default]
    Auto,
    English,
    German,
}

/// Light or dark chrome. `Auto` follows the desktop via `system_scheme`.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Appearance {
    #[default]
    Auto,
    Light,
    Dark,
}

/// An explicit Light/Dark choice wins; Automatic follows the desktop value.
pub fn resolve_dark(
    appearance: Appearance,
    system: Option<bool>,
    fallback: impl FnOnce() -> bool,
) -> bool {
    match appearance {
        Appearance::Light => false,
        Appearance::Dark => true,
        Appearance::Auto => system.unwrap_or_else(fallback),
    }
}

/// Desktop dark preference from the environment; `None` when it says nothing.
pub fn env_prefers_dark(var: impl Fn(&str) -> Option<String>) -> Option<bool> {
    if let Some(scheme) = var("RICEBOWL_COLOR_SCHEME").filter(|v| !v.trim().is_empty()) {
        let scheme = scheme.trim().to_ascii_lowercase();
        return Some(scheme == "prefer-dark" || scheme == "dark");
    }
    var("GTK_THEME")
        .filter(|v| !v.is_empty())
        .map(|v| {
            v.to_ascii_lowercase().ends_with(":dark") || v.to_ascii_lowercase().ends_with("-dark")
        })
        .filter(|dark| *dark)
}

pub const CONFIG_VERSION: u32 = 1;
pub const SLIDESHOW_MIN_SECS: u32 = 1;
pub const SLIDESHOW_MAX_SECS: u32 = 60;
pub const SLIDESHOW_DEFAULT_SECS: u32 = 5;
pub const MAX_RECENT: usize = 10;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Settings {
    pub config_version: u32,
    pub theme: Theme,
    pub language: Language,
    pub appearance: Appearance,
    /// Slideshow interval in seconds (1..=60).
    pub slideshow_secs: u32,
    pub show_info: bool,
    /// Meridian skin: thumbnail sidebar visible.
    pub show_sidebar: bool,
    pub recent: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            config_version: CONFIG_VERSION,
            theme: Theme::System,
            language: Language::Auto,
            appearance: Appearance::Auto,
            slideshow_secs: SLIDESHOW_DEFAULT_SECS,
            show_info: false,
            show_sidebar: true,
            recent: Vec::new(),
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        let Ok(path) = config_file() else {
            return Self::default();
        };
        fs::read_to_string(path)
            .ok()
            .and_then(|text| Self::parse(&text))
            .unwrap_or_default()
    }

    /// Parse a settings file; `None` when it is not valid TOML.
    pub fn parse(text: &str) -> Option<Self> {
        let table: toml::Table = toml::from_str(text).ok()?;
        let mut settings: Self = table.try_into().ok()?;
        settings.config_version = CONFIG_VERSION;
        Some(settings.sanitized())
    }

    fn sanitized(mut self) -> Self {
        self.slideshow_secs = self
            .slideshow_secs
            .clamp(SLIDESHOW_MIN_SECS, SLIDESHOW_MAX_SECS);
        self.recent.truncate(MAX_RECENT);
        self
    }

    pub fn save(&self) -> io::Result<()> {
        let path = config_file()?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let text = toml::to_string_pretty(self).map_err(io::Error::other)?;
        fs::write(path, text)
    }
}

pub fn config_file() -> io::Result<PathBuf> {
    if let Some(base) = env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        let base = PathBuf::from(base);
        if base.is_absolute() {
            return Ok(base.join("riceview/config.toml"));
        }
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "XDG_CONFIG_HOME must be absolute",
        ));
    }
    let home = env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))?;
    Ok(PathBuf::from(home).join(".config/riceview/config.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rice_names_map_to_skins() {
        assert_eq!(Theme::parse("cobalt"), Some(Theme::Windows10));
        assert_eq!(Theme::parse("Win10"), Some(Theme::Windows10));
        assert_eq!(Theme::parse("xp-luna"), Some(Theme::Luna));
        assert_eq!(Theme::parse("Luna"), Some(Theme::Luna));
        assert_eq!(Theme::parse("meridian"), Some(Theme::Macos));
        assert_eq!(Theme::parse("macrice"), Some(Theme::Macos));
        assert_eq!(Theme::parse("unknown-rice"), None);
    }

    #[test]
    fn system_follows_the_detected_rice() {
        assert_eq!(Theme::System.resolve(Some(Theme::Macos)), Theme::Macos);
        assert_eq!(Theme::System.resolve(Some(Theme::Luna)), Theme::Luna);
        assert_eq!(Theme::System.resolve(None), Theme::Windows10);
        assert_eq!(Theme::Luna.resolve(Some(Theme::Macos)), Theme::Luna);
    }

    #[test]
    fn live_profile_beats_stale_de_recipe_and_explicit_beats_both() {
        let none = |_: &str| None;
        assert_eq!(detect_rice_from(none, |_| None), None);

        // Fallback to RICEBOWL_DE_RECIPE when no live file is present.
        let recipe = |k: &str| (k == "RICEBOWL_DE_RECIPE").then(|| "meridian".to_owned());
        assert_eq!(detect_rice_from(recipe, |_| None), Some(Theme::Macos));

        // Live RICEBOWL_RICEFIELD_THEME_FILE beats stale RICEBOWL_DE_RECIPE.
        let live_and_stale = |k: &str| match k {
            "RICEBOWL_RICEFIELD_THEME_FILE" => Some("/run/ricefield.toml".to_owned()),
            "RICEBOWL_DE_RECIPE" => Some("meridian".to_owned()),
            _ => None,
        };
        assert_eq!(
            detect_rice_from(live_and_stale, |_| Some(
                "name = \"RiceBowl: Luna\"\nbase_theme = \"xp-luna\"\n".to_owned()
            )),
            Some(Theme::Luna)
        );

        // Explicit RICEBOWL_RICE beats both live file and RICEBOWL_DE_RECIPE.
        let explicit = |k: &str| match k {
            "RICEBOWL_RICE" => Some("win10".to_owned()),
            "RICEBOWL_RICEFIELD_THEME_FILE" => Some("/run/ricefield.toml".to_owned()),
            "RICEBOWL_DE_RECIPE" => Some("meridian".to_owned()),
            _ => None,
        };
        assert_eq!(
            detect_rice_from(explicit, |_| Some("base_theme = \"xp-luna\"\n".to_owned())),
            Some(Theme::Windows10)
        );

        // Unknown live base_theme falls back to RICEBOWL_DE_RECIPE.
        assert_eq!(
            detect_rice_from(live_and_stale, |_| Some(
                "base_theme = \"unknown\"\n".to_owned()
            )),
            Some(Theme::Macos)
        );

        // Unknown recipe yields None.
        let custom = |k: &str| (k == "RICEBOWL_DE_RECIPE").then(|| "my-custom".to_owned());
        assert_eq!(detect_rice_from(custom, |_| None), None);
    }

    #[test]
    fn settings_round_trip_and_sanitize() {
        let settings = Settings {
            theme: Theme::Luna,
            slideshow_secs: 10,
            show_info: true,
            show_sidebar: false,
            recent: vec!["/a.png".into()],
            ..Settings::default()
        };
        let text = toml::to_string_pretty(&settings).unwrap();
        assert_eq!(toml::from_str::<Settings>(&text).unwrap(), settings);
        let partial = Settings::parse("slideshow_secs = 999\n").unwrap();
        assert_eq!(partial.slideshow_secs, SLIDESHOW_MAX_SECS);
        let zero = Settings::parse("slideshow_secs = 0\n").unwrap();
        assert_eq!(zero.slideshow_secs, SLIDESHOW_MIN_SECS);
        assert_eq!(Settings::parse("this is = = not toml"), None);
    }

    #[test]
    fn explicit_appearance_beats_system() {
        assert!(!resolve_dark(Appearance::Light, Some(true), || true));
        assert!(resolve_dark(Appearance::Dark, Some(false), || false));
        assert!(resolve_dark(Appearance::Auto, Some(true), || false));
        assert!(!resolve_dark(Appearance::Auto, Some(false), || true));
        assert!(resolve_dark(Appearance::Auto, None, || true));
    }

    #[test]
    fn dark_preference_from_environment() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |k: &str| {
                pairs
                    .iter()
                    .find(|(key, _)| *key == k)
                    .map(|(_, v)| (*v).to_owned())
            }
        };
        assert_eq!(env_prefers_dark(env(&[])), None);
        assert_eq!(
            env_prefers_dark(env(&[("RICEBOWL_COLOR_SCHEME", "prefer-dark")])),
            Some(true)
        );
        assert_eq!(
            env_prefers_dark(env(&[
                ("RICEBOWL_COLOR_SCHEME", "default"),
                ("GTK_THEME", "Adwaita:dark")
            ])),
            Some(false)
        );
        assert_eq!(
            env_prefers_dark(env(&[("GTK_THEME", "Adwaita:dark")])),
            Some(true)
        );
        assert_eq!(env_prefers_dark(env(&[("GTK_THEME", "Adwaita")])), None);
    }
}
