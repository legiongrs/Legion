<#
.SYNOPSIS
Isolated launcher for Legion v0.7.0 (Windows x64, base VODKA v0.9.1).
Reads your game folder from game-dir.txt (or prompts on first run) and downloads
official verified runtimes via scripts\get-runtimes.ps1 if missing.
.EXAMPLE
.\launch-legion.ps1
.\launch-legion.ps1 -Console series-x -Intro
#>
param(
    [ValidateSet('series-s', 'series-x')]
    [string]$Console = 'series-s',
    [switch]$Intro,
    [switch]$SkipRuntimes
)

$ErrorActionPreference = 'Stop'

$here = $PSScriptRoot
$exe = Join-Path $here 'legion.exe'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
    Write-Host ''
    Write-Host '=== legion.exe not found in this folder ===' -ForegroundColor Yellow
    Write-Host 'Compile Legion from source and deploy it into this folder using:' -ForegroundColor Cyan
    Write-Host "  .\scripts\build-legion.ps1 -Mode release -TargetCpu native -Deploy -DeployDir `"$here`"" -ForegroundColor White
    Write-Host 'See HOW-TO-INSTALL.txt or README.md for prerequisites and full instructions.'
    Write-Host ''
    exit 1
}

# 1. Resolve game directory from game-dir.txt (or prompt once and save it)
$gameDirFile = Join-Path $here 'game-dir.txt'
$gameDir = ''
if (Test-Path -LiteralPath $gameDirFile -PathType Leaf) {
    $gameDir = (Get-Content -LiteralPath $gameDirFile | Where-Object { $_.Trim() -and -not $_.Trim().StartsWith('#') } | Select-Object -First 1)
    if ($gameDir) { $gameDir = $gameDir.Trim().Trim('"') }
}

if ([string]::IsNullOrWhiteSpace($gameDir) -or -not (Test-Path -LiteralPath (Join-Path $gameDir 'game_scarlett_master.exe') -PathType Leaf)) {
    Write-Host ''
    Write-Host '=== Legion First-Time Setup ===' -ForegroundColor Magenta
    Write-Host 'Enter the full path to your game directory (containing game_scarlett_master.exe):'
    Write-Host 'Example: D:\Games\GTA6' -ForegroundColor DarkGray
    $entered = (Read-Host 'Game directory').Trim().Trim('"')
    if (-not $entered -or -not (Test-Path -LiteralPath (Join-Path $entered 'game_scarlett_master.exe') -PathType Leaf)) {
        throw "game_scarlett_master.exe not found in: '$entered'. Edit game-dir.txt and try again."
    }
    Set-Content -LiteralPath $gameDirFile -Value $entered -Encoding UTF8
    $gameDir = $entered
    Write-Host "Saved to $gameDirFile" -ForegroundColor Green
}

$title = Join-Path $gameDir 'game_scarlett_master.exe'

# 2. Download official publisher-verified runtimes on first run if D3D12Core.dll is missing
$d3d12Core = Join-Path $here 'D3D12\D3D12Core.dll'
$getRuntimes = Join-Path $here 'scripts\get-runtimes.ps1'
if (-not $SkipRuntimes -and -not (Test-Path -LiteralPath $d3d12Core -PathType Leaf) -and (Test-Path -LiteralPath $getRuntimes -PathType Leaf)) {
    Write-Host 'Downloading verified Windows x64 runtimes (D3D12 Agility SDK, DLSS, Streamline, FSR, XeSS, SDL3)...' -ForegroundColor Cyan
    & $getRuntimes -Destination $here
}

# 3. Clear inherited variables for a clean, isolated launch
Get-ChildItem env:LARP_* -ErrorAction SilentlyContinue | ForEach-Object { Remove-Item "env:$($_.Name)" }
Get-ChildItem env:VICTORY_* -ErrorAction SilentlyContinue | ForEach-Object { Remove-Item "env:$($_.Name)" }
Get-ChildItem env:LEGION_* -ErrorAction SilentlyContinue | ForEach-Object { Remove-Item "env:$($_.Name)" }

# 4. Isolated local folders inside Legion's directory
$env:LARP_GAME_DIR       = $gameDir
$env:LARP_CACHE_DIR      = Join-Path $here 'cache'
$env:LARP_DATA_DIR       = Join-Path $here 'data'
$env:LARP_SHADER_REPLACE = Join-Path $here 'shader-replace'
if (Test-Path -LiteralPath (Join-Path $here 'dlss'))       { $env:LARP_DLSS_PATH      = Join-Path $here 'dlss' }
if (Test-Path -LiteralPath (Join-Path $here 'fsr'))        { $env:LARP_FSR_PATH       = Join-Path $here 'fsr' }
if (Test-Path -LiteralPath (Join-Path $here 'xess'))       { $env:LARP_XESS_PATH      = Join-Path $here 'xess' }
if (Test-Path -LiteralPath (Join-Path $here 'streamline')) { $env:LARP_STREAMLINE_DIR = Join-Path $here 'streamline' }

# 5. Core runtime settings (edit freely for your hardware)
$env:LARP_DISPLAY_MODE        = 'borderless'
$env:LARP_RT                  = 'hardware'
$env:LARP_KEPT_MIPS_MB        = '1024'
$env:LARP_ADAPTIVE_MIP_LIMITS = '1'
$env:LARP_ARENA_KEEP          = '0'
$env:LARP_DEFER_LISTS         = '1'
$env:LARP_THIN_STREAM_YIELD   = '1'
$env:LARP_LOG                 = 'info'
$env:NO_COLOR                 = '1'

# 6. Legion v0.3.0..v0.7.0 + VODKA v0.9.1 optimizations (all individually toggleable for A/B testing):
# - LARP_STREAM_SPEED_RULE=soft: VODKA v0.9.1 safe high-speed street sharpness (replaces raw LEGION_TEX_SPEED_DEMOTE)
# - LARP_DSTORAGE_BARRIER_PRIO=1 / LARP_DSTORAGE_SHIELD=1: FIFO realtime streaming + worker shield (-30% late textures)
# - LARP_SCRIPT_GUARD=1: recovers from 2 known story mission script crashes
# - LEGION_LOW_RAM_MB=1024: lowers RAM-pressure threshold for 16 GB PCs (set '' to use upstream 2048 MiB)
# - LEGION_PRIORITY=above_normal: raises Win32 process priority class
# - LEGION_ASYNC_SAVES=on: moves XGameSave quota/read/delete onto the FIFO save worker
# - LEGION_HIRES_SLEEP=on: uses high-res waitable timer for Sleep(1..=2 ms), skipping audio threads/callsites
# - LEGION_CARD_HEAP_AHEAD=on: pre-allocates 1 spare 128 MiB Kind::Card heap in background while under VRAM target
# - LEGION_EMPTY_LIST_FAST=on: fast path in Host::submit for empty command lists
# - LEGION_FRAME_BREAKDOWN=on: logs 5-second per-frame layer averages in logs/play.log
# - LEGION_XELL_SLEEP=off: bypasses blocking xellSleep while keeping XeLL low-latency + markers (XeSS FG anti-stutter)
# - LEGION_XEFG_HYSTERESIS=on: requires 2 consecutive valid frames before resuming XeSS FG after pause/menus
# - LEGION_D16_BIAS=on: scales D16_S8 depth bias 256x to eliminate concentric headlight shadow ripples at night
# - LEGION_RAW_HASH_CACHE=on: precomputes parsed shader hashes & static raw-reflection predicates once per PSO
# - LEGION_OWNED_TLS_CACHE=on: 4-way MRU TLS predecessor cache + exact next_start gap bound in regions::OWNED
# - LEGION_SHADOW_MRU=on: true MRU promotion + LRU tail eviction in KEPT_ANSWERS and scratch zero-fill reuse
# - LEGION_QUIET_VERDICT=on: deduplicates ~76k/hr per-frame raw-reflection verdict disk writes (keeps faults & 1-min heartbeats)
$env:LARP_STREAM_SPEED_RULE        = 'soft'
$env:LARP_DSTORAGE_BARRIER_PRIO    = '1'
$env:LARP_DSTORAGE_SHIELD          = '1'
$env:LARP_SCRIPT_GUARD             = '1'
$env:LARP_HITCH_MS                 = '120'
$env:LEGION_LOW_RAM_MB             = '1024'
$env:LEGION_PRIORITY               = 'above_normal'
$env:LEGION_ASYNC_SAVES            = 'on'
$env:LEGION_HIRES_SLEEP            = 'on'
$env:LEGION_CARD_HEAP_AHEAD        = 'on'
$env:LEGION_EMPTY_LIST_FAST        = 'on'
$env:LEGION_FRAME_BREAKDOWN        = 'on'
$env:LEGION_XELL_SLEEP             = 'off'
$env:LEGION_XEFG_HYSTERESIS        = 'on'
$env:LEGION_D16_BIAS               = 'on'
$env:LEGION_RAW_HASH_CACHE         = 'on'
$env:LEGION_OWNED_TLS_CACHE        = 'on'
$env:LEGION_SHADOW_MRU             = 'on'
$env:LEGION_QUIET_VERDICT          = 'on'

# Native Legion HUD themes: 'legion' (OLED graphite + #ff1493) or 'legion-wine' (crimson-wine + #ff1493)
$env:LARP_OVERLAY_THEME       = 'legion'

# 7. Auto-select XeSS FG / DLSS FG from settings.ini if configured
$settingsPath = Join-Path $here 'data\7952987A\settings.ini'
$fgGen = ''
$fgMult = ''
if (Test-Path -LiteralPath $settingsPath -PathType Leaf) {
    foreach ($line in Get-Content -LiteralPath $settingsPath) {
        $t = ($line -replace ';.*$', '').Trim()
        if ($t -match '^frame_generator\s*=\s*(\S+)') { $fgGen = $Matches[1].ToLowerInvariant() }
        if ($t -match '^frame_generation\s*=\s*(\S+)') { $fgMult = $Matches[1].ToLowerInvariant() }
    }
}
$fgLabel = 'Default (configure in F10 menu)'
if ($fgGen -eq 'xess' -and $fgMult -match '^([234])x?$') {
    $env:LARP_XESS_FG = $Matches[1]
    $fgLabel = "Intel XeSS FG ($($Matches[1])x)"
} elseif ($fgGen -eq 'dlss' -and $fgMult -match '^[234]x?$') {
    $mfgDll = Join-Path $here 'mfg\MFGUnlocker.dll'
    if (Test-Path -LiteralPath $mfgDll -PathType Leaf) {
        $env:LARP_MFG_UNLOCKER = $mfgDll
        $fgLabel = "DLSS FG via Streamline + MFGUnlocker ($fgMult)"
    } else {
        $fgLabel = "DLSS FG ($fgMult)"
    }
}

$logs = Join-Path $here 'logs'
New-Item -ItemType Directory -Force $env:LARP_CACHE_DIR, $env:LARP_DATA_DIR, $logs | Out-Null
$log = Join-Path $logs 'play.log'

Set-Location -LiteralPath $here

$args_ = @('run', "`"$title`"", '--execute', '--console', $Console, '--')
if (-not $Intro) { $args_ += '-skipToIIS' }

Write-Host "=== LEGION v0.7.0 ($Console | Base VODKA v0.9.1 | RT Hardware | Theme: $($env:LARP_OVERLAY_THEME)) ===" -ForegroundColor Magenta
Write-Host "v0.6:  STREAM_SPEED=$($env:LARP_STREAM_SPEED_RULE) | DSTORAGE_FIFO=$($env:LARP_DSTORAGE_BARRIER_PRIO) | SHIELD=$($env:LARP_DSTORAGE_SHIELD) | SCRIPT_GUARD=$($env:LARP_SCRIPT_GUARD)"
Write-Host "v0.4:  ASYNC_SAVES=$($env:LEGION_ASYNC_SAVES) | HIRES_SLEEP=$($env:LEGION_HIRES_SLEEP) | CARD_HEAP_AHEAD=$($env:LEGION_CARD_HEAP_AHEAD) | EMPTY_LIST_FAST=$($env:LEGION_EMPTY_LIST_FAST) | BREAKDOWN=$($env:LEGION_FRAME_BREAKDOWN)"
Write-Host "v0.5:  XELL_SLEEP=$($env:LEGION_XELL_SLEEP) | XEFG_HYSTERESIS=$($env:LEGION_XEFG_HYSTERESIS) | D16_BIAS=$($env:LEGION_D16_BIAS) | LOW_RAM=$($env:LEGION_LOW_RAM_MB)MB | PRIORITY=$($env:LEGION_PRIORITY)"
Write-Host "v0.7:  RAW_HASH_CACHE=$($env:LEGION_RAW_HASH_CACHE) | OWNED_TLS_CACHE=$($env:LEGION_OWNED_TLS_CACHE) | SHADOW_MRU=$($env:LEGION_SHADOW_MRU) | QUIET_VERDICT=$($env:LEGION_QUIET_VERDICT)"
Write-Host "FG:    $fgLabel"
Write-Host "Game:  $title"
Write-Host "Data:  $env:LARP_DATA_DIR"
Write-Host "Cache: $env:LARP_CACHE_DIR"
Write-Host "Log:   $log"

$p = Start-Process -FilePath $exe -ArgumentList $args_ -NoNewWindow -PassThru `
    -RedirectStandardOutput $log -RedirectStandardError "$log.err"
$null = $p.Handle
$p.WaitForExit()
if (Test-Path -LiteralPath "$log.err") {
    Get-Content -LiteralPath "$log.err" | Add-Content -LiteralPath $log
    Remove-Item -LiteralPath "$log.err"
}
Write-Host "exit $($p.ExitCode)"
exit $p.ExitCode
