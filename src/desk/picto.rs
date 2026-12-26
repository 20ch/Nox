//! A few flat pictures beside the words. Drawn on a grid of 24, centred, one unit tall.
use super::draw::{P, Seg, oval, poly, star};
use std::sync::OnceLock;

pub fn path(mark: &str) -> Option<&'static [Seg]> {
    static ALL: OnceLock<Vec<(&str, Vec<Seg>)>> = OnceLock::new();
    ALL.get_or_init(|| {
        [
            ("🚗", car()),
            ("❤️", heart()),
            ("⭐", stars()),
            ("🌙", moon()),
            ("☀️", sun()),
            ("🏠", house()),
            ("🍷", glass()),
            ("🏙️", city()),
            ("🍂", leaf()),
            ("⚡", bolt()),
            ("🔥", flame()),
            ("🎵", note()),
            ("💧", drop()),
        ]
        .into_iter()
        .map(|(mark, path)| {
            let grid = |p: P| ((p.0 - 12.) / 24., (p.1 - 12.) / 24.);
            (mark, super::draw::trace(&path, grid))
        })
        .collect()
    })
    .iter()
    .find(|(m, _)| *m == mark)
    .map(|(_, p)| p.as_slice())
}
fn join(parts: impl IntoIterator<Item = Vec<Seg>>) -> Vec<Seg> {
    parts.into_iter().flatten().collect()
}
/// A hole: the same outline the other way round.
fn hole(points: &[P]) -> Vec<Seg> {
    poly(points.iter().rev().copied())
}
fn car() -> Vec<Seg> {
    let body = [
        (2., 11.),
        (4., 10.),
        (6., 4.),
        (18., 4.),
        (20., 10.),
        (22., 11.),
        (22., 18.),
        (20.5, 18.),
        (20.5, 21.),
        (17., 21.),
        (17., 18.),
        (7., 18.),
        (7., 21.),
        (3.5, 21.),
        (3.5, 18.),
        (2., 18.),
    ];
    join([
        poly(body),
        hole(&[(6.3, 10.), (7.6, 6.), (16.4, 6.), (17.7, 10.)]),
        hole(&[(4., 13.), (7., 13.), (7., 15.5), (4., 15.5)]),
        hole(&[(17., 13.), (20., 13.), (20., 15.5), (17., 15.5)]),
        hole(&[(9., 13.4), (15., 13.4), (15., 15.), (9., 15.)]),
    ])
}
fn heart() -> Vec<Seg> {
    vec![
        Seg::Move((12., 21.5)),
        Seg::Cubic((4., 15.5), (1.5, 11.5), (1.5, 8.2)),
        Seg::Cubic((1.5, 1.8), (9.5, 0.8), (12., 6.2)),
        Seg::Cubic((14.5, 0.8), (22.5, 1.8), (22.5, 8.2)),
        Seg::Cubic((22.5, 11.5), (20., 15.5), (12., 21.5)),
        Seg::Close,
    ]
}
fn stars() -> Vec<Seg> {
    poly((0..10).map(|k| {
        let (sin, cos) = (f64::from(k) * std::f64::consts::PI / 5.).sin_cos();
        let r = if k % 2 == 0 { 11.5 } else { 5. };
        (12. + sin * r, 12.8 - cos * r)
    }))
}
fn moon() -> Vec<Seg> {
    vec![
        Seg::Move((15., 1.5)),
        Seg::Cubic((6., 5.5), (6., 17.5), (21.5, 17.)),
        Seg::Cubic((17., 24.), (2., 24.), (2., 12.)),
        Seg::Cubic((2., 5.), (8., 1.), (15., 1.5)),
        Seg::Close,
    ]
}
fn sun() -> Vec<Seg> {
    let ray = |k: i32| {
        let (sin, cos) = (f64::from(k) * std::f64::consts::FRAC_PI_4).sin_cos();
        let p = move |d: f64, side: f64| (12. + cos * d - sin * side, 12. + sin * d + cos * side);
        poly([p(7.8, -1.), p(11.5, -1.), p(11.5, 1.), p(7.8, 1.)])
    };
    join((0..8).map(ray).chain([oval((12., 12.), 5.6, 5.6)]))
}
fn house() -> Vec<Seg> {
    join([
        poly([
            (12., 2.),
            (23., 12.),
            (20., 12.),
            (20., 22.),
            (4., 22.),
            (4., 12.),
            (1., 12.),
        ]),
        hole(&[(10., 15.), (14., 15.), (14., 22.), (10., 22.)]),
    ])
}
fn glass() -> Vec<Seg> {
    vec![
        Seg::Move((5.5, 1.5)),
        Seg::Line((18.5, 1.5)),
        Seg::Cubic((20., 9.), (18., 13.5), (13., 14.)),
        Seg::Line((13., 20.5)),
        Seg::Line((17., 20.5)),
        Seg::Line((17., 22.5)),
        Seg::Line((7., 22.5)),
        Seg::Line((7., 20.5)),
        Seg::Line((11., 20.5)),
        Seg::Line((11., 14.)),
        Seg::Cubic((6., 13.5), (4., 9.), (5.5, 1.5)),
        Seg::Close,
    ]
}
fn city() -> Vec<Seg> {
    let window = |x: f64, y: f64| hole(&[(x, y), (x + 2., y), (x + 2., y + 2.), (x, y + 2.)]);
    join([
        poly([
            (2., 10.),
            (8., 10.),
            (8., 2.),
            (16., 2.),
            (16., 7.),
            (22., 7.),
            (22., 22.),
            (2., 22.),
        ]),
        window(9.6, 4.5),
        window(12.6, 4.5),
        window(9.6, 9.),
        window(12.6, 9.),
        window(4., 13.),
        window(18., 10.5),
        window(18., 15.),
        window(4., 17.),
    ])
}
fn leaf() -> Vec<Seg> {
    join([
        vec![
            Seg::Move((21.5, 2.5)),
            Seg::Cubic((22.5, 14.), (17., 20.), (7.5, 17.8)),
            Seg::Line((3.5, 22.)),
            Seg::Line((2.2, 20.7)),
            Seg::Line((6.2, 16.5)),
            Seg::Cubic((4., 7.), (10., 1.5), (21.5, 2.5)),
            Seg::Close,
        ],
        hole(&[(8., 16.2), (17., 7.), (17.6, 7.6), (8.8, 16.6)]),
    ])
}
fn bolt() -> Vec<Seg> {
    poly([
        (14., 1.),
        (4., 14.),
        (11., 14.),
        (9., 23.),
        (20., 9.5),
        (12.8, 9.5),
    ])
}
fn flame() -> Vec<Seg> {
    vec![
        Seg::Move((12.5, 1.)),
        Seg::Cubic((14., 7.), (20.5, 9.), (20.5, 15.)),
        Seg::Cubic((20.5, 20.), (16.8, 23.), (12., 23.)),
        Seg::Cubic((7.2, 23.), (3.5, 20.), (3.5, 15.)),
        Seg::Cubic((3.5, 11.5), (5., 9.5), (6.5, 8.)),
        Seg::Cubic((7., 10.5), (8., 11.5), (9.2, 12.)),
        Seg::Cubic((8.5, 7.5), (9.5, 3.5), (12.5, 1.)),
        Seg::Close,
    ]
}
fn note() -> Vec<Seg> {
    join([
        poly([
            (8., 4.),
            (21., 1.5),
            (21., 17.),
            (19., 17.),
            (19., 6.5),
            (10., 8.3),
            (10., 19.5),
            (8., 19.5),
        ]),
        oval((6.6, 19.5), 3.4, 2.8),
        oval((17.6, 17.), 3.4, 2.8),
    ])
}
fn drop() -> Vec<Seg> {
    vec![
        Seg::Move((12., 1.)),
        Seg::Cubic((16., 7.), (20., 11.), (20., 15.)),
        Seg::Cubic((20., 26.), (4., 26.), (4., 15.)),
        Seg::Cubic((4., 11.), (8., 7.), (12., 1.)),
        Seg::Close,
    ]
}
/// Six thick arms around a point.
pub fn asterisk(at: P, size: f64, turn: f64) -> Vec<Seg> {
    let arm = |k: i32| {
        let (sin, cos) = (turn + f64::from(k) * std::f64::consts::FRAC_PI_3).sin_cos();
        let p = move |d: f64, side: f64| {
            (
                at.0 + (cos * d - sin * side) * size,
                at.1 + (sin * d + cos * side) * size,
            )
        };
        poly([p(0., -0.09), p(0.5, -0.14), p(0.5, 0.14), p(0., 0.09)])
    };
    join((0..6).map(arm))
}
/// Seen beside the text of the last style.
pub fn spark(at: P, size: f64, turn: f64) -> Vec<Seg> {
    star(at, size, size, turn, 0.42)
}
