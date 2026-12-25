//! Multi-language string tables: English is the key; German and Romanian are complete.
//! French, Spanish, Italian, Portuguese, Dutch and Polish cover core UI labels.
use crate::config::Language;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Lang {
    En,
    De,
    Ro,
    Fr,
    Es,
    It,
    Pt,
    Nl,
    Pl,
}

impl Lang {
    pub fn resolve(setting: Language) -> Self {
        Self::resolve_with_prefs(
            setting,
            |k| std::env::var(k).ok(),
            read_ricebowl_ui_language(),
        )
    }

    pub fn resolve_with(setting: Language, var: impl Fn(&str) -> Option<String>) -> Self {
        Self::resolve_with_prefs(setting, var, None)
    }

    pub fn resolve_with_prefs(
        setting: Language,
        var: impl Fn(&str) -> Option<String>,
        ricebowl_pref: Option<String>,
    ) -> Self {
        match setting {
            Language::English => Self::En,
            Language::German => Self::De,
            Language::Romanian => Self::Ro,
            Language::French => Self::Fr,
            Language::Spanish => Self::Es,
            Language::Italian => Self::It,
            Language::Portuguese => Self::Pt,
            Language::Dutch => Self::Nl,
            Language::Polish => Self::Pl,
            Language::Auto => {
                for key in ["LC_ALL", "LC_MESSAGES", "LANGUAGE"] {
                    if let Some(val) = var(key).filter(|v| !v.is_empty()) {
                        return Self::from_locale(&val);
                    }
                }
                if let Some(pref) = ricebowl_pref.filter(|v| !v.is_empty() && v != "auto") {
                    return Self::from_locale(&pref);
                }
                if let Some(val) = var("LANG").filter(|v| !v.is_empty()) {
                    return Self::from_locale(&val);
                }
                Self::En
            }
        }
    }

    pub fn from_locale(locale: &str) -> Self {
        let primary = locale.split(':').next().unwrap_or("");
        let code = primary.split(['_', '-', '.', '@']).next().unwrap_or("");
        if code.eq_ignore_ascii_case("de") {
            Self::De
        } else if code.eq_ignore_ascii_case("ro") {
            Self::Ro
        } else if code.eq_ignore_ascii_case("fr") {
            Self::Fr
        } else if code.eq_ignore_ascii_case("es") {
            Self::Es
        } else if code.eq_ignore_ascii_case("it") {
            Self::It
        } else if code.eq_ignore_ascii_case("pt") {
            Self::Pt
        } else if code.eq_ignore_ascii_case("nl") {
            Self::Nl
        } else if code.eq_ignore_ascii_case("pl") {
            Self::Pl
        } else {
            Self::En
        }
    }
}

/// Safely read ``$XDG_CONFIG_HOME/ricebowl/ui-language.json`` (rejects symlinks & oversized files).
pub fn read_ricebowl_ui_language() -> Option<String> {
    use std::path::PathBuf;
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    let path = base.join("ricebowl").join("ui-language.json");
    let meta = std::fs::symlink_metadata(&path).ok()?;
    if !meta.file_type().is_file() || meta.len() > 1024 {
        return None;
    }
    let text = std::fs::read_to_string(&path).ok()?;
    if !text.contains("\"version\": 1") && !text.contains("\"version\":1") {
        return None;
    }
    let (_, after) = text.split_once("\"language\"")?;
    let after = after.trim_start().strip_prefix(':')?.trim_start();
    let rest = after.strip_prefix('"')?;
    let (code, _) = rest.split_once('"')?;
    (code != "auto" && !code.is_empty()).then(|| code.to_owned())
}

fn lookup<'a>(table: &[(&str, &'a str)], key: &str) -> Option<&'a str> {
    table.iter().find(|(en, _)| *en == key).map(|(_, val)| *val)
}

/// Translate an English UI string; unknown strings fall back to English.
pub fn tr(lang: Lang, key: &str) -> &str {
    match lang {
        Lang::En => key,
        Lang::De => lookup(German, key).unwrap_or(key),
        Lang::Ro => lookup(Romanian, key).unwrap_or(key),
        Lang::Fr => lookup(French, key).unwrap_or(key),
        Lang::Es => lookup(Spanish, key).unwrap_or(key),
        Lang::It => lookup(Italian, key).unwrap_or(key),
        Lang::Pt => lookup(Portuguese, key).unwrap_or(key),
        Lang::Nl => lookup(Dutch, key).unwrap_or(key),
        Lang::Pl => lookup(Polish, key).unwrap_or(key),
    }
}

/// Format a menu label for a `Language` variant using native names + `(partly English)`.
pub fn language_menu_label(lang: Lang, setting: Language) -> String {
    if setting == Language::Auto {
        tr(lang, "Automatic").to_owned()
    } else if setting.is_partial() {
        format!("{} ({})", setting.native_label(), tr(lang, "partly English"))
    } else {
        setting.native_label().to_owned()
    }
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
    ("partly English", "teilweise Englisch"),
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

#[allow(non_upper_case_globals)]
static Romanian: &[(&str, &str)] = &[
    ("File", "Fișier"),
    ("View", "Vizualizare"),
    ("Image", "Imagine"),
    ("Help", "Ajutor"),
    ("Open...", "Deschide..."),
    ("Open", "Deschide"),
    ("Open image", "Deschide imagine"),
    ("Recent files", "Fișiere recente"),
    ("(none)", "(niciunul)"),
    ("Save rotated...", "Salvează rotit..."),
    ("Save rotated", "Salvează rotit"),
    ("Saved rotated image.", "Imaginea rotită a fost salvată."),
    ("Rotate the image first to save it.", "Rotiți mai întâi imaginea pentru a o salva."),
    ("Saving rotated images is not supported for SVG or GIF.", "Salvarea imaginilor rotite nu este acceptată pentru SVG sau GIF."),
    ("Quit", "Ieșire"),
    ("Previous image", "Imaginea anterioară"),
    ("Next image", "Imaginea următoare"),
    ("First image", "Prima imagine"),
    ("Last image", "Ultima imagine"),
    ("Previous", "Anterior"),
    ("Next", "Următor"),
    ("Zoom in", "Mărește"),
    ("Zoom out", "Micșorează"),
    ("Fit to window", "Potrivește la fereastră"),
    ("Actual size (100%)", "Dimensiune reală (100%)"),
    ("Rotate left", "Rotește la stânga"),
    ("Rotate right", "Rotește la dreapta"),
    ("Rotate 180°", "Rotește cu 180°"),
    ("Fullscreen", "Ecran complet"),
    ("Exit fullscreen", "Ieși din ecran complet"),
    ("Slideshow", "Prezentare"),
    ("Start slideshow", "Pornește prezentarea"),
    ("Stop slideshow", "Oprește prezentarea"),
    ("Slideshow interval", "Interval prezentare"),
    ("seconds", "secunde"),
    ("Info", "Informații"),
    ("Image info", "Informații imagine"),
    ("Thumbnails", "Miniaturi"),
    ("Toggle thumbnails", "Comută miniaturile"),
    ("Skin", "Temă"),
    ("Appearance", "Aspect"),
    ("Automatic (follow desktop)", "Automat (urmează desktopul)"),
    ("Light", "Luminos"),
    ("Dark", "Întunecat"),
    ("Language", "Limbă"),
    ("Automatic", "Automat"),
    ("English", "Engleză"),
    ("German", "Germană"),
    ("partly English", "parțial engleză"),
    ("Windows 10", "Windows 10"),
    ("Luna", "Luna"),
    ("Mac", "Mac"),
    ("Phantom", "Phantom"),
    ("System (follow rice)", "Sistem (urmează rice-ul)"),
    ("About RiceView", "Despre RiceView"),
    ("Keyboard shortcuts", "Comenzi rapide"),
    ("Settings", "Setări"),
    ("More", "Mai mult"),
    ("Close", "Închide"),
    ("Cancel", "Anulează"),
    ("OK", "OK"),
    ("Error", "Eroare"),
    ("Folder", "Dosar"),
    ("Up", "Sus"),
    ("File name", "Nume fișier"),
    ("Format", "Format"),
    ("Dimensions", "Dimensiuni"),
    ("File size", "Mărime fișier"),
    ("Zoom", "Zoom"),
    ("Rotation", "Rotație"),
    ("Date taken", "Data fotografierii"),
    ("Camera", "Cameră"),
    ("No image open", "Nicio imagine deschisă"),
    ("Open an image to view it here.", "Deschideți o imagine pentru a o vizualiza aici."),
    ("Drop an image file or click Open.", "Trageți o imagine aici sau apăsați Deschide."),
    ("Could not open image", "Imaginea nu a putut fi deschisă"),
    ("Could not save image", "Imaginea nu a putut fi salvată"),
    ("A small riceable image viewer for RiceBowl.", "Un mic vizualizator de imagini adaptabil pentru RiceBowl."),
    ("The Luna skin has no dark variant, like Windows XP.", "Tema Luna nu are variantă întunecată, la fel ca Windows XP."),
    ("Only one image in folder", "Doar o imagine în dosar"),
    ("Toggle info panel", "Comută panoul de informații"),
    ("Exit fullscreen / stop slideshow", "Ieși din ecran complet / oprește prezentarea"),
    ("Mouse wheel / pinch", "Rotiță mouse / ciupire"),
    ("Zoom at cursor", "Zoom la cursor"),
    ("Double-click", "Dublu clic"),
    ("Toggle fit / 100%", "Comută potrivire / 100%"),
];

#[allow(non_upper_case_globals)]
static French: &[(&str, &str)] = &[
    ("File", "Fichier"),
    ("Edit", "Édition"),
    ("Format", "Format"),
    ("View", "Affichage"),
    ("Image", "Image"),
    ("Help", "Aide"),
    ("New", "Nouveau"),
    ("Open", "Ouvrir"),
    ("Open...", "Ouvrir..."),
    ("Save", "Enregistrer"),
    ("Save As...", "Enregistrer sous..."),
    ("Quit", "Quitter"),
    ("Close", "Fermer"),
    ("Cancel", "Annuler"),
    ("OK", "OK"),
    ("Error", "Erreur"),
    ("Copy", "Copier"),
    ("Cut", "Couper"),
    ("Paste", "Coller"),
    ("Undo", "Annuler"),
    ("Redo", "Rétablir"),
    ("Delete", "Supprimer"),
    ("Find", "Rechercher"),
    ("Replace", "Remplacer"),
    ("Previous", "Précédent"),
    ("Next", "Suivant"),
    ("Settings", "Paramètres"),
    ("More", "Plus"),
    ("Skin", "Thème"),
    ("Appearance", "Apparence"),
    ("Light", "Clair"),
    ("Dark", "Sombre"),
    ("Automatic (follow desktop)", "Automatique (suivre le bureau)"),
    ("System (follow rice)", "Système (suivre le rice)"),
    ("Language", "Langue"),
    ("Automatic", "Automatique"),
    ("English", "Anglais"),
    ("German", "Allemand"),
    ("partly English", "partiellement en anglais"),
    ("Keyboard shortcuts", "Raccourcis clavier"),
    ("Folder", "Dossier"),
    ("Up", "Monter"),
    ("Name", "Nom"),
    ("Size", "Taille"),
    ("Zoom", "Zoom"),
    ("Zoom in", "Zoom avant"),
    ("Zoom out", "Zoom arrière"),
    ("Rescan", "Rescanner"),
    ("History", "Historique"),
    ("Result", "Résultat"),
    ("Extract", "Extraire"),
    ("Extract all", "Tout extraire"),
    ("Create", "Créer"),
    ("Print", "Imprimer"),
    ("Print...", "Imprimer..."),
];

#[allow(non_upper_case_globals)]
static Spanish: &[(&str, &str)] = &[
    ("File", "Archivo"),
    ("Edit", "Editar"),
    ("Format", "Formato"),
    ("View", "Ver"),
    ("Image", "Imagen"),
    ("Help", "Ayuda"),
    ("New", "Nuevo"),
    ("Open", "Abrir"),
    ("Open...", "Abrir..."),
    ("Save", "Guardar"),
    ("Save As...", "Guardar como..."),
    ("Quit", "Salir"),
    ("Close", "Cerrar"),
    ("Cancel", "Cancelar"),
    ("OK", "Aceptar"),
    ("Error", "Error"),
    ("Copy", "Copiar"),
    ("Cut", "Cortar"),
    ("Paste", "Pegar"),
    ("Undo", "Deshacer"),
    ("Redo", "Rehacer"),
    ("Delete", "Eliminar"),
    ("Find", "Buscar"),
    ("Replace", "Reemplazar"),
    ("Previous", "Anterior"),
    ("Next", "Siguiente"),
    ("Settings", "Configuración"),
    ("More", "Más"),
    ("Skin", "Tema"),
    ("Appearance", "Aspecto"),
    ("Light", "Claro"),
    ("Dark", "Oscuro"),
    ("Automatic (follow desktop)", "Automático (seguir escritorio)"),
    ("System (follow rice)", "Sistema (seguir el rice)"),
    ("Language", "Idioma"),
    ("Automatic", "Automático"),
    ("English", "Inglés"),
    ("German", "Alemán"),
    ("partly English", "parcialmente en inglés"),
    ("Keyboard shortcuts", "Atajos de teclado"),
    ("Folder", "Carpeta"),
    ("Up", "Subir"),
    ("Name", "Nombre"),
    ("Size", "Tamaño"),
    ("Zoom", "Zoom"),
    ("Zoom in", "Acercar"),
    ("Zoom out", "Alejar"),
    ("Rescan", "Volver a escanear"),
    ("History", "Historial"),
    ("Result", "Resultado"),
    ("Extract", "Extraer"),
    ("Extract all", "Extraer todo"),
    ("Create", "Crear"),
    ("Print", "Imprimir"),
    ("Print...", "Imprimir..."),
];

#[allow(non_upper_case_globals)]
static Italian: &[(&str, &str)] = &[
    ("File", "File"),
    ("Edit", "Modifica"),
    ("Format", "Formato"),
    ("View", "Visualizza"),
    ("Image", "Immagine"),
    ("Help", "Aiuto"),
    ("New", "Nuovo"),
    ("Open", "Apri"),
    ("Open...", "Apri..."),
    ("Save", "Salva"),
    ("Save As...", "Salva con nome..."),
    ("Quit", "Esci"),
    ("Close", "Chiudi"),
    ("Cancel", "Annulla"),
    ("OK", "OK"),
    ("Error", "Errore"),
    ("Copy", "Copia"),
    ("Cut", "Taglia"),
    ("Paste", "Incolla"),
    ("Undo", "Annulla"),
    ("Redo", "Ripristina"),
    ("Delete", "Elimina"),
    ("Find", "Trova"),
    ("Replace", "Sostituisci"),
    ("Previous", "Precedente"),
    ("Next", "Successivo"),
    ("Settings", "Impostazioni"),
    ("More", "Altro"),
    ("Skin", "Tema"),
    ("Appearance", "Aspetto"),
    ("Light", "Chiaro"),
    ("Dark", "Scuro"),
    ("Automatic (follow desktop)", "Automatico (segui il desktop)"),
    ("System (follow rice)", "Sistema (segui il rice)"),
    ("Language", "Lingua"),
    ("Automatic", "Automatico"),
    ("English", "Inglese"),
    ("German", "Tedesco"),
    ("partly English", "parzialmente in inglese"),
    ("Keyboard shortcuts", "Scorciatoie da tastiera"),
    ("Folder", "Cartella"),
    ("Up", "Su"),
    ("Name", "Nome"),
    ("Size", "Dimensione"),
    ("Zoom", "Zoom"),
    ("Zoom in", "Ingrandisci"),
    ("Zoom out", "Riduci"),
    ("Rescan", "Riesegui scansione"),
    ("History", "Cronologia"),
    ("Result", "Risultato"),
    ("Extract", "Estrai"),
    ("Extract all", "Estrai tutto"),
    ("Create", "Crea"),
    ("Print", "Stampa"),
    ("Print...", "Stampa..."),
];

#[allow(non_upper_case_globals)]
static Portuguese: &[(&str, &str)] = &[
    ("File", "Ficheiro"),
    ("Edit", "Editar"),
    ("Format", "Formato"),
    ("View", "Ver"),
    ("Image", "Imagem"),
    ("Help", "Ajuda"),
    ("New", "Novo"),
    ("Open", "Abrir"),
    ("Open...", "Abrir..."),
    ("Save", "Guardar"),
    ("Save As...", "Guardar como..."),
    ("Quit", "Sair"),
    ("Close", "Fechar"),
    ("Cancel", "Cancelar"),
    ("OK", "OK"),
    ("Error", "Erro"),
    ("Copy", "Copiar"),
    ("Cut", "Cortar"),
    ("Paste", "Colar"),
    ("Undo", "Desfazer"),
    ("Redo", "Refazer"),
    ("Delete", "Eliminar"),
    ("Find", "Procurar"),
    ("Replace", "Substituir"),
    ("Previous", "Anterior"),
    ("Next", "Seguinte"),
    ("Settings", "Definições"),
    ("More", "Mais"),
    ("Skin", "Tema"),
    ("Appearance", "Aspeto"),
    ("Light", "Claro"),
    ("Dark", "Escuro"),
    ("Automatic (follow desktop)", "Automático (seguir ambiente)"),
    ("System (follow rice)", "Sistema (seguir o rice)"),
    ("Language", "Idioma"),
    ("Automatic", "Automático"),
    ("English", "Inglês"),
    ("German", "Alemão"),
    ("partly English", "parcialmente em inglês"),
    ("Keyboard shortcuts", "Atalhos de teclado"),
    ("Folder", "Pasta"),
    ("Up", "Acima"),
    ("Name", "Nome"),
    ("Size", "Tamanho"),
    ("Zoom", "Zoom"),
    ("Zoom in", "Ampliar"),
    ("Zoom out", "Reduzir"),
    ("Rescan", "Voltar a analisar"),
    ("History", "Histórico"),
    ("Result", "Resultado"),
    ("Extract", "Extrair"),
    ("Extract all", "Extrair tudo"),
    ("Create", "Criar"),
    ("Print", "Imprimir"),
    ("Print...", "Imprimir..."),
];

#[allow(non_upper_case_globals)]
static Dutch: &[(&str, &str)] = &[
    ("File", "Bestand"),
    ("Edit", "Bewerken"),
    ("Format", "Opmaak"),
    ("View", "Beeld"),
    ("Image", "Afbeelding"),
    ("Help", "Help"),
    ("New", "Nieuw"),
    ("Open", "Openen"),
    ("Open...", "Openen..."),
    ("Save", "Opslaan"),
    ("Save As...", "Opslaan als..."),
    ("Quit", "Afsluiten"),
    ("Close", "Sluiten"),
    ("Cancel", "Annuleren"),
    ("OK", "OK"),
    ("Error", "Fout"),
    ("Copy", "Kopiëren"),
    ("Cut", "Knippen"),
    ("Paste", "Plakken"),
    ("Undo", "Ongedaan maken"),
    ("Redo", "Opnieuw"),
    ("Delete", "Verwijderen"),
    ("Find", "Zoeken"),
    ("Replace", "Vervangen"),
    ("Previous", "Vorige"),
    ("Next", "Volgende"),
    ("Settings", "Instellingen"),
    ("More", "Meer"),
    ("Skin", "Thema"),
    ("Appearance", "Weergave"),
    ("Light", "Licht"),
    ("Dark", "Donker"),
    ("Automatic (follow desktop)", "Automatisch (bureaublad volgen)"),
    ("System (follow rice)", "Systeem (rice volgen)"),
    ("Language", "Taal"),
    ("Automatic", "Automatisch"),
    ("English", "Engels"),
    ("German", "Duits"),
    ("partly English", "gedeeltelijk in het Engels"),
    ("Keyboard shortcuts", "Sneltoetsen"),
    ("Folder", "Map"),
    ("Up", "Omhoog"),
    ("Name", "Naam"),
    ("Size", "Grootte"),
    ("Zoom", "Zoom"),
    ("Zoom in", "Inzoomen"),
    ("Zoom out", "Uitzoomen"),
    ("Rescan", "Opnieuw scannen"),
    ("History", "Geschiedenis"),
    ("Result", "Resultaat"),
    ("Extract", "Uitpakken"),
    ("Extract all", "Alles uitpakken"),
    ("Create", "Maken"),
    ("Print", "Afdrukken"),
    ("Print...", "Afdrukken..."),
];

#[allow(non_upper_case_globals)]
static Polish: &[(&str, &str)] = &[
    ("File", "Plik"),
    ("Edit", "Edycja"),
    ("Format", "Format"),
    ("View", "Widok"),
    ("Image", "Obraz"),
    ("Help", "Pomoc"),
    ("New", "Nowy"),
    ("Open", "Otwórz"),
    ("Open...", "Otwórz..."),
    ("Save", "Zapisz"),
    ("Save As...", "Zapisz jako..."),
    ("Quit", "Zakończ"),
    ("Close", "Zamknij"),
    ("Cancel", "Anuluj"),
    ("OK", "OK"),
    ("Error", "Błąd"),
    ("Copy", "Kopiuj"),
    ("Cut", "Wytnij"),
    ("Paste", "Wklej"),
    ("Undo", "Cofnij"),
    ("Redo", "Ponów"),
    ("Delete", "Usuń"),
    ("Find", "Znajdź"),
    ("Replace", "Zamień"),
    ("Previous", "Poprzedni"),
    ("Next", "Następny"),
    ("Settings", "Ustawienia"),
    ("More", "Więcej"),
    ("Skin", "Motyw"),
    ("Appearance", "Wygląd"),
    ("Light", "Jasny"),
    ("Dark", "Ciemny"),
    ("Automatic (follow desktop)", "Automatyczny (jak pulpit)"),
    ("System (follow rice)", "Systemowy (jak rice)"),
    ("Language", "Język"),
    ("Automatic", "Automatyczny"),
    ("English", "Angielski"),
    ("German", "Niemiecki"),
    ("partly English", "częściowo po angielsku"),
    ("Keyboard shortcuts", "Skróty klawiszowe"),
    ("Folder", "Folder"),
    ("Up", "W górę"),
    ("Name", "Nazwa"),
    ("Size", "Rozmiar"),
    ("Zoom", "Powiększenie"),
    ("Zoom in", "Powiększ"),
    ("Zoom out", "Pomniejsz"),
    ("Rescan", "Skanuj ponownie"),
    ("History", "Historia"),
    ("Result", "Wynik"),
    ("Extract", "Rozpakuj"),
    ("Extract all", "Rozpakuj wszystko"),
    ("Create", "Utwórz"),
    ("Print", "Drukuj"),
    ("Print...", "Drukuj..."),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_with_english_fallback() {
        assert_eq!(tr(Lang::De, "Quit"), "Beenden");
        assert_eq!(tr(Lang::Ro, "Quit"), "Ieșire");
        assert_eq!(tr(Lang::En, "Quit"), "Quit");
        assert_eq!(tr(Lang::De, "no such key"), "no such key");
    }

    #[test]
    fn romanian_covers_all_german_keys_without_cedillas() {
        for (en, _) in German {
            let ro = lookup(Romanian, en).unwrap_or_else(|| panic!("missing RO for {en:?}"));
            assert!(!ro.trim().is_empty(), "empty RO for {en:?}");
            assert!(!ro.chars().any(|c| matches!(c, 'ş' | 'ţ' | 'Ş' | 'Ţ')), "cedilla in {ro:?}");
        }
    }

    #[test]
    fn unified_language_resolution() {
        let de = |k: &str| (k == "LANG").then(|| "de_DE.UTF-8".to_owned());
        let ro = |k: &str| (k == "LANGUAGE").then(|| "ro:en".to_owned());
        let debug = |k: &str| (k == "LANG").then(|| "debug".to_owned());
        let none = |_k: &str| None;
        assert_eq!(Lang::resolve_with(Language::Auto, de), Lang::De);
        assert_eq!(Lang::resolve_with(Language::Auto, ro), Lang::Ro);
        assert_eq!(Lang::resolve_with(Language::Auto, debug), Lang::En);
        assert_eq!(
            Lang::resolve_with_prefs(Language::Auto, none, Some("fr".to_owned())),
            Lang::Fr
        );
        assert_eq!(
            Lang::resolve_with_prefs(Language::Auto, ro, Some("es".to_owned())),
            Lang::Ro
        );
        assert_eq!(Lang::resolve_with(Language::Polish, de), Lang::Pl);
        assert_eq!(tr(Lang::Fr, "partly English"), "partiellement en anglais");
        assert_eq!(tr(Lang::Es, "Language"), "Idioma");
    }

    #[test]
    fn no_duplicate_keys() {
        let mut keys: Vec<_> = German.iter().map(|(k, _)| *k).collect();
        keys.sort_unstable();
        let before = keys.len();
        keys.dedup();
        assert_eq!(before, keys.len());
    }
}
