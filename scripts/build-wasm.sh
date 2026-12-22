#!/usr/bin/env bash
# Builds the engine to WebAssembly and writes the JavaScript bindings to
# web/src/engine. Run it from anywhere.
#
# It needs the wasm32-unknown-unknown target and wasm-bindgen-cli 0.2.120, which
# must match the wasm-bindgen crate version. For release builds it also runs
# wasm-opt from binaryen when that is installed. If wasm-opt cannot read the
# module, for example because it is an old version, the unoptimised file is kept.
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
  # Name the features instead of using --all-features. Newer binaryen versions can switch on
  # experimental ones that browsers do not run yet.
  if wasm-opt -Oz \
    --enable-sign-ext --enable-mutable-globals --enable-nontrapping-float-to-int \
    --enable-bulk-memory --enable-multivalue --enable-reference-types \
    "$out/hopwise_engine_bg.wasm" -o "$out/optimized.wasm"; then
    mv "$out/optimized.wasm" "$out/hopwise_engine_bg.wasm"
  else
    rm -f "$out/optimized.wasm"
    echo "wasm-opt could not process the module, so the unoptimised build is kept." >&2
  fi
fi

ls -l "$out"
