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
  <img src="https://img.shields.io/badge/Distribution-Portable%20ZIP%20(No%20Installer)-ff1493.svg" alt="Portable ZIP" />
  <img src="https://img.shields.io/badge/Platform-Windows%20x64%20(D3D12)-0b0a0c.svg" alt="Platform: Windows x64" />
</p>

---

> **Portable ZIP Release:** Legion is currently distributed as **portable `.zip` archives** (no Setup installer or GUI launcher `.exe` yet — those will come once further optimizations mature). Just extract the `.zip` into an isolated folder and double-click **`play-legion.cmd`**.
>
> **Legal Notice:** Legion is an open-source runtime translation layer. It does **not** include any game files, copyrighted assets, saves, or shader caches. You must provide your own legally obtained game directory.

## What's New in Legion (`v0.4.0`)

Built directly on **VODKA v0.8.1** (`da4549a76632`) — preserving **100% shader-cache parity (`shader-key f7ddeb45223fe888`)** with upstream VODKA v0.8.1 — Legion adds **8 opt-in runtime optimizations & diagnostics**, a clean **Barlow Condensed / Barlow Medium** HUD with custom themes (`legion` & `legion-wine`), and native CPU/PGO build tooling.

### Exclusive Runtime Flags (`LEGION_*`)

Every Legion feature is reversible via environment variable for clean A/B testing (enabled by default in `launch-legion.ps1`):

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

## Choosing a Download ([Releases](https://github.com/legiongrs/Legion/releases))

| Archive | Target CPU | Who Should Use It |
|---|---|---|
| **`Legion-v0.4.0-windows-x86_64-v3.zip`** *(Recommended for most users)* | `x86-64-v3` (AVX2, Fat LTO) | **All Intel (Haswell / 4th Gen and newer) & AMD (Excavator / Ryzen and newer) CPUs.** Safe universal portable build. |
| **`Legion-v0.4.0-windows-znver2-PGO.zip`** *(AMD Zen 2+ Only)* | `znver2` (Fat LTO + PGO, `3.05T` counts) | **AMD Ryzen 3000 / 4000 / 5000 / 7000 / 9000 (Zen 2 or newer) ONLY.** **Do not run on Intel CPUs** (may crash with `0xc000001d`). |

---

## Quick Start (Portable ZIP — Recommended)

1. **Download & extract** the right `.zip` from **[Releases](https://github.com/legiongrs/Legion/releases)** into an **isolated folder** (e.g., `D:\Games\Legion\`). Do **not** overwrite existing VODKA or Larp installations.
2. **(NVIDIA GPUs — recommended once per driver update):** Right-click **`setup-nv-shader-heap-admin.cmd`** → **Run as Administrator** to configure the 2048 MiB shader heap profile (`legion.exe nv-profile --mb 2048`).
3. **Launch via `play-legion.cmd`:**
   - Double-click **`play-legion.cmd`**.
   - On first run, paste the full path to your game directory (the folder containing `game_scarlett_master.exe`), which is saved to `game-dir.txt`.
   - If `D3D12\D3D12Core.dll` is missing, the launcher automatically runs `scripts\get-runtimes.ps1` to download and SHA-256-verify the official Microsoft D3D12 Agility SDK, DLSS, Streamline, FSR, XeSS, and SDL3 runtimes directly from their publishers.
4. **In-game controls:**
   - **`F9`** toggles the performance HUD.
   - **`F10`** opens the live settings menu (upscaler, Frame Generation, resolution, etc.).

### How to Share Test Results
If you test Legion on your hardware, open a **[Playtest & Benchmark Report](https://github.com/legiongrs/Legion/issues/new/choose)** or post in **Discussions** with:
- Your **CPU, GPU (VRAM), RAM**, and **Windows version / GPU driver**
- Which build you tested (`x86_64-v3`, `znver2-PGO`, or custom source build)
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

## Building from Source (Optional — Custom CPU / PGO)

### Prerequisites (Windows x64)
- **[Rust (`rustup`)](https://rustup.rs/)** matching `rust-toolchain.toml` (`rustup component add llvm-tools` for PGO)
- **[Visual Studio 2022 Build Tools](https://visualstudio.microsoft.com/downloads/#build-tools-for-visual-studio-2022)** (*Desktop development with C++* / MSVC x64 + Windows 11 SDK with `dxc.exe` and `rc.exe`)
- **[Git for Windows](https://git-scm.com/download/win)**

### Build Commands (`scripts/build-legion.ps1`)
```powershell
git clone https://github.com/legiongrs/Legion.git
cd Legion

# Fast build tuned for your CPU (Thin LTO, ~2-3 min)
.\scripts\build-legion.ps1 -Mode fast -TargetCpu native -Deploy -DeployDir "D:\Games\Legion"

# Full release build (Fat LTO + codegen-units=1)
.\scripts\build-legion.ps1 -Mode release -TargetCpu native -Deploy -DeployDir "D:\Games\Legion"

# Custom PGO trained on your own hardware:
.\scripts\build-legion.ps1 -Mode pgo-gen -TargetCpu native -Deploy -DeployDir "D:\Games\Legion"
# Set $env:LLVM_PROFILE_FILE = "$PWD\pgo-data\legion-%p.profraw" (never use %m with pgo-flush),
# drive 5-8 min in dense city via play-legion.cmd, close cleanly, then:
.\scripts\build-legion.ps1 -Mode pgo-use -TargetCpu native -Deploy -DeployDir "D:\Games\Legion"
```

### Running Unit & Integration Tests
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
