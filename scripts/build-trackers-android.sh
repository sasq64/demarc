#!/usr/bin/env bash
# Cross-compile the pt2-clone and ft2-clone libretro cores for Android into
#   android/app/src/main/jniLibs/$ABI/lib{pt2,ft2}clone_libretro.so
# See docs/PT2.md and docs/FT2.md.
set -euo pipefail

cd "$(dirname "$0")/.."

export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$(ls -d "$ANDROID_HOME"/ndk/* | sort -V | tail -1)}"
ABI="${ABI:-arm64-v8a}"
# Bionic has iconv from 28 (ft2-clone uses it).
API=28
case "$ABI" in
    arm64-v8a|x86_64) ;;
    *) echo "unsupported ABI: $ABI" >&2; exit 2 ;;
esac
TC=$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin
OUTDIR=android/app/src/main/jniLibs/$ABI

# Only SDL2's headers are used. pkg-config would hand back /usr/include as well,
# which must not reach an Android compile, so it is pointed at a copy of them.
SDL=target/trackers-android/sdl2
SDL_HEADERS="${SDL_HEADERS:-/usr/include/SDL2}"
mkdir -p "$SDL/include"
rsync -a --delete "$SDL_HEADERS/" "$SDL/include/SDL2/"
cat > "$SDL/sdl2.pc" <<EOF
Name: sdl2
Description: SDL2 headers only
Version: 2.0.0
Cflags: -I$PWD/$SDL/include/SDL2
EOF
export PKG_CONFIG_LIBDIR=$PWD/$SDL PKG_CONFIG_PATH=

mkdir -p "$OUTDIR"
for CORE in pt2 ft2; do
    SRC=libretro/$CORE-clone
    [[ -d "$SRC" ]] || git clone --depth 1 -b libretro "https://github.com/sasq64/$CORE-clone" "$SRC"
    BUILD=target/trackers-android/$CORE/$ABI
    cmake -S "$SRC/libretro" -B "$BUILD" -G Ninja -DCMAKE_BUILD_TYPE=Release \
        -DCMAKE_TOOLCHAIN_FILE="$ANDROID_NDK_HOME/build/cmake/android.toolchain.cmake" \
        -DANDROID_ABI="$ABI" -DANDROID_PLATFORM="$API"
    ninja -C "$BUILD"
    OUT=$OUTDIR/lib${CORE}clone_libretro.so
    "$TC/llvm-strip" -o "$OUT" "$BUILD/${CORE}clone_libretro.so"
    echo "==> $OUT"
done
