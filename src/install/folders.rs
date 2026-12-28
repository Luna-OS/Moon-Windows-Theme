//! Folders, This PC and the Recycle Bin open in Moon Explorer, for the signed-in user. The keys are the ones Moon Explorer's own
//! "default file manager" switch writes, so that switch goes on working. What stood there is saved first and goes back.
use crate::*;

const STATE: &str = r"HKLM\SOFTWARE\plugin-launcher\moon-explorer";
/// 1: set by us and to be undone by us. 0: Moon Explorer already had the folders.
const SET: &str = "FoldersSet";
const CLASSES: &str = r"HKCU\Software\Classes";
/// Moon Explorer's own copy of another program's folder handler: (class, its default verb, its open command, saved).
const BACKUP: &str = r"HKCU\Software\moon-explorer\FolderHandlerBackup";
const HANDLERS: [(&str, &str, &str, &str); 2] =
    [("Directory", "ShellDefault", "OpenCommand", "Saved"), ("Drive", "DriveShellDefault", "DriveOpenCommand", "DriveSaved")];
/// The verbs and what Moon Explorer is started with.
const VERBS: [(&str, &str); 5] = [
    (r"Folder\shell\open", "%1"),
    (r"Folder\shell\explore", "%1"),
    (r"CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow", ""), // Win+E
    (r"CLSID\{645FF040-5081-101B-9F08-00AA002F954E}\shell\open", "shell:RecycleBinFolder"),
    (r"CLSID\{20D04FE0-3AEA-1069-A2D8-08002B30309D}\shell\open", "shell:MyComputerFolder"),
];

fn command(exe: &Path, arg: &str) -> String {
    let exe = exe.display();
    if arg.is_empty() { format!("\"{exe}\"") } else { format!("\"{exe}\" \"{arg}\"") }
}

fn ours(command: &str) -> bool {
    command.to_lowercase().contains("moon-explorer")
}

fn class(sub: &str) -> Result<String, String> {
    Ok(i18n::reg::for_user(&format!(r"{CLASSES}\{sub}"), &init()?.sid))
}

fn set_command(verb: &str, line: &str) -> Result<(), String> {
    let key = format!(r"{}\command", class(verb)?);
    reg_add_str(&key, "", line)?;
    reg_add_str(&key, "DelegateExecute", "")
}

/// Once: a user who later gives the folders to another program keeps that choice.
pub(crate) fn folders_on(exe: &Path) -> Result<(), String> {
    if reg_dword(STATE, SET).is_some() { return Ok(()); }
    let now = |verb: &str| Ok::<_, String>(reg_str(&format!(r"{}\command", class(verb)?), "").unwrap_or_default());
    if ours(&now(VERBS[0].0)?) { return reg_add_dword(STATE, SET, 0); }
    for (i, (verb, _)) in VERBS.iter().enumerate() {
        reg_add_str(STATE, &format!("Folders{i}"), &now(verb)?)?;
    }
    reg_add_dword(STATE, SET, 1)?;
    for (verb, arg) in VERBS { set_command(verb, &command(exe, arg))?; }
    let backup = i18n::reg::for_user(BACKUP, &init()?.sid);
    for (name, default, open, saved) in HANDLERS {
        let (shell, verb) = (class(&format!(r"{name}\shell"))?, format!(r"{name}\shell\open"));
        let was = now(&verb)?;
        // only where another program stands before Folder's verb
        let default_verb = reg_str(&shell, "").unwrap_or_default();
        if (was.is_empty() && default_verb.is_empty()) || ours(&was) { continue; }
        if reg_str(&backup, saved).is_none() {
            reg_add_str(&backup, default, &default_verb)?;
            reg_add_str(&backup, open, &was)?;
            reg_add_str(&backup, saved, "1")?;
        }
        reg_add_str(&shell, "", "open")?;
        set_command(&verb, &command(exe, "%1"))?;
    }
    Ok(())
}

/// What `folders_on` set goes back, except what no longer points to Moon Explorer.
pub(crate) fn folders_off() -> Result<(), String> {
    if reg_dword(STATE, SET) != Some(1) { return Ok(()); }
    for (i, (verb, _)) in VERBS.iter().enumerate() {
        let key = class(verb)?;
        if !reg_str(&format!(r"{key}\command"), "").is_some_and(|c| ours(&c)) { continue; }
        reg_del_tree(&key)?;
        let old = reg_str(STATE, &format!("Folders{i}")).unwrap_or_default();
        if !old.is_empty() { set_command(verb, &old)?; }
    }
    let backup = i18n::reg::for_user(BACKUP, &init()?.sid);
    for (name, default, open, saved) in HANDLERS {
        let (shell, verb) = (class(&format!(r"{name}\shell"))?, format!(r"{name}\shell\open"));
        if reg_str(&backup, saved).is_none() || !reg_str(&format!(r"{}\command", class(&verb)?), "").is_some_and(|c| ours(&c)) { continue; }
        reg_del_tree(&class(&verb)?)?;
        match reg_str(&backup, default).unwrap_or_default() {
            d if d.is_empty() => { let _ = reg_del_val(&shell, ""); }
            d => reg_add_str(&shell, "", &d)?,
        }
        let old = reg_str(&backup, open).unwrap_or_default();
        if !old.is_empty() { set_command(&verb, &old)?; }
        for value in [default, open, saved] { let _ = reg_del_val(&backup, value); }
    }
    reg_del_val(STATE, SET)
}
