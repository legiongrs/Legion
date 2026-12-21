@echo off
title Legion - NVIDIA Shader Heap Setup (Admin)
net session >nul 2>&1
if errorlevel 1 (
    echo Requesting Administrator privileges to configure NVIDIA Shader Heap (2048 MiB)...
    powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
    exit /b
)
cd /d "%~dp0"
echo Configuring NVIDIA shader heap profile (2048 MiB) via legion.exe nv-profile...
"%~dp0legion.exe" nv-profile --mb 2048
echo.
echo Done! Re-run this script after NVIDIA driver updates.
pause
