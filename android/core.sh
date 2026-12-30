#!/bin/bash
# Builds the shop as a library for Android phones, so that one can run it without a PC (android/core).
# Usage: core.sh <folder for lib/> [kinds of phones, all three unless told otherwise]
# Needs Rust with the targets, and Android's NDK in ANDROID_NDK_LATEST_HOME or ANDROID_NDK_HOME.
set -e
here=$(cd "$(dirname "$0")" && pwd); to=$(realpath -m "$1"); shift
ndk=${ANDROID_NDK_LATEST_HOME:-$ANDROID_NDK_HOME}/toolchains/llvm/prebuilt/linux-x86_64/bin
# Newer phones keep memory in pages of 16 KB.
export RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"
all=()
for k in ${*:-aarch64 armv7 x86_64}; do
  case $k in aarch64) t=aarch64-linux-android c=$t abi=arm64-v8a;; armv7) t=armv7-linux-androideabi c=armv7a-linux-androideabi abi=armeabi-v7a;; x86_64) t=x86_64-linux-android c=$t abi=x86_64;; esac
  u=${t//-/_}
  export "CC_$u=$ndk/${c}26-clang" "CXX_$u=$ndk/${c}26-clang++" "AR_$u=$ndk/llvm-ar" "CARGO_TARGET_$(echo $u | tr a-z A-Z)_LINKER=$ndk/${c}26-clang"
  all+=("$t:$abi")
done
rustup target add "${all[@]%%:*}"
(cd "$here/core" && cargo build --release --locked --lib $(printf -- '--target %s ' "${all[@]%%:*}"))
for a in "${all[@]}"; do
  mkdir -p "$to/${a#*:}"
  cp "$here/core/target/${a%%:*}/release/libopenship.so" "$to/${a#*:}/"
done
ls -l "$to"/*/
