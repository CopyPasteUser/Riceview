#!/usr/bin/env bash
set -euo pipefail
dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
root="${CARGO_HOME:-$HOME/.cargo}"
mode="system"
[[ "${1:-}" == "--user" ]] && mode="user"
if [[ "$mode" == "user" ]]; then
    bindir="$HOME/.local/bin"
else
    bindir="/usr/local/bin"
fi
if [ -f "$dir/Cargo.toml" ]; then
    cargo build --manifest-path "$dir/Cargo.toml" --locked --release
    src="$dir/target/release/riceview"
else
    src="$dir/riceview"
fi
if [[ "$mode" == "user" || "${EUID:-$(id -u)}" -eq 0 ]]; then
    mkdir -p "$bindir"
    install -m755 "$src" "$bindir/riceview"
else
    sudo install -m755 "$src" "$bindir/riceview"
fi
if [[ "$mode" == "system" && -d "$root/bin" ]]; then
    ln -sf "$bindir/riceview" "$root/bin/riceview"
fi
data="${XDG_DATA_HOME:-$HOME/.local/share}"
icons="$data/icons/hicolor"
mkdir -p "$data/applications" "$icons/scalable/apps"
sed "s|^Exec=riceview|Exec=$bindir/riceview|" "$dir/packaging/riceview.desktop" > "$data/applications/riceview.desktop"
install -m644 "$dir/assets/icons/riceview.svg" "$icons/scalable/apps/riceview.svg"
for size in 16 24 32 48 64 128 256; do
    mkdir -p "$icons/${size}x${size}/apps"
    install -m644 "$dir/assets/icons/riceview-$size.png" "$icons/${size}x${size}/apps/riceview.png"
done
command -v update-desktop-database >/dev/null && update-desktop-database "$data/applications" || true
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q -t "$icons" || true
echo "Installed RiceView to $bindir/riceview"
