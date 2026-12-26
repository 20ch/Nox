//! The words of a line fly at the viewer, one behind the other.
use super::{Song, draw::*, words::emoji};

pub fn draw(pen: &mut Pen, song: &Song, word: Option<usize>, t: f64) -> (Back, Option<Cast>) {
    let (w, h) = (pen.w, pen.h);
    let sway = |speed: f64, by: f64| 0.5 + (t * speed).sin() * by;
    let back = Back::fade((0., 0.), 0x4A0420, (w * 0.75, h), 0xF03A55)
        .blob(
            (w * (0.42 + 0.1 * sway(0.31, 0.5)), h * 0.42),
            (w * 0.62, h * 0.5),
            0xF4083F,
            0.95,
        )
        .blob(
            (w * (0.5 + 0.1 * sway(0.23, 0.5)), h * 1.02),
            (w * 0.42, h * 0.62),
            0xFFB3B4,
            0.95,
        )
        .blob((w * 0.95, h * 0.78), (w * 0.2, h * 0.24), 0xD9A0B0, 0.6)
        .blob((w * 0.02, h * 0.12), (w * 0.24, h * 0.42), 0x160010, 0.95)
        .blob((w * 0.74, h * -0.06), (w * 0.42, h * 0.3), 0x1B0016, 0.9);
    let Some(now) = word else {
        return (back, None);
    };
    let at = song.words[now].at;
    let long = song.words[now].length();
    // Where the viewer is along the row of words.
    let head = now as f64 - 1.
        + ease((t - at + 0.03) / (long * 0.85).min(0.3))
        + 0.035 * unit((t - at) / long);
    for k in (now.saturating_sub(1)..(now + 5).min(song.words.len())).rev() {
        let u = k as f64 - head;
        let scale = if u < 0. {
            (-u * 2.7).exp()
        } else {
            1. / (1. + 2.15 * u)
        };
        let seen = if u < 0. { 1. + u * 1.12 } else { unit(4.2 - u) };
        // The next line waits for its turn.
        if seen <= 0.02 || song.words[k].at - song.words[now].at > 4. {
            continue;
        }
        let run = pen.run(Face::Heavy, &song.words[k].text);
        let size = (w * 0.54 / run.width).min(h * 0.25) * scale;
        let side = if k % 2 == 0 { -1. } else { 1. };
        // Words to come touch the middle line, left then right.
        let x = w * 0.5 + side * run.width * size * 0.52 * ease(u);
        let pose = Pose::new((x, h * (0.19 + 0.26 * scale)), size, 0.);
        let far = unit(u * 1.3);
        let color = mix(0xF7DBF6, 0xA5808C, far);
        let id = k as u64 * 64;
        pen.word(
            id,
            &run,
            pose,
            Fill::Flat(color),
            seen * lerp(1., 0.86, far),
            |_| (1., 1.),
        );
        if let (true, Some(icon)) = (
            u.abs() < 0.9,
            emoji(&song.words[k].text).and_then(super::picto::path),
        ) {
            let size = h * 0.032 * scale;
            let at = pose.map((run.width / 2. + 0.2, 0.));
            let icon = trace(icon, |p| (at.0 + p.0 * size, at.1 + p.1 * size));
            pen.shape(id + 60, icon, Fill::Flat(color), seen * (1. - far))
        }
    }
    pen.sparks(1 << 40, now, (w * 0.5, h * 0.4), t - at, 9, 0xFFD9E4);
    (back, None)
}
