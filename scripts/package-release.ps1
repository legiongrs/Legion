<#
.SYNOPSIS
Packages a clean, redistributable Legion Windows x64 release ZIP and SHA256SUMS.txt into dist/v<Version>/.
.EXAMPLE
.\scripts\package-release.ps1 -Version 0.5.0 -Variant x86_64-v3 -ExePath "target\x86_64-pc-windows-msvc\release\legion.exe" -LauncherExePath "legion-launcher\target\release\LegionLauncher.exe"
.\scripts\package-release.ps1 -Version 0.5.0 -Variant Launcher-Kit -NoExe
#>
[CmdletBinding()]
param(
    [string]$Version = '0.5.0',
    [Parameter(Mandatory)]
    [string]$Variant,
    [string]$ExePath = '',
    [string]$LauncherExePath = '',
    [string]$ShaderDir = '',
    [switch]$NoExe
)

$ErrorActionPreference = 'Stop'

$repo = (Get-Item -LiteralPath (Join-Path $PSScriptRoot '..')).FullName
if (-not $NoExe) {
    if ([string]::IsNullOrWhiteSpace($ExePath)) {
        throw 'Pass -ExePath <path> or use -NoExe for a source/launcher-only kit.'
    }
    if (-not [IO.Path]::IsPathRooted($ExePath)) {
        $ExePath = Join-Path $repo $ExePath
    }
    if (-not (Test-Path -LiteralPath $ExePath -PathType Leaf)) {
        throw "Executable not found: $ExePath"
    }
}
if (-not [string]::IsNullOrWhiteSpace($LauncherExePath)) {
    if (-not [IO.Path]::IsPathRooted($LauncherExePath)) {
        $LauncherExePath = Join-Path $repo $LauncherExePath
    }
    if (-not (Test-Path -LiteralPath $LauncherExePath -PathType Leaf)) {
        throw "Launcher executable not found: $LauncherExePath"
    }
}

if ([string]::IsNullOrWhiteSpace($ShaderDir)) {
    $ShaderDir = Join-Path $repo 'target\shader-replace'
}
if (-not (Test-Path -LiteralPath $ShaderDir -PathType Container)) {
    throw "Compiled shader-replace directory not found: $ShaderDir"
}

$distRoot = Join-Path $repo "dist\v$Version"
$stageDir = Join-Path $distRoot "stage-$Variant"
$zipPath  = Join-Path $distRoot "Legion-v$Version-windows-$Variant.zip"

if (Test-Path -LiteralPath $stageDir) { Remove-Item -LiteralPath $stageDir -Recurse -Force }
if (Test-Path -LiteralPath $zipPath)  { Remove-Item -LiteralPath $zipPath -Force }
New-Item -ItemType Directory -Force $stageDir | Out-Null

# 1. Core runtime & GUI launcher binaries
if (-not $NoExe) {
    Copy-Item -LiteralPath $ExePath -Destination (Join-Path $stageDir 'legion.exe') -Force
}
if (-not [string]::IsNullOrWhiteSpace($LauncherExePath)) {
    Copy-Item -LiteralPath $LauncherExePath -Destination (Join-Path $stageDir 'LegionLauncher.exe') -Force
}

# 2. Compiled replacement shaders (excluding RETIRED)
$destShaders = Join-Path $stageDir 'shader-replace'
New-Item -ItemType Directory -Force $destShaders | Out-Null
$retired = @()
$retiredFile = Join-Path $repo 'shaders\replace\RETIRED'
if (Test-Path -LiteralPath $retiredFile) {
    $retired = Get-Content -LiteralPath $retiredFile |
        ForEach-Object { ($_ -replace '#.*$', '').Trim() } |
        Where-Object { $_ }
}
Get-ChildItem -LiteralPath $ShaderDir -File | ForEach-Object {
    $baseName = $_.Name -replace '\.(dxil|views|interface|cbvs|srvs|tsrvs|tuavs)$', ''
    if ($retired -notcontains $baseName) {
        Copy-Item -LiteralPath $_.FullName -Destination (Join-Path $destShaders $_.Name) -Force
    }
}
$nvOd = Join-Path $ShaderDir 'nvidia-od'
if (Test-Path -LiteralPath $nvOd) {
    New-Item -ItemType Directory -Force (Join-Path $destShaders 'nvidia-od') | Out-Null
    Copy-Item -Path (Join-Path $nvOd '*') -Destination (Join-Path $destShaders 'nvidia-od') -Force
}

# 3. Runtime downloader script & generic user launcher
$scriptsOut = Join-Path $stageDir 'scripts'
New-Item -ItemType Directory -Force $scriptsOut | Out-Null
Copy-Item -LiteralPath (Join-Path $repo 'scripts\get-runtimes.ps1') -Destination (Join-Path $scriptsOut 'get-runtimes.ps1') -Force
Copy-Item -Path (Join-Path $repo 'scripts\release-launcher\*') -Destination $stageDir -Force

# 4. Licenses & documentation
Copy-Item -LiteralPath (Join-Path $repo 'LICENSE')      -Destination (Join-Path $stageDir 'LICENSE') -Force
Copy-Item -LiteralPath (Join-Path $repo 'README.md')    -Destination (Join-Path $stageDir 'README.md') -Force
Copy-Item -LiteralPath (Join-Path $repo 'LEGION.md')    -Destination (Join-Path $stageDir 'LEGION.md') -Force
Copy-Item -LiteralPath (Join-Path $repo 'CHANGELOG.md') -Destination (Join-Path $stageDir 'CHANGELOG.md') -Force

$licOut = Join-Path $stageDir 'licenses'
New-Item -ItemType Directory -Force $licOut | Out-Null
$licSrc = Join-Path $repo 'licenses'
if (Test-Path -LiteralPath $licSrc) {
    Copy-Item -Path (Join-Path $licSrc '*') -Destination $licOut -Force
}

# 5. Per-package SHA256SUMS.txt
$exeHash = $null
$launcherHash = $null
$hashLines = @()
if (-not [string]::IsNullOrWhiteSpace($LauncherExePath)) {
    $launcherHash = (Get-FileHash -LiteralPath (Join-Path $stageDir 'LegionLauncher.exe') -Algorithm SHA256).Hash.ToLowerInvariant()
    $hashLines += "$launcherHash  LegionLauncher.exe"
}
if (-not $NoExe) {
    $exeHash = (Get-FileHash -LiteralPath (Join-Path $stageDir 'legion.exe') -Algorithm SHA256).Hash.ToLowerInvariant()
    $hashLines += "$exeHash  legion.exe"
}
if ($hashLines.Count -gt 0) {
    Set-Content -LiteralPath (Join-Path $stageDir 'SHA256SUMS.txt') -Value $hashLines -Encoding ASCII
}

# 6. Zip cleanly
Add-Type -AssemblyName System.IO.Compression.FileSystem
[IO.Compression.ZipFile]::CreateFromDirectory($stageDir, $zipPath, [IO.Compression.CompressionLevel]::Optimal, $false)
Remove-Item -LiteralPath $stageDir -Recurse -Force

$zipHash = (Get-FileHash -LiteralPath $zipPath -Algorithm SHA256).Hash.ToLowerInvariant()
$zipMB = [math]::Round((Get-Item -LiteralPath $zipPath).Length / 1MB, 2)
Write-Host "Packaged: $zipPath ($zipMB MB)"
Write-Host "  ZIP SHA-256:      $zipHash"
if ($launcherHash) { Write-Host "  LAUNCHER SHA-256: $launcherHash" }
if ($exeHash)      { Write-Host "  EXE SHA-256:      $exeHash" }
