//! From lyrics to words with a time each.
use crate::{activity::Track, lyrics::Lyrics};
use std::ops::Range;

const WORDS: usize = 4000;

#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    /// Seconds from the start of the song.
    pub at: f64,
    /// When the next word starts, or when the singer stops.
    pub end: f64,
    /// Leaves the screen after this.
    pub until: f64,
    pub line: usize,
}
impl Word {
    pub fn length(&self) -> f64 {
        (self.end - self.at).max(0.05)
    }
    pub fn letters(&self) -> usize {
        self.text.chars().filter(|c| c.is_alphanumeric()).count()
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Song {
    pub words: Vec<Word>,
    pub lines: Vec<Range<usize>>,
    /// Starts over after this many seconds.
    turn: Option<f64>,
}
impl Song {
    /// Timed lyrics when there are some. The title and the artist otherwise, again and again.
    pub fn new(track: &Track, lyrics: Option<&Lyrics>) -> Self {
        let mut song = Self::default();
        match lyrics.filter(|l| l.synced) {
            Some(lyrics) => {
                let first = lyrics.lines.iter().find(|l| !l.text.is_empty());
                let first = first.map_or(0., |l| l.at as f64 / 1000.);
                if first > 4. {
                    song.credits(track, 0.5, first - 0.4)
                }
                let end =
                    track.duration.max(lyrics.lines.last().map_or(0, |l| l.at)) as f64 / 1000. + 4.;
                for (k, line) in lyrics.lines.iter().enumerate() {
                    let next = lyrics.lines.get(k + 1).map_or(end, |l| l.at as f64 / 1000.);
                    song.line(&line.text, line.at as f64 / 1000., next)
                }
            }
            None => {
                song.credits(track, 0.3, 7.);
                song.turn = Some(7.4)
            }
        }
        // A word stays until the next one, or until a silence.
        for k in 1..song.words.len() {
            if song.words[k].at < song.words[k - 1].until + 0.4 {
                song.words[k - 1].until = f64::INFINITY
            }
        }
        song
    }
    fn credits(&mut self, track: &Track, at: f64, end: f64) {
        let half = at + ((end - at) / 2.).min(3.2);
        self.line(&track.name, at, half);
        self.line(&track.artist, half, end.min(half + 3.4))
    }
    /// Only the start of a line is known. Longer words get more of it.
    fn line(&mut self, text: &str, at: f64, next: f64) {
        let room = (WORDS - self.words.len()).min(60);
        let words: Vec<_> = split(text).into_iter().take(room).collect();
        if words.is_empty() || next <= at {
            return;
        }
        let weights: Vec<_> = words.iter().map(|w| 0.09 + 0.2 * beats(w)).collect();
        let whole: f64 = weights.iter().sum();
        let gap = next - at;
        // A singer fills most of a short line, and rests after a line with a lot of room.
        let sung = if gap < whole * 1.7 {
            gap * 0.94
        } else {
            whole * 1.3
        };
        let first = self.words.len();
        let line = self.lines.len();
        let mut from = at;
        for (text, weight) in words.into_iter().zip(weights) {
            let end = from + weight / whole * sung;
            self.words.push(Word {
                text,
                at: from,
                end,
                until: end,
                line,
            });
            from = end
        }
        if let Some(last) = self.words.last_mut() {
            last.end = next.min(last.end + 1.6);
            last.until = next.min(last.end + 1.2)
        }
        self.lines.push(first..self.words.len())
    }
    pub(super) fn time(&self, t: f64) -> f64 {
        self.turn.map_or(t, |turn| t.max(0.) % turn)
    }
    /// The word sung now, or the last one sung.
    pub fn current(&self, t: f64) -> Option<usize> {
        self.words.partition_point(|w| w.at <= t).checked_sub(1)
    }
    /// The words of the line of this one.
    pub(super) fn line_of(&self, word: usize) -> Range<usize> {
        self.lines[self.words[word].line].clone()
    }
    /// A line in pieces of at most `most` words. The piece that holds this word, and its rank.
    pub(super) fn piece(&self, word: usize, most: usize) -> (Range<usize>, usize) {
        let line = self.line_of(word);
        let count = line.len().div_ceil(most);
        let each = line.len().div_ceil(count);
        let k = (word - line.start) / each;
        let start = line.start + k * each;
        (
            start..(start + each).min(line.end),
            self.words[word].line * 5 + k,
        )
    }
}

fn wide(c: char) -> bool {
    matches!(c as u32, 0x0E00..=0x0E7F | 0x3040..=0x30FF | 0x3400..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF)
}
/// On spaces. Languages written without them are cut every few letters.
fn split(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for word in text.split_whitespace() {
        if !word.chars().any(char::is_alphanumeric) {
            continue;
        }
        if word.chars().filter(|c| wide(*c)).count() > 5 {
            let letters: Vec<_> = word.chars().collect();
            out.extend(letters.chunks(4).map(|c| c.iter().collect::<String>()))
        } else {
            out.push(word.chars().take(24).collect())
        }
    }
    out
}
/// Syllables, more or less: groups of vowels.
fn beats(word: &str) -> f64 {
    let mut count = 0.;
    let mut vowel = false;
    for c in word.to_lowercase().chars() {
        if wide(c) {
            count += 1.
        }
        let now = "aeiouyàâäéèêëîïôöùûüœæáíóúаеёиоуыэюя".contains(c);
        if now && !vowel {
            count += 1.
        }
        vowel = now
    }
    let count: f64 = count;
    count.clamp(1., 6.)
}
/// Words that link the others: they are set small.
pub(super) fn small(word: &str) -> bool {
    let word = plain(word);
    word.chars().count() <= 2 && !matches!(word.as_str(), "oh" | "no" | "ah" | "go" | "we")
        || " the and but for from with she he her his him you your our they them this that these those was were are is isn't has had have don't doesn't didn't won't can't i'm i'll i've it's she's he's we're you're they're what when who how why just all not like some into out down
 les des une que qui dans pour par sur avec sans mais est sont c'est j'ai t'as mes tes ses mon ton son nos vos leur leurs aux pas plus elle ils nous vous je tu quand comme tout tous "
            .split_whitespace()
            .any(|w| w == word)
}
fn plain(word: &str) -> String {
    word.to_lowercase()
        .replace('’', "'")
        .trim_matches(|c: char| !c.is_alphanumeric())
        .into()
}

/// A picture for the words that have an obvious one.
pub fn emoji(word: &str) -> Option<&'static str> {
    const TABLE: &[(&str, &str)] = &[
        (
            "❤️",
            "love loves loved lover heart hearts amour amours cœur coeur coeurs aime aimer t'aime j'aime",
        ),
        ("💔", "broken heartbreak heartbroken brisé"),
        (
            "🚗",
            "car cars ride riding drive driving drove voiture voitures caisse",
        ),
        ("👟", "shoe shoes sneakers chaussures baskets"),
        ("⭐", "star stars étoile étoiles"),
        (
            "🍂",
            "fall falls falling fell leaves leaf autumn automne feuilles tombe tomber",
        ),
        (
            "🍷",
            "drink drinks drinking drunk wine bar vin boire bois verre verres",
        ),
        (
            "🏙️",
            "town city cities downtown suburbia suburban street streets ville villes rue rues quartier paris",
        ),
        (
            "🌙",
            "moon moonlight night nights tonight midnight lune nuit nuits soir minuit",
        ),
        (
            "☀️",
            "sun sunshine sunlight summer day soleil été jour journée",
        ),
        (
            "🔥",
            "fire burn burning burns flame flames hot feu flamme flammes brûle",
        ),
        (
            "💧",
            "tear tears cry crying cried larme larmes pleure pleurer",
        ),
        ("🌧️", "rain raining rainy pluie pleut"),
        (
            "🌊",
            "sea ocean wave waves water swim mer océan vague vagues eau",
        ),
        ("🌹", "rose roses flower flowers fleur fleurs"),
        ("👑", "king queen crown throne roi reine couronne"),
        (
            "💎",
            "diamond diamonds gold jewels diamant diamants or bijoux",
        ),
        (
            "💸",
            "money cash rich dollar dollars bills argent thune fric riche",
        ),
        (
            "🎵",
            "music song songs sing singing melody musique chanson chansons chante chanter",
        ),
        ("💃", "dance dancing danced danse danser"),
        (
            "👀",
            "eye eyes see look looking watch yeux regard regarde vois",
        ),
        ("👻", "ghost ghosts haunted fantôme fantômes"),
        ("😈", "devil demon demons hell diable démon démons enfer"),
        ("😇", "angel angels heaven ange anges paradis ciel"),
        ("🏠", "home house room apartment maison chambre appartement"),
        (
            "📱",
            "phone call calling called text téléphone appel appelle",
        ),
        ("🎂", "birthday cake anniversaire"),
        ("🦋", "butterfly butterflies papillon papillons"),
        ("🐍", "snake snakes serpent serpents"),
        ("🌍", "world earth monde terre"),
        ("⚡", "lightning thunder electric power éclair foudre"),
        ("❄️", "snow cold ice winter frozen neige froid glace hiver"),
        ("✈️", "fly flying plane flight airplane avion voler vole"),
        ("🚀", "rocket space fusée espace"),
        (
            "💋",
            "kiss kisses kissing lips bisou bisous embrasse lèvres",
        ),
        (
            "😴",
            "sleep sleeping dream dreams dreaming bed dors dormir rêve rêves lit",
        ),
        ("⏰", "time clock hour hours temps heure heures"),
        ("🎉", "party parties fête fêtes"),
        ("🏃", "run running ran cours courir"),
        ("💀", "dead death die dying died skull mort mourir meurt"),
        ("🩸", "blood bleed bleeding sang saigne"),
        ("🧠", "mind brain head tête esprit"),
        ("🎮", "game games play jeu jeux joue"),
        ("👼", "baby babe bébé"),
        ("🔫", "gun shoot shooting shootin shot"),
        ("🐺", "wolf wolves loup loups"),
        ("🛣️", "road way highway route chemin"),
        ("🗡️", "knife blade sword couteau lame"),
        ("📸", "picture pictures photo photos"),
        ("🍒", "cherry sweet sugar honey sucre miel"),
    ];
    let word = plain(word);
    let known = |w: &str| {
        TABLE
            .iter()
            .find(|(_, names)| names.split(' ').any(|n| n == w))
            .map(|(mark, _)| *mark)
    };
    (word.chars().count() > 1).then(|| known(&word))?
}

#[cfg(test)]
mod tests {
    use super::*;
    fn track() -> Track {
        Track {
            name: "Long Way".into(),
            artist: "Nobody".into(),
            duration: 60_000,
            ..Default::default()
        }
    }
    fn song(text: &str) -> Song {
        Song::new(&track(), Lyrics::lrc(text).as_ref())
    }
    #[test]
    fn words_share_the_time_of_their_line() {
        let song = song("[00:01.00] But she believe in shoes\n[00:03.00] and cars\n[00:20.00] end");
        assert_eq!(song.words[0].at, 1.);
        let shoes = &song.words[4];
        assert!(shoes.text == "shoes" && shoes.at > 2. && shoes.at < 3.);
        assert!(song.words.windows(2).all(|w| w[0].at < w[1].at));
        // Longer words take longer.
        assert!(song.words[2].length() > song.words[3].length());
        let cars = &song.words[6];
        assert!(cars.until < 8., "a silence clears the screen: {cars:?}");
        assert_eq!(song.lines.len(), 3);
        assert_eq!(song.current(0.5), None);
        assert_eq!(song.current(3.01), Some(5));
    }
    #[test]
    fn a_song_without_times_shows_its_title() {
        for lyrics in [None, Lyrics::plain("one\ntwo")] {
            let song = Song::new(&track(), lyrics.as_ref());
            assert_eq!(song.words.len(), 3);
            assert_eq!(song.time(7.4 * 3. + 1.).round(), 1.);
        }
    }
    #[test]
    fn a_long_opening_shows_the_title_first() {
        let song = song("[00:12.00] hello");
        assert_eq!(song.words[0].text, "Long");
        assert!(song.words[2].until < 12.);
    }
    #[test]
    fn pieces_cover_a_line() {
        let song = song("[00:01.00] a b c d e f g h i\n[00:09.00] end");
        let mut seen = 0;
        while seen < 9 {
            let (piece, _) = song.piece(seen, 4);
            assert_eq!(piece.start, seen);
            assert!(piece.len() <= 4);
            seen = piece.end
        }
        assert_eq!(seen, 9);
    }
    #[test]
    fn text_without_spaces_is_cut() {
        assert_eq!(split("夢の中で会いましょう").len(), 3);
        assert!(split("♪ -").is_empty());
    }
    #[test]
    fn pictures_follow_the_words() {
        assert_eq!(emoji("Cars,"), Some("🚗"));
        assert_eq!(emoji("étoiles"), Some("⭐"));
        assert_eq!(emoji("the"), None);
        assert!(small("She") && !small("believe") && !small("oh"));
    }
}
