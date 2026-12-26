//! Typed words with pixel stickers around them.
use super::{Song, draw::*, words::emoji};
use std::ops::Range;

struct Ink {
    past: u32,
    now: u32,
}
/// A paragraph in the heavy face, typed by a block that leaves letters behind it.
struct Text {
    face: Face,
    size: f64,
    /// Left edge, or middle when the lines are centred.
    at: P,
    width: f64,
    lead: f64,
    centred: bool,
    /// One word on each line.
    stacked: bool,
}
/// Bounds of a word: left, baseline and width.
type Slot = (P, f64);

fn flow(pen: &mut Pen, song: &Song, piece: Range<usize>, text: &Text) -> Vec<Slot> {
    let runs: Vec<_> = piece
        .map(|k| pen.run(text.face, &song.words[k].text))
        .collect();
    let space = text.size * 0.26;
    let mut rows: Vec<Vec<f64>> = Vec::new();
    let mut used = 0.;
    for run in &runs {
        let wide = run.width * text.size;
        if rows.is_empty() || text.stacked || used + wide > text.width {
            rows.push(Vec::new());
            used = 0.
        }
        used += wide + space;
        rows.last_mut().unwrap().push(wide)
    }
    let mut slots = Vec::new();
    for (k, row) in rows.iter().enumerate() {
        let whole = row.iter().sum::<f64>() + space * (row.len() - 1) as f64;
        let mut x = text.at.0 - if text.centred { whole / 2. } else { 0. };
        for wide in row {
            slots.push(((x, text.at.1 + k as f64 * text.lead), *wide));
            x += wide + space
        }
    }
    slots
}
fn typed(
    pen: &mut Pen,
    song: &Song,
    piece: Range<usize>,
    now: usize,
    t: f64,
    text: &Text,
    ink: &Ink,
) -> Vec<Slot> {
    let slots = flow(pen, song, piece.clone(), text);
    for (k, &((x, y), wide)) in piece.clone().zip(&slots) {
        if k > now {
            break;
        }
        let word = &song.words[k];
        let run = pen.run(text.face, &word.text);
        let color = if k == now { ink.now } else { ink.past };
        let age = (t - word.at) / (word.length() * 0.55).min(0.05 * run.len() as f64 + 0.06);
        let pose = Pose::new(
            (x + wide / 2., y - text.size * text.face.cap() / 2.),
            text.size,
            0.,
        );
        let edge = age * run.len() as f64;
        pen.word(k as u64 * 64, &run, pose, Fill::Flat(color), 1., |g| {
            (
                if (g as f64) < edge - 0.35 || age >= 1. {
                    1.
                } else {
                    0.
                },
                1.,
            )
        });
        if k < now {
            continue;
        }
        // A block types, then a thin caret waits.
        let block = |a: f64, b: f64| {
            let (top, low) = (y - text.size * 0.76, y + text.size * 0.1);
            poly([(a, top), (b, top), (b, low), (a, low)])
        };
        // It jumps from letter to letter.
        let step = (unit(age) * run.len() as f64).round() as usize;
        let start = x + run.edge(step) * text.size;
        if age < 1.05 {
            let wide = text.size * 0.42;
            pen.shape(
                (1 << 41) + step as u64,
                block(start - wide * 0.5, start + wide * 0.5),
                Fill::Flat(ink.past),
                0.92,
            )
        } else if (t * 1.7).fract() < 0.72 {
            let at = start + text.size * 0.07;
            pen.shape(
                1 << 42,
                block(at, at + text.size * 0.026),
                Fill::Flat(color),
                1.,
            )
        }
    }
    slots
}
fn pictures(song: &Song, piece: Range<usize>) -> Vec<(usize, &'static str)> {
    piece
        .filter_map(|k| Some((k, emoji(&song.words[k].text)?)))
        .collect()
}

pub fn draw(pen: &mut Pen, song: &Song, word: Option<usize>, t: f64) -> (Back, Option<Cast>) {
    let (w, h) = (pen.w, pen.h);
    let dark =
        || Back::flat(0x0C0C0E).blob((w * 0.62, h * 0.62), (w * 0.55, h * 0.6), 0x3A383E, 0.55);
    let paper = || {
        Back::fade((0., 0.), 0xF0E4D2, (w, h), 0xE9D9C6).blob(
            (w * 0.5, h * 0.45),
            (w * 0.5, h * 0.5),
            0xF7EEE0,
            0.8,
        )
    };
    let Some(now) = word else {
        return (dark(), None);
    };
    let (piece, rank) = song.piece(now, 7);
    let marks = pictures(song, piece.clone());
    let age = t - song.words[piece.start].at;
    let back = if !marks.is_empty() && piece.len() <= 4 {
        hero(pen, song, piece, now, t, &marks);
        dark()
    } else if marks.len() == 1 && rank % 2 == 0 {
        beam(pen, song, piece, now, t, &marks);
        dark()
    } else if !marks.is_empty() {
        ring(pen, song, piece, now, t, &marks);
        paper()
    } else if piece.len() <= 4 || rank % 2 == 0 {
        echo(pen, song, piece, now, t);
        paper()
    } else {
        beam(pen, song, piece, now, t, &marks);
        dark()
    };
    let color = if back.stops[0].1 == 0x0C0C0E {
        0xFF7DB6
    } else {
        0x9C7BD8
    };
    pen.sparks(
        1 << 43,
        now,
        (w * 0.5, h * 0.45),
        age.min(t - song.words[now].at),
        6,
        color,
    );
    (back, None)
}
const NIGHT: Ink = Ink {
    past: 0x62E8D8,
    now: 0xFF62A6,
};
const PAPER: Ink = Ink {
    past: 0x35101F,
    now: 0x7E5CC4,
};
/// A big sticker on a star, the words stacked beside it.
fn hero(
    pen: &mut Pen,
    song: &Song,
    piece: Range<usize>,
    now: usize,
    t: f64,
    marks: &[(usize, &'static str)],
) {
    let (w, h) = (pen.w, pen.h);
    let at = song.words[piece.start].at;
    let shown = marks.iter().rev().find(|(k, _)| *k <= now);
    let beat = song.words[now].at;
    let hit = 1. - out((t - beat) / 0.4);
    let turn = 0.16 * ((t - at) * 1.1).sin() + 0.5 * dice(now, 3) - 0.25 + 0.5 * hit;
    let center = (w * 0.285, h * 0.45);
    let grown = spring((t - at) / 0.4);
    let size = h * 0.27 * grown;
    let path = star(center, size * (0.9 + 0.25 * hit), size * 1.12, turn, 0.52);
    let fill = Fill::Fade(
        (center.0, center.1 - size),
        0xB48BFF,
        (center.0, center.1 + size),
        0xFFFFFF,
    );
    pen.shape(1 << 44, path, fill, 1.);
    if let Some(&(k, mark)) = shown {
        let age = t - song.words[k].at;
        let size = h * 0.43 * spring(age / 0.34);
        let turn = -9. + 5. * (t * 1.4).sin() + 26. * (1. - out(age / 0.4));
        pen.sticker(1 << 45, mark, center, size, turn, unit(age * 14.))
    }
    let widest = piece
        .clone()
        .map(|k| pen.run(Face::Heavy, &song.words[k].text).width)
        .fold(0., f64::max);
    let size = (w * 0.36 / widest).min(h * 0.125);
    let text = Text {
        face: Face::Heavy,
        size,
        at: (
            w * 0.56,
            h * 0.47 - (piece.len() as f64 / 2. - 0.75) * size * 1.22,
        ),
        width: 0.,
        lead: size * 1.22,
        centred: false,
        stacked: true,
    };
    typed(pen, song, piece, now, t, &text, &NIGHT);
}
/// One long line, with a slice of a star on the left.
fn beam(
    pen: &mut Pen,
    song: &Song,
    piece: Range<usize>,
    now: usize,
    t: f64,
    marks: &[(usize, &'static str)],
) {
    let (w, h) = (pen.w, pen.h);
    let at = song.words[piece.start].at;
    let size = h * 0.29 * out((t - at) / 0.5);
    let turn =
        std::f64::consts::FRAC_PI_4 + 0.1 * (t * 0.7).sin() + 0.35 * (1. - out((t - at) / 0.6));
    let path = star((w * -0.05, h * 0.42), size, size, turn, 0.42);
    pen.shape(
        1 << 44,
        path,
        Fill::Fade((0., 0.), 0x2C8F86, (w * 0.2, h * 0.8), 0x4C4F52),
        0.95,
    );
    let ink = Ink {
        past: 0x3FC9B8,
        now: 0xF7B0EC,
    };
    let text = Text {
        face: Face::Heavy,
        size: h * 0.098,
        at: (w * 0.19, h * 0.455),
        width: w * 0.72,
        lead: h * 0.125,
        centred: false,
        stacked: false,
    };
    let slots = typed(pen, song, piece.clone(), now, t, &text, &ink);
    // Stickers drop in above or below their own word.
    for (n, &(k, mark)) in marks.iter().enumerate().filter(|(_, m)| m.0 <= now) {
        let ((x, y), wide) = slots[k - piece.start];
        let age = t - song.words[k].at;
        let size = h * 0.24 * spring(age / 0.34);
        let side = if y < h * 0.5 { -0.24 } else { 0.18 };
        let turn = 10. * (dice(k, 4) - 0.5) + 30. * (1. - out(age / 0.4));
        pen.sticker(
            (1 << 45) + n as u64,
            mark,
            (x + wide / 2., y + h * side),
            size,
            turn,
            unit(age * 14.),
        )
    }
}
/// Small text inside a crown of stickers.
fn ring(
    pen: &mut Pen,
    song: &Song,
    piece: Range<usize>,
    now: usize,
    t: f64,
    marks: &[(usize, &'static str)],
) {
    const COUNT: usize = 13;
    let (w, h) = (pen.w, pen.h);
    let rank = song.words[piece.start].line;
    let start = song.words[piece.start].at;
    for k in 0..COUNT {
        let part = (k as f64 + 0.3 * dice(rank * 20 + k, 1)) / COUNT as f64;
        let (sin, cos) = (part * std::f64::consts::TAU).sin_cos();
        let wide = 0.92 + 0.14 * dice(rank * 20 + k, 2);
        // The first word brings all the stickers, the next ones take over a few.
        let known = marks.iter().filter(|(word, _)| *word <= now).count().max(1);
        let slot = k % known;
        let (word, mark) = marks[slot];
        let since = if slot == 0 {
            start
        } else {
            song.words[word].at
        } + 0.02 * k as f64;
        let age = t - since;
        let at = (
            w * (0.5 + 0.405 * cos * wide),
            h * (0.47 + 0.36 * sin * wide),
        );
        let size = h * (0.105 + 0.035 * dice(rank * 20 + k, 4)) * spring(age / 0.3);
        let turn = 50. * (dice(rank * 20 + k, 5) - 0.5) + 7. * (t * 2. + k as f64).sin();
        pen.sticker((1 << 45) + k as u64, mark, at, size, turn, unit(age * 14.));
        // Crumbs around a sticker that has just landed.
        let burst = unit((age - 0.05) / 0.5);
        if (0.01..1.).contains(&burst) {
            let mut crumbs = Vec::new();
            for n in 0..7 {
                let (sin, cos) = (f64::from(n) * 0.9 + k as f64).sin_cos();
                let far = h * (0.055 + 0.05 * out(burst));
                let r = h * 0.0045 * (1. - burst);
                crumbs.extend(oval((at.0 + cos * far, at.1 + sin * far), r, r))
            }
            pen.shape((1 << 46) + k as u64, crumbs, Fill::Flat(PAPER.past), 0.9)
        }
    }
    let text = Text {
        face: Face::Heavy,
        size: h * 0.096,
        at: (w * 0.23, h * 0.45),
        width: w * 0.54,
        lead: h * 0.128,
        centred: false,
        stacked: false,
    };
    typed(pen, song, piece, now, t, &text, &PAPER);
}
/// The word again in handwriting, inside two quick circles.
fn echo(pen: &mut Pen, song: &Song, piece: Range<usize>, now: usize, t: f64) {
    let (w, h) = (pen.w, pen.h);
    let own = &song.words[now];
    let age = t - own.at;
    let text = Text {
        face: Face::Heavy,
        size: h * 0.115,
        at: (w * 0.5, h * 0.46),
        width: w * 0.74,
        lead: h * 0.15,
        centred: true,
        stacked: false,
    };
    let slots = flow(pen, song, piece.clone(), &text);
    let ((x, y), wide) = slots[now - piece.start];
    let center = (x + wide / 2., y - h * 0.04);
    let script = pen.run(Face::Script, &own.text);
    let far = Pose::new(
        (w * 0.5, h * 0.2),
        (w * 0.8 / script.width).min(h * 0.62),
        -5.,
    );
    pen.word(
        1 << 47,
        &script,
        far,
        Fill::Flat(0xBCA6CC),
        0.34 * unit(age * 5.),
        |_| (1., 1.),
    );
    let near = Pose::new(
        (center.0 + h * 0.03, center.1 + h * 0.2),
        (w * 0.5 / script.width).min(h * 0.24),
        -5.,
    );
    let n = script.len() as f64;
    pen.word(
        (1 << 47) + 100,
        &script,
        near,
        Fill::Flat(PAPER.past),
        0.85,
        |k| (unit(age / 0.05 - k as f64 / n * 5.), 1.),
    );
    typed(pen, song, piece, now, t, &text, &PAPER);
    for k in 0..2 {
        let k = f64::from(k);
        let drawn = ease((age - 0.05 - 0.07 * k) / 0.34);
        let (rx, ry) = (wide / 2. + h * (0.055 + 0.012 * k), h * (0.092 + 0.01 * k));
        let lean = 0.03 - 0.07 * k;
        let steps = 40;
        let last = (f64::from(steps) * drawn) as i32;
        let path: Vec<_> = (0..=last)
            .map(|s| {
                let turn =
                    2.4 + 1.3 * k + f64::from(s) / f64::from(steps) * std::f64::consts::TAU * 1.06;
                let slack = 1. + 0.035 * (f64::from(s) * 0.3 + k * 2.).sin();
                let (x, y) = (turn.cos() * rx * slack, turn.sin() * ry * slack);
                (center.0 + x - y * lean, center.1 + y + x * lean)
            })
            .enumerate()
            .map(|(k, p)| if k == 0 { Seg::Move(p) } else { Seg::Line(p) })
            .collect();
        if last > 1 {
            pen.line((1 << 48) + k as u64, path, PAPER.past, h * 0.0028, 0.9)
        }
    }
}
