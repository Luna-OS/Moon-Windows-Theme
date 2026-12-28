# Installs Moon Shell for real, takes screenshots and removes it again. ONLY for a throwaway machine (the CI runner): it replaces
# the taskbar and changes the wallpaper, colours and sounds.
#   try-install.ps1 <folder with MoonShell.exe> <folder for the pictures>
param([Parameter(Mandatory)][string]$Bin, [Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'only on CI: this changes the system it runs on' }
New-Item -ItemType Directory -Force $Out | Out-Null
$exe = (Resolve-Path (Join-Path $Bin 'MoonShell.exe')).Path
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type 'using System; using System.Runtime.InteropServices; public static class Keys { [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra); [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string cls, string title); [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l); }'
function Press([byte]$Vk) { [Keys]::keybd_event($Vk, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60; [Keys]::keybd_event($Vk, 0, 2, [UIntPtr]::Zero) }
function Shot([string]$Name) {
    $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
    $bmp.Save((Join-Path $Out "$Name.png")); $g.Dispose(); $bmp.Dispose()
    Write-Host "shot: $Name ($($b.Width)x$($b.Height))"
}
function Invoke-MoonShell([string[]]$A) {
    # not -Wait: it also waits for the programs the installer leaves running, the taskbar among them
    $p = Start-Process $exe $A -PassThru -RedirectStandardOutput "$Out\cli.txt" -RedirectStandardError "$Out\cli-err.txt"
    $null = $p.Handle # without it Windows PowerShell forgets the exit code
    if (-not $p.WaitForExit(300000)) { Write-Host 'still running after 5 minutes'; Shot 'stuck'; $p.Kill(); return 99 }
    Get-Content "$Out\cli.txt", "$Out\cli-err.txt" -ErrorAction SilentlyContinue | Write-Host
    $p.ExitCode
}
$wallpaper = { (Get-ItemProperty 'HKCU:\Control Panel\Desktop').WallPaper }
$bad = @()
$before = & $wallpaper
try { Set-DisplayResolution -Width 1920 -Height 1080 -Force } catch { Write-Host "resolution: $_" }
$env:WINRUST_STYLE = $null

$w = Start-Process $exe -PassThru
Start-Sleep 5; Shot '1-installer'
(New-Object -ComObject Shell.Application).MinimizeAll() # the runner's own console
Stop-Process $w -Force

$code = Invoke-MoonShell 'install', 'topbar', 'moon-look', 'moon-explorer', 'moon-snip', 'rust-search', 'rust-settings', '--yes'
if ($code) { $bad += "install ended with $code" }
Get-Content "$env:ProgramData\plugin-launcher\install.log" -ErrorAction SilentlyContinue | Write-Host
Start-Sleep 8; Shot '2-desktop'
foreach ($n in 'topbar', 'reshell') { if (-not (Get-Process $n -ErrorAction SilentlyContinue)) { $bad += "$n is not running" } }
if (-not (Test-Path "$env:LOCALAPPDATA\moon-explorer\current\moon-explorer.exe")) { $bad += 'Moon Explorer is not installed' }
if (-not (Test-Path "$env:LOCALAPPDATA\Moon Snip\moon-snip.exe")) { $bad += 'Moon Snip is not installed' }
if ((& $wallpaper) -notlike '*moon-night.jpg') { $bad += "wallpaper: $(& $wallpaper)" }
# the bar leaves simulated Win presses to Windows, so ask it the way its keyboard hook does (WIN_START = WM_APP + 10)
function Post([string]$Class, [uint32]$Msg, [int]$W) {
    $h = [Keys]::FindWindow($Class, [NullString]::Value)
    if ($h -eq [IntPtr]::Zero) { $script:bad += "no $Class window" } else { [void][Keys]::PostMessage($h, $Msg, [IntPtr]$W, [IntPtr]::Zero) }
}
Post 'topbar' 0x800A 0; Start-Sleep 3; Shot '3-start'; Post 'topbar' 0x800A 0; Start-Sleep 1
Press 0x5B; Start-Sleep 3; Shot '3-windows-start'; Press 0x1B; Start-Sleep 1
Start-Process "$env:ProgramFiles\rust-settings\rust-settings.exe"; Start-Sleep 5; Shot '4-settings'
Get-Process rust-settings -ErrorAction SilentlyContinue | Stop-Process -Force
Post 'rs_launcher' 0x0312 1; Start-Sleep 3; Shot '4-search'; Press 0x1B; Start-Sleep 1
Start-Process notepad; Start-Sleep 3; Shot '5-app'

$code = Invoke-MoonShell 'rollback', '--yes'
if ($code) { $bad += "rollback ended with $code" }
Start-Sleep 5; Shot '6-removed'
if (Get-Process topbar -ErrorAction SilentlyContinue) { $bad += 'topbar still runs after the removal' }
if ((& $wallpaper) -ne $before) { $bad += "wallpaper not restored: '$(& $wallpaper)' instead of '$before'" }
if ($bad) { $bad | ForEach-Object { Write-Host "FAILED: $_" }; exit 1 }
Write-Host 'install, look and removal: OK'
