//! The moon that shows how far a job of the purge panel is: a thin crescent at first, a full moon at the end, with a bar below.
use crate::*;

/// Where the bar is, from the top of the panel (unscaled).
pub(crate) const BAR_Y: i32 = 216;
const MOON_Y: f32 = 138.0;
const R: f32 = 30.0;

/// The lit part of a moon of radius `r` around (0, 0) for `done` 0..=1: down the right edge, back up along the shadow's edge.
fn lit(done: f32, r: f32) -> Vec<(f32, f32)> {
    const N: usize = 40;
    let edge = 1.0 - 2.0 * done.clamp(0.0, 1.0); // 1 = new, 0 = half, -1 = full
    let at = |i: usize| (i as f32 / N as f32 - 0.5) * std::f32::consts::PI;
    let right = (0..=N).map(|i| (at(i).cos() * r, at(i).sin() * r));
    right.chain((0..=N).rev().map(|i| (at(i).cos() * r * edge, at(i).sin() * r))).collect()
}

unsafe fn disc(g: *mut GpGraphics, x: f32, y: f32, r: f32, c: Rgb) {
    round_rect(g, x - r, y - r, r * 2.0, r * 2.0, r, c);
}

fn blend(k: f32) -> Rgb {
    cr(mixc(pal().bg, pal().accent, k))
}

pub(crate) unsafe fn draw(g: *mut GpGraphics, x: f32, top: f32, s: f32, done: f32) {
    let y = top + MOON_Y * s;
    let r = R * s;
    // a glow that grows with the light, breathing slowly while the job runs
    let t = if winrust_common::motion::enabled() { windows_sys::Win32::System::SystemInformation::GetTickCount64() % 60_000 } else { 0 } as f32 / 1000.0;
    let breath = 0.85 + 0.15 * (t * std::f32::consts::TAU / 3.0).sin();
    for (grow, k) in [(1.5, 0.05), (1.33, 0.09), (1.17, 0.14)] {
        disc(g, x, y, r * grow, blend(k * (0.4 + 0.6 * done) * breath));
    }
    for (i, (dx, dy, size)) in [(-92.0, -16.0, 1.6), (-66.0, 20.0, 1.1), (-128.0, 12.0, 1.2), (70.0, -22.0, 1.3), (98.0, 8.0, 1.7), (134.0, -8.0, 1.1)].into_iter().enumerate() {
        let k = 0.45 + 0.35 * (t * std::f32::consts::TAU / 2.0 + i as f32 * 1.7).sin();
        disc(g, x + dx * s, y + dy * s, size * s, blend(k));
    }
    disc(g, x, y, r, blend(0.22));
    let points: Vec<PointF> = lit(done.max(0.04), r).into_iter().map(|(px, py)| PointF { X: x + px, Y: y + py }).collect();
    let mut b: *mut GpSolidFill = null_mut();
    GdipCreateSolidFill(argb(cr(mixc(pal().accent, pal().text, 0.45))), &mut b);
    GdipFillPolygon(g, b as *mut GpBrush, points.as_ptr(), points.len() as i32, FillModeAlternate);
    GdipDeleteBrush(b as *mut GpBrush);
    let crater = cr(mixc(pal().accent, pal().text, 0.2));
    for (dx, dy, size, from) in [(0.45, -0.3, 0.16, 0.45), (0.3, 0.42, 0.11, 0.5), (-0.35, 0.1, 0.2, 0.85)] {
        if done > from { disc(g, x + dx * r, y + dy * r, size * r, crater); }
    }
    let (w, h, bar) = (300.0 * s, 6.0 * s, top + BAR_Y as f32 * s);
    round_rect(g, x - w / 2.0, bar, w, h, h / 2.0, blend(0.18));
    round_rect(g, x - w / 2.0, bar, (w * done).max(h), h, h / 2.0, c_accent());
}

#[cfg(test)]
mod tests {
    use super::lit;

    fn area(p: &[(f32, f32)]) -> f32 {
        (0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); a.0 * b.1 - b.0 * a.1 }).sum::<f32>().abs() / 2.0
    }

    #[test]
    fn the_light_grows_from_nothing_to_a_full_moon() {
        let full = std::f32::consts::PI;
        for done in [0.0, 0.25, 0.5, 1.0] {
            assert!((area(&lit(done, 1.0)) - full * done).abs() < 0.02, "{done}");
        }
    }
}
