#!/usr/bin/env bash
# 重新构建前端（Rust → WASM）。服务端会把这里产出的 pkg/ 编译进二进制。
# 依赖：rustup（含 wasm32-unknown-unknown 目标）与 wasm-bindgen-cli。
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"
rustup target add wasm32-unknown-unknown 2>/dev/null || true
cargo build --release -p gejian-web --target wasm32-unknown-unknown
VER=$(grep -A1 '^name = "wasm-bindgen"$' Cargo.lock | grep version | head -1 | sed 's/.*"\(.*\)"/\1/')
if ! command -v wasm-bindgen >/dev/null 2>&1 || ! wasm-bindgen --version | grep -q "$VER"; then
  cargo install wasm-bindgen-cli --version "$VER" --locked
fi
mkdir -p web/static/pkg
wasm-bindgen target/wasm32-unknown-unknown/release/gejian_web.wasm \
  --target web --out-name app --out-dir web/static/pkg
echo "OK: web/static/pkg/app.js + app_bg.wasm (wasm-bindgen $VER)"
