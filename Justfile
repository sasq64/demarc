
# --workspace, or only the root `demarc` package is covered and the three
# crates under crates/ are skipped.
test:
    cargo nextest run --workspace

clippy:
    cargo clippy --workspace --all-targets

coverage:
    cargo llvm-cov --workspace --ignore-run-fail --html --open

coverage_text:
    cargo llvm-cov --workspace --ignore-run-fail

# Cross-compile the minimarc player for a phone. See docs/ANDROID.md.
android:
    cargo ndk -t arm64-v8a -P 26 -o android/app/src/main/jniLibs \
        build -p minimarc --lib --release

RUST_SYSROOT := `rustc --print sysroot`

perf:
  CARGO_MANIFEST_DIR=. LD_LIBRARY_PATH=target/debug/deps:{{RUST_SYSROOT}}/lib/rustlib/x86_64-unknown-linux-gnu/lib target/debug/client

cachegrind_debug:
  CARGO_MANIFEST_DIR=. LD_LIBRARY_PATH=target/debug/deps:{{RUST_SYSROOT}}/lib/rustlib/x86_64-unknown-linux-gnu/lib valgrind --tool=cachegrind target/debug/client

cachegrind:
  CARGO_MANIFEST_DIR=. valgrind --tool=cachegrind target/release-fast/demarc

# `-D 1000` starts sampling after boot, so GL driver and shader setup don't bury
# the emulation; `fp` call graphs because perf's dwarf unwinder only manages two
# frames here (frame pointers come from .cargo/config.toml).
PERF_REC := "record -F 999 --call-graph fp -g -D 1000"

# CPU flamegraph of the --speed-test benchmark, written to flamegraph.svg and
# opened in a browser -- the SVG is interactive there (click a frame to zoom,
# ctrl-F to search), while xdg-open hands it to an image editor that just
# rasterizes it. `--no-inline` is not optional: the C cores drag DWARF into the
# binary and perf's inline expansion then takes minutes.
flame file="testdata/amiga/rebels.adf" *args="":
    cargo build --profile release-fast
    flamegraph --no-inline --deterministic -c "{{PERF_REC}}" -o flamegraph.svg \
        -- target/release-fast/demarc --speed-test --headless --no-silence {{file}} {{args}}
    ${BROWSER:-firefox} flamegraph.svg

run file="testdata/amiga/rebels.adf":
    cargo run --profile release-fast -- --shuffle {{file}}

gb:
    cargo run --profile release-fast -- --scale 4 testdata/gb/nightmode.gb

c64:
    cargo run --profile release-fast -- testdata/c64/quantum.prg

ami:
    cargo run --profile release-fast -- testdata/amiga/rebels.adf

iff:
    cargo run --profile release-fast -- -C testdata/test.iff

royale file="testdata/amiga/rebels.adf":
    cargo run --profile release-fast -- --shuffle --slangp slang-shaders/crt/crt-royale.slangp {{file}}

# Build the 86Box libretro core out of external/86box. 86Box is GPLv2 and is
# not shipped with demarc; point demarc at the result with DEMARC_CORE_DIR, or
# copy it into <system dir>/cores.
#
# BIOS ROMs are not included and never will be: put them under
# <system dir>/86box/roms/ in 86Box's own layout (see docs/86BOX.md).
x86box-core:
    cmake -S external/86box -B external/86box/build-lr -G Ninja -DLIBRETRO=ON \
        -DCMAKE_BUILD_TYPE=Release -DRTMIDI=OFF -DFLUIDSYNTH=OFF -DMUNT=OFF -DSOUNDCANVAS=OFF
    ninja -C external/86box/build-lr
    @echo "core at external/86box/build-lr/src/86box_libretro.so"

# Build the ZEsarUX (ZX Spectrum Next) libretro core out of external/zesarux,
# on its libretro branch. See docs/ZESARUX.md.
zesarux-core:
    make -C external/zesarux/src -f Makefile.libretro -j
    @echo "core at external/zesarux/src/zesarux_libretro.so"

# Run a Next release through the locally built core.
next file:
    DEMARC_CORE_DIR={{justfile_directory()}}/external/zesarux/src \
        cargo run --profile release-fast -- {{file}}

# Run an 86Box machine config through the locally built core.
pc file:
    DEMARC_CORE_DIR={{justfile_directory()}}/external/86box/build-lr/src \
        cargo run --profile release-fast -- {{file}}


GAMESCOPE := "libretro/gamescope"

# Needs meson, vulkan-headers, glslang and the wlroots build deps, plus the
# submodules: git -C external/gamescope submodule update --init --recursive.
# Point demarc at the result with DEMARC_CORE_DIR; the core finds the compositor
# beside itself in the build directory. See docs/GAMESCOPE.md.
#
# Build the gamescope libretro core: the patched compositor and the core that drives it.
gamescope-core:
    meson setup --reconfigure {{GAMESCOPE}}/build-lr {{GAMESCOPE}} \
        -Dbuildtype=release -Denable_openvr_support=false -Denable_tests=false \
        -Denable_gamescope_wsi_layer=false -Dpipewire=disabled \
        -Davif_screenshots=disabled -Dforce_fallback_for=libliftoff,vkroots
    ninja -C {{GAMESCOPE}}/build-lr src/gamescope src/gamescope_libretro.so
    @echo "core at {{GAMESCOPE}}/build-lr/src/gamescope_libretro.so"

RIFE := "external/rife-ncnn-vulkan"

# Build librife_demarc into target/rife, for `--frame-convert=rife`. See docs/RIFE.md.
rife:
    test -d {{RIFE}} || git clone --depth 1 --recurse-submodules --shallow-submodules \
        https://github.com/nihui/rife-ncnn-vulkan {{RIFE}}
    cmake -S external/rife-demarc -B external/rife-demarc/build -G Ninja -DCMAKE_BUILD_TYPE=Release \
        -DCMAKE_POLICY_VERSION_MINIMUM=3.5
    ninja -C external/rife-demarc/build rife_demarc
    mkdir -p target/rife
    cp external/rife-demarc/build/librife_demarc.so target/rife/
    @echo "library at target/rife/librife_demarc.so"

PT2 := "libretro/pt2-clone/libretro"

# Build the ProTracker 2 clone as a libretro core, out of the checkout in
# libretro/pt2-clone (which carries the wrapper as well as the tracker). Needs
# SDL2's headers, which is all the core takes from SDL -- see docs/PT2.md.
pt2-core:
    cmake -S {{PT2}} -B {{PT2}}/build -G Ninja -DCMAKE_BUILD_TYPE=Release
    ninja -C {{PT2}}/build
    @echo "core at {{PT2}}/build/pt2clone_libretro.so"

# Play a module in the locally built ProTracker core rather than in MusicEmu.
pt2 file:
    DEMARC_CORE_DIR={{justfile_directory()}}/{{PT2}}/build \
        cargo run --profile release-fast -- -x use_tracker=true {{file}}

FT2 := "libretro/ft2-clone/libretro"

# Build the Fasttracker II clone as a libretro core, out of the checkout in
# libretro/ft2-clone, the same way as pt2-core -- see docs/FT2.md.
ft2-core:
    cmake -S {{FT2}} -B {{FT2}}/build -G Ninja -DCMAKE_BUILD_TYPE=Release
    ninja -C {{FT2}}/build
    @echo "core at {{FT2}}/build/ft2clone_libretro.so"

# Play an XM/S3M/IT in the locally built Fasttracker II core.
ft2 file:
    DEMARC_CORE_DIR={{justfile_directory()}}/{{FT2}}/build \
        cargo run --profile release-fast -- -x use_tracker=true {{file}}

# `--no-silence` matters: without it gamescope's and wine's diagnostics go to
# /dev/null along with the cores'.
#
# Run a Windows demo against a locally built gamescope core.
gs file:
    DEMARC_CORE_DIR={{justfile_directory()}}/{{GAMESCOPE}}/build-lr/src \
        cargo run --profile release-fast -- --no-silence {{file}}

# Same, for an HTML/JS release through an undecorated Chrome. WebSystem claims
# the page, so nothing extra has to be said on the command line.
gs-web page:
    DEMARC_CORE_DIR={{justfile_directory()}}/{{GAMESCOPE}}/build-lr/src \
        cargo run --profile release-fast -- --no-silence {{page}}

install:
    cargo build --release
    sudo cp target/release/demarc /usr/local/bin

# What a `git tag v<version>` push would produce (no build).
release-check:
    dist plan

# Build this host's release artifacts into target/distrib, as CI would.
release-local:
    dist build --artifacts=local

HOME := x'${HOME}'
ZOLA := HOME / "projects/docs/minnberg"

# The dialog driver that runs inside wine alongside a Windows demo (source in
# tools/autodlg). It is a checked-in binary, so a change to it only reaches
# demarc once this has been run and system/win/demarc-autodlg.exe committed.
# `+crt-static` so the driver depends on nothing but wine's own kernel32 and
# user32: it has to start in whatever state the demo's prefix happens to be in.
autodlg:
    cd tools/autodlg && RUSTFLAGS="-C target-feature=+crt-static" cargo xwin build --release --target x86_64-pc-windows-msvc
    cp tools/autodlg/target/x86_64-pc-windows-msvc/release/demarc-autodlg.exe system/win/

# winmm.dll with the Windows export layout (source in tools/winmm). Checked in
# like the dialog driver; needs clang, lld-link and llvm-dlltool.
winmm:
    python3 tools/winmm/build.py system/win/prefix/winmm.dll

# kernelbase.dll with wine's exports but no forwarders (source in tools/kernelbase).
# Checked in; rebuild when wine's kernelbase gains exports.
kernelbase:
    python3 tools/kernelbase/build.py "$(dirname "$(readlink -f "$(which wine)")")/../lib/wine/i386-windows/kernelbase.dll" system/win/prefix/kernelbase.dll

# dx8vb.dll with the VB_D3DX* math functions wine lacks (source in tools/dx8vb).
dx8vb:
    python3 tools/dx8vb/build.py "$(dirname "$(readlink -f "$(which wine)")")/../lib/wine/i386-windows/dx8vb.dll" system/win/prefix/dx8vb.dll

# d3d10_1.dll that raises 9.x feature levels to 10.0 for DXVK (source in tools/d3d10_1).
d3d10_1:
    python3 tools/d3d10_1/build.py "$(dirname "$(readlink -f "$(which wine)")")/../lib/wine/i386-windows/d3d10_1.dll" system/win/prefix/d3d10_1.dll

# d3dcompiler_47.dll that caches D3DCompile (source in tools/d3dcompiler_47).
d3dcompiler_47:
    python3 tools/d3dcompiler_47/build.py ~/.wine-demarc/drive_c/windows/syswow64/d3dcompiler_47_native.dll system/win/prefix/d3dcompiler_47.dll

# opengl32.dll whose wglGetProcAddress also finds GL 1.1 functions (source in tools/opengl32).
opengl32:
    python3 tools/opengl32/build.py "$(dirname "$(readlink -f "$(which wine)")")/../lib/wine/i386-windows/opengl32.dll" system/win/prefix/opengl32.dll

# dcomp.dll that gives DirectComposition demos a swapchain (source in
# tools/compshim). Checked in, and installed in the prefix by system/win/setup-wine.sh.
compshim:
    cd tools/compshim && cargo xwin build --release --target x86_64-pc-windows-msvc
    cp tools/compshim/target/x86_64-pc-windows-msvc/release/dcomp.dll system/win/prefix/

# `-mssse3 -maes`: the vendored unrar C++ sources (unarc-rs -> unrar -> unrar_sys)
# tag their SSE/AES-NI routines with `__attribute__((target(...)))` only under
# `#ifdef __GNUC__`, which clang-cl doesn't define, so clang rejects the
# intrinsics unless the features are on for the whole translation unit. Both are
# runtime-dispatched inside unrar; SSSE3/AES-NI are a 2006/2010 baseline.
# scripts/prepare-xwin.sh patches the SDK cache -- see the comments there.
win:
    ./scripts/prepare-xwin.sh
    CXXFLAGS="-mssse3 -maes" cargo xwin build --release --no-default-features --target x86_64-pc-windows-msvc
    cp target/x86_64-pc-windows-msvc/release/demarc.exe {{ZOLA}}/static/dl/

VERSION := `sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1`

# NSIS installer with demarc.exe and the demo databases, in target/installer.
# Needs makensis (AUR: nsis). CI builds the same installer for releases.
win-installer: win
    test -e demodb/csdb.txt.gz -a -e demodb/demozoo.txt.gz || just -f demodb/Justfile db-gzip
    makensis -V2 -DVERSION={{VERSION}} -DNUMVER=$(echo {{VERSION}} | sed 's/-.*//') \
        -DEXE={{justfile_directory()}}/target/x86_64-pc-windows-msvc/release/demarc.exe \
        -DDBDIR={{justfile_directory()}}/demodb -DART={{justfile_directory()}}/files/win/art \
        -DOUT={{justfile_directory()}}/target/installer/demarc-{{VERSION}}-setup.exe \
        files/win/demarc.nsi
    @echo "installer at target/installer/demarc-{{VERSION}}-setup.exe"

# Re-render files/win/art from demarc-logo/art. Needs rsvg-convert and ImageMagick.
win-installer-art:
    files/win/installer-art.sh files/win/art

site:
    cp demarc.md {{ZOLA}}/content/
    zola -r {{ZOLA}} build
    rsync -avz {{ZOLA}}/public/ sasq@minnberg.se:/var/www/html/

# Hyprland >= 0.5x parses its config as Lua, and `hyprctl keyword` only works
# with the legacy parser ("keyword can't work with non-legacy parsers. Use
# eval."), so drive the monitor through `hyprctl eval` instead.
pal:
    hyprctl eval 'hl.monitor({ output = "eDP-1", mode = "2880x1920@50", position = "auto", scale = 2 })'

ntsc:
    hyprctl eval 'hl.monitor({ output = "eDP-1", mode = "2880x1920@60", position = "auto", scale = 2 })'

# Back to the panel's native refresh rate.
native:
    hyprctl eval 'hl.monitor({ output = "eDP-1", mode = "preferred", position = "auto", scale = 2 })'


wma-audio:
    sudo pacman -S gst-plugins-ugly

wine-prefix:
    bash system/win/setup-wine.sh

wine32-fix:
    # Needed for fullscreen switch with 32bit wine
    sudo pacman -S lib32-libxrandr lib32-libxi

# Native Windows build in the Omarchy Windows VM over SSH (scripts/winvm.sh).
# One-time VM setup: run \\host.lan\Data\setup-dev.ps1 there as administrator.
winvm-build *args="":
    scripts/winvm.sh build {{args}}

# Headless run in the VM; files the run writes land in winvm-out/.
winvm-run file *args="":
    scripts/winvm.sh run --headless {{args}} {{file}}

# Windowed run in the VM's RDP session, with audio.
winvm-gui file *args="":
    scripts/winvm.sh gui {{args}} {{file}}

local-vr:
    cargo run --profile release-fast -p minimarc --features quest

vr:
    scripts/run-android.sh --quest

# Copy local/ to the headset, writable for the app.
vr-sync-local *args:
    scripts/sync-local.sh {{args}}



PACK_PY := "uv run --no-project --with astc-encoder-py --with numpy --with pillow python"

# `just vr-model room nobake` skips the lightmaps, which take 16 minutes.
#
# Rebuild and check a model's .glb from its scripts, by its directory in models/.
vr-model dir *args:
    models/{{dir}}/build.sh {{args}}
    cd models/{{dir}} && blender -b -t 5 --python-exit-code 1 -P verify.py

# Pack the .glb of what can be moved, all or by their names in pack_objects.py, and write objects.json.
vr-objects *names:
    python3 models/objects.py
    {{PACK_PY}} models/pack_objects.py {{names}}

# Pack room.glb into room.pack.
vr-room:
    {{PACK_PY}} models/room/pack_room.py

# Pack party.glb into party.pack.
vr-party:
    {{PACK_PY}} models/party/pack_party.py

# Pack recroom.glb into recroom.pack.
vr-recroom:
    {{PACK_PY}} models/recroom/pack_recroom.py

# Pack everything that minimarc's VR mode reads from models/.
vr-pack: vr-objects vr-room vr-party vr-recroom
