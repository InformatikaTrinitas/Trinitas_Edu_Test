#!/usr/bin/env bash
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_DIR="${HOME}/.local/bin"
APP_DIR="${HOME}/.local/share/applications"
ICON_DIR="${HOME}/.local/share/icons/hicolor/256x256/apps"

mkdir -p "$BIN_DIR" "$APP_DIR" "$ICON_DIR"
install -m 755 "$HERE/trinitas-edu-test" "$BIN_DIR/trinitas-edu-test"
install -m 644 "$HERE/trinitas-edu-test.png" "$ICON_DIR/trinitas-edu-test.png"

cat > "$APP_DIR/trinitas-edu-test.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Version=1.0
Name=Trinitas Edu Test
GenericName=Portal Pembelajaran
Comment=Aplikasi kiosk portal pembelajaran SMA Trinitas
Exec=${BIN_DIR}/trinitas-edu-test
Icon=trinitas-edu-test
Terminal=false
Categories=Education;
StartupWMClass=trinitas-edu-test
DESKTOP

update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
gtk-update-icon-cache -f "${HOME}/.local/share/icons/hicolor" >/dev/null 2>&1 || true

echo "Trinitas Edu Test berhasil dipasang."
echo "Jalankan dari menu aplikasi, atau: ${BIN_DIR}/trinitas-edu-test"
