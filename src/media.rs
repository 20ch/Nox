//! The adapter only interpolates known positions. No metadata becomes code.
use crate::activity::{Action, Repeat, Track};
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Player {
    Music,
    Spotify,
    /// The Liner desktop player, read through its local socket.
    Liner,
}
impl Player {
    pub const ALL: [Self; 3] = [Self::Music, Self::Spotify, Self::Liner];
    pub fn name(self) -> &'static str {
        match self {
            Self::Music => "Music",
            Self::Spotify => "Spotify",
            Self::Liner => "Liner",
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Self::Music => "com.apple.Music",
            Self::Spotify => "com.spotify.client",
            Self::Liner => "com.hkamori.liner",
        }
    }
    pub fn parse(self, raw: &str, now: u64) -> Option<Track> {
        let mut fields = raw.trim_end_matches(['\n', '\r']).split('\u{1f}');
        let ms = |s: &str| {
            s.trim()
                .parse::<u64>()
                .ok()
                .filter(|v| *v <= 7 * 24 * 3600 * 1000)
        };
        let duration = ms(fields.next()?)?;
        let position = ms(fields.next()?)?.min(duration);
        let playing = match fields.next()? {
            "1" => true,
            "0" => false,
            _ => return None,
        };
        let shuffle = match fields.next()? {
            "1" => true,
            "0" => false,
            _ => return None,
        };
        let repeat = match fields.next()? {
            "0" => Repeat::Off,
            "1" => Repeat::All,
            "2" => Repeat::One,
            _ => return None,
        };
        let clean = |s: &str| {
            s.chars()
                .filter(|c| !c.is_control())
                .take(140)
                .collect::<String>()
        };
        let name = clean(fields.next()?);
        let artist = clean(fields.next()?);
        if name.trim().is_empty() || fields.next().is_some() {
            return None;
        }
        Some(Track {
            name,
            artist,
            duration,
            position,
            playing,
            shuffle,
            repeat,
            sampled: now,
            app: self.name().into(),
        })
    }
}
/// osascript source form for AppleScript data. Unknown formats fall back to
/// the vector equalizer, without writing anything to disk.
pub fn artwork(raw: &str) -> Option<Vec<u8>> {
    let value = raw.trim().strip_prefix("«data ")?.strip_suffix('»')?;
    if !value.is_ascii()
        || value.len() < 20
        || value.len() > 4_194_304
        || !value.len().is_multiple_of(2)
    {
        return None;
    }
    let bytes = (4..value.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).ok())
        .collect::<Option<Vec<_>>>()?;
    (bytes.starts_with(&[255, 216, 255]) || bytes.starts_with(b"\x89PNG\r\n\x1a\n"))
        .then_some(bytes)
}
/// The line Liner reads on its socket. Fixed words, one number at most.
pub fn order(action: Option<Action>) -> String {
    match action {
        Some(Action::Prev) => "prev".into(),
        Some(Action::Main) => "toggle".into(),
        Some(Action::Next) => "next".into(),
        Some(Action::Seek(percent)) => format!("seek {}", percent.min(100)),
        Some(Action::Shuffle) => "shuffle".into(),
        Some(Action::Repeat) => "repeat".into(),
        _ => "state".into(),
    }
}
/// Cover bytes sent by Liner: JPEG, PNG or WebP, at most 4 MiB.
pub fn picture(bytes: Vec<u8>) -> Option<Vec<u8>> {
    let webp = bytes.len() > 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP";
    let known =
        bytes.starts_with(&[255, 216, 255]) || bytes.starts_with(b"\x89PNG\r\n\x1a\n") || webp;
    (known && bytes.len() <= 4_194_304).then_some(bytes)
}
/// Cover address given by Spotify. Any other host is refused.
pub fn address(raw: &str) -> Option<&str> {
    let url = raw.trim();
    let id = url.strip_prefix("https://i.scdn.co/image/")?;
    let plain = id.bytes().all(|b| b.is_ascii_alphanumeric());
    (plain && (8..=128).contains(&id.len())).then_some(url)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fields() {
        let t = Player::Spotify
            .parse("2000\x1f3000\x1f1\x1f1\x1f2\x1fLune\x1fA\n", 23)
            .unwrap();
        assert_eq!((t.position, t.at(100), t.playing), (2000, 2000, true));
        assert_eq!((t.shuffle, t.repeat), (true, Repeat::One));
        for v in [
            "",
            "10\x1f20\x1f1\x1f0\x1f0\x1f\x1fa",
            "-1\x1f2\x1f1\x1f0\x1f0\x1ft\x1fa",
            "2\x1f0\x1f1\x1f0\x1f0\x1ft\x1fa\x1fb",
            "2\x1f0\x1f1\x1f0\x1f3\x1ft\x1fa",
        ] {
            assert!(Player::Music.parse(v, 0).is_none());
        }
    }
    #[test]
    fn liner_orders_are_fixed() {
        assert_eq!(order(None), "state");
        assert_eq!(order(Some(Action::Main)), "toggle");
        assert_eq!(order(Some(Action::Seek(250))), "seek 100");
        assert_eq!(order(Some(Action::Close)), "state");
        let t = Player::Liner
            .parse("1000\x1f400\x1f0\x1f0\x1f1\x1fNuit\x1fB", 5)
            .unwrap();
        assert_eq!((t.app.as_str(), t.repeat), ("Liner", Repeat::All));
    }
    #[test]
    fn liner_pictures_are_images() {
        assert!(picture(b"\x89PNG\r\n\x1a\nrest".to_vec()).is_some());
        assert!(picture(b"RIFF\0\0\0\0WEBPVP8 ".to_vec()).is_some());
        for bad in [&b""[..], b"<html>", b"RIFF\0\0\0\0WAVEfmt "] {
            assert!(picture(bad.to_vec()).is_none())
        }
    }
    #[test]
    fn covers_come_from_one_host() {
        let good = "https://i.scdn.co/image/ab67616d0000b273";
        assert_eq!(address(&format!("{good}\n")), Some(good));
        for bad in [
            "",
            "http://i.scdn.co/image/ab67616d0000b273",
            "https://i.scdn.co.example/image/ab67616d0000b273",
            "https://i.scdn.co/image/../ab67616d0000b273",
            "https://i.scdn.co/image/",
        ] {
            assert!(address(bad).is_none())
        }
    }
    #[test]
    fn cover_is_bounded() {
        assert_eq!(artwork("«data PNG 89504E470D0A1A0A»").unwrap().len(), 8);
        for x in ["", "«data JPEGééééééééé»", "«data JPEG0102030405060708»"] {
            assert!(artwork(x).is_none())
        }
    }
}
