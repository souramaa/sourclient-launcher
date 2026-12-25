<#
.SYNOPSIS
  Assemble a PORTABLE Rust launcher folder - the files the MSI installs. Builds nothing that ships
  and installs nothing - no MSI, no msiexec, no publish.

.DESCRIPTION
  Phase 6 layout: there is no Java helper any more, so no runtime\, no app\*.jar, no app\lib\.

    <Out>\SourClient.exe          the Tauri shell (release build; the web UI is embedded in it)
    <Out>\bundled-mods\           the main checkout's (core mod etc.), as package-windows.ps1 ships
    <Out>\.sour-portable          marker, plus `version=<tauri.conf.json version>` for package-msi.ps1

  Game Java is not bundled either: launcher-rs picks an installed one or downloads Temurin into
  <data>\runtimes (temurin.rs), exactly as the Java launcher did.

  The exe has to be named SourClient.exe and sit outside a checkout to use the real home
  (install.rs). RUNNING THE RESULT WITHOUT SOUR_HELPER_HOME USES THE REAL HOME (~\.sourclient,
  real tokens). Test it with SOUR_HELPER_HOME set to a scratch folder and SOUR_NO_FOCUS=1.

.EXAMPLE
  .\launcher-rs\package-portable.ps1 -Out "$env:TEMP\sc-rs-portable"
#>
param(
    [Parameter(Mandatory = $true)][string]$Out,
    [string]$TargetDir,
    [switch]$SkipCargo
)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
if (-not $TargetDir) { $TargetDir = Join-Path $PSScriptRoot 'target' }

# The same version build.rs embeds: tauri.conf.json's.
$confText = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'tauri.conf.json'))
$version = [regex]::Match($confText, '"version"\s*:\s*"([^"]+)"').Groups[1].Value
if (-not $version) { throw 'No version in tauri.conf.json' }

if (-not $SkipCargo) {
    Push-Location $PSScriptRoot
    try {
        # cargo writes progress to stderr; through cmd so PowerShell 5.1 does not wrap each line in
        # a NativeCommandError.
        $cargoOut = @(& cmd /c "cargo build --release --target-dir `"$TargetDir`" 2>&1")
        if ($LASTEXITCODE -ne 0) {
            # The whole error, not just cargo's closing note: a build script's panic message comes before it.
            $cargoOut | Where-Object { $_ -notmatch '^\s+(Compiling|Downloaded|Downloading) ' } | Select-Object -Last 60 | Write-Host
            throw "cargo build --release failed ($LASTEXITCODE)"
        }
        $cargoOut | Select-Object -Last 2 | Write-Host
    } finally { Pop-Location }
}
$exe = Join-Path $TargetDir 'release\sourclient-launcher.exe'
if (-not (Test-Path $exe)) { throw "No $exe - build it or drop -SkipCargo" }
# The MSI upgrade keeps the OLD exe when ours has a lower file version, so refuse a mismatched one here.
$fileVersion = (Get-Item $exe).VersionInfo.FileVersion
if ($fileVersion -ne $version) { throw "$exe has file version $fileVersion, tauri.conf.json says $version - set tauri.conf.json's version and rebuild" }

if (Test-Path $Out) {
    # Only ever clear a folder this script made: a wrong -Out must not delete someone's install.
    if (-not (Test-Path (Join-Path $Out '.sour-portable'))) { throw "$Out exists and is not a portable folder this script made" }
    Remove-Item -Recurse -Force $Out
}
New-Item -ItemType Directory -Force $Out | Out-Null
Set-Content -Path (Join-Path $Out '.sour-portable') -Value @('made by launcher-rs/package-portable.ps1', "version=$version") -Encoding ascii

Copy-Item $exe (Join-Path $Out 'SourClient.exe')
# The core mod and its friends. A worktree's bundled-mods\ has no jars (they are gitignored), so -
# like package-windows.ps1 run from the main checkout - take the main checkout's.
$mainRoot = Split-Path -Parent ((& git -C $repo rev-parse --path-format=absolute --git-common-dir).Trim())
$bundled = Join-Path $mainRoot 'bundled-mods'
if (Test-Path $bundled) { Copy-Item -Recurse $bundled (Join-Path $Out 'bundled-mods') }
else { Write-Warning "No $bundled - the package has no core mod and cannot launch a game" }
# Beta versions' jars come from the backend to beta accounts only (betajar.rs) - never in the installer, whose
# contents are public. 26.3 stays beta for 1.2.12. Keep in step with tools\pin-bundled-mods.ps1.
# 1.12.2 and 1.20.1 are developer-only test builds that were never launch-proved. The installer carried them up to 1.2.13.
foreach ($beta in @('sour-fabric-26.3', 'sour-forge-1.12.2', 'sour-forge-1.20.1')) {
    $b = Join-Path (Join-Path $Out 'bundled-mods') $beta
    if (Test-Path $b) { Remove-Item -Recurse -Force $b; Write-Host "Left out of the package (beta or test only): bundled-mods\$beta" }
}

$size = (Get-ChildItem -Recurse $Out | Measure-Object Length -Sum).Sum / 1MB
Write-Host ("Portable launcher {0} at {1}: {2:N0} MB (exe {3:N1} MB)" -f $version, $Out, $size, ((Get-Item $exe).Length / 1MB))
