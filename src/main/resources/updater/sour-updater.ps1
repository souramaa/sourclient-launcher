# Sour Client updater.
#
# Started by the launcher (update/apply.rs) just before it quits. It shows a small
# Sour Client window instead of the Windows installer wizard, and:
#   1. waits for the launcher (and its browser helper processes) to let go of the install folder,
#   2. runs the MSI quietly - elevated, so Windows shows its one permission prompt,
#   3. reads the MSI's own log to move the progress bar,
#   4. opens the new launcher and closes itself.
# Anything it cannot do falls back to the interactive installer.
#
# ASCII only on purpose: Windows PowerShell 5.1 reads a BOM-less script as ANSI. The arrow is built
# from its code point below.

param(
    [Parameter(Mandatory = $true)][int]$LauncherPid,
    [Parameter(Mandatory = $true)][string]$Msi,
    [Parameter(Mandatory = $true)][string]$Installer,
    [Parameter(Mandatory = $true)][string]$AppExe,
    [string]$FromVersion = '',
    [string]$ToVersion = '',
    [string]$Mark = '',
    # SHA-256 of $Msi as the launcher verified it. Checked again right before msiexec; blank = not given
    # (an older launcher), which skips the check.
    [string]$MsiSha256 = '',
    # Shows the whole window and flow with nothing installed and nothing opened - for looking at it.
    [switch]$Preview
)

$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$logFile = Join-Path $here 'updater.log'
$msiLog = Join-Path $here 'msi-install.log'
$installDir = Split-Path -Parent $AppExe

function Log([string]$m) {
    try { Add-Content -LiteralPath $logFile -Value ((Get-Date -Format 's') + ' ' + $m) } catch { }
}

# The fallback: wait for the launcher to go, settle, open the normal installer.
function Wait-Launcher {
    $deadline = (Get-Date).AddSeconds(120)
    while ((Get-Date) -lt $deadline) {
        if (-not (Get-Process -Id $LauncherPid -ErrorAction SilentlyContinue)) { break }
        Start-Sleep -Milliseconds 500
    }
    Start-Sleep -Seconds 2
}
function Start-Fallback([string]$why) {
    Log "fallback to the interactive installer: $why"
    Wait-Launcher
    Start-Process -FilePath $Installer
}

Log "updater start pid=$LauncherPid from=$FromVersion to=$ToVersion dir=$installDir"

# Only an MSI install can be updated quietly. A portable copy (dist\portable, the repo-root exe) has
# no product registered at that folder, and msiexec would install a second copy beside it - so those
# keep the interactive installer.
function Test-MsiInstalledHere {
    $want = $installDir.TrimEnd('\')
    foreach ($root in 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall', 'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall') {
        try {
            foreach ($k in Get-ChildItem -LiteralPath $root -ErrorAction SilentlyContinue) {
                $loc = (Get-ItemProperty -LiteralPath $k.PSPath -ErrorAction SilentlyContinue).InstallLocation
                if ($loc -and ($loc.TrimEnd('\') -ieq $want)) { return $true }
            }
        } catch { }
    }
    return $false
}
if (-not $Preview -and -not (Test-MsiInstalledHere)) {
    Start-Fallback "no MSI product is registered at $installDir"
    exit 0
}
try {
    Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase
} catch {
    Start-Fallback "WPF unavailable: $($_.Exception.Message)"
    exit 0
}

$JOKES = @(
    "Loading faster than you leave a Bed Wars lobby after your bed breaks.",
    "Warming up your frames. (Your 2012 laptop is doing its best. Be kind.)",
    "Setting RAM aside. (Not counting the 40 browser tabs you have open right now.)",
    "Your bed is safe here. Nobody on this screen has a pickaxe.",
    "Checking your ping. We already know what you are going to blame.",
    "Counting your playtime. (Touching grass still does not count.)",
    "Almost there. Unlike your last clutch.",
    "The void has more final kills than any player alive. Stay humble.",
    "Tuning the FPS. It won't fix the aim, but it will be very smooth while you miss.",
    "If your cat walks across the keyboard mid-fight, that is not lag. That is your cat.",
    "Fun fact: 'gg ez' has never once made anyone play better.",
    "Hydrate. Your W/L ratio will not, but you can.",
    "Getting you ready. Your teammates, sadly, we cannot help.",
    "Every Bed Wars rush starts with confidence and ends with 'wait, where's my bed?'",
    "Your 'one more game' is starting. We both know it is not one more game.",
    "Please stand by. Your team's diamond generator is also standing by, unupgraded."
)

$xaml = @'
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        Title="Sour Client Updater" Width="420" SizeToContent="Height" WindowStyle="None"
        AllowsTransparency="True" Background="Transparent" ResizeMode="NoResize"
        WindowStartupLocation="CenterScreen" ShowInTaskbar="True" FontFamily="Segoe UI">
  <Window.Resources>
    <Style x:Key="Btn" TargetType="Button">
      <Setter Property="Foreground" Value="#EDEDEF"/>
      <Setter Property="Background" Value="#18181B"/>
      <Setter Property="BorderBrush" Value="#1AFFFFFF"/>
      <Setter Property="FontSize" Value="13"/>
      <Setter Property="FontWeight" Value="SemiBold"/>
      <Setter Property="Padding" Value="14,0"/>
      <Setter Property="Height" Value="34"/>
      <Setter Property="Margin" Value="8,0,0,0"/>
      <Setter Property="Cursor" Value="Hand"/>
      <Setter Property="Template">
        <Setter.Value>
          <ControlTemplate TargetType="Button">
            <Border x:Name="B" CornerRadius="8" Background="{TemplateBinding Background}" BorderBrush="{TemplateBinding BorderBrush}" BorderThickness="1" Padding="{TemplateBinding Padding}">
              <ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center"/>
            </Border>
            <ControlTemplate.Triggers>
              <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="B" Property="Opacity" Value="0.85"/></Trigger>
            </ControlTemplate.Triggers>
          </ControlTemplate>
        </Setter.Value>
      </Setter>
    </Style>
  </Window.Resources>
  <Border Margin="18" CornerRadius="16" Background="#0D0D0E" BorderBrush="#22FFFFFF" BorderThickness="1" Padding="26,22,26,24">
    <Border.Effect><DropShadowEffect BlurRadius="28" ShadowDepth="0" Opacity="0.65" Color="Black"/></Border.Effect>
    <Grid>
      <StackPanel>
        <Image x:Name="MarkImg" Width="58" Height="58" Margin="0,6,0,14" RenderTransformOrigin="0.5,0.5">
          <Image.RenderTransform><TransformGroup><RotateTransform x:Name="MarkRot"/><TranslateTransform x:Name="MarkMove"/></TransformGroup></Image.RenderTransform>
        </Image>
        <TextBlock x:Name="Title" Text="Updating Sour Client" Foreground="#EDEDEF" FontSize="18" FontWeight="SemiBold" HorizontalAlignment="Center"/>
        <TextBlock x:Name="Versions" Foreground="#7E7E87" FontFamily="Consolas" FontSize="12" HorizontalAlignment="Center" Margin="0,6,0,20"/>
        <Grid x:Name="Track" Height="6">
          <Border CornerRadius="3" Background="#16FFFFFF"/>
          <Border x:Name="Fill" CornerRadius="3" HorizontalAlignment="Left" Width="0">
            <Border.Background>
              <LinearGradientBrush StartPoint="0,0" EndPoint="1,0">
                <GradientStop Color="#087815" Offset="0"/><GradientStop Color="#2FC24A" Offset="1"/>
              </LinearGradientBrush>
            </Border.Background>
          </Border>
        </Grid>
        <DockPanel Margin="0,9,0,0">
          <TextBlock x:Name="Pct" DockPanel.Dock="Right" Foreground="#7E7E87" FontFamily="Consolas" FontSize="12"/>
          <TextBlock x:Name="Step" Foreground="#EDEDEF" FontSize="13" TextTrimming="CharacterEllipsis"/>
        </DockPanel>
        <Border Margin="0,20,0,0" CornerRadius="10" Background="#111113" BorderBrush="#12FFFFFF" BorderThickness="1" Padding="16,12" MinHeight="64">
          <TextBlock x:Name="Joke" Foreground="#C9C9CF" FontSize="13" TextWrapping="Wrap" VerticalAlignment="Center" LineHeight="19"/>
        </Border>
        <StackPanel x:Name="Buttons" Orientation="Horizontal" HorizontalAlignment="Right" Margin="0,18,0,0" Visibility="Collapsed">
          <Button x:Name="Secondary" Style="{StaticResource Btn}"/>
          <Button x:Name="Primary" Style="{StaticResource Btn}" Background="#087815" BorderBrush="#087815" Foreground="White"/>
        </StackPanel>
      </StackPanel>
      <Button x:Name="CloseBtn" Style="{StaticResource Btn}" Content="X" Width="30" Height="30" Padding="0" Margin="0,-8,-12,0"
              HorizontalAlignment="Right" VerticalAlignment="Top" Background="Transparent" BorderBrush="Transparent" Foreground="#7E7E87" Visibility="Collapsed"/>
    </Grid>
  </Border>
</Window>
'@

try {
    $win = [Windows.Markup.XamlReader]::Parse($xaml)
} catch {
    Start-Fallback "window did not build: $($_.Exception.Message)"
    exit 0
}
$ui = @{}
foreach ($n in 'MarkImg', 'MarkRot', 'MarkMove', 'Title', 'Versions', 'Track', 'Fill', 'Pct', 'Step', 'Joke', 'Buttons', 'Secondary', 'Primary', 'CloseBtn') {
    $ui[$n] = $win.FindName($n)
}
$arrow = [string][char]0x2192
if ($FromVersion -and $ToVersion) { $ui.Versions.Text = "$FromVersion  $arrow  $ToVersion" } else { $ui.Versions.Text = $ToVersion }
if ($Mark -and (Test-Path -LiteralPath $Mark)) {
    try {
        $img = New-Object Windows.Media.Imaging.BitmapImage
        $img.BeginInit(); $img.UriSource = New-Object Uri($Mark); $img.CacheOption = 'OnLoad'; $img.EndInit()
        $ui.MarkImg.Source = $img
        $win.Icon = $img
    } catch { Log "mark image: $($_.Exception.Message)" }
}
$win.Add_MouseLeftButtonDown({ try { $win.DragMove() } catch { } })

# ---------------------------------------------------------------- state
$S = @{
    phase = 'waitLauncher'; t0 = Get-Date; pct = 0.0; target = 6.0; proc = $null; logPos = 0L
    jokeAt = Get-Date; tick = 0; helpersSince = $null; doneAt = $null; lastJoke = ''
}
# Where each MSI action puts the bar. RemoveExistingProducts runs first (the old version comes off),
# then the new one goes on; the numbers are "roughly how far through the whole wait".
$MARKS = @{
    'FindRelatedProducts' = 14; 'RemoveExistingProducts' = 18; 'RemoveFiles' = 28; 'CostInitialize' = 44
    'InstallValidate' = 48; 'InstallInitialize' = 52; 'InstallFiles' = 58; 'CreateShortcuts' = 86
    'WriteRegistryValues' = 88; 'RegisterProduct' = 90; 'PublishProduct' = 91; 'InstallFinalize' = 93
}

function Set-Step([string]$text) { $ui.Step.Text = $text }
function Next-Joke {
    $pick = $S.lastJoke
    while ($pick -eq $S.lastJoke) { $pick = $JOKES[(Get-Random -Maximum $JOKES.Count)] }
    $S.lastJoke = $pick
    $ui.Joke.Text = $pick
    $fade = New-Object Windows.Media.Animation.DoubleAnimation -ArgumentList 0.0, 1.0, ([System.Windows.Duration]([TimeSpan]::FromMilliseconds(380)))
    $ui.Joke.BeginAnimation([Windows.UIElement]::OpacityProperty, $fade)
    $S.jokeAt = Get-Date
}
function Show-Buttons([string]$primary, [scriptblock]$onPrimary, [string]$secondary, [scriptblock]$onSecondary) {
    $ui.Primary.Content = $primary
    $ui.Primary.Tag = $onPrimary
    if ($secondary) {
        $ui.Secondary.Content = $secondary; $ui.Secondary.Tag = $onSecondary; $ui.Secondary.Visibility = 'Visible'
    } else { $ui.Secondary.Visibility = 'Collapsed' }
    $ui.Buttons.Visibility = 'Visible'
    $ui.CloseBtn.Visibility = 'Visible'
}
function Hide-Buttons { $ui.Buttons.Visibility = 'Collapsed'; $ui.CloseBtn.Visibility = 'Collapsed' }
$ui.Primary.Add_Click({ $a = $ui.Primary.Tag; if ($a) { & $a } })
$ui.Secondary.Add_Click({ $a = $ui.Secondary.Tag; if ($a) { & $a } })
$ui.CloseBtn.Add_Click({ if ($S.failKind -eq 'cancelled') { Open-App }; $win.Close() })

function Open-App {
    if ($Preview) { Log 'preview: would open the launcher'; return }
    if (Test-Path -LiteralPath $AppExe) {
        try { Start-Process -FilePath $AppExe -WorkingDirectory $installDir; Log "opened $AppExe" } catch { Log "open app: $($_.Exception.Message)" }
    }
}
function Open-Installer {
    try { Start-Process -FilePath $Installer; Log "opened interactive installer" } catch { Log "open installer: $($_.Exception.Message)" }
    $win.Close()
}
function Fail([string]$title, [string]$line) {
    $S.phase = 'failed'
    $ui.Title.Text = $title
    Set-Step $line
    $ui.Pct.Text = ''
    $ui.Fill.Background = New-Object Windows.Media.SolidColorBrush -ArgumentList ([Windows.Media.Color]::FromRgb(0xC8, 0x43, 0x2F))
    $appThere = Test-Path -LiteralPath $AppExe
    if ($appThere -and $S.failKind -eq 'cancelled') {
        Show-Buttons 'Try again' { Start-Install } 'Not now' { Open-App; $win.Close() }
    } else {
        Show-Buttons 'Try again' { Start-Install } 'Use the installer instead' { Open-Installer }
    }
}

# Our own leftovers that can still hold files in the install folder: the browser helper processes.
function Get-Holders {
    $dir = $installDir.TrimEnd('\') + '\'
    @(Get-Process -ErrorAction SilentlyContinue | Where-Object {
        try { $_.Path -and $_.Path.StartsWith($dir, [StringComparison]::OrdinalIgnoreCase) } catch { $false }
    })
}

function Start-Install {
    Hide-Buttons
    $ui.Title.Text = 'Updating Sour Client'
    $ui.Fill.Background = New-Object Windows.Media.LinearGradientBrush -ArgumentList ([Windows.Media.Color]::FromRgb(0x08, 0x78, 0x15)), ([Windows.Media.Color]::FromRgb(0x2F, 0xC2, 0x4A)), 0.0
    $S.failKind = $null
    Set-Step 'Waiting for Windows to say yes...'
    if (Test-Path -LiteralPath $msiLog) { Remove-Item -LiteralPath $msiLog -Force -ErrorAction SilentlyContinue }
    $S.logPos = 0L
    $S.logEnc = $null
    # No trailing backslash on INSTALLDIR: '\"' would escape the closing quote.
    $dir = $installDir.TrimEnd('\')
    # MSIFASTINSTALL=1 (without it an update could take ~10 min of disk + CPU even on an SSD): no System Restore
    # point before the install. Windows makes one for every per-machine MSI unless told not to, and it is the
    # single biggest cost of a small update; the update replaces our own files only.
    $msiArgs = '/i "' + $Msi + '" /qn /norestart MSIFASTINSTALL=1 INSTALLDIR="' + $dir + '" /l*v! "' + $msiLog + '"'
    if ($Preview) {
        $S.phase = 'installing'; $S.proc = $null; $S.previewAt = Get-Date; $S.target = 14.0
        Set-Step ('Installing ' + $ToVersion + '...')
        Log "preview: would run msiexec $msiArgs"
        return
    }
    if ($MsiSha256) {
        $got = ''
        try { $got = (Get-FileHash -LiteralPath $Msi -Algorithm SHA256).Hash } catch { }
        if ($got -ne $MsiSha256) {
            Log "REFUSING: $Msi is $got, not the verified $MsiSha256 - it changed after the launcher checked it"
            $S.failKind = 'changed'
            Fail 'Update stopped' 'The update file changed after it was checked, so it was not installed. Nothing changed.'
            return
        }
    }
    try {
        # Elevated: a per-machine install needs admin, and /qn has no UI to ask for it itself.
        $S.proc = Start-Process -FilePath 'msiexec.exe' -ArgumentList $msiArgs -Verb RunAs -PassThru
        $S.phase = 'installing'
        $S.target = 14.0
        Set-Step ('Installing ' + $ToVersion + '...')
        Log "msiexec started: $msiArgs"
    } catch {
        Log "elevation refused or failed: $($_.Exception.Message)"
        $S.failKind = 'cancelled'
        Fail 'Update paused' 'Windows asked for permission and did not get it. Nothing changed.'
    }
}

function Read-MsiProgress {
    if (-not (Test-Path -LiteralPath $msiLog)) { return }
    try {
        $fs = [IO.File]::Open($msiLog, 'Open', 'Read', 'ReadWrite')
        try {
            if ($fs.Length -le $S.logPos) { return }
            # msiexec writes its log as UTF-16 (with a BOM) on some systems and ANSI on others
            if (-not $S.logEnc) {
                $bom = New-Object byte[] 2
                [void]$fs.Read($bom, 0, 2)
                $S.logEnc = if ($bom[0] -eq 0xFF -and $bom[1] -eq 0xFE) { [Text.Encoding]::Unicode } else { [Text.Encoding]::Default }
            }
            $len = [int]($fs.Length - $S.logPos)
            $buf = New-Object byte[] $len
            $fs.Seek($S.logPos, 'Begin') | Out-Null
            $got = $fs.Read($buf, 0, $len)
            if ($S.logEnc -eq [Text.Encoding]::Unicode -and ($got % 2) -eq 1) { $got-- }
            $chunk = $S.logEnc.GetString($buf, 0, $got)
            $S.logPos += $got
            foreach ($m in [regex]::Matches($chunk, 'Action start \d+:\d+:\d+: (\w+)\.')) {
                $name = $m.Groups[1].Value
                if ($MARKS.ContainsKey($name) -and $MARKS[$name] -gt $S.target) { $S.target = [double]$MARKS[$name] }
            }
        } finally { $fs.Dispose() }
    } catch { }
}

function Update-Bar {
    # ease toward the target; creep a little past it so the bar never looks frozen between actions
    $S.pct += ($S.target - $S.pct) * 0.12
    if ($S.phase -eq 'installing' -and $S.pct -lt 94) { $S.target = [Math]::Min(94, $S.target + 0.015) }
    $w = $ui.Track.ActualWidth
    if ($w -gt 0) { $ui.Fill.Width = [Math]::Max(0, [Math]::Min($w, $w * $S.pct / 100)) }
    $ui.Pct.Text = ([int][Math]::Round($S.pct)).ToString() + '%'
}

# ---------------------------------------------------------------- the loop
$timer = New-Object Windows.Threading.DispatcherTimer
$timer.Interval = [TimeSpan]::FromMilliseconds(50)
$timer.Add_Tick({
    try {
        $S.tick++
        $t = $S.tick * 0.05
        $ui.MarkRot.Angle = [Math]::Sin($t * 2.2) * 6
        $ui.MarkMove.Y = -[Math]::Abs([Math]::Sin($t * 2.2)) * 4
        if (((Get-Date) - $S.jokeAt).TotalSeconds -gt 5.5 -and $S.phase -ne 'failed') { Next-Joke }

        switch ($S.phase) {
            'waitLauncher' {
                Set-Step 'Waiting for Sour Client to close...'
                $gone = -not (Get-Process -Id $LauncherPid -ErrorAction SilentlyContinue)
                if ($gone -or ((Get-Date) - $S.t0).TotalSeconds -gt 120) {
                    $S.phase = 'waitHelpers'; $S.helpersSince = Get-Date; $S.target = 9
                }
            }
            'waitHelpers' {
                if ($S.tick % 10 -ne 0) { break }   # walking every process is not free; twice a second
                $holders = Get-Holders
                $helpers = @($holders | Where-Object { $_.ProcessName -like 'jcef_helper*' })
                $others = @($holders | Where-Object { $_.ProcessName -notlike 'jcef_helper*' })
                $waited = ((Get-Date) - $S.helpersSince).TotalSeconds
                if ($helpers.Count -gt 0 -and $waited -gt 15) {
                    # the launcher's own browser helpers, orphaned; nothing of the user's lives in them
                    $helpers | ForEach-Object { try { Stop-Process -Id $_.Id -Force } catch { } }
                    Log "stopped $($helpers.Count) leftover jcef helper(s)"
                }
                if ($others.Count -gt 0) {
                    Set-Step ('Close ' + $others[0].ProcessName + ' to finish updating...')
                } elseif ($helpers.Count -eq 0 -or $waited -gt 16) {
                    $S.phase = 'settle'; $S.t0 = Get-Date; $S.target = 11
                    Set-Step 'Getting ready...'
                }
            }
            'settle' {
                # Windows releases file handles a moment after a process is gone
                if (((Get-Date) - $S.t0).TotalSeconds -gt 2) { $S.phase = 'starting'; Start-Install }
            }
            'installing' {
                if ($Preview) {
                    # walk the same marks a real install log hits, over about eight seconds
                    $e = ((Get-Date) - $S.previewAt).TotalSeconds
                    $S.target = [Math]::Max($S.target, [Math]::Min(93, 14 + $e * 10))
                    if ($e -gt 8.5) { $S.phase = 'done'; $S.target = 100; $S.doneAt = Get-Date; Set-Step 'Starting Sour Client...'; Open-App }
                    break
                }
                Read-MsiProgress
                if ($S.proc.HasExited) {
                    Read-MsiProgress
                    $code = $S.proc.ExitCode
                    Log "msiexec exit $code"
                    if ($code -eq 0 -or $code -eq 3010 -or $code -eq 1641) {
                        $S.phase = 'done'; $S.target = 100; $S.doneAt = Get-Date
                        Set-Step 'Starting Sour Client...'
                        Open-App
                    } elseif ($code -eq 1602) {
                        $S.failKind = 'cancelled'
                        Fail 'Update paused' 'The install was cancelled. Nothing changed.'
                    } elseif ($code -eq 1618) {
                        Fail 'Windows is busy' 'Another install is running. Let it finish, then try again.'
                    } else {
                        Fail 'The update did not install' ('Windows Installer stopped with code ' + $code + '. The details are in msi-install.log.')
                    }
                }
            }
            'done' {
                if (((Get-Date) - $S.doneAt).TotalSeconds -gt 1.4) { $timer.Stop(); $win.Close() }
            }
        }
        Update-Bar
    } catch {
        Log "tick: $($_.Exception.Message)"
        if ($S.phase -ne 'failed') { Fail 'Something went wrong' $_.Exception.Message }
    }
})

Next-Joke
$win.Add_Loaded({ $timer.Start() })
$win.Add_Closed({ $timer.Stop() })
try {
    [void]$win.ShowDialog()
} catch {
    Log "window: $($_.Exception.Message)"
    if ($S.phase -eq 'waitLauncher' -or $S.phase -eq 'waitHelpers' -or $S.phase -eq 'settle') {
        Start-Fallback 'the window died before installing'
    }
}
Log 'updater end'
