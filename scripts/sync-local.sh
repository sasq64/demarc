#!/usr/bin/env bash
# Copy new and changed files of local/ to the Local folder of the VR app, writable
# for the app. Deletes nothing on the headset.
#
#   scripts/sync-local.sh [package]    default: se.minnberg.demarc.quest.dev
#
# With several devices attached, set ANDROID_SERIAL.
set -euo pipefail

cd "$(dirname "$0")/.."

ADB="${ADB:-${ANDROID_HOME:-$HOME/Android/Sdk}/platform-tools/adb}"
PKG="${1:-se.minnberg.demarc.quest.dev}"
FILES=/sdcard/Android/data/$PKG/files

[[ -d local ]] || { echo "no local/ directory" >&2; exit 1; }
if ! state=$(timeout 10 "$ADB" get-state 2>&1) || [[ "$state" != device ]]; then
    echo "headset not ready: $state" >&2
    exit 1
fi
if ! "$ADB" shell "[ -d $FILES ]" </dev/null; then
    echo "no $FILES: install and start the app once (just vr)" >&2
    exit 1
fi

# Files made by adb belong to the shell user, and the app is not in their group.
open_up() {
    "$ADB" shell "find $FILES/local -user shell -exec chmod a+rwX {} +" </dev/null
}

# Size and name of each file that is not on the headset.
missing() {
    comm -23 \
        <(cd local && find . -type f -exec stat -c '%s %n' {} + | LC_ALL=C sort) \
        <("$ADB" shell "cd $FILES/local && find . -type f -exec stat -c '%s %n' {} +" </dev/null | tr -d '\r' | LC_ALL=C sort)
}
export LC_ALL=C

find local -type d | "$ADB" shell "cd $FILES && while IFS= read -r dir; do mkdir -p \"\$dir\" || exit 1; done"
open_up

# A push can report success and leave a file out.
for _ in 1 2 3; do
    "$ADB" push --sync local "$FILES/"
    left=$(missing)
    [[ -z "$left" ]] && break
done
open_up

if [[ -n "$left" ]]; then
    printf 'not copied:\n%s\n' "$left" >&2
    exit 1
fi
closed=$("$ADB" shell "find $FILES/local -user shell ! -perm -0006" </dev/null)
if [[ -n "$closed" ]]; then
    printf 'not writable for the app:\n%s\n' "$closed" >&2
    exit 1
fi
echo "==> local/ is in $FILES/local"
