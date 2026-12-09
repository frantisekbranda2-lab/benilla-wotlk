#!/usr/bin/env bash
# Sestavi klienta pro prohlizec (spoustet z Git Bash v koreni repa nebo odkudkoli).
#   web/build.sh                        vyvojove sestaveni do web/dist (rychle na prelozeni)
#   web/build.sh play web/dist-hraci    hracske sestaveni (profil play) do vlastni slozky; tu
#                                       pouziva server pro kamarady, kdyz existuje
#   web/build.sh release web/dist-hraci totez s profilem release (preklada se nejdele)
# Prvni parametr je profil cargo (vychozi dev), druhy cilova slozka (vychozi web/dist).
# Potrebuje: rustup target wasm32-unknown-unknown, tools/wasi-sdk a tools/wasm-bindgen-cli
# (viz docs/WEB_KLIENT.md); gzip a brotli z Git for Windows pro zabalene kopie.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT="$(pwd -W 2>/dev/null || pwd)"
PROFIL="${1:-dev}"
CIL="${2:-web/dist}"
case "$PROFIL" in
  dev) SLOZKA=debug ;;
  *) SLOZKA="$PROFIL" ;;
esac
export WASI_SDK="${WASI_SDK:-$ROOT/tools/wasi-sdk}"
BINDGEN="tools/wasm-bindgen-cli/bin/wasm-bindgen"
[ -x "$BINDGEN" ] || [ -x "$BINDGEN.exe" ] || { echo "chybi $BINDGEN (docs/WEB_KLIENT.md)"; exit 1; }

cargo build --profile "$PROFIL" --target wasm32-unknown-unknown -p benilla-web --no-default-features --features webgpu
WASM="target/wasm32-unknown-unknown/$SLOZKA/benilla_web.wasm"
mkdir -p "$CIL"
"$BINDGEN" --target web --no-typescript --out-dir "$CIL" "$WASM"
cp web/index.html web/wasi_stubs.js web/zasoba.js "$CIL/"
# Stranky zadosti o ucet a spravy uctu (server stranky s --ucty).
cp web/zadost.html web/sprava.html web/logo.webp "$CIL/"
# Seznam souboru, ktere si stranka stahne do zasoby v prohlizeci jeste pred startem klienta
# (cte ho server stranky; jak vznika, je v docs/WEB_KLIENT.md).
cp web/zasoba.txt "$CIL/" 2>/dev/null || echo "web/zasoba.txt chybi: klient bude cist kazdy soubor zvlast"

# Zabalene kopie pro prenos: server stranky je prohlizeci vyda misto puvodnich souboru. Klient ma
# kolem 200 MB, zabaleny brotli kolem 20 MB, gzipem kolem 30 MB. Kopie se delaji pri kazdem
# sestaveni znovu: stara by znamenala, ze server vydava klienta z minula.
for f in "$CIL/benilla_web_bg.wasm" "$CIL/benilla_web.js"; do
  gzip -9 -k -f "$f"
  if command -v brotli >/dev/null 2>&1; then
    brotli -q 9 -w 24 -k -f "$f"
  else
    rm -f "$f.br"
  fi
done
command -v brotli >/dev/null 2>&1 || echo "brotli chybi (byva v Git for Windows): prenos jen s gzip"
ls -la "$CIL"
