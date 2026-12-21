<#
.SYNOPSIS
Builds the Legion runtime (legion.exe) for Windows x64 and optionally deploys it to a target directory.
.EXAMPLE
.\scripts\build-legion.ps1 -Mode release -TargetCpu x86-64-v3
.\scripts\build-legion.ps1 -Mode fast -TargetCpu znver2 -Deploy -DeployDir "D:\Games\Legion"
.\scripts\build-legion.ps1 -Mode pgo-gen -TargetCpu native -Deploy -DeployDir "D:\Games\Legion"
.\scripts\build-legion.ps1 -Mode pgo-use -TargetCpu native -Deploy -DeployDir "D:\Games\Legion"
#>
[CmdletBinding()]
param(
    [ValidateSet('fast', 'release', 'pgo-gen', 'pgo-use')]
    [string]$Mode = 'release',
    [string]$TargetCpu = 'x86-64-v3',
    [string]$DeployDir = '',
    [switch]$Deploy
)

$ErrorActionPreference = 'Stop'
$sw = [Diagnostics.Stopwatch]::StartNew()

$repo = (Get-Item -LiteralPath (Join-Path $PSScriptRoot '..')).FullName
$targetTriple = 'x86_64-pc-windows-msvc'
$pgoDir = Join-Path $repo 'pgo-data'
$pgoProfdata = Join-Path $pgoDir 'legion.profdata'

# 1. Optional portable toolchain under D:\Dev (if present), otherwise use system PATH
$extraPaths = @()
if (Test-Path -LiteralPath 'D:\Dev\rustup') { $env:RUSTUP_HOME = 'D:\Dev\rustup' }
if (Test-Path -LiteralPath 'D:\Dev\cargo') {
    $env:CARGO_HOME = 'D:\Dev\cargo'
    $extraPaths += 'D:\Dev\cargo\bin'
}
if (Test-Path -LiteralPath 'D:\Dev\Git\cmd') { $extraPaths += 'D:\Dev\Git\cmd' }
if ($extraPaths.Count -gt 0) {
    $env:Path = ($extraPaths -join ';') + ';' + $env:Path
}

# Locate vcvars64.bat if cl.exe is not already in PATH
if (-not (Get-Command cl.exe -ErrorAction SilentlyContinue)) {
    $vcvarsCandidates = @('D:\Dev\VSBuildTools\VC\Auxiliary\Build\vcvars64.bat')
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (Test-Path -LiteralPath $vswhere) {
        $vsPath = (& $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath 2>$null | Select-Object -First 1)
        if ($vsPath) {
            $vcvarsCandidates = @(Join-Path $vsPath 'VC\Auxiliary\Build\vcvars64.bat') + $vcvarsCandidates
        }
    }
    $vcvars = $vcvarsCandidates | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -First 1
    if (-not $vcvars) {
        throw 'MSVC x64 environment not found. Install VS 2022 Build Tools (C++ x64) or run from a Developer PowerShell.'
    }
    Write-Host "Loading MSVC x64 environment ($vcvars)..."
    cmd /c "`"$vcvars`" >nul && set" | ForEach-Object {
        if ($_ -match '^([^=]+)=(.*)$') {
            [Environment]::SetEnvironmentVariable($Matches[1], $Matches[2], 'Process')
        }
    }
    if ($extraPaths.Count -gt 0) {
        if (Test-Path -LiteralPath 'D:\Dev\rustup') { $env:RUSTUP_HOME = 'D:\Dev\rustup' }
        if (Test-Path -LiteralPath 'D:\Dev\cargo')  { $env:CARGO_HOME  = 'D:\Dev\cargo' }
        $env:Path = ($extraPaths -join ';') + ';' + $env:Path
    }
}

# 2. Locate dxc.exe from Windows SDK (or env:DXC)
$dxc = $env:DXC
if (-not $dxc -or -not (Test-Path -LiteralPath $dxc -PathType Leaf)) {
    $kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
    $dxc = Get-ChildItem -LiteralPath $kits -Directory -ErrorAction SilentlyContinue |
        Where-Object Name -Match '^\d+\.\d+\.\d+\.\d+$' |
        Sort-Object { [version]$_.Name } -Descending |
        ForEach-Object { Join-Path $_.FullName 'x64\dxc.exe' } |
        Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } |
        Select-Object -First 1
}
if (-not $dxc) { throw 'dxc.exe not found. Install the Windows 11 SDK or set $env:DXC.' }

# 3. Commit + unique Build ID
$commit = (& git -C $repo rev-parse --short=12 HEAD 2>$null).Trim()
if ($LASTEXITCODE -ne 0 -or -not $commit) { $commit = 'unknown00000' }
$dirty = & git -C $repo status --porcelain=v1 2>$null
$dirtyTag = if ($dirty) { '-dirty' } else { '' }
$stamp = (Get-Date).ToUniversalTime().ToString('yyyyMMddHHmmss')
$buildId = "$commit-$stamp-$Mode$dirtyTag"

# 4. Mode flags
$targetDir = if ($Mode -eq 'pgo-gen') { Join-Path $repo 'target-pgo-gen' } else { Join-Path $repo 'target' }
$rustFlags = @('-C', "target-cpu=$TargetCpu")
$extraCargoArgs = @()

switch ($Mode) {
    'fast' {
        $lto = 'thin'
        $cgu = '8'
    }
    'release' {
        $lto = 'fat'
        $cgu = '1'
    }
    'pgo-gen' {
        $lto = 'fat'
        $cgu = '1'
        New-Item -ItemType Directory -Force $pgoDir | Out-Null
        Get-ChildItem -LiteralPath $pgoDir -Filter '*.profraw' -ErrorAction SilentlyContinue | Remove-Item -Force
        $pgoForward = $pgoDir.Replace('\', '/')
        $rustFlags += @('-C', "profile-generate=$pgoForward")
        $extraCargoArgs += @('--features', 'pgo-flush')
    }
    'pgo-use' {
        $lto = 'fat'
        $cgu = '1'
        $raws = @(Get-ChildItem -LiteralPath $pgoDir -Filter '*.profraw' -ErrorAction SilentlyContinue)
        $sysroot = (& rustc --print sysroot).Trim()
        $llvmProfdata = Get-ChildItem -Path (Join-Path $sysroot 'lib\rustlib') -Filter 'llvm-profdata.exe' -Recurse | Select-Object -First 1
        if ($raws.Count -gt 0) {
            if (-not $llvmProfdata) {
                throw 'llvm-profdata.exe not found (run: rustup component add llvm-tools)'
            }
            Write-Host "Merging $($raws.Count) .profraw file(s) into $pgoProfdata..."
            $rawPaths = @($raws | ForEach-Object { $_.FullName })
            & $llvmProfdata.FullName merge -o $pgoProfdata @rawPaths
            if ($LASTEXITCODE -ne 0) { throw "llvm-profdata merge failed (exit $LASTEXITCODE)" }
            & $llvmProfdata.FullName show $pgoProfdata | Select-Object -First 8 | ForEach-Object { Write-Host "  $_" }
        } elseif (Test-Path -LiteralPath $pgoProfdata) {
            Write-Host "Reusing merged PGO profile at $pgoProfdata..."
            if ($llvmProfdata) {
                & $llvmProfdata.FullName show $pgoProfdata | Select-Object -First 6 | ForEach-Object { Write-Host "  $_" }
            }
        } else {
            throw "No .profraw files or '$pgoProfdata' found in '$pgoDir'. Run with -Mode pgo-gen first."
        }
        $profForward = $pgoProfdata.Replace('\', '/')
        $rustFlags += @('-C', "profile-use=$profForward")
    }
}

Write-Host "=== Building Legion ($Mode | CPU: $TargetCpu | LTO: $lto | CGU: $cgu) ==="
Write-Host "Build ID:   $buildId"
Write-Host "Target dir: $targetDir"
Write-Host "DXC:        $dxc"

$env:DXC                                  = $dxc
$env:RUSTFLAGS                            = $rustFlags -join ' '
Remove-Item Env:CARGO_ENCODED_RUSTFLAGS -ErrorAction SilentlyContinue
$env:CARGO_TARGET_DIR                     = $targetDir
$env:CARGO_PROFILE_RELEASE_LTO            = $lto
$env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS  = $cgu
$env:LEGION_BUILD_ID                      = $buildId
$env:LEGION_TARGET_CPU                    = $TargetCpu

Push-Location -LiteralPath $repo
try {
    & cargo build --release --locked -p larp --bin legion --target $targetTriple @extraCargoArgs
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed (exit $LASTEXITCODE)" }
} finally {
    Pop-Location
}

$exe = Join-Path $targetDir "$targetTriple\release\legion.exe"
if (-not (Test-Path -LiteralPath $exe)) { throw "Binary not found at: $exe" }

# 5. Verify LEGION-BUILD-ID marker and shader-key
$bytes = [IO.File]::ReadAllBytes($exe)
$latin1 = [Text.Encoding]::GetEncoding(28591).GetString($bytes)
$expectedMarker = "LEGION-BUILD-ID:$buildId;"
if (-not $latin1.Contains($expectedMarker)) {
    throw "Marker '$expectedMarker' not found inside $exe!"
}

$savedLarp = @{}
foreach ($v in Get-ChildItem Env:LARP_* -ErrorAction SilentlyContinue) {
    $savedLarp[$v.Name] = $v.Value
    Remove-Item "Env:$($v.Name)"
}
try {
    $shaderOut = & $exe shader-key 2>&1
    if ($LASTEXITCODE -ne 0) { throw "legion.exe shader-key failed: $shaderOut" }
} finally {
    foreach ($k in $savedLarp.Keys) {
        [Environment]::SetEnvironmentVariable($k, $savedLarp[$k], 'Process')
    }
}

$hash = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash
$sizeMB = [math]::Round((Get-Item -LiteralPath $exe).Length / 1MB, 2)
Write-Host "OK! legion.exe ($sizeMB MB) verified | SHA-256: $hash"

# 6. Optional deploy
if ($Deploy) {
    if ([string]::IsNullOrWhiteSpace($DeployDir)) {
        throw 'Pass -DeployDir <path> when using -Deploy.'
    }
    if (-not (Test-Path -LiteralPath $DeployDir)) {
        New-Item -ItemType Directory -Force $DeployDir | Out-Null
    }
    Write-Host "Deploying to $DeployDir ..."
    Copy-Item -LiteralPath $exe -Destination (Join-Path $DeployDir 'legion.exe') -Force

    # Sync compiled replacement shaders (skipping RETIRED ones)
    $builtShaders = Join-Path $targetDir 'shader-replace'
    $destShaders  = Join-Path $DeployDir 'shader-replace'
    if (Test-Path -LiteralPath $builtShaders) {
        New-Item -ItemType Directory -Force $destShaders | Out-Null
        $retired = @()
        $retiredFile = Join-Path $repo 'shaders\replace\RETIRED'
        if (Test-Path -LiteralPath $retiredFile) {
            $retired = Get-Content -LiteralPath $retiredFile |
                ForEach-Object { ($_ -replace '#.*$', '').Trim() } |
                Where-Object { $_ }
        }
        Get-ChildItem -LiteralPath $builtShaders -File | ForEach-Object {
            $baseName = $_.Name -replace '\.(dxil|views|interface|cbvs|srvs|tsrvs|tuavs)$', ''
            if ($retired -notcontains $baseName) {
                Copy-Item -LiteralPath $_.FullName -Destination (Join-Path $destShaders $_.Name) -Force
            }
        }
        $nvOd = Join-Path $builtShaders 'nvidia-od'
        if (Test-Path -LiteralPath $nvOd) {
            New-Item -ItemType Directory -Force (Join-Path $destShaders 'nvidia-od') | Out-Null
            Copy-Item -Path (Join-Path $nvOd '*') -Destination (Join-Path $destShaders 'nvidia-od') -Force
        }
    }

    # Bootstrap generic launcher, runtime downloader, and licenses only if missing (never overwrite user files)
    $launcherSrc = Join-Path $repo 'scripts\release-launcher'
    if (Test-Path -LiteralPath $launcherSrc) {
        Get-ChildItem -LiteralPath $launcherSrc -File | ForEach-Object {
            $dst = Join-Path $DeployDir $_.Name
            if (-not (Test-Path -LiteralPath $dst)) {
                Copy-Item -LiteralPath $_.FullName -Destination $dst
            }
        }
    }
    $getRtSrc = Join-Path $repo 'scripts\get-runtimes.ps1'
    $getRtDst = Join-Path $DeployDir 'scripts\get-runtimes.ps1'
    if ((Test-Path -LiteralPath $getRtSrc) -and -not (Test-Path -LiteralPath $getRtDst)) {
        New-Item -ItemType Directory -Force (Join-Path $DeployDir 'scripts') | Out-Null
        Copy-Item -LiteralPath $getRtSrc -Destination $getRtDst
    }
    $licSrc = Join-Path $repo 'licenses'
    if (Test-Path -LiteralPath $licSrc) {
        $licDst = Join-Path $DeployDir 'licenses'
        New-Item -ItemType Directory -Force $licDst | Out-Null
        Copy-Item -Path (Join-Path $licSrc '*') -Destination $licDst -Force
    }
    $rootLic = Join-Path $repo 'LICENSE'
    if ((Test-Path -LiteralPath $rootLic) -and -not (Test-Path -LiteralPath (Join-Path $DeployDir 'LICENSE'))) {
        Copy-Item -LiteralPath $rootLic -Destination (Join-Path $DeployDir 'LICENSE')
    }
    Write-Host "Deployed to $DeployDir!"
}

Write-Host ("Total time: {0:mm\:ss}" -f $sw.Elapsed)
