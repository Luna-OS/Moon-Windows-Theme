//! Moon Explorer as the file manager: downloaded from its own releases and installed for the signed-in user when it is missing.
//! It updates itself. Uninstall removes it only when this installer brought it.
use crate::*;
use winrust_common::moon_explorer::{DOWNLOADS, SETUP, exe_in};

const MX_STATE: &str = r"HKLM\SOFTWARE\plugin-launcher\moon-explorer";
/// 1: this installer brought it. 0: it was there before.
const MX_OURS: &str = "InstalledByUs";

fn mx_exe() -> Option<PathBuf> {
    user_local_appdata().map(|d| exe_in(&d))
}

pub(crate) fn mx_installed() -> bool {
    reg_dword(MX_STATE, MX_OURS).is_some() && mx_exe().is_some_and(|p| p.is_file())
}

pub(crate) fn mx_install() -> Result<(), String> {
    let exe = mx_exe().ok_or("LOCALAPPDATA")?;
    if exe.is_file() {
        if reg_dword(MX_STATE, MX_OURS).is_none() {
            reg_add_dword(MX_STATE, MX_OURS, 0)?;
        }
        return Ok(());
    }
    // the folder is under Program Files: nobody without admin rights can swap the file before it starts
    with_payload(&[], |d| {
        let setup = d.join(SETUP);
        crate::update::download(&format!("{DOWNLOADS}/{SETUP}"), &setup)?;
        // written first: an install cut short is then ours to clean up
        reg_add_dword(MX_STATE, MX_OURS, 1)?;
        // with the user's own rights, never ours: it installs into their profile
        if !winrust_common::launch::executable_args(&setup, &["--silent"]) {
            return Err(format!("{SETUP}: {}", std::io::Error::last_os_error()));
        }
        wait(180, || exe.is_file() && i18n::proc::pids(SETUP).is_empty()).then_some(()).ok_or_else(|| {
            t!("Moon Explorer не установился вовремя", "Moon Explorer did not finish installing in time", de: "Moon Explorer wurde nicht rechtzeitig fertig installiert").to_string()
        })
    })
}

pub(crate) fn mx_uninstall() -> Result<(), String> {
    if reg_dword(MX_STATE, MX_OURS) == Some(1) && let Some(exe) = mx_exe().filter(|p| p.is_file()) {
        let update = exe.parent().and_then(|d| d.parent()).map(|d| d.join("Update.exe")).filter(|p| p.is_file());
        let started = update.is_some_and(|u| winrust_common::launch::executable_args(&u, &["--uninstall", "--silent"]));
        if !started || !wait(60, || !exe.is_file()) {
            return Err(t!("Moon Explorer не удалён: удалите его в «Установленные приложения»", "Moon Explorer was not removed: remove it in Installed apps", de: "Moon Explorer wurde nicht entfernt: bitte unter „Installierte Apps“ entfernen").into());
        }
    }
    reg_del_tree(MX_STATE)
}

/// Asks `done` twice a second for up to `seconds`.
fn wait(seconds: u32, done: impl Fn() -> bool) -> bool {
    (0..seconds * 2).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(500));
        done()
    })
}
