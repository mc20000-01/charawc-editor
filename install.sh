#!/usr/bin/env bash
set -e
cd "$(dirname "$0")"

if ! command -v cargo >/dev/null 2>&1; then
    echo "cargo not found. Install it first:"
    echo "  sudo pacman -S --needed rust"
    exit 1
fi

echo "Building (release)..."
cargo build --release

BINDIR="$HOME/.local/bin"
APPSDIR="$HOME/.local/share/applications"
mkdir -p "$BINDIR" "$APPSDIR"

cp target/release/charawc-editor "$BINDIR/charawc-editor"
chmod +x "$BINDIR/charawc-editor"

# Tilde form, not $BINDIR: Exec does not expand variables, so an absolute
# path written here would break if the home directory ever moves.
cat > "$APPSDIR/charawc-editor.desktop" <<DESKTOPEOF
[Desktop Entry]
Type=Application
Name=charaWC Config Editor
Comment=Live-edit ~/.config/charawc/config.lua
Exec=sh -c "~/.local/bin/charawc-editor"
Icon=preferences-system
Terminal=false
Categories=Settings;System;
Keywords=charawc;config;lua;wayland;compositor;
DESKTOPEOF

command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$APPSDIR" || true

case ":$PATH:" in
    *":$BINDIR:"*) ;;
    *) echo "Note: $BINDIR is not on your PATH. Add to your shell rc:"
       echo "  export PATH=\"\$HOME/.local/bin:\$PATH\"" ;;
esac

echo "Installed. Search \"charaWC\" in rofi (drun mode), or run: charawc-editor"
