#!/usr/bin/env bash
# Builds Tesela.app in ./dist and signs it.
#
#   ./scripts/bundle-macos.sh             # ad-hoc signature (default)
#   SIGN_IDENTITY="Tesela Dev" ./scripts/bundle-macos.sh   # stable self-signed cert
#   UNIVERSAL=1 ./scripts/bundle-macos.sh # arm64 + x86_64 binary
#   INSTALL=1 ./scripts/bundle-macos.sh   # also copy to /Applications
set -euo pipefail
cd "$(dirname "$0")/.."

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "Este script solo funciona en macOS." >&2
  exit 1
fi

VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)
APP=dist/Tesela.app
BIN=tesela

if [[ "${UNIVERSAL:-0}" == "1" ]]; then
  rustup target add aarch64-apple-darwin x86_64-apple-darwin >/dev/null
  cargo build --release -p tesela --target aarch64-apple-darwin
  cargo build --release -p tesela --target x86_64-apple-darwin
  mkdir -p target/universal
  lipo -create -output "target/universal/$BIN" \
    "target/aarch64-apple-darwin/release/$BIN" "target/x86_64-apple-darwin/release/$BIN"
  SRC="target/universal/$BIN"
else
  cargo build --release -p tesela
  SRC="target/release/$BIN"
fi

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$SRC" "$APP/Contents/MacOS/$BIN"
sed "s/__VERSION__/$VERSION/g" packaging/Info.plist > "$APP/Contents/Info.plist"

IDENTITY="${SIGN_IDENTITY:--}"
codesign --force --sign "$IDENTITY" --identifier com.tesela.app "$APP"
codesign --verify --strict --verbose=1 "$APP"
echo "Listo: $APP (firma: ${IDENTITY/#-/ad-hoc})"

if [[ "${INSTALL:-0}" == "1" ]]; then
  pkill -x "$BIN" 2>/dev/null || true
  rm -rf "/Applications/Tesela.app"
  cp -R "$APP" /Applications/
  echo "Instalado en /Applications/Tesela.app"
fi
