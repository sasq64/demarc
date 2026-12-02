#!/usr/bin/env bash
# Runs on the Deck, in Desktop Mode, from the card install-card.sh wrote:
# copies the databases, sets up wine and adds demarc to Steam.
set -euo pipefail

cd "$(dirname "$(readlink -f "$0")")"
if [ ! -d ~/.local/share/Steam/userdata ]; then
    echo "No Steam account found here, run this on the Deck" >&2
    exit 1
fi
if pgrep -x 'gamescope|gamescope-wl' >/dev/null; then
    echo "Switch to Desktop Mode first: Steam has to be closed" >&2
    exit 1
fi

mkdir -p ~/.config/demarc/demodb
cp demodb/*.txt.gz ~/.config/demarc/demodb/

echo "Setting up wine (needs internet)"
PATH="$PWD/bin:$PATH" ./glibc/ld-linux-x86-64.so.2 --library-path ./glibc:/usr/lib \
    ./demarc-dev --setup-wine ||
    echo "Wine setup reported problems. Only Windows demos need it."

# Steam rewrites shortcuts.vdf when it exits.
was_running=
if pgrep -x steam >/dev/null; then
    was_running=1
    echo "Closing Steam"
    steam -shutdown >/dev/null 2>&1 || true
    for _ in $(seq 60); do
        pgrep -x steam >/dev/null || break
        sleep 1
    done
    if pgrep -x steam >/dev/null; then
        echo "Steam did not close. Close it and run this again" >&2
        exit 1
    fi
fi
status=0
python3 add_shortcut.py "$PWD" || status=$?
if [ -n "$was_running" ]; then
    setsid -f steam -silent >/dev/null 2>&1 </dev/null || true
fi
exit $status
