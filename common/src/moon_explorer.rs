//! Moon Explorer (github.com/Luna-OS/Moon-Explorer), the file manager of the Moon apps. When it is installed, every folder opens in
//! it; rust-explorer keeps the desktop and steps in for folders only when Moon Explorer is missing.
use std::path::{Path, PathBuf};

/// The installer's file name in Moon Explorer's releases, and the page it is downloaded from.
pub const SETUP: &str = "moon-explorer-win-Setup.exe";
pub const DOWNLOADS: &str = "https://github.com/Luna-OS/Moon-Explorer/releases/latest/download";

/// Its program under a user's `%LOCALAPPDATA%` (the installer is per user).
pub fn exe_in(local: &Path) -> PathBuf {
    local.join(r"moon-explorer\current\moon-explorer.exe")
}

/// The signed-in user's Moon Explorer, unless `HKCU\Software\MoonShell\FileManager` says `builtin`.
pub fn exe() -> Option<PathBuf> {
    if crate::reg::get_text(r"HKCU\Software\MoonShell", "FileManager").is_some_and(|v| v.eq_ignore_ascii_case("builtin")) {
        return None;
    }
    std::env::var_os("LOCALAPPDATA").map(|d| exe_in(Path::new(&d))).filter(|p| p.is_file())
}

/// Opens Moon Explorer with `args`, in front of the other windows.
pub fn open(exe: &Path, args: &[&str]) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
    unsafe { AllowSetForegroundWindow(ASFW_ANY) }; // it hands the folder to a window that is already open, which has to come up
    crate::launch::executable_args(exe, args)
}
