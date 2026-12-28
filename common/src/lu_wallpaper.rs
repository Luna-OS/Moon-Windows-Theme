//! Lu Wallpaper (github.com/Luna-OS/lu-wallpaper), the live wallpapers of the Moon apps. It is a program of its own, told what to do
//! through its command line (`lu.exe`).
use serde_json::Value;
use std::{os::windows::process::CommandExt, path::{Path, PathBuf}, process::Command};

pub const EXE: &str = "lu-wallpaper.exe";
const CLI: &str = "lu.exe";
const WINDOW: &str = "lu-wallpaper-ui.exe";
/// The newest release; the installer's name in it carries the version.
pub const RELEASE_API: &str = "https://api.github.com/repos/Luna-OS/lu-wallpaper/releases/latest";
const DOWNLOAD: &str = "https://github.com/Luna-OS/lu-wallpaper/releases/download/";
const NO_WINDOW: u32 = 0x0800_0000;

/// Its program under a user's `%LOCALAPPDATA%` (the installer is per user).
pub fn exe_in(local: &Path) -> PathBuf {
    local.join(r"Programs\Lu Wallpaper").join(EXE)
}

/// Where its uninstall entry says it is. `reg` reads a text value (key, name) of the user in question.
pub fn find(reg: impl Fn(&str, &str) -> Option<String>) -> Option<PathBuf> {
    let dir = reg(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Lu Wallpaper", "InstallLocation")?;
    Some(Path::new(dir.trim().trim_matches('"')).join(EXE)).filter(|p| p.is_file())
}

/// The signed-in user's Lu Wallpaper.
pub fn exe() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| exe_in(Path::new(&d))).filter(|p| p.is_file()).or_else(|| find(crate::reg::get_text))
}

/// The Windows installer's address in the API's answer about a release. Only an address of Lu Wallpaper's own releases counts.
pub fn setup_url(release: &str) -> Option<&str> {
    release.split('"').find(|s| s.starts_with(DOWNLOAD) && s.ends_with("-setup.exe") && !s.contains(".."))
}

/// Runs `lu <args>` and gives what it printed; it starts Lu Wallpaper itself when needed. Takes up to seconds: not on a UI thread.
pub fn run(exe: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new(exe.with_file_name(CLI)).args(args).creation_flags(NO_WINDOW).output().map_err(|e| e.to_string())?;
    if out.status.success() { Ok(String::from_utf8_lossy(&out.stdout).into_owned()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_string()) }
}

/// Opens its window: the whole library, and the settings of each wallpaper.
pub fn open(exe: &Path) -> bool {
    crate::launch::executable_args(&exe.with_file_name(WINDOW), &[])
}

/// Takes its wallpaper away, on the `n`th display from the left or on all of them. Nothing happens when it does not run.
pub fn close(n: Option<usize>) {
    if crate::proc::pids(EXE).is_empty() { return; }
    let Some(exe) = exe() else { return };
    let n = n.map(|n| n.to_string());
    std::thread::spawn(move || run(&exe, &n.as_deref().map_or(vec!["close"], |n| vec!["close", "-m", n])));
}

/// Lu Wallpaper counts the displays from left to right, then from top to bottom: the number (from 1) of `rects[i]`, as (left, top).
pub fn number(rects: &[(i32, i32)], i: usize) -> Option<usize> {
    let me = rects.get(i)?;
    Some(1 + rects.iter().enumerate().filter(|&(k, r)| r < me || r == me && k < i).count())
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wallpaper {
    pub id: String,
    pub title: String,
    pub thumbnail: Option<PathBuf>,
}

/// The library, from `lu list --json`.
pub fn library(json: &str) -> Vec<Wallpaper> {
    let all: Vec<Value> = serde_json::from_str(json).unwrap_or_default();
    all.iter().filter_map(|w| {
        let id = w["id"].as_str().filter(|id| !id.is_empty())?;
        let title = w["title"].as_str().filter(|t| !t.trim().is_empty()).unwrap_or(id);
        Some(Wallpaper { id: id.into(), title: title.into(), thumbnail: w["thumbnail"].as_str().map(PathBuf::from) })
    }).collect()
}

/// What shows where, from `lu status --json`: (display number, wallpaper id).
pub fn shown(json: &str) -> Vec<(usize, String)> {
    let v: Value = serde_json::from_str(json).unwrap_or_default();
    let list = |k: &str| v[k].as_array().cloned().unwrap_or_default();
    let numbers: Vec<(String, usize)> = list("monitors").iter().filter_map(|m| Some((m["id"].as_str()?.to_string(), m["index"].as_u64()? as usize))).collect();
    let mut out: Vec<(usize, String)> = list("active").iter().flat_map(|a| {
        let id = a["id"].as_str().unwrap_or_default().to_string();
        let on: Vec<Value> = a["monitors"].as_array().cloned().unwrap_or_default();
        numbers.iter().filter(move |(m, _)| on.iter().any(|o| o.as_str() == Some(m))).map(move |(_, n)| (*n, id.clone())).collect::<Vec<_>>()
    }).collect();
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_installer_is_found_only_in_our_own_release() {
        let own = "https://github.com/Luna-OS/lu-wallpaper/releases/download/v0.1.2/lu-wallpaper-0.1.2-setup.exe";
        assert_eq!(setup_url(&format!(r#"{{"assets":[{{"browser_download_url": "{own}"}}]}}"#)), Some(own));
        assert_eq!(setup_url(r#"{"browser_download_url":"https://example.com/lu-wallpaper-9-setup.exe"}"#), None);
    }

    #[test]
    fn displays_are_counted_from_left_to_right() {
        let rects = [(0, 0), (-1920, 0), (1920, 0), (0, -1080)];
        assert_eq!((0..5).map(|i| number(&rects, i)).collect::<Vec<_>>(), [Some(3), Some(1), Some(4), Some(2), None]);
    }

    #[test]
    fn its_answers_are_read() {
        let list = r#"[{"id":"rain","title":"Rain","thumbnail":"C:\\l\\rain\\t.png","kind":"video"},{"id":"x","title":" ","thumbnail":null},{"title":"no id"}]"#;
        let got = library(list);
        assert_eq!(got.iter().map(|w| w.title.as_str()).collect::<Vec<_>>(), ["Rain", "x"]);
        assert_eq!(got[0].thumbnail.as_deref(), Some(Path::new(r"C:\l\rain\t.png")));
        let status = r#"{"monitors":[{"id":"A","index":1},{"id":"B","index":2}],"active":[{"id":"rain","monitors":["B"]},{"id":"sea","monitors":["A"]}]}"#;
        assert_eq!(shown(status), [(1, "sea".into()), (2, "rain".into())]);
        assert!(library("?").is_empty() && shown("").is_empty());
    }
}
