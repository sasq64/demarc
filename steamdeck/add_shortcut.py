#!/usr/bin/env python3
"""Add the demarc in a directory to Steam's non-Steam games, with its pictures.

add_shortcut.py <demarc directory> [<Steam directory>]

Steam must not be running."""

import os
import shutil
import struct
import sys
import zlib
from pathlib import Path

NAME = "demarc"


def parse(data, pos):
    """A binary VDF map from `pos`, as a list of [type, key, value]."""

    def string(pos):
        end = data.index(0, pos)
        return data[pos:end], end + 1

    items = []
    while data[pos] != 8:
        kind = data[pos]
        key, pos = string(pos + 1)
        if kind == 0:
            value, pos = parse(data, pos)
        elif kind == 1:
            value, pos = string(pos)
        elif kind in (2, 7):
            size = 4 if kind == 2 else 8
            value, pos = data[pos : pos + size], pos + size
        else:
            raise ValueError(f"unknown VDF type {kind}")
        items.append([kind, key, value])
    return items, pos + 1


def dump(items):
    out = b""
    for kind, key, value in items:
        out += bytes([kind]) + key + b"\0"
        if kind == 0:
            out += dump(value)
        elif kind == 1:
            out += value + b"\0"
        else:
            out += value
    return out + b"\x08"


def get(items, key):
    for _, k, value in items:
        if k.lower() == key.lower().encode():
            return value
    return None


def put(items, kind, key, value):
    for item in items:
        if item[1].lower() == key.lower().encode():
            item[0], item[2] = kind, value
            return
    items.append([kind, key.encode(), value])


def add(config, app):
    path = config / "shortcuts.vdf"
    root = [[0, b"shortcuts", []]]
    if path.exists():
        data = path.read_bytes()
        root, end = parse(data, 0)
        if end != len(data) or dump(root) != data:
            sys.exit(f"{path} is not as expected, left alone")
        shutil.copy2(path, path.with_name("shortcuts.vdf.demarc-bak"))
    shortcuts = get(root, "shortcuts")

    exe = f'"{app}/demarc.sh"'.encode()
    entry = None
    for _, _, item in shortcuts:
        if get(item, "Exe") == exe:
            entry = item
    if entry is None:
        appid = zlib.crc32(exe + NAME.encode()) | 0x80000000
        entry = []
        shortcuts.append([0, str(len(shortcuts)).encode(), entry])
        for kind, key, value in [
            (2, "appid", struct.pack("<I", appid)),
            (1, "AppName", NAME.encode()),
            (1, "Exe", exe),
            (1, "StartDir", f'"{app}/"'.encode()),
            (1, "icon", b""),
            (1, "ShortcutPath", b""),
            (1, "LaunchOptions", b""),
            (2, "IsHidden", bytes(4)),
            (2, "AllowDesktopConfig", struct.pack("<I", 1)),
            (2, "AllowOverlay", struct.pack("<I", 1)),
            (2, "OpenVR", bytes(4)),
            (2, "Devkit", bytes(4)),
            (1, "DevkitGameID", b""),
            (2, "DevkitOverrideAppID", bytes(4)),
            (2, "LastPlayTime", bytes(4)),
            (1, "FlatpakAppID", b""),
            (0, "tags", []),
        ]:
            entry.append([kind, key.encode(), value])
    appid = struct.unpack("<I", get(entry, "appid"))[0]

    grid = config / "grid"
    grid.mkdir(exist_ok=True)
    for name, suffix in [
        ("portrait", "p"),
        ("wide", ""),
        ("hero", "_hero"),
        ("logo", "_logo"),
        ("icon", "_icon"),
    ]:
        shutil.copyfile(app / "art" / f"{name}.png", grid / f"{appid}{suffix}.png")
    put(entry, 1, "icon", str(grid / f"{appid}_icon.png").encode())

    tmp = path.with_name("shortcuts.vdf.demarc-new")
    tmp.write_bytes(dump(root))
    os.replace(tmp, path)
    print(f"Added {NAME} to Steam ({path})")


def main():
    app = Path(sys.argv[1]).resolve()
    steam = Path(sys.argv[2] if len(sys.argv) > 2 else Path.home() / ".local/share/Steam")
    configs = [
        p / "config"
        for p in (steam / "userdata").iterdir()
        if p.name.isdigit() and p.name != "0" and (p / "config").is_dir()
    ]
    if not configs:
        sys.exit(f"No Steam account in {steam}")
    for config in configs:
        add(config, app)


main()
