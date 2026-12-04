#!/usr/bin/env bash
# Sestavi klienta pro prohlizec do web/dist (spoustet z Git Bash v koreni repa nebo odkudkoli).
#   web/build.sh            vyvojove sestaveni (rychle na prelozeni, velke)
#   web/build.sh release    hracske sestaveni (profil release)
# Potrebuje: rustup target wasm32-unknown-unknown, tools/wasi-sdk a tools/wasm-bindgen-cli
# (viz docs/WEB_KLIENT.md).
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT="$(pwd -W 2>/dev/null || pwd)"
PROFIL="${1:-dev}"
case "$PROFIL" in
  dev) SLOZKA=debug ;;
  *) SLOZKA="$PROFIL" ;;
esac
export WASI_SDK="${WASI_SDK:-$ROOT/tools/wasi-sdk}"
BINDGEN="tools/wasm-bindgen-cli/bin/wasm-bindgen"
[ -x "$BINDGEN" ] || [ -x "$BINDGEN.exe" ] || { echo "chybi $BINDGEN (docs/WEB_KLIENT.md)"; exit 1; }

cargo build --profile "$PROFIL" --target wasm32-unknown-unknown -p benilla-web --no-default-features --features webgpu
WASM="target/wasm32-unknown-unknown/$SLOZKA/benilla_web.wasm"
mkdir -p web/dist
"$BINDGEN" --target web --no-typescript --out-dir web/dist "$WASM"
cp web/index.html web/wasi_stubs.js web/dist/
ls -la web/dist
