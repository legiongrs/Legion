@echo off
title Legion Runtime
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0launch-legion.ps1" %*
if errorlevel 1 pause
