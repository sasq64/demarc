#!/usr/bin/env -S uv run -q --script
# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy", "pillow", "astc-encoder-py"]
# ///
"""Rebuild what has changed: the models, the room with its lightmaps, the party, and the packs.
  ./make.py [-v] [-j 4] [step ...]     the steps named and what they need, or all
  ./make.py --touch [step ...]         only record what is there as up to date
A step is a directory here, `shell`, `room.pack`, `<model>.pack` or `objects.json`. Goes by the files' content, which
is remembered in .make.json."""

import argparse
import hashlib
import importlib.util
import json
import os
import re
import shlex
import subprocess
import sys
import tempfile
import threading
import time
from concurrent.futures import FIRST_COMPLETED, ThreadPoolExecutor, wait
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from pack import Glb
from pack_objects import MODELS

STATE = HERE / ".make.json"
NOT_BUILDING = ("render", "verify", "compare", "pack_")  # scripts that a build does not run
# What a model reads outside its own scripts. `atlas.py` and `room/plan.py` are found by their imports.
READS = {
    "a1200": ["a1200/fonts/*"], "atari800xl": ["a1200/fonts/*"], "atarist": ["a1200/fonts/*"], "spectrum": ["a1200/fonts/*"],
    "c64": ["../demarc-logo/C64Keyboard-Regular.otf"], "books": ["books/covers/*"],
    "bookcase": ["desk/make_textures.py"], "shelf": ["desk/make_textures.py"],
    "diskbox525": ["media/layout.py", "media/make_textures.py"],
}


def sha(data):
    return hashlib.sha256(data if isinstance(data, bytes) else repr(data).encode()).hexdigest()[:20]


def hashed(paths):
    return {p: sha((HERE / p).read_bytes()) for p in sorted(paths)}


def files(*patterns):
    found = [sorted(os.path.normpath(p) for p in map(str, HERE.glob(pattern)) if os.path.isfile(p)) if ".." not in pattern
             else [HERE / pattern] for pattern in patterns]
    return [os.path.relpath(p, HERE) for some in found for p in some]


def scripts(directory):
    return [p for p in files(f"{directory}/*.py", f"{directory}/*.sh") if not Path(p).name.startswith(NOT_BUILDING)]


def load_plan():
    spec = importlib.util.spec_from_file_location("room_plan", HERE / "room/plan.py")
    plan = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(plan)
    return plan


PLAN = load_plan()


def plan_values(paths):
    """What these scripts use of room/plan.py, so that the rest of it can change without them."""
    text = "\n".join((HERE / p).read_text() for p in paths)
    names = set(re.findall(r"\b(?:plan|P)\.([A-Za-z_]\w*)", text)) & set(vars(PLAN))
    if any(callable(getattr(PLAN, n)) for n in names):
        return hashed(["room/plan.py"])
    return {f"plan.{n}": sha(getattr(PLAN, n)) for n in sorted(names)}


def geometry(path):
    """What of a .glb matters to a lightmap: all but its textures, unless they shine. Not its normals either: they
    vary in the fourth decimal from build to build, and smooth against flat shows in the vertices."""
    glb = Glb(HERE / path)
    doc = glb.doc
    skip = {im["bufferView"] for im in doc.get("images", ())}
    skip |= {doc["accessors"][i]["bufferView"] for m in doc["meshes"] for p in m["primitives"]
             for k, i in p["attributes"].items() if k in ("NORMAL", "TANGENT")}
    shining = {doc["textures"][m["emissiveTexture"]["index"]]["source"] for m in doc["materials"] if "emissiveTexture" in m}
    skip -= {doc["images"][i]["bufferView"] for i in shining}
    head = {k: doc.get(k) for k in ("nodes", "meshes", "materials", "accessors", "scenes")}
    return sha(json.dumps(head).encode() + b"".join(glb.view(i) for i in range(len(doc["bufferViews"])) if i not in skip))


def lightmap_uvs():
    glb = Glb(HERE / "room/room.glb")
    return sha(b"".join(glb.array(p["attributes"]["TEXCOORD_1"]).tobytes() for m in glb.doc["meshes"] for p in m["primitives"]
                        if "TEXCOORD_1" in p["attributes"]))


class Step:
    def __init__(self, name, outputs, command, inputs, needs=frozenset(), quick=None):
        """`quick` is a shorter command, the inputs it can not take a change of, and the outputs it starts from."""
        self.name, self.outputs, self.command, self.inputs = name, outputs, command, inputs
        self.needs, self.quick = needs, quick


def room_glbs(name):
    text = (HERE / "room/build_room.py").read_text()
    return re.findall(r'"([\w/]+\.glb)"', re.search(rf"^{name} = \((.*?)\)\n(?=\S)", text, re.S | re.M)[1])


def steps():
    models = sorted(p.parent.name for p in HERE.glob("*/build.sh") if p.parent.name not in ("room", "party"))
    out = []
    owner = {"room/shell.glb": "shell"}
    for m in models:
        glbs = [p for p in MODELS.values() if p.startswith(m + "/")] or [f"{m}/{m}.glb"]
        owner.update((p, m) for p in glbs)

        def inputs(m=m):
            paths = scripts(m) + files(*READS.get(m, ()))
            text = "\n".join((HERE / p).read_text() for p in paths if p.endswith(".py"))
            if re.search(r"^\s*(import|from) atlas\b", text, re.M):
                paths.append("atlas.py")
            return hashed(paths) | (plan_values([p for p in paths if p.startswith(m + "/") and p.endswith(".py")])
                                    if re.search(r"^\s*import plan\b", text, re.M) else {})

        out.append(Step(m, glbs, [f"{m}/build.sh"], inputs))

    shell = ["room/build_shell.py", "room/build_shell.sh", "room/shell_layout.py", "room/shell_textures.py", "room/posters.py"]
    fixed = lambda: hashed(shell) | plan_values(p for p in shell if p.endswith(".py"))
    out.append(Step("shell", ["room/shell.glb", "room/shell.blend"], ["room/build_shell.sh"],
                    lambda: fixed() | hashed(p for p in files("room/posters/*") if not p.endswith(".md")),
                    quick=(["room/build_shell.sh", "posters"], fixed, ["room/shell.blend"])))

    parts, props = room_glbs("PARTS"), room_glbs("PROPS")
    lights = [f"room/textures/room_light_{k}.png" for k in PLAN.LIGHT_COLORS]
    room = ["room/build_room.py", "room/seams.py"]
    bake = lambda: hashed(room) | plan_values(room) | {f"geometry of {p}": geometry(p) for p in parts}
    out.append(Step("room", ["room/room.glb", *lights], ["room/build.sh"],
                    lambda: bake() | hashed([*parts, *props, "room/build.sh"]), {owner[p] for p in parts + props},
                    quick=(["room/build.sh", "nobake"], bake, lights)))
    out.append(Step("room.pack", ["room/room.pack"], [sys.executable, "room/pack_room.py"],
                    lambda: hashed(["room/room.glb", *lights, "room/plan.py", "room/pack_room.py", "pack.py"]), {"room"}))

    seen = ["bigscreen/bigscreen.glb", "c64/c64.glb"]
    lights = [f"party/textures/party_light_{k}.png" for k in ("wash", "screens", "big")]
    out.append(Step("party", ["party/party.glb", *lights], ["party/build.sh", "textures"],
                    lambda: hashed(scripts("party") + seen), {owner[p] for p in seen}))
    out.append(Step("party.pack", ["party/party.pack"], [sys.executable, "party/pack_party.py"],
                    lambda: hashed(["party/party.glb", *lights, "party/plan.py", "party/pack_party.py", "pack.py"]), {"party"}))

    # The rec room's parts and its bake are built by hand, see recroom/README.md.
    lights = [f"recroom/textures/recroom_light_{k}.png" for k in ("lamp", "tv", "floor", "room")]
    out.append(Step("recroom.pack", ["recroom/recroom.pack"], [sys.executable, "recroom/pack_recroom.py"],
                    lambda: hashed(["recroom/recroom.glb", *lights, "recroom/plan.py", "recroom/pack_recroom.py", "pack.py"]), set()))

    for name, path in MODELS.items():
        out.append(Step(f"{name}.pack", [f"packs/{name}.pack"], [sys.executable, "pack_objects.py", name],
                        lambda path=path: hashed([path, "pack_objects.py", "pack.py"]), {owner[path]} if path in owner else set()))
    out.append(Step("objects.json", ["objects.json"], [sys.executable, "objects.py"],
                    lambda: hashed(["objects.py", "books/books.glb", "room/plan.py", "party/plan.py"]), {"books"}))
    return {s.name: s for s in out}


class Failed(Exception):
    pass


class Maker:
    def __init__(self, verbose):
        self.verbose, self.lock = verbose, threading.Lock()
        self.state = json.loads(STATE.read_text()) if STATE.exists() else {}
        self.env = {**os.environ, "PYTHONDONTWRITEBYTECODE": "1"}
        self.env.setdefault("THREADS", str(os.cpu_count()))

    def record(self, name, entry):
        with self.lock:
            self.state.pop(name, None)
            if entry:
                self.state[name] = entry
            new = STATE.with_suffix(".tmp")
            new.write_text(json.dumps(self.state, indent=1, sort_keys=True) + "\n")
            new.replace(STATE)

    def say(self, *text):
        with self.lock:
            print(*text, flush=True)

    def call(self, command):
        path = HERE / command[0]
        command = ["sh", str(path), *command[1:]] if path.suffix == ".sh" else command
        mine = os.path.dirname(sys.executable)
        path_ = os.pathsep.join(p for p in os.environ["PATH"].split(os.pathsep) if p != mine)
        with tempfile.TemporaryDirectory(prefix="make-") as work:
            # Blender takes its packages from the python3 in the path, and wants the system's.
            blender = Path(work, "bin/blender")
            blender.parent.mkdir()
            blender.write_text(f'#!/bin/sh\nPATH={shlex.quote(path_)} exec blender "$@"\n')
            blender.chmod(0o755)
            env = {**self.env, "TMPDIR": work, "PATH": os.pathsep.join((str(blender.parent), mine, path_))}
            pipe = {} if self.verbose else {"stdout": subprocess.PIPE, "stderr": subprocess.STDOUT}
            done = subprocess.run(command, cwd=HERE, env=env, stdin=subprocess.DEVNULL, **pipe)
        if done.returncode:
            raise Failed((done.stdout or b"").decode(errors="replace") + f"exit code {done.returncode}")

    def finish(self, step, inputs):
        missing = [p for p in step.outputs if not (HERE / p).exists()]
        if missing:
            raise Failed("not there: " + ", ".join(missing))
        self.record(step.name, {"in": inputs, "out": hashed(step.outputs), **({"uvs": lightmap_uvs()} if step.name == "room" else {})})

    def as_left(self, old, outputs):
        return all((HERE / p).exists() and old["out"].get(p) == h for p, h in {p: self.now(p) for p in outputs}.items())

    def now(self, path):
        return sha((HERE / path).read_bytes()) if (HERE / path).exists() else None

    def make(self, step):
        """Whether it had to be built."""
        inputs, old = step.inputs(), self.state.get(step.name)
        if old and not old.get("begun") and old["in"] == inputs and self.as_left(old, step.outputs):
            return False
        start, command = time.monotonic(), step.command
        quick = False
        if step.quick and old:
            command_, fixed, base = step.quick
            fixed = fixed()
            # A changed set of names is a change too.
            same = all(old["in"].get(k) == v for k, v in fixed.items()) and all(k in inputs for k in old["in"] if k.startswith(("plan.", "geometry")))
            quick = same and self.as_left(old, base)
            command = command_ if quick else command
        label = " ".join([step.name, *command[1:]] if quick else [step.name])
        self.say(f"{label} ...")
        self.record(step.name, {**old, "begun": True} if quick else None)
        self.call(command)
        if quick and step.name == "room" and lightmap_uvs() != old["uvs"]:
            self.say("room: the lightmap's layout changed, baking")
            self.record(step.name, None)
            self.call(step.command)
        self.finish(step, inputs)
        self.say(f"{label} done, {time.monotonic() - start:.0f} s")
        return True


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("step", nargs="*")
    parser.add_argument("-v", "--verbose", action="store_true", help="show what the tools print")
    parser.add_argument("-j", "--jobs", type=int, default=4, help="steps at once (4)")
    parser.add_argument("--touch", action="store_true", help="record what is there as up to date, build nothing")
    args = parser.parse_args()
    every, maker = steps(), Maker(args.verbose)
    if unknown := set(args.step) - set(every):
        parser.error(f"no step {', '.join(sorted(unknown))}; there are {', '.join(every)}")

    if args.touch:
        for name in args.step or every:
            try:
                maker.finish(every[name], every[name].inputs())
            except (Failed, FileNotFoundError) as e:
                sys.exit(f"{name}: {e}")
        print(len(args.step or every), "recorded")
        return

    todo, more = {}, list(args.step or every)
    while more:
        name = more.pop()
        if name not in todo:
            todo[name] = every[name]
            more += every[name].needs
    todo = {name: step for name, step in every.items() if name in todo}

    built, same, bad, running = 0, 0, [], {}
    with ThreadPoolExecutor(args.jobs) as pool:
        waiting, finished = dict(todo), set()
        try:
            while waiting or running:
                for name, step in list(waiting.items()):
                    if any(n in bad for n in step.needs):
                        print(f"{name} skipped", flush=True)
                        bad.append(name)
                        del waiting[name]
                    elif step.needs <= finished:
                        running[pool.submit(maker.make, step)] = name
                        del waiting[name]
                for job in wait(running, return_when=FIRST_COMPLETED).done if running else ():
                    name = running.pop(job)
                    try:
                        built, same = (built + 1, same) if job.result() else (built, same + 1)
                        finished.add(name)
                    except Exception as e:
                        maker.say(f"{e if isinstance(e, Failed) else repr(e)}\n{name} FAILED")
                        bad.append(name)
        except KeyboardInterrupt:
            pool.shutdown(wait=False, cancel_futures=True)
            sys.exit(130)
    print(f"{built} built, {same} up to date" + (f", {len(bad)} failed or skipped: {', '.join(bad)}" if bad else ""))
    sys.exit(bool(bad))


if __name__ == "__main__":
    main()
