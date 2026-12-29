//! The other Moon apps, downloaded from their own releases and installed for the signed-in user when they are missing: Moon Explorer
//! (folders open in it), Moon Snip (screenshots) and Lu Wallpaper (live wallpapers). They update themselves. Uninstall removes one only when this installer
//! brought it.
use crate::*;
use winrust_common::{lu_wallpaper, moon_explorer, moon_snip};

struct App {
    title: &'static str,
    state: &'static str,
    /// Where its installer puts it, under the user's `%LOCALAPPDATA%`.
    exe: fn(&Path) -> PathBuf,
    /// Where it already is, when that is somewhere else.
    find: fn() -> Option<PathBuf>,
    /// Downloads its installer into the folder.
    fetch: fn(&Path) -> Result<PathBuf, String>,
    /// Written as they are, without quotes: an NSIS installer does not know `"/S"`.
    silent: &'static str,
    /// Its uninstaller, from its exe, and the arguments that keep it quiet.
    uninstaller: fn(&Path) -> Option<PathBuf>,
    uninstall: &'static str,
}
/// 1: this installer brought it. 0: it was there before.
const OURS: &str = "InstalledByUs";

const EXPLORER: App = App {
    title: "Moon Explorer",
    state: r"HKLM\SOFTWARE\plugin-launcher\moon-explorer",
    exe: moon_explorer::exe_in,
    find: || None,
    fetch: |dir| {
        let setup = dir.join(moon_explorer::SETUP);
        crate::update::download(&format!("{}/{}", moon_explorer::DOWNLOADS, moon_explorer::SETUP), &setup).map(|()| setup)
    },
    silent: "--silent",
    uninstaller: |exe| Some(exe.parent()?.parent()?.join("Update.exe")),
    uninstall: "--uninstall --silent",
};

const SNIP: App = App {
    title: "Moon Snip",
    state: r"HKLM\SOFTWARE\plugin-launcher\moon-snip",
    exe: moon_snip::exe_in,
    find: || {
        let sid = &init().ok()?.sid;
        moon_snip::find(user_local_appdata().as_deref(), |k, n| reg_str(&i18n::reg::for_user(k, sid), n))
    },
    fetch: |dir| {
        let (release, setup) = (dir.join("release.json"), dir.join("moon-snip-setup.exe"));
        crate::update::download(moon_snip::RELEASE_API, &release)?;
        let text = fs::read_to_string(&release).map_err(|e| e.to_string())?;
        let url = moon_snip::setup_url(&text).ok_or("Moon Snip: no Windows installer in the latest release")?;
        crate::update::download(url, &setup).map(|()| setup)
    },
    silent: "/S",
    uninstaller: |exe| Some(exe.parent()?.join("uninstall.exe")),
    uninstall: "/S",
};

const LU: App = App {
    title: "Lu Wallpaper",
    state: r"HKLM\SOFTWARE\plugin-launcher\lu-wallpaper",
    exe: lu_wallpaper::exe_in,
    find: || {
        let sid = &init().ok()?.sid;
        lu_wallpaper::find(|k, n| reg_str(&i18n::reg::for_user(k, sid), n))
    },
    fetch: |dir| {
        let (release, setup) = (dir.join("release.json"), dir.join("lu-wallpaper-setup.exe"));
        crate::update::download(lu_wallpaper::RELEASE_API, &release)?;
        let text = fs::read_to_string(&release).map_err(|e| e.to_string())?;
        let url = lu_wallpaper::setup_url(&text).ok_or("Lu Wallpaper: no Windows installer in the latest release")?;
        crate::update::download(url, &setup).map(|()| setup)
    },
    silent: "--silent",
    uninstaller: |exe| Some(exe.with_file_name("lu-wallpaper-ui.exe")),
    uninstall: "--uninstall --silent",
};

pub(crate) fn mx_installed() -> bool { EXPLORER.installed() }
pub(crate) fn mx_install() -> Result<(), String> {
    EXPLORER.install()?;
    settle_folders();
    Ok(())
}
pub(crate) fn mx_uninstall() -> Result<(), String> {
    folders_off()?;
    EXPLORER.remove()
}
fn settle_folders() {
    if let Some(exe) = EXPLORER.path().filter(|p| p.is_file()) { soft("Moon Explorer", folders_on(&exe)); }
}

pub(crate) fn lw_installed() -> bool { LU.installed() }
pub(crate) fn lw_install() -> Result<(), String> { LU.install() }
pub(crate) fn lw_uninstall() -> Result<(), String> { LU.remove() }

pub(crate) fn sn_installed() -> bool { SNIP.installed() }
pub(crate) fn sn_install() -> Result<(), String> {
    let new = SNIP.path().is_some_and(|p| !p.is_file());
    SNIP.install()?;
    // its installer starts it with the window open: once more, in the background, so that Win+Shift+S works at once
    if new && let Some(exe) = SNIP.path() {
        wait(5, || !i18n::proc::pids(moon_snip::EXE).is_empty());
        i18n::proc::kill_exe(&exe);
        wait(5, || i18n::proc::pids(moon_snip::EXE).is_empty());
    }
    if let Some(exe) = SNIP.path().filter(|_| i18n::proc::pids(moon_snip::EXE).is_empty()) {
        let _ = winrust_common::launch::executable_args(&exe, &["--hidden"]);
    }
    soft("Snipping Tool", snipping_off(SNIP.state));
    Ok(())
}
pub(crate) fn sn_uninstall() -> Result<(), String> {
    soft("Snipping Tool", snipping_back(SNIP.state));
    SNIP.remove()
}

/// What stands in the way of the installed parts goes, also after an update that only swapped files.
pub(crate) fn settle() {
    // the file manager earlier versions brought along
    if rx_installed() { soft("rust-explorer", rx_uninstall()); }
    if mx_installed() { settle_folders(); }
    if bar_dir().join("topbar.exe").is_file() { soft("Moon Snap", snap_bar_off()); }
    if sn_installed() { soft("Snipping Tool", snipping_off(SNIP.state)); }
    if lk_installed() { soft("Windhawk", windhawk_off()); }
}

impl App {
    fn path(&self) -> Option<PathBuf> {
        let usual = user_local_appdata().map(|d| (self.exe)(&d));
        if usual.as_ref().is_some_and(|p| p.is_file()) { usual } else { (self.find)().or(usual) }
    }

    fn installed(&self) -> bool {
        reg_dword(self.state, OURS).is_some() && self.path().is_some_and(|p| p.is_file())
    }

    fn install(&self) -> Result<(), String> {
        let exe = self.path().ok_or("LOCALAPPDATA")?;
        if exe.is_file() {
            if reg_dword(self.state, OURS).is_none() {
                reg_add_dword(self.state, OURS, 0)?;
            }
            return Ok(());
        }
        // the folder is under Program Files: nobody without admin rights can swap the file before it starts
        with_payload(&[], |d| {
            let setup = (self.fetch)(d)?;
            let name = setup.file_name().unwrap_or_default().to_string_lossy().into_owned();
            // written first: an install cut short is then ours to clean up
            reg_add_dword(self.state, OURS, 1)?;
            // with the user's own rights, never ours: it installs into their profile
            if !winrust_common::launch::executable_cmdline(&setup, self.silent) {
                return Err(format!("{name}: {}", std::io::Error::last_os_error()));
            }
            wait(180, || exe.is_file() && i18n::proc::pids(&name).is_empty()).then_some(()).ok_or_else(|| {
                let app = self.title;
                tf!("{app} не установился вовремя", "{app} did not finish installing in time", de: "{app} wurde nicht rechtzeitig fertig installiert")
            })
        })
    }

    fn remove(&self) -> Result<(), String> {
        if reg_dword(self.state, OURS) == Some(1) && let Some(exe) = self.path().filter(|p| p.is_file()) {
            i18n::proc::kill_exe(&exe);
            let uninstaller = (self.uninstaller)(&exe).filter(|p| p.is_file());
            let started = uninstaller.is_some_and(|u| winrust_common::launch::executable_cmdline(&u, self.uninstall));
            if !started || !wait(60, || !exe.is_file()) {
                let app = self.title;
                return Err(tf!("{app} не удалён: удалите его в «Установленные приложения»", "{app} was not removed: remove it in Installed apps", de: "{app} wurde nicht entfernt: bitte unter „Installierte Apps“ entfernen"));
            }
        }
        reg_del_tree(self.state)
    }
}

/// Asks `done` twice a second for up to `seconds`.
fn wait(seconds: u32, done: impl Fn() -> bool) -> bool {
    (0..seconds * 2).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(500));
        done()
    })
}
