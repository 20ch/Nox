//! Elegant serif words: framed on paper, typed at night, or in the corners of a poster.
use super::{Song, draw::*, picto, words::emoji};
use std::ops::Range;

pub fn draw(pen: &mut Pen, song: &Song, word: Option<usize>, t: f64) -> (Back, Option<Cast>) {
    let (w, h) = (pen.w, pen.h);
    let Some(now) = word else {
        return (Back::flat(0xF4ECE2), None);
    };
    let (piece, rank) = song.piece(now, 4);
    let look = match rank % 3 {
        2 if piece.len() == 4 => 2,
        1 => 1,
        _ => 0,
    };
    match look {
        0 => {
            spread(pen, song, piece, now, t);
            (
                Back::fade((0., 0.), 0xF6EEE6, (w, h), 0xEFE0D2).blob(
                    (w * 0.5, h * 0.4),
                    (w * 0.6, h * 0.6),
                    0xFFFBF5,
                    0.8,
                ),
                None,
            )
        }
        1 => {
            night(pen, song, piece, now, t);
            (
                Back::flat(0x070508).blob((w * 0.68, h * 0.6), (w * 0.4, h * 0.6), 0x46323F, 0.7),
                None,
            )
        }
        _ => {
            poster(pen, song, piece, now, t);
            (Back::fade((0., 0.), 0xA83A95, (w, h), 0xB84BA0), None)
        }
    }
}
/// The view slides along the line and frames the word being sung.
fn spread(pen: &mut Pen, song: &Song, piece: Range<usize>, now: usize, t: f64) {
    let (w, h) = (pen.w, pen.h);
    let runs: Vec<_> = piece
        .clone()
        .map(|k| pen.run(Face::Serif, &song.words[k].text))
        .collect();
    let size: Vec<_> = runs
        .iter()
        .map(|r| (w * 0.62 / r.width).min(h * 0.46))
        .collect();
    let mut x = 0.;
    let mut middle = Vec::new();
    for (run, size) in runs.iter().zip(&size) {
        let wide = run.width * size;
        middle.push(x + wide / 2.);
        x += wide + w * 0.14
    }
    let n = now - piece.start;
    let own = &song.words[now];
    let age = t - own.at;
    let moved = ease((age + 0.04) / (own.length() * 0.9).min(0.34));
    let before = n.saturating_sub(1);
    let view = if n > 0 {
        lerp(middle[before], middle[n], moved)
    } else {
        middle[0]
    };
    let y = h * 0.47;
    let ink = 0x14261E;
    for k in before..=n {
        let word = piece.start + k;
        let seen = if k == n { 1. } else { lerp(1., 0.3, moved) };
        let color = if k == n { ink } else { 0x6A7068 };
        let pose = Pose::new((w * 0.5 + middle[k] - view, y), size[k], 0.);
        let step = (own.length() * 0.5 / runs[k].len() as f64).min(0.045);
        pen.word(
            word as u64 * 64,
            &runs[k],
            pose,
            Fill::Flat(color),
            seen,
            |g| {
                if k < n {
                    (1., 1.)
                } else {
                    (unit((age - g as f64 * step) / 0.07), 1.)
                }
            },
        )
    }
    // The frame stretches from one word to the next, ahead of the view.
    let early = ease((age + 0.06) / (own.length() * 0.5).min(0.18));
    let wide = |k: usize| runs[k].width * size[k] / 2. + h * 0.035;
    let side = lerp(wide(before), wide(n), early);
    let tall = |k: usize| size[k] * 0.44 + h * 0.03;
    let up = lerp(tall(before), tall(n), early);
    let line = |points: &[P]| {
        points
            .iter()
            .enumerate()
            .map(|(k, p)| if k == 0 { Seg::Move(*p) } else { Seg::Line(*p) })
            .collect::<Vec<_>>()
    };
    let c = w * 0.5 + lerp(middle[before], middle[n], early) - view;
    let thin = h * 0.0017;
    let frame = [
        (c - side, y - up),
        (c + side, y - up),
        (c + side, y + up),
        (c - side, y + up),
        (c - side, y - up),
    ];
    pen.line(1 << 40, line(&frame), 0xA0508C, thin, 0.95);
    // Guides at the top of small letters and on the baseline.
    let base = Face::Serif.cap() / 2.;
    let guides = [base - Face::Serif.small(), base].map(|g| y + g * size[n]);
    let mut dashes = Vec::new();
    for y in guides {
        let mut x = 0.;
        while x < w {
            dashes.extend([Seg::Move((x, y)), Seg::Line((x + h * 0.006, y))]);
            x += h * 0.014
        }
    }
    pen.line((1 << 40) + 1, dashes, 0xA08C90, thin * 0.7, 0.6);
    if (t * 1.7).fract() < 0.75 || age < 0.4 {
        let run = &runs[n];
        let done = unit(age / (own.length() * 0.5).min(0.045 * run.len() as f64));
        let x = w * 0.5 + middle[n] - view + run.width * size[n] * (done - 0.5) + h * 0.018;
        pen.line(
            (1 << 40) + 2,
            line(&[(x, y - up * 0.86), (x, y + up * 0.86)]),
            ink,
            h * 0.0032,
            1.,
        )
    }
}
/// Typed beside a pink star. Sung words turn yellow.
fn night(pen: &mut Pen, song: &Song, piece: Range<usize>, now: usize, t: f64) {
    let (w, h) = (pen.w, pen.h);
    let start = t - song.words[piece.start].at;
    let grown = spring(start / 0.4);
    let turn =
        0.12 + 0.14 * (t * 0.9).sin() + 0.6 * (1. - out((t - song.words[now].at) / 0.5)) * 0.4;
    let path = picto::spark((w * 0.24, h * 0.43), h * 0.23 * grown, turn);
    pen.shape(
        1 << 41,
        path,
        Fill::Fade((0., h * 0.2), 0xF58BFF, (0., h * 0.7), 0xE86BEA),
        1.,
    );
    let widest = piece
        .clone()
        .map(|k| pen.run(Face::Serif, &song.words[k].text).width)
        .fold(0., f64::max);
    let size = (w * 0.44 / widest).min(h * 0.145);
    let lead = size * 1.28;
    let top = h * 0.5 - (piece.len() as f64 / 2. - 0.7) * lead;
    for (row, k) in piece.clone().enumerate().filter(|(_, k)| *k <= now) {
        let word = &song.words[k];
        let run = pen.run(Face::Serif, &word.text);
        let y = top + row as f64 * lead;
        let age = (t - word.at) / (word.length() * 0.55).min(0.05 * run.len() as f64 + 0.06);
        let wide = run.width * size;
        let pose = Pose::new((w * 0.5 + wide / 2., y - size * 0.35), size, 0.);
        let color = if k == now { 0xF2FFFA } else { 0xF6F25E };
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
        let bar = |x: f64, wide: f64| {
            let (a, b) = (y - size * 0.76, y + size * 0.12);
            poly([(x, a), (x + wide, a), (x + wide, b), (x, b)])
        };
        let step = (unit(age) * run.len() as f64).round() as usize;
        let x = w * 0.5 + run.edge(step) * size;
        if age < 1.05 {
            pen.shape(
                (1 << 42) + step as u64,
                bar(x - size * 0.2, size * 0.45),
                Fill::Flat(0xB9F5E4),
                0.95,
            )
        } else if (t * 1.7).fract() < 0.72 {
            pen.shape(
                (1 << 41) + 2,
                bar(x + size * 0.07, size * 0.02),
                Fill::Flat(0xF2FFFA),
                0.9,
            )
        }
    }
    pen.sparks(
        1 << 43,
        now,
        (w * 0.6, h * 0.45),
        t - song.words[now].at,
        6,
        0xB9F5E4,
    );
}
const MARKS: [&str; 4] = ["🦋", "🌸", "🔮", "🍒"];
/// Four words around a sticker.
fn poster(pen: &mut Pen, song: &Song, piece: Range<usize>, now: usize, t: f64) {
    let (w, h) = (pen.w, pen.h);
    let start = t - song.words[piece.start].at;
    let mark = piece
        .clone()
        .find_map(|k| emoji(&song.words[k].text))
        .unwrap_or(MARKS[(dice(piece.start, 41) * 4.) as usize % 4]);
    let size =
        h * 0.3 * spring(start / 0.4) * (1. + 0.06 * (1. - out((t - song.words[now].at) / 0.3)));
    pen.sticker(
        1 << 45,
        mark,
        (w * 0.5, h * 0.47),
        size,
        6. * (t * 0.8).sin(),
        unit(start * 14.),
    );
    let spots = [(0.27, 0.2), (0.73, 0.2), (0.26, 0.76), (0.74, 0.76)];
    for (k, (x, y)) in piece.zip(spots).filter(|(k, _)| *k <= now) {
        let word = &song.words[k];
        let run = pen.run(Face::Serif, &word.text);
        let age = t - word.at;
        let own = (w * 0.36 / run.width).min(h * 0.165);
        let pose = Pose::new((w * x, h * y), own, 0.);
        let step = (word.length() * 0.5 / run.len() as f64).min(0.045);
        pen.word(k as u64 * 64, &run, pose, Fill::Flat(0xFDF3F4), 1., |g| {
            let age = (age - g as f64 * step) / 0.16;
            (unit(age * 2.), 0.7 + 0.3 * spring(age))
        })
    }
}
