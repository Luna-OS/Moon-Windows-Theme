//! Which monitor's bar a window belongs to.
use super::*;

/// A monitor's identity that survives display changes and bar moves: the origin of its rectangle in virtual-screen
/// coordinates (unlike HMONITOR, which Windows may re-create). 0 marks the main bar's entries in `by_monitor`, so a
/// monitor sitting at the origin (the primary one, when the bar is elsewhere) gets a value of its own.
/// Always in real pixels, as `second::has_bar` compares them: the bar itself is only system aware and sees a monitor of
/// another scale at another place.
pub(crate) unsafe fn mon_id(mon: HMONITOR) -> isize {
    let _aware = tiler::Aware::new();
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(mon, &mut mi) == 0 {
        return 0;
    }
    let id = ((mi.rcMonitor.left as i64) << 32 | (mi.rcMonitor.top as i64 & 0xffff_ffff)) as isize;
    if id == 0 { isize::MIN + 1 } else { id }
}

/// The main bar's monitor. Asked by geometry, never by the bar window's current monitor: a bar that slides away (fullscreen,
/// auto-hide) can end up at the other monitor's edge, which made the secondary bar think it had no windows (pins only).
pub(super) unsafe fn main_id() -> isize {
    mon_id(crate::barmon::hmon())
}

/// The monitor whose bar shows `w`: its own, or the main bar's on a display without a taskbar.
pub(super) unsafe fn bar_of(w: HWND, main: isize) -> isize {
    match mon_id(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST)) {
        m if m == main || second::has_bar(m) => m,
        _ => main,
    }
}

/// Has a window gone to another monitor since the buttons were built? Nothing reports that: asked once a second.
pub(crate) unsafe fn strayed() -> bool {
    if !own_monitor() || !second::enabled() || !second::any() { return false; }
    let main = main_id();
    BTNS.with_borrow(|btns| btns.iter().any(|b| {
        let at = if b.mon == 0 { main } else { b.mon };
        b.wins.iter().any(|&w| IsWindow(w) != 0 && bar_of(w, main) != at)
    }))
}
