//! Windows that do not get as small as the place Moon Snap gives them: they stay on their monitor all the same.
use super::*;
use super::layout::Rect;
use windows_sys::Win32::Graphics::Gdi::MonitorFromRect;

/// `to`, or as much further left and up as a window of at least `size` needs to stay within `work`. A place that reaches past
/// `work` itself (the invisible borders of a window do) may go on doing so.
pub(super) fn kept_in(to: Rect, size: [i32; 2], work: Rect) -> Rect {
    let axis = |i: usize| {
        let len = size[i].max(to[i + 2] - to[i]);
        let start = to[i].min(to[i + 2].max(work[i + 2]) - len).max(to[i].min(work[i]));
        (start, start + len)
    };
    let (x, y) = (axis(0), axis(1));
    [x.0, y.0, x.1, y.1]
}

/// The smallest size `w` says it takes; 0 when it does not answer. A window that ignores the monitor's scale may answer in
/// other pixels: `anim` looks again once the window has landed.
unsafe fn min_size(w: HWND) -> [i32; 2] {
    let mut info: MINMAXINFO = zeroed();
    let mut out = 0;
    if SendMessageTimeoutW(w, WM_GETMINMAXINFO, 0, &mut info as *mut _ as LPARAM, SMTO_ABORTIFHUNG, 60, &mut out) == 0 { return [0; 2]; }
    [info.ptMinTrackSize.x, info.ptMinTrackSize.y]
}

/// As `put`, for a window dropped on a place: one that cannot get that small grows into the monitor, not onto the next one.
pub(crate) unsafe fn put_inside(w: HWND, to: Rect) {
    let Some(outer) = framed_to(w, to) else { return };
    let r = RECT { left: to[0], top: to[1], right: to[2], bottom: to[3] };
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..zeroed() };
    if GetMonitorInfoW(MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 { return put(w, to); }
    let work = [mi.rcWork.left, mi.rcWork.top, mi.rcWork.right, mi.rcWork.bottom];
    super::anim::glide_inside(w, kept_in(outer, min_size(w), work), (outer, work));
}

#[cfg(test)]
mod tests {
    use super::kept_in;

    const WORK: [i32; 4] = [0, 48, 1920, 1080];

    #[test]
    fn a_window_too_large_for_its_place_stays_on_the_monitor() {
        // the right third, for a window of at least 680
        assert_eq!(kept_in([1280, 48, 1920, 1080], [680, 440], WORK), [1240, 48, 1920, 1080]);
        // the bottom right quarter
        assert_eq!(kept_in([960, 564, 1920, 1080], [1000, 700], WORK), [920, 380, 1920, 1080]);
        // on the left and in the middle there is room to the right
        assert_eq!(kept_in([0, 48, 480, 1080], [680, 440], WORK), [0, 48, 680, 1080]);
        // larger than the monitor: the title bar's start stays in sight
        assert_eq!(kept_in([1280, 48, 1920, 1080], [2500, 440], WORK), [0, 48, 2500, 1080]);
    }

    #[test]
    fn one_that_fits_goes_where_it_was_sent() {
        let bordered = [1273, 48, 1927, 1087];
        assert_eq!(kept_in(bordered, [300, 200], WORK), bordered);
        assert_eq!(kept_in(bordered, [0, 0], WORK), bordered);
        // a monitor on the left of the main one
        assert_eq!(kept_in([-640, 0, 0, 1040], [700, 0], [-1920, 0, 0, 1040]), [-700, 0, 0, 1040]);
    }
}
