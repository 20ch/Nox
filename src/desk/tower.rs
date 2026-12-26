//! A tower of words seen from the pavement. Each word is a new floor at the bottom.
use super::{Song, draw::*};

const FLOORS: usize = 18;
/// Capitals never grow taller than this. A face of the tower is one unit wide.
const TALL: f64 = 0.46;
const GAP: f64 = 0.055;

struct Floor {
    word: usize,
    right: bool,
    /// Distance from the top of the tower to its baseline.
    base: f64,
    /// Letter size.
    size: f64,
    run: Run,
}
/// Where the viewer stands and looks.
struct Eye {
    ground: f64,
    yaw: f64,
}
impl Eye {
    /// From a face of the tower to the screen.
    fn see(&self, right: bool, along: f64, base: f64, w: f64, h: f64) -> P {
        let turn = if right {
            45. - self.yaw
        } else {
            45. + self.yaw
        };
        let (sin, cos) = f64::to_radians(turn).sin_cos();
        let (x, z) = (along * cos * if right { 1. } else { -1. }, along * sin);
        let (up, far) = f64::to_radians(48.).sin_cos();
        let (y, z) = (self.ground - base + 0.06, z + 0.6);
        let (y, z) = (y * far - z * up, (y * up + z * far).max(0.05));
        let scale = h * 0.5;
        (
            w * (0.5 - self.yaw * 0.0075) + x / z * scale,
            h * 0.345 - (y / z) * scale,
        )
    }
}

pub fn draw(pen: &mut Pen, song: &Song, word: Option<usize>, t: f64) -> (Back, Option<Cast>) {
    let (w, h) = (pen.w, pen.h);
    let back = Back::fade((w * 0.3, 0.), 0x2C0B4E, (w * 0.62, h), 0xE00A62)
        .blob((w * 0.12, h * 0.55), (w * 0.4, h * 0.6), 0x7A0E96, 0.75)
        .blob((w * 0.95, h * 0.05), (w * 0.4, h * 0.5), 0x2A0848, 0.8)
        .blob((w * 0.6, h * 1.05), (w * 0.5, h * 0.3), 0xF0126A, 0.8);
    let cast = Cast {
        color: 0x7DF5F0,
        alpha: 0.75,
        radius: h * 0.014,
        drop: (0., 0.),
    };
    let Some(now) = word else {
        return (back, Some(cast));
    };
    // Built from the first word every time, so old floors never move.
    let first = (now + 1).saturating_sub(FLOORS);
    let mut sides = [0.; 2];
    let mut floors = Vec::new();
    for (k, word) in song.words.iter().enumerate().take(now + 1) {
        let text = word.text.to_uppercase();
        let run = pen.run(Face::Serif, &text);
        let size = (0.94 / run.width).min(TALL / Face::Serif.cap()) * lerp(0.84, 1., dice(k, 5));
        let right = sides[1] <= sides[0];
        let side = &mut sides[usize::from(right)];
        *side += size * Face::Serif.cap() + GAP;
        if k >= first {
            floors.push(Floor {
                word: k,
                right,
                base: *side,
                size,
                run,
            })
        }
    }
    let ground = |upto: usize| floors[..upto].iter().map(|f| f.base).fold(0., f64::max);
    let yaw = |k: usize| {
        let lean = 17. + 9. * dice(floors[k].word, 2);
        if floors[k].right { lean } else { -lean }
    };
    let n = floors.len();
    let last = &song.words[now];
    let moved = ease((t - last.at + 0.05) / (last.length() * 0.9).min(0.3));
    let (from, to) = (yaw(n.saturating_sub(2)), yaw(n - 1));
    let eye = Eye {
        ground: lerp(ground(n - 1).max(TALL), ground(n).max(TALL), moved),
        yaw: lerp(from, to, moved) + 2.5 * ((t - last.at) * 0.9).sin(),
    };
    // Floors that have settled share one shape for each colour.
    let mut rest = [Vec::new(), Vec::new()];
    for (k, floor) in floors.iter().enumerate() {
        let newest = k + 1 == n;
        let run = &floor.run;
        let wide = run.width * floor.size;
        let mut path = Vec::new();
        for (g, glyph) in run.glyphs.iter().enumerate() {
            let x = run.x(g);
            path.extend(bend(&glyph.path, 2, |p| {
                let along = (x + p.0) * floor.size;
                let along = if floor.right {
                    along + 0.05
                } else {
                    wide - along + 0.05
                };
                eye.see(floor.right, along, floor.base + p.1 * floor.size, w, h)
            }))
        }
        let line = song.words[floor.word].line;
        let pink = dice(line, 4) < 0.22;
        let color = if pink {
            0xFF55BC
        } else {
            mix(0xC4FBF6, 0x74E6E0, unit((n - 1 - k) as f64 / 3.))
        };
        let old = unit((floor.word + FLOORS - now) as f64 / 4.);
        if n - k > 3 && old >= 1. {
            rest[usize::from(pink)].extend(path);
            continue;
        }
        let seen = if newest {
            unit((t - song.words[floor.word].at) / 0.08)
        } else {
            old
        };
        pen.shape(floor.word as u64, path, Fill::Flat(color), seen)
    }
    for ((id, path), color) in (1 << 40..).zip(rest).zip([0x74E6E0, 0xFF55BC]) {
        pen.shape(id, path, Fill::Flat(color), 1.)
    }
    (back, Some(cast))
}
