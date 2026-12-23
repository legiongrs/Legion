@echo off
setlocal
net session >nul 2>&1
if %errorlevel% neq 0 (
    echo Requesting Administrator permission to grant Lock Pages in Memory ^(SeLockMemoryPrivilege^) for 2 MiB Large Pages...
    powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
    exit /b
)
echo === Legion v0.6.0 - Enable 2 MiB OS Large Pages (SeLockMemoryPrivilege) ===
echo Granting SeLockMemoryPrivilege to %USERDOMAIN%\%USERNAME%...
powershell -NoProfile -ExecutionPolicy Bypass -Command ^
  "$ErrorActionPreference='Stop';" ^
  "$acct = [System.Security.Principal.WindowsIdentity]::GetCurrent().Name;" ^
  "$sid  = (New-Object System.Security.Principal.NTAccount($acct)).Translate([System.Security.Principal.SecurityIdentifier]).Value;" ^
  "$tmp  = Join-Path $env:TEMP ('legion-lp-' + [guid]::NewGuid().ToString('N'));" ^
  "New-Item -ItemType Directory -Force $tmp | Out-Null;" ^
  "$cfg  = Join-Path $tmp 'secpol.cfg'; $db = Join-Path $tmp 'secpol.sdb';" ^
  "secedit /export /cfg $cfg /areas USER_RIGHTS | Out-Null;" ^
  "$lines = Get-Content -LiteralPath $cfg;" ^
  "$found = $false;" ^
  "$out = foreach ($l in $lines) {" ^
  "  if ($l -match '^SeLockMemoryPrivilege\s*=\s*(.*)$') {" ^
  "    $found = $true;" ^
  "    if ($Matches[1] -notmatch [regex]::Escape($sid)) { 'SeLockMemoryPrivilege = ' + ($Matches[1].Trim() + ',*' + $sid).TrimStart(',') } else { $l }" ^
  "  } else { $l }" ^
  "};" ^
  "if (-not $found) { $out = $out | ForEach-Object { $_; if ($_ -match '^\[Privilege Rights\]') { 'SeLockMemoryPrivilege = *' + $sid } } };" ^
  "Set-Content -LiteralPath $cfg -Value $out -Encoding Unicode;" ^
  "secedit /configure /db $db /cfg $cfg /areas USER_RIGHTS | Out-Null;" ^
  "Remove-Item -LiteralPath $tmp -Recurse -Force;" ^
  "Write-Host ('SUCCESS: SeLockMemoryPrivilege granted to ' + $acct + ' (*' + $sid + ').') -ForegroundColor Green;" ^
  "Write-Host 'Sign out and sign back in (or reboot Windows) ONCE for 2 MiB Large Pages to take effect.' -ForegroundColor Yellow"
pause
