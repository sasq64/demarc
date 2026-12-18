#!/usr/bin/env python3
"""Cut the csdb and demozoo dbs down to what minimarc shows, for the APK.

    android_dbs.py csdb IN OUT
    android_dbs.py demozoo IN OUT

csdb's download urls are shortened to the one-letter link classes of `LINK_BASES` in
crates/release-io/src/fetch.rs; `LINKS` here must match it.
"""
import re
import sys
from pathlib import Path

LINKS = {
    "A": "http://csdb.dk/getinternalfile.php",
    "B": "https://csdb.dk/getinternalfile.php",
    "C": "ftp://ftp.scs-trc.net/pub/c64",
    "D": "ftp://ftp.padua.org/pub/c64",
    "E": "ftp://c64.rulez.org/pub/c64",
}

AMIGA_PLATFORMS = {"Amiga", "Amiga AGA"}
AMIGA_CATEGORY = re.compile(
    r"Demo|Intro|\d+[kK] Intro|Cracktro|Invitation|Musicdisk|Diskmag|Slideshow"
)

DOS_PLATFORM = "MS-Dos"
DOS_CATEGORY = re.compile(
    r"Demo|Intro|\d+[bBkK] [Ii]ntro|Cracktro|Invitation|Musicdisk|Diskmag|Slideshow"
)
ATARI_PLATFORMS = {"Atari ST", "Atari Falcon"}
SPECTRUM_PLATFORM = "ZX Spectrum"
ATARI_XL_PLATFORM = "Atari XL"
CPC_PLATFORM = "Amstrad CPC"
TIC80_PLATFORM = "Tic-80"

# What an entry keeps of its platforms.
PLATFORMS = AMIGA_PLATFORMS | ATARI_PLATFORMS | {
    DOS_PLATFORM,
    SPECTRUM_PLATFORM,
    ATARI_XL_PLATFORM,
    CPC_PLATFORM,
    TIC80_PLATFORM,
    "C64",
}

# What pt2-clone and ft2-clone load, as minimarc's `tracker_core` names them.
MODULE = re.compile(
    r"(?i)(?:.*\.(?:mod|stk|nst|m15|xm|ft|s3m|stm|fst|digi|bem)|(?:mod|stk|xm)\.[^/]+)"
)
IFF = re.compile(r"(?i).*\.(?:iff|ilbm|lbm)")

ROOT = Path(__file__).resolve().parent.parent


def csdb_categories():
    src = (ROOT / "crates/database/src/csdb_latest.rs").read_text()
    block = re.search(r"pub const CATEGORIES[^=]*= &\[(.*?)\];", src, re.S)[1]
    return set(re.findall(r'"([^"]+)"', block))


def shorten(url):
    for code, base in LINKS.items():
        if url.startswith(base + "/"):
            return f"{code}:{url[len(base):]}"
    return url


def shorten_line(line):
    fields = line.split("\t")
    for i, f in enumerate(fields):
        if f.startswith("download:"):
            urls = f[len("download:") :].split(";")
            fields[i] = "download:" + ";".join(map(shorten, urls))
    return "\t".join(fields)


def code_table(header):
    table = {}
    for entry in header.split(","):
        code, _, name = entry.partition(":")
        table[code] = name
    return table


def fields(line):
    return line.rstrip("\n").split("\t")


def csdb(lines):
    keep = csdb_categories()
    for line in lines:
        if line.startswith("#"):
            yield line
            continue
        fs = fields(line)
        if any(f.startswith("download:") for f in fs) and any(
            f.startswith("category:") and f[len("category:") :] in keep for f in fs
        ):
            yield line


def keep_platforms(line, codes):
    """`line` with only the platforms in `codes`, so the rest are not listed."""
    return "\t".join(
        "p" + "".join(c for c in f[1:] if c in codes) if re.fullmatch(r"p\w+", f) else f
        for f in line.split("\t")
    )


def demozoo(lines):
    platforms, categories = {}, {}
    for line in lines:
        if line.startswith("#"):
            if line.startswith("# PLATFORMS "):
                platforms = code_table(line[len("# PLATFORMS ") :].rstrip("\n"))
            elif line.startswith("# CATEGORIES "):
                categories = code_table(line[len("# CATEGORIES ") :].rstrip("\n"))
            yield line
            continue
        if not platforms:
            continue
        fs = fields(line)
        plats = {platforms.get(c) for f in fs if re.fullmatch(r"p\w+", f) for c in f[1:]}
        cats = {categories.get(c) for f in fs if re.fullmatch(r"c\w+", f) for c in f[1:]}
        amiga = bool(plats & AMIGA_PLATFORMS)
        dos = DOS_PLATFORM in plats
        atari = bool(plats & ATARI_PLATFORMS)
        spectrum = SPECTRUM_PLATFORM in plats
        atari_xl = ATARI_XL_PLATFORM in plats
        cpc_or_tic = bool(plats & {CPC_PLATFORM, TIC80_PLATFORM})
        line = keep_platforms(line, {c for c, name in platforms.items() if name in PLATFORMS})
        names = [
            u.rsplit("/", 1)[-1]
            for f in fs
            if f.startswith("download:")
            for u in f[len("download:") :].split(";")
        ]
        party = any(f.startswith("party:") for f in fs)
        if "C64" in plats and names and (party or "Music" in cats):
            yield line
        elif amiga and any(c and AMIGA_CATEGORY.fullmatch(c) for c in cats):
            yield line
        elif dos and any(c and DOS_CATEGORY.fullmatch(c) for c in cats):
            yield line
        elif atari and any(c and DOS_CATEGORY.fullmatch(c) for c in cats):
            yield line
        elif spectrum and any(c and DOS_CATEGORY.fullmatch(c) for c in cats):
            yield line
        elif atari_xl and any(c and DOS_CATEGORY.fullmatch(c) for c in cats):
            yield line
        elif cpc_or_tic and any(c and DOS_CATEGORY.fullmatch(c) for c in cats):
            yield line
        elif (amiga or dos or not plats) and "Tracked Music" in cats:
            if names:
                yield line
        elif (amiga or not plats) and "Music" in cats:
            if names and MODULE.fullmatch(names[0]):
                yield line
        elif "Graphics" in cats and (amiga or (not plats and any(map(IFF.fullmatch, names)))):
            yield line


def main():
    kind, src, dst = sys.argv[1:]
    with open(src, encoding="utf-8") as f:
        lines = list(f)
    out = []
    if kind == "csdb":
        out = csdb(lines)
    elif kind == "demozoo":
        out = list(demozoo(lines))
        header = sum(1 for l in out if l.startswith("#"))
        out.insert(header, "# release_url:https://demozoo.org/productions/{id}/ release_css:demozoo.css\n")
    else:
        sys.exit(f"unknown db {kind}")
    with open(dst, "w", encoding="utf-8") as f:
        for line in out:
            f.write(line if kind != "csdb" or line.startswith("#") else shorten_line(line))


if __name__ == "__main__":
    main()
