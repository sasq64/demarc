#!/usr/bin/env python3
"""Turn a Local folder with Books/ and Disks/ into one with a directory for each place.

  scripts/migrate-local.py <local>            says what it would do
  scripts/migrate-local.py <local> --apply    does it

Books/ becomes BookCase/ and Desk/, Disks/ becomes Shelf/ and Desk/, the looks of the documents go to
layout.toml, those of holders and boxes to a container.toml in each, and x.s1.d64 with x.s2.d64 to x.dd64,
also with _s1 and _s2.
"""

import argparse
import os
import re
import sys
import tomllib
from pathlib import Path

DOCUMENTS = (".pdf", ".cbz", ".cbr")
# Of 35, 40 and 42 tracks, without and with error info.
SECTORS = {n * size: n for n in (683, 768, 802) for size in (256, 257)}


def read(path):
    if not path.is_file():
        return {}
    try:
        return tomllib.loads(path.read_text())
    except (tomllib.TOMLDecodeError, UnicodeDecodeError) as e:
        sys.exit(f"{path}: {e}")


def merged(under, over):
    both = dict(under)
    for key, value in over.items():
        if isinstance(value, dict) and isinstance(both.get(key), dict):
            value = merged(both[key], value)
        both[key] = value
    return both


def text(value):
    if isinstance(value, bool):
        return str(value).lower()
    if isinstance(value, str):
        escaped = value.replace("\\", "\\\\").replace('"', '\\"')
        return '"' + re.sub(r"[\x00-\x1f\x7f]", lambda c: f"\\u{ord(c[0]):04x}", escaped) + '"'
    if isinstance(value, list):
        return "[" + ", ".join(map(text, value)) + "]"
    return str(value)


def lines(table, name=""):
    out = [f"{key} = {text(value)}" for key, value in table.items() if not isinstance(value, dict)]
    for key, value in table.items():
        if isinstance(value, dict):
            inner = f"{name}.{key}" if name else key
            out += ["", f"[{inner}]", *lines(value, inner)]
    return out


def visible(path):
    return sorted(p for p in path.iterdir() if not p.name.startswith(".")) if path.is_dir() else []


def join(front, back):
    if len(front) == len(back):
        return front + back
    count = max(SECTORS[len(front)], SECTORS[len(back)])
    return b"".join(side[: SECTORS[len(side)] * 256].ljust(count * 256, b"\0") for side in (front, back))


class Migration:
    def __init__(self, local):
        self.local = local
        self.moves = []  # from, to
        self.joins = []  # front, back, to
        self.writes = {}  # path: text
        self.containers = []
        self.drops = []  # what is in the new files
        self.left = []
        self.looks = []  # directory, name, look

    def move(self, path, to):
        self.moves.append((path, to))

    def look(self, table, directory):
        """Without the container, and with the font as seen from the Local folder."""
        table = {key: value for key, value in table.items() if key != "container"}
        font = table.get("spine", {}).get("font")
        if font:
            font = os.path.relpath(directory / font, self.local)
            table["spine"] = {**table["spine"], "font": font}
        return table

    def documents(self, directory, to, shared, in_holder):
        own = directory / "layout.toml"
        for path in visible(directory):
            if path.is_dir() or path == own:
                continue
            if path.suffix.lower() not in DOCUMENTS:
                if path.suffix == ".toml" and any(path.with_suffix(kind).exists() for kind in DOCUMENTS):
                    self.drops.append(path)
                else:
                    self.move(path, to / path.name)
                continue
            look = merged(shared, self.look(read(path.with_suffix(".toml")), directory))
            if in_holder:
                look.setdefault("magazine", True)
            self.looks.append((directory, path.name, look))
            self.move(path, to / path.name)
        if own.exists():
            self.drops.append(own)

    def holders(self, directory, look, container):
        table = read(directory / "layout.toml")
        look = merged(look, self.look(table, directory))
        own = table.get("container", {})
        container = merged({k: v for k, v in container.items() if k != "label"}, own)
        inner = [path for path in visible(directory) if path.is_dir()]
        if not inner:
            to = self.local / "BookCase" / directory.name
            if any(to == other for _, other in self.moves if other.parent == self.local / "BookCase"):
                sys.exit(f"{directory}: a file has that name")
            self.documents(directory, to, look, True)
            self.container(to, container)
            return
        self.left += [path for path in visible(directory) if path.is_file() and path.name != "layout.toml"]
        if (directory / "layout.toml").exists():
            self.drops.append(directory / "layout.toml")
        for path in inner:
            self.holders(path, look, container)

    def container(self, to, table):
        if to in self.containers:
            sys.exit(f"two directories would be {to}")
        self.containers.append(to)
        if table:
            self.writes[to / "container.toml"] = "\n".join([*lines(table), ""])

    def floppies(self, directory, to):
        for path in visible(directory):
            if path.is_dir() or path.name == "layout.toml":
                continue
            side = re.fullmatch(r"(.+)([._])s([12])\.d64", path.name, re.I)
            if side:
                other = {p.name.lower(): p for p in visible(directory)}.get(f"{side[1]}{side[2]}s{3 - int(side[3])}.d64".lower())
                sizes = [p.stat().st_size for p in (path, other) if p]
                if other and all(size in SECTORS for size in sizes):
                    if side[3] == "1":
                        self.joins.append((path, other, to / f"{side[1]}.dd64"))
                    continue
                if not other and side[2] == ".":
                    # Its label and the like have the name without the side.
                    self.move(path, to / f"{side[1]}.d64")
                    continue
            self.move(path, to / path.name)

    def plan(self):
        local, books, disks = self.local, self.local / "Books", self.local / "Disks"
        self.documents(books, local / "BookCase", self.look(read(books / "layout.toml"), books), False)
        for path in visible(books):
            if path.is_dir() and path.name == "Desk":
                self.documents(path, local / "Desk", self.look(read(path / "layout.toml"), path), False)
                self.left += [inner for inner in visible(path) if inner.is_dir()]
            elif path.is_dir():
                self.holders(path, {}, {})
        self.floppies(disks, local / "Desk")
        for path in visible(disks):
            if path.is_dir():
                to = local / "Shelf" / path.name
                self.floppies(path, to)
                self.container(to, read(path / "layout.toml").get("container", {}))
                self.left += [inner for inner in visible(path) if inner.is_dir()]
                if (path / "layout.toml").exists():
                    self.drops.append(path / "layout.toml")
        known = ("Books", "Disks", "Wall", "BookCase", "Shelf", "Desk", "NightStand")
        self.left += [path for path in visible(local) if path.is_dir() and path.name not in known]
        sections = self.sections()
        if sections:
            self.writes[local / "layout.toml"] = "\n".join(sections)

    def sections(self):
        """One for each look in a directory: a prefix for the one that most have, where that is for no other file."""
        directories, wide, narrow, names = {}, [], [], set()
        for directory, name, look in self.looks:
            directories.setdefault(directory, []).append((name, look))
        everywhere = {}
        for _, name, look in self.looks:
            if everywhere.setdefault(name.lower(), look) != look:
                print(f"note: files called {name} differ, and will look alike", file=sys.stderr)
        for directory, files in directories.items():
            groups = []
            for name, look in files:
                group = next((group for group in groups if group[0] == look), None)
                if group:
                    group[1].append(name)
                else:
                    groups.append((look, [name]))
            groups.sort(key=lambda group: -len(group[1]))
            stem = re.sub(r"\W+", "_", directory.name).strip("_").lower() or "books"
            for i, (look, own) in enumerate(groups):
                if not look:
                    continue
                pattern = own[0] if len(own) == 1 else own
                prefix = os.path.commonprefix([name.lower() for name, _ in files])
                others = {name.lower() for other, name, _ in self.looks if other != directory}
                extensions = {Path(name).suffix.lower() for name, _ in files}
                # The sections of the others have to say all that this one does, as they go over it.
                is_under = all(set(paths(look)) <= set(paths(other)) for other, _ in groups[1:])
                has_prefix = i == 0 and len(files) > 1 and prefix and len(extensions) == 1 and is_under
                if has_prefix and "*" not in prefix and "?" not in prefix and not any(o.startswith(prefix) for o in others):
                    pattern = own[0][: len(prefix)] + "*" + Path(own[0]).suffix
                name = stem if i == 0 else f"{stem}_{i + 1}"
                while name in names:
                    name += "_"
                names.add(name)
                section = ["", f"[{name}]", *lines({"pattern": pattern, **look}, name)]
                (wide if isinstance(pattern, str) and "*" in pattern else narrow).append(section)
        return [line for section in wide + narrow for line in section][1:] + [""] if wide or narrow else []

    def check(self):
        targets = [to for _, to in self.moves] + [to for _, _, to in self.joins] + list(self.writes)
        seen = {}
        for to in targets:
            if to.exists() or seen.setdefault(str(to).lower(), to) is not to:
                sys.exit(f"{to} is there already, or two files would be it")

    def show(self):
        name = lambda path: path.relative_to(self.local)
        for path, to in self.moves:
            print(f"move   {name(path)} -> {name(to)}")
        for front, back, to in self.joins:
            print(f"join   {name(front)} + {name(back)} -> {name(to)}")
        for path in self.drops:
            print(f"remove {name(path)}")
        for path in self.left:
            print(f"leave  {name(path)}")
        for path, content in self.writes.items():
            print(f"write  {name(path)}")
            print("".join(f"       | {line}\n" for line in content.splitlines()), end="")

    def apply(self):
        for directory in self.containers:
            directory.mkdir(parents=True, exist_ok=True)
        for path, content in self.writes.items():
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(content)
        for front, back, to in self.joins:
            to.parent.mkdir(parents=True, exist_ok=True)
            to.write_bytes(join(front.read_bytes(), back.read_bytes()))
            front.unlink()
            back.unlink()
        for path, to in self.moves:
            to.parent.mkdir(parents=True, exist_ok=True)
            path.rename(to)
        for path in self.drops:
            path.unlink()
        for old in ("Books", "Disks"):
            # Only those with nothing in them.
            for directory, _, _ in os.walk(self.local / old, topdown=False):
                if not os.listdir(directory):
                    os.rmdir(directory)


def paths(table, before=()):
    for key, value in table.items():
        if isinstance(value, dict):
            yield from paths(value, (*before, key))
        else:
            yield (*before, key)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("local", type=Path)
    parser.add_argument("--apply", action="store_true")
    args = parser.parse_args()
    if not any((args.local / old).is_dir() for old in ("Books", "Disks")):
        sys.exit(f"no Books or Disks in {args.local}")
    migration = Migration(args.local)
    migration.plan()
    migration.check()
    migration.show()
    if args.apply:
        migration.apply()
    else:
        print("nothing was changed: --apply does it")


if __name__ == "__main__":
    main()
