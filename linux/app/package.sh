#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
OUT="${ROOT}/../Trinitas_Edu_Test-linux-x64.tar.gz"
STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT

cargo build --release --manifest-path "$ROOT/Cargo.toml"

PKG="$STAGE/TrinitasEduTest"
mkdir -p "$PKG"
install -m 755 "$ROOT/target/release/trinitas-edu-test" "$PKG/trinitas-edu-test"
install -m 644 "$ROOT/assets/icon-256.png" "$PKG/trinitas-edu-test.png"
install -m 755 "$ROOT/packaging/install.sh" "$PKG/install.sh"
install -m 755 "$ROOT/packaging/uninstall.sh" "$PKG/uninstall.sh"
install -m 644 "$ROOT/packaging/README.txt" "$PKG/README.txt"

tar -czf "$OUT" -C "$STAGE" TrinitasEduTest
echo "Paket dibuat: $OUT"
