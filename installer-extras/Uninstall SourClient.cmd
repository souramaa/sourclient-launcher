@echo off
rem A shim only — the logic is in sour-maintenance.ps1 next to this file.
rem Batch line-continuation inside a quoted PowerShell command breaks on the first
rem apostrophe or bracket, and that script needs regexes, so nothing lives here.
title Uninstall SourClient
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0sour-maintenance.ps1" -Action uninstall
if errorlevel 1 pause
