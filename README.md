<p align="center">
  <img src="apps/larp/assets/legion-logo-hd.png" alt="Legion" width="180" />
</p>

<h1 align="center">Legion</h1>

<p align="center">
  <strong>Custom Windows x64 runtime forked from <a href="https://github.com/skuza-oss/vodka">VODKA v0.8.1</a></strong><br/>
  Focused on CPU frame-prep latency (<code>PrepMs</code>), anti-hitch stability, high-speed texture streaming, 16 GB RAM resilience, and custom HUD identity.
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0--or--later-ff1493.svg" alt="License: GPL-3.0-or-later" /></a>
  <img src="https://img.shields.io/badge/Base-VODKA%20v0.8.1-2ee6c5.svg" alt="Base: VODKA v0.8.1" />
  <img src="https://img.shields.io/badge/Distribution-Source%20Code%20Only-ff1493.svg" alt="Source Code Only" />
  <img src="https://img.shields.io/badge/Platform-Windows%20x64%20(D3D12)-0b0a0c.svg" alt="Platform: Windows x64" />
</p>

---

> **Current Status (Source-Only Release):** Legion is currently published as **source code only** while optimizations are actively being developed and benchmarked. Prebuilt `.exe` binaries are intentionally not attached yet and will be made available in a future release once further optimizations mature.
>
> **Legal Notice:** Legion is an open-source runtime translation layer. It does **not** include any game files, copyrighted assets, saves, or shader caches. You must provide your own legally obtained game directory.

## What's New in Legion (`v0.4.0`)

Built directly on **VODKA v0.8.1** (`da4549a76632`) — preserving **100% shader-cache parity (`shader-key f7ddeb45223fe888`)** with upstream VODKA v0.8.1 — Legion adds **8 opt-in runtime optimizations & diagnostics**, a clean **Barlow Condensed / Barlow Medium** HUD with custom themes (`legion` & `legion-wine`), and native CPU/PGO build tooling.

### Exclusive Runtime Flags (`LEGION_*`)

Every Legion feature is reversible via environment variable for clean A/B testing (enabled by default in the included launcher template):

| Variable | Default in Launcher | Unset Behavior | What It Does |
|---|---|---|---|
| `LEGION_LOW_RAM_MB` | `1024` | `2048` (upstream) | Configurable RAM-pressure threshold (`512..=8192` MiB with `+512` MiB recovery hysteresis) in `larp-gpu/heaps.rs`. Prevents false low-RAM alarms on 16 GB PCs from prematurely disabling `LARP_ADAPTIVE_MIP_LIMITS` or shrinking `upload_spares` from `8 → 1`. |
| `LEGION_TEX_SPEED_DEMOTE` | `off` | `on` (upstream) | Raises the title's high-speed mip demotion threshold (`28.0 → 999.0`) while VRAM/RAM are healthy to keep road textures sharp at high driving speeds, automatically restoring `28.0` if memory pressure triggers. |
| `LEGION_PRIORITY` | `above_normal` | unchanged | Sets the Win32 process priority class (`normal`, `above_normal`, `high`) at startup to reduce background app interference without starving OS audio or GPU drivers. |
| `LEGION_ASYNC_SAVES` | `on` | `off` (sync) | Extends `XGameSave`'s FIFO background worker (`SAVES.schedule`) from commits only to also cover `quota_async`, `delete_async`, and `read_async`, preventing `300–1,400 ms` title-thread stalls behind autosave `fsync`. |
| `LEGION_HIRES_SLEEP` | `on` | `off` (plain `Sleep`) | Uses a per-thread `CREATE_WAITABLE_TIMER_HIGH_RESOLUTION` timer for short title polling `Sleep(1..=2 ms)` calls, reducing oversleep jitter on Windows. Automatically skips `>= 3 ms`, audio threads (WASAPI/XMA/APU/DSP/ProAudio), and learned audio callsites. |
| `LEGION_CARD_HEAP_AHEAD` | `on` | `off` | Spawns a `THREAD_PRIORITY_BELOW_NORMAL` background worker (`legion-card-heaps`) that pre-allocates one spare 128 MiB `Kind::Card` D3D12 buffer heap whenever free space gets low and VRAM headroom remains safely below `target`. |
| `LEGION_EMPTY_LIST_FAST` | `on` | `off` | Fast path inside `Host::submit` for empty command lists with no GPU commands, deferred steps, close fills, card fills, title barriers, value-write marks, or repeat syncs. |
| `LEGION_FRAME_BREAKDOWN` | `on` | `off` | Appends steady-state per-frame layer timing averages (`present`, `dlssfg`, `prep`, `pre_prep`, `gpu_wait`, `thin_wait`, `reflex`, `frame_wait`, `heapfeed`, `pso_wait`, `residency`, `empty_fast/f`) to the periodic 5-second FPS line in `logs/play.log`. |

### Visual & HUD Identity
- **Typography:** Hybrid **Barlow Condensed** (headers/FPS/tabs) + **Barlow Medium** (body text, SIL OFL) with fixed tabular digit advance widths so FPS counters never jitter horizontally.
- **Themes:** Native **`legion`** (OLED graphite `#0b0a0c` + neon `#ff1493` + cyan-mint `#2ee6c5`) and **`legion-wine`** (`#10050b` + `#ffffff` + `#ff1493`), selectable via `LARP_OVERLAY_THEME`.
- **Overlay:** Chamfered octagon `L` emblem, `3 px` neon top accent bar on `F9` / `F10` / notices, `4 px` tactical corners, and custom high-res Windows icon (`legion.ico`).

---

## Quick Start (Build & Test from Source)

### 1. Prerequisites (Windows x64)
- **Rust toolchain** matching `rust-toolchain.toml` (run `rustup component add llvm-tools` if you also want PGO)
- **Visual Studio 2022 Build Tools** (*Desktop development with C++* / MSVC x64 + Windows 11 SDK containing `dxc.exe` and `rc.exe`)
- **Git**

### 2. Clone & Build (`scripts/build-legion.ps1`)

```powershell
git clone https://github.com/legiongrs/Legion.git
cd Legion

# Option A — Fast build tuned to your own CPU (Thin LTO, ~2-3 min) + deploy to an isolated folder:
.\scripts\build-legion.ps1 -Mode fast -TargetCpu native -Deploy -DeployDir "D:\Games\Legion"

# Option B — Full release build (Fat LTO + codegen-units=1, best non-PGO speed):
.\scripts\build-legion.ps1 -Mode release -TargetCpu native -Deploy -DeployDir "D:\Games\Legion"

# Option C — Universal AVX2 build (Intel 4th Gen+ & AMD Ryzen, portable across PCs):
.\scripts\build-legion.ps1 -Mode release -TargetCpu x86-64-v3 -Deploy -DeployDir "D:\Games\Legion"
```

When deploying to a new folder, `-Deploy` automatically copies `legion.exe`, compiled replacement shaders (`shader-replace/`), the official runtime downloader (`scripts/get-runtimes.ps1`), licenses, and the generic launcher (`play-legion.cmd`, `launch-legion.ps1`, `setup-nv-shader-heap-admin.cmd`) without ever overwriting existing user configs.

### 3. Optional: Profile-Guided Optimization (PGO) on Your Own Hardware
For maximum CPU gains (especially on 6-core CPUs):

```powershell
# Step 1: Build & deploy the instrumented binary
.\scripts\build-legion.ps1 -Mode pgo-gen -TargetCpu native -Deploy -DeployDir "D:\Games\Legion"

# Step 2: Set LLVM_PROFILE_FILE (IMPORTANT: do NOT use %m with pgo-flush!) and play 5-8 min in dense city:
$env:LLVM_PROFILE_FILE = "$PWD\pgo-data\legion-%p.profraw"
# Launch via play-legion.cmd, drive through heavy city areas, then close the game cleanly.

# Step 3: Merge .profraw -> pgo-data/legion.profdata and compile the final Fat LTO + PGO binary
.\scripts\build-legion.ps1 -Mode pgo-use -TargetCpu native -Deploy -DeployDir "D:\Games\Legion"
```

### 4. First Launch & Testing
1. *(NVIDIA GPUs — recommended once per driver update)* Right-click **`setup-nv-shader-heap-admin.cmd`** → *Run as Administrator* to configure the 2048 MiB shader heap profile (`legion.exe nv-profile --mb 2048`).
2. Double-click **`play-legion.cmd`** inside your deploy folder:
   - On first launch, enter the path to your game directory (containing `game_scarlett_master.exe`), saved to `game-dir.txt`.
   - If `D3D12\D3D12Core.dll` is missing, the launcher automatically runs `scripts\get-runtimes.ps1` to download and SHA-256-verify the official Microsoft D3D12 Agility SDK, DLSS, Streamline, FSR, XeSS, and SDL3 runtimes directly from their publishers.
3. Press **`F9`** for the performance HUD and **`F10`** for live settings (upscaler, Frame Generation, resolution, etc.).

### How to Share Test Results
If you build and test Legion on your hardware, please share your feedback in **Issues / Discussions** along with:
- Your **CPU, GPU (VRAM), RAM**, and **Windows version / GPU driver**
- Build mode used (`fast`, `release`, or `pgo-use` + `-TargetCpu`)
- Your **`logs/play.log`** (`LEGION_FRAME_BREAKDOWN=on` is enabled by default so every 5-second FPS line includes `present`, `prep`, `thin_wait`, `empty_fast/f`, etc.)
- Any bugs, crashes (`logs/crashes.log`), audio findings, or A/B comparisons against upstream `VODKA v0.8.1`

---

## Benchmarks (Real Gameplay Logs)

Measured on **AMD Ryzen 5 4500 (6C/12T, Zen 2) + NVIDIA RTX 3060 12 GB (Driver 621.47) + 16 GB RAM**, Windows 11, `1920x1080`, Xbox Series S profile, RT Hardware ON, DLSS Preset M, XeSS 3.0.2 FG 2×, `LARP_KEPT_MIPS_MB=1024`, `LARP_ADAPTIVE_MIP_LIMITS=1`:

| Build | CPU `PrepMs` (med) | `3k–5k draws` FPS (med) | `5k–7k draws` FPS (med / max) | Autosave `600–750 ms` hitches | Crashes / Cache Misses |
|---|---|---|---|---|---|
| `VODKA v0.8.1` (PGO baseline) | `8.7 ms` | — | `17.2` / `23.5` | Present | `0` / `0` |
| `Legion v0.3.0` (znver2, no PGO, Fat LTO) | `10.1 ms` | — | `14.5` / — | Present (`675 ms`) | `0` / `0` |
| `Legion v0.3.0` (znver2, **PGO**, Fat LTO) | **`7.7 ms`** (`-11.5%`) | `18.2` | **`17.9`** / `26.4` | Present (`675 ms`) | `0` / `0` |
| `Legion v0.4.0` (znver2, no PGO, Thin LTO) | **`8.9 ms`** (`-11.9%` vs v0.3 no-PGO) | **`19.8`** | **`17.0`** (`+17.2%` vs v0.3 no-PGO) / `25.9` | **Eliminated (`0`)** | `0` / `0` |

*`Legion v0.4.0` (`znver2` + Fat LTO + 100% matched PGO, `26,152` functions / `3.05T` counts) benchmark results will be added as testing continues.*

---

## Running Unit & Integration Tests

```powershell
cargo test -p larp-hle xgamesave
cargo test -p larp-hle waits
cargo test -p larp-gpu heaps::tests
cargo test -p larp-gpu legion_opt_in
cargo test -p larp-overlay
cargo test -p larp --test shader_output
```

---

## Upstream Documentation & License

- Full upstream **VODKA** documentation is preserved at [docs/UPSTREAM_VODKA_README.md](docs/UPSTREAM_VODKA_README.md) and [CHANGELOG.md](CHANGELOG.md).
- Detailed Legion changelog and technical notes are in [LEGION.md](LEGION.md).

### License & Credits

Legion is licensed under the **GNU General Public License v3.0 or later (`GPL-3.0-or-later`)** — see [LICENSE](LICENSE).

Full credit to the upstream projects and authors that make this runtime possible:
- **[VODKA (`skuza-oss/vodka`)](https://github.com/skuza-oss/vodka)** — direct upstream base (`v0.8.1`), shader translator, D3D12 backend, HLE layer, and runtime verification scripts.
- **[LarpCity (`larpcity/larp`)](https://github.com/larpcity/larp)** — foundational translation layer, shader ecosystem, and HLE architecture.
- **MiniXS / DarlingLucia** — allocator tuning and low-spec improvements incorporated upstream.
- **PengVIn** — reference inspiration for CPU and streaming improvements.
- **VIctory Bogdy (`ByBogdy`)** — architectural inspiration for Wave-5 CPU latency, async saves, background card heap pre-allocation, and frame breakdown concepts (reimplemented cleanly from scratch for Legion's VODKA v0.8.1 base under `GPL-3.0-or-later`).
- **Third-Party Libraries & Fonts** (`licenses/`): **Barlow Font** (SIL OFL 1.1), **Archivo Font** (SIL OFL 1.1), **D3D12 Memory Allocator (D3D12MA)**, **NVIDIA Image Scaling (NIS)**, **VI-Ultrawide**, **libdeflate**, **Opus**.
