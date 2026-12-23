# Legion — Technical Notes & Changelog

Custom Windows x64 runtime (`legion.exe`) forked from **VODKA v0.9.1** (`skuza-oss/vodka`).

## License & Upstream Credits

Legion is licensed under **GNU General Public License v3.0 or later (`GPL-3.0-or-later`)**, preserving full license notices and upstream attribution:

- **VODKA** (`skuza-oss/vodka`) — direct upstream base (`v0.9.1`).
- **LarpCity** (`larpcity/larp`) — foundational translation layer & shader/HLE ecosystem.
- **larp-more-better (`LMB`) & Beer** — `D16_S8` depth-bias 256× headlight shadow fix, 2 MiB OS Large Pages (`MIMALLOC_ALLOW_LARGE_OS_PAGES=1`) pattern, and upstream improvements merged via VODKA `v0.9.0`.
- **TEQUILA (`neon-agi/tequila`) & Hyperport (`mr-zetra/hyperport`)** — XeSS Frame Generation `xellSleep` bypass and 2-frame resume hysteresis concepts (reimplemented cleanly under `GPL-3.0-or-later`).
- **MiniXS / DarlingLucia** — mimalloc commit tuning & low-spec improvements incorporated upstream.
- **PengVIn** — reference inspiration for CPU/streaming optimizations.
- **VIctory Bogdy (`ByBogdy`)** — architectural inspiration for Wave-5 CPU/anti-hitch concepts (reimplemented cleanly under `GPL-3.0-or-later`).
- **VI-Ultrawide**, **D3D12MA**, **NVIDIA NIS**, **Barlow Font (SIL OFL)**, **Archivo Font (SIL OFL)** — see `licenses/`.

## Build Modes (`scripts/build-legion.ps1`)

The build script automatically locates system Rust/Cargo, Git, Visual Studio Build Tools (`vswhere.exe`), and Windows 11 SDK (`dxc.exe`).

```powershell
# 1. Universal release build (x86-64-v3 + Fat LTO + codegen-units=1)
.\scripts\build-legion.ps1 -Mode release -TargetCpu x86-64-v3

# 2. Fast iteration build (Thin LTO)
.\scripts\build-legion.ps1 -Mode fast -TargetCpu x86-64-v3

# 3. Profile-Guided Optimization (PGO) trained on your own gameplay:
#    Step A: Build instrumented binary with pgo-flush and deploy
.\scripts\build-legion.ps1 -Mode pgo-gen -TargetCpu native -Deploy -DeployDir "D:\Games\Legion"
#    Step B: Play 5-8 minutes of heavy city driving
#    Step C: Merge .profraw -> pgo-data/legion.profdata and compile final PGO + Fat LTO binary
.\scripts\build-legion.ps1 -Mode pgo-use -TargetCpu native -Deploy -DeployDir "D:\Games\Legion"
```

> **PGO Tip:** Never use `%m` in `LLVM_PROFILE_FILE` when `pgo-flush` is enabled (periodic flushing with online merge causes exponential `2^N` counter growth and `u64` overflow). Always use `legion-%p.profraw`.

## Changelog

### v0.6.0 — VODKA v0.9.1 Rebase, Raw Reflections, FIFO Driving Streaming & Upgraded LegionLauncher
- **Upstream base upgraded to `VODKA v0.9.1`** (264 files, **0 NVIDIA shader-cache invalidation**; 6 replacement shaders updated cleanly):
  - **Faster texture streaming while driving:** Realtime streaming queues drain FIFO (`LARP_DSTORAGE_BARRIER_PRIO=1`, `LARP_DSTORAGE_SHIELD=1`) + safe high-speed streaming rule (`LARP_STREAM_SPEED_RULE=soft|off`, replacing raw `motion + 0x30` mutation while preserving backward compatibility for `LEGION_TEX_SPEED_DEMOTE`).
  - **GPU snapshot batching (`#5258`):** Batches shader data uploads in one GPU dispatch and clears padding in larger blocks to lower CPU submission (`PrepMs`) overhead.
  - **Graduated 16 GB RAM protection (`ram.rs`):** Stepwise memory return off the render/present threads (`< 6 / 3 / 2 / 1 GiB`), trimming clean DXCache file pages first and thinning only distant textures under pressure.
  - **Raw Reflections (`raw_reflections = on` + DLSS Ray Reconstruction):** Unfiltered reflections denoised by DLSS RR with updated camera, distance, and motion guides (NVIDIA RTX only, opt-in).
  - **Visual & stability fixes:** Concrete road headlight moiré rings fixed (`d4f7cbbbf181e452`), 5 local-shadow compute shaders fixed (`8×8` dark tile flicker `#1601`), saved Draw Distance / LOD automatically restored on load, 2 story-mission script crash guards (`LARP_SCRIPT_GUARD=1`), SDL 16 ms idle polling, persistent overlay mode (`Off / Simple / Full`), remappable settings key (`F1–F4` / `F10` / `View+Menu`), optional high-polling mouse batching (`LARP_MOUSE_RAW_BATCH=1`).
- **`LegionLauncher.exe` v0.6.0:** Upgraded native Rust/WebView2 OLED control panel with frameless custom titlebar, 5-tab sidebar navigation (*Home*, *Graphics*, *Legion Tuning*, *Logs & Tools*, *About*), auto OS locale (`EN / PT-BR`), custom OLED chamfered neon `L` icon, and direct controls for `Ray Reconstruction + Raw Reflections`, `LARP_STREAM_SPEED_RULE`, `DirectStorage FIFO + Shield`, `Story Mission Crash Guard`, and `High-Polling Mouse Batching`.
- **All 12 exclusive Legion optimizations preserved** (`LEGION_XELL_SLEEP=off`, `LEGION_XEFG_HYSTERESIS=on`, `LEGION_D16_BIAS=on`, `MIMALLOC_ALLOW_LARGE_OS_PAGES`, `LEGION_ASYNC_SAVES`, `LEGION_HIRES_SLEEP`, `LEGION_CARD_HEAP_AHEAD`, `LEGION_EMPTY_LIST_FAST`, `LEGION_FRAME_BREAKDOWN`, `LEGION_LOW_RAM_MB`, `LEGION_PRIORITY`, and `LEGION_TEX_SPEED_DEMOTE` fallback).

### v0.5.0 — VODKA v0.9.0 Convergence, XeSS FG Smoothing, D16_S8 Shadows & Large Pages
- **Upstream base upgraded to `VODKA v0.9.0`** (394 upstream commits): brings Smooth Frame Pacing (`LARP_FRAME_PACING=1`, yielding to DLSS/FSR/XeSS FG), native Triple Buffering (`LARP_SWAPCHAIN_BUFFERS=3`), high-res waitable frame-limiter (`LARP_FRAME_WAITABLE_TIMER=1`), draw-call/descriptor optimizations (`LARP_TRANSIENT_KEEP_ON_STREAM`, `LARP_STAND_PREFETCH`, `LARP_DESCRIPTOR_COARSE_STRIPES`, `LARP_DESC_READ_YIELD`, `LARP_THIN_EARLY_LARGE`, `LARP_THIN_TAIL_BOOST`, AVX2 shadow scans, deferred D3D12 heap destruction), DirectStorage driving freeze fix (`#4993`, ZLIB disk write off by default), 16× Anisotropic Filtering ON by default, Rain Fix ON, NVIDIA clothing/hair/night-glass/headlight-speckle fixes, DLSS RR INT8 + water reflections + car-glass mask, and 100% shader-key parity with `VODKA v0.9.0`.
- **`LEGION_XELL_SLEEP=off`** (`crates/larp-gpu/src/xefg.rs`, credit: `TEQUILA`): bypasses blocking `xellSleep` calls while preserving `xellSetSleepMode(bLowLatencyMode=1)` and all 6 XeLL frame markers, eliminating XeLL sleep-loop stutter spikes in `XeSS FG 2×`.
- **`LEGION_XEFG_HYSTERESIS=on`** (`crates/larp-gpu/src/xefg.rs`, credit: `TEQUILA` / `Hyperport`): requires 2 consecutive valid tagged frames before re-enabling XeSS FG after a pause/menu transition and orders `xefgSwapChainSetEnabled(true)` ahead of resource/constant tagging on resume.
- **`LEGION_D16_BIAS=on`** (`crates/larp-gpu/src/pipeline/host.rs`, credit: `Beer` / `larp-more-better v0.8.1`): scales `DepthBias` by `256×` for Xbox `D16_S8` (`118`) passes hosted as PC 24-bit `D24_UNORM_S8_UINT`, eliminating concentric headlight shadow ripples at night regardless of PSO subobject order.
- **`MIMALLOC_ALLOW_LARGE_OS_PAGES=1` diagnostic & helper** (`apps/larp/src/main.rs`, `scripts/release-launcher/enable-large-pages-admin.cmd`, credit: `larp-more-better v0.8.1`): probes `SeLockMemoryPrivilege` cleanly at startup and logs whether 2 MiB OS Large Pages are active for `mimalloc` (falling back seamlessly to 4 KiB pages if not granted).

### v0.4.0 — CPU Latency, Anti-Hitch & Layer Telemetry
- **`LEGION_ASYNC_SAVES=on`** (`crates/larp-hle/src/modules/xasync.rs`, `xgamesave/order.rs`, `xgamesave.rs`): adds `xasync::pending_result` and `Order::schedule_with` to run `quota_async`, `delete_async`, and `read_async` on the existing FIFO save worker behind pending commits.
- **`LEGION_HIRES_SLEEP=on`** (`crates/larp-hle/src/modules/waits.rs`, `placement.rs`, `apu/workers.rs`): uses a per-thread `CREATE_WAITABLE_TIMER_HIGH_RESOLUTION` timer for short title `Sleep(1..=2 ms)` polls while skipping `>= 3 ms`, audio threads (WASAPI/XMA/APU/DSP/ProAudio), and learned audio callsites.
- **`LEGION_CARD_HEAP_AHEAD=on`** (`crates/larp-gpu/src/heaps.rs`): spawns a `THREAD_PRIORITY_BELOW_NORMAL` worker (`legion-card-heaps`) that pre-allocates one spare 128 MiB `Kind::Card` buffer heap whenever free chunks fall below `2 * MOST` and VRAM headroom fits under `target`.
- **`LEGION_EMPTY_LIST_FAST=on`** (`crates/larp-gpu/src/host.rs`): fast path inside `Host::submit` for empty command lists with no GPU work, deferred steps, close fills, card fills/tracking, barriers, value-write marks, or repeat syncs.
- **`LEGION_FRAME_BREAKDOWN=on`** (`crates/larp-gpu/src/host.rs`): appends 5-second steady-state per-frame timing averages (`present`, `dlssfg`, `prep`, `pre_prep`, `gpu_wait`, `thin_wait`, `reflex`, `frame_wait`, `heapfeed`, `pso_wait`, `residency`, `empty_fast/f`) to the periodic FPS log line.
- Portable build script (`scripts/build-legion.ps1`), generic release launcher (`scripts/release-launcher/`), and clean release packager (`scripts/package-release.ps1`).

### v0.3.0 — 16 GB RAM Resilience, High-Speed Texture Streaming & PGO
- **`LEGION_LOW_RAM_MB=1024`** (`crates/larp-gpu/src/heaps.rs`): configurable RAM-pressure threshold (`512..=8192` MiB, `+512` MiB recovery hysteresis).
- **`LEGION_TEX_SPEED_DEMOTE=off`** (`apps/larp/src/hooks.rs`, `crates/larp-gpu/src/frame/mip_limits.rs`): raises `g_tex_stream_speed_threshold_q` from `28.0 → 999.0` while memory is healthy, auto-restoring `28.0` under memory pressure.
- **`LEGION_PRIORITY=above_normal`** (`apps/larp/src/main.rs`): Win32 `SetPriorityClass` configuration at startup.

### v0.1.0–v0.2.0 — Visual Identity & Native Build Pipeline
- Custom HD icon (`apps/larp/assets/legion.ico` + `legion.rc` Win32 `VS_VERSION_INFO`), hybrid **Barlow Condensed** + **Barlow Medium** (SIL OFL) HUD typography with tabular digits, native `legion` (`#ff1493` + OLED graphite) & `legion-wine` themes, and F9/F10 HUD polish.
