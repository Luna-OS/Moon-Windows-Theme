//! topbar: fills the Alt+Tab grid. The previews and the icons the bar already has are there at once. The card-size icons come
//! one card per message: a slow one (a busy window, a Store icon not loaded yet) then holds up neither the first picture of
//! the grid, nor the next Tab, nor the release of Alt.

use super::*;

pub(super) const SW_LOAD: u32 = WM_APP + 54; // the card-size icon of card wp of the layout lp

thread_local! {
    static SW_ERA: Cell<(isize, u64)> = const { Cell::new((0, 0)) }; // number of the layout being filled, and since when
}

/// The cards were laid out anew: previews now, the slower icons from the first card on.
pub(super) unsafe fn start(sw: HWND) {
    let era = SW_ERA.get().0 + 1;
    SW_ERA.set((era, now_ms()));
    let wins = SW.with_borrow(|(v, _)| v.clone());
    let rects = SW_CARDS.with_borrow(|(r, _)| r.clone());
    let ids = thumbs::first_cards(sw, &wins, &rects);
    SW_CARDS.with_borrow_mut(|(_, old)| *old = ids);
    PostMessageW(sw, SW_LOAD, 0, era);
}

/// The grid closed: what is still on its way belongs to no card.
pub(super) fn stop() { SW_ERA.set((SW_ERA.get().0 + 1, 0)); }

pub(super) unsafe fn card(sw: HWND, k: usize, era: isize) {
    let current = || SW_ERA.get().0 == era;
    let Some(w) = SW.with_borrow(|(v, _)| v.get(k).copied()).filter(|_| current()) else { return };
    if !thumbs::card_size_icon(sw, k, w, current) { return; }
    invalidate_sw_cards(sw, &[Some(k)]);
    if now_ms().saturating_sub(SW_ERA.get().1) > 50 { UpdateWindow(sw); } // slow: show what there is, a paint would wait for the last card
    PostMessageW(sw, SW_LOAD, k + 1, era);
}
