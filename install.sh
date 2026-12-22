#!/usr/bin/env bash
set -euo pipefail
dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
root="${CARGO_HOME:-$HOME/.cargo}"
if [ -f "$dir/Cargo.toml" ]; then
    cargo install --path "$dir" --locked --force --root "$root"
else
    # A release archive holds the finished program instead of the source.
    mkdir -p "$root/bin"
    install -m755 "$dir/riceview" "$root/bin/.riceview.new"
    mv -f "$root/bin/.riceview.new" "$root/bin/riceview"
fi
data="${XDG_DATA_HOME:-$HOME/.local/share}"
icons="$data/icons/hicolor"
mkdir -p "$data/applications" "$icons/scalable/apps"
sed "s|^Exec=riceview|Exec=$root/bin/riceview|" "$dir/packaging/riceview.desktop" > "$data/applications/riceview.desktop"
install -m644 "$dir/assets/icons/riceview.svg" "$icons/scalable/apps/riceview.svg"
for size in 16 24 32 48 64 128 256; do
    mkdir -p "$icons/${size}x${size}/apps"
    install -m644 "$dir/assets/icons/riceview-$size.png" "$icons/${size}x${size}/apps/riceview.png"
done
command -v update-desktop-database >/dev/null && update-desktop-database "$data/applications" || true
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q -t "$icons" || true
echo "Installed RiceView to $root/bin/riceview"
