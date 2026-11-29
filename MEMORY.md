# Memory learnings

Android first; [desktop](#desktop) is at the end.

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
- The search index is not there at startup. Before the fixes, opening an "All"
  list added ~32 MB of heap, but no PSS: it reused pages freed after the load.
  It stays after going home, until another list replaces it.

## Fixed on `mem`: exact-size lists

Loading both dbs, in a harness calling the real `collect_db` on the tablet:

| | Before | After |
|---|---|---|
| Heap | 233.9 MB | 151.9 MB |
| RSS growth | 274.5 MB | 144.5 MB |
| Peak RSS | 284 MB | 154 MB |
| Time | ~516 ms | ~451 ms |

Content hash identical over all 192,144 entries.

## Measured in the app: exact-size lists and `Meta` as the db line

Idle picker 20 s after a cold start, medians of three, MB (the tool's kB / 1000).
Before is `b412825`, after is `daab238`, with identical db files; the two fixes
were not measured apart.

| | Before | After |
|---|---|---|
| PSS | 494.1 | 285.6 |
| Native heap resident | 330.6 | 124.8 |
| Native heap allocated | 354.4 | 198.1 |
| Native heap free | 53.0 | 3.3 |
| Peak RSS | 576.3 | 370.4 |
| Scudo small blocks, PSS (one run) | 246.3 | 40.4 |
| Scudo large blocks, PSS (one run) | 84.3 | 84.5 |
| Graphics | 94.1 | 94.1 |

- Live heap fell 156 MB; most of the other ~50 MB of PSS is probably freed pages
  scudo still held. This "before" is above the 446-471 baseline at the top, for
  an unknown reason; against that the saving is 160-185 MB.
- "All" now adds PSS, as there are few freed pages to reuse (one run): Demozoo
  316.1 PSS and 228.4 heap, then CSDb 319.8 and 238.4.
- Large blocks are now the biggest part of the native heap.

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

- Done, see [desktop](#desktop): `Meta` as the db line.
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

## Desktop

Measured 2026-11-29 on x86_64 Linux (glibc malloc, NVIDIA), `release-fast`,
headless, with the plain-text csdb (251,373 entries) and demozoo (303,048): 2.9
times the Android entries. "Block" sizes are from glibc, "profiled" is jemalloc
(4 KB sampling, bytes requested). MB is 10^6
bytes; `memory` reports KiB. Headless has no swapchain; a windowed run has not
been measured. The figures are from before the fix below.

| State | PSS MB | Heap allocated MB |
|---|---|---|
| Idle picker (7 cold starts) | 731-738 | 535 |
| Demozoo "All" open | 783 | 627 |
| CSDb "All" open | 814 | 616 |
| C64 file, no db | 361-363 | 143 |
| The same, after 8 to 40 loads alternating two C64 files | 365-366 | 157 |

Idle heap by what holds it, before the fix below:

| What | MB | Basis |
|---|---|---|
| `Meta` slices | 176 | block, 167 requested; profiled 177 |
| db text (leaked) | 99 | file sizes; profiled 101 |
| `Vec<EmuFile>`, 136 bytes each | 75 | size; profiled 84 for all of `main`'s growth |
| platform and category lists | 33 | block, 16 requested, only 480 distinct |
| url lists | 20 | block, 11 requested |
| the rest, mostly NVIDIA driver and glslang | ~132 | remainder |

A process without the dbs has 143 MB of heap, which includes a running core.
The index is 80-88 MB per "All" list: names ~21, lowercased names ~19, postings
42-46 of which 12-14 is unused `Vec` capacity.

### Done: `Meta` as the db line

`Meta` keeps the line and a shared header and parses when asked. Lines with a
repeated key, or their own `year` or `db`, keep pairs, so a lookup can stop at
the first match. Loading both dbs in a harness calling `collect_db`:

| | Before | After |
|---|---|---|
| Heap | 435 MB | 265 MB |
| RSS | 417 MB | 248 MB |
| Time | 810 ms | 699 ms |
| One key of every entry | 19-25 ms | `db` 5, `id` 20, `author` 48, `date` 56, `party` 80, absent 89 ms |

Content hash identical over all 554,421 entries. In the app, idle picker PSS
went from 731-738 to 562-566 MB, heap from 535 to 363, peak RSS from ~843 to
~674; "All" is 650 (Demozoo) and 641 (CSDb) MB PSS. `EmuFile` grew from 136 to
144 bytes, 4 MB. For Android see
[above](#measured-in-the-app-exact-size-lists-and-meta-as-the-db-line).

### Next

- Share the platform and category lists (`&'static` slices, interned while
  parsing): 33 MB, small and independent.
- The url lists (20 MB, 83% hold one url) and the index.

### Measuring

- MCP tools `memory` and `heap_profile` (needs `launch` with `heap_profile`,
  which replaces malloc, so do not mix their figures).
- `screenshot` adds ~70 MB PSS and ~140 MB to the RSS peak, so measure first.
- `jeprof` credits inlined frames to the wrong caller; check with the raw stacks.
- The leaked db text is in the profile, under `std::fs::read`.
- Leaks over loads: only two C64 files in VICE so far.
