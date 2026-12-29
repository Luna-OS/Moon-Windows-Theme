<#
.SYNOPSIS
    Entfernt das Moon-Theme und stellt die vorherigen Windows-Einstellungen wieder her.

.DESCRIPTION
    Liest das von install.ps1 angelegte Backup, wendet das vorher aktive Theme an,
    setzt alle geaenderten Registry-Werte zurueck und loescht die Moon-Dateien.
    Die Moon-Styles in Windhawk werden geleert und diese Mods ausgeschaltet; Windhawk selbst bleibt.
    Laeuft auch in Moon-Theme-Remover.exe (tools/moon-theme-remover).
#>
[CmdletBinding()]
param(
    # Moon-Dateien in %LOCALAPPDATA% behalten.
    [switch]$KeepFiles,

    # Explorer am Ende nicht neu starten.
    [switch]$NoExplorerRestart
)

$ErrorActionPreference = 'Stop'

$ThemeDir = Join-Path $env:LOCALAPPDATA 'Microsoft\Windows\Themes\Moon'
$Backup   = Join-Path $ThemeDir 'backup.json'
$LockDir  = Join-Path $env:ProgramData 'MoonTheme'
$LockKey  = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\PersonalizationCSP'
$ShellIconsKey = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Shell Icons'
$FolderBagKey  = 'HKCU:\Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\Bags\AllFolders\Shell'

function Write-Step([string]$Text) { Write-Host "  > $Text" -ForegroundColor Magenta }

function Test-Admin {
    $id = [Security.Principal.WindowsIdentity]::GetCurrent()
    (New-Object Security.Principal.WindowsPrincipal $id).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Invoke-ThemeFile([string]$Path) {
    Start-Process -FilePath $Path
    $deadline = (Get-Date).AddSeconds(20)
    do {
        Start-Sleep -Milliseconds 500
        $settings = Get-Process -Name SystemSettings -ErrorAction SilentlyContinue
    } until ($settings -or (Get-Date) -gt $deadline)
    Start-Sleep -Seconds 3
    if ($settings) { $settings | Stop-Process -Force -ErrorAction SilentlyContinue }
}

Write-Host ''
Write-Host '  Moon Theme entfernen' -ForegroundColor White
Write-Host '  ====================' -ForegroundColor DarkMagenta
Write-Host ''

$entries = @()
if (Test-Path $Backup) {
    # Erst zuweisen, dann in ein Array packen: Windows PowerShell 5.1 gibt
    # JSON-Arrays bei ConvertFrom-Json sonst als ein einzelnes Objekt aus.
    $json = Get-Content -Path $Backup -Raw | ConvertFrom-Json
    $entries = @($json)
} else {
    Write-Warning 'Kein Backup gefunden. Es wird das Windows-Standardtheme (dunkel) angewendet.'
}

# 1) Vorheriges Theme anwenden
$previous = $entries | Where-Object { $_.Name -eq 'CurrentTheme' -and $_.Exists } | Select-Object -First 1
$themeToApply = $null
if ($previous -and $previous.Value -and ($previous.Value -notlike "$ThemeDir*")) {
    $expanded = [Environment]::ExpandEnvironmentVariables($previous.Value)
    if (Test-Path $expanded) { $themeToApply = $expanded }
}
if (-not $themeToApply) {
    $themeToApply = Join-Path $env:SystemRoot 'Resources\Themes\dark.theme'
}
Write-Step "Wende vorheriges Theme an: $themeToApply"
Invoke-ThemeFile $themeToApply

# 2) Registry-Werte zuruecksetzen
Write-Step 'Stelle gesicherte Einstellungen wieder her ...'
foreach ($e in $entries) {
    if ($e.Name -eq 'CurrentTheme') { continue }
    try {
        if ($e.Exists) {
            $value = $e.Value
            if ($e.Type -eq 'Binary') { $value = [Convert]::FromBase64String($value) }
            if (-not (Test-Path $e.Path)) { New-Item -Path $e.Path -Force | Out-Null }
            New-ItemProperty -Path $e.Path -Name $e.Name -Value $value -PropertyType $e.Type -Force | Out-Null
        } else {
            Remove-ItemProperty -Path $e.Path -Name $e.Name -ErrorAction SilentlyContinue
        }
    } catch {
        Write-Warning "Konnte $($e.Path)\$($e.Name) nicht zuruecksetzen: $($_.Exception.Message)"
    }
}

# 3) Sperrbildschirm und Ordnersymbole (liegen beide in %ProgramData%\MoonTheme)
$iconsRemoved = $false
if (Test-Path $LockDir) {
    if (Test-Admin) {
        if (Test-Path (Join-Path $LockDir 'lockscreen.jpg')) {
            Write-Step 'Entferne Moon-Sperrbildschirm ...'
            foreach ($name in 'LockScreenImagePath', 'LockScreenImageUrl', 'LockScreenImageStatus') {
                Remove-ItemProperty -Path $LockKey -Name $name -ErrorAction SilentlyContinue
            }
        }
        foreach ($name in '3', '4') {
            $value = $null
            try { $value = (Get-ItemProperty -Path $ShellIconsKey -Name $name -ErrorAction Stop).$name } catch { }
            if ($value -and $value -like "$LockDir*") {
                Remove-ItemProperty -Path $ShellIconsKey -Name $name -ErrorAction SilentlyContinue
                $iconsRemoved = $true
            }
        }
        # Ordnervorschau wieder einschalten (falls Moon sie abgeschaltet hat)
        $logo = $null
        try { $logo = (Get-ItemProperty -Path $FolderBagKey -Name 'Logo' -ErrorAction Stop).Logo } catch { }
        if ($logo -and $logo -like "$LockDir*") {
            Remove-ItemProperty -Path $FolderBagKey -Name 'Logo' -ErrorAction SilentlyContinue
            $iconsRemoved = $true
        }
        if ($iconsRemoved) { Write-Step 'Moon-Ordnersymbole entfernt.' }
        Remove-Item -Path $LockDir -Recurse -Force -ErrorAction SilentlyContinue
    } else {
        Write-Warning 'Sperrbildschirm bzw. Ordnersymbole von Moon sind gesetzt. Zum Entfernen uninstall.ps1 als Administrator ausfuehren.'
    }
}

# 3b) Moon-Sounds entfernen und vorheriges Soundschema wiederherstellen
$SoundBackup = Join-Path $ThemeDir 'sounds-backup.json'
$hkcu = [Microsoft.Win32.Registry]::CurrentUser
$schemes = $hkcu.OpenSubKey('AppEvents\Schemes', $true)
if ($schemes -and ($schemes.GetValue('') -eq '.Moon' -or (Test-Path $SoundBackup))) {
    Write-Step 'Stelle vorherige Windows-Sounds wieder her ...'
    $saved = $null
    if (Test-Path $SoundBackup) { $saved = Get-Content -Path $SoundBackup -Raw | ConvertFrom-Json }
    $apps = $hkcu.OpenSubKey('AppEvents\Schemes\Apps')
    foreach ($app in $apps.GetSubKeyNames()) {
        $appKey = $apps.OpenSubKey($app)
        foreach ($ev in $appKey.GetSubKeyNames()) {
            $evKey = $hkcu.OpenSubKey("AppEvents\Schemes\Apps\$app\$ev", $true)
            if (-not $evKey) { continue }
            if ($evKey.GetSubKeyNames() -contains '.Moon') {
                $name = "$app\$ev"
                $restore = $null
                $hasSaved = $false
                if ($saved -and $saved.Events.PSObject.Properties.Name -contains $name) {
                    $restore = $saved.Events.$name; $hasSaved = $true
                }
                if (-not $hasSaved) {
                    # kein Backup: Windows-Standardklang verwenden
                    $def = $evKey.OpenSubKey('.Default')
                    if ($def) { $restore = $def.GetValue(''); $def.Close() }
                }
                $cur = $evKey.CreateSubKey('.Current')
                if ($null -ne $restore) { $cur.SetValue('', $restore, [Microsoft.Win32.RegistryValueKind]::ExpandString) } else { $cur.SetValue('', '') }
                $cur.Close()
                $evKey.DeleteSubKeyTree('.Moon', $false)
            }
            $evKey.Close()
        }
        $appKey.Close()
    }
    $apps.Close()
    $prevScheme = if ($saved -and $saved.Scheme -and $saved.Scheme -ne '.Moon') { $saved.Scheme } else { '.Default' }
    $schemes.SetValue('', $prevScheme)
    try { $hkcu.DeleteSubKeyTree('AppEvents\Schemes\Names\.Moon', $false) } catch { }
}
if ($schemes) { $schemes.Close() }

# 3c) Moon-Styles in Windhawk: Einstellungen leeren und die Mods ausschalten (Windhawk selbst bleibt)
$MoonMods = @{
    'windows-11-start-menu-styler'          = 'controlStyles', 'styleConstants', 'theme', 'themeResourceVariables'
    'windows-11-taskbar-styler'             = 'controlStyles', 'styleConstants', 'theme', 'themeResourceVariables'
    'windows-11-notification-center-styler' = 'controlStyles', 'styleConstants', 'theme', 'themeResourceVariables'
    'windows-11-file-explorer-styler'       = 'controlStyles', 'styleConstants', 'theme', 'themeResourceVariables', 'backgroundTranslucentEffect'
    'windows-11-settings-styler'            = 'controlStyles', 'styleConstants', 'theme', 'themeResourceVariables'
    'translucent-windows'                   = 'RenderingMod', 'BackgroundEffects', 'FlyoutsEffects', 'RuledPrograms'
}

# Moon-Farben und -Adressen: nur Mods, in denen sie stehen, gehoeren zu Moon
function Test-MoonStyle([string[]]$Values) {
    [bool]($Values | Where-Object { $_ -match '130F28|1A1535|8E7CFF|B8ABFF|EEEAFF|Moon-Windows-Theme' } | Select-Object -First 1)
}

# Der Schluessel mit den Mods, schreibbar, oder $null (Windhawk fehlt oder ist die portable Version)
function Open-WindhawkMods {
    foreach ($dir in $env:ProgramFiles, ${env:ProgramFiles(x86)}) {
        if (-not $dir) { continue }
        $ini = Join-Path $dir 'Windhawk\windhawk.ini'
        if (-not (Test-Path $ini)) { continue }
        foreach ($line in Get-Content -Path $ini) {
            if ($line -match '^\s*RegistryKey\s*=\s*([^\\]+)\\(.+?)\s*$') {
                $sub = $Matches[2] + '\Engine\Mods'
                $root = if ($Matches[1] -in 'HKCU', 'HKEY_CURRENT_USER') { [Microsoft.Win32.Registry]::CurrentUser } else { [Microsoft.Win32.Registry]::LocalMachine }
                return $root.OpenSubKey($sub, $true)
            }
        }
    }
    [Microsoft.Win32.Registry]::LocalMachine.OpenSubKey('SOFTWARE\Windhawk\Engine\Mods', $true)
}

function Clear-MoonMods($Mods) {
    foreach ($id in $MoonMods.Keys) {
        $mod = $Mods.OpenSubKey($id, $true)
        if (-not $mod) { continue }
        $settings = $mod.OpenSubKey('Settings', $true)
        if ($settings) {
            $names = @($settings.GetValueNames())
            if (Test-MoonStyle ($names | ForEach-Object { [string]$settings.GetValue($_) })) {
                foreach ($name in $names) {
                    if ($MoonMods[$id] -contains ($name -split '[.\[]', 2)[0]) { $settings.DeleteValue($name, $false) }
                }
                $mod.SetValue('Disabled', 1, [Microsoft.Win32.RegistryValueKind]::DWord)
                # Signal an die Windhawk-Engine: Einstellungen haben sich geaendert
                $now = [int]([DateTimeOffset]::UtcNow.ToUnixTimeSeconds() -band 0x7fffffff)
                $mod.SetValue('SettingsChangeTime', $now, [Microsoft.Win32.RegistryValueKind]::DWord)
                Write-Step "Windhawk: Moon-Style aus '$id' entfernt, Mod ausgeschaltet"
            }
            $settings.Close()
        }
        $mod.Close()
    }
}
try {
    $mods = Open-WindhawkMods
    if ($mods) { Clear-MoonMods $mods; $mods.Close() }
} catch { Write-Warning "Windhawk: $($_.Exception.Message)" }

# 3d) Ohne Backup: "Immer Symbole statt Miniaturansichten" hatte Moon gesetzt
if ($iconsRemoved -and -not ($entries | Where-Object { $_.Name -eq 'IconsOnly' })) {
    Remove-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced' -Name 'IconsOnly' -ErrorAction SilentlyContinue
}

# 4) Dateien loeschen
if (-not $KeepFiles) {
    Write-Step 'Loesche Moon-Dateien ...'
    Remove-Item -Path $ThemeDir -Recurse -Force -ErrorAction SilentlyContinue
}

# 5) Shell neu starten
if (-not $NoExplorerRestart) {
    Write-Step 'Starte Explorer neu ...'
    Stop-Process -Name StartMenuExperienceHost -Force -ErrorAction SilentlyContinue
    Stop-Process -Name explorer -Force -ErrorAction SilentlyContinue
    Start-Sleep -Seconds 2
    if ($iconsRemoved) {
        Remove-Item -Path (Join-Path $env:LOCALAPPDATA 'Microsoft\Windows\Explorer\iconcache_*.db') -Force -ErrorAction SilentlyContinue
        Remove-Item -Path (Join-Path $env:LOCALAPPDATA 'IconCache.db') -Force -ErrorAction SilentlyContinue
        Remove-Item -Path (Join-Path $env:LOCALAPPDATA 'Microsoft\Windows\Explorer\thumbcache_*.db') -Force -ErrorAction SilentlyContinue
    }
    if (-not (Get-Process -Name explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }
}

Write-Host ''
Write-Host '  Moon wurde entfernt.' -ForegroundColor Green
Write-Host '  Windhawk selbst ist noch installiert. Brauchst du es nicht mehr: Einstellungen > Apps.' -ForegroundColor DarkGray
Write-Host ''
