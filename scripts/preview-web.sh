#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
cargo build --locked --release --target wasm32-unknown-unknown -p warpbound
out=target/web-preview
mkdir -p "$out"
wasm-bindgen --target web --out-dir "$out" target/wasm32-unknown-unknown/release/warpbound.wasm
cp crates/warpbound/preview.html "$out/index.html"
mkdir -p "$out/assets/music"
cp web/assets/music/*.wbs "$out/assets/music/"
# Serve only the preview files. Account and gameplay requests go directly to Universea.
exec python3 -m http.server "${PORT:-8087}" --bind 127.0.0.1 --directory "$out"
