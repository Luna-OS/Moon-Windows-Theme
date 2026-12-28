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

/// The signed-in user's Moon Snip.
pub fn exe() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| exe_in(Path::new(&d))).filter(|p| p.is_file())
}

/// The Windows installer's address in the API's answer about a release. Only an address of Moon Snip's own releases counts.
pub fn setup_url(release: &str) -> Option<&str> {
    release.split('"').find(|s| s.starts_with(DOWNLOAD) && s.ends_with("_x64-setup.exe") && !s.contains(".."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_installer_is_found_only_in_our_own_release() {
        let own = "https://github.com/Luna-OS/Moon-Snip/releases/download/v1.2.1/Moon.Snip_1.2.1_x64-setup.exe";
        let json = format!(r#"{{"assets":[{{"browser_download_url":"{own}.sig"}},{{"browser_download_url": "{own}"}}]}}"#);
        assert_eq!(setup_url(&json), Some(own));
        assert_eq!(setup_url(r#"{"browser_download_url":"https://example.com/Moon.Snip_9_x64-setup.exe"}"#), None);
        assert_eq!(setup_url("{}"), None);
    }
}
