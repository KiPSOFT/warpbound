#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT_DIR"

echo "1) Building WebAssembly client (yorunge-wasm)..."
cargo build -p yorunge-wasm --target wasm32-unknown-unknown --release
cp target/wasm32-unknown-unknown/release/yorunge_wasm.wasm web/yorunge.wasm

echo "2) Building persistent multiplayer server (yorunge-server)..."
cargo build -p yorunge-server --release

echo "Done!"
echo "  WASM client : web/yorunge.wasm"
echo "  Server bin  : target/release/yorunge-server"
