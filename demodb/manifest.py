#!/usr/bin/env python3
"""manifest — describe built databases so clients can tell when one changed.

    ./manifest.py [--previous old.json] csdb demozoo > manifest.json

For each name, `<name>.txt.gz` gets the sha256 of the uncompressed `<name>.txt`
(the .gz bytes change every build), the .gz size, and `updated`: when the
content last changed, carried over from --previous while the hash matches.
"""

import argparse
import datetime
import hashlib
import json
import os
import subprocess
import sys


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def commit():
    try:
        return subprocess.run(
            ["git", "rev-parse", "--short", "HEAD"],
            capture_output=True, text=True, check=True,
        ).stdout.strip()
    except (OSError, subprocess.CalledProcessError):
        return ""


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--previous", help="the last published manifest")
    ap.add_argument("names", nargs="+", help="db names, e.g. csdb demozoo")
    args = ap.parse_args()

    old = {}
    if args.previous and os.path.exists(args.previous):
        with open(args.previous) as f:
            old = json.load(f).get("files", {})

    now = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    files = {}
    for name in args.names:
        gz = f"{name}.txt.gz"
        digest = sha256(f"{name}.txt")
        prev = old.get(gz, {})
        files[gz] = {
            "sha256": digest,
            "size": os.path.getsize(gz),
            "updated": prev["updated"] if prev.get("sha256") == digest else now,
        }

    json.dump(
        {"version": 1, "built": now, "commit": commit(), "files": files},
        sys.stdout, indent=2,
    )
    print()


if __name__ == "__main__":
    main()
