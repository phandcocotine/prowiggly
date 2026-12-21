#!/bin/bash
set -euo pipefail
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"
cd "$SRCROOT"
case "$PLATFORM_NAME" in
    iphoneos) target=aarch64-apple-ios ;;
    iphonesimulator) target=aarch64-apple-ios-sim ;;
    *) exit 1 ;;
esac
unset CARGO_TARGET_DIR
profile=debug
flags=()
if [[ "$CONFIGURATION" == Release ]]; then
    profile=release
    flags+=(--release)
fi
cargo build --locked --lib --target "$target" ${flags[@]+"${flags[@]}"}
cp "target/$target/$profile/libprowiggly_ipad.a" "$BUILT_PRODUCTS_DIR/"
