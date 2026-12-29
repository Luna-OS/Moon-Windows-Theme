//! The Moon style's glass tiles: the bar itself is clear, every button and the notification area stand on a translucent tile of
//! their own (the look of the earlier Moon theme's taskbar). A tile belongs to the background: `present` fades it to its own
//! alpha and keeps icons and texts on it solid.
use super::*;

/// How much of the desktop a tile covers.
const TILE_ALPHA: f32 = 0.80;

struct Frame {
    dc: isize,
    bits: *mut u32,
    w: i32,
    h: i32,
    bg: Vec<u32>,
    alpha: Vec<u8>,
}

thread_local! {
    // a stack: asking a window for its icon can let another monitor's bar paint in between
    static FRAMES: RefCell<Vec<Frame>> = const { RefCell::new(Vec::new()) };
}

/// Whether bars drawn at `alpha` stand on tiles.
pub(crate) fn wanted(alpha: u8) -> bool {
    alpha < 255 && !vert() && style() == i18n::style::Style::Moon
}

/// From here to `end`, `fill` on `dc` makes tiles. `bg` is the bar's bare background, shown at `alpha`.
pub(crate) fn begin(dc: HDC, bits: *mut u32, cr: RECT, bg: Vec<u32>, alpha: u8) {
    let alpha = vec![alpha; bg.len()];
    FRAMES.with_borrow_mut(|f| f.push(Frame { dc: dc as isize, bits, w: cr.right, h: cr.bottom, bg, alpha }));
}

/// The background with the tiles in it, and how solid each of its pixels is.
pub(crate) fn end(dc: HDC) -> Option<(Vec<u32>, Vec<u8>)> {
    FRAMES.with_borrow_mut(|f| {
        let i = f.iter().rposition(|f| f.dc == dc as isize)?;
        let f = f.remove(i);
        Some((f.bg, f.alpha))
    })
}

/// Whether `dc` is a bar on tiles.
pub(crate) fn on(dc: HDC) -> bool {
    FRAMES.with_borrow(|f| f.iter().any(|f| f.dc == dc as isize))
}

/// The colour of a tile nothing happens on.
pub(crate) fn rest() -> u32 {
    mix(pal().bg, pal().hover, 0.45)
}

/// Draws `r` as a tile. False: `dc` is not a bar on tiles, or `r` is a mark, a line or a dot, which stay solid.
pub(super) unsafe fn fill(dc: HDC, r: RECT, c: u32, rad: i32) -> bool {
    if rad <= 0 || r.bottom - r.top < sc(20) {
        return false;
    }
    FRAMES.with_borrow_mut(|frames| {
        let Some(f) = frames.iter_mut().rev().find(|f| f.dc == dc as isize) else { return false };
        GdiFlush();
        let px = std::slice::from_raw_parts_mut(f.bits, f.bg.len());
        let rim = mix(c, pal().text, 0.16);
        let (x0, x1) = (r.left.max(0), r.right.min(f.w));
        for y in r.top.max(0)..r.bottom.min(f.h) {
            for x in x0..x1 {
                let d = inside(x as f32 + 0.5 - r.left as f32, y as f32 + 0.5 - r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32, rad as f32);
                let cover = (d + 0.5).clamp(0.0, 1.0);
                if cover <= 0.0 {
                    continue;
                }
                let i = (y * f.w + x) as usize;
                let tone = swap(mix(c, rim, (1.5 - d).clamp(0.0, 1.0)));
                // on a tile that is already there the colours blend; on the clear bar only the alpha fades at the corners
                let under = if f.alpha[i] as f32 >= 255.0 * TILE_ALPHA * 0.9 { mix(f.bg[i], tone, cover) } else { tone };
                f.bg[i] = under;
                f.alpha[i] = f.alpha[i].max((255.0 * TILE_ALPHA * cover) as u8);
                px[i] = under;
            }
        }
        true
    })
}

/// How far the point is inside a rounded rectangle of `w` x `h`; negative outside.
fn inside(x: f32, y: f32, w: f32, h: f32, rad: f32) -> f32 {
    let rad = rad.min(w / 2.0).min(h / 2.0);
    let (qx, qy) = ((x - w / 2.0).abs() - w / 2.0 + rad, (y - h / 2.0).abs() - h / 2.0 + rad);
    rad - qx.max(0.0).hypot(qy.max(0.0)) - qx.max(qy).min(0.0)
}

/// COLORREF (0x00BBGGRR) <-> the pixels of a bitmap (0x00RRGGBB).
fn swap(c: u32) -> u32 {
    (c & 0xFF) << 16 | c & 0xFF00 | c >> 16 & 0xFF
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tile_has_round_corners() {
        assert!(inside(20.0, 20.0, 40.0, 40.0, 8.0) > 15.0);
        assert!((inside(0.5, 20.0, 40.0, 40.0, 8.0) - 0.5).abs() < 0.01);
        assert!(inside(0.5, 0.5, 40.0, 40.0, 8.0) < -1.0, "the corner is cut off");
        assert!(inside(-3.0, 20.0, 40.0, 40.0, 8.0) < 0.0);
    }

    #[test]
    fn tiles_fade_the_bar_but_keep_marks_solid() {
        unsafe {
            let (w, h) = (80, 48);
            let mut px = vec![0u32; (w * h) as usize];
            let dc = 0x1234 as HDC;
            let cr = RECT { left: 0, top: 0, right: w, bottom: h };
            let tile = RECT { left: 4, top: 4, right: 44, bottom: 44 };
            assert!(!fill(dc, tile, 0x0010_2030, 8), "no frame yet");
            begin(dc, px.as_mut_ptr(), cr, vec![0; px.len()], 1);
            assert!(on(dc) && !on(0x99 as HDC));
            assert!(fill(dc, tile, 0x0010_2030, 8));
            assert!(!fill(dc, RECT { top: 40, bottom: 43, ..tile }, 0x00FF_FFFF, 3), "the running mark is not a tile");
            let (bg, alpha) = end(dc).unwrap();
            let (mid, clear) = ((24 * w + 24) as usize, (24 * w + 60) as usize);
            assert_eq!((bg[mid], px[mid], alpha[mid]), (0x0030_2010, 0x0030_2010, 204));
            assert_eq!((bg[clear], alpha[clear]), (0, 1));
            assert!(!on(dc) && end(dc).is_none());
        }
    }
}
