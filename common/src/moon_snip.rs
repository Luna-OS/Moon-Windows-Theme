//! Moon Snip (github.com/Luna-OS/Moon-Snip), the screenshot program of the Moon apps. It takes the place of the bar's own clipper,
//! recorder and editor.
use std::path::{Path, PathBuf};

pub const EXE: &str = "moon-snip.exe";
/// The newest release; the installer's name in it carries the version.
pub const RELEASE_API: &str = "https://api.github.com/repos/Luna-OS/Moon-Snip/releases/latest";
const DOWNLOAD: &str = "https://github.com/Luna-OS/Moon-Snip/releases/download/";

/// Its program under a user's `%LOCALAPPDATA%` (the installer is per user).
pub fn exe_in(local: &Path) -> PathBuf {
    local.join("Moon Snip").join(EXE)
}

/// The signed-in user's Moon Snip, wherever it was installed.
pub fn exe() -> Option<PathBuf> {
    find(std::env::var_os("LOCALAPPDATA").map(PathBuf::from).as_deref(), crate::reg::get_text)
}

/// Moon Snip on this PC: in its usual folder, where its uninstall entry or its autostart entry points, or the one that runs now.
/// `reg` reads a text value (key, name) of the user in question.
pub fn find(local: Option<&Path>, reg: impl Fn(&str, &str) -> Option<String>) -> Option<PathBuf> {
    const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Moon Snip";
    let installed = ["HKCU", "HKLM"].into_iter().filter_map(|root| reg(&format!(r"{root}\{UNINSTALL}"), "InstallLocation"));
    let entries = installed.map(|dir| Path::new(unquoted(&dir)).join(EXE));
    let autostart = reg(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "Moon Snip").map(|c| PathBuf::from(unquoted(&c)));
    let running = || crate::proc::pids(EXE).into_iter().filter_map(crate::proc::exe_path).map(PathBuf::from);
    let named = |p: &PathBuf| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(EXE)) && p.is_file();
    local.map(exe_in).into_iter().chain(entries).chain(autostart).find(named).or_else(|| running().find(named))
}

/// `"C:\a b\x.exe" --hidden` -> `C:\a b\x.exe`; without quotes the text as it is.
fn unquoted(s: &str) -> &str {
    let s = s.trim();
    s.strip_prefix('"').map_or(s, |r| r.split('"').next().unwrap_or(r))
}

/// What the bar needs to know of Moon Snip's settings.
#[derive(Debug, PartialEq, Eq)]
pub struct Keys {
    /// It listens for Win+Shift+S itself.
    pub win_shift_s: bool,
    /// Its own shortcut for a region, e.g. "Ctrl+Shift+S".
    pub region: String,
}

/// Moon Snip's folder with its settings and its history.
fn data() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| Path::new(&d).join("de.moonsnip.app"))
}

pub fn keys() -> Keys {
    parse_keys(&data().and_then(|d| std::fs::read_to_string(d.join("settings.json")).ok()).unwrap_or_default())
}

/// Moon Snip's own defaults stand in for what the file does not say.
fn parse_keys(json: &str) -> Keys {
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    Keys {
        win_shift_s: v["overrideWinShiftS"].as_bool().unwrap_or(true),
        region: v["hotkeys"]["region"].as_str().unwrap_or("Ctrl+Shift+S").into(),
    }
}

/// Where it keeps the last captures.
pub fn history() -> Option<PathBuf> {
    data().map(|d| d.join("history"))
}

/// The newest capture in `dir`: the names begin with the time.
pub fn newest(dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(dir).ok()?.flatten().filter(|e| is_capture(&e.file_name().to_string_lossy())).max_by_key(|e| e.file_name()).map(|e| e.path())
}

fn is_capture(name: &str) -> bool {
    name.ends_with(".png") && !name.ends_with(".thumb.png") && name.starts_with(|c: char| c.is_ascii_digit())
}

/// The Windows installer's address in the API's answer about a release. Only an address of Moon Snip's own releases counts.
pub fn setup_url(release: &str) -> Option<&str> {
    release.split('"').find(|s| s.starts_with(DOWNLOAD) && s.ends_with("_x64-setup.exe") && !s.contains(".."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_found_where_windows_says_it_is() {
        let dir = std::env::temp_dir().join(format!("moon snip {}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(EXE), "").unwrap();
        let at = dir.display().to_string();
        let by_uninstall = find(None, |k, n| (k.starts_with("HKCU") && n == "InstallLocation").then(|| format!("\"{at}\"")));
        let by_autostart = find(Some(Path::new("nowhere")), |_, n| (n == "Moon Snip").then(|| format!("\"{}\" --hidden", dir.join(EXE).display())));
        assert_eq!((by_uninstall, by_autostart), (Some(dir.join(EXE)), Some(dir.join(EXE))));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn its_settings_and_captures_are_read() {
        let default = Keys { win_shift_s: true, region: "Ctrl+Shift+S".into() };
        assert_eq!(parse_keys(""), default);
        assert_eq!(parse_keys(r#"{"autoCopy":true}"#), default);
        let mine = parse_keys(r#"{"overrideWinShiftS":false,"hotkeys":{"region":"Ctrl+Alt+X"}}"#);
        assert_eq!(mine, Keys { win_shift_s: false, region: "Ctrl+Alt+X".into() });
        assert!(is_capture("20261228-225801-123.png"));
        assert!(!is_capture("20261228-225801-123.thumb.png") && !is_capture("index.json"));
    }

    #[test]
    fn the_installer_is_found_only_in_our_own_release() {
        let own = "https://github.com/Luna-OS/Moon-Snip/releases/download/v1.2.1/Moon.Snip_1.2.1_x64-setup.exe";
        let json = format!(r#"{{"assets":[{{"browser_download_url":"{own}.sig"}},{{"browser_download_url": "{own}"}}]}}"#);
        assert_eq!(setup_url(&json), Some(own));
        assert_eq!(setup_url(r#"{"browser_download_url":"https://example.com/Moon.Snip_9_x64-setup.exe"}"#), None);
        assert_eq!(setup_url("{}"), None);
    }
}
