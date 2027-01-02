//! The window of "Delete forever + clean registry". It stands apart from the search card, which closes as soon as something
//! else is clicked: this one stays until the user closes it, so the progress and the result cannot get lost.
use crate::*;

const T_MOON: usize = 1; // redraws the moon while a job runs

#[derive(Default)]
struct Win {
    hwnd: isize,
    main: isize, // the search card
    scale: f32,
    fonts: [isize; 5],
    purge: Option<Purge>,
}

thread_local! {
    static WIN: RefCell<Win> = RefCell::new(Win::default());
    static FRAME: winrust_common::backbuf::BackBuffer = const { winrust_common::backbuf::BackBuffer::new() };
}

// As with `st`: never call Win32 from inside `f`.
fn pw<R>(f: impl FnOnce(&mut Win) -> R) -> R {
    WIN.with(|w| f(&mut w.borrow_mut()))
}

/// Opens the window for `path` and starts looking for what would go. While files are being deleted there is no second job:
/// the window that shows the first one comes to the front instead.
pub(crate) unsafe fn begin(main: HWND, path: &str) {
    hide(main);
    let old = pw(|s| s.hwnd) as HWND;
    let h = if old.is_null() { create(main) } else { old };
    if h.is_null() {
        return;
    }
    if !pw(|s| matches!(s.purge, Some(Purge::Working(_)))) {
        set(h, Purge::Scanning(path.into()));
        scan(h as isize, path.to_string());
    }
    ShowWindow(h, if IsIconic(h) != 0 { SW_RESTORE } else { SW_SHOW });
    winrust_common::fg::force(h);
}

unsafe fn create(main: HWND) -> HWND {
    static CLASS: std::sync::Once = std::sync::Once::new();
    let cls = wide("rs_purge");
    CLASS.call_once(|| {
        RegisterClassW(&WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(proc_),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: GetModuleHandleW(null()),
            hIcon: LoadIconW(null_mut(), IDI_APPLICATION),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: cls.as_ptr(),
        });
    });
    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTOPRIMARY), &mut mi);
    let wa = mi.rcWork;
    let scale = store_scroll::fit(st(|s| s.scale), (W, PANEL_H), &wa);
    let frame = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
    let mut r = RECT { left: 0, top: 0, right: (W as f32 * scale).round() as i32, bottom: (PANEL_H as f32 * scale).round() as i32 };
    AdjustWindowRectEx(&mut r, frame, 0, WS_EX_APPWINDOW);
    let (w, hgt) = (r.right - r.left, r.bottom - r.top);
    let (x, y) = (wa.left + (wa.right - wa.left - w) / 2, wa.top + (wa.bottom - wa.top - hgt) / 2);
    let h = CreateWindowExW(WS_EX_APPWINDOW, cls.as_ptr(), wide(title()).as_ptr(), frame, x, y, w, hgt, null_mut(), null_mut(), GetModuleHandleW(null()), null());
    if !h.is_null() {
        pw(|s| (s.hwnd, s.main, s.scale) = (h as isize, main as isize, scale));
        restyle(h);
    }
    h
}

/// The same words as the menu item that opens it.
fn title() -> &'static str {
    menu_labels()[8]
}

unsafe fn restyle(h: HWND) {
    let fonts = card_fonts(pw(|s| s.scale));
    drop_fonts(pw(|s| std::mem::replace(&mut s.fonts, fonts)));
    let (dark, border, caption) = (!style().light() as i32, rgb(c_border()) as i32, rgb(c_bg()) as i32);
    DwmSetWindowAttribute(h, 20, &dark as *const _ as _, 4);
    DwmSetWindowAttribute(h, 34, &border as *const _ as _, 4);
    DwmSetWindowAttribute(h, 35, &caption as *const _ as _, 4); // Windows 10 refuses the two colours: its own stay
    winrust_common::icons::apply(h, 1);
}

unsafe fn drop_fonts(fonts: [isize; 5]) {
    for f in fonts {
        if f != 0 {
            DeleteObject(f as _);
        }
    }
}

unsafe fn set(h: HWND, p: Purge) {
    if matches!(p, Purge::Scanning(_) | Purge::Working(_)) {
        SetTimer(h, T_MOON, 40, None);
    } else {
        KillTimer(h, T_MOON);
    }
    pw(|s| s.purge = Some(p));
    InvalidateRect(h, null(), 0);
}

/// News from the worker thread.
unsafe fn receive(h: HWND, p: Purge) {
    if let Purge::Done { path, .. } = &p {
        drop_result(pw(|s| s.main) as HWND, path);
    }
    set(h, p);
    if IsIconic(h) != 0 {
        FlashWindow(h, 1); // minimized: the taskbar button says that there is something to see
    }
}

/// The card may have been opened again meanwhile: what is gone leaves its list.
unsafe fn drop_result(main: HWND, path: &str) {
    if fs::symlink_metadata(path).is_ok() {
        return;
    }
    let changed = st(|s| {
        // not under an open menu or a name box: they belong to a row
        if s.run || s.menu.is_some() || s.rename.is_some() || !s.results.iter().any(|r| r == path) { return false; }
        s.results.retain(|r| r != path);
        s.sel = s.sel.min(s.results.len().saturating_sub(1));
        s.top = s.top.min(s.sel);
        s.th = target_height(s);
        true
    });
    if changed && IsWindowVisible(main) != 0 {
        start_anim(main);
    }
}

/// Whether the window may go: not while files are being deleted, or nobody would see what came of it.
fn may_close(p: Option<&Purge>) -> bool {
    !matches!(p, Some(Purge::Working(_)))
}

unsafe fn close(h: HWND) {
    if pw(|s| may_close(s.purge.as_ref())) {
        next_purge_seq(); // a search still running is called off
        DestroyWindow(h);
    } else {
        ShowWindow(h, SW_MINIMIZE);
    }
}

/// Enter / click on button `i`.
unsafe fn press(h: HWND, i: usize) {
    enum Act { Delete(String, Vec<regsweep::Hit>), Show(String), Close, Nothing }
    let act = pw(|s| match s.purge.take() {
        Some(Purge::Confirm { path, hits, .. }) if i == 1 => Act::Delete(path, hits),
        other => {
            s.purge = other;
            match &s.purge {
                Some(Purge::Done { backup: Some(b), .. }) if i == 1 => Act::Show(b.clone()),
                Some(Purge::Working(_)) | None => Act::Nothing,
                _ => Act::Close,
            }
        }
    });
    match act {
        Act::Delete(path, hits) => {
            set(h, Purge::Working(path.clone()));
            delete(h as isize, path, hits);
        }
        Act::Show(b) => winrust_common::reveal(&b),
        Act::Close => close(h),
        Act::Nothing => {}
    }
}

fn hit(lp: LPARAM) -> Option<usize> {
    let (x, y) = (lp as i16 as i32, (lp >> 16) as i16 as i32);
    pw(|s| purge_buttons(s.purge.as_ref()?, s.scale).iter().position(|&(l, t, r, b)| x >= l && x < r && y >= t && y < b))
}

/// Chooses a button with `pick` (from the chosen one and how many there are).
unsafe fn choose(h: HWND, pick: impl FnOnce(usize, usize) -> usize) {
    let changed = pw(|s| {
        let n = s.purge.as_ref().map_or(0, |p| purge_buttons(p, s.scale).len());
        let Some(Purge::Confirm { hot, .. } | Purge::Done { hot, .. }) = s.purge.as_mut() else { return false };
        let new = pick(*hot, n);
        std::mem::replace(hot, new) != new
    });
    if changed {
        InvalidateRect(h, null(), 0);
    }
}

unsafe fn paint(h: HWND) {
    let Some((scale, fonts, view)) = pw(|s| Some((s.scale, s.fonts, purge_view(s.purge.as_ref()?, s.scale)))) else {
        ValidateRect(h, null());
        return;
    };
    let mut ps: PAINTSTRUCT = zeroed();
    let dc = BeginPaint(h, &mut ps);
    let mut rc: RECT = zeroed();
    GetClientRect(h, &mut rc);
    let mem = FRAME.with(|f| f.get(dc, rc.right, rc.bottom));
    if !mem.is_null() {
        SetBkMode(mem, TRANSPARENT as i32);
        fill(mem, 0, 0, rc.right, rc.bottom, c_bg());
        draw_purge(mem, rc.right, scale, &fonts, &view);
        FRAME.with(|f| f.show(dc, &rc));
    }
    EndPaint(h, &ps);
}

unsafe extern "system" fn proc_(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if m == winrust_common::style::msg() {
        winrust_common::style::reload(); // whichever window gets it first must not paint stale
        SetWindowTextW(h, wide(title()).as_ptr());
        restyle(h);
        InvalidateRect(h, null(), 0);
        return 0;
    }
    match m {
        WM_PURGE => {
            let msg = *Box::from_raw(lp as *mut PurgeMsg);
            if let Some(p) = take_if_current(msg) {
                receive(h, p);
            }
        }
        WM_TIMER if wp == T_MOON => _ = InvalidateRect(h, null(), 0),
        WM_KEYDOWN => match wp as u16 {
            VK_ESCAPE => close(h),
            // not the Enter that chose the menu item, still held: it would answer a question nobody has read
            VK_RETURN if lp & (1 << 30) == 0 => {
                let hot = pw(|s| match &s.purge {
                    Some(Purge::Confirm { hot, .. } | Purge::Done { hot, .. }) => Some(*hot),
                    _ => None,
                });
                if let Some(i) = hot {
                    press(h, i);
                }
            }
            VK_LEFT | VK_RIGHT | VK_TAB => choose(h, |hot, n| if n > 1 { 1 - hot } else { 0 }),
            _ => {}
        },
        WM_MOUSEMOVE => {
            if let Some(i) = hit(lp) {
                choose(h, |_, _| i);
            }
        }
        WM_LBUTTONUP => {
            if let Some(i) = hit(lp) {
                press(h, i);
            }
        }
        WM_CLOSE => close(h),
        WM_ERASEBKGND => return 1,
        WM_PAINT => paint(h),
        WM_DESTROY => {
            KillTimer(h, T_MOON);
            drop_fonts(pw(std::mem::take).fonts); // the launcher keeps running: no PostQuitMessage here
        }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn done(backup: Option<String>) -> Purge {
        Purge::Done { path: r"C:\a".into(), title: String::new(), lines: Vec::new(), ok: true, backup, hot: 0 }
    }

    #[test]
    fn the_window_stays_while_files_are_being_deleted() {
        assert!(!may_close(Some(&Purge::Working(r"C:\a".into()))));
        assert!(may_close(Some(&Purge::Scanning(r"C:\a".into()))));
        assert!(may_close(Some(&done(None))));
        assert!(may_close(None));
    }

    #[test]
    fn the_buttons_lie_inside_the_window() {
        for scale in [1.0, 1.5, 2.25] {
            let (w, h) = ((W as f32 * scale).round() as i32, (PANEL_H as f32 * scale).round() as i32);
            for (p, n) in [(Purge::Scanning(String::new()), 1), (Purge::Working(String::new()), 0), (done(None), 1), (done(Some("b.reg".into())), 2)] {
                let b = purge_buttons(&p, scale);
                assert_eq!(b.len(), n);
                assert!(b.iter().all(|&(l, t, r, b)| 0 < l && l < r && r < w && 0 < t && t < b && b < h), "{b:?}");
            }
        }
    }
}
