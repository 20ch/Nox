//! Words on an unseen ball that rolls from one to the next.
use super::{Song, draw::*};

type Spot = [f64; 3];
/// How the ball rolls to the next word: down or sideways, by some radians.
fn step(k: usize, wide: f64) -> (bool, f64) {
    if k % 2 == 1 && dice(k, 11) < 0.62 {
        (false, wide + 0.24)
    } else {
        (true, 0.94)
    }
}
/// Angle a word covers on the ball, for one em.
fn grown(run: &Run) -> f64 {
    (1.8 / run.width).min(0.98)
}
fn roll((down, by): (bool, f64), part: f64, [x, y, z]: Spot) -> Spot {
    let (sin, cos) = (by * part).sin_cos();
    if down {
        [x, y * cos + z * sin, z * cos - y * sin]
    } else {
        [x * cos + z * sin, y, z * cos - x * sin]
    }
}

pub fn draw(pen: &mut Pen, song: &Song, word: Option<usize>, t: f64) -> (Back, Option<Cast>) {
    let (w, h) = (pen.w, pen.h);
    let back = Back::fade((w * 0.25, 0.), 0x1A0D2B, (w * 0.72, h), 0x5A0CF5)
        .blob((w * 0.05, h * 0.05), (w * 0.55, h * 0.7), 0x150C1C, 0.9)
        .blob((w * 0.9, h * 1.0), (w * 0.5, h * 0.6), 0x6410FF, 0.8);
    let Some(now) = word else {
        return (back, None);
    };
    let (cx, cy, radius) = (w * 0.5, h * 0.485, h * 0.385);
    let at = song.words[now].at;
    let moved = if now == 0 {
        1.
    } else {
        ease((t - at + 0.05) / (song.words[now].length() * 0.85).min(0.36))
    };
    let slow = (t * 0.8).sin() * 0.05;
    let first = now.saturating_sub(3);
    let runs: Vec<_> = song.words[first..(now + 3).min(song.words.len())]
        .iter()
        .map(|w| pen.run(Face::Heavy, &w.text))
        .collect();
    let step = |k: usize| {
        let half = |k: usize| runs.get(k - first).map_or(0.9, |r| r.width * grown(r) / 2.);
        step(k, half(k) + half(k + 1))
    };
    for (k, run) in (first..).zip(&runs) {
        let unit_size = grown(run);
        let color = if dice(k, 13) < 0.36 {
            0xCDB0FF
        } else {
            0xFF1E7A
        };
        let lean = f64::to_radians(8. * (dice(k, 17) - 0.5));
        // From this word to the one in front, then to the viewer.
        let place = |spot: Spot| {
            let mut spot = spot;
            for s in (now..k).rev() {
                spot = roll(step(s), 1., spot)
            }
            for s in k..now {
                spot = roll(step(s), -1., spot)
            }
            if now > 0 {
                spot = roll(step(now - 1), 1. - moved, spot)
            }
            roll((true, 1.), slow, spot)
        };
        let ball = |x: f64, y: f64| {
            let (x, y) = (
                x * lean.cos() - y * lean.sin(),
                x * lean.sin() + y * lean.cos(),
            );
            place([x.sin() * y.cos(), y.sin(), x.cos() * y.cos()])
        };
        let mut path = Vec::new();
        for (g, glyph) in run.glyphs.iter().enumerate() {
            if ball(run.middle(g) * unit_size, 0.)[2] < -0.1 {
                continue;
            }
            let x = run.x(g) - run.width / 2.;
            path.extend(bend(&glyph.path, 3, |p| {
                let [x, y, z] = ball((x + p.0) * unit_size, (p.1 + 0.27) * unit_size);
                // The far side folds onto the rim.
                let rim = x.hypot(y).max(1e-6);
                let (x, y) = if z < 0. { (x / rim, y / rim) } else { (x, y) };
                let near = 0.94 + 0.12 * z.max(0.);
                (cx + x * radius * near, cy + y * radius * near)
            }))
        }
        let late = song.words[k].at - t;
        pen.shape(
            k as u64,
            path,
            Fill::Flat(color),
            if late > 5. { 0. } else { 1. },
        )
    }
    (back, None)
}
