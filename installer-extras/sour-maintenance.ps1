<#
    SourClient maintenance helper — uninstall (with "keep my stuff?") and
    repair with no wizard.

    WHY THESE ARE SCRIPTS BESIDE THE APP, NOT PAGES IN THE INSTALLER.
    jpackage's only supported customisation hook is overrides.wxi, a stub whose
    own header lists everything it can change: product language, installer
    version, allow upgrades, allow downgrades. Nothing there adds a dialog, and
    nothing there reaches maintenance mode — Windows enters that purely on the
    product code already being installed, decided before any of the template's
    upgrade rules are read. Replacing jpackage's private main.wxs would go stale,
    silently, on the next JDK bump. Verified by extracting the templates from
    JDK 25.0.2 with jimage rather than from docs.

    Both jobs also have to work when the launcher will not start — that is the
    whole point — which rules out putting either one in the launcher UI.

    Called by the two .cmd shims next to it. The logic lives here rather than in
    the shims because batch line-continuation inside a quoted PowerShell command
    breaks on the first apostrophe or bracket, and this needs regexes.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [ValidateSet('uninstall', 'repair')]
    [string] $Action
)

$ErrorActionPreference = 'Continue'

function Get-SourUninstallEntry {
    $roots = @(
        'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*',
        'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*',
        'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*'
    )
    # Matched on DisplayName rather than a hard-coded product code: jpackage mints
    # a new code per version, so a pinned GUID would stop working on the next release.
    Get-ItemProperty $roots -ErrorAction SilentlyContinue |
        Where-Object { $_.DisplayName -eq 'SourClient' } |
        Select-Object -First 1
}

function Get-SourProductCode {
    param($Entry)
    if ($null -eq $Entry) { return $null }
    foreach ($candidate in @($Entry.PSChildName, $Entry.UninstallString)) {
        if ($candidate -and ($candidate -match '\{[0-9A-Fa-f]{8}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{12}\}')) {
            return $Matches[0]
        }
    }
    return $null
}

function Get-SourDataDirectory {
    $fallback = Join-Path $env:USERPROFILE 'SourClientData'
    $state = Join-Path $env:USERPROFILE '.sourclient\state.json'
    if (Test-Path -LiteralPath $state) {
        try {
            $parsed = Get-Content -Raw -LiteralPath $state | ConvertFrom-Json
            # It lives under "settings", NOT at the top level. Reading the top level returned null
            # and fell through to the default below — which happens to be right on a default install
            # and is WRONG for anyone who moved their data folder. On this exact prompt that is the
            # difference between deleting their files and deleting a folder that is not theirs, so
            # the nested read is the real one and the top level is only a legacy fallback.
            if ($parsed.settings -and $parsed.settings.dataDirectory) { return $parsed.settings.dataDirectory }
            if ($parsed.dataDirectory) { return $parsed.dataDirectory }
        } catch {
            # A corrupt state.json must not stop an uninstall; the default is still right.
        }
    }
    return $fallback
}

if ($Action -eq 'repair') {
    Write-Host ''
    Write-Host '  Repair SourClient'
    Write-Host '  ================='
    Write-Host ''
    Write-Host '  This reinstalls the SourClient program files over themselves. It is for'
    Write-Host '  when the launcher will not start or something looks broken.'
    Write-Host ''
    Write-Host '  Your profiles, worlds, screenshots and accounts are NOT touched - they live'
    Write-Host '  in a separate folder the installer never writes to.'
    Write-Host ''
    Read-Host '  Press Enter to repair (or close this window to cancel)' | Out-Null

    $entry = Get-SourUninstallEntry
    $code = Get-SourProductCode -Entry $entry
    # REINSTALL=ALL REINSTALLMODE=vomus is the same operation the wizard's "Repair"
    # button performs; /qb gives a progress bar and no choices, which is the
    # "just update it" behaviour without the menu.
    $args = $null
    if ($code) {
        $args = @('/i', $code, 'REINSTALL=ALL', 'REINSTALLMODE=vomus', '/qb')
    } else {
        $localMsi = Join-Path $PSScriptRoot 'SourClient.msi'
        if (Test-Path -LiteralPath $localMsi) {
            $args = @('/i', $localMsi, 'REINSTALL=ALL', 'REINSTALLMODE=vomus', '/qb')
        }
    }
    if (-not $args) {
        Write-Host ''
        Write-Host '  Could not find an installed SourClient to repair.'
        Write-Host '  Download the latest installer from sourclient.com and run it - same job.'
        exit 1
    }
    Write-Host ''
    Write-Host '  Repairing...'
    $proc = Start-Process msiexec.exe -ArgumentList $args -Wait -PassThru
    if ($proc.ExitCode -ne 0) {
        Write-Host ''
        Write-Host ("  Repair did not complete (code " + $proc.ExitCode + ").")
        Write-Host '  Download the latest installer from sourclient.com and run it instead.'
        exit $proc.ExitCode
    }
    Write-Host ''
    Write-Host '  Done. Start SourClient as normal.'
    exit 0
}

# ---- uninstall --------------------------------------------------------------

$dataDir = Get-SourDataDirectory

Write-Host ''
Write-Host '  Uninstall SourClient'
Write-Host '  ===================='
Write-Host ''
Write-Host '  SourClient itself will be removed by Windows in a moment.'
Write-Host ''
Write-Host '  Your personal files are SEPARATE from the program and live in:'
Write-Host ("    " + $dataDir)
Write-Host ''
Write-Host '  That folder holds your profiles, worlds, screenshots, resource packs, saved'
Write-Host '  accounts and settings. Removing the program does NOT touch it, so reinstalling'
Write-Host '  later picks up exactly where you left off.'
Write-Host ''
Write-Host '  To delete that folder as well, type  DELETE  and press Enter.'
Write-Host '  Anything else - including just pressing Enter - keeps it.'
Write-Host ''

# The default is NO in the strongest sense available: only the exact word DELETE
# wipes anything. Enter, Ctrl-C, a closed window and every typo all keep the files.
$answer = Read-Host '  Delete personal files too?'

if ($answer -and $answer.Trim().ToUpperInvariant() -eq 'DELETE') {
    Write-Host ''
    Write-Host ("  Deleting " + $dataDir + " ...")
    if (Test-Path -LiteralPath $dataDir) {
        try {
            Remove-Item -LiteralPath $dataDir -Recurse -Force -ErrorAction Stop
        } catch {
            # Swallowed on purpose: a locked file must not abort the uninstall itself.
        }
        if (Test-Path -LiteralPath $dataDir) {
            Write-Host '  Could not remove every file - something is still using that folder.'
            Write-Host '  Close SourClient and Minecraft, then delete it by hand:'
            Write-Host ("    " + $dataDir)
        } else {
            Write-Host '  Personal files deleted.'
        }
    } else {
        Write-Host '  Nothing to delete - that folder is not there.'
    }
} else {
    Write-Host ''
    Write-Host '  Keeping your personal files. Nothing in that folder has been touched.'
}

Write-Host ''
Write-Host '  Handing over to the Windows uninstaller...'
$entry = Get-SourUninstallEntry
$code = Get-SourProductCode -Entry $entry
if ($code) {
    Start-Process msiexec.exe -ArgumentList @('/x', $code) | Out-Null
    exit 0
}
if ($entry -and $entry.UninstallString) {
    Start-Process cmd.exe -ArgumentList @('/c', $entry.UninstallString) | Out-Null
    exit 0
}
Write-Host ''
Write-Host '  No SourClient entry found in Add/Remove Programs.'
Write-Host '  Open Settings > Apps > Installed apps and remove it from there.'
exit 1
