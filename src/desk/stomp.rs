//! Heavy leaning capitals that stack up over the album cover.
use super::{Song, draw::*, words::small};
use std::ops::Range;

const AHEAD: f64 = 0.17;

struct Row {
    words: Range<usize>,
    loud: bool,
}
/// Big words alone, small ones together.
fn rows(song: &Song, line: Range<usize>) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    for k in line.clone() {
        let text = &song.words[k].text;
        let last = k + 1 == line.end;
        let loud = !small(text) || last && rows.last().is_none_or(|r| !r.loud);
        if let Some(row) = rows.last_mut().filter(|r| r.loud == loud) {
            let long: usize = song.words[row.words.start..=k]
                .iter()
                .map(|w| w.text.chars().count())
                .sum();
            if long <= if loud { 8 } else { 11 } {
                row.words.end = k + 1;
                continue;
            }
        }
        rows.push(Row {
            words: k..k + 1,
            loud,
        })
    }
    rows
}
/// At most four rows at a time.
fn card(song: &Song, word: usize) -> Vec<Row> {
    let mut rows = rows(song, song.line_of(word));
    let count = rows.len().div_ceil(4);
    let each = rows.len().div_ceil(count);
    let at = rows
        .iter()
        .position(|r| r.words.contains(&word))
        .unwrap_or(0)
        / each
        * each;
    rows.truncate((at + each).min(rows.len()));
    rows.split_off(at)
}
fn text(song: &Song, row: &Row) -> String {
    let words: Vec<_> = song.words[row.words.clone()]
        .iter()
        .map(|w| w.text.to_uppercase())
        .collect();
    words.join(" ").trim_end_matches([',', '.', ';']).into()
}
fn place(pen: &Pen, rows: &[Row], runs: &[Run]) -> Vec<Pose> {
    let (w, h) = (pen.w, pen.h);
    let mut poses: Vec<Pose> = Vec::new();
    let mut y = 0.;
    let mut before: Option<(f64, f64)> = None;
    for (k, (row, run)) in rows.iter().zip(runs).enumerate() {
        let seed = row.words.start;
        let size = if row.loud {
            (w * 0.62 / run.width).min(h * 0.38)
        } else {
            (w * 0.27 / run.width).min(h * 0.135)
        };
        let wide = run.width * size;
        // A short word leaves room for the small ones on its right.
        if let (false, Some((edge, long))) = (row.loud, before)
            && long < w * 0.36
        {
            let at = (edge + wide / 2. + w * 0.02, y - size * 0.9);
            poses.push(Pose::new(at, size, -6.));
            before = None;
            continue;
        }
        let turn = if row.loud {
            if k % 2 == 0 { 7.5 } else { -8.5 }
        } else if k % 2 == 0 {
            -5.
        } else {
            5.
        };
        let rise = wide * f64::to_radians(turn).sin().abs();
        let tall = size * 0.74 + rise * 0.8 + h * 0.035;
        let shift = if row.loud {
            w * 0.05 * (dice(seed, 7) - 0.5)
        } else {
            w * if dice(seed, 9) < 0.6 { -0.15 } else { 0.13 }
        };
        poses.push(Pose::new((shift, y + tall / 2.), size, turn));
        y += tall;
        before = row.loud.then_some((shift + wide / 2., wide));
    }
    // The block keeps to the middle of the screen, however many rows it has.
    let (mut l, mut r) = (f64::MAX, f64::MIN);
    for (pose, run) in poses.iter().zip(runs) {
        l = l.min(pose.at.0 - run.width * pose.size / 2.);
        r = r.max(pose.at.0 + run.width * pose.size / 2.)
    }
    let fit = (h * 0.76 / y.max(1.))
        .min(w * 0.8 / (r - l).max(1.))
        .min(1.12);
    for pose in &mut poses {
        pose.at = (
            w * 0.5 + (pose.at.0 - (l + r) / 2.) * fit,
            h * 0.47 + (pose.at.1 - y / 2.) * fit,
        );
        pose.size *= fit
    }
    poses
}

pub fn draw(pen: &mut Pen, song: &Song, word: Option<usize>, t: f64) -> (Back, Option<Cast>) {
    let (w, h) = (pen.w, pen.h);
    let drift = |speed: f64, by: f64| (t * speed).sin() * by;
    let mut back = Back::flat(0x08060A)
        .blob((w * 0.22, h * 0.3), (w * 0.3, h * 0.5), 0xE0218A, 0.7)
        .blob((w * 0.7, h * 0.2), (w * 0.35, h * 0.45), 0x2A35C8, 0.55)
        .blob((w * 0.4, h * 0.95), (w * 0.4, h * 0.5), 0xE8541E, 0.55);
    back.cover = Some((
        1.16 + drift(0.11, 0.05),
        (drift(0.17, 0.02), drift(0.13, 0.025)),
        0.4,
    ));
    let cast = Cast {
        color: 0,
        alpha: 0.6,
        radius: h * 0.012,
        drop: (h * 0.008, h * 0.012),
    };
    let Some(word) = word else {
        return (back, Some(cast));
    };
    let rows = card(song, word);
    let runs: Vec<_> = rows.iter().map(|r| text(song, r)).collect();
    let runs: Vec<_> = runs.iter().map(|r| pen.run(Face::Heavy, r)).collect();
    // The others make room before a row lands.
    let start = |r: &Row| song.words[r.words.start].at;
    let seen = rows
        .iter()
        .filter(|r| r.words.start <= word || start(r) < t + AHEAD)
        .count();
    let started = start(&rows[seen - 1]);
    let moved = ease((t + AHEAD - started) / 0.26);
    let old = place(pen, &rows[..seen - 1], &runs[..seen - 1]);
    let new = place(pen, &rows[..seen], &runs[..seen]);
    // The whole block leaves sideways just before the next one.
    let end = song.words[rows[rows.len() - 1].words.end - 1].end;
    let gone = unit((t - end + 0.13) / 0.15);
    for (k, row) in rows[..seen].iter().enumerate() {
        let mut pose = old.get(k).map_or(new[k], |o| o.mix(new[k], moved));
        pose.at.0 -= gone * gone * w * 0.55;
        let run = &runs[k];
        let seed = row.words.start;
        let (a, b) = match (row.loud, dice(seed, 3)) {
            (true, r) if r < 0.72 => (0xFFFFFF, 0x9468F4),
            (true, _) => (0xFF79B4, 0xF0147E),
            (false, r) if r < 0.55 => (0xA8FFF6, 0x5FEBE0),
            (false, _) => (0xF5479C, 0xE0107A),
        };
        let edge = run.width / 2.;
        let fill = Fill::Fade(pose.map((-edge, 0.)), a, pose.map((edge, 0.)), b);
        // Letters land one after the other, each word on its own time.
        let mut times = Vec::with_capacity(run.len());
        for k in row.words.clone() {
            let word = &song.words[k];
            let n = word.text.to_uppercase().chars().count();
            let step = (word.length() * 0.6 / n as f64).min(0.045);
            times.extend((0..n).map(|k| word.at + k as f64 * step));
            times.push(word.at)
        }
        pen.word(seed as u64 * 64, run, pose, fill, 1. - gone, |k| {
            let age = (t - times.get(k).copied().unwrap_or(started)) / 0.11;
            (unit(age * 1.6), 1. + 0.55 * (1. - out(age)))
        })
    }
    (back, Some(cast))
}
