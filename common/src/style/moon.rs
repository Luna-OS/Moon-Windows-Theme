//! The shapes of the Moon look: the crescent and its star (the Start button, the installer) and the stars of the night sky.
use super::backdrop::hash;

/// The outline of a crescent of radius `r` around the origin, opening to the upper right. Points go round the outer edge and back
/// along the inner one.
pub fn crescent(r: f32) -> Vec<(f32, f32)> {
    const STEPS: usize = 28;
    const TILT: f32 = -0.6; // radians
    let (cut, d) = (r * 0.80, r * 0.46); // the circle that bites into the moon: its radius and how far off centre it is
    let x = (d * d + r * r - cut * cut) / (2.0 * d); // where the two circles cross
    let y = (r * r - x * x).max(0.0).sqrt();
    let (outer, inner) = (y.atan2(x), y.atan2(x - d));
    let turn = 2.0 * std::f32::consts::PI;
    let at = |cx: f32, rad: f32, from: f32, k: usize| {
        let a = from + (turn - 2.0 * from) * k as f32 / STEPS as f32;
        let (px, py) = (cx + rad * a.cos(), rad * a.sin());
        (px * TILT.cos() - py * TILT.sin(), px * TILT.sin() + py * TILT.cos())
    };
    (0..=STEPS).map(|k| at(0.0, r, outer, k)).chain((0..=STEPS).rev().map(|k| at(d, cut, inner, k))).collect()
}

/// A four-pointed star around `(x, y)`.
pub fn star(x: f32, y: f32, r: f32) -> Vec<(f32, f32)> {
    (0..8).map(|k| {
        let (a, q) = (k as f32 * std::f32::consts::FRAC_PI_4, if k % 2 == 0 { r } else { r * 0.32 });
        (x + q * a.cos(), y + q * a.sin())
    }).collect()
}

/// One star of the sky: where it is, how big and how bright (0..1).
pub struct SkyStar {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub glow: f32,
}

/// The stars of a `w` x `h` area, at most one in every cell of a grid and always the same ones.
pub fn sky(w: f32, h: f32, scale: f32) -> impl Iterator<Item = SkyStar> {
    let scale = scale.max(0.5);
    let cell = 46.0 * scale;
    let (cols, rows) = ((w.max(0.0) / cell) as i32 + 1, (h.max(0.0) / cell) as i32 + 1);
    (0..rows).flat_map(move |j| (0..cols).map(move |i| (i, j))).filter(|&(i, j)| hash(i, j, 21) >= 0.45).map(move |(i, j)| SkyStar {
        x: (i as f32 + hash(i, j, 23)) * cell,
        y: (j as f32 + hash(i, j, 24)) * cell,
        size: (0.9 + 1.3 * hash(i, j, 22)) * scale,
        glow: hash(i, j, 25),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_crescent_stays_in_its_circle_and_leaves_room_for_the_star() {
        let moon = crescent(10.0);
        assert!(moon.iter().all(|&(x, y)| x.hypot(y) <= 10.01));
        // even-odd test: the left of the disc is moon, the star's place is sky
        let inside = |px: f32, py: f32| moon.iter().zip(moon.iter().cycle().skip(1))
            .filter(|&(&(ax, ay), &(bx, by))| (ay > py) != (by > py) && px < (bx - ax) * (py - ay) / (by - ay) + ax).count() % 2 == 1;
        assert!(inside(-7.5, 4.0));
        for (x, y) in star(5.2, -3.4, 3.4) {
            assert!(!inside(x, y), "the star touches the moon at {x}, {y}");
        }
    }

    #[test]
    fn the_sky_has_stars_and_stays_the_same() {
        let at = |w, h| sky(w, h, 1.0).map(|s| (s.x as i32, s.y as i32)).collect::<Vec<_>>();
        assert!(at(900.0, 600.0).len() > 60);
        assert_eq!(at(900.0, 600.0), at(900.0, 600.0));
        assert!(sky(0.0, 0.0, 0.0).count() <= 1);
    }
}
