# CLAUDE.md

## What this is

`demarc` is a command-line emulator frontend for watching demoscene
productions: it takes files, or a demo database, figures out which machine each
one belongs to, downloads/loads the right libretro core, and plays them full
screen through a CRT/LCD shader — optionally several at once in a grid. One
binary, Bevy 0.19 for the app/render loop, edition 2024, laid out as a Cargo
workspace — see *Crates* below.

## Important Notes

- When you make a mistake or unnecessary work due to wrong assumptions, record
  your learnings to docs/LEARNINGS.md. Before doing work, always read its *General*
  section and the sections for the area you work in.

- Avoid long comments, and comments that describe current behaviour, even though
  there are many comments like that in the code.

- When given a coding task, prefer simple small changes. Fix problems if needed,
  but don't embellish (don't add information to the UI unless told).

## Commands

Standard cargo commands

Good profile for testing:

```sh
cargo build --profile release-fast    
```

## Testing changes

Run tests before changes so you know which failures already existed.

`cargo nextest run --workspace` runs everything but the slow frameconv and
`crinkler::` tests in a few seconds; `-P full` adds them.

Run headless with

`<files> --headless --remote-control <lua_script>`

See `scripts/remote_example.lua`

For interactive debugging, build with
`cargo build --profile release-fast --features mcp` and use the `demarc` MCP
tools (`.mcp.json`, `src/mcp/`): `launch`, `wait_frames`, `screenshot`, ... After
a rebuild, `launch` again; only a change to the bridge needs an `/mcp` reconnect.

*NOTE* Avoid running normally since it opens windows and plays audio.

## Sub-agents

This section is for the main session, and is a standing request to use the Agent
tool where it says so; no need to ask first. A sub-agent does its task itself.

Delegate work that is self-contained and noisy (renders, logs, many files) where
only the conclusion matters, or that splits into independent parts. Do it
yourself when it is a small change, when you already have the context, or when
the next step depends on what you see.

**Blender models** (`models/`, rules in `models/CLAUDE.md`)

- One agent per model directory, also for a single model: the render-and-look loop
  fills the context with pictures. Up to four at once, each `blender -b -t 5`,
  never the live Blender over MCP, which they would share.
- Settle the shared things first: sizes and places in `room/plan.py`, node names,
  triangle budget, texture size. An agent changes only its own directory.
- The main session does what joins the parts, one at a time and after all agents
  are done: `objects.py`, `pack_objects.py`, `room/build.sh`, `pack_room.py`. No full
  bake before the parts are finished and counted.
- Give each agent its own source of reference photos, or the sites rate-limit.
- Look at the final render yourself before calling it done.

**Benchmarks and profiling**

- One agent for a whole series: it builds, runs, and returns a table, so the
  logs stay out of the main context. Never two that measure at once, and nothing
  else heavy (builds, bakes, other agents) while it runs. A phone or headset
  belongs to one agent at a time.
- The brief says what to compare, the exact demo and settings, the metric, and how
  many runs. The agent clears every `debug.minimarc.*` property before each run
  and when done.
- It reports the spread as well as the average, the commands used and any run it
  threw away. It measures and does not fix; the main session decides what to change.

**Coding**

- `Explore` for "where is this done" over several crates, `external/` or
  `libretro/`. For a known file or symbol, grep yourself.
- Write the code in the main session by default. Use agents to implement only for
  parts in different crates or files with the interface between them decided
  first, or for a mechanical change over many files.
- Agents share this checkout and `target/`: no two edit the same file, and one cargo
  build at a time. Avoid worktrees: they lack uncommitted and untracked files, and
  their cold build can run the machine out of memory (`-j 4` if one is needed).
- An investigation with several plausible causes (a wine crash, a core that hangs)
  can go to one agent per cause, if they do not need the same window, device or
  wine prefix.
- For a large or risky change, have a fresh agent review the diff, given the
  goal but not your reasoning.

**Every brief** has:

- the goal, the files it may change, and what counts as done (a test, `verify.py`, a
  table);
- a time limit, with a report due by then even if unfinished. "Until it looks right"
  once ran for 110 minutes;
- the sections of `docs/LEARNINGS.md` it should read;
- no commits, no git command that changes the tree, no windows or audio, and stop only
  processes it started;
- a short report: result, files changed, what was not verified, new learnings. The
  main session writes those to `docs/LEARNINGS.md`, so that agents do not collide in it.

Check the result (diff, tests, picture) before passing it on as done.

## Architecture

### Crates

The repo root is both the workspace root and the `demarc` package, so `src/` is
demarc's own. The crates under `crates/` hold the parts that do **not** need
Bevy, which is what lets `minimarc` — the C64-only browser and player — be
built for Android (`docs/ANDROID.md`):

- `retro-core`: the libretro layer.
- `release-io`: fetching, caching and unpacking a release, and the C64 load
  logic. `newsys` re-exports its modules at their old paths.
- `database` (db parsing, `EmuFile`), `navigator` (the picker's tree) and
  `retro-ui` (the egui picker and HUD).
- `mini-player`: loading and playing a release, and its UI, on wgpu 30 and egui.
  The two apps over it are `minimarc` (a window, phones) and `demarc-vr` (Meta
  Quest, or a window), which do not depend on each other.
  `crates/minimarc/CLAUDE.md` covers the Android work.
- `bbs`: CSDb as a C64-era BBS: a screen of characters and its pages, in the VR room when the CSDb cartridge is in the C64. Its binary
  `demarc-bbs` (feature `desktop`) is a window for trying it; `--keys`, `--text` and `--shot` run it without one.
- `ilbm`: the Amiga picture decoder, shared by `newsys` and `mini-player`.
- `psid64`: a port of `external/psid64`, turning a `.sid` into a C64 `.prg`;
  not used by demarc yet.
- `newsys`, `retroarc`, `frameconv`, `rife`, `flash-emu`: desktop only.

Dependencies point one way only. `demarc/src/main.rs` re-exports the moved
modules at its crate root, so `crate::backend`, `crate::newsys`, `crate::utils`
etc. still resolve inside demarc.

Two rules keep the split honest: **nothing under `crates/` may mention Bevy**,
and **`retro-core`, `release-io`, `navigator`, `mini-player`, `minimarc`,
`demarc-vr`, and `database` and `bbs` (without their `desktop` feature) may not gain a dependency that does not
cross-compile to `aarch64-linux-android`** (`unarc-rs` does, with the link
fixes in `release-io/build.rs`).

## Conventions

- Unit tests live beside the code as a `mod tests` declared out of line: a
  `tests/` directory next to the source file, holding one `<module>_tests.rs` per
  module, pulled in with `#[cfg(test)] #[path = "tests/<module>_tests.rs"] mod
  tests;` at the bottom of the file
- A test that reaches repo-root content (`system/`, `testdata/`) uses
  `env!("DEMARC_ROOT")`, not `env!("CARGO_MANIFEST_DIR")` — the latter points at
  the crate. `DEMARC_ROOT` is set for the whole workspace in
  `.cargo/config.toml`.

## Docs worth reading before touching those areas

`docs/AMIBERRY.md` (Amiga core options/WHDLoad), `docs/86BOX.md`, `PICO8.md`,
`GAMESCOPE.md`, `PT2.md` and `FT2.md` (the non-buildbot cores), `RIFE.md`
(`--frame-convert=rife`),

## Releases

`dist` builds Linux/Windows/macOS artifacts when a `v<version>` tag is pushed.
The tag must match `version` in `Cargo.toml` exactly, pre-release suffix
included. See the RELEASE section of `README.md`.
