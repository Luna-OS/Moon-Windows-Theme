//! Moon Snap's arrangements and where its panel and their pictures go: pure geometry, no Win32 calls.
use super::Rt;

/// A place in an arrangement, in twelfths of the work area.
type Zone = [i32; 4];

const WIDE: [&[Zone]; 7] = [
    &[[0, 0, 6, 12], [6, 0, 12, 12]],
    &[[0, 0, 8, 12], [8, 0, 12, 12]],
    &[[0, 0, 4, 12], [4, 0, 12, 12]],
    &[[0, 0, 6, 12], [6, 0, 12, 6], [6, 6, 12, 12]],
    &[[0, 0, 6, 6], [6, 0, 12, 6], [0, 6, 6, 12], [6, 6, 12, 12]],
    &[[0, 0, 4, 12], [4, 0, 8, 12], [8, 0, 12, 12]],
    &[[0, 0, 3, 12], [3, 0, 9, 12], [9, 0, 12, 12]],
];

/// How many arrangements the panel shows.
pub(super) const COUNT: usize = WIDE.len();

/// The places of arrangement `i`; a portrait monitor gets them lying on their side.
pub(super) fn zones(i: usize, portrait: bool) -> Vec<Zone> {
    WIDE[i].iter().map(|&[l, t, r, b]| if portrait { [t, l, b, r] } else { [l, t, r, b] }).collect()
}

/// `zone` of `area`. Neighbours share their edge to the pixel.
pub(super) fn part(area: Rt, [l, t, r, b]: Zone) -> Rt {
    let x = |v: i32| area.0 + (area.2 - area.0) * v / 12;
    let y = |v: i32| area.1 + (area.3 - area.1) * v / 12;
    (x(l), y(t), x(r), y(b))
}

fn has(r: Rt, x: i32, y: i32) -> bool {
    x >= r.0 && x < r.2 && y >= r.1 && y < r.3
}

const PAD: i32 = 12;
const GAP: i32 = 10;
const CARD: (i32, i32) = (92, 58);
/// The line of text under the arrangements.
const HINT: i32 = 26;
/// From the top of the work area to the panel. The screen's very edge stays the place that maximizes.
const DROP: i32 = 34;

/// The open panel on a monitor, in physical pixels.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Panel {
    pub monitor: Rt,
    pub work: Rt,
    pub dpi: i32,
    pub rect: Rt,
}

impl Panel {
    /// The panel under a pointer at `x`; None where the monitor is too small for it.
    pub(super) fn under(x: i32, monitor: Rt, work: Rt, dpi: i32) -> Option<Panel> {
        let s = |v: i32| v * dpi / 96;
        let n = COUNT as i32;
        let (w, h) = (s(2 * PAD) + n * s(CARD.0) + (n - 1) * s(GAP), s(2 * PAD + CARD.1 + HINT));
        let (lo, hi) = (work.0 + s(GAP), work.2 - s(GAP) - w);
        if hi < lo || work.3 - work.1 < 3 * h { return None; }
        let (l, t) = ((x - w / 2).clamp(lo, hi), work.1 + s(DROP));
        Some(Panel { monitor, work, dpi, rect: (l, t, l + w, t + h) })
    }

    /// Does a pointer here call the panel? The strip above the panel's place, down from the screen's edge.
    pub(super) fn calls(y: i32, work: Rt, dpi: i32) -> bool {
        y < work.1 + 28 * dpi / 96
    }

    /// The panel stays while the pointer is on it or not far from it.
    pub(super) fn keeps(&self, x: i32, y: i32) -> bool {
        let (r, m) = (self.rect, 44 * self.dpi / 96);
        has((r.0 - m, self.monitor.1, r.2 + m, r.3 + m), x, y)
    }

    pub(super) fn portrait(&self) -> bool {
        self.monitor.3 - self.monitor.1 > self.monitor.2 - self.monitor.0
    }

    /// The picture of arrangement `i`.
    pub(super) fn card(&self, i: usize) -> Rt {
        let s = |v: i32| v * self.dpi / 96;
        let l = self.rect.0 + s(PAD) + i as i32 * (s(CARD.0) + s(GAP));
        let t = self.rect.1 + s(PAD);
        (l, t, l + s(CARD.0), t + s(CARD.1))
    }

    /// The arrangement and the place in it under the pointer.
    pub(super) fn hit(&self, x: i32, y: i32) -> Option<(usize, usize)> {
        let i = (0..COUNT).find(|&i| has(self.card(i), x, y))?;
        let z = zones(i, self.portrait()).iter().position(|&z| has(part(self.card(i), z), x, y))?;
        Some((i, z))
    }

    /// Where a window dropped on place `z` of arrangement `i` goes.
    pub(super) fn target(&self, (i, z): (usize, usize)) -> Rt {
        part(self.work, zones(i, self.portrait())[z])
    }

    /// The other places of that arrangement, the largest first.
    pub(super) fn others(&self, (i, z): (usize, usize)) -> Vec<usize> {
        let all = zones(i, self.portrait());
        let mut v: Vec<usize> = (0..all.len()).filter(|&k| k != z).collect();
        v.sort_by_key(|&k| -(all[k][2] - all[k][0]) * (all[k][3] - all[k][1]));
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rt = (0, 0, 1920, 1080);
    const WORK: Rt = (0, 0, 1920, 1032);

    #[test]
    fn every_arrangement_fills_the_screen_without_overlap() {
        for portrait in [false, true] {
            for i in 0..COUNT {
                let all = zones(i, portrait);
                for (x, y) in (0..12).flat_map(|x| (0..12).map(move |y| (x, y))) {
                    let n = all.iter().filter(|z| x >= z[0] && x < z[2] && y >= z[1] && y < z[3]).count();
                    assert_eq!(n, 1, "arrangement {i} at {x},{y}");
                }
            }
        }
        // an odd size leaves no gap between neighbours
        assert_eq!(part((-3, 0, 1364, 700), [0, 0, 4, 12]).2, part((-3, 0, 1364, 700), [4, 0, 8, 12]).0);
    }

    #[test]
    fn the_panel_opens_under_the_pointer_and_stays_on_the_monitor() {
        let mid = Panel::under(960, SCREEN, WORK, 96).unwrap();
        assert_eq!((mid.rect.0 + mid.rect.2) / 2, 960);
        assert!(Panel::under(0, SCREEN, WORK, 96).unwrap().rect.0 > 0);
        assert!(Panel::under(1919, SCREEN, WORK, 96).unwrap().rect.2 < 1920);
        assert_eq!(Panel::under(300, (0, 0, 640, 480), (0, 0, 640, 440), 96), None);
        assert!(Panel::calls(5, WORK, 96) && !Panel::calls(200, WORK, 96));
        // what calls it does not hit a place yet, and the edge that maximizes keeps it open
        assert!(mid.rect.1 > 28 && mid.keeps(960, 0) && !mid.keeps(960, 400));
    }

    #[test]
    fn a_place_in_the_picture_is_the_same_place_on_the_screen() {
        let p = Panel::under(960, SCREEN, WORK, 96).unwrap();
        let c = p.card(3);
        assert_eq!(p.hit(c.2 - 3, c.3 - 3), Some((3, 2)));
        assert_eq!(p.target((3, 2)), (960, 516, 1920, 1032));
        assert_eq!(p.hit(c.2 + 3, c.1 + 3), None, "between two pictures");
        assert_eq!(p.others((3, 1)), [0, 2]);
        let tall = Panel::under(700, (0, 0, 1440, 2560), (0, 0, 1440, 2500), 96).unwrap();
        assert_eq!(tall.target((0, 0)), (0, 0, 1440, 1250));
    }
}
