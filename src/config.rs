//! Settings (`~/.config/riceview/config.toml`) and rice/skin selection.
use serde::{Deserialize, Serialize};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Theme {
    /// Follow the active RiceBowl rice.
    #[default]
    System,
    Windows10,
    Luna,
    Macos,
    /// Original noir-comic skin.
    Phantom,
}

impl Theme {
    pub const OFFERED: [Self; 5] = [
        Self::System,
        Self::Windows10,
        Self::Luna,
        Self::Macos,
        Self::Phantom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System (follow rice)",
            Self::Windows10 => "Windows 10",
            Self::Luna => "Luna",
            Self::Macos => "Mac",
            Self::Phantom => "Phantom",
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
            "phantom" | "noir" | "noir-comic" => Some(Self::Phantom),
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
/// 2. Live RiceBowl selection file `<config>/ricebowl/recipes/.active-recipe`.
/// 3. Live `base_theme` from `RICEBOWL_RICEFIELD_THEME_FILE` (updated on runtime switches).
/// 4. Fallback `RICEBOWL_DE_RECIPE` (exported at login; may be stale after a runtime switch).
pub fn detect_rice() -> Option<Theme> {
    for key in ["RICEBOWL_RICE", "RICEBOWL_THEME"] {
        if let Ok(val) = env::var(key)
            && let Some(theme) = Theme::parse(&val).filter(|t| *t != Theme::System)
        {
            return Some(theme);
        }
    }
    if let Some(active) = crate::active_theme::load()
        && let Some(theme) = Theme::parse(&active.base_theme).filter(|t| *t != Theme::System)
    {
        return Some(theme);
    }
    detect_rice_from(
        |key| env::var(key).ok(),
        |path| fs::read_to_string(path).ok(),
        || active_recipe_path().and_then(|path| read_active_recipe_file(&path)),
    )
}

pub fn detect_rice_from(
    var: impl Fn(&str) -> Option<String>,
    read: impl Fn(&str) -> Option<String>,
    active_recipe: impl Fn() -> Option<String>,
) -> Option<Theme> {
    for key in ["RICEBOWL_RICE", "RICEBOWL_THEME"] {
        if let Some(theme) = var(key)
            .and_then(|v| Theme::parse(&v))
            .filter(|t| *t != Theme::System)
        {
            return Some(theme);
        }
    }
    if let Some(theme) = active_recipe().and_then(|text| parse_active_recipe(&text)) {
        return Some(theme);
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

/// Largest accepted size of the RiceBowl selection file.
const ACTIVE_RECIPE_MAX_BYTES: u64 = 2048;

/// `$XDG_CONFIG_HOME/ricebowl/recipes/.active-recipe` (XDG only when absolute).
pub fn active_recipe_path() -> Option<PathBuf> {
    let base = match env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        Some(xdg) if PathBuf::from(&xdg).is_absolute() => PathBuf::from(xdg),
        _ => PathBuf::from(env::var_os("HOME").filter(|v| !v.is_empty())?).join(".config"),
    };
    Some(base.join("ricebowl/recipes/.active-recipe"))
}

/// Read the selection file only if it is a plain, private, small file owned
/// by the current user; anything else is ignored.
pub fn read_active_recipe_file(path: &Path) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let meta = fs::symlink_metadata(path).ok()?;
    // SAFETY: geteuid has no preconditions and cannot fail.
    let euid = unsafe { libc::geteuid() };
    if !meta.file_type().is_file()
        || meta.uid() != euid
        || meta.mode() & 0o077 != 0
        || meta.len() > ACTIVE_RECIPE_MAX_BYTES
    {
        return None;
    }
    fs::read_to_string(path).ok()
}

/// Strictly extract `"active":"<id>"` from the selection JSON and map the id
/// to a skin. Unknown ids and malformed content give `None`.
pub fn parse_active_recipe(text: &str) -> Option<Theme> {
    let text = text.trim();
    if text.len() as u64 > ACTIVE_RECIPE_MAX_BYTES || !text.starts_with('{') || !text.ends_with('}')
    {
        return None;
    }
    const KEY: &str = "\"active\"";
    if text.matches(KEY).count() != 1 {
        return None;
    }
    let rest = text[text.find(KEY)? + KEY.len()..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start().strip_prefix('"')?;
    let id = &rest[..rest.find('"')?];
    let mut chars = id.chars();
    let valid = (2..=32).contains(&id.len())
        && chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !valid {
        return None;
    }
    match id {
        "win10" => Some(Theme::Windows10),
        "xp-luna-columns" | "xp-luna" => Some(Theme::Luna),
        "meridian" => Some(Theme::Macos),
        "phantom" => Some(Theme::Phantom),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Language {
    #[default]
    Auto,
    English,
    German,
    Romanian,
    French,
    Spanish,
    Italian,
    Portuguese,
    Dutch,
    Polish,
}

impl Language {
    pub const ALL: [Self; 10] = [
        Self::Auto,
        Self::English,
        Self::German,
        Self::Romanian,
        Self::French,
        Self::Spanish,
        Self::Italian,
        Self::Portuguese,
        Self::Dutch,
        Self::Polish,
    ];

    pub const fn native_label(self) -> &'static str {
        match self {
            Self::Auto => "Automatic",
            Self::English => "English",
            Self::German => "Deutsch",
            Self::Romanian => "Română",
            Self::French => "Français",
            Self::Spanish => "Español",
            Self::Italian => "Italiano",
            Self::Portuguese => "Português",
            Self::Dutch => "Nederlands",
            Self::Polish => "Polski",
        }
    }

    pub const fn is_partial(self) -> bool {
        matches!(
            self,
            Self::French
                | Self::Spanish
                | Self::Italian
                | Self::Portuguese
                | Self::Dutch
                | Self::Polish
        )
    }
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
        assert_eq!(detect_rice_from(none, |_| None, || None), None);

        // Fallback to RICEBOWL_DE_RECIPE when no live file is present.
        let recipe = |k: &str| (k == "RICEBOWL_DE_RECIPE").then(|| "meridian".to_owned());
        assert_eq!(
            detect_rice_from(recipe, |_| None, || None),
            Some(Theme::Macos)
        );

        // Live RICEBOWL_RICEFIELD_THEME_FILE beats stale RICEBOWL_DE_RECIPE.
        let live_and_stale = |k: &str| match k {
            "RICEBOWL_RICEFIELD_THEME_FILE" => Some("/run/ricefield.toml".to_owned()),
            "RICEBOWL_DE_RECIPE" => Some("meridian".to_owned()),
            _ => None,
        };
        assert_eq!(
            detect_rice_from(
                live_and_stale,
                |_| Some("name = \"RiceBowl: Luna\"\nbase_theme = \"xp-luna\"\n".to_owned()),
                || None
            ),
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
            detect_rice_from(
                explicit,
                |_| Some("base_theme = \"xp-luna\"\n".to_owned()),
                || None
            ),
            Some(Theme::Windows10)
        );

        // Unknown live base_theme falls back to RICEBOWL_DE_RECIPE.
        assert_eq!(
            detect_rice_from(
                live_and_stale,
                |_| Some("base_theme = \"unknown\"\n".to_owned()),
                || None
            ),
            Some(Theme::Macos)
        );

        // Unknown recipe yields None.
        let custom = |k: &str| (k == "RICEBOWL_DE_RECIPE").then(|| "my-custom".to_owned());
        assert_eq!(detect_rice_from(custom, |_| None, || None), None);
    }

    #[test]
    fn phantom_names_and_offering() {
        for name in ["phantom", "Noir", "noir-comic", "noir comic"] {
            assert_eq!(Theme::parse(name), Some(Theme::Phantom), "{name}");
        }
        assert!(Theme::OFFERED.contains(&Theme::Phantom));
        assert_eq!(Theme::Phantom.label(), "Phantom");
        let settings = Settings {
            theme: Theme::Phantom,
            ..Settings::default()
        };
        let text = toml::to_string_pretty(&settings).unwrap();
        assert!(text.contains("theme = \"phantom\""));
        assert_eq!(toml::from_str::<Settings>(&text).unwrap(), settings);
    }

    #[test]
    fn active_recipe_maps_ids() {
        let doc = |id: &str| {
            format!(
                "{{\"schema_version\":2,\"active\":\"{id}\",\"previous\":\"phantom\",\"active_sha256\":\"ab\"}}"
            )
        };
        assert_eq!(parse_active_recipe(&doc("phantom")), Some(Theme::Phantom));
        assert_eq!(parse_active_recipe(&doc("win10")), Some(Theme::Windows10));
        assert_eq!(
            parse_active_recipe(&doc("xp-luna-columns")),
            Some(Theme::Luna)
        );
        assert_eq!(parse_active_recipe(&doc("xp-luna")), Some(Theme::Luna));
        assert_eq!(parse_active_recipe(&doc("meridian")), Some(Theme::Macos));
        assert_eq!(parse_active_recipe(&doc("my-custom")), None);
        assert_eq!(parse_active_recipe(&doc("Phantom")), None);
        assert_eq!(
            parse_active_recipe(
                "{\"schema_version\":1,\"active\":\"phantom\",\"previous\":\"win10\"}"
            ),
            Some(Theme::Phantom)
        );
        assert_eq!(parse_active_recipe("not json"), None);
        assert_eq!(parse_active_recipe("{\"active\":phantom}"), None);
        assert_eq!(
            parse_active_recipe("{\"active\":\"win10\",\"active\":\"phantom\"}"),
            None
        );
    }

    #[test]
    fn active_recipe_beats_profile_and_stale_recipe_but_not_env() {
        let vars = |k: &str| match k {
            "RICEBOWL_RICEFIELD_THEME_FILE" => Some("/run/ricefield.toml".to_owned()),
            "RICEBOWL_DE_RECIPE" => Some("meridian".to_owned()),
            _ => None,
        };
        let profile = |_: &str| Some("base_theme = \"win7\"\n".to_owned());
        let active = || Some("{\"active\":\"phantom\"}".to_owned());
        assert_eq!(
            detect_rice_from(vars, profile, active),
            Some(Theme::Phantom)
        );
        let explicit = |k: &str| match k {
            "RICEBOWL_RICE" => Some("win10".to_owned()),
            _ => vars(k),
        };
        assert_eq!(
            detect_rice_from(explicit, profile, active),
            Some(Theme::Windows10)
        );
        // Unusable file falls through to the profile, then the recipe variable.
        let bad = || Some("garbage".to_owned());
        let luna_profile = |_: &str| Some("base_theme = \"xp-luna\"\n".to_owned());
        assert_eq!(detect_rice_from(vars, luna_profile, bad), Some(Theme::Luna));
        assert_eq!(detect_rice_from(vars, |_| None, bad), Some(Theme::Macos));
    }

    #[test]
    fn active_recipe_file_safety_checks() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let dir = std::env::temp_dir().join(format!("riceview-active-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let write = |name: &str, body: &str, mode: u32| {
            let path = dir.join(name);
            fs::write(&path, body).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
            path
        };
        let body = "{\"active\":\"phantom\"}";
        let ok = write("ok", body, 0o600);
        assert_eq!(read_active_recipe_file(&ok).as_deref(), Some(body));
        assert_eq!(read_active_recipe_file(&write("open", body, 0o644)), None);
        let big = format!("{body}{}", " ".repeat(3000));
        assert_eq!(read_active_recipe_file(&write("big", &big, 0o600)), None);
        let link = dir.join("link");
        symlink(&ok, &link).unwrap();
        assert_eq!(read_active_recipe_file(&link), None);
        assert_eq!(read_active_recipe_file(&dir.join("missing")), None);
        let _ = fs::remove_dir_all(&dir);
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
