<div align="center">

<img src="assets/icons/riceview-128.png" alt="RiceView application icon" width="88">

# RiceView

**A small image viewer with four desktop looks.**

Zoom, rotate, slideshow and an info panel. Written in Rust (egui); follows the rice of
[RiceBowl](https://github.com/CopyPasteUser/Ricebowl) and works fine without it.

[Features](#features) · [Install](#install) · [Shortcuts](#shortcuts) · [Skins](#skins) · [Configuration](#configuration)

**Version 1.0** · **Linux** · **X11 and Wayland** · **MIT licensed**

</div>

| Cobalt | Luna |
| :---: | :---: |
| [![RiceView in the Cobalt look](docs/screenshots/windows10.png)](docs/screenshots/windows10.png) | [![RiceView in the Luna look](docs/screenshots/luna.png)](docs/screenshots/luna.png) |
| **Meridian (macOS-like)** | **Phantom** |
| [![RiceView in the Meridian look](docs/screenshots/macos.png)](docs/screenshots/macos.png) | [![RiceView in the Phantom look](docs/screenshots/phantom.png)](docs/screenshots/phantom.png) |

<sub>Captures of the running app under RiceBowl, 22 December 2026, with example files.</sub>

## Features

- **Formats:** PNG, JPEG, WebP, GIF (first frame), BMP and SVG (rasterized via `resvg`).
- **Navigation:** open via built-in file dialog or drag-and-drop; previous / next / first / last
  image in the same folder (sorted case-insensitively, hidden files skipped unless opened directly).
- **Zoom & Pan:** fit to window (never upscales small images past 100% by default), 100%,
  mouse wheel zoom anchored at the cursor, trackpad pinch zoom, click-and-drag pan, double-click
  to toggle fit / 100%.
- **Rotate:** view-only 90° left/right and 180° rotation, plus atomic **Save rotated** for
  PNG, JPEG, WebP and BMP (honestly disabled with a tooltip when unrotated or for SVG / GIF).
- **Fullscreen & Slideshow:** `F11` / `F` fullscreen mode (`Esc` exits); event-driven slideshow
  with configurable interval (2–30 s, no background polling).
- **Info panel:** file name, format, dimensions, locale-formatted file size, zoom, rotation,
  and EXIF date taken / camera (plus automatic EXIF orientation on load).
- **Live dark mode:** follows the desktop's XDG Portal `org.freedesktop.appearance color-scheme`
  via `gdbus monitor` (`PR_SET_PDEATHSIG` + killed on drop), with `gsettings` and `GTK_THEME`
  fallbacks; explicit Light/Dark wins. Luna stays light, like Windows XP.
- **English & German UI:** follows `LC_ALL` / `LC_MESSAGES` / `LANG` or manual choice; German uses
  formal "Sie" and `Strg` / `Umschalt` / `Entf` shortcut labels. A unit test enforces that every
  UI string has a German translation.
- **Accessibility & Identity:** AccessKit names on every button; original blue Riceware-family
  icon (`assets/icons/`, SVG + small SVG + 16–256 px PNGs); Wayland app id `riceview` matching
  `riceview.desktop`.
- **Fast startup:** fonts and the initial portal check run off the first frame (~70 ms empty,
  ~109 ms with a 1200×800 PNG on live Wayland in release mode).

## Install

**Finished program (Linux x86_64):** download the archive from
[Releases](https://github.com/CopyPasteUser/Riceview/releases/latest), unpack it and run
`./install.sh`. It installs for your user only; no root rights and no Rust needed.

**From source:** needs a current [Rust toolchain](https://rustup.rs/).

```bash
git clone https://github.com/CopyPasteUser/Riceview.git
cd Riceview
./install.sh     # cargo install to ~/.cargo/bin, desktop entry and icons in ~/.local/share
riceview [file]
```

Develop with `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`.

## Shortcuts

Labels show `Ctrl` (German UI shows `Strg` / `Umschalt` / `Entf`).

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+O` | Open image |
| `Ctrl+S` | Save rotated |
| `Left` / `Right` (`PageUp` / `PageDown`) | Previous / next image |
| `Home` / `End` | First / last image |
| `+` / `-` (`Ctrl+Plus` / `Ctrl+Minus`) | Zoom in / out |
| `0` (`Ctrl+0`) | Fit to window |
| `1` (`Ctrl+1`) | Actual size (100%) |
| `R` (`Ctrl+R`) | Rotate right 90° |
| `L` (`Ctrl+Shift+R`) | Rotate left 90° |
| `Ctrl+Shift+U` | Rotate 180° |
| `F11` / `F` | Fullscreen |
| `F5` / `Space` | Start / stop slideshow |
| `I` (`Ctrl+I`) | Toggle info panel |
| `Ctrl+B` | Toggle thumbnails sidebar (Mac / Meridian skin) |
| `F1` | Keyboard shortcuts |
| `Esc` | Exit fullscreen / stop slideshow / close dialog |
| `Ctrl+Q` | Quit |
| Mouse wheel / pinch | Zoom at cursor |
| Double-click | Toggle fit / 100% |

## Skins

- **Cobalt** ("Windows 10" in the theme menu): Photos-style top bar with flat vector icons and floating left/right arrows on
  the canvas. Complete light and dark palettes.
- **Luna**: Windows Picture and Fax Viewer style — beige menu bar, sunken white canvas, centered
  bottom toolbar of round buttons and classic status bar. Stays light, like XP.
- **Meridian (macOS-like)**: Preview-style unified title/toolbar with rounded controls and a collapsible
  left thumbnail sidebar. Complete light and dark palettes.
- **Phantom**: original red, black and white comic look with its own title bar, window buttons and
  slanted controls.
- **System**: follows the active RiceBowl rice live: explicit `RICEBOWL_RICE` / `RICEBOWL_THEME`,
  then `base_theme` from `RICEBOWL_RICEFIELD_THEME_FILE`, then `RICEBOWL_DE_RECIPE`, falling back
  to Cobalt.

## Configuration

Settings live in `~/.config/riceview/config.toml` (skin, language, appearance, slideshow interval,
info panel, Meridian thumbnail sidebar, recent files).
Environment overrides: `RICEBOWL_RICE=<windows10|luna|macos|phantom>` selects a skin;
`RICEBOWL_COLOR_SCHEME=prefer-dark` requests dark mode while Appearance is set to Automatic.

## Limits

The skins are original drawings that imitate the layout and colours of their models. They do not
use any Microsoft or Apple assets, fonts or logos, and they are not pixel-exact copies.
Window title bars and buttons come from the compositor, except in Phantom, where RiceView draws its own.
GIF files display the first frame only (no animation playback in v1). SVG files are rasterized
on load and cannot be saved rotated. The open dialog is drawn by RiceView in the active skin's
colours rather than using an XDG portal file chooser. **"Set as wallpaper"** is omitted because
`ricebowl de` does not currently provide a `wallpaper --image <path>` CLI command.

<details>
<summary><b>Dependencies</b></summary>

No GTK dependency is pulled in.

- `eframe` / `egui` 0.33 (`glow`, `x11`, `wayland`, `accesskit`) — matches Ricepaper.
- `image` 0.25 (`png`, `jpeg`, `webp`, `gif`, `bmp`, `default-features = false`) — raster decode/encode.
- `resvg` 0.45 — pure-Rust SVG rasterization.
- `kamadak-exif` 0.6 — lightweight pure-Rust EXIF metadata reader (date, camera, orientation).
- `libc` 0.2 — `PR_SET_PDEATHSIG` for the `gdbus monitor` child in `system_scheme.rs`.
- `serde` / `toml` — configuration persistence.

</details>

## Riceware

RiceView is part of the Riceware suite for [RiceBowl](https://github.com/CopyPasteUser/Ricebowl):
[RiceField](https://github.com/CopyPasteUser/Ricefield) · [Taskotto](https://github.com/CopyPasteUser/Taskotto) · [Ricepaper](https://github.com/CopyPasteUser/Ricepaper) ·
[RiceCalc](https://github.com/CopyPasteUser/Ricecalc) · [RiceBale](https://github.com/CopyPasteUser/Ricebale) · [RiceSack](https://github.com/CopyPasteUser/Ricesack)

## License

RiceView is independent of Microsoft and Apple. All bundled graphics are original.
MIT licensed.
