#!/bin/sh
set -eu
cd "$(dirname "$0")"
ndk=${ANDROID_NDK_HOME:-${ANDROID_NDK_ROOT:-}}
tools="$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin"
[ -x "$tools/clang" ] || { echo 'Set ANDROID_NDK_HOME to the Linux Android NDK' >&2; exit 1; }

build_controller() {
  target="$1"
  linker="$tools/${2}21-clang"
  key=$(printf '%s' "$target" | tr 'a-z-' 'A-Z_')
  env "CARGO_TARGET_${key}_LINKER=$linker" cargo build --manifest-path controller/Cargo.toml --locked --release --target "$target"
  cp "controller/target/$target/release/rillproxy-control" "payload/$3"
}

mkdir -p payload
./hotspot/build.sh
build_controller aarch64-linux-android aarch64-linux-android arm64
build_controller armv7-linux-androideabi armv7a-linux-androideabi arm
build_controller x86_64-linux-android x86_64-linux-android x64
build_controller i686-linux-android i686-linux-android x86

(
  cd dashboard
  pnpm install --frozen-lockfile --ignore-scripts
  pnpm run build:no-fonts
  cp LICENSE ../webroot/RILLPROXY-WEBUI-LICENSE.txt
)
version=$(sed -n 's/^version=//p' module.prop)
archive="rillproxy-$version.zip"
rm -f "$archive"
zip -qrX "$archive" META-INF webroot payload/arm64 payload/arm payload/x64 payload/x86 payload/hotspot.dex \
  module.prop customize.sh rillproxy_service.sh action.sh rillproxyctl uninstall.sh LICENSE README.md
zip -qX "$archive" -@ < package-files.txt
unzip -tq "$archive"
