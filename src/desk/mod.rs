//! Lyrics on the desktop. Pure: a song position goes in, shapes come out, y grows downwards.
mod draw;
mod elastic;
mod fisheye;
mod picto;
mod quote;
mod rush;
mod sticker;
mod stomp;
mod tower;
mod words;

pub use draw::{
    Back, Blob, Cast, Face, Fill, Glyph, Item, P, Seg, Shape, Sticker, Type, lerp, mix,
};
pub use words::{Song, Word, emoji};

use draw::Pen;

/// Words land a little early: the eye needs a moment to read them.
const LEAD: f64 = 0.06;
/// Time a frame stays exposed. Longer trails than a camera, on purpose.
const SHUTTER: f64 = 0.034;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Style {
    #[default]
    Stomp,
    Tower,
    Rush,
    Fisheye,
    Elastic,
    Sticker,
    Quote,
}
impl Style {
    pub const ALL: [Self; 7] = [
        Self::Stomp,
        Self::Tower,
        Self::Rush,
        Self::Fisheye,
        Self::Elastic,
        Self::Sticker,
        Self::Quote,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Stomp => "Stomp",
            Self::Tower => "Tower",
            Self::Rush => "Rush",
            Self::Fisheye => "Fisheye",
            Self::Elastic => "Elastic",
            Self::Sticker => "Sticker",
            Self::Quote => "Quote",
        }
    }
    pub fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.name() == name)
    }
}

/// Everything drawn at one instant, back to front.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub back: Back,
    /// One shadow or glow under all the items.
    pub cast: Option<Cast>,
    pub items: Vec<Item>,
}

/// The screen at `t` seconds. `still` drops the trails for people who reduce motion.
pub fn scene(
    song: &Song,
    style: Style,
    t: f64,
    w: f64,
    h: f64,
    still: bool,
    font: &mut dyn Type,
) -> Scene {
    let t = song.time(t) + LEAD;
    let mut now = shot(song, style, t, w, h, font);
    if !still {
        let before = shot(song, style, t - SHUTTER, w, h, font);
        now.items = draw::blur(now.items, &before.items, h);
    }
    now
}
fn shot(song: &Song, style: Style, t: f64, w: f64, h: f64, font: &mut dyn Type) -> Scene {
    let mut pen = Pen::new(font, w, h);
    let word = song.current(t);
    let (back, cast) = match style {
        Style::Stomp => stomp::draw(&mut pen, song, word, t),
        Style::Tower => tower::draw(&mut pen, song, word, t),
        Style::Rush => rush::draw(&mut pen, song, word, t),
        Style::Fisheye => fisheye::draw(&mut pen, song, word, t),
        Style::Elastic => elastic::draw(&mut pen, song, word, t),
        Style::Sticker => sticker::draw(&mut pen, song, word, t),
        Style::Quote => quote::draw(&mut pen, song, word, t),
    };
    // Long silences empty the screen.
    let left = word.map_or(0., |i| 1. - draw::ease((t - song.words[i].until) / 0.5));
    let mut items = pen.items;
    for item in &mut items {
        *item.alpha() *= left;
    }
    items.retain_mut(|i| *i.alpha() > 0.004);
    Scene { back, cast, items }
}
