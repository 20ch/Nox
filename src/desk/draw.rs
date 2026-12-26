//! Shapes, type and motion shared by every style.
use std::rc::Rc;

pub type P = (f64, f64);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seg {
    Move(P),
    Line(P),
    Cubic(P, P, P),
    Close,
}
impl Seg {
    fn map(self, f: &impl Fn(P) -> P) -> Self {
        match self {
            Self::Move(p) => Self::Move(f(p)),
            Self::Line(p) => Self::Line(f(p)),
            Self::Cubic(a, b, c) => Self::Cubic(f(a), f(b), f(c)),
            Self::Close => Self::Close,
        }
    }
    pub fn end(self) -> Option<P> {
        match self {
            Self::Move(p) | Self::Line(p) | Self::Cubic(_, _, p) => Some(p),
            Self::Close => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    /// The heaviest system face.
    Heavy,
    /// High contrast serif, as in fashion titles.
    Serif,
    /// Handwriting.
    Script,
}
impl Face {
    /// Height of capitals and of small letters, in ems.
    pub fn cap(self) -> f64 {
        0.71
    }
    pub fn small(self) -> f64 {
        match self {
            Self::Heavy => 0.54,
            Self::Serif => 0.46,
            Self::Script => 0.33,
        }
    }
    fn track(self) -> f64 {
        match self {
            Self::Heavy => -0.018,
            Self::Serif | Self::Script => 0.,
        }
    }
}
/// One letter of a word, in ems. The baseline is at zero.
#[derive(Clone, Debug, PartialEq)]
pub struct Glyph {
    pub path: Vec<Seg>,
    pub x: f64,
    pub w: f64,
}
/// The fonts of the machine. Answers are asked again on every frame, so they are kept.
pub trait Type {
    fn shape(&mut self, face: Face, text: &str) -> Rc<[Glyph]>;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fill {
    Flat(u32),
    /// From one point to another.
    Fade(P, u32, P, u32),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub id: u64,
    pub path: Vec<Seg>,
    pub fill: Option<Fill>,
    /// Colour and thickness.
    pub line: Option<(u32, f64)>,
    pub alpha: f64,
}
/// An emoji. Drawn small then magnified, it looks like a pixel sticker.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sticker {
    pub id: u64,
    pub mark: &'static str,
    pub at: P,
    pub size: f64,
    pub turn: f64,
    pub alpha: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Shape(Shape),
    Sticker(Sticker),
}
impl Item {
    pub fn alpha(&mut self) -> &mut f64 {
        match self {
            Self::Shape(s) => &mut s.alpha,
            Self::Sticker(s) => &mut s.alpha,
        }
    }
    fn id(&self) -> u64 {
        match self {
            Self::Shape(s) => s.id,
            Self::Sticker(s) => s.id,
        }
    }
}
/// Shadow or glow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cast {
    pub color: u32,
    pub alpha: f64,
    pub radius: f64,
    pub drop: P,
}
/// Soft round light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blob {
    pub at: P,
    pub size: P,
    pub color: u32,
    pub alpha: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Back {
    /// Colours along a line between two points.
    pub from: P,
    pub to: P,
    pub stops: Vec<(f64, u32)>,
    pub blobs: Vec<Blob>,
    /// Album cover over the whole screen: zoom, shift and the darkness laid over it.
    pub cover: Option<(f64, P, f64)>,
}
impl Back {
    pub fn flat(color: u32) -> Self {
        Self::fade((0., 0.), color, (0., 1.), color)
    }
    pub fn fade(from: P, a: u32, to: P, b: u32) -> Self {
        Self {
            from,
            to,
            stops: vec![(0., a), (1., b)],
            blobs: Vec::new(),
            cover: None,
        }
    }
    pub fn blob(mut self, at: P, size: P, color: u32, alpha: f64) -> Self {
        self.blobs.push(Blob {
            at,
            size,
            color,
            alpha,
        });
        self
    }
}

pub fn lerp(a: f64, b: f64, k: f64) -> f64 {
    a + (b - a) * k
}
pub fn point(a: P, b: P, k: f64) -> P {
    (lerp(a.0, b.0, k), lerp(a.1, b.1, k))
}
pub fn mix(a: u32, b: u32, k: f64) -> u32 {
    [16, 8, 0].iter().fold(0, |out, s| {
        let part = |c: u32| f64::from(c >> s & 255);
        out | (lerp(part(a), part(b), k.clamp(0., 1.)).round() as u32) << s
    })
}
pub fn unit(x: f64) -> f64 {
    x.clamp(0., 1.)
}
/// Slow, fast, slow.
pub fn ease(x: f64) -> f64 {
    let x = unit(x);
    x * x * x * (x * (x * 6. - 15.) + 10.)
}
/// Fast then slow.
pub fn out(x: f64) -> f64 {
    1. - (1. - unit(x)).powi(4)
}
/// Goes past the end, then settles.
pub fn spring(x: f64) -> f64 {
    let x = unit(x) - 1.;
    1. + 2.9 * x * x * x + 1.9 * x * x
}
/// The same number for the same seed, between zero and one.
pub fn dice(seed: usize, salt: u64) -> f64 {
    let mut x = (seed as u64)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(salt.wrapping_mul(0xD1B5_4A32_D192_ED03))
        ^ 0x5851_F42D;
    x = (x ^ x >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ x >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
    (x ^ x >> 31) as u32 as f64 / f64::from(u32::MAX)
}
pub fn trace(path: &[Seg], f: impl Fn(P) -> P) -> Vec<Seg> {
    path.iter().map(|s| s.map(&f)).collect()
}
/// As `trace` for maps that bend lines: every side is cut first.
pub fn bend(path: &[Seg], cuts: usize, f: impl Fn(P) -> P) -> Vec<Seg> {
    let mut out = Vec::with_capacity(path.len() * cuts);
    let (mut last, mut first) = ((0., 0.), (0., 0.));
    let side = |out: &mut Vec<Seg>, a: P, b: P| {
        for k in 1..=cuts {
            out.push(Seg::Line(f(point(a, b, k as f64 / cuts as f64))))
        }
    };
    for seg in path {
        match *seg {
            Seg::Move(p) => {
                first = p;
                out.push(Seg::Move(f(p)))
            }
            Seg::Line(p) => side(&mut out, last, p),
            Seg::Cubic(a, b, c) => {
                for k in 1..=cuts + 1 {
                    let k = k as f64 / (cuts + 1) as f64;
                    let (p, q, r) = (point(last, a, k), point(a, b, k), point(b, c, k));
                    out.push(Seg::Line(f(point(point(p, q, k), point(q, r, k), k))))
                }
            }
            Seg::Close => {
                side(&mut out, last, first);
                out.push(Seg::Close)
            }
        }
        last = seg.end().unwrap_or(first);
    }
    out
}
pub fn poly(points: impl IntoIterator<Item = P>) -> Vec<Seg> {
    let mut path: Vec<_> = points.into_iter().map(Seg::Line).collect();
    if let Some(Seg::Line(p)) = path.first().copied() {
        path[0] = Seg::Move(p);
        path.push(Seg::Close);
    }
    path
}
pub fn oval(at: P, rx: f64, ry: f64) -> Vec<Seg> {
    const K: f64 = 0.5523;
    let p = |x: f64, y: f64| (at.0 + x * rx, at.1 + y * ry);
    vec![
        Seg::Move(p(1., 0.)),
        Seg::Cubic(p(1., K), p(K, 1.), p(0., 1.)),
        Seg::Cubic(p(-K, 1.), p(-1., K), p(-1., 0.)),
        Seg::Cubic(p(-1., -K), p(-K, -1.), p(0., -1.)),
        Seg::Cubic(p(K, -1.), p(1., -K), p(1., 0.)),
        Seg::Close,
    ]
}
/// Four points joined by hollow sides. `pinch` pulls the sides inwards.
pub fn star(at: P, rx: f64, ry: f64, turn: f64, pinch: f64) -> Vec<Seg> {
    let (sin, cos) = turn.sin_cos();
    let p = |x: f64, y: f64| {
        let (x, y) = (x * rx, y * ry);
        (at.0 + x * cos - y * sin, at.1 + x * sin + y * cos)
    };
    let tips = [(1., 1.), (-1., 1.), (-1., -1.), (1., -1.)];
    let mut path = vec![Seg::Move(p(1., 1.))];
    for k in 0..4 {
        let (a, b): (P, P) = (tips[k], tips[(k + 1) % 4]);
        let pull = |t: P, o: P| p(lerp(t.0, o.0, 0.3) * pinch, lerp(t.1, o.1, 0.3) * pinch);
        path.push(Seg::Cubic(pull(a, b), pull(b, a), p(b.0, b.1)));
    }
    path.push(Seg::Close);
    path
}

/// Where a word goes: its centre on the screen, its size and its angle in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub at: P,
    pub size: f64,
    pub turn: f64,
}
impl Pose {
    pub fn new(at: P, size: f64, turn: f64) -> Self {
        Self { at, size, turn }
    }
    pub fn mix(self, to: Self, k: f64) -> Self {
        Self {
            at: point(self.at, to.at, k),
            size: lerp(self.size, to.size, k),
            turn: lerp(self.turn, to.turn, k),
        }
    }
    /// From ems around the centre to the screen.
    pub fn map(self, p: P) -> P {
        let (sin, cos) = self.turn.to_radians().sin_cos();
        let (x, y) = (p.0 * self.size, p.1 * self.size);
        (self.at.0 + x * cos - y * sin, self.at.1 + x * sin + y * cos)
    }
}
#[derive(Clone)]
pub struct Run {
    pub face: Face,
    pub glyphs: Rc<[Glyph]>,
    pub width: f64,
}
impl Run {
    pub fn len(&self) -> usize {
        self.glyphs.len()
    }
    pub fn x(&self, k: usize) -> f64 {
        self.glyphs[k].x + k as f64 * self.face.track()
    }
    /// Right side of the first `n` letters.
    pub fn edge(&self, n: usize) -> f64 {
        n.min(self.len())
            .checked_sub(1)
            .map_or(0., |k| self.x(k) + self.glyphs[k].w)
    }
    /// Middle of a letter from the middle of the word.
    pub fn middle(&self, k: usize) -> f64 {
        self.x(k) + self.glyphs[k].w / 2. - self.width / 2.
    }
}

pub struct Pen<'a> {
    font: &'a mut dyn Type,
    pub items: Vec<Item>,
    pub w: f64,
    pub h: f64,
}
impl<'a> Pen<'a> {
    pub fn new(font: &'a mut dyn Type, w: f64, h: f64) -> Self {
        Self {
            font,
            items: Vec::new(),
            w,
            h,
        }
    }
    pub fn run(&mut self, face: Face, text: &str) -> Run {
        let glyphs = self.font.shape(face, text);
        let n = glyphs.len();
        let width =
            glyphs.last().map_or(0., |g| g.x + g.w) + face.track() * n.saturating_sub(1) as f64;
        Run {
            face,
            glyphs,
            width: width.max(0.05),
        }
    }
    pub fn shape(&mut self, id: u64, path: Vec<Seg>, fill: Fill, alpha: f64) {
        if alpha > 0. && !path.is_empty() {
            self.items.push(Item::Shape(Shape {
                id,
                path,
                fill: Some(fill),
                line: None,
                alpha,
            }))
        }
    }
    pub fn line(&mut self, id: u64, path: Vec<Seg>, color: u32, thick: f64, alpha: f64) {
        if alpha > 0. && !path.is_empty() {
            self.items.push(Item::Shape(Shape {
                id,
                path,
                fill: None,
                line: Some((color, thick)),
                alpha,
            }))
        }
    }
    pub fn sticker(
        &mut self,
        id: u64,
        mark: &'static str,
        at: P,
        size: f64,
        turn: f64,
        alpha: f64,
    ) {
        if alpha > 0. && size > 1. {
            self.items.push(Item::Sticker(Sticker {
                id,
                mark,
                at,
                size,
                turn,
                alpha,
            }))
        }
    }
    /// Draws a word. `show` gives the opacity and the growth of each letter.
    /// Letters that have settled share one shape.
    pub fn word(
        &mut self,
        id: u64,
        run: &Run,
        pose: Pose,
        fill: Fill,
        alpha: f64,
        show: impl Fn(usize) -> (f64, f64),
    ) {
        let mid = run.face.cap() / 2.;
        let mut whole = Vec::new();
        for (k, glyph) in run.glyphs.iter().enumerate() {
            let (seen, grown) = show(k);
            if seen <= 0. || glyph.path.is_empty() {
                continue;
            }
            let (x, c) = (run.x(k) - run.width / 2., run.middle(k));
            let path = trace(&glyph.path, |p| {
                pose.map((c + (p.0 + x - c) * grown, (p.1 + mid) * grown))
            });
            if seen >= 1. && (grown - 1.).abs() < 1e-6 {
                whole.extend(path)
            } else {
                self.shape(id + 1 + k as u64, path, fill, seen * alpha)
            }
        }
        self.shape(id, whole, fill, alpha)
    }
    /// Straight streaks that fly out from a point.
    pub fn sparks(&mut self, id: u64, seed: usize, at: P, age: f64, count: usize, color: u32) {
        const LIFE: f64 = 0.42;
        for k in 0..count {
            let r = |salt| dice(seed * 31 + k, salt);
            let age = (age - r(1) * 0.16) / (LIFE * (0.7 + 0.6 * r(2)));
            if !(0. ..1.).contains(&age) {
                continue;
            }
            let (sin, cos) = (r(3) * std::f64::consts::TAU).sin_cos();
            let far = self.h * (0.22 + 0.5 * r(4) + 0.45 * out(age));
            let long = self.h * 0.05 * (0.5 + r(5)) * (1. - age);
            let thick = self.h * 0.0011;
            let p = |d: f64, side: f64| {
                (
                    at.0 + (cos * d) * 1.35 - sin * side,
                    at.1 + sin * d + cos * side,
                )
            };
            let path = poly([p(far, 0.), p(far + long, thick), p(far + long, -thick)]);
            self.shape(id + k as u64, path, Fill::Flat(color), 0.75 * (1. - age))
        }
    }
}

/// Leaves a trail behind whatever moved since the frame before.
pub fn blur(now: Vec<Item>, before: &[Item], h: f64) -> Vec<Item> {
    let step = h * 0.007;
    // Many words at once share fewer copies.
    let most = (90 / now.len().max(1)).clamp(3, 9);
    let mut out = Vec::with_capacity(now.len());
    for item in now {
        let old = before.iter().find(|o| o.id() == item.id());
        match (item, old) {
            (Item::Shape(s), Some(Item::Shape(o)))
                if s.path.len() == o.path.len() && s.fill.is_some() =>
            {
                let far = s
                    .path
                    .iter()
                    .zip(&o.path)
                    .step_by(5)
                    .filter_map(|(a, b)| Some((a.end()?, b.end()?)))
                    .map(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1))
                    .fold(0., f64::max);
                let n = ((far / step) as usize).min(most) + 1;
                if n < 3 {
                    out.push(Item::Shape(s));
                    continue;
                }
                // Faster is fainter, and all the copies together stay readable.
                let solid = lerp(0.97, 0.72, unit(far / (h * 0.2)));
                let alpha = 1. - (1. - solid).powf(1. / n as f64);
                for k in 0..n {
                    let k = k as f64 / (n - 1) as f64;
                    out.push(Item::Shape(Shape {
                        path: between(&o.path, &s.path, k),
                        alpha: s.alpha * alpha,
                        ..s.clone()
                    }))
                }
            }
            (item, _) => out.push(item),
        }
    }
    out
}
fn between(a: &[Seg], b: &[Seg], k: f64) -> Vec<Seg> {
    a.iter()
        .zip(b)
        .map(|(a, b)| match (*a, *b) {
            (Seg::Move(a), Seg::Move(b)) => Seg::Move(point(a, b, k)),
            (Seg::Line(a), Seg::Line(b)) => Seg::Line(point(a, b, k)),
            (Seg::Cubic(a, b, c), Seg::Cubic(x, y, z)) => {
                Seg::Cubic(point(a, x, k), point(b, y, k), point(c, z, k))
            }
            (_, b) => b,
        })
        .collect()
}
