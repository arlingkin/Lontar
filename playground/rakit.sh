#!/usr/bin/env bash
# Merakit situs playground ke ./_site dari .wasm hasil build + berkas statis + contoh/.
# Pemakaian: playground/rakit.sh  (dari akar repo, setelah build wasm release)
set -euo pipefail
WASM="target/wasm32-unknown-unknown/release/lontar.wasm"
[ -f "$WASM" ] || { echo "tidak ada $WASM; jalankan: cargo build --locked --release --lib --target wasm32-unknown-unknown" >&2; exit 1; }
rm -rf _site
mkdir -p _site/contoh
cp playground/index.html playground/app.mjs playground/lontar.mjs playground/worker.mjs playground/logo.png playground/favicon.png _site/
cp "$WASM" _site/lontar.wasm
cp contoh/*.lontar _site/contoh/
echo "situs siap di _site ($(wc -c < _site/lontar.wasm) byte wasm)"
