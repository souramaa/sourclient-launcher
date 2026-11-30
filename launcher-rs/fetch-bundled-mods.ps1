<#
.SYNOPSIS
  Download the mod jars the installer ships into bundled-mods\, and refuse any whose SHA-256 is not the one
  pinned in bundled-mods.lock.json.

.DESCRIPTION
  The jars are built elsewhere (they are not part of this repo's source) and each one carries its own GitHub build
  receipt. This repo pins the exact hash of every jar a release ships, so the launcher's receipt and the jars'
  receipts meet in one public file: anyone can match a jar's hash here against the jar's own attestation.

  bundled-mods.lock.json (repo root):
    { "files": [ { "path": "sour-forge-1.8.9/core/SourClient-1.8.9.jar", "sha256": "<64 hex>", "url": "https://..." } ] }

  "path" is relative to bundled-mods\ and must stay inside it. Files already in place with the right hash are kept.

.EXAMPLE
  .\launcher-rs\fetch-bundled-mods.ps1
#>
param([string]$Lock)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$repo = Split-Path -Parent $PSScriptRoot
if (-not $Lock) { $Lock = Join-Path $repo 'bundled-mods.lock.json' }
if (-not (Test-Path $Lock)) { throw "No $Lock - the installer would ship without its mods" }
$root = [IO.Path]::GetFullPath((Join-Path $repo 'bundled-mods'))
$entries = @((Get-Content -Raw $Lock | ConvertFrom-Json).files)
if ($entries.Count -eq 0) { throw "$Lock lists no files" }

foreach ($e in $entries) {
    if ($e.sha256 -notmatch '^[0-9a-f]{64}$') { throw "Bad sha256 for $($e.path)" }
    if ($e.url -notmatch '^https://') { throw "Not an https url for $($e.path)" }
    $dest = [IO.Path]::GetFullPath((Join-Path $root $e.path))
    if (-not $dest.StartsWith($root + [IO.Path]::DirectorySeparatorChar)) { throw "$($e.path) points outside bundled-mods" }
    if ((Test-Path $dest) -and ((Get-FileHash -Algorithm SHA256 $dest).Hash.ToLower() -eq $e.sha256)) {
        Write-Host "ok (already here) $($e.path)"
        continue
    }
    New-Item -ItemType Directory -Force (Split-Path -Parent $dest) | Out-Null
    $tmp = "$dest.part"
    Invoke-WebRequest -UseBasicParsing -Uri $e.url -OutFile $tmp
    $got = (Get-FileHash -Algorithm SHA256 $tmp).Hash.ToLower()
    if ($got -ne $e.sha256) {
        Remove-Item -Force $tmp
        throw "$($e.path): downloaded sha256 $got, lock file says $($e.sha256)"
    }
    Move-Item -Force $tmp $dest
    Write-Host "ok $($e.path) $($e.sha256.Substring(0, 12))"
}
Write-Host "$($entries.Count) bundled file(s) match bundled-mods.lock.json"
