//! The Moon look of Windows itself: wallpaper, dark mode, accent colour, folder icons and sounds.
//! Every value is saved with its type before it is changed (`Saved`), because this one also changes default and binary values,
//! which the change journal does not store.
use crate::*;
use windows_sys::Win32::System::Registry::{REG_BINARY, REG_DWORD, REG_EXPAND_SZ, REG_SZ};

const LK_STATE: &str = r"HKLM\SOFTWARE\plugin-launcher\moon-look";
const WALLPAPERS: [(&str, &[u8]); 3] = [
    ("moon-night.jpg", include_bytes!("../../theme/Wallpapers/moon-night.jpg")),
    ("moon-crescent.jpg", include_bytes!("../../theme/Wallpapers/moon-crescent.jpg")),
    ("moon-horizon.jpg", include_bytes!("../../theme/Wallpapers/moon-horizon.jpg")),
];
const FOLDERS: [(&str, &[u8]); 2] = [
    ("moon-folder.ico", include_bytes!("../../theme/Icons/moon-folder.ico")),
    ("moon-folder-open.ico", include_bytes!("../../theme/Icons/moon-folder-open.ico")),
];
macro_rules! wavs {
    ($($n:literal),*) => { [$((concat!("moon-", $n, ".wav"), include_bytes!(concat!("../../theme/Sounds/moon-", $n, ".wav")) as &[u8])),*] };
}
const SOUNDS: [(&str, &[u8]); 16] = wavs!["default", "notification", "info", "warning", "error", "question", "device-connect", "device-disconnect",
    "device-fail", "uac", "reminder", "message", "battery-low", "battery-critical", "logon", "logoff"];
const RECYCLE: (&str, &[u8]) = ("moon-recycle.wav", include_bytes!("../../theme/Sounds/moon-recycle.wav"));
/// Windows' sound events and the Moon sound each one plays (HKCU\AppEvents\Schemes\Apps\<event>\.Current).
const EVENTS: [(&str, &str); 21] = [
    (r".Default\.Default", "default"), (r".Default\Notification.Default", "notification"), (r".Default\SystemNotification", "notification"),
    (r".Default\SystemAsterisk", "info"), (r".Default\SystemExclamation", "warning"), (r".Default\SystemHand", "error"),
    (r".Default\SystemQuestion", "question"), (r".Default\DeviceConnect", "device-connect"), (r".Default\DeviceDisconnect", "device-disconnect"),
    (r".Default\DeviceFail", "device-fail"), (r".Default\WindowsUAC", "uac"), (r".Default\Notification.Reminder", "reminder"),
    (r".Default\Notification.IM", "message"), (r".Default\Notification.Mail", "message"), (r".Default\Notification.SMS", "message"),
    (r".Default\MailBeep", "message"), (r".Default\LowBatteryAlarm", "battery-low"), (r".Default\CriticalBatteryAlarm", "battery-critical"),
    (r".Default\WindowsLogon", "logon"), (r".Default\WindowsLogoff", "logoff"), (r"Explorer\EmptyRecycleBin", "recycle"),
];
/// Windows' accent palette, lightest first, then the complement: the theme's own (README).
const PALETTE: [u32; 8] = [0xE2DCFF, 0xC9BFFF, 0xAC9EFF, 0x8E7CFF, 0x6A57E0, 0x4B3AB3, 0x2F2380, 0xFF8FB1];

/// 0xRRGGBB as Windows stores accent colours: 0xFFBBGGRR.
const fn abgr(c: u32) -> u32 {
    0xFF00_0000 | (c & 0xFF) << 16 | (c & 0xFF00) | c >> 16
}

pub(crate) fn lk_dir() -> PathBuf {
    program_files().join("moon-look")
}

fn files() -> impl Iterator<Item = &'static (&'static str, &'static [u8])> {
    WALLPAPERS.iter().chain(&FOLDERS).chain(&SOUNDS).chain(std::iter::once(&RECYCLE))
}

pub(crate) fn lk_installed() -> bool {
    lk_dir().join(WALLPAPERS[0].0).is_file()
}

/// Remembers what was there, one numbered key per value, then writes. The first memory of a value stays.
pub(super) struct Saved(Vec<(String, String)>);
impl Saved {
    pub(super) fn read() -> Saved {
        let mut keys = i18n::reg::subkeys(LK_STATE);
        keys.sort();
        Saved(keys.iter().map(|k| {
            let k = format!(r"{LK_STATE}\{k}");
            (reg_str(&k, "Key").unwrap_or_default(), reg_str(&k, "Name").unwrap_or_default())
        }).collect())
    }
    fn set(&mut self, key: &str, name: &str, ty: u32, data: &[u8]) -> Result<(), String> {
        let err = |rc: u32| format!("{key} {name}: {}", std::io::Error::from_raw_os_error(rc as i32));
        if !self.0.iter().any(|(k, n)| k.eq_ignore_ascii_case(key) && n.eq_ignore_ascii_case(name)) {
            let slot = format!(r"{LK_STATE}\{:03}", self.0.len());
            if let Some((_, ty, old)) = i18n::reg::values(key).into_iter().find(|v| v.0.eq_ignore_ascii_case(name)) {
                i18n::reg::set_value(&slot, "Old", ty, &old).map_err(err)?;
            }
            reg_add_str(&slot, "Name", name)?;
            reg_add_str(&slot, "Key", key)?; // last: a slot without it is ignored on the way back
            self.0.push((key.into(), name.into()));
        }
        i18n::reg::set_value(key, name, ty, data).map_err(err)
    }
    pub(super) fn dword(&mut self, key: &str, name: &str, v: u32) -> Result<(), String> {
        self.set(key, name, REG_DWORD, &v.to_le_bytes())
    }
    pub(super) fn text(&mut self, key: &str, name: &str, ty: u32, v: &str) -> Result<(), String> {
        self.set(key, name, ty, &v.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<_>>())
    }
    /// Newest first, everything back as it was.
    fn give_back() -> Result<(), String> {
        let mut keys = i18n::reg::subkeys(LK_STATE);
        keys.sort();
        let mut errors = vec![];
        for slot in keys.iter().rev().map(|k| format!(r"{LK_STATE}\{k}")) {
            let Some(key) = reg_str(&slot, "Key") else { continue };
            let name = reg_str(&slot, "Name").unwrap_or_default();
            let r = match i18n::reg::values(&slot).into_iter().find(|v| v.0 == "Old") {
                Some((_, ty, data)) => i18n::reg::set_value(&key, &name, ty, &data),
                None => i18n::reg::delete_existing_value(&key, &name).map(|_| ()),
            };
            if let Err(rc) = r {
                errors.push(format!("{key} {name}: {}", std::io::Error::from_raw_os_error(rc as i32)));
            }
        }
        if errors.is_empty() { reg_del_tree(LK_STATE) } else { Err(errors.join("; ")) }
    }
}

/// The earlier Moon theme (Windhawk styles and scripts) is still on: its values would be saved as the originals.
fn old_theme() -> bool {
    user_local_appdata().is_some_and(|d| d.join(r"Microsoft\Windows\Themes\Moon\backup.json").is_file())
}

pub(crate) fn lk_install() -> Result<(), String> {
    if old_theme() && !lk_installed() {
        return Err(t!("сначала удалите старую тему Moon программой Moon-Theme-Remover.exe", "remove the old Moon theme first with Moon-Theme-Remover.exe", de: "zuerst das alte Moon-Theme mit Moon-Theme-Remover.exe entfernen").into());
    }
    let dir = lk_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for (name, bytes) in files() {
        fs::write(dir.join(name), bytes).map_err(|e| format!("{name}: {e}"))?;
    }
    let sid = init()?.sid.as_str();
    let hkcu = |k: &str| i18n::reg::for_user(&format!(r"HKCU\{k}"), sid);
    let at = |name: &str| dir.join(name).display().to_string();
    let mut s = Saved::read();

    // ColorPrevalence here paints Windows' own Start and search solid violet; the title bars have their own value below
    let personalize = hkcu(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    for (name, v) in [("AppsUseLightTheme", 0), ("SystemUsesLightTheme", 0), ("EnableTransparency", 1), ("ColorPrevalence", 0)] {
        s.dword(&personalize, name, v)?;
    }
    let accent = hkcu(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent");
    s.set(&accent, "AccentPalette", REG_BINARY, &PALETTE.iter().flat_map(|c| (abgr(*c) & 0x00FF_FFFF).to_le_bytes()).collect::<Vec<_>>())?;
    s.dword(&accent, "AccentColorMenu", abgr(PALETTE[4]))?;
    s.dword(&accent, "StartColorMenu", abgr(PALETTE[5]))?;
    let dwm = hkcu(r"Software\Microsoft\Windows\DWM");
    s.dword(&dwm, "ColorPrevalence", 1)?;
    s.dword(&dwm, "AccentColor", abgr(PALETTE[3]))?;
    s.dword(&dwm, "AccentColorInactive", abgr(0x1E1838))?;
    s.dword(&dwm, "ColorizationColor", 0xC400_0000 | PALETTE[3])?;
    s.dword(&dwm, "ColorizationAfterglow", 0xC400_0000 | PALETTE[3])?;

    let shell_icons = r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Shell Icons";
    for (n, icon) in [("3", FOLDERS[0].0), ("4", FOLDERS[1].0)] {
        s.text(shell_icons, n, REG_SZ, &format!("{},0", at(icon)))?;
    }

    // only events this PC has
    for (event, sound) in EVENTS {
        let key = hkcu(&format!(r"AppEvents\Schemes\Apps\{event}"));
        if i18n::reg::exists(&key, None) {
            soft(event, s.text(&format!(r"{key}\.Current"), "", REG_EXPAND_SZ, &at(&format!("moon-{sound}.wav"))));
        }
    }

    let desktop = hkcu(r"Control Panel\Desktop");
    s.text(&desktop, "WallpaperStyle", REG_SZ, "10")?;
    s.text(&desktop, "TileWallpaper", REG_SZ, "0")?;
    s.text(&desktop, "WallPaper", REG_SZ, &at(WALLPAPERS[0].0))?;
    refresh(&desktop);
    soft("Windhawk", windhawk_off());
    Ok(())
}

pub(crate) fn lk_uninstall() -> Result<(), String> {
    Saved::give_back()?;
    if let Ok(s) = init() {
        refresh(&i18n::reg::for_user(r"HKCU\Control Panel\Desktop", &s.sid));
    }
    let dir = lk_dir();
    winrust_common::install::owned::remove(&dir, &files().map(|(n, _)| dir.join(n)).filter(|p| p.is_file()).collect::<Vec<_>>())
}

/// Shows the wallpaper the registry names now and tells the running programs that colours and icons changed.
fn refresh(desktop: &str) {
    use windows_sys::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
    let _ = winrust_common::wallpaper::set(&reg_str(desktop, "WallPaper").unwrap_or_default());
    let what = wide("ImmersiveColorSet");
    unsafe {
        SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, what.as_ptr() as isize, SMTO_ABORTIFHUNG, 1000, null_mut());
        SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null());
    }
}
