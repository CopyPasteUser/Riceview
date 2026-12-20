//! Tiny string table: English text is the key, German is looked up.
//! German uses the formal "Sie".
use crate::config::Language;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Lang {
    En,
    De,
}

impl Lang {
    pub fn resolve(setting: Language) -> Self {
        Self::resolve_with(setting, |k| std::env::var(k).ok())
    }

    pub fn resolve_with(setting: Language, var: impl Fn(&str) -> Option<String>) -> Self {
        match setting {
            Language::English => Self::En,
            Language::German => Self::De,
            Language::Auto => {
                let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
                    .iter()
                    .find_map(|k| var(k).filter(|v| !v.is_empty()))
                    .unwrap_or_default();
                if locale.to_ascii_lowercase().starts_with("de") {
                    Self::De
                } else {
                    Self::En
                }
            }
        }
    }
}

/// Translate an English UI string; unknown strings fall back to English.
pub fn tr(lang: Lang, key: &str) -> &str {
    if lang == Lang::En {
        return key;
    }
    German
        .iter()
        .find(|(en, _)| *en == key)
        .map_or(key, |(_, de)| de)
}

/// Format a keyboard shortcut label for display in English or German.
pub fn shortcut_label(shortcut: &str, german: bool) -> String {
    if !german {
        return shortcut.to_owned();
    }
    shortcut
        .replace("Ctrl", "Strg")
        .replace("Shift", "Umschalt")
        .replace("Del", "Entf")
}

/// Whether a German entry exists (used by tests to catch missing strings).
pub fn has_german(key: &str) -> bool {
    German.iter().any(|(en, _)| *en == key)
}

#[allow(non_upper_case_globals)]
static German: &[(&str, &str)] = &[
    ("File", "Datei"),
    ("View", "Ansicht"),
    ("Image", "Bild"),
    ("Help", "Hilfe"),
    ("Open...", "Öffnen..."),
    ("Open", "Öffnen"),
    ("Open image", "Bild öffnen"),
    ("Recent files", "Zuletzt verwendet"),
    ("(none)", "(keine)"),
    ("Save rotated...", "Gedreht speichern..."),
    ("Save rotated", "Gedreht speichern"),
    ("Saved rotated image.", "Gedrehtes Bild wurde gespeichert."),
    (
        "Rotate the image first to save it.",
        "Drehen Sie das Bild zuerst, um es zu speichern.",
    ),
    (
        "Saving rotated images is not supported for SVG or GIF.",
        "Gedrehtes Speichern wird für SVG oder GIF nicht unterstützt.",
    ),
    ("Quit", "Beenden"),
    ("Previous image", "Vorheriges Bild"),
    ("Next image", "Nächstes Bild"),
    ("First image", "Erstes Bild"),
    ("Last image", "Letztes Bild"),
    ("Previous", "Zurück"),
    ("Next", "Weiter"),
    ("Zoom in", "Vergrößern"),
    ("Zoom out", "Verkleinern"),
    ("Fit to window", "An Fenster anpassen"),
    ("Actual size (100%)", "Originalgröße (100 %)"),
    ("Rotate left", "Nach links drehen"),
    ("Rotate right", "Nach rechts drehen"),
    ("Rotate 180°", "Um 180° drehen"),
    ("Fullscreen", "Vollbild"),
    ("Exit fullscreen", "Vollbild beenden"),
    ("Slideshow", "Diashow"),
    ("Start slideshow", "Diashow starten"),
    ("Stop slideshow", "Diashow stoppen"),
    ("Slideshow interval", "Diashow-Intervall"),
    ("seconds", "Sekunden"),
    ("Info", "Info"),
    ("Image info", "Bildinformationen"),
    ("Thumbnails", "Miniaturansichten"),
    ("Toggle thumbnails", "Miniaturansichten ein-/ausblenden"),
    ("Skin", "Darstellung"),
    ("Appearance", "Erscheinungsbild"),
    (
        "Automatic (follow desktop)",
        "Automatisch (folgt dem Desktop)",
    ),
    ("Light", "Hell"),
    ("Dark", "Dunkel"),
    ("Language", "Sprache"),
    ("Automatic", "Automatisch"),
    ("English", "Englisch"),
    ("German", "Deutsch"),
    ("Windows 10", "Windows 10"),
    ("Luna", "Luna"),
    ("Mac", "Mac"),
    ("Phantom", "Phantom"),
    ("System (follow rice)", "System (folgt dem Rice)"),
    ("About RiceView", "Über RiceView"),
    ("Keyboard shortcuts", "Tastenkürzel"),
    ("Settings", "Einstellungen"),
    ("More", "Mehr"),
    ("Close", "Schließen"),
    ("Cancel", "Abbrechen"),
    ("OK", "OK"),
    ("Error", "Fehler"),
    ("Folder", "Ordner"),
    ("Up", "Nach oben"),
    ("File name", "Dateiname"),
    ("Format", "Format"),
    ("Dimensions", "Abmessungen"),
    ("File size", "Dateigröße"),
    ("Zoom", "Zoom"),
    ("Rotation", "Drehung"),
    ("Date taken", "Aufnahmedatum"),
    ("Camera", "Kamera"),
    ("No image open", "Kein Bild geöffnet"),
    (
        "Open an image to view it here.",
        "Öffnen Sie ein Bild, um es hier anzuzeigen.",
    ),
    (
        "Drop an image file or click Open.",
        "Ziehen Sie eine Bilddatei hierher oder klicken Sie auf Öffnen.",
    ),
    ("Could not open image", "Bild konnte nicht geöffnet werden"),
    (
        "Could not save image",
        "Bild konnte nicht gespeichert werden",
    ),
    (
        "A small riceable image viewer for RiceBowl.",
        "Ein kleiner, riceable Bildbetrachter für RiceBowl.",
    ),
    (
        "The Luna skin has no dark variant, like Windows XP.",
        "Die Luna-Darstellung hat wie Windows XP keine dunkle Variante.",
    ),
    ("Only one image in folder", "Nur ein Bild im Ordner"),
    ("Toggle info panel", "Infobereich ein-/ausblenden"),
    (
        "Exit fullscreen / stop slideshow",
        "Vollbild beenden / Diashow stoppen",
    ),
    ("Mouse wheel / pinch", "Mausrad / Pinch"),
    ("Zoom at cursor", "Am Mauszeiger zoomen"),
    ("Double-click", "Doppelklick"),
    ("Toggle fit / 100%", "Zwischen Einpassen und 100 % wechseln"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_with_english_fallback() {
        assert_eq!(tr(Lang::De, "File"), "Datei");
        assert_eq!(tr(Lang::En, "File"), "File");
        assert_eq!(tr(Lang::De, "no such key"), "no such key");
    }

    #[test]
    fn language_resolution() {
        let de = |k: &str| (k == "LANG").then(|| "de_DE.UTF-8".to_owned());
        let en = |k: &str| (k == "LANG").then(|| "en_US.UTF-8".to_owned());
        assert_eq!(Lang::resolve_with(Language::Auto, de), Lang::De);
        assert_eq!(Lang::resolve_with(Language::Auto, en), Lang::En);
        assert_eq!(Lang::resolve_with(Language::English, de), Lang::En);
        assert_eq!(Lang::resolve_with(Language::German, en), Lang::De);
    }

    #[test]
    fn no_duplicate_keys() {
        let mut keys: Vec<_> = German.iter().map(|(k, _)| *k).collect();
        keys.sort_unstable();
        let before = keys.len();
        keys.dedup();
        assert_eq!(before, keys.len());
    }

    #[test]
    fn german_shortcut_labels() {
        assert_eq!(shortcut_label("Ctrl+Shift+S", true), "Strg+Umschalt+S");
        assert_eq!(shortcut_label("Del", true), "Entf");
        assert_eq!(shortcut_label("Ctrl+O", false), "Ctrl+O");
    }
}
