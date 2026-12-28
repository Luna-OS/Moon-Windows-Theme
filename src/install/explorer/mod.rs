//! Takes back what earlier versions changed for their own file manager, which replaced Explorer as folder handler and shell.
//! Folders open in Moon Explorer now (folders.rs); nothing here installs anything.
use crate::*;
use windows_sys::Win32::System::Registry::{
    HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_DWORD, RRF_RT_REG_DWORD,
    RegCloseKey, RegDeleteValueW, RegFlushKey, RegGetValueW, RegOpenKeyExW, RegSetValueExW,
};

// their other half, which saved the settings, stays for the tests that pin what is read back here
#[allow(dead_code)]
mod dword_snapshot;
mod service_control;
#[allow(dead_code)]
mod service_state;
use dword_snapshot::{Dword, restore};
use service_control::{change_start, current_state, ensure_state, is_stopped};

pub(crate) fn rx_dir() -> PathBuf {
    program_files().join("rust-explorer")
}

// What an installation of it had done: our files in Program Files, the class verbs of folders and drives (HKCU of the installing
// user), rs-shell --overlay at sign-in, AutoRestartShell 0, a few services trimmed. Everything was saved first and goes back.
pub(crate) const RX_STATE: &str = r"HKLM\SOFTWARE\plugin-launcher\rust-explorer";
const RX_USER_SID: &str = "UserSid";
pub(crate) const WINLOGON_KEY: &str = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon";
const RX_SETUP_PENDING: Dword<'static> = (RX_STATE, "SetupPending");
const AUTO_RESTART_SHELL: dword_snapshot::OptionalDwordBackup<'static> = dword_snapshot::OptionalDwordBackup {
    target: (WINLOGON_KEY, "AutoRestartShell"),
    saved: (RX_STATE, "AutoRestartShell"),
    absent: (RX_STATE, "AutoRestartShellAbsent"),
};
const MISSING_AUTO_RESTART_BACKUP: Tr = Tr(
    "нет копии AutoRestartShell: значение оставлено как есть",
    "no AutoRestartShell backup: the value was left in place",
    "AutoRestartShell のバックアップがないため、現在の値を維持しました",
    "não há backup de AutoRestartShell; o valor atual foi mantido",
    "未备份 AutoRestartShell；已保留当前值",
);
pub(crate) const RX_SWITCH: &str = r"HKCU\Software\rs-shell";
pub(crate) const RX_FOLDERS: [&str; 3] = [r"HKCU\Software\Classes\Directory\shell\open", r"HKCU\Software\Classes\Folder\shell\open", r"HKCU\Software\Classes\Drive\shell\open"];

#[allow(dead_code)]
mod folder_backup;
mod folder_bindings;
mod service_trim;

pub(crate) use folder_bindings::rx_folders_bak;
use folder_bindings::{clear_remaining_our_bindings, clear_user_switches, export_sids, restore_folder_bindings};
use service_trim::{restore_service_trim, trim_read, trim_registry_error, trim_subkey, trim_write};

pub(crate) fn rx_lnk() -> PathBuf {
    program_data().join(r"plugin-launcher\rs-overlay.lnk")
}

fn remove_dword((key, name): Dword<'_>) -> Result<(), String> {
    let subkey = trim_subkey(key);
    let value_name = wide(name);
    let mut handle = null_mut();
    let code = unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, subkey.as_ptr(), 0, KEY_SET_VALUE, &mut handle) };
    match code {
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => return Ok(()),
        ERROR_SUCCESS => {}
        _ => return Err(trim_registry_error(key, name, code)),
    }
    let code = unsafe { RegDeleteValueW(handle, value_name.as_ptr()) };
    unsafe { RegCloseKey(handle) };
    if !matches!(code, ERROR_SUCCESS | ERROR_FILE_NOT_FOUND) {
        return Err(trim_registry_error(key, name, code));
    }
    if trim_read((key, name))?.is_some() {
        return Err(tf!("{key}: не удалось подтвердить удаление {name}", "{key}: could not verify the deletion of {name}", ar: "{key}: تعذر التحقق من حذف {name}", es: "{key}: no se pudo comprobar la eliminación de {name}", de: "{key}: Löschen von {name} konnte nicht überprüft werden", fr: "{key} : impossible de vérifier la suppression de {name}", tr: "{key}: silme işlemi doğrulanamadı {name}", tw: "{key}：無法驗證 {name} 的刪除結果", uk: "{key}: не вдалося підтвердити видалення {name}", pl: "{key}: nie udało się potwierdzić usunięcia {name}"));
    }
    Ok(())
}

pub(crate) fn rx_installed() -> bool {
    // An interrupted or damaged installation can still have registry changes to undo.
    rx_dir().join("rust-explorer.exe").is_file()
        || !matches!(AUTO_RESTART_SHELL.load(trim_read), Ok(None))
}

fn mismatched_exports_msg() -> String {
    t!("копии привязок папок относятся к разным учётным записям", "folder backup exports belong to different user accounts", ar: "تنتمي ملفات تصدير النسخ الاحتياطية للمجلدات إلى حسابات مستخدمين مختلفة", ja: "フォルダー関連付けのバックアップが異なるアカウントに属しています", pt: "os backups de associação de pastas pertencem a contas diferentes", zh: "文件夹关联备份属于不同的用户帐户", es: "las copias de asociaciones de carpetas pertenecen a distintas cuentas de usuario", de: "Ordnerzuordnungs-Sicherungen gehören zu verschiedenen Benutzerkonten", fr: "les sauvegardes d’associations de dossiers appartiennent à des comptes différents", tr: "klasör bağlama yedekleri farklı kullanıcı hesaplarına ait", tw: "資料夾關聯備份屬於不同的使用者帳戶", uk: "резервні копії прив’язок тек належать різним обліковим записам", cs: "zálohy přiřazení složek patří různým uživatelským účtům", ko: "폴더 연결 백업이 서로 다른 사용자 계정에 속해 있습니다", pl: "kopie zapasowe folderów należą do różnych kont użytkowników").into()
}

pub(crate) fn rx_uninstall() -> Result<(), String> {
    let has_snapshot = AUTO_RESTART_SHELL.load(trim_read)?.is_some();
    if !has_snapshot && trim_read(RX_SETUP_PENDING)? == Some(1) {
        // The installer writes the shell associations only after it captures the baseline.
        super::owned::remove(&rx_dir(), &tool_files("rust-explorer")?)?;
        return remove_dword(RX_SETUP_PENDING);
    }
    if !has_snapshot && !rx_dir().join("rust-explorer.exe").is_file() {
        return Ok(());
    }
    let service_restore = restore_service_trim();
    // Windows may restart its shell again; our hooks off; then the shell back, unelevated, only if none is running
    if !AUTO_RESTART_SHELL.restore(trim_read, trim_write, remove_dword)? && rx_dir().join("rust-explorer.exe").is_file() {
        WARN.lock().unwrap().push(MISSING_AUTO_RESTART_BACKUP.get().into());
    }
    let saved_sid = winrust_common::reg::get_text(RX_STATE, RX_USER_SID);
    let exports = export_sids();
    let mut has_backup = false;
    for i in 0..RX_FOLDERS.len() {
        let bak = rx_folders_bak(i);
        has_backup |= bak.try_exists().map_err(|e| format!("{}: {e}", bak.display()))?;
    }
    let session_sid = init().ok().map(|s| s.sid.as_str());
    let target_sid = folder_backup::resolve_target_sid(saved_sid.as_deref(), &exports, session_sid);
    if let Some(ref sid) = target_sid {
        clear_user_switches(sid);
    }
    let _ = crate::task::delete("rs-overlay");
    let mut skip_sids = exports;
    let folder_restore = if target_sid.is_none() && skip_sids.is_empty() && has_backup {
        // Unparseable or legacy HKCU backups exist without a known user SID; keep bindings and backups intact.
        Err(init().err().unwrap_or_else(mismatched_exports_msg))
    } else {
        let mut errs = Vec::new();
        if let Some(sid) = target_sid.as_deref() {
            skip_sids.push(sid.to_string());
            if let Err(e) = restore_folder_bindings(sid) {
                errs.push(e);
            }
        } else if !skip_sids.is_empty() {
            errs.push(mismatched_exports_msg());
        }
        if let Err(e) = clear_remaining_our_bindings(&skip_sids) {
            errs.push(e);
        }
        if errs.is_empty() { Ok(()) } else { Err(errs.join("; ")) }
    };
    for n in ["rs-shell.exe", "rust-explorer.exe"] {
        let _ = run("taskkill", &["/f", "/im", n]);
    }
    winrust_common::settings::ensure_explorer_shell();
    // Hand back the shell even on a failed import. Keep the executable and every export for retry.
    folder_restore?;
    if let Some(sid) = session_sid.filter(|s| target_sid.as_deref() != Some(*s)) {
        clear_user_switches(sid);
    }
    let _ = fs::remove_file(rx_lnk());
    // Complete the shell hand-off even if a service failed to return to its saved state.
    service_restore?;
    let _ = fs::remove_file(start_lnk("Rust Explorer"));
    // The directory can predate setup. Keep the snapshot for retry if an owned file is busy.
    super::owned::remove(&rx_dir(), &tool_files("rust-explorer")?)?;
    let remove_snapshot = reg_del_tree(RX_STATE);
    if has_snapshot || saved_sid.is_some() {
        remove_snapshot?;
    }
    Ok(())
}
