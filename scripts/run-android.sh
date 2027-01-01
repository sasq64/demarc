#!/usr/bin/env bash
# Build `minimarc`, or `demarc-vr`, as an Android cdylib, package it into an APK with the VICE,
# amiberry, dosbox-pure, hatari, fuse, atari800, cap32, tic80 and tracker cores, the csdb database and the fast-load cartridge, install and launch it.
# See docs/ANDROID.md.
#
#   scripts/run-android.sh            dev build: se.minnberg.demarc.dev, debug
#                                     key, beside the Play version
#   scripts/run-android.sh --release  the Play package, signed with the upload key
#   scripts/run-android.sh --quest    the VR app for Meta Quest, see docs/QUEST.md
#   scripts/run-android.sh --logcat   also stream the app's log until ctrl-c
#   scripts/run-android.sh --bundle   build the Play Store .aab instead; no install
#                                     (VERSION_CODE=N sets its versionCode)
set -euo pipefail

cd "$(dirname "$0")/.."

export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$(ls -d "$ANDROID_HOME"/ndk/* | sort -V | tail -1)}"
# AGP does not run on JDK 26, which is what this machine's `java` is.
if [[ -z "${JAVA_HOME:-}" ]]; then
    for jbr in /opt/android-studio/jbr "$HOME/sdk/android-studio/jbr" "$HOME/.local/share/mise/installs/java/21"; do
        if [[ -d "$jbr" ]]; then export JAVA_HOME=$jbr; break; fi
    done
fi
ADB="$ANDROID_HOME/platform-tools/adb"

# ABI=x86_64 for the emulator.
ABI="${ABI:-arm64-v8a}"
# 26 is where AAudio — cpal's Android backend — starts.
API=26
PKG=se.minnberg.demarc
ACTIVITY=com.demarc.c64.MiniActivity
CORES=(vice_x64sc fuse atari800 cap32 tic80)
JNILIBS=android/app/src/main/jniLibs/$ABI
ASSETS=android/app/src/main/assets

SUFFIX=.dev
TYPE=debug
FLAVOR=phone
CRATE=minimarc
LOGCAT=0
BUNDLE=0

for arg in "$@"; do
    case "$arg" in
        --release) SUFFIX=; TYPE=release ;;
        --quest) FLAVOR=quest; PKG=$PKG.quest; CRATE=demarc-vr ;;
        --logcat) LOGCAT=1 ;;
        --bundle) BUNDLE=1; SUFFIX=; TYPE=release ;;
        *) echo "unknown option: $arg" >&2; exit 2 ;;
    esac
done
PKG=$PKG$SUFFIX
[[ "$BUNDLE" == 1 ]] && OUTPUT=bundle || OUTPUT=assemble
GRADLE_TASK=$OUTPUT${FLAVOR^}${TYPE^}
APK=android/app/build/outputs/apk/$FLAVOR/$TYPE/app-$FLAVOR-$TYPE.apk

# Cores cannot be downloaded at runtime — Android will not load code out of the
# app's writable data dir — so the cores are packaged beside our own library.
for CORE in "${CORES[@]}"; do
    [[ -f "$JNILIBS/lib${CORE}_libretro.so" ]] && continue
    echo "==> fetching $CORE for $ABI"
    url=https://buildbot.libretro.com/nightly/android/latest/$ABI/${CORE}_libretro_android.so.zip
    tmp=$(mktemp -d)
    curl -sSfL -o "$tmp/core.zip" "$url"
    unzip -qo "$tmp/core.zip" -d "$tmp"
    mkdir -p "$JNILIBS"
    mv "$tmp/${CORE}_libretro_android.so" "$JNILIBS/lib${CORE}_libretro.so"
    rm -rf "$tmp"
done
# The buildbot has no amiberry for Android; scripts/build-amiberry-android.sh
# again picks up changes in external/amiberry.
[[ -f "$JNILIBS/libamiberry_libretro.so" ]] || ABI=$ABI scripts/build-amiberry-android.sh
ABI=$ABI scripts/build-trackers-android.sh
[[ -f "$JNILIBS/libdosbox_pure_libretro.so" ]] || ABI=$ABI scripts/build-dosbox-android.sh
[[ -f "$JNILIBS/libhatari_libretro.so" ]] || ABI=$ABI scripts/build-hatari-android.sh

mkdir -p "$ASSETS"
rm -f "$ASSETS/csdb.txt.gz"
cp -u system/vice/C64/*.crt system/web/*.css system/dos/dos4gw.exe system/hatari/BOOT.ST "$ASSETS/"
# What fuse does not have built in: `FUSE_ROMS` in startup.rs.
cp -u system/fuse/{256s-?,128p-?,trdos}.rom "$ASSETS/"
# The csdb and demozoo entries, each with the comment lines right above it.
awk '
    /^\[[a-z]+\.[0-9]+\]$/ { keep = /^\[(csdb|zoo)\./; if (keep) printf "%s", pend; pend = "" }
    keep { print; next }
    /^#/ { pend = pend $0 "\n"; next }
    { pend = "" }
' system/overrides.toml > "$ASSETS/overrides.toml"

# The dbs are downloaded at startup (crates/mini-player/src/dbsync.rs); gradle
# packages everything in assets, so drop the copies once shipped.
rm -f "$ASSETS/csdb.txt" "$ASSETS/demozoo-mini.txt" "$ASSETS/demozoo-amiga.txt"
# The drives amiberry boots a release from, and WHDLoad.
rm -f "$ASSETS/amiga.zip"
(cd system && zip -qr "../$ASSETS/amiga.zip" ami13 amihdd amiga/WHDBoot amiga/floppy_sounds)

if [[ "$FLAVOR" == quest ]]; then
    PACKS=android/app/src/quest/assets/packs
    rm -rf "$PACKS"
    mkdir -p "$PACKS"
    cp models/packs/*.pack models/room/room.pack models/party/party.pack models/recroom/recroom.pack "$PACKS/"
    # Part of room.pack.
    rm -f "$PACKS"/{books,boombox}.pack
fi

# One codegen unit for these takes over a minute, 16 take 15 s.
SPLIT=(--config "profile.android.package.$CRATE.codegen-units=16"
    --config 'profile.android.package.mini-player.codegen-units=16')
[[ "$BUNDLE" == 1 ]] && SPLIT=()
echo "==> cargo ndk ($ABI, API $API)"
# The cores are for every flavour, our own library is not.
OWN=android/app/src/$FLAVOR/jniLibs
cargo ndk -t "$ABI" -P "$API" -o "$OWN" \
    build -p "$CRATE" --lib --profile android "${SPLIT[@]}"
# sevenz-rust2 also builds as a cdylib, which cargo-ndk copies along.
rm -f "$OWN/$ABI"/libsevenz_rust2-*.so "$OWN/$ABI/libretro_core.so"
# Left over from when it was built for every flavour.
rm -f "$JNILIBS"/lib{minimarc,sevenz_rust2-*,retro_core}.so
# Left over from before amiberry; gradle packages everything in jniLibs.
rm -f "$JNILIBS/libpuae_libretro.so"

echo "==> gradle $GRADLE_TASK"
# Updated in place it keeps the old files' space.
rm -f "$APK"
(cd android && ./gradlew --console=plain -Pabi="$ABI" -PversionCode="${VERSION_CODE:-1}" "$GRADLE_TASK")

if [[ "$BUNDLE" == 1 ]]; then
    echo "==> android/app/build/outputs/bundle/${FLAVOR}Release/app-$FLAVOR-release.aab"
    exit 0
fi

echo "==> install ($(du -h "$APK" | cut -f1))"
# A Play install is signed with a different key and cannot be updated over.
if ! "$ADB" install -r "$APK"; then
    echo "==> uninstalling the existing $PKG and retrying"
    "$ADB" uninstall "$PKG" || true
    "$ADB" install "$APK"
fi

echo "==> launch"
"$ADB" logcat -c || true
"$ADB" shell am start -n "$PKG/$ACTIVITY"

if [[ "$LOGCAT" == 1 ]]; then
    echo "==> logcat (ctrl-c to stop)"
    "$ADB" logcat demarc:V retro:V RustStdoutStderr:V "*:E"
else
    echo "==> done. logs:  adb logcat demarc:V '*:E'"
fi
