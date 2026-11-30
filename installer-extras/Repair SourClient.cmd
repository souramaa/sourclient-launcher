@echo off
rem A shim only — the logic is in sour-maintenance.ps1 next to this
rem file. This is the repair variant that works when the launcher will not start,
rem which people were otherwise fixing by re-running the installer and
rem clicking Repair by hand. Same operation, no wizard.
title Repair SourClient
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0sour-maintenance.ps1" -Action repair
pause
