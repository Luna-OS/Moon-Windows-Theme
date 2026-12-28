//! Screenshots and recordings are Moon Snip's: the bar only passes the capture keys and buttons on to it. Win+Shift+S reaches Moon
//! Snip by itself while it runs; the bar starts it when it does not, and gives it PrtSc.
use super::*;
use std::sync::atomic::AtomicU8;
use winrust_common::moon_snip::{EXE, exe, history, keys as snip_keys, newest};

const MISSING: u8 = 0;
const INSTALLED: u8 = 1;
const RUNNING: u8 = 2;
// kept by snip.rs's watcher: the keyboard hook must not look for files or processes
static STATE: AtomicU8 = AtomicU8::new(MISSING);
/// Moon Snip listens for Win+Shift+S itself (its own setting).
static HEARS: AtomicBool = AtomicBool::new(true);

/// The bar's own clipper is in use after all.
pub(crate) fn builtin() -> bool {
    cfg!(test) || i18n::keeps_builtin("Screenshots")
}

/// Every ten seconds. Moon Snip is started with the bar, once: whoever closes it later gets it back with the next capture.
pub(crate) fn watch(running: impl Fn(&str) -> bool) {
    static ROUND: AtomicU8 = AtomicU8::new(0);
    let state = if running(EXE) { RUNNING } else if exe().is_some() { INSTALLED } else { MISSING };
    STATE.store(state, Relaxed);
    HEARS.store(snip_keys().win_shift_s, Relaxed);
    if builtin() { return; }
    match ROUND.load(Relaxed) {
        0 => { thread::spawn(watch_history); }
        // not in the first round: at sign-in its own autostart may still be on the way
        2 if state == INSTALLED => { if let Some(exe) = exe() { winrust_common::launch::executable_args(&exe, &["--hidden"]); } }
        _ => {}
    }
    ROUND.store(ROUND.load(Relaxed).saturating_add(1), Relaxed);
}

/// Tells the bar about every new picture in Moon Snip's history.
fn watch_history() {
    use windows_sys::Win32::{Foundation::{INVALID_HANDLE_VALUE, WAIT_OBJECT_0}, Storage::FileSystem::{FILE_NOTIFY_CHANGE_FILE_NAME, FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification}, System::Threading::{INFINITE, WaitForSingleObject}};
    let Some(dir) = history() else { return };
    let mut last = newest(&dir);
    loop {
        let h = unsafe { FindFirstChangeNotificationW(wide(&dir.to_string_lossy()).as_ptr(), 0, FILE_NOTIFY_CHANGE_FILE_NAME) };
        if h == INVALID_HANDLE_VALUE {
            thread::sleep(std::time::Duration::from_secs(10)); // no capture yet, so no folder
            continue;
        }
        loop {
            let now = newest(&dir);
            if now > last {
                thread::sleep(std::time::Duration::from_millis(300)); // the picture is written after its name appears
                unsafe { PostMessageW(BAR.load(Relaxed) as HWND, SNIP, NEW_SHOT, 0) };
            }
            last = now;
            if unsafe { WaitForSingleObject(h, INFINITE) != WAIT_OBJECT_0 || FindNextChangeNotification(h) == 0 } { break; }
        }
        unsafe { FindCloseChangeNotification(h) };
        thread::sleep(std::time::Duration::from_secs(10));
    }
}

/// `SNIP`'s wParam for a new picture of Moon Snip.
pub(crate) const NEW_SHOT: usize = 16;

/// The newest picture, for the bar's card.
pub(crate) fn last_shot() -> Option<PathBuf> {
    newest(&history()?)
}

/// Whether the picture is one of Moon Snip's: it is edited there.
pub(crate) fn owns(file: &std::path::Path) -> bool {
    !builtin() && file.parent().map(PathBuf::from) == history()
}

/// Whether the bar takes this key press for Moon Snip. Without Moon Snip every key stays with Windows.
pub(crate) fn takes(mods: u32, vk: u32) -> bool {
    takes_in(STATE.load(Relaxed), HEARS.load(Relaxed), mods, vk)
}

fn takes_in(state: u8, hears: bool, mods: u32, vk: u32) -> bool {
    use i18n::shortcuts::{MOD_SHIFT, MOD_WIN};
    match state {
        MISSING => false,
        _ if vk == VK_SNAPSHOT as u32 => mods == 0,
        _ => (state == INSTALLED || !hears) && mods == MOD_WIN | MOD_SHIFT && vk == u32::from(b'S'),
    }
}

/// Opens Moon Snip's selection, starting it first when needed.
pub(crate) fn capture() {
    static BUSY: AtomicBool = AtomicBool::new(false);
    crate::shared::spawn_one(&BUSY, || {
        let Some(exe) = exe() else { return };
        if STATE.load(Relaxed) != RUNNING {
            if !winrust_common::launch::executable_args(&exe, &["--hidden"]) { return; }
            let up = (0..40).any(|_| {
                thread::sleep(std::time::Duration::from_millis(250));
                winrust_common::proc::list().iter().any(|(_, n)| n.eq_ignore_ascii_case(EXE))
            });
            if !up { return; }
            thread::sleep(std::time::Duration::from_millis(1500)); // its keyboard hook comes a moment after the process
            STATE.store(RUNNING, Relaxed);
        }
        let set = snip_keys();
        let chord = if set.win_shift_s { vec![VK_LWIN, VK_SHIFT, u16::from(b'S')] } else { chord(&set.region) };
        unsafe { keys(&chord) };
    });
}

/// The keys of a shortcut as Moon Snip writes it, in the order they go down. Empty for one that is off or unknown.
fn chord(text: &str) -> Vec<u16> {
    use i18n::shortcuts::{MOD_ALT, MOD_CONTROL, MOD_SHIFT, MOD_WIN, Shortcut};
    let Some(s) = Shortcut::parse(text, true).filter(|s| !s.is_none()) else { return vec![] };
    let mods = [(MOD_WIN, VK_LWIN), (MOD_CONTROL, VK_CONTROL), (MOD_ALT, VK_MENU), (MOD_SHIFT, VK_SHIFT)];
    mods.into_iter().filter(|(m, _)| s.mods & m != 0).map(|(_, k)| k).chain([s.vk as u16]).collect()
}

/// The settings page in place of the clipper's.
pub(crate) fn open() -> bool {
    exe().is_some_and(|exe| winrust_common::launch::executable_args(&exe, &[]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use i18n::shortcuts::{MOD_ALT, MOD_SHIFT, MOD_WIN};

    #[test]
    fn keys_go_to_moon_snip_only_when_it_is_there() {
        let (print, s, win_shift) = (VK_SNAPSHOT as u32, u32::from(b'S'), MOD_WIN | MOD_SHIFT);
        assert!(!takes_in(MISSING, true, 0, print) && !takes_in(MISSING, false, win_shift, s));
        assert!(takes_in(INSTALLED, true, 0, print) && takes_in(INSTALLED, true, win_shift, s));
        assert!(takes_in(RUNNING, true, 0, print));
        assert!(!takes_in(RUNNING, true, win_shift, s), "Moon Snip hears this one itself");
        assert!(takes_in(RUNNING, false, win_shift, s), "it was told not to");
        assert!(!takes_in(RUNNING, true, MOD_ALT, print) && !takes_in(INSTALLED, true, MOD_WIN, s));
    }

    #[test]
    fn its_shortcut_becomes_keys() {
        assert_eq!(chord("Ctrl+Shift+S"), [VK_CONTROL, VK_SHIFT, u16::from(b'S')]);
        assert!(chord("").is_empty() && chord("none").is_empty());
    }
}
