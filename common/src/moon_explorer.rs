//! Moon Explorer (github.com/Luna-OS/Moon-Explorer), the file manager of the Moon apps. When it is installed, every folder opens in
//! it, and our programs ask for files with its window.
use std::path::{Path, PathBuf};

pub mod pick;

/// The installer's file name in Moon Explorer's releases, and the page it is downloaded from.
pub const SETUP: &str = "moon-explorer-win-Setup.exe";
pub const DOWNLOADS: &str = "https://github.com/Luna-OS/Moon-Explorer/releases/latest/download";

/// Its program under a user's `%LOCALAPPDATA%` (the installer is per user).
pub fn exe_in(local: &Path) -> PathBuf {
    local.join(r"moon-explorer\current\moon-explorer.exe")
}

/// The signed-in user's Moon Explorer.
pub fn exe() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| exe_in(Path::new(&d))).filter(|p| p.is_file())
}

/// Opens Moon Explorer with `args`, in front of the other windows.
pub fn open(exe: &Path, args: &[&str]) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
    unsafe { AllowSetForegroundWindow(ASFW_ANY) }; // it hands the folder to a window that is already open, which has to come up
    crate::launch::executable_args(exe, args)
}
