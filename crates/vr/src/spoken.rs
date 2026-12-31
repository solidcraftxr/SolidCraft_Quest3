//! Sizes as they are spoken: the words a speech recogniser heard ("thirty three millimetres by
//! twenty", "33mm by 20mm", "radius five", "one and a half inches", "45 degrees") read as numbers,
//! each with the unit said after it and what it is the size of where the words say so.
//!
//! Numbers come as digits ("12.5") or as words ("twelve point five", "a hundred and five", "three
//! quarters", "two and a half"); a unit belongs to the number before it; "width", "height",
//! "length", "radius", "diameter" and "angle" name the number after them (or, said last, the one
//! before), and "wide", "high", "tall", "long" and "sides" the one before them (or, with none
//! before them left to name, the one after: "width thirty height twenty" is often heard as "with
//! thirty high twenty", and "with" before a number is read as "width"). A part of one takes the
//! unit said after "an" ("half an inch", "three quarters of an inch"); a shape's name is its
//! count of sides ("a hexagon"); and "no", "sorry", "wait" or "I mean" between two sizes takes
//! the first one back ("thirty, no, forty"). Anything else
//! ("by", "and", "at", a comma) only stands between sizes. What is not understood is passed over:
//! the words are a recogniser's, never trusted, and at most [`MAX_CHARS`] of them are read.

/// The most of the words read (characters), the most tokens made of them and the most sizes.
const MAX_CHARS: usize = 400;
const MAX_TOKENS: usize = 96;
const MAX_SIZES: usize = 8;

/// The unit a size was said in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Millimetre,
    Centimetre,
    Metre,
    Inch,
    Foot,
    Degree,
}

impl Unit {
    /// Whether it measures an angle.
    pub fn is_angle(self) -> bool {
        self == Unit::Degree
    }

    /// As a value's expression writes it after the number.
    pub fn suffix(self) -> &'static str {
        match self {
            Unit::Millimetre => "mm",
            Unit::Centimetre => "cm",
            Unit::Metre => "m",
            Unit::Inch => "in",
            Unit::Foot => "ft",
            Unit::Degree => "deg",
        }
    }
}

/// How far a text that a speech recogniser gave is to be taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trust {
    /// Still being said: it may change yet.
    Live,
    /// Read at a pause, or when the microphone closed.
    Settled,
    /// A final text that was never shown while it was said. One short word comes so, and so do the
    /// words the headset's recogniser makes up in silence (`system_speech`): it counts only where
    /// it is exactly a name that is listened for.
    Doubted,
}

impl Trust {
    /// What a recogniser tells of its text that says only whether it is settled.
    pub fn of(settled: bool) -> Trust {
        if settled { Trust::Settled } else { Trust::Live }
    }
}

/// What a size is the size of, where the words said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Width,
    Height,
    Length,
    Radius,
    Diameter,
    Angle,
    Sides,
}

/// One size heard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spoken {
    pub value: f64,
    /// The unit said after it; `None`: the design's own.
    pub unit: Option<Unit>,
    pub role: Option<Role>,
}

impl Spoken {
    /// The number as a value's expression has it: at most six decimals, no trailing zeros.
    pub fn number(&self) -> String {
        number_text(self.value)
    }

    /// Whether it is an angle: said in degrees, or named one.
    pub fn is_angle(&self) -> bool {
        self.unit.is_some_and(Unit::is_angle) || self.role == Some(Role::Angle)
    }
}

/// `value` with at most six decimals and no trailing zeros ("33", "12.5", "0.375").
pub fn number_text(value: f64) -> String {
    let text = format!("{value:.6}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text.is_empty() || text == "-" || text == "-0" { "0".to_string() } else { text.to_string() }
}

/// A piece of the words.
#[derive(Clone, Debug, PartialEq)]
enum Token {
    /// Digits, with their text (a decimal's digits are read from it).
    Digits(f64, String),
    Word(String),
}

/// The words in pieces: runs of digits (with one decimal point), runs of letters, and the signs
/// that stand for a word (`"` inches, `°` degrees, `×` by, a `-` before digits minus, a `/`
/// between digits itself: "1/2"); `most` of them at most.
fn tokens(text: &str, most: usize) -> Vec<Token> {
    let chars: Vec<char> = text.chars().take(MAX_CHARS).flat_map(char::to_lowercase).collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() && out.len() < most {
        let c = chars[i];
        let digit_next = chars.get(i + 1).is_some_and(char::is_ascii_digit);
        if c.is_ascii_digit() || (c == '.' && digit_next) {
            let start = i;
            let mut dot = false;
            while i < chars.len() && (chars[i].is_ascii_digit() || (chars[i] == '.' && !dot && chars.get(i + 1).is_some_and(char::is_ascii_digit))) {
                dot |= chars[i] == '.';
                i += 1;
            }
            let digits: String = chars[start..i].iter().collect();
            if let Ok(value) = digits.parse::<f64>()
                && value.is_finite()
            {
                out.push(Token::Digits(value, digits));
            }
            continue;
        }
        if c.is_alphabetic() {
            let start = i;
            while i < chars.len() && chars[i].is_alphabetic() {
                i += 1;
            }
            out.push(Token::Word(chars[start..i].iter().collect()));
            continue;
        }
        let after_space = i == 0 || !chars[i - 1].is_alphanumeric();
        match c {
            '"' | '\u{201d}' | '\u{2033}' => out.push(Token::Word("in".to_string())),
            '\u{b0}' => out.push(Token::Word("deg".to_string())),
            '\u{d7}' => out.push(Token::Word("by".to_string())),
            '-' | '\u{2212}' if digit_next && after_space => out.push(Token::Word("minus".to_string())),
            '/' if digit_next && i > 0 && chars[i - 1].is_ascii_digit() => out.push(Token::Word("/".to_string())),
            _ => {}
        }
        i += 1;
    }
    out
}

/// Zero to nineteen.
pub(crate) fn small(word: &str) -> Option<f64> {
    const WORDS: [&str; 20] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen",
        "sixteen", "seventeen", "eighteen", "nineteen",
    ];
    WORDS.iter().position(|w| *w == word).map(|n| n as f64)
}

/// Twenty to ninety.
fn tens(word: &str) -> Option<f64> {
    const WORDS: [&str; 8] = ["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    WORDS.iter().position(|w| *w == word).map(|n| (n as f64 + 2.0) * 10.0)
}

/// A part of one: a half, a quarter, an eighth, a sixteenth.
fn fraction(word: &str) -> Option<f64> {
    Some(match word {
        "half" | "halves" => 0.5,
        "quarter" | "quarters" => 0.25,
        "eighth" | "eighths" => 0.125,
        "sixteenth" | "sixteenths" => 0.0625,
        _ => return None,
    })
}

fn unit(word: &str) -> Option<Unit> {
    Some(match word {
        // "millimitres": as one recogniser spells a British "millimetres"; "mill": "mil" said for them.
        "mm" | "mil" | "mill" | "millimetre" | "millimetres" | "millimeter" | "millimeters" | "millimitre" | "millimitres" => Unit::Millimetre,
        "cm" | "centimetre" | "centimetres" | "centimeter" | "centimeters" | "centimitre" | "centimitres" => Unit::Centimetre,
        "m" | "metre" | "metres" | "meter" | "meters" => Unit::Metre,
        "in" | "inch" | "inches" => Unit::Inch,
        "ft" | "foot" | "feet" => Unit::Foot,
        "deg" | "degree" | "degrees" => Unit::Degree,
        _ => return None,
    })
}

/// What a word names, and whether it names the size before it (else the one after).
fn role(word: &str) -> Option<(Role, bool)> {
    Some(match word {
        "width" => (Role::Width, false),
        "height" => (Role::Height, false),
        "length" => (Role::Length, false),
        "radius" => (Role::Radius, false),
        "diameter" => (Role::Diameter, false),
        "angle" => (Role::Angle, false),
        "wide" => (Role::Width, true),
        "high" | "tall" => (Role::Height, true),
        "long" => (Role::Length, true),
        "sides" | "sided" | "side" => (Role::Sides, true),
        _ => return None,
    })
}

/// How many sides the shape a word names has ("hexagon": six).
fn sided(word: &str) -> Option<f64> {
    Some(match word {
        "triangle" => 3.0,
        "pentagon" => 5.0,
        "hexagon" => 6.0,
        "heptagon" => 7.0,
        "octagon" => 8.0,
        "nonagon" => 9.0,
        "decagon" => 10.0,
        "dodecagon" => 12.0,
        _ => return None,
    })
}

/// Whether a word takes back what was just said ("thirty, no, forty"; "thirty, I mean forty").
fn taken_back(word: &str) -> bool {
    matches!(word, "no" | "nope" | "sorry" | "wait" | "oops" | "correction" | "scratch" | "rather" | "mean")
}

fn word(tokens: &[Token], i: usize) -> Option<&str> {
    match tokens.get(i) {
        Some(Token::Word(w)) => Some(w),
        _ => None,
    }
}

/// A whole number in words from `i` ("a hundred and five", "thirty three", "twelve"): its value
/// and the place after it.
fn whole(tokens: &[Token], mut i: usize) -> Option<(f64, usize)> {
    #[derive(Clone, Copy, PartialEq)]
    enum Last {
        None,
        Ones,
        Teen,
        Tens,
        Hundred,
        Thousand,
    }
    let (mut total, mut current, mut last) = (0.0, 0.0, Last::None);
    let start = i;
    // "a hundred", "a thousand".
    if matches!(word(tokens, i), Some("a" | "an")) && matches!(word(tokens, i + 1), Some("hundred" | "thousand")) {
        current = 1.0;
        last = Last::Ones;
        i += 1;
    }
    while let Some(w) = word(tokens, i) {
        let open = matches!(last, Last::None | Last::Hundred | Last::Thousand);
        if let Some(n) = small(w) {
            let ones = (1.0..10.0).contains(&n);
            if ones && (open || last == Last::Tens) {
                current += n;
                last = Last::Ones;
            } else if !ones && n >= 10.0 && open {
                current += n;
                last = Last::Teen;
            } else if n == 0.0 && last == Last::None {
                i += 1;
                return Some((0.0, i));
            } else {
                break;
            }
        } else if let Some(n) = tens(w) {
            if !open {
                break;
            }
            current += n;
            last = Last::Tens;
        } else if w == "hundred" && matches!(last, Last::Ones | Last::Teen) && current < 100.0 {
            current *= 100.0;
            last = Last::Hundred;
        } else if w == "thousand" && !matches!(last, Last::None | Last::Thousand) {
            total += current * 1000.0;
            current = 0.0;
            last = Last::Thousand;
        } else if w == "and" && matches!(last, Last::Hundred | Last::Thousand) && word(tokens, i + 1).is_some_and(|next| small(next).is_some_and(|n| n > 0.0) || tens(next).is_some()) {
            // "a hundred and five".
        } else {
            break;
        }
        i += 1;
    }
    (i > start && last != Last::None).then_some((total + current, i))
}

/// A part of one written in digits from `i` ("1/2", "3/8"): its value and the place after it.
fn written_part(tokens: &[Token], i: usize) -> Option<(f64, usize)> {
    let (Some(Token::Digits(above, a)), Some("/"), Some(Token::Digits(below, b))) = (tokens.get(i), word(tokens, i + 1), tokens.get(i + 2)) else {
        return None;
    };
    let whole = |text: &str| text.bytes().all(|b| b.is_ascii_digit());
    (whole(a) && whole(b) && *above >= 1.0 && above < below && *below <= 64.0).then(|| (above / below, i + 3))
}

/// The digits said after "point" from `i`("two five", "oh five", "twenty five", "25"): the part
/// of one they are, and the place after them.
fn decimals(tokens: &[Token], mut i: usize) -> Option<(f64, usize)> {
    let mut digits = String::new();
    while digits.len() < 12 {
        match tokens.get(i) {
            Some(Token::Digits(_, text)) if text.bytes().all(|b| b.is_ascii_digit()) => digits.push_str(text),
            Some(Token::Word(w)) if w == "oh" || w == "o" => digits.push('0'),
            Some(Token::Word(w)) => {
                if let Some(n) = small(w) {
                    digits.push_str(&format!("{n:.0}"));
                } else if let Some(n) = tens(w) {
                    // "point twenty five": 25.
                    let ones = word(tokens, i + 1).and_then(small).filter(|n| (1.0..10.0).contains(n));
                    digits.push_str(&format!("{:.0}", n + ones.unwrap_or(0.0)));
                    if ones.is_some() {
                        i += 1;
                    }
                } else {
                    break;
                }
            }
            None => break,
            Some(Token::Digits(..)) => break,
        }
        i += 1;
    }
    let part = format!("0.{digits}").parse::<f64>().ok().filter(|_| !digits.is_empty())?;
    Some((part, i))
}

/// A number from `i`, in digits or words, with its decimals ("point five") and parts of one
/// ("and a half", "three quarters", "1 1/2"): its value and the place after it.
fn number(tokens: &[Token], mut i: usize) -> Option<(f64, usize)> {
    let negative = matches!(word(tokens, i), Some("minus" | "negative"));
    if negative {
        i += 1;
    }
    let mut value = None;
    match tokens.get(i) {
        Some(Token::Digits(n, _)) => {
            if let Some((part, next)) = written_part(tokens, i) {
                // "1/2".
                value = Some(part);
                i = next;
            } else {
                value = Some(*n);
                i += 1;
                let round = n.fract() == 0.0;
                if round && let Some((part, next)) = written_part(tokens, i) {
                    // "1 1/2".
                    value = Some(n + part);
                    i = next;
                } else if round
                    && *n >= 100.0
                    && n % 100.0 == 0.0
                    && word(tokens, i) == Some("and")
                    && let Some(Token::Digits(ones, _)) = tokens.get(i + 1)
                    && ones.fract() == 0.0
                    && (1.0..100.0).contains(ones)
                {
                    // "100 and 5": a hundred and five, as some recognisers write it.
                    value = Some(n + ones);
                    i += 2;
                }
            }
        }
        Some(Token::Word(_)) => {
            if let Some((n, next)) = whole(tokens, i) {
                value = Some(n);
                i = next;
            }
        }
        None => {}
    }
    // "point five", after a whole number or by itself.
    if matches!(word(tokens, i), Some("point" | "dot"))
        && let Some((part, next)) = decimals(tokens, i + 1)
    {
        value = Some(value.unwrap_or(0.0) + part);
        i = next;
    } else if let Some(n) = value {
        // "three quarters": so many parts of one.
        if let Some(part) = word(tokens, i).and_then(fraction).filter(|_| n.fract() == 0.0 && (1.0..=64.0).contains(&n)) {
            value = Some(n * part);
            i += 1;
        } else if word(tokens, i) == Some("and") {
            // "two and a half", "one and three eighths".
            let article = matches!(word(tokens, i + 1), Some("a" | "an"));
            let (count, at) = if article { (Some(1.0), i + 2) } else { whole(tokens, i + 1).map_or((None, i + 1), |(n, next)| (Some(n), next)) };
            if let Some((count, part)) = count.zip(word(tokens, at).and_then(fraction)) {
                value = Some(n + count * part);
                i = at + 1;
            }
        }
    } else {
        // "a half", "half", "an eighth".
        let at = if matches!(word(tokens, i), Some("a" | "an")) { i + 1 } else { i };
        if let Some(part) = word(tokens, at).and_then(fraction) {
            value = Some(part);
            i = at + 1;
        }
    }
    let value = value.filter(|v| v.is_finite())?;
    Some((if negative { -value } else { value }, i))
}

/// A sketch relation named in the words ([`relations`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relation {
    Horizontal,
    Vertical,
    Coincident,
    Tangent,
    Equal,
    Parallel,
    Perpendicular,
    Fix,
    Midpoint,
    Concentric,
    Collinear,
    Symmetric,
    /// No relation: the selected curves switched between normal and construction geometry.
    Construction,
}

/// The words that name each relation, as said and as a recogniser spells them (two words where
/// it hears two: "mid point", "co linear").
const RELATION_WORDS: [(Relation, &[&str]); 13] = [
    (Relation::Horizontal, &["horizontal", "horizontally"]),
    (Relation::Vertical, &["vertical", "vertically"]),
    (Relation::Coincident, &["coincident", "coincide", "coincidence", "coincidental", "co incident"]),
    (Relation::Tangent, &["tangent", "tangents", "tangential", "tangency"]),
    (Relation::Equal, &["equal", "equals", "equally", "same"]),
    (Relation::Parallel, &["parallel", "parallels"]),
    (Relation::Perpendicular, &["perpendicular", "perpendicularly", "right angle"]),
    (Relation::Fix, &["fix", "fixed", "lock", "locked"]),
    (Relation::Midpoint, &["midpoint", "mid point", "middle"]),
    (Relation::Concentric, &["concentric", "con centric"]),
    (Relation::Collinear, &["collinear", "colinear", "co linear", "in line", "inline"]),
    (Relation::Symmetric, &["symmetric", "symmetrical", "symmetry", "mirror"]),
    (Relation::Construction, &["construction", "constructions", "construct"]),
];

/// The most relations read from the words.
const MAX_RELATIONS: usize = 6;

/// How many letters two words differ by (changed, added, left out, or two neighbours swapped),
/// counted up to `most`: more than that is `None`.
fn letters_apart(a: &str, b: &str, most: usize) -> Option<usize> {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > most {
        return None;
    }
    let mut before: Vec<usize> = Vec::new();
    let mut last: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut row = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let change = usize::from(a[i - 1] != b[j - 1]);
            row[j] = (last[j] + 1).min(row[j - 1] + 1).min(last[j - 1] + change);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                row[j] = row[j].min(before.get(j - 2).copied().unwrap_or(usize::MAX - 1) + 1);
            }
        }
        before = std::mem::replace(&mut last, row);
    }
    last.last().copied().filter(|apart| *apart <= most)
}

/// The relation `said` names (one word, or two with a space between): as one of its words is
/// written (true), or near enough to one for a recogniser's spelling of it (false: a letter off
/// in a word of five or six letters, two in a longer one; a short word only as written).
fn relation_named(said: &str) -> Option<(Relation, bool)> {
    let joined: String = said.chars().filter(|c| !c.is_whitespace()).collect();
    let mut near: Option<(Relation, usize)> = None;
    for (relation, words) in RELATION_WORDS {
        for word in words {
            if *word == said {
                return Some((relation, true));
            }
            let plain: String = word.chars().filter(|c| !c.is_whitespace()).collect();
            let most = match plain.chars().count() {
                0..=4 => continue,
                5..=6 => 1,
                _ => 2,
            };
            if joined.chars().count() < 5 {
                continue;
            }
            if let Some(apart) = letters_apart(&joined, &plain, most)
                && near.is_none_or(|(_, least)| apart < least)
            {
                near = Some((relation, apart));
            }
        }
    }
    near.map(|(relation, _)| (relation, false))
}

/// The sketch relations named in the words `text`, in the order said (each once, at most
/// [`MAX_RELATIONS`]), and whether each was heard as it is written (else only near enough: a
/// recogniser spells by the sound, "PERPENDICULER", "CO LINEAR"). Two words together are tried
/// before one alone ("right angle", "mid point", "PARA LELL").
pub fn relations(text: &str) -> Vec<(Relation, bool)> {
    let words: Vec<String> = tokens(text, MAX_TOKENS)
        .into_iter()
        .filter_map(|token| match token {
            Token::Word(word) => Some(word),
            Token::Digits(..) => None,
        })
        .collect();
    let mut out: Vec<(Relation, bool)> = Vec::new();
    let mut i = 0;
    while i < words.len() && out.len() < MAX_RELATIONS {
        let one = relation_named(&words[i]);
        let two = words.get(i + 1).and_then(|next| relation_named(&format!("{} {next}", words[i])));
        // As written beats near enough; of two as good, the single word (the pair's second word
        // may be the next relation's).
        let (found, step) = match (one, two) {
            (Some((r, true)), _) => (Some((r, true)), 1),
            (_, Some((r, true))) => (Some((r, true)), 2),
            (Some((r, false)), _) => (Some((r, false)), 1),
            (None, Some((r, false))) => (Some((r, false)), 2),
            (None, None) => (None, 1),
        };
        if let Some((relation, exact)) = found {
            match out.iter_mut().find(|(r, _)| *r == relation) {
                Some(have) => have.1 |= exact,
                None => out.push((relation, exact)),
            }
        }
        i += step;
    }
    out
}

/// The sizes in the words `text`, in the order said (at most [`MAX_SIZES`]).
pub fn sizes(text: &str) -> Vec<Spoken> {
    read_sizes(&tokens(text, MAX_TOKENS), false)
}

/// The last size in the words `text`, for what takes one value: who says "make this one fifty", or
/// says another size after the first, means the last. However much was said before it: the end of
/// the words is read ([`MAX_CHARS`] of them).
pub fn last_size(text: &str) -> Option<Spoken> {
    let from = text.char_indices().rev().take(MAX_CHARS).last().map_or(0, |(at, _)| at);
    let end = text.get(from..)?;
    // Not from the middle of a word.
    let end = if from == 0 { end } else { end.split_once(char::is_whitespace).map_or(end, |(_, rest)| rest) };
    read_sizes(&tokens(end, MAX_CHARS), true).pop()
}

/// The sizes in `tokens`, in the order said: the first [`MAX_SIZES`] of them, or the `last`.
fn read_sizes(tokens: &[Token], last: bool) -> Vec<Spoken> {
    let mut out: Vec<Spoken> = Vec::new();
    // What the next size is, as a word before it said.
    let mut naming: Option<Role> = None;
    let mut i = 0;
    while i < tokens.len() {
        if out.len() >= MAX_SIZES {
            if !last {
                break;
            }
            out.remove(0);
        }
        if let Some((value, next)) = number(tokens, i) {
            // "fifty for this one": no size.
            let one = next == i + 1 && word(tokens, i) == Some("one") && word(tokens, next).and_then(unit).is_none();
            if one && !out.is_empty() && i > 0 && matches!(word(tokens, i - 1), Some("this" | "that")) {
                i = next;
                continue;
            }
            let mut size = Spoken { value, unit: None, role: naming.take() };
            i = next;
            if let Some(said) = word(tokens, i).and_then(unit) {
                size.unit = Some(said);
                i += 1;
            } else if value.fract() != 0.0 {
                // "half an inch", "three quarters of an inch": a part of one of the unit.
                let article = if word(tokens, i) == Some("of") { i + 1 } else { i };
                if matches!(word(tokens, article), Some("a" | "an"))
                    && let Some(said) = word(tokens, article + 1).and_then(unit)
                {
                    size.unit = Some(said);
                    i = article + 2;
                }
            }
            out.push(size);
            continue;
        }
        // "a hexagon": so many sides.
        if let Some(count) = word(tokens, i).and_then(sided) {
            out.push(Spoken { value: count, unit: None, role: Some(Role::Sides) });
            i += 1;
            continue;
        }
        // "thirty, no, forty": the size before is taken back when another one comes after, and
        // the one after has its name.
        if word(tokens, i).is_some_and(taken_back) && (i + 1..tokens.len()).any(|at| number(tokens, at).is_some()) {
            if let Some(gone) = out.pop() {
                naming = naming.or(gone.role);
            }
            i += 1;
            continue;
        }
        let follows = number(tokens, i + 1).is_some();
        // "with 30": "width", as a recogniser often hears it.
        let named = word(tokens, i).and_then(role).or_else(|| (word(tokens, i) == Some("with") && follows).then_some((Role::Width, false)));
        if let Some((named, before)) = named {
            // A name left over ("5 mm radius"), and a word that names the size before it.
            let last = out.last_mut().filter(|size| size.role.is_none());
            match (before, naming.take(), last) {
                (true, _, Some(size)) => size.role = Some(named),
                // No size before it left to name ("with 30 high 20"): the one after it.
                (true, _, None) if follows => naming = Some(named),
                (true, _, None) => {}
                (false, Some(left), Some(size)) => {
                    size.role = Some(left);
                    naming = Some(named);
                }
                (false, _, _) => naming = Some(named),
            }
        }
        i += 1;
    }
    // A name said last names the size before it.
    if let (Some(left), Some(size)) = (naming, out.last_mut().filter(|size| size.role.is_none())) {
        size.role = Some(left);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str) -> Vec<(f64, Option<Unit>, Option<Role>)> {
        sizes(text).into_iter().map(|s| (s.value, s.unit, s.role)).collect()
    }

    /// Relations are read from their names, as written or as a recogniser spells them, each once
    /// in the order said; what only sounds a little like one is passed over.
    #[test]
    fn relations_are_read_from_their_names() {
        use Relation::*;
        assert_eq!(relations("PARALLEL"), [(Parallel, true)]);
        assert_eq!(relations("make them perpendicular please"), [(Perpendicular, true)]);
        assert_eq!(relations("EQUAL AND PARALLEL"), [(Equal, true), (Parallel, true)]);
        assert_eq!(relations("PERPENDICULER"), [(Perpendicular, false)], "a letter off");
        assert_eq!(relations("PARA LELL"), [(Parallel, false)], "heard as two words");
        assert_eq!(relations("CO LINEAR"), [(Collinear, true)]);
        assert_eq!(relations("COLINEER"), [(Collinear, false)]);
        assert_eq!(relations("MID POINT"), [(Midpoint, true)]);
        assert_eq!(relations("right angle"), [(Perpendicular, true)]);
        assert_eq!(relations("horizontal vertical"), [(Horizontal, true), (Vertical, true)]);
        assert_eq!(relations("COINCIDANT TANGENT"), [(Coincident, false), (Tangent, true)]);
        assert_eq!(relations("parallel parallel"), [(Parallel, true)], "each once");
        assert_eq!(relations("SYMETRIC"), [(Symmetric, false)]);
        assert_eq!(relations("fix"), [(Fix, true)]);
        assert_eq!(relations("six"), [], "a short word only as written");
        assert_eq!(relations("thirty three millimetres by twenty"), []);
        assert_eq!(relations("and"), []);
        assert_eq!(relations(""), []);
        assert_eq!(relations("the quality of the line"), [], "equal is not heard in quality");
    }

    /// Sizes said as digits or as words, with their units, in the order said.
    #[test]
    fn sizes_are_read_from_digits_and_from_words() {
        use Unit::*;
        assert_eq!(said("33mm by 20mm"), [(33.0, Some(Millimetre), None), (20.0, Some(Millimetre), None)]);
        assert_eq!(said("$33mm by 20mm"), [(33.0, Some(Millimetre), None), (20.0, Some(Millimetre), None)]);
        assert_eq!(said("20 mm"), [(20.0, Some(Millimetre), None)]);
        assert_eq!(said("Thirty three millimetres by twenty millimeters"), [(33.0, Some(Millimetre), None), (20.0, Some(Millimetre), None)]);
        assert_eq!(said("twelve point five"), [(12.5, None, None)]);
        assert_eq!(said("12.5 by .5"), [(12.5, None, None), (0.5, None, None)]);
        assert_eq!(said("point oh five inches"), [(0.05, Some(Inch), None)]);
        assert_eq!(said("three point twenty five centimetres"), [(3.25, Some(Centimetre), None)]);
        assert_eq!(said("a hundred and five, two thousand three hundred"), [(105.0, None, None), (2300.0, None, None)]);
        assert_eq!(said("ten and twenty"), [(10.0, None, None), (20.0, None, None)], "and between sizes");
        assert_eq!(said("thirty three twenty"), [(33.0, None, None), (20.0, None, None)]);
        assert_eq!(said("minus five, -2.5 mm"), [(-5.0, None, None), (-2.5, Some(Millimetre), None)]);
        assert_eq!(said("45 degrees, 30°"), [(45.0, Some(Degree), None), (30.0, Some(Degree), None)]);
        assert_eq!(said("2\" x 4\""), [(2.0, Some(Inch), None), (4.0, Some(Inch), None)]);
        assert_eq!(said("zero"), [(0.0, None, None)]);
        assert_eq!(said("100 and 5 mm by 60 mm."), [(105.0, Some(Millimetre), None), (60.0, Some(Millimetre), None)], "a hundred and five in digits");
        assert_eq!(said("100 and 250"), [(100.0, None, None), (250.0, None, None)], "two sizes");
        assert_eq!(said("twenty mil, TEN MILL"), [(20.0, Some(Millimetre), None), (10.0, Some(Millimetre), None)]);
        assert_eq!(said("FORTY BY FORTY MILLIMITRES"), [(40.0, None, None), (40.0, Some(Millimetre), None)], "a recogniser's spelling");
        // As the headset's own recogniser wrote what was said to it.
        assert_eq!(said("1200 millimeters"), [(1200.0, Some(Millimetre), None)]);
        assert_eq!(said("10. By 10"), [(10.0, None, None), (10.0, None, None)]);
        assert_eq!(said(".25 inches"), [(0.25, Some(Inch), None)]);
        assert_eq!(said("Five feet by 2 feet"), [(5.0, Some(Foot), None), (2.0, Some(Foot), None)]);
        assert_eq!(said("Two inches by 4 inches"), [(2.0, Some(Inch), None), (4.0, Some(Inch), None)]);
        assert_eq!(said("2 1/4 inches"), [(2.25, Some(Inch), None)]);
        assert_eq!(said("15 millimeters at 30°"), [(15.0, Some(Millimetre), None), (30.0, Some(Degree), None)]);
    }

    /// Parts of one: a half, three quarters, one and three eighths.
    #[test]
    fn parts_of_one_are_read() {
        use Unit::*;
        assert_eq!(said("half an inch"), [(0.5, Some(Inch), None)]);
        assert_eq!(said("three quarters of an inch by a quarter of a millimetre"), [(0.75, Some(Inch), None), (0.25, Some(Millimetre), None)]);
        assert_eq!(said("five of an inch"), [(5.0, None, None)], "only a part of one is of a unit");
        assert_eq!(said("a half inch"), [(0.5, Some(Inch), None)]);
        assert_eq!(said("three quarters inch by two and a half inches"), [(0.75, Some(Inch), None), (2.5, Some(Inch), None)]);
        assert_eq!(said("one and three eighths inches"), [(1.375, Some(Inch), None)]);
        assert_eq!(said("5 sixteenths"), [(0.3125, None, None)]);
        assert_eq!(said("1 1/2 inches."), [(1.5, Some(Inch), None)], "as some recognisers write one and a half");
        assert_eq!(said("3/4 inch by 1/2"), [(0.75, Some(Inch), None), (0.5, None, None)]);
        assert_eq!(said("20/10"), [(20.0, None, None), (10.0, None, None)], "not a part of one");
    }

    /// The words that say what a size is: before it, after it, or said last.
    #[test]
    fn a_size_is_named_by_the_words_round_it() {
        use Role::*;
        use Unit::*;
        assert_eq!(said("radius five"), [(5.0, None, Some(Radius))]);
        assert_eq!(said("diameter 12 mm"), [(12.0, Some(Millimetre), Some(Diameter))]);
        assert_eq!(said("5 mm radius"), [(5.0, Some(Millimetre), Some(Radius))]);
        assert_eq!(said("width 30 height 20"), [(30.0, None, Some(Width)), (20.0, None, Some(Height))]);
        assert_eq!(said("30 wide by 20 high"), [(30.0, None, Some(Width)), (20.0, None, Some(Height))]);
        assert_eq!(said("length fifty at an angle of thirty degrees"), [(50.0, None, Some(Length)), (30.0, Some(Degree), Some(Angle))]);
        assert_eq!(said("radius 10, six sides"), [(10.0, None, Some(Radius)), (6.0, None, Some(Sides))]);
        // As recognisers gave "width thirty height twenty" and "radius ten six sides".
        assert_eq!(said("WITH THIRTY HIGH TWENTY"), [(30.0, None, Some(Width)), (20.0, None, Some(Height))]);
        assert_eq!(said("With 30mm high-20mm."), [(30.0, Some(Millimetre), Some(Width)), (20.0, Some(Millimetre), Some(Height))]);
        assert_eq!(said("Radius 10-6 sides."), [(10.0, None, Some(Radius)), (6.0, None, Some(Sides))]);
        assert_eq!(said("With 40 high 25"), [(40.0, None, Some(Width)), (25.0, None, Some(Height))]);
        assert_eq!(said("With 30 millimeters height, 20 millimeters"), [(30.0, Some(Millimetre), Some(Width)), (20.0, Some(Millimetre), Some(Height))]);
        assert_eq!(said("a circle with a radius of 5"), [(5.0, None, Some(Radius))], "with before no number is no width");
        assert_eq!(said("a hexagon with radius ten"), [(6.0, None, Some(Sides)), (10.0, None, Some(Radius))], "a shape's name is its sides");
        // What was just said, taken back.
        assert_eq!(said("thirty no wait forty by twenty"), [(40.0, None, None), (20.0, None, None)]);
        assert_eq!(said("width thirty, sorry, forty"), [(40.0, None, Some(Width))], "the one after has its name");
        assert_eq!(said("30 by 20, I mean 25"), [(30.0, None, None), (25.0, None, None)]);
        assert_eq!(said("no, thirty by twenty, sorry"), [(30.0, None, None), (20.0, None, None)], "nothing before it, and none after it");
        assert!(sizes("45 degrees")[0].is_angle() && sizes("angle 45")[0].is_angle() && !sizes("45 mm")[0].is_angle());
    }

    /// What takes one value takes the last size said, however much was said before it.
    #[test]
    fn the_last_size_said_is_the_one_meant() {
        let last = |text: &str| last_size(text).map(|s| (s.value, s.unit, s.role));
        assert_eq!(last("make this one fifty"), Some((50.0, None, None)));
        assert_eq!(last("fifty for this one"), Some((50.0, None, None)));
        assert_eq!(last("make this one"), Some((1.0, None, None)));
        assert_eq!(last("thirty five millimetres, forty two"), Some((42.0, None, None)));
        assert_eq!(last("radius five"), Some((5.0, None, Some(Role::Radius))));
        assert_eq!(last("two inches diameter"), Some((2.0, Some(Unit::Inch), Some(Role::Diameter))));
        assert_eq!((last("a bit more"), last("")), (None, None));
        let many = |n: usize| (1..=n).map(|i| format!("{i} mm, ")).collect::<String>();
        for n in [8, 9, 20, 500] {
            assert_eq!(last(&many(n)), Some((n as f64, Some(Unit::Millimetre), None)), "{n} sizes");
        }
        for text in ["9".repeat(9000), "\"5".repeat(9000), "no 5 ".repeat(9000), "\u{130}\u{1f1e6} ".repeat(9000)] {
            let _ = last_size(&text);
        }
    }

    /// Words with no size in them give none, and anything at all is read without harm.
    #[test]
    fn words_with_no_size_give_none() {
        assert_eq!(said(""), []);
        assert_eq!(said("make it a bit bigger please"), []);
        assert_eq!(said("hundred"), [], "no number begins with it");
        assert_eq!(said("point"), []);
        assert_eq!(sizes(&"9 ".repeat(1000)).len(), MAX_SIZES);
        assert_eq!(said("1e999 . - -- \u{0} \u{202e}"), [(1.0, None, None), (999.0, None, None)]);
        assert_eq!(number_text(33.0), "33");
        assert_eq!(number_text(0.375), "0.375");
        assert_eq!(number_text(-0.0000001), "0");
    }
}
