#!/usr/bin/env bash
# Build libciacco_android_ffi.so for every Android ABI packaged by the app.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

if [[ -z "${ANDROID_NDK_HOME:-}" ]]; then
  sdk="${ANDROID_SDK_ROOT:-${ANDROID_HOME:-}}"
  if [[ -z "$sdk" ]]; then
    echo "Set ANDROID_NDK_HOME or ANDROID_SDK_ROOT." >&2
    exit 1
  fi
  # Highest installed NDK, mirroring Gradle's own resolution.
  ANDROID_NDK_HOME="$(find "$sdk/ndk" -mindepth 1 -maxdepth 1 -type d | sort -V | tail -n 1)"
  export ANDROID_NDK_HOME
fi

profile="${1:---release}"
case "$profile" in
  --release|--debug) ;;
  *) echo "Usage: $0 [--release|--debug]" >&2; exit 2 ;;
esac

# NDK r28+ links 16 KB-aligned by default; keep it explicit for newer devices.
page_flag="-C link-arg=-Wl,-z,max-page-size=16384"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="${CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS:-$page_flag}"
export CARGO_TARGET_X86_64_LINUX_ANDROID_RUSTFLAGS="${CARGO_TARGET_X86_64_LINUX_ANDROID_RUSTFLAGS:-$page_flag}"

cargo ndk \
  -t arm64-v8a -t x86_64 -P 26 \
  --link-libcxx-shared \
  -o devices/app/src/main/jniLibs \
  build --locked -p android-ffi "$profile"

for abi in arm64-v8a x86_64; do
  lib="devices/app/src/main/jniLibs/$abi/libciacco_android_ffi.so"
  [[ -f "$lib" ]] || { echo "Missing $lib" >&2; exit 1; }
  echo "Built $lib"
done
