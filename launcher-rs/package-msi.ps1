<#
.SYNOPSIS
  Rust migration Phase 1: turn a package-portable.ps1 folder into an MSI with jpackage, the way
  package-windows.ps1 builds today's. BUILDS ONLY. Never run the result with msiexec on this PC
  unless you have read its INSTALLDIR and mean it - a "test" MSI with this UpgradeCode installs
  INTO C:\Program Files\SourClient and its uninstall removes the real install (28-10 incident).

.DESCRIPTION
  Same jpackage --type msi arguments as package-windows.ps1 (name, vendor, description, menu,
  shortcut, dir chooser, packaging\windows resources incl. main.wxs, the Terms licence screen,
  icon). Name + vendor are what jpackage derives the UpgradeCode from, so this MSI UPGRADES an
  existing SourClient install in place - which is the whole point, and the whole danger.

  The licence text is generated with package-windows.ps1's New-InstallerLicenseFile logic, copied
  rather than dot-sourced: dot-sourcing that script RUNS the release build.

  After building, the MSI is opened READ-ONLY and its UpgradeCode, INSTALLDIR and launcher entry
  are printed for checking against the installed product.

.EXAMPLE
  .\launcher-rs\package-msi.ps1 -Portable "$env:TEMP\sc-rs-portable" -Out "$env:TEMP\sc-rs-msi"
#>
param(
    [Parameter(Mandatory = $true)][string]$Portable,
    [Parameter(Mandatory = $true)][string]$Out,
    # Also build SourClient-<ver>.exe (jpackage --type exe, same arguments) - the release's
    # SourClient-Setup.exe, which the website links and the manifest's full-installer route downloads.
    [switch]$Exe
)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot

if (-not (Test-Path (Join-Path $Portable '.sour-portable'))) { throw "$Portable is not a package-portable.ps1 folder" }
$marker = Join-Path $Portable '.sour-portable'
$version = ((Get-Content $marker | Where-Object { $_ -like 'version=*' }) -replace '^version=', '')
if (-not $version) { throw "No version= line in $marker (rebuild it with today's package-portable.ps1)" }
if (Test-Path (Join-Path $Portable 'runtime')) { throw "$Portable still has a Java runtime\ - it is an old Phase 1 folder" }

# JDK 25's jpackage: JAVA_HOME first (the GitHub build sets it), else an installed JDK 25.
$jpackage = $null
if ($env:JAVA_HOME -and (Test-Path (Join-Path $env:JAVA_HOME 'bin\jpackage.exe'))) {
    $candidate = Join-Path $env:JAVA_HOME 'bin\jpackage.exe'
    if ((& $candidate --version 2>$null) -match '^25\.') { $jpackage = $candidate }
}
if (-not $jpackage) {
    $jpackage = Get-ChildItem 'C:\Program Files\Java' -Directory -Filter 'jdk-25*' -ErrorAction SilentlyContinue | Sort-Object Name -Descending |
        ForEach-Object { Join-Path $_.FullName 'bin\jpackage.exe' } | Where-Object { Test-Path $_ } | Select-Object -First 1
}
if (-not $jpackage) { throw 'No JDK 25 jpackage.exe (set JAVA_HOME to a JDK 25)' }
if (-not (Get-Command wix.exe -ErrorAction SilentlyContinue)) { throw 'wix.exe not on PATH (dotnet tool install --global wix)' }

if (Test-Path $Out) {
    if (-not (Test-Path (Join-Path $Out '.sour-msi'))) { throw "$Out exists and is not a folder this script made" }
    Remove-Item -Recurse -Force $Out
}
New-Item -ItemType Directory -Force $Out | Out-Null
Set-Content (Join-Path $Out '.sour-msi') 'made by launcher-rs/package-msi.ps1' -Encoding ascii

# The app image jpackage packages: the portable folder, minus our marker, plus the state file
# jpackage expects in any image it did not make itself.
$image = Join-Path $Out 'image\SourClient'
Copy-Item -Recurse $Portable $image
Remove-Item (Join-Path $image '.sour-portable')
# jpackage wants app\.jpackage.xml in any image it did not make itself; nothing at runtime reads it.
New-Item -ItemType Directory -Force (Join-Path $image 'app') | Out-Null
@"
<?xml version="1.0" ?>
<jpackage-state version="25.0.2" platform="windows">
  <app-version>$version</app-version>
  <main-launcher>SourClient</main-launcher>
  <main-class>com.sourclient.launcher.ui.web.BridgeHelperMain</main-class></jpackage-state>
"@ | Set-Content (Join-Path $image 'app\.jpackage.xml') -Encoding ascii
# jpackage runs wix.exe with the image as its working folder, and WiX finds its Util/UI extensions
# only in <cwd>\.wix\extensions - without this copy the build dies with WIX0144 (exit 144).
# package-windows.ps1 does the same, so the shipped install carries .wix too.
$wixDir = Join-Path $repo '.wix'
if (-not (Test-Path (Join-Path $wixDir 'extensions\WixToolset.Util.wixext'))) { throw "$wixDir has no WiX extensions (wix extension add WixToolset.Util.wixext / WixToolset.UI.wixext in the repo root)" }
Copy-Item -Recurse $wixDir (Join-Path $image '.wix')
$extras = Join-Path $repo 'installer-extras'
if (Test-Path $extras) { Get-ChildItem $extras -File | Copy-Item -Destination $image }

# --- licence: package-windows.ps1 New-InstallerLicenseFile, copied ---
$parts = @(
    'By installing SourClient you agree to the SourClient Terms of Use and acknowledge the Privacy Policy below.',
    'Both are also at https://sourclient.com/terms and https://sourclient.com/privacy.', '')
foreach ($doc in @('TERMS_OF_USE.md', 'PRIVACY_POLICY.md')) {
    $text = [IO.File]::ReadAllText((Join-Path $repo $doc), [Text.Encoding]::UTF8)
    $text = [regex]::Replace($text, '(?s)<!--.*?-->', '')
    $text = [regex]::Replace($text, '\[([^\]]+)\]\(([^)]+)\)', '$1 ($2)')
    $text = [regex]::Replace($text, '(?m)^\s{0,3}#{1,6}\s*', '')
    $text = $text.Replace('**', '').Replace('__', '').Replace('`', '')
    $parts += '=================================================================='
    $parts += $text.Trim()
    $parts += ''
}
$joined = ($parts -join "`r`n")
$fold = @{ ([char]0x2014) = '-'; ([char]0x2013) = '-'; ([char]0x2018) = "'"; ([char]0x2019) = "'";
           ([char]0x201C) = '"'; ([char]0x201D) = '"'; ([char]0x2026) = '...'; ([char]0x00A0) = ' ';
           ([char]0x2192) = '->'; ([char]0x2022) = '*' }
foreach ($k in $fold.Keys) { $joined = $joined.Replace([string]$k, $fold[$k]) }
$license = Join-Path $Out 'SourClient-Terms.txt'
[IO.File]::WriteAllText($license, $joined, [Text.Encoding]::ASCII)

# The Apps & features icon (main.wxs reads it as $(env.SOUR_ARP_ICON); WiX inherits jpackage's environment).
# Without it main.wxs falls back to jpackage's JpIcon, which is the 20 MB SourClient.exe embedded a second time
# into every MSI and full installer.
$env:SOUR_ARP_ICON = (Join-Path $repo 'SourClient.ico')
$msiArgs = @(
    '--type', 'msi', '--dest', $Out,
    '--name', 'SourClient', '--app-version', $version, '--vendor', 'SourClient', '--description', 'Sour Client',
    '--app-image', $image,
    '--win-menu', '--win-menu-group', 'SourClient', '--win-shortcut', '--win-dir-chooser',
    '--resource-dir', (Join-Path $repo 'packaging\windows'),
    '--license-file', $license,
    '--icon', (Join-Path $repo 'SourClient.ico'), '--verbose')
# jpackage logs to stderr; scoped Continue so PowerShell 5.1 does not throw a NativeCommandError.
$ErrorActionPreference = 'Continue'
$jpOut = & $jpackage @msiArgs 2>&1 | ForEach-Object { "$_" }
$ErrorActionPreference = 'Stop'
if ($LASTEXITCODE -ne 0) { $jpOut | Write-Host; throw "jpackage failed ($LASTEXITCODE)" }
$msi = Get-ChildItem $Out -Filter *.msi | Select-Object -First 1
if ($Exe) {
    $exeArgs = @($msiArgs); $exeArgs[1] = 'exe'
    $ErrorActionPreference = 'Continue'
    $jpOut = & $jpackage @exeArgs 2>&1 | ForEach-Object { "$_" }
    $ErrorActionPreference = 'Stop'
    if ($LASTEXITCODE -ne 0) { $jpOut | Write-Host; throw "jpackage --type exe failed ($LASTEXITCODE)" }
    $setup = Get-ChildItem $Out -Filter *.exe | Select-Object -First 1
    Write-Host ("EXE: {0} ({1:N0} MB)" -f $setup.FullName, ($setup.Length / 1MB))
}
Remove-Item -Recurse -Force (Join-Path $Out 'image')

# --- read-only inspection ---
# Windows Installer's automation objects are late-bound only: PowerShell 5.1 cannot call
# $view.Fetch() / $record.StringData(n) directly, so every call goes through InvokeMember.
function Invoke-Com($obj, $name, $kind, $argList) { $obj.GetType().InvokeMember($name, $kind, $null, $obj, $argList) }
$installer = New-Object -ComObject WindowsInstaller.Installer
$db = Invoke-Com $installer 'OpenDatabase' 'InvokeMethod' @($msi.FullName, 0)   # 0 = read-only
function Query($sql) {
    $v = Invoke-Com $db 'OpenView' 'InvokeMethod' @($sql)
    [void](Invoke-Com $v 'Execute' 'InvokeMethod' $null)
    $rows = New-Object System.Collections.ArrayList
    while ($r = Invoke-Com $v 'Fetch' 'InvokeMethod' $null) {
        [void]$rows.Add([pscustomobject]@{ A = (Invoke-Com $r 'StringData' 'GetProperty' @(1)); B = (Invoke-Com $r 'StringData' 'GetProperty' @(2)) })
    }
    [void](Invoke-Com $v 'Close' 'InvokeMethod' $null)
    $rows
}
Write-Host ("MSI: {0} ({1:N0} MB)" -f $msi.FullName, ($msi.Length / 1MB))
Query "SELECT Property, Value FROM Property WHERE Property='UpgradeCode' OR Property='ProductVersion' OR Property='ProductName' OR Property='Manufacturer'" |
    ForEach-Object { Write-Host ("  {0} = {1}" -f $_.A, $_.B) }
Query "SELECT Directory, DefaultDir FROM Directory WHERE Directory='INSTALLDIR'" | ForEach-Object { Write-Host ("  INSTALLDIR = {0}" -f $_.B) }
Query "SELECT FileName, FileSize FROM File" | Where-Object { $_.A -match 'SourClient\.exe$' } |
    ForEach-Object { Write-Host ("  launcher file = {0}, {1:N1} MB" -f $_.A, ([double]$_.B / 1MB)) }
# main.wxs turns this property off when an update finds no desktop shortcut. Another jpackage could rename it.
if (@(Query "SELECT Component, Condition FROM Component WHERE Condition='JP_INSTALL_DESKTOP_SHORTCUT'").Count -ne 1) { throw 'The desktop shortcut no longer hangs on JP_INSTALL_DESKTOP_SHORTCUT - fix SourKeepDesktopClean in main.wxs' }
Write-Host ("  files: {0}" -f @(Query 'SELECT File, FileName FROM File').Count)
[void][Runtime.InteropServices.Marshal]::ReleaseComObject($db)
