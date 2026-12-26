//! Heavy leaning capitals that stack up over the album cover.
use super::{Song, draw::*, words::small};
use std::ops::Range;

const AHEAD: f64 = 0.17;
const ROWS: usize = 4;

struct Row {
    words: Range<usize>,
    loud: bool,
}
/// How badly words sit together in one row, from their lengths and whether each is small.
fn cost(words: &[(usize, bool)], loud: bool) -> f64 {
    let long: usize = words.iter().map(|w| w.0).sum();
    let odd = words.iter().filter(|w| w.1 == loud).count() as f64;
    let more = words.len() as f64 - 1.;
    if loud {
        odd * 2. + long.saturating_sub(8) as f64 + more * 0.5
    } else {
        odd + long.saturating_sub(12) as f64 + (more - 1.).max(0.) * 0.6
    }
}
/// Small and big rows take turns, and the last one is big.
fn rows(song: &Song, words: Range<usize>) -> Vec<Row> {
    // Asked on every frame: each word is read once.
    let read: Vec<_> = song.words[words.clone()]
        .iter()
        .map(|w| (w.text.chars().count(), small(&w.text)))
        .collect();
    // The best way to reach each word, for a number of rows and the kind of the last one.
    let mut best = vec![[[(f64::MAX, 0); 2]; ROWS + 1]; words.len() + 1];
    best[0][0] = [(0., 0); 2];
    for end in 1..=words.len() {
        for (from, kind) in (0..end).flat_map(|f| [(f, 0), (f, 1)]) {
            let row = cost(&read[from..end], kind == 1);
            let same = if from == 0 { 0. } else { 1.5 };
            for count in 1..=ROWS {
                let before = best[from][count - 1];
                let sum = row + before[1 - kind].0.min(before[kind].0 + same);
                if sum < best[end][count][kind].0 {
                    best[end][count][kind] = (sum, from)
                }
            }
        }
    }
    let last = &best[words.len()];
    let (mut count, mut kind) = (1..=ROWS)
        .flat_map(|c| [(c, 1), (c, 0)])
        .min_by(|a, b| {
            let sum = |x: &(usize, usize)| last[x.0][x.1].0 + 1.5 * (1 - x.1) as f64;
            sum(a).total_cmp(&sum(b))
        })
        .unwrap_or((1, 1));
    let mut rows = Vec::new();
    let mut end = words.len();
    while end > 0 {
        let from = best[end][count][kind].1;
        rows.push(Row {
            words: words.start + from..words.start + end,
            loud: kind == 1,
        });
        count -= 1;
        if from > 0 && best[from][count][1 - kind].0 <= best[from][count][kind].0 + 1.5 {
            kind = 1 - kind
        }
        end = from
    }
    rows.reverse();
    rows
}
/// The whole line, unless it is too long for the rows.
fn card(song: &Song, word: usize) -> Vec<Row> {
    let line = song.line_of(word);
    let long: usize = song.words[line.clone()]
        .iter()
        .map(|w| w.text.chars().count())
        .sum();
    let count = line.len().div_ceil(8).max(long.div_ceil(36));
    rows(song, song.piece(word, line.len().div_ceil(count)).0)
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
    // Rows lean one way until a big one, then the other way.
    let mut lean = -1.;
    for (k, (row, run)) in rows.iter().zip(runs).enumerate() {
        let seed = row.words.start;
        let size = if row.loud {
            (w * 0.62 / run.width).min(h * 0.38)
        } else {
            (w * 0.36 / run.width).min(h * 0.14)
        };
        let wide = run.width * size;
        // A short word leaves room for the small ones on its right.
        if let (false, Some((edge, long))) = (row.loud, before)
            && long < w * 0.36
        {
            let at = (edge + wide / 2. + w * 0.02, y - size * 0.9);
            poses.push(Pose::new(at, size, lean * 6.));
            before = None;
            continue;
        }
        if row.loud && k < 2 && dice(seed, 5) < 0.3 {
            lean = -lean
        }
        let turn = lean * if row.loud { 8. } else { 4.5 };
        let rise = wide * f64::to_radians(turn).sin().abs();
        let tall = size * 0.74 + rise * 0.8 + h * 0.035;
        // They all start near the same edge.
        let shift = wide / 2. + w * 0.07 * (dice(seed, 7) - 0.5);
        poses.push(Pose::new((shift, y + tall / 2.), size, turn));
        y += tall;
        before = row.loud.then_some((shift + wide / 2., wide));
        if row.loud {
            lean = -lean
        }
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
    let next = rows[rows.len() - 1].words.end;
    let until = song.words[next - 1].until;
    let end = song.words.get(next).map_or(until, |w| w.at.min(until));
    let gone = unit((t - end + 0.13) / 0.15);
    for (k, row) in rows[..seen].iter().enumerate() {
        let mut pose = old.get(k).map_or(new[k], |o| o.mix(new[k], moved));
        pose.at.0 -= gone * gone * w * 0.55;
        let run = &runs[k];
        let seed = row.words.start;
        let (a, b) = match (row.loud, k) {
            (true, _) => (0xFFFFFF, 0x9468F4),
            (false, 0) => (0xA8FFF6, 0x5FEBE0),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{activity::Track, lyrics::Lyrics};
    fn cards(line: &str) -> Vec<Vec<String>> {
        let lyrics = Lyrics::lrc(&format!("[00:01.00]{line}\n[00:09.00]end"));
        let song = Song::new(&Track::default(), lyrics.as_ref());
        let mut out = Vec::new();
        let mut word = 0;
        while song.words[word].line == 0 {
            let rows = card(&song, word);
            assert_eq!(rows[0].words.start, word);
            word = rows[rows.len() - 1].words.end;
            out.push(rows.iter().map(|r| text(&song, r)).collect())
        }
        out
    }
    #[test]
    fn a_line_stays_whole() {
        assert_eq!(
            cards("We don't follow the falling stars"),
            [["WE DON'T", "FOLLOW", "THE FALLING", "STARS"]]
        );
        assert_eq!(
            cards("Oh my, it's a long way"),
            [["OH", "MY, IT'S A", "LONG WAY"]]
        );
        assert_eq!(cards("Drink water"), [["DRINK", "WATER"]]);
        assert_eq!(cards("love"), [["LOVE"]]);
    }
    #[test]
    fn a_long_line_is_cut() {
        let cards = cards("one two three four five six seven eight nine ten eleven twelve");
        assert_eq!(cards.len(), 2);
        assert!(cards.iter().all(|c| c.len() <= ROWS));
        let words: usize = cards.iter().flatten().map(|r| r.split(' ').count()).sum();
        assert_eq!(words, 12);
    }
}
