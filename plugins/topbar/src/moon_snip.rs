//! Screenshots and recordings are Moon Snip's: the bar only passes the capture keys and buttons on to it. Win+Shift+S reaches Moon
//! Snip by itself while it runs; the bar starts it when it does not, and gives it PrtSc.
use super::*;
use std::sync::atomic::AtomicU8;
use winrust_common::moon_snip::{EXE, exe};

const MISSING: u8 = 0;
const INSTALLED: u8 = 1;
const RUNNING: u8 = 2;
// kept by snip.rs's watcher: the keyboard hook must not look for files or processes
static STATE: AtomicU8 = AtomicU8::new(MISSING);

/// The bar's own clipper is in use after all.
pub(crate) fn builtin() -> bool {
    cfg!(test) || i18n::keeps_builtin("Screenshots")
}

pub(crate) fn watch(running: impl Fn(&str) -> bool) {
    STATE.store(if running(EXE) { RUNNING } else if exe().is_some() { INSTALLED } else { MISSING }, Relaxed);
}

/// Whether the bar takes this key press for Moon Snip. Without Moon Snip every key stays with Windows.
pub(crate) fn takes(mods: u32, vk: u32) -> bool {
    takes_in(STATE.load(Relaxed), mods, vk)
}

fn takes_in(state: u8, mods: u32, vk: u32) -> bool {
    use i18n::shortcuts::{MOD_SHIFT, MOD_WIN};
    match state {
        MISSING => false,
        _ if vk == VK_SNAPSHOT as u32 => mods == 0,
        _ => state == INSTALLED && mods == MOD_WIN | MOD_SHIFT && vk == u32::from(b'S'),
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
        unsafe { keys(&[VK_LWIN, VK_SHIFT, u16::from(b'S')]) };
    });
}

/// The settings page in place of the clipper's.
pub(crate) fn open() {
    if let Some(exe) = exe() { winrust_common::launch::executable_args(&exe, &[]); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use i18n::shortcuts::{MOD_ALT, MOD_SHIFT, MOD_WIN};

    #[test]
    fn keys_go_to_moon_snip_only_when_it_is_there() {
        let (print, s, win_shift) = (VK_SNAPSHOT as u32, u32::from(b'S'), MOD_WIN | MOD_SHIFT);
        assert!(!takes_in(MISSING, 0, print) && !takes_in(MISSING, win_shift, s));
        assert!(takes_in(INSTALLED, 0, print) && takes_in(INSTALLED, win_shift, s));
        assert!(takes_in(RUNNING, 0, print));
        assert!(!takes_in(RUNNING, win_shift, s), "Moon Snip hears this one itself");
        assert!(!takes_in(RUNNING, MOD_ALT, print) && !takes_in(INSTALLED, MOD_WIN, s));
    }
}
