#!/usr/bin/env bash
# Regenerate the Kotlin bindings from the android-ffi crate metadata.
# Commit the generated file; CI rebuilds the native library but does not need
# uniffi-bindgen unless this output changes.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

cargo build -p android-ffi --features cli

case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*) lib="target/debug/ciacco_android_ffi.dll"; bin="target/debug/uniffi-bindgen.exe" ;;
  Darwin)               lib="target/debug/libciacco_android_ffi.dylib"; bin="target/debug/uniffi-bindgen" ;;
  *)                    lib="target/debug/libciacco_android_ffi.so"; bin="target/debug/uniffi-bindgen" ;;
esac

"$bin" generate --library "$lib" --language kotlin \
  --out-dir devices/app/src/main/java --no-format
echo "Generated devices/app/src/main/java/io/ciacco/app/ffi/ciacco_android_ffi.kt"
