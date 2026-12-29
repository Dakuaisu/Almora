//! The order of names in a list, as the browser's `localeCompare` gives it: "apple" before
//! "Zebra", punctuation before digits before letters, English names before Hindi ones.
//!
//! Covered: English letters, digits, spaces, the usual punctuation and Devanagari. Any other
//! character comes after these, by its code point.
use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::LazyLock;

const NUKTA: char = '\u{93c}';

/// Every character with a place of its own, first to last.
const ORDER: [&str; 6] = [
    "\t _-‐–—―,;:!¡?¿.·।॥'‹›\"«»()[]{}§¶@*/\\&#%‰†‡•′॰`´^¯¨¸°©®←→+±÷×<=>¬|¦~−★ॱ¤¢$£¥€₹",
    "0123456789abcdefghijklmnopqrstuvwxyz",
    "ॐॲऄअआॳॴॵॶॷइईउऊऋॠऌॡऍऎएऐऑऒओऔ",
    "कखगॻघङचछजॹॼझञटठॸडॾढणतथदधनपफबॿभमयॺरलळवशषसहऽॽ",
    "\u{93e}\u{93a}\u{93b}\u{94f}\u{956}\u{957}\u{93f}\u{940}\u{941}\u{942}\u{943}\u{944}\u{962}\u{963}",
    "\u{945}\u{955}\u{946}\u{947}\u{94e}\u{948}\u{949}\u{94a}\u{94b}\u{94c}\u{94d}",
];

/// Marks on a letter: they decide only between names whose letters are the same.
const MARKS: &str = "\u{954}\u{953}\u{93c}\u{900}\u{901}\u{902}\u{903}";

static PLACES: LazyLock<HashMap<char, u32>> = LazyLock::new(|| {
    ORDER
        .iter()
        .flat_map(|part| part.chars())
        .zip(1..)
        .collect()
});

/// Compares two names for a list. Names the browser holds equal ("2" and "२") keep one order.
pub fn compare_names(a: &str, b: &str) -> Ordering {
    let level = |n: usize| {
        let of = |name| {
            weights(name)
                .map(move |weight| weight[n])
                .filter(|w| *w != 0)
        };
        of(a).cmp(of(b))
    };
    level(0)
        .then_with(|| level(1))
        .then_with(|| level(2))
        .then_with(|| a.cmp(b))
}

/// Each character's place, mark and form (small letter, then capital), compared in that order
/// over the whole name.
fn weights(name: &str) -> impl Iterator<Item = [u32; 3]> + '_ {
    name.chars().flat_map(apart).flatten().filter_map(weight)
}

/// One character that stands for several: a letter typed with its nukta, an ellipsis.
fn apart(c: char) -> [Option<char>; 3] {
    let letter = match c {
        '…' => return [Some('.'); 3],
        '\u{929}' => 'न',
        '\u{931}' => 'र',
        '\u{934}' => 'ळ',
        '\u{958}' => 'क',
        '\u{959}' => 'ख',
        '\u{95a}' => 'ग',
        '\u{95b}' => 'ज',
        '\u{95c}' => 'ड',
        '\u{95d}' => 'ढ',
        '\u{95e}' => 'फ',
        '\u{95f}' => 'य',
        _ => return [Some(c), None, None],
    };
    [Some(letter), Some(NUKTA), None]
}

fn weight(c: char) -> Option<[u32; 3]> {
    let (base, mark, form) = match c {
        '\t' => (c, 1, 1),
        // Not seen and not counted: joiners, direction marks, Vedic accents.
        '\u{ad}' | '\u{951}' | '\u{952}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' => {
            return None;
        }
        '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206f}' | '\u{feff}' => return None,
        _ if c.is_control() => return None,
        'A'..='Z' => (c.to_ascii_lowercase(), 1, 2),
        '०'..='९' => (
            char::from_digit(u32::from(c) - u32::from('०'), 10).unwrap_or(c),
            1,
            1,
        ),
        '\u{a0}' | '\u{202f}' => (' ', 1, 2),
        '\u{2011}' => ('‐', 1, 2),
        '‘' => ('\'', 2, 1),
        '’' => ('\'', 3, 1),
        '“' => ('"', 2, 1),
        '”' => ('"', 3, 1),
        _ => (c, 1, 1),
    };
    if let Some((_, mark)) = MARKS.chars().zip(2..).find(|(sign, _)| *sign == c) {
        return Some([0, mark, 1]);
    }
    let place = PLACES.get(&base).copied();
    Some([place.unwrap_or(0x1000 + u32::from(base)), mark, form])
}
