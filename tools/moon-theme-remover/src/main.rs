//! Moon-Theme-Remover.exe: takes the earlier Moon theme (scripts and Windhawk styles, now in legacy/) off a PC, before Moon Shell
//! is installed. It asks, runs legacy/uninstall.ps1, which it carries, in its console window, and says how it went.
use std::{fs, path::PathBuf, process::Command};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    IDYES, MB_ICONINFORMATION, MB_ICONQUESTION, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MB_YESNO, MessageBoxW,
};
use winrust_common::t;

const SCRIPT: &str = include_str!("../../../legacy/uninstall.ps1");

fn say(text: &str, flags: u32) -> i32 {
    let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    unsafe { MessageBoxW(std::ptr::null_mut(), w(text).as_ptr(), w("Moon Theme Remover").as_ptr(), flags | MB_SETFOREGROUND) }
}

fn main() {
    let question = t!(
        "Удалить прежнюю тему Moon? Вернутся прежние обои, цвета, звуки и значки папок; стили Moon в Windhawk очищаются, их моды выключаются. Проводник перезапустится.",
        "Remove the earlier Moon theme? Your previous wallpaper, colours, sounds and folder icons come back; the Moon styles in Windhawk are cleared and their mods switched off. Explorer restarts.",
        de: "Das bisherige Moon-Theme entfernen? Hintergrund, Farben, Sounds und Ordnersymbole von vorher kommen zurück; die Moon-Styles in Windhawk werden geleert und ihre Mods ausgeschaltet. Der Explorer startet dabei neu."
    );
    if say(question, MB_YESNO | MB_ICONQUESTION) != IDYES {
        return;
    }
    match run() {
        Ok(()) => say(t!("Прежняя тема Moon удалена. Теперь можно установить Moon Shell.", "The earlier Moon theme is gone. You can install Moon Shell now.", de: "Das bisherige Moon-Theme ist entfernt. Jetzt kannst du Moon Shell installieren."), MB_OK | MB_ICONINFORMATION),
        Err(e) => say(&format!("{}\n\n{e}", t!("Тему удалось удалить не полностью.", "The theme could not be removed completely.", de: "Das Theme konnte nicht vollständig entfernt werden.")), MB_OK | MB_ICONWARNING),
    };
}

/// The script lies under Program Files while it runs: only administrators can change it there.
fn run() -> Result<(), String> {
    let dir = PathBuf::from(winrust_common::launch::program_files_dir()).join(format!("moon-theme-remover-{}", std::process::id()));
    fs::create_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let script = dir.join("uninstall.ps1");
    let result = fs::write(&script, SCRIPT).map_err(|e| e.to_string()).and_then(|()| {
        Command::new(winrust_common::launch::system_program("powershell.exe"))
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(&script)
            .status()
            .map_err(|e| e.to_string())
    });
    let _ = fs::remove_dir_all(&dir);
    match result?.code() {
        Some(0) => Ok(()),
        code => Err(format!("PowerShell: {}", code.unwrap_or(-1))),
    }
}
