#!/usr/bin/env bash
set -euo pipefail

BIN_DIR="${HOME}/.local/bin"
APP_DIR="${HOME}/.local/share/applications"
ICON_DIR="${HOME}/.local/share/icons/hicolor/256x256/apps"

rm -f "$BIN_DIR/trinitas-edu-test"
rm -f "$APP_DIR/trinitas-edu-test.desktop"
rm -f "$ICON_DIR/trinitas-edu-test.png"
update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true

echo "Trinitas Edu Test dihapus dari sistem."
echo "Data sesi dan pengaturan tetap tersimpan di: ${HOME}/.local/share/Trinitas Edu Test"
