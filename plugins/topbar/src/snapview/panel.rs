//! Moon Snap: a small panel of arrangements that opens under the pointer when a window is dragged to the top of the screen, in
//! place of Windows' own snap bar. Dropped on a place in a picture the window goes there; with Shift held the windows
//! used last fill the other places. Nothing here takes input: the drag's own timer tells it where the pointer is.
use super::*;
use super::layouts::{COUNT, Panel, part, zones};
use super::overlay::Pmv2;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE, VK_SHIFT};

/// Opacity of the open panel, and how much of it comes with every tick.
const FULL: u8 = 246;
const STEP: u8 = 41;

/// What the picture shows: the place under the pointer and whether Shift is held.
type Look = (Option<(usize, usize)>, bool);

thread_local! {
    static WINDOW: Cell<HWND> = const { Cell::new(null_mut()) };
    /// Kept after the drag's end: the drop still asks. `start` resets it.
    static OPEN: Cell<Option<Panel>> = const { Cell::new(None) };
    static LOOK: Cell<Look> = const { Cell::new((None, false)) };
    static ALPHA_NOW: Cell<u8> = const { Cell::new(0) };
    /// The dragged window's icon, then those of the windows Shift would place.
    static ICONS: RefCell<Vec<HICON>> = const { RefCell::new(Vec::new()) };
    static OTHERS: RefCell<Vec<HWND>> = const { RefCell::new(Vec::new()) };
}

pub(crate) fn enabled() -> bool {
    crate::opt(crate::Opt::NoMoonSnap) == 0 && !super::window::drag_snap_off()
}

/// Windows' own snap bar is there exactly while ours is not. The installer switched it off and gives the old value back.
pub(crate) fn sync_windows_bar() {
    unsafe { docking(true) };
    const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
    let want = u32::from(!enabled());
    if i18n::reg::get_dword(KEY, "EnableSnapBar").unwrap_or(1) != want {
        i18n::reg::set_dword(KEY, "EnableSnapBar", want);
        announce();
    }
}

/// Explorer reads the value again only when told, as Settings tells it: without this its bar stays until the next sign-in.
pub(crate) fn announce() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE};
    std::thread::spawn(|| {
        let what = wide("TraySettings");
        unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, what.as_ptr() as isize, SMTO_ABORTIFHUNG, 1000, null_mut()) };
    });
}

/// Is this Explorer's snap bar: at the top of the monitor and not all of it? Its size differs between versions and scales.
fn is_windows_bar(r: Rt, monitor: Rt) -> bool {
    let middle = (r.0 + r.2) / 2;
    (r.1 - monitor.1).abs() <= 2 && middle >= monitor.0 && middle < monitor.2 && (r.3 - r.1) * 10 < (monitor.3 - monitor.1) * 9
}

/// Explorer goes on showing its bar until the next sign-in, whatever `EnableSnapBar` says: it is hidden during the drag.
/// Task View and Alt+Tab use such windows too, but never while a window is dragged.
unsafe fn hide_windows_bar(monitor: Rt) {
    for name in ["XamlExplorerHostIslandWindow", "XamlExplorerHostIslandWindow_WASDK", "Xaml_WindowedPopupClass"] {
        let class = wide(name);
        let mut w = null_mut();
        loop {
            w = FindWindowExW(null_mut(), w, class.as_ptr(), null());
            if w.is_null() { break; }
            let mut r = RECT::default();
            if IsWindowVisible(w) != 0 && GetWindowRect(w, &mut r) != 0 && is_windows_bar(t(r), monitor) { ShowWindowAsync(w, SW_HIDE); }
        }
    }
}

/// Windows' own docking of a dragged window, and its snap bar with it: off while Moon Snap does both, for this session only.
/// `ours` false gives back what the user has set.
pub(crate) unsafe fn docking(ours: bool) {
    let user = i18n::reg::get_text(r"HKCU\Control Panel\Desktop", "DockMoving").is_none_or(|v| v != "0");
    let on = !(ours && enabled()) && user;
    SystemParametersInfoW(SPI_SETDOCKMOVING, u32::from(on), usize::from(on) as _, 0);
}

#[cfg(test)]
#[test]
fn only_a_strip_at_the_top_is_the_windows_bar() {
    let m = (0, 0, 1920, 1080);
    assert!(is_windows_bar((0, 0, 1920, 360), m) && is_windows_bar((0, 0, 1920, 640), m) && is_windows_bar((500, 1, 1400, 120), m));
    assert!(!is_windows_bar(m, m), "Task View");
    assert!(!is_windows_bar((400, 300, 1500, 700), m), "Alt+Tab");
    assert!(!is_windows_bar((1920, 0, 3840, 360), m), "another monitor's");
}

fn held(key: u16) -> bool {
    unsafe { GetAsyncKeyState(i32::from(key)) < 0 }
}

/// A new drag: nothing is open and nothing chosen.
pub(super) fn reset() {
    hide();
    OPEN.set(None);
}

pub(super) fn hide() {
    let p = WINDOW.get();
    if !p.is_null() && ALPHA_NOW.replace(0) != 0 {
        unsafe { ShowWindow(p, SW_HIDE) };
    }
}

/// One tick of the drag of `w` with the pointer at `pt`. Some: the panel is open, with the place on the screen that is chosen.
/// `can_snap` is asked only when the pointer calls the panel.
pub(super) unsafe fn track(w: HWND, pt: POINT, m: cache::MonitorSnap, can_snap: impl FnOnce() -> bool) -> Option<Option<RECT>> {
    if !enabled() || crate::tiler::on() { return None; }
    if m.contains(pt) && pt.y < m.monitor.1 + (m.monitor.3 - m.monitor.1) / 3 { hide_windows_bar(m.monitor); }
    let open = match OPEN.get().filter(|p| ALPHA_NOW.get() != 0 && p.keeps(pt.x, pt.y)) {
        Some(p) => p,
        None => {
            hide();
            OPEN.set(None);
            if !m.contains(pt) || !Panel::calls(pt.y, m.work, m.dpi) || !can_snap() { return None; }
            let p = Panel::under(pt.x, m.monitor, m.work, m.dpi)?;
            gather(w, m);
            OPEN.set(Some(p));
            p
        }
    };
    let look = (open.hit(pt.x, pt.y), held(VK_SHIFT));
    show(open, look);
    Some(look.0.map(|at| rect(open.target(at))))
}

/// Where the drop goes, from the panel that was open at the drag's end. Esc ends a drag too: then nowhere.
pub(super) fn dropped(pt: POINT) -> Option<RECT> {
    let p = OPEN.get()?;
    let at = p.hit(pt.x, pt.y).filter(|_| !held(VK_ESCAPE));
    LOOK.set((at, held(VK_SHIFT)));
    at.map(|at| rect(p.target(at)))
}

/// After the dropped window: with Shift held the windows used last take the other places.
pub(crate) unsafe fn fill_rest() {
    let (Some(p), (Some(at), true)) = (OPEN.take(), LOOK.get()) else { return };
    let places = p.others(at).into_iter().map(|z| p.target((at.0, z)));
    for (w, to) in OTHERS.take().into_iter().zip(places) {
        if IsWindow(w) == 0 || IsHungAppWindow(w) != 0 { continue; }
        if IsZoomed(w) != 0 { ShowWindow(w, SW_RESTORE); }
        crate::unsnap::remember(w, rect(to));
        crate::tiler::put_inside(w, to.into());
    }
}

fn rect(r: Rt) -> RECT {
    RECT { left: r.0, top: r.1, right: r.2, bottom: r.3 }
}

/// The other resizable windows on the monitor, front first, and all icons.
unsafe fn gather(w: HWND, m: cache::MonitorSnap) {
    let here = MonitorFromPoint(POINT { x: m.monitor.0, y: m.monitor.1 }, MONITOR_DEFAULTTONEAREST);
    let others: Vec<HWND> = crate::arrange::collect().into_iter()
        .filter(|&o| o != w && GetWindowLongW(o, GWL_STYLE) as u32 & WS_THICKFRAME != 0 && MonitorFromWindow(o, MONITOR_DEFAULTTONEAREST) == here)
        .take(3).collect();
    ICONS.set(std::iter::once(w).chain(others.iter().copied()).map(|h| crate::icon_of(h)).collect());
    OTHERS.set(others);
}

unsafe fn window() -> HWND {
    let p = WINDOW.get();
    if !p.is_null() && IsWindow(p) != 0 { return p; }
    let cls = wide("moonshell_snap_panel");
    let wc = WNDCLASSW { lpfnWndProc: Some(proc_), hInstance: GetModuleHandleW(null()), lpszClassName: cls.as_ptr(), ..zeroed() };
    RegisterClassW(&wc);
    let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
    let p = CreateWindowExW(ex, cls.as_ptr(), null(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), wc.hInstance, null());
    if !p.is_null() {
        let round = DWMWCP_ROUND;
        DwmSetWindowAttribute(p, DWMWA_WINDOW_CORNER_PREFERENCE as u32, &round as *const _ as *const _, size_of::<i32>() as u32);
    }
    WINDOW.set(p);
    p
}

unsafe fn show(open: Panel, look: Look) {
    let _pm = Pmv2::enter();
    let p = window();
    if p.is_null() { return; }
    let (r, alpha) = (open.rect, ALPHA_NOW.get());
    if LOOK.replace(look) != look || alpha == 0 { InvalidateRect(p, null(), 0); }
    if alpha < FULL {
        let next = if i18n::motion::enabled() { alpha.saturating_add(STEP).min(FULL) } else { FULL };
        ALPHA_NOW.set(next);
        SetLayeredWindowAttributes(p, 0, next, LWA_ALPHA);
    }
    if alpha == 0 {
        SetWindowPos(p, HWND_TOPMOST, r.0, r.1, r.2 - r.0, r.3 - r.1, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
}

unsafe fn paint(h: HWND) {
    let mut ps: PAINTSTRUCT = zeroed();
    let screen = BeginPaint(h, &mut ps);
    if let Some(p) = OPEN.get() {
        let (w, high) = (p.rect.2 - p.rect.0, p.rect.3 - p.rect.1);
        let dc = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, w, high);
        let old = SelectObject(dc, bmp as _);
        draw(dc, Panel { rect: (0, 0, w, high), ..p }, LOOK.get());
        BitBlt(screen, 0, 0, w, high, dc, 0, 0, SRCCOPY);
        SelectObject(dc, old);
        DeleteObject(bmp as _);
        DeleteDC(dc);
    }
    EndPaint(h, &ps);
}

/// The panel with its corner at 0,0.
unsafe fn draw(dc: HDC, p: Panel, (hot, shift): Look) {
    let s = |v: i32| v * p.dpi / 96;
    let c = pal();
    let all = rect(p.rect);
    let ground = CreateSolidBrush(c.bg);
    FillRect(dc, &all, ground);
    DeleteObject(ground as _);
    i18n::style::backdrop(dc, all, p.dpi as f32 / 96.0);
    let icons = ICONS.with_borrow(|v| v.clone());
    for i in 0..COUNT {
        let others = hot.filter(|at| at.0 == i && shift).map(|at| p.others(at)).unwrap_or_default();
        for (z, zone) in zones(i, p.portrait()).into_iter().enumerate() {
            let r = inset(rect(part(p.card(i), zone)), s(1).max(1));
            let mine = hot == Some((i, z));
            let icon = if mine { icons.first() } else { others.iter().position(|&k| k == z).and_then(|k| icons.get(k + 1)) };
            let near = hot.is_some_and(|at| at.0 == i);
            let base = if mine { c.accent } else if icon.is_some() { mix(c.active, c.accent, 0.45) } else { mix(if near { c.active } else { c.hover }, c.text, 0.1) };
            crate::fill(dc, r, mix(base, c.text, 0.22), s(8));
            crate::fill(dc, inset(r, 1), base, s(7));
            if let Some(&icon) = icon.filter(|i| !i.is_null()) {
                let d = s(20).min(r.right - r.left - 2).min(r.bottom - r.top - 2);
                DrawIconEx(dc, (r.left + r.right - d) / 2, (r.top + r.bottom - d) / 2, icon, d, d, 0, null_mut(), DI_NORMAL);
            }
        }
    }
    let font = CreateFontW(-s(12), 0, 0, 0, 500, 0, 0, 0, 1, 0, 0, 5, 0, wide(ui_face()).as_ptr());
    let old = SelectObject(dc, font as _);
    SetBkMode(dc, TRANSPARENT as _);
    let hint = t!("Shift: разложить и остальные окна", "Shift: arrange the other windows too", de: "Umschalt: die anderen Fenster gleich mit anordnen", es: "Mayús: organizar también las demás ventanas", fr: "Maj : disposer aussi les autres fenêtres", pt: "Shift: organizar também as outras janelas", pl: "Shift: rozmieść też pozostałe okna", tr: "Shift: diğer pencereleri de yerleştir", uk: "Shift: розкласти й решту вікон", ja: "Shift: ほかのウィンドウも並べる", zh: "Shift：同时排列其他窗口", tw: "Shift：同時排列其他視窗", ko: "Shift: 다른 창도 함께 배치", ar: "Shift: ترتيب النوافذ الأخرى أيضًا");
    let line = RECT { left: s(12), top: p.card(0).3 + s(6), right: all.right - s(12), bottom: all.bottom - s(6) };
    crate::text(dc, hint, line, if shift { c.accent } else { c.dim }, DT_CENTER);
    SelectObject(dc, old);
    DeleteObject(font as _);
}

unsafe extern "system" fn proc_(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_PAINT => { paint(h); 0 }
        WM_ERASEBKGND => 1,
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        _ => DefWindowProcW(h, m, wp, lp),
    }
}
