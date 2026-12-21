# Legion — Technical Notes & Changelog

Custom Windows x64 runtime (`legion.exe`) forked from **VODKA v0.8.1** (`skuza-oss/vodka`, commit `da4549a76632`).

## License & Upstream Credits

Legion is licensed under **GNU General Public License v3.0 or later (`GPL-3.0-or-later`)**, preserving full license notices and upstream attribution:

- **VODKA** (`skuza-oss/vodka`) — direct upstream base (`v0.8.1`).
- **LarpCity** (`larpcity/larp`) — foundational translation layer & shader/HLE ecosystem.
- **MiniXS / DarlingLucia** — mimalloc commit tuning & low-spec improvements incorporated upstream.
- **PengVIn** — reference inspiration for CPU/streaming optimizations.
- **VIctory Bogdy (`ByBogdy`)** — architectural inspiration for Wave-5 CPU/anti-hitch concepts (reimplemented cleanly under `GPL-3.0-or-later` for Legion's `VODKA v0.8.1` base).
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
