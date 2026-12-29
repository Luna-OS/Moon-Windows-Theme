//! What stands in the way of Moon Shell's parts: Windows' Snipping Tool beside Moon Snip, and Windhawk's "Translucent Windows", which
//! the earlier Moon theme recommended and which makes programs like Argus see-through.
use super::look::Saved;
use crate::*;
use windows_sys::Win32::System::Registry::REG_SZ;

const SKETCH: &str = "Microsoft.ScreenSketch";
const PRTSC: &str = "PrintScreenKeyForSnippingEnabled";
/// Values under Moon Snip's state key: what PrtSc was set to (`UNSET`: nothing), and that the Snipping Tool was removed by us.
const PRTSC_OLD: &str = "PrtScOld";
const REMOVED: &str = "SnippingToolRemoved";
const UNSET: u32 = u32::MAX;

fn keyboard() -> Result<String, String> {
    Ok(i18n::reg::for_user(r"HKCU\Control Panel\Keyboard", &init()?.sid))
}

fn ps(script: &str) -> Result<String, String> {
    out("powershell", &["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", script])
}

/// Takes the Snipping Tool off the user's account and PrtSc away from it. `state`: where the way back is kept.
pub(crate) fn snipping_off(state: &str) -> Result<(), String> {
    let kb = keyboard()?;
    if reg_dword(state, PRTSC_OLD).is_none() {
        reg_add_dword(state, PRTSC_OLD, reg_dword(&kb, PRTSC).unwrap_or(UNSET))?;
    }
    reg_add_dword(&kb, PRTSC, 0)?;
    let sid = &init()?.sid;
    let said = ps(&format!(
        "$ErrorActionPreference='Stop'; $p = Get-AppxPackage -User '{sid}' -Name {SKETCH}; \
         if ($p) {{ Stop-Process -Name SnippingTool,ScreenClippingHost -Force -ErrorAction SilentlyContinue; $p | Remove-AppxPackage -User '{sid}'; 'removed' }}"
    ))?;
    if said.contains("removed") { reg_add_dword(state, REMOVED, 1)?; }
    Ok(())
}

/// Windows keeps the package of an app it came with; if not, the Store has it.
pub(crate) fn snipping_back(state: &str) -> Result<(), String> {
    if let Some(old) = reg_dword(state, PRTSC_OLD) {
        let kb = keyboard()?;
        if old == UNSET { reg_del_val(&kb, PRTSC)? } else { reg_add_dword(&kb, PRTSC, old)? }
    }
    if reg_dword(state, REMOVED) != Some(1) { return Ok(()); }
    ps(&format!(
        "$ErrorActionPreference='Stop'; try {{ Add-AppxPackage -RegisterByFamilyName -MainPackage {SKETCH}_8wekyb3d8bbwe }} \
         catch {{ winget install --id 9MZ95KL8MR0L --source msstore --silent --accept-package-agreements --accept-source-agreements; if ($LASTEXITCODE) {{ throw 'winget' }} }}"
    )).map(|_| ()).map_err(|e| {
        tf!("«Ножницы» не вернулись, установите их из Microsoft Store: {e}", "the Snipping Tool did not come back, get it from the Microsoft Store: {e}", de: "das Snipping Tool kam nicht zurück, du bekommst es im Microsoft Store: {e}")
    })
}

/// Windows' own snap bar at the top of the screen goes while the bar shows Moon Snap there. The bar itself switches it later
/// with its settings (topbar: snapview/panel.rs).
pub(crate) fn snap_bar_off() -> Result<(), String> {
    let set = |name: &str| user_roaming_appdata().and_then(|d| fs::read_to_string(d.join(name)).ok()).is_some_and(|s| s.trim() == "1");
    if ["topbar-no-moon-snap.txt", "topbar-no-drag-snap.txt", "topbar-win-snap.txt"].into_iter().any(set) { return Ok(()); }
    let key = i18n::reg::for_user(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", &init()?.sid);
    snap_journal()?.set_reg(&key, "EnableSnapBar", "REG_DWORD", "0")
}

pub(crate) fn snap_bar_back() -> Result<(), String> {
    let on = keyboard()?.replace(r"\Keyboard", r"\Desktop");
    if reg_str(&on, "DockMoving").as_deref() != Some("0") {
        // the bar switches this off for the session while Moon Snap runs, and may have been killed
        unsafe { SystemParametersInfoW(SPI_SETDOCKMOVING, 1, 1 as _, 0) };
    }
    let j = snap_journal()?;
    j.give_back()?;
    j.finish_if(true);
    Ok(())
}

fn snap_journal() -> Result<Journal, String> {
    Journal::open("moon-snap", Vec::new)
}

/// Switches "Translucent Windows" off where it carries the earlier Moon theme's settings. With settings of the user's own it stays,
/// only Argus is left out: its window has no background of its own under the mod. Comes back with Moon Look's other values.
pub(crate) fn windhawk_off() -> Result<(), String> {
    let key = format!(r"{}\Engine\Mods\translucent-windows", windhawk_key()?);
    if !i18n::reg::exists(&key, None) || reg_dword(&key, "Disabled") == Some(1) { return Ok(()); }
    let texts = i18n::reg::values(&format!(r"{key}\Settings")).into_iter().filter_map(|(_, ty, data)| i18n::reg::text(ty, &data)).collect::<Vec<_>>();
    let mut s = Saved::read();
    if texts.iter().any(|t| moon_colour(t)) {
        s.dword(&key, "Disabled", 1)
    } else if let Some(list) = with_argus(&reg_str(&key, "ExcludeCustom").unwrap_or_default()) {
        s.text(&key, "ExcludeCustom", REG_SZ, &list)
    } else {
        Ok(())
    }
}

/// The key an installed Windhawk names in its ini file.
fn windhawk_key() -> Result<String, String> {
    let ini = fs::read(program_files().join(r"Windhawk\windhawk.ini")).unwrap_or_default();
    let key = registry_key(&ini).unwrap_or_else(|| r"HKLM\SOFTWARE\Windhawk".into());
    Ok(i18n::reg::for_user(&key, &init()?.sid))
}

fn registry_key(ini: &[u8]) -> Option<String> {
    let text = match ini.strip_prefix(&[0xFF, 0xFE]) {
        Some(wide) => String::from_utf16_lossy(&wide.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        None => String::from_utf8_lossy(ini).into_owned(),
    };
    let key = text.lines().filter_map(|l| l.split_once('=')).find(|(name, _)| name.trim() == "RegistryKey")?.1.trim().to_string();
    Some(key.replace("HKEY_LOCAL_MACHINE", "HKLM").replace("HKEY_CURRENT_USER", "HKCU"))
}

fn moon_colour(value: &str) -> bool {
    ["130F28", "1A1535", "8E7CFF", "B8ABFF"].iter().any(|c| value.contains(c))
}

/// The mod's list of excluded programs with Argus in it, or `None` when it is there already.
fn with_argus(list: &str) -> Option<String> {
    if list.to_ascii_lowercase().contains("argus") { return None; }
    Some(if list.is_empty() { "*argus*.exe".into() } else { format!("{list}|*argus*.exe") })
}
