#!/usr/bin/env bash
# Builds the engine to WebAssembly and writes the JavaScript bindings to
# web/src/engine. Run from anywhere. Needs the wasm32 target, wasm-bindgen-cli
# 0.2.120 and, for release builds, wasm-opt (all of them are in the Nix shell).
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
profile="${1:-release}"
out="$root/web/src/engine"

cd "$root"
if [ "$profile" = "release" ]; then
  cargo build -p hopwise-wasm --target wasm32-unknown-unknown --release
else
  cargo build -p hopwise-wasm --target wasm32-unknown-unknown
fi

rm -rf "$out"
mkdir -p "$out"
wasm-bindgen \
  --target web \
  --out-dir "$out" \
  --out-name hopwise_engine \
  "target/wasm32-unknown-unknown/$profile/hopwise_wasm.wasm"

if [ "$profile" = "release" ] && command -v wasm-opt >/dev/null 2>&1; then
  wasm-opt -Oz --enable-bulk-memory --enable-nontrapping-float-to-int \
    "$out/hopwise_engine_bg.wasm" -o "$out/hopwise_engine_bg.wasm"
fi

ls -l "$out"
