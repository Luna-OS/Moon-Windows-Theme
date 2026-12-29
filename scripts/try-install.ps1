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
# a task that still counts as running ignores the start: wait until it noticed the end of its program
function Restart-Bar([string]$Side) {
    [System.IO.File]::WriteAllText("$env:ProgramData\MoonShell\side.txt", $Side)
    for ($i = 0; $i -lt 20 -and (Get-ScheduledTask topbar).State -eq 'Running'; $i++) { Start-Sleep -Milliseconds 500 }
    Start-ScheduledTask topbar; Start-Sleep 8
    if (-not (Get-Process topbar -ErrorAction SilentlyContinue)) { $script:bad += "the bar did not start again ($Side)" }
}
# the visible windows under a point, front first: class and program
Add-Type 'using System; using System.Text; using System.Runtime.InteropServices; public static class Under { [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; } [DllImport("user32.dll")] static extern IntPtr GetTopWindow(IntPtr h); [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h, uint c); [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h); [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r); [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n); [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p); [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n); public static string At(int x, int y) { var o = new StringBuilder(); for (IntPtr h = GetTopWindow(IntPtr.Zero); h != IntPtr.Zero; h = GetWindow(h, 2)) { R r; if (!IsWindowVisible(h) || !GetWindowRect(h, out r) || x < r.l || x >= r.r || y < r.t || y >= r.b) continue; int cloaked; DwmGetWindowAttribute(h, 14, out cloaked, 4); if (cloaked != 0) continue; var c = new StringBuilder(200); GetClassNameW(h, c, 200); uint p; GetWindowThreadProcessId(h, out p); string n = "?"; try { n = System.Diagnostics.Process.GetProcessById((int)p).ProcessName; } catch { } o.AppendLine(n + " " + c + " " + r.l + "," + r.t + "-" + r.r + "," + r.b); } return o.ToString(); } }'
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

# what the first Moon Shell left behind: its bar was 85 % opaque
New-Item -ItemType Directory -Force "$env:ProgramData\MoonShell" | Out-Null
[System.IO.File]::WriteAllText("$env:ProgramData\MoonShell\bar-opacity.txt", '85')

$code = Invoke-MoonShell 'install', 'topbar', 'moon-look', 'moon-explorer', 'moon-snip', 'lu-wallpaper', 'rust-search', 'rust-settings', '--yes'
if ($code) { $bad += "install ended with $code" }
Get-Content "$env:ProgramData\plugin-launcher\install.log" -ErrorAction SilentlyContinue | Write-Host
Start-Sleep 8; Shot '2-desktop'
foreach ($n in 'topbar', 'reshell') { if (-not (Get-Process $n -ErrorAction SilentlyContinue)) { $bad += "$n is not running" } }
if (-not (Test-Path "$env:LOCALAPPDATA\moon-explorer\current\moon-explorer.exe")) { $bad += 'Moon Explorer is not installed' }
if (-not (Test-Path "$env:LOCALAPPDATA\Moon Snip\moon-snip.exe")) { $bad += 'Moon Snip is not installed' }
if (-not (Test-Path "$env:LOCALAPPDATA\Programs\Lu Wallpaper\lu-wallpaper.exe")) { $bad += 'Lu Wallpaper is not installed' }
$verb = (Get-Item 'HKCU:\Software\Classes\Folder\shell\open\command' -ErrorAction SilentlyContinue)
if (-not $verb -or $verb.GetValue('') -notlike '*moon-explorer.exe*') { $bad += 'folders do not open in Moon Explorer' }
if (Test-Path "$env:ProgramFiles\rust-explorer") { $bad += 'the old file manager was installed' }
if ((& $wallpaper) -notlike '*moon-night.jpg') { $bad += "wallpaper: $(& $wallpaper)" }
$opacity = (Get-Content "$env:ProgramData\MoonShell\bar-opacity.txt" -Raw).Trim()
if ($opacity -ne '0') { $bad += "the bar is still $opacity % opaque" }
if ((Get-ItemProperty 'HKCU:\Control Panel\Keyboard').PrintScreenKeyForSnippingEnabled -ne 0) { $bad += 'PrtSc still opens the Snipping Tool' }
if (Get-AppxPackage Microsoft.ScreenSketch) { $bad += 'the Snipping Tool is still there' }
# a new picture in Moon Snip's history: no card comes up on the bar
$history = "$env:APPDATA\de.moonsnip.app\history"
New-Item -ItemType Directory -Force $history | Out-Null
Start-Sleep 11
Copy-Item "$Out\2-desktop.png" "$history\$(Get-Date -Format 'yyyyMMdd-HHmmss')-000.png"
Start-Sleep 3; Shot '2-moon-snip-no-card'
# the bar at the top beside another program's strip of the same height, as a bar that was killed leaves one: a maximized window
# starts right under ours
Add-Type 'using System; using System.Runtime.InteropServices; public static class Strip { [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; } [StructLayout(LayoutKind.Sequential)] public struct D { public int size; public IntPtr h; public uint msg, edge; public R rc; public IntPtr p; } [DllImport("shell32.dll")] public static extern IntPtr SHAppBarMessage(uint m, ref D d); [DllImport("user32.dll")] public static extern bool SystemParametersInfo(uint a, uint b, ref R r, uint f); public static void Take(IntPtr h, int w, int high) { var d = new D(); d.size = Marshal.SizeOf(d); d.h = h; d.msg = 0x8123; SHAppBarMessage(0, ref d); d.edge = 1; d.rc.r = w; d.rc.b = high; SHAppBarMessage(2, ref d); SHAppBarMessage(3, ref d); } public static void Leave(IntPtr h) { var d = new D(); d.size = Marshal.SizeOf(d); d.h = h; SHAppBarMessage(1, ref d); } public static int Top() { var r = new R(); SystemParametersInfo(48, 0, ref r, 0); return r.t; } }'
Get-Process topbar | Stop-Process -Force
$form = New-Object System.Windows.Forms.Form
[Strip]::Take($form.Handle, [System.Windows.Forms.Screen]::PrimaryScreen.Bounds.Width, 48)
Restart-Bar 'top'
$top = [Strip]::Top()
$n = Start-Process notepad -WindowStyle Maximized -PassThru; Start-Sleep 3; Shot '2-top-maximized'
Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
Write-Host "work area starts at $top"
if ($top -ne 48) { $bad += "the work area starts at $top, not under the bar" }
[Strip]::Leave($form.Handle); $form.Dispose()
Get-Process topbar | Stop-Process -Force
Restart-Bar 'bottom'
# Moon Snap: a window dragged to the top gets the panel (and not Windows' own bar), and dropped on a picture it goes to its place
if ((Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced').EnableSnapBar -ne 0) { $bad += "Windows' snap bar is still on" }
Add-Type 'using System; using System.Runtime.InteropServices; public static class Drag { [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; } [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y); [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e); [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int hh, bool p); [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h); [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int a, out R r, int n); public static R Frame(IntPtr h) { R r; DwmGetWindowAttribute(h, 9, out r, 16); return r; } }'
$dragged = Start-Process powershell -PassThru -ArgumentList '-NoProfile', '-Command', 'Add-Type -AssemblyName System.Windows.Forms; $f = New-Object Windows.Forms.Form; $f.Text = ''Moon Snap''; [void]$f.ShowDialog()'
for ($i = 0; $i -lt 40; $i++) { Start-Sleep -Milliseconds 500; $h = [Keys]::FindWindow([NullString]::Value, 'Moon Snap'); if ($h -ne [IntPtr]::Zero) { break } }
[void][Drag]::MoveWindow($h, 600, 400, 700, 400, $true); [void][Drag]::SetForegroundWindow($h); Start-Sleep 1
[void][Drag]::SetCursorPos(900, 415); Start-Sleep -Milliseconds 300
[Drag]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)
for ($y = 405; $y -ge 15; $y -= 15) { [void][Drag]::SetCursorPos(900, $y); Start-Sleep -Milliseconds 25 }
Start-Sleep -Milliseconds 800; Shot '2-moon-snap'
$at = [Under]::At(900, 5) + [Under]::At(900, 60); Write-Host "under the pointer:`n$at"
if ($at -notmatch 'moonshell_snap_panel') { $bad += 'Moon Snap did not open' }
if ($at -match 'XamlExplorerHostIslandWindow') { $bad += "Windows' snap bar shows beside Moon Snap" }
# the panel is centred on the pointer: this is the right half in its fourth picture, below
[void][Drag]::SetCursorPos(920, 90); Start-Sleep -Milliseconds 600; Shot '2-moon-snap-place'
[Drag]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep 2; Shot '2-moon-snap-dropped'
$r = [Drag]::Frame($h); Write-Host "dropped at $($r.l),$($r.t) - $($r.r),$($r.b)"
$b = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
if ([Math]::Abs($r.l - $b.Width / 2) -gt 2 -or [Math]::Abs($r.t - $b.Height / 2) -gt 2 -or [Math]::Abs($r.r - $b.Width) -gt 2) { $bad += "Moon Snap dropped the window at $($r.l),$($r.t) - $($r.r),$($r.b)" }
# what Windows itself does without our bar, with its docking on and off: for the log only
Get-Process topbar | Stop-Process -Force
Add-Type 'using System; using System.Runtime.InteropServices; public static class Dock { [DllImport("user32.dll")] static extern bool SystemParametersInfoW(uint a, uint u, IntPtr p, uint f); [DllImport("user32.dll", EntryPoint = "SystemParametersInfoW")] static extern bool Read(uint a, uint u, out int p, uint f); public static int Get() { int v; Read(0x90, 0, out v, 0); return v; } public static void Set(bool on) { SystemParametersInfoW(0x91, on ? 1u : 0u, (IntPtr)(on ? 1 : 0), 0); } }'
Write-Host "docking while Moon Snap ran: $([Dock]::Get())"
foreach ($on in $true, $false) {
    [Dock]::Set($on)
    [void][Drag]::MoveWindow($h, 600, 400, 700, 400, $true); [void][Drag]::SetForegroundWindow($h); Start-Sleep 1
    [void][Drag]::SetCursorPos(900, 415); Start-Sleep -Milliseconds 300
    [Drag]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)
    for ($y = 405; $y -ge 0; $y -= 15) { [void][Drag]::SetCursorPos(900, $y); Start-Sleep -Milliseconds 25 }
    Start-Sleep -Milliseconds 800; Shot "0-windows-docking-$on"
    Write-Host "docking $([Dock]::Get()):`n$([Under]::At(900, 5))"
    [void][Drag]::SetCursorPos(900, 415); Start-Sleep -Milliseconds 300
    [Drag]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep 1
}
Restart-Bar 'bottom'
Stop-Process $dragged -Force -ErrorAction SilentlyContinue
# a message to one of our windows
function Post([string]$Class, [uint32]$Msg, [int]$W) {
    $h = [Keys]::FindWindow($Class, [NullString]::Value)
    if ($h -eq [IntPtr]::Zero) { $script:bad += "no $Class window" } else { [void][Keys]::PostMessage($h, $Msg, [IntPtr]$W, [IntPtr]::Zero) }
}
# a real click on the crescent (the first lilac thing on the bar): only that lets the bar take the focus, or Start closes again
Add-Type 'using System; using System.Runtime.InteropServices; public static class Mouse { [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y); [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e); }'
function Find-Start {
    $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $bmp = New-Object System.Drawing.Bitmap $b.Width, 1
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    try {
        foreach ($up in 24, 28, 20, 32) {
            $g.CopyFromScreen(0, $b.Height - $up, 0, 0, $bmp.Size)
            for ($x = 60; $x -lt $b.Width; $x++) { $c = $bmp.GetPixel($x, 0); if ($c.B -gt 200 -and $c.R -lt 0.7 * $c.B) { return $x + 6 } }
        }
    } finally { $g.Dispose(); $bmp.Dispose() }
}
function Click([int]$X) {
    [void][Mouse]::SetCursorPos($X, [System.Windows.Forms.Screen]::PrimaryScreen.Bounds.Height - 24); Start-Sleep -Milliseconds 300
    [Mouse]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 80; [Mouse]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
}
$start = Find-Start
if ($start) { Click $start; Start-Sleep 3; Shot '3-start'; Press 0x1B; Start-Sleep 1 } else { $bad += 'no Start button found' }
# the bar leaves simulated Win presses to Windows: this is Windows' own Start
Press 0x5B; Start-Sleep 3; Shot '3-windows-start'; Press 0x1B; Start-Sleep 1
Start-Process "$env:ProgramFiles\rust-settings\rust-settings.exe"; Start-Sleep 5; Shot '4-settings'
Get-Process rust-settings -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Process "$env:ProgramFiles\rust-settings\rust-settings.exe" wallpaper; Start-Sleep 12; Shot '4-settings-wallpaper'
Get-Process rust-settings -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Process "$env:ProgramFiles\rust-settings\rust-settings.exe" about; Start-Sleep 5; Shot '4-settings-about'
Get-Process rust-settings -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Process 'C:\Windows\Web'; Start-Sleep 10; Shot '4-folder'
if (-not (Get-Process moon-explorer -ErrorAction SilentlyContinue)) { $bad += 'a folder did not open in Moon Explorer' }
Get-Process moon-explorer -ErrorAction SilentlyContinue | Stop-Process -Force
Post 'rs_launcher' 0x0312 1; Start-Sleep 3; Shot '4-search'; Press 0x1B; Start-Sleep 1
Start-Process notepad; Start-Sleep 3; Shot '5-app'

$code = Invoke-MoonShell 'rollback', '--yes'
if ($code) { $bad += "rollback ended with $code" }
Start-Sleep 5; Shot '6-removed'
if (Get-Process topbar -ErrorAction SilentlyContinue) { $bad += 'topbar still runs after the removal' }
$verb = (Get-Item 'HKCU:\Software\Classes\Folder\shell\open\command' -ErrorAction SilentlyContinue)
if ($verb -and $verb.GetValue('') -like '*moon-explorer*') { $bad += 'folders still point to Moon Explorer after the removal' }
if ((& $wallpaper) -ne $before) { $bad += "wallpaper not restored: '$(& $wallpaper)' instead of '$before'" }
if ($bad) { $bad | ForEach-Object { Write-Host "FAILED: $_" }; exit 1 }
Write-Host 'install, look and removal: OK'
