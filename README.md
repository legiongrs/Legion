<p align="center">
  <img src="apps/larp/assets/legion-logo-hd.png" alt="Legion" width="180" />
</p>

<h1 align="center">Legion</h1>

<p align="center">
  <strong>Custom Windows x64 runtime forked from <a href="https://github.com/skuza-oss/vodka">VODKA v0.9.1</a></strong><br/>
  Focused on CPU frame-prep latency (<code>PrepMs</code>), XeSS FG frame pacing, anti-hitch stability, FIFO driving streaming, 16 GB RAM resilience, Raw Reflections, and a native OLED control panel.
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0--or--later-ff1493.svg" alt="License: GPL-3.0-or-later" /></a>
  <img src="https://img.shields.io/badge/Version-v0.7.0-ff1493.svg" alt="Version: v0.7.0" />
  <img src="https://img.shields.io/badge/Base-VODKA%20v0.9.1-2ee6c5.svg" alt="Base: VODKA v0.9.1" />
  <img src="https://img.shields.io/badge/Platform-Windows%20x64%20(D3D12)-0b0a0c.svg" alt="Platform: Windows x64" />
</p>

---

> **Legal Notice:** Legion is an open-source runtime translation layer. It does **not** include any game files, copyrighted assets, saves, or shader caches. You must provide your own legally obtained game directory.

## What's New in Legion (`v0.7.0`)

Built on **VODKA v0.9.1** with **0 shader-cache invalidation**, **`Legion v0.7.0`** introduces **4 original profile-guided CPU & I/O optimizations** derived directly from real `16.93T`-count gameplay profiles (`legion.profdata`) plus **GPU-only Visual Fidelity Presets** in **`LegionLauncher.exe` v0.7.0** (raising textures to 100% Full, High/Ultra RT GI, soft shadows, water SSR, volumetrics, POM, 16× AF, color filter, and free-roam rain fix with **zero extra CPU draw calls**).

### Exclusive Runtime Flags (`LEGION_*`)

Every Legion feature is reversible via environment variable for clean A/B testing (enabled by default in `LegionLauncher.exe` and `launch-legion.ps1`):

| Variable | Default in Launcher | Unset Behavior | What It Does |
|---|---|---|---|
| `LEGION_RAW_HASH_CACHE` | `on` | `off` (upstream) | *(New in v0.7.0)* Precomputes parsed `u64` shader hashes and static Raw-Reflection predicates (`role_candidate`, `watched_candidate`, `trace_stages`) once at `HostPipeline::new()`, eliminating ~43B per-draw/dispatch/ExecuteIndirect hex-string parses when Raw Reflections is active. |
| `LEGION_OWNED_TLS_CACHE` | `on` | `off` (upstream) | *(New in v0.7.0)* Upgrades `regions::OWNED`'s thread-local predecessor cache from 1-slot to a 4-way MRU cache with exact `next_start` gap upper bounds, eliminating `RwLock`/`BTreeMap` thrashing on alternating multi-buffer queries. |
| `LEGION_SHADOW_MRU` | `on` | `off` (upstream) | *(New in v0.7.0)* Upgrades `shadow::KEPT_ANSWERS` from FIFO to true MRU promotion + LRU tail eviction and skips redundant `title` scratch zero-fills immediately overwritten by `read_into`. |
| `LEGION_QUIET_VERDICT` | `on` | `off` (upstream) | *(New in v0.7.0)* Deduplicates ~76k/hr per-frame healthy `LARP_RR_RAW_STAMP_VERDICT` disk writes (logging every fault/mismatch immediately + a 1,800-frame heartbeat), shrinking `logs/play.log` by **~10–13×** alongside `LARP_HITCH_MS=120`. |
| `LEGION_XELL_SLEEP` | `off` | `on` (upstream) | *(v0.5.0)* Bypasses blocking `xellSleep` calls while preserving `xellSetSleepMode(bLowLatencyMode=1)` and all 6 XeLL frame markers, cutting `present_ms` spikes and frame-pacing stutters in XeSS Frame Generation (credit: TEQUILA). |
| `LEGION_XEFG_HYSTERESIS` | `on` | `off` (upstream) | *(New in v0.5.0)* Requires 2 consecutive valid tagged frames before re-enabling XeSS FG after pause/menu transitions and orders `xefgSwapChainSetEnabled(true)` ahead of resource/constant tagging on resume (credit: TEQUILA / Hyperport). |
| `LEGION_D16_BIAS` | `on` | `off` (upstream) | *(New in v0.5.0)* Scales `DepthBias` by `256×` for Xbox `D16_S8` (`118`) passes hosted as PC 24-bit `D24_UNORM_S8_UINT`, eliminating concentric headlight shadow ripples at night regardless of PSO subobject order (credit: Beer / larp-more-better v0.8.1). |
| `MIMALLOC_ALLOW_LARGE_OS_PAGES` | `1` | `0` | *(New in v0.5.0)* Probes Win32 `SeLockMemoryPrivilege` at startup and uses 2 MiB OS Large Pages for `mimalloc` when granted, falling back seamlessly to 4 KiB pages otherwise. Optional one-click setup script included (`enable-large-pages-admin.cmd`, credit: larp-more-better v0.8.1). |
| `LEGION_ASYNC_SAVES` | `on` | `off` (sync) | Extends `XGameSave`'s FIFO background worker (`SAVES.schedule`) from commits only to also cover `quota_async`, `delete_async`, and `read_async`, eliminating `300–1,400 ms` title-thread stalls behind autosave `fsync`. |
| `LEGION_HIRES_SLEEP` | `on` | `off` (plain `Sleep`) | Uses a per-thread `CREATE_WAITABLE_TIMER_HIGH_RESOLUTION` timer for short title polling `Sleep(1..=2 ms)` calls, coexisting cleanly with VODKA v0.9.0's `RecordingTask` `Sleep(0)` skip. Automatically skips `>= 3 ms`, audio threads (WASAPI/XMA/APU/DSP/ProAudio), and learned audio callsites. |
| `LEGION_CARD_HEAP_AHEAD` | `on` | `off` | Spawns a `THREAD_PRIORITY_BELOW_NORMAL` background worker (`legion-card-heaps`) that pre-allocates one spare 128 MiB `Kind::Card` D3D12 buffer heap whenever free space gets low and VRAM headroom remains safely below `target`. |
| `LEGION_EMPTY_LIST_FAST` | `on` | `off` | Fast path inside `Host::submit` for empty command lists with no GPU commands, deferred steps, close fills, card fills, title barriers, value-write marks, or repeat syncs. |
| `LEGION_FRAME_BREAKDOWN` | `on` | `off` | Appends steady-state per-frame layer timing averages (`present`, `dlssfg`, `prep`, `pre_prep`, `gpu_wait`, `thin_wait`, `reflex`, `frame_wait`, `heapfeed`, `pso_wait`, `residency`, `empty_fast/f`) to the periodic 5-second FPS line in `logs/play.log`. |
| `LEGION_LOW_RAM_MB` | `1024` | `2048` (upstream) | Configurable RAM-pressure threshold (`512..=8192` MiB with `+512` MiB recovery hysteresis) in `larp-gpu/heaps.rs`. Prevents false low-RAM alarms on 16 GB PCs from prematurely disabling `LARP_ADAPTIVE_MIP_LIMITS` or shrinking `upload_spares` from `8 → 1`. |
| `LEGION_TEX_SPEED_DEMOTE` | `off` | `on` (upstream) | Raises the title's high-speed mip demotion threshold (`28.0 → 999.0`) while VRAM/RAM are healthy to keep road textures sharp at high driving speeds, automatically restoring `28.0` if memory pressure triggers. |
| `LEGION_PRIORITY` | `above_normal` | unchanged | Sets the Win32 process priority class (`normal`, `above_normal`, `high`) at startup to reduce background app interference without starving OS audio or GPU drivers. |

### Visual, Launcher & HUD Identity
- **Exclusive Control Panel (`LegionLauncher.exe` v0.7.0):** Standalone native Windows GUI built in pure Rust + Edge WebView2 (`legion-launcher/`) with OLED graphite `#0b0a0c`, neon `#ff1493`, cyan-mint `#2ee6c5`, live **EN / PT-BR** switcher, 5 tabs (*Home*, *Graphics*, *Legion Tuning*, *Logs & Tools*, *About*), 1-click **GPU-only Visual Fidelity Presets** (*Balanced 8 GB*, *RTX 12 GB Fidelity*, *Ultra 16 GB+*) that preserve CPU LOD cuts, automatic runtime installer, non-destructive `settings.ini` merge, 1-click *Legion Recommended* vs *Pure VODKA v0.9.1 A/B* presets, and live `logs/play.log` telemetry.
- **Typography:** Hybrid **Barlow Condensed** (headers/FPS/tabs) + **Barlow Medium** (body text, SIL OFL) with fixed tabular digit advance widths so FPS counters never jitter horizontally.
- **Themes:** Native **`legion`** (OLED graphite `#0b0a0c` + neon `#ff1493` + cyan-mint `#2ee6c5`) and **`legion-wine`** (`#10050b` + `#ffffff` + `#ff1493`), selectable in `LegionLauncher.exe` or via `LARP_OVERLAY_THEME`.
- **Overlay:** Chamfered octagon `L` emblem, `3 px` neon top accent bar on `F9` / `F10` / notices, `4 px` tactical corners, and custom high-res Windows icon (`legion.ico`).

---

## Quick Start

### Option A — Portable Release (Recommended, 2 Clicks)
1. Download **`Legion-v0.7.0-windows-x86_64-v3.zip`** from the **[GitHub Releases](https://github.com/legiongrs/Legion/releases/latest)** page (universal `x86-64-v3` + Fat LTO build — compatible with Intel 4th-gen+ and AMD Ryzen CPUs).
2. Extract to its own clean folder (e.g. `D:\Games\Legion\`) — never inside another build's folder.
3. Double-click **`LegionLauncher.exe`**:
   - Click **Browse** to select your legally obtained game folder (containing `game_scarlett_master.exe`).
   - Click **Install Runtimes** once (downloads and SHA-256-verifies official D3D12 Agility SDK, DLSS, Streamline, FSR, XeSS, and SDL3 DLLs directly from their publishers).
   - *(NVIDIA GPUs — recommended once per driver update)* Click **NVIDIA 2 GB Shader Heap** in the *Logs & Tools* tab (or run `setup-nv-shader-heap-admin.cmd` as Administrator).
   - Tune graphics, HUD theme, and `LEGION_*` flags before launch, then click **PLAY LEGION**.
4. **In-game controls:** **`F9`** toggles the performance HUD, **`F10`** opens live settings. *(You can also launch via CLI with `play-legion.cmd`.)*

### Option B — Build from Source (Native CPU & Custom PGO)

#### Prerequisites (Windows x64)
- **[Rust (`rustup`)](https://rustup.rs/)** matching `rust-toolchain.toml` (`rustup component add llvm-tools` for PGO)
- **[Visual Studio 2022 Build Tools](https://visualstudio.microsoft.com/downloads/#build-tools-for-visual-studio-2022)** (*Desktop development with C++* / MSVC x64 + Windows 11 SDK with `dxc.exe` and `rc.exe`)
- **[Git for Windows](https://git-scm.com/download/win)**

```powershell
git clone https://github.com/legiongrs/Legion.git
cd Legion

# Fast build tuned for your CPU (Thin LTO, ~3 min)
.\scripts\build-legion.ps1 -Mode fast -TargetCpu native -Deploy -DeployDir "D:\Games\Legion"

# Full release build (Fat LTO + codegen-units=1)
.\scripts\build-legion.ps1 -Mode release -TargetCpu native -Deploy -DeployDir "D:\Games\Legion"

# Custom PGO trained on your own hardware (recommended for maximum CPU gains):
.\scripts\build-legion.ps1 -Mode pgo-gen -TargetCpu native -Deploy -DeployDir "D:\Games\Legion"
# Set $env:LLVM_PROFILE_FILE = "$PWD\pgo-data\legion-%p.profraw" (never use %m with pgo-flush),
# drive 5-8 min in dense city via LegionLauncher.exe or play-legion.cmd, close cleanly, then:
.\scripts\build-legion.ps1 -Mode pgo-use -TargetCpu native -Deploy -DeployDir "D:\Games\Legion"

# Optional: build the standalone LegionLauncher.exe GUI from source (pure Rust, no Node.js required)
cd legion-launcher
cargo build --release
copy target\release\LegionLauncher.exe "D:\Games\Legion\LegionLauncher.exe"
```

### How to Share Test Results
Open a **[Playtest & Benchmark Report](https://github.com/legiongrs/Legion/issues/new/choose)** with your CPU, GPU (VRAM), RAM, driver version, build mode (`x86_64-v3` / `fast` / `release` / `pgo-use`), and **`logs/play.log`** (`LEGION_FRAME_BREAKDOWN=on` is enabled by default).

---

## Benchmarks (Real Gameplay Logs)

Measured on **AMD Ryzen 5 4500 (6C/12T, Zen 2) + NVIDIA RTX 3060 12 GB (Driver 621.47) + 16 GB RAM**, Windows 11, `1920x1080`, Xbox Series S profile, Hardware RT ON, DLSS Preset M, XeSS 3.0.2 FG 2×:

| Build & Graphics Profile | Duration / Windows | `5k–7k draws` FPS (med) | `7k+ draws` FPS (med / p10) | `XeSS FG 2×` Shown (med / p90) | `XeFG Long` (p50 / p90) | Max `present_ms` (hitches) | Crashes / Misses |
|---|---|---|---|---|---|---|---|
| `Legion v0.4.0` **PGO** (`DLSS Quality` + full GPU effects) | `8.3 min` (`n=97`) | `17.9` | `14.0` / `12.6` | `32.1` / `39.1` | `84.9` / `103.6 ms` | `1,578.8 ms` | `0` / `0` |
| `Legion v0.5.0` **no PGO** (Thin LTO, `DLSS Quality` + full GPU effects) | `2h 21m` (`n=188`) | `17.9` (`p90 22.9`) | **`15.7`** / `12.4` | `34.0` / `43.2` | `84.1` / `110.0 ms` | **`125.0 ms`** | `0` / `0` |
| **`Legion v0.5.0` FINAL PGO** (`17.83T` counts, Fat LTO, `DLSS Quality` + full GPU effects) | `1h 00m` (`n=683`) | `18.1` *(max `26.5`)* | `15.5` / `13.9` | `41.0` / `56.5` *(max `66.9`)* | `66.6` / `86.6 ms` | `97.9 ms` *(16× lower!)* | `0` / `0` |
| **`Legion v0.6.0` FINAL PGO** (`VODKA v0.9.1`, Fat LTO + `16.93T` PGO, `DLSS Quality` + **Raw Reflections + RR ON**) | `54.4 min` (`n=617`) | `Prep 8.1 ms` | `Prep 9.3 ms` | **`39.3` / `51.6`** *(max `66.6`)* | `thin_wait 2.3 ms` | `346 ms` *(1 >=200 ms, 0 >=500 ms)* | **`0` / `0`** |
| **`Legion v0.7.0`** (Thin LTO pre-PGO, **100% Full Textures + High Shadows/Water/POM + 16× AF + Raw + RR + `v0.7` CPU opts**) | **`1h 37m` (`n=688`)** | `thin_wait 1.2 ms` | `thin_wait 0.9 ms` | `33.3` / `42.8` *(GI Ultra)* | `log 3.17 MB (-10×)` | **`193.8 ms`** *(**0 >=200 ms, 0 >=500 ms**!)* | **`0` / `0`** |

- **`XeLL wait` (`LEGION_XELL_SLEEP=off`):** `0.0 ms` across all `666/666` active XeSS FG windows; frames `> 100 ms` dropped **`7×`** (`4.0/min → 0.58/min`), with only **1 hitch `>= 500 ms`** across the entire 1-hour session (`24,347` shader hits / `0` misses).

---

## Running Unit & Integration Tests

```powershell
cargo test -p larp-gpu --lib legion_
cargo test -p larp-gpu --lib rr_raw
cargo test -p larp-gpu --lib xefg::tests
cargo test -p larp-gpu --lib heaps::tests
cargo test -p larp-hle --lib waits::tests
cargo test -p larp-hle --lib xgamesave
cargo test -p larp-overlay --lib
cargo test -p larp --test shader_output
```

---

## Upstream Documentation & License

- Full upstream **VODKA v0.9.0** documentation is preserved at [docs/UPSTREAM_VODKA_README.md](docs/UPSTREAM_VODKA_README.md) and [CHANGELOG.md](CHANGELOG.md).
- Detailed Legion changelog and technical notes are in [LEGION.md](LEGION.md).

### License & Credits

Legion is licensed under the **GNU General Public License v3.0 or later (`GPL-3.0-or-later`)** — see [LICENSE](LICENSE).

Full credit to the upstream projects and authors that make this runtime possible:
- **[VODKA (`skuza-oss/vodka`)](https://github.com/skuza-oss/vodka)** — direct upstream base (`v0.9.0`), shader translator, D3D12 backend, HLE layer, and runtime verification scripts.
- **[LarpCity (`larpcity/larp`)](https://git.gtahub.st/github/git.larpcity.xyz--larpcity--larp)** — foundational translation layer, shader ecosystem, and HLE architecture.
- **[larp-more-better (`LMB`)](https://github.com/larp-more-better/larp-more-better) & Beer** — `D16_S8` depth-bias 256× scaling for headlight shadows, 2 MiB OS Large Pages (`MIMALLOC_ALLOW_LARGE_OS_PAGES=1`) pattern, and upstream improvements merged via VODKA `v0.9.0`.
- **[TEQUILA (`neon-agi/tequila`)](https://github.com/neon-agi/tequila) & [Hyperport (`mr-zetra/hyperport`)](https://github.com/mr-zetra/hyperport)** — XeSS Frame Generation `xellSleep` bypass and 2-frame resume hysteresis concepts (reimplemented cleanly under `GPL-3.0-or-later`).
- **MiniXS / DarlingLucia** — allocator tuning and low-spec improvements incorporated upstream.
- **PengVIn** — reference inspiration for CPU and streaming improvements.
- **VIctory Bogdy (`ByBogdy`)** — architectural inspiration for Wave-5 CPU latency, async saves, background card heap pre-allocation, and frame breakdown concepts (reimplemented cleanly under `GPL-3.0-or-later`).
- **Third-Party Libraries & Fonts** (`licenses/`): **Barlow Font** (SIL OFL 1.1), **Archivo Font** (SIL OFL 1.1), **D3D12 Memory Allocator (D3D12MA)**, **NVIDIA Image Scaling (NIS)**, **VI-Ultrawide**, **libdeflate**, **Opus**.
