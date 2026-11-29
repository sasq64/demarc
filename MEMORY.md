# Android memory learnings

Measured 2026-11-29 on an SM-X230 (Android 16, Mali), `se.minnberg.demarc.dev`
0.1.5, with csdb (102,120 entries) and demozoo-mini (90,024).
"Profiled" is heapprofd (4 KB sampling), "model" is a replay of the db files
against scudo's size classes, "estimate" is neither.

## Baseline: idle picker, before any fix

PSS ~470 MB (446-471 over three cold starts), native heap 323 MB resident,
346 MB allocated. Of the allocated:

| What | MB | Basis |
|---|---|---|
| `Meta` slices | 120 (60 requested) | requested profiled, block size model |
| Vulkan command buffers | 61 | profiled |
| `Vec<EmuFile>`, 2 x 18 | 36 | profiled, 26 used |
| url, platform, category lists | ~44 (17 requested) | requested profiled, block size model |
| other GPU driver | 33 | profiled |
| db text | 28 | profiled, equals the file sizes |
| other app and system | 9 | profiled |

- The rows sum to 331 MB; about 15 MB is unexplained.
- The search index is not there at startup. Opening an "All" list adds ~32 MB of
  heap, but no PSS: it reuses pages freed after the load. It stays after going
  home, until another list replaces it.

## Fixed on `mem`: exact-size lists

Loading both dbs, in a harness calling the real `collect_db` on the tablet:

| | Before | After |
|---|---|---|
| Heap | 233.9 MB | 151.9 MB |
| RSS growth | 274.5 MB | 144.5 MB |
| Peak RSS | 284 MB | 154 MB |
| Time | ~516 ms | ~451 ms |

Content hash identical over all 192,144 entries. Not yet measured in the app;
~340 MB PSS for the picker is an extrapolation.

## Why

- Scudo (Android's malloc) shrinks in place: `into_boxed_slice`,
  `shrink_to_fit` and collecting into a `Box<[T]>` through a `Vec` of unknown
  size keep a block that was under a page at its old size class. Build in a
  scratch `Vec` and copy with `Box::from(slice)`.
- A `Vec` that grew from empty has four slots at least, so one `&str` (16 bytes)
  ended up in an 80 byte block.
- Adding one item to a boxed slice (`into_vec`, `push`) doubles it. Add what is
  needed while building, not in a second pass.
- wgpu-hal 30 allocates Vulkan command buffers 16 at a time
  (`ALLOCATION_GRANULARITY`), at 445 KB each on this Mali driver. Large blocks
  were 84 MB resident of 160 MB mapped, so probably at most ~30 MB of it counts
  towards PSS.

## Ideas left (estimates)

- Replace `Meta` with the db line, parsed on demand: 40-60 MB. A pair is 32
  bytes of pointers into text that is already in memory, and `db`,
  `release_url` and `release_css` are the same for every entry of a db.
- Index: slice names out of the text and keep the postings in one array: up to
  ~15 of its ~32 MB.
- Patch wgpu-hal's batch of 16: up to ~50 MB of heap, less of PSS.
- Not worth it: trimming `Vec<EmuFile>`. Its spare ~10 MB is probably mostly
  untouched pages.

## How to measure

- MCP tools on branch `mcp`: `android_memory` (`detail` for smaps) and
  `android_heap_profile`, which need only an installed debuggable build.
- Wait ~10 s after launch. PSS drops some 30 MB when scudo returns freed pages,
  at a time that varies, so compare medians of several cold starts.
- heapprofd counts bytes requested, not blocks. A gap between its total and
  `native_allocated` is allocator slack (or something it missed).
- Heap allocated and RSS are different questions: judge a fix by both.
- `libminimarc.so` is packaged stripped, so app frames come out as bare offsets.
  They were matched by size and call stack; a build with symbols would be surer.
- A parser change can be measured without touching the app: an aarch64 binary
  linking `crates/database`, pushed to `/data/local/tmp`, runs on scudo too.
- Only idle picker and list browsing were measured properly. Heaven Seven in
  dosbox-pure was one sample: 615 MB PSS playing, 484 MB after stop. The other
  cores and leaks over many loads have not been measured.
