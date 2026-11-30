#!/usr/bin/env bash
# Cross-compile the hatari libretro core for Android into
#   android/app/src/main/jniLibs/$ABI/libhatari_libretro.so
# The buildbot's has other core options than the fork demarc runs.
set -euo pipefail

cd "$(dirname "$0")/.."

export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$(ls -d "$ANDROID_HOME"/ndk/* | sort -V | tail -1)}"
ABI="${ABI:-arm64-v8a}"
API=26
SRC=libretro/hatari
OUT=android/app/src/main/jniLibs/$ABI/libhatari_libretro.so
BUILD=target/hatari-android/$ABI

[[ -d "$SRC" ]] || git clone --depth 1 -b demarc https://github.com/sasq64/hatari "$SRC"

# Only SDL2's headers are used, the host's will do.
cmake -S "$SRC" -B "$BUILD" -G Ninja -DCMAKE_BUILD_TYPE=Release \
    -DENABLE_LIBRETRO=ON -DENABLE_HATARI=OFF -DENABLE_TOOLS=OFF -DENABLE_STATIC_ZLIB=ON \
    -DCMAKE_C_FLAGS=-fvisibility=hidden -DCMAKE_CXX_FLAGS=-fvisibility=hidden \
    -DCMAKE_TOOLCHAIN_FILE="$ANDROID_NDK_HOME/build/cmake/android.toolchain.cmake" \
    -DANDROID_ABI="$ABI" -DANDROID_PLATFORM="$API"
ninja -C "$BUILD" hatari_libretro

mkdir -p "$(dirname "$OUT")"
"$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-strip" \
    -o "$OUT" "$BUILD/src/hatari_libretro.so"
echo "==> $OUT"
