#!/usr/bin/env bash
# Install demarc on a Steam Deck memory card mounted on this machine.
#
#   steamdeck/install-card.sh [<mount point of the card>]
#
# The first time, also open "Install demarc" on the card in the Deck's Desktop
# Mode: Steam keeps its shortcuts on the Deck, not on the card.
set -euo pipefail

cd "$(dirname "$0")/.."
card=${1:-}
if [ -z "$card" ]; then
    mapfile -t found < <(find "/run/media/$USER" -mindepth 2 -maxdepth 2 -name libraryfolder.vdf -printf '%h\n' 2>/dev/null)
    if [ ${#found[@]} -ne 1 ]; then
        echo "Found ${#found[@]} Steam cards in /run/media/$USER, name one: $0 <mount point>" >&2
        exit 1
    fi
    card=${found[0]}
fi
if ! mountpoint -q "$card" || [ ! -w "$card" ]; then
    echo "$card is not a writable mounted card" >&2
    exit 1
fi
case $(findmnt -no FSTYPE "$card") in
    ext4 | btrfs) ;;
    *) echo "$card is not ext4 or btrfs, format it on the Deck" >&2; exit 1 ;;
esac

steamdeck/package.sh
stage=target/steamdeck/card
mkdir -p "$stage/art"
cp -r target/steamdeck/payload/. "$stage/"
rm "$stage/setup.sh"
cp steamdeck/card-setup.sh steamdeck/add_shortcut.py "$stage/"

# Steam's library pictures, from the logo without its background and the
# stripes of the icon.
logo=$stage/art/logo.png
sed -E '/^<rect width="1600"/s/<rect [^>]*\/><rect [^>]*\/>//' demarc-logo/art/logo.svg |
    rsvg-convert -w 2400 | magick - -trim +repage -resize 1280x "$logo"
rsvg-convert -w 1024 demarc-logo/art/icon.svg -o "$stage/art/icon.png"
picture() { # <file> <size> <logo width>
    magick "$stage/art/icon.png" -crop 8x1024+0+0 +repage -filter point -resize "$2!" \
        \( "$logo" -filter Lanczos -resize "$3x" \) -gravity center -composite "$stage/art/$1"
}
picture portrait.png 600x900 500
picture wide.png 920x430 640
magick "$stage/art/icon.png" -crop 8x1024+0+0 +repage -filter point -resize '1920x620!' "$stage/art/hero.png"

rsync -rlt --chmod=D755,F644 --info=progress2 "$stage/" "$card/demarc/"
chmod +x "$card"/demarc/{demarc-dev,demarc.sh,card-setup.sh,bin/*,glibc/*}
install -m 755 steamdeck/install-demarc.desktop "$card/Install demarc.desktop"
sync -f "$card"
echo "Installed to $card/demarc"
