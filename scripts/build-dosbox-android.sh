#!/usr/bin/env bash
# Cross-compile the dosbox-pure libretro core for Android into
#   android/app/src/main/jniLibs/$ABI/libdosbox_pure_libretro.so
set -euo pipefail

cd "$(dirname "$0")/.."

export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$(ls -d "$ANDROID_HOME"/ndk/* | sort -V | tail -1)}"
ABI="${ABI:-arm64-v8a}"
API=26
SRC=$PWD/libretro/dosbox-pure
OUT=android/app/src/main/jniLibs/$ABI/libdosbox_pure_libretro.so
BUILD=$PWD/target/dosbox-android

[[ -d "$SRC" ]] || git clone --depth 1 -b demarc https://github.com/sasq64/dosbox-pure "$SRC"

"$ANDROID_NDK_HOME/ndk-build" -j"$(nproc)" -C "$SRC" \
    NDK_PROJECT_PATH="$SRC" NDK_APPLICATION_MK="$SRC/jni/Application.mk" APP_BUILD_SCRIPT="$SRC/jni/Android.mk" \
    APP_ABI="$ABI" APP_PLATFORM="android-$API" APP_STL=c++_static \
    NDK_OUT="$BUILD/obj" NDK_LIBS_OUT="$BUILD/libs"

mkdir -p "$(dirname "$OUT")"
cp "$BUILD/libs/$ABI/libretro.so" "$OUT"
echo "==> $OUT"
