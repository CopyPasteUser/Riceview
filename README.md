<div align="center">

<img src="assets/icons/riceview-128.png" alt="RiceView application icon" width="88">

# RiceView

**A small Rust image viewer with three desktop personalities.**

A lightweight Linux image viewer (Rust + egui) that looks like Photos, Picture and Fax Viewer
or Preview, and follows the rice of [RiceBowl](https://github.com/CopyPasteUser/Ricebowl).
Part of the Riceware suite, next to [RiceField](https://github.com/CopyPasteUser/Ricefield),
[Taskotto](https://github.com/CopyPasteUser/Taskotto) and
[Ricepaper](https://github.com/CopyPasteUser/Ricepaper).

[Features](#features) - [Skins](#skins) - [Install](#install) - [Configuration](#configuration)

**Linux** - **X11 and Wayland** - **MIT licensed**

</div>

| Windows 10 | XP Luna | macOS |
| :---: | :---: | :---: |
| *(screenshot pending)* | *(screenshot pending)* | *(screenshot pending)* |

## Features

*(To be completed after implementation.)*

- Supported formats (planned): PNG, JPEG, WebP, GIF (first frame), BMP, SVG (rasterized).
- Folder navigation (previous / next), zoom (fit, 100%, wheel, pinch), rotate (view and save),
  fullscreen, slideshow, EXIF info panel.
- Dark mode follows the desktop live via XDG Portal (`org.freedesktop.appearance color-scheme`);
  Luna stays light like Windows XP.
- English and German UI (formal "Sie").

## Shortcuts

*(To be completed after implementation.)*

## Skins

- **Windows 10**: Photos-style dark/flat top bar and centered image canvas.
- **Luna**: Picture and Fax Viewer style with a bottom toolbar of round buttons on a light background.
- **Mac (Meridian)**: Preview-style unified title/toolbar and collapsible thumbnail sidebar.
- **System** follows the active RiceBowl rice (`RICEBOWL_RICE` / `RICEBOWL_THEME`, then the live
  `RICEBOWL_RICEFIELD_THEME_FILE`, then `RICEBOWL_DE_RECIPE`; falls back to Windows 10).

### What is approximate

The skins are original drawings that imitate the layout and colours of their models. They do not
use any Microsoft or Apple assets, fonts or logos, and they are not pixel-exact copies.
"Set as wallpaper" is omitted because `ricebowl de` does not currently expose a
`wallpaper --image <path>` CLI command.

## Install

Needs a current [Rust toolchain](https://rustup.rs/) and an X11 or Wayland session.

```bash
git clone https://github.com/CopyPasteUser/Riceview.git
cd Riceview
./install.sh     # cargo install to ~/.cargo/bin, desktop entry and icons in ~/.local/share
riceview [file]
```

Develop with `cargo test` and `cargo clippy --all-targets -- -D warnings`.

## Configuration

Settings live in `~/.config/riceview/config.toml`.
Environment: `RICEBOWL_RICE=<windows10|luna|macos>` picks a skin,
`RICEBOWL_COLOR_SCHEME=prefer-dark` requests dark mode.

## Dependencies

- `eframe` / `egui` 0.33 (glow, wayland, x11, accesskit) — matches Ricepaper; no GTK.
- `libc` — `PR_SET_PDEATHSIG` for the `gdbus monitor` child in `system_scheme.rs`.
- `serde` / `toml` — config persistence.

## License

RiceView is independent of Microsoft and Apple. All bundled graphics are original.
MIT licensed.
