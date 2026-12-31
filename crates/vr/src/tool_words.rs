//! A tool called by its name: the words a speech recogniser heard ("extrude", "open the fillet
//! tool", "extrude, no, revolve") matched to the names the tools answer to.
//!
//! The tools are numbers the caller gives ([`Names::add`]); nothing here knows a command. Words
//! and names are read the same way ([`words`]): lower case, no punctuation, "3-point" and "three
//! point" the same, "centre" and "center" the same, and where one is written as one word and the
//! other as two ("centre line", "P C B") they are still the same name.
//!
//! What is said around a name ("open the ... tool", "I want a ...", "what does ... do") is left
//! out. What is left is looked for among the names in this order, the first that finds one:
//!
//! 1. It is a name: that tool, at once ([`Call::exact`]). Everything after this waits until the
//!    speaker is done.
//! 2. It is a name but for its words' endings ([`form`]: "revolved", "finished sketch").
//! 3. It is one once what recognisers are known to mishear is put right ([`crate::misheard`]:
//!    "whole", "play a long path").
//! 4. Several words that sound all but the same as a name: "circle a pattern", in which the next
//!    would find only "pattern".
//! 5. A name stands whole among other words: of several the one that ends last and of those the
//!    longest ("circular pattern", not "pattern"). One of several words may have a few of any kind
//!    around it ([`OTHERS`]). One of a single word is an everyday word too ("cut it out", "hold the
//!    line"): it counts only with what is said around names or while thinking, and after names that
//!    were taken back (who says "extrude, no, revolve" wants Revolve; [`Names::called`]).
//! 6. The name that sounds nearest to all of it, if it is near and no other tool's is nearly as
//!    near ([`Names::sounding`]: "extrewd", "torres").
//!
//! "Close" (and "close it", "close that") is no tool: [`What::Close`].
//!
//! The words are a recogniser's, never trusted: at most [`MAX_CHARS`] of them are read.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use crate::misheard;

/// The most of a text read (characters), the most words made of it, and the most names kept.
const MAX_CHARS: usize = 400;
const MAX_WORDS: usize = 96;
const MAX_NAMES: usize = 8192;

/// The most words of one name, and the most sides of a label's slash.
const MAX_NAME_WORDS: usize = 12;
const MAX_SIDES: usize = 6;

/// What is said before a tool's name, or before one more of these, as [`words`] reads it. "open"
/// and "show" are also names ("Open", "Show/Hide"): said alone they are, once the speaker is done.
/// ("am", "I'm" and "I am" are how recognisers write "um".)
const BEFORE: &[&[&str]] = &[
    &["a"],
    &["about"],
    &["add"],
    &["am"],
    &["an"],
    &["and"],
    &["bring", "up"],
    &["can", "i", "have"],
    &["can", "you"],
    &["could", "i", "have"],
    &["could", "you"],
    &["create"],
    &["do"],
    &["draw"],
    &["er"],
    &["erm"],
    &["get", "me"],
    &["give", "me"],
    &["how", "do", "i", "use"],
    &["how", "does"],
    &["i", "am"],
    &["i", "need"],
    &["i", "want"],
    &["i", "want", "to"],
    &["i", "would", "like"],
    &["id", "like"],
    &["im"],
    &["lets"],
    &["make"],
    &["my"],
    &["now"],
    &["ok"],
    &["okay"],
    &["open"],
    &["open", "up"],
    &["please"],
    &["show", "me"],
    &["so"],
    &["start"],
    &["switch", "to"],
    &["tell", "me", "about"],
    &["the"],
    &["uh"],
    &["um"],
    &["use"],
    &["what", "does"],
    &["what", "is"],
    &["whats"],
];

/// What is said after a tool's name. ("too" is also how "tool" is heard.)
const AFTER: &[&[&str]] =
    &[&["command"], &["do"], &["er"], &["for", "me"], &["now"], &["please"], &["thank", "you"], &["thanks"], &["too"], &["tool"], &["uh"], &["um"], &["work"]];

/// Words said among others that say nothing of their own, besides [`BEFORE`] and [`AFTER`]:
/// pausing, and taking back what was said.
const LITTLE: &[&str] = &["actually", "again", "hmm", "maybe", "no", "not", "oh", "or", "right", "sorry", "then", "there", "wait", "well", "yes"];

/// Of those, the words that take back what was said before them ("extrude, no, revolve").
const TAKES_BACK: &[&str] = &["actually", "no", "sorry", "wait"];

/// The most other words a name of several words may stand among, for each word it has: among more it
/// is talk that happens to have such words in it. (A name of one word: [`Names::called`].)
const OTHERS: usize = 2;

/// How much nearer the nearest name must sound than any other tool's ([`apart`]).
const CLEARLY: usize = 50;

/// The most sounds kept of a name, or of what was said.
const MAX_SOUNDS: usize = 64;

/// What the words ask for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    /// What stands there closed ("close", "close it").
    Close,
    /// One of these tools, by the numbers they were added with: those whose own name it is first,
    /// each kind in the order they were added.
    Tools(Vec<usize>),
}

/// What the words ask for, and whether they are nothing but its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub what: What,
    /// The words are the name and what is said around it, and no longer name begins with them
    /// ("point" may be going to be "point along path"): it can be taken while speech still goes
    /// on. Otherwise once the speaker is done.
    pub exact: bool,
}

/// The tools that have a name: whether it is only one side of its label's slash or another word for
/// it, and the tool.
type Having = Vec<(bool, usize)>;

/// The names tools answer to.
#[derive(Clone, Debug, Default)]
pub struct Names {
    /// Every name with its words run together.
    tools: HashMap<String, Having>,
    /// Every name with its words' endings left out ([`form`]), run together.
    forms: HashMap<String, Having>,
    /// How every name sounds ([`sounds`]), whether it is of several words, and the name with its
    /// words run together.
    sounds: Vec<(Vec<u8>, bool, String)>,
    /// The words that begin a longer name, run together.
    begins: HashSet<String>,
}

/// How the words said are compared with the names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum By {
    /// As they are written.
    Letter,
    /// Without their endings.
    Form,
}

impl Names {
    /// `tool` answers to `label`: as it is written, and with a slash ("Move/Copy", "Axis Through
    /// Cylinder/Cone") also with "or" for it and to each of its sides ("move", "copy"; "axis
    /// through cone"). `own`: its own name, not another word for it. Past [`MAX_NAMES`] nothing more
    /// is taken.
    pub fn add(&mut self, tool: usize, label: &str, own: bool) {
        for (name, whole) in spoken_forms(label) {
            if name.is_empty() || name.len() > MAX_NAME_WORDS || self.tools.len() >= MAX_NAMES {
                continue;
            }
            for k in 1..name.len() {
                self.begins.insert(name.get(..k).unwrap_or_default().concat());
            }
            let key = name.concat();
            if !self.tools.contains_key(&key) {
                self.sounds.push((sounds(&name), name.len() > 1, key.clone()));
            }
            let tool = (!(own && whole), tool);
            have(self.tools.entry(key).or_default(), tool);
            have(self.forms.entry(forms(&name)).or_default(), tool);
        }
    }

    /// Whether nothing answers to anything.
    pub fn is_empty(&self) -> bool {
        self.tools.is_empty()
    }

    /// What the words `heard` ask for; `None` where they name no tool.
    pub fn read(&self, heard: &str) -> Option<Call> {
        self.read_after(heard, 0)
    }

    /// What the words `heard` ask for without the first `skip` of them ([`words`]).
    pub fn read_after(&self, heard: &str, skip: usize) -> Option<Call> {
        let said = words(heard);
        let said = said.get(skip..).filter(|said| !said.is_empty())?;
        let mended = mended(said);
        // Pausing words by themselves are no form of a name ("not" and "Note").
        let pausing = said.iter().all(|w| LITTLE.contains(&w.as_str()));
        let later = |tools| Call { what: What::Tools(tools), exact: false };
        self.whole(said, By::Letter)
            .or_else(|| self.whole(said, By::Form).filter(|_| !pausing))
            .or_else(|| self.whole(mended.as_deref()?, By::Form))
            .or_else(|| self.sounding(said, mended.as_deref(), true).map(later))
            .or_else(|| self.among(said).map(later))
            .or_else(|| self.sounding(said, mended.as_deref(), false).map(later))
    }

    /// What the words `heard`, which nobody may have said, ask for: only where they are a name as it
    /// is written, or what is known to be heard for one ([`crate::misheard`]), with what is said
    /// around it and nothing else. No name among other words, none that only sounds near.
    pub fn read_surely(&self, heard: &str) -> Option<Call> {
        let said = words(heard);
        self.whole(&said, By::Letter).or_else(|| self.whole(&mended(&said)?, By::Letter))
    }

    /// What `said` asks for where it is nothing but a name and what is said around one.
    fn whole(&self, said: &[String], by: By) -> Option<Call> {
        let (starts, ends) = (starts(said), ends(said));
        for (s, e) in starts.iter().flat_map(|s| ends.iter().map(move |e| (*s, *e))).filter(|(s, e)| s < e) {
            let part = said.get(s..e)?;
            // More may be coming while the words end here.
            let last = e == said.len();
            let begins = last && self.begins.contains(&part.concat());
            if let Some(exact) = self.closes(part, by) {
                return Some(Call { what: What::Close, exact: by == By::Letter && exact && !begins });
            }
            if let Some(tools) = self.named(part, by) {
                let waits = begins || (last && BEFORE.iter().any(|b| begins_with(b, part)));
                return Some(Call { what: What::Tools(tools), exact: by == By::Letter && !waits });
            }
        }
        None
    }

    /// The tools whose name stands among other words of `said`, a few at most ([`OTHERS`]; for a
    /// name of one word [`Names::called`]): the name that ends last, of those the longest. What is
    /// only said around names is none by itself here ("can you open that").
    fn among(&self, said: &[String]) -> Option<Vec<usize>> {
        let around = around(said);
        let little = |k: usize| around.get(k).is_none_or(|a| *a) || said.get(k).is_some_and(|w| LITTLE.contains(&w.as_str()));
        let others = |s: usize, e: usize| (0..said.len()).filter(|k| !(s..e).contains(k) && !little(*k)).count();
        for e in (1..=said.len()).rev() {
            for s in e.saturating_sub(MAX_NAME_WORDS)..e {
                if (s..e).all(little) {
                    continue;
                }
                let Some(tools) = said.get(s..e).and_then(|part| self.named(part, By::Form)) else { continue };
                let called = if e - s == 1 { self.called(said, s, little) } else { others(s, e) <= OTHERS * (e - s) };
                if called {
                    return Some(tools);
                }
            }
        }
        None
    }

    /// Whether the word `at` of `said`, a tool's name by itself, calls the tool: the words around it
    /// are only the `little` ones (said around names, or while thinking) and the same name again.
    /// Before it there may also be names that were taken back ([`TAKES_BACK`]: "the extrude, no,
    /// revolve"). With no name before it, "no" is not taking one back ("no point"), "not" never is
    /// ("extrude, not revolve"), and a name taken back itself calls nothing ("extrude, no").
    fn called(&self, said: &[String], at: usize, little: impl Fn(usize) -> bool) -> bool {
        let is = |k: usize, words: &[&str]| said.get(k).is_some_and(|w| words.contains(&w.as_str()));
        let name = said.get(at).map(|w| form(w));
        let same = |k: usize| said.get(k).map(|w| form(w)) == name;
        let idle = |k: usize| same(k) || (little(k) && !is(k, &["not"]));
        if !(at + 1..said.len()).all(|k| idle(k) && !is(k, TAKES_BACK)) {
            return false;
        }
        let (mut from, mut named) = (0, false);
        for k in (0..at).filter(|k| is(*k, TAKES_BACK)) {
            if !(from..k).all(idle) {
                let Some(part) = said.get(from..k).filter(|part| part.len() <= MAX_NAME_WORDS) else { return false };
                if self.whole(part, By::Form).or_else(|| self.whole(&mended(part)?, By::Form)).is_none() {
                    return false;
                }
                named = true;
            }
            named |= (from..k).any(same);
            if is(k, &["no"]) && !named {
                return false;
            }
            from = k + 1;
        }
        (from..at).all(idle)
    }

    /// The tools whose name sounds nearest to all that was `said`, with or without what is said
    /// around names and the words `mended` puts right: where it is near enough ([`near`]) and clearly
    /// nearer than any other tool's. `nearly`: only a name of several words, all but the same.
    fn sounding(&self, said: &[String], mended: Option<&[String]>, nearly: bool) -> Option<Vec<usize>> {
        if said.len() > MAX_NAME_WORDS {
            return None;
        }
        let inner = |said: &[String]| {
            let (s, e) = (starts(said).last().copied()?, ends(said).last().copied()?);
            said.get(s..e).map(|said| (sounds(said), said.len() > 1))
        };
        let mut parts = vec![(sounds(said), said.len() > 1)];
        parts.extend([Some(said), mended].into_iter().flatten().filter_map(inner));
        parts.dedup();
        let mut found: Vec<(usize, bool, &str)> = Vec::new();
        for (part, words) in &parts {
            for (name, name_words, key) in &self.sounds {
                let most = near(part.len().max(name.len()), [*words, *name_words], nearly);
                if let Some(apart) = most.and_then(|most| apart(part, name, most + CLEARLY)) {
                    found.push((apart, Some(apart) > most, key));
                }
            }
        }
        let (nearest, _, key) = found.iter().filter(|(_, too_far, _)| !too_far).min()?;
        let tools = self.tools.get(*key)?;
        let another =
            |key: &str| self.tools.get(key).is_some_and(|others| !others.iter().any(|(_, other)| tools.iter().any(|(_, tool)| tool == other)));
        let rival = found.iter().any(|(apart, _, key)| *apart < nearest + CLEARLY && another(key));
        (!rival).then(|| ordered(tools))
    }

    /// The tools named `part`, those whose own name it is first.
    fn named(&self, part: &[String], by: By) -> Option<Vec<usize>> {
        if part.len() > MAX_NAME_WORDS {
            return None;
        }
        match by {
            By::Letter => self.tools.get(&part.concat()),
            By::Form => self.forms.get(&forms(part)),
        }
        .map(ordered)
    }

    /// Whether `part` asks for what stands there to be closed: "close" alone, with a word for it,
    /// or with a tool's name ("close the extrude", which must not start one); not a tool's own name
    /// ("close design"). Whether it is one of the first two.
    fn closes(&self, part: &[String], by: By) -> Option<bool> {
        let (first, rest) = part.split_first()?;
        let close = match by {
            By::Letter => first == "close",
            By::Form => form(first) == form("close"),
        };
        if !close {
            return None;
        }
        let rest = match rest.split_first() {
            Some((the, rest)) if the == "the" => rest,
            _ => rest,
        };
        let plain = match rest {
            [] => true,
            [it] => matches!(it.as_str(), "it" | "that" | "this" | "card"),
            _ => false,
        };
        if plain {
            return Some(true);
        }
        (self.named(part, by).is_none() && self.named(rest, by).is_some()).then_some(false)
    }
}

/// One more tool among those that have a name: once each, by its own name where it is that too.
fn have(having: &mut Having, tool: (bool, usize)) {
    match having.iter_mut().find(|(_, t)| *t == tool.1) {
        Some(old) => *old = (*old).min(tool),
        None => having.push(tool),
    }
}

/// The tools that have a name, those whose own name it is first, each kind in the order added.
fn ordered(having: &Having) -> Vec<usize> {
    let mut having = having.clone();
    having.sort_by_key(|(other, _)| *other);
    having.into_iter().map(|(_, tool)| tool).collect()
}

/// What recognisers are known to mishear ([`crate::misheard`]), as [`words`] reads it: the words
/// heard with a space between them, and the words meant.
static MISHEARD: LazyLock<HashMap<String, Vec<String>>> = LazyLock::new(|| {
    [misheard::PHRASES, misheard::WORDS].into_iter().flatten().map(|(heard, meant)| (words(heard).join(" "), words(meant))).collect()
});

/// The most words of one text heard in it.
static MISHEARD_WORDS: LazyLock<usize> = LazyLock::new(|| MISHEARD.keys().map(|heard| heard.split(' ').count()).max().unwrap_or(0));

/// `said` with what recognisers are known to mishear put right, the longest first
/// ([`crate::misheard`]); `None` where there is nothing of it. Only for a name with what is said
/// around it, not for one among other words: "hold on" and "hang on a second" are no tool.
pub fn mended(said: &[String]) -> Option<Vec<String>> {
    let (mut out, mut mended) = (Vec::new(), false);
    let mut rest = said;
    while let Some((first, after)) = rest.split_first() {
        let known = (1..=rest.len().min(*MISHEARD_WORDS)).rev().find_map(|n| Some((n, MISHEARD.get(&rest.get(..n)?.join(" "))?)));
        rest = match known {
            Some((n, meant)) => {
                out.extend(meant.iter().cloned());
                mended = true;
                rest.get(n..).unwrap_or_default()
            }
            None => {
                out.push(first.clone());
                after
            }
        };
    }
    mended.then_some(out)
}

/// A word without the ending that tells its forms apart: "revolves", "revolved" and "revolving"
/// are "revolv" as "revolve" is. Only for comparing: what is left is often no word. A word that
/// would be left with under three letters or without a vowel ("string") keeps its ending; one not
/// in plain letters stays as it is.
fn form(word: &str) -> String {
    if !word.bytes().all(|b| b.is_ascii_lowercase()) {
        return word.to_string();
    }
    let left = |rest: &&str| rest.len() >= 3 && rest.bytes().any(|b| b"aeiouy".contains(&b));
    let mut out = ["ing", "ed", "s"].iter().find_map(|end| word.strip_suffix(end).filter(left)).unwrap_or(word);
    if out.len() > 3 {
        out = out.strip_suffix('e').unwrap_or(out);
    }
    // A doubled last letter is one ("trimm" of "trimmed"; so "shell" too).
    let mut letters = out.bytes().rev();
    if out.len() > 3 && letters.next() == letters.next() {
        out = out.get(..out.len() - 1).unwrap_or(out);
    }
    match out.strip_suffix('y') {
        Some(stem) if stem.len() > 2 => format!("{stem}i"),
        _ => out.to_string(),
    }
}

/// A name's words without their endings, run together.
fn forms(name: &[String]) -> String {
    name.iter().map(|w| form(w)).collect()
}

/// How words sound, roughly, as one run of sounds, a letter each: the vowels are "E" (e, i, y), "A"
/// and "O" (o, u), several together the first of them; letters written differently that sound the
/// same are one ("ph" and "f", hard "c" and "k", "z" and "s"), doubled ones too; an "e" ending a
/// word and an "h" inside one are silent. What is not in plain letters stands for itself.
fn sounds(said: &[String]) -> Vec<u8> {
    let vowel = |c: u8| b"aeiou".contains(&c);
    let heard_as_vowel = |c: u8| b"AEO".contains(&c);
    let mut out: Vec<u8> = Vec::new();
    for word in said {
        // Labels have these as digits, and "two" is also heard as "to" and "too".
        let word = match word.as_str() {
            "2" => "two",
            "3" => "three",
            word => word,
        };
        let mut before = 0;
        let mut rest = word.as_bytes();
        while let Some((&c, after)) = rest.split_first() {
            let next = after.first().copied().unwrap_or(0);
            let (sound, both): (&[u8], bool) = match (c, next) {
                (b'c', b'h') => (b"C", true),
                (b's', b'h') => (b"S", true),
                (b't', b'h') => (b"T", true),
                (b'p', b'h') => (b"f", true),
                (b'g', b'h') => (b"", true),
                (b'd', b'g') => (b"J", true),
                (b'e', b'w') => (b"O", true),
                (b't', b'w') if after == b"wo" => (b"t", true),
                (b'k', b'n') | (b'w', b'r') if before == 0 => (b"", false),
                (b'e', 0) if before != 0 && !vowel(before) => (b"", false),
                (b'c', b'e' | b'i' | b'y') => (b"s", false),
                (b'g', b'e' | b'i') if before != 0 => (b"J", false),
                (b'w', _) if vowel(before) && !vowel(next) => (b"", false),
                (b'h', _) if before != 0 => (b"", false),
                (b'e' | b'i', _) => (b"E", false),
                (b'y', _) if before != 0 => (b"E", false),
                (b'a', _) => (b"A", false),
                (b'o' | b'u', _) => (b"O", false),
                (b'q', b'u') => (b"kw", true),
                (b'c' | b'q', _) => (b"k", false),
                (b'x', _) => (b"ks", false),
                (b'z', _) => (b"s", false),
                (b'j', _) => (b"J", false),
                _ => (std::slice::from_ref(&rest[0]), false),
            };
            for &s in sound {
                if out.last().is_none_or(|&l| l != s && !(heard_as_vowel(l) && heard_as_vowel(s))) {
                    out.push(s);
                }
            }
            before = c;
            rest = if both { after.get(1..).unwrap_or_default() } else { after };
        }
    }
    out.truncate(MAX_SOUNDS);
    out
}

/// How far `a` is from `b` ([`sounds`]): what it takes to make the one into the other, a hundred for
/// a consonant put in, left out or changed, less for a vowel or a weak one and for one easily taken
/// for the other. `None` past `most`.
fn apart(a: &[u8], b: &[u8], most: usize) -> Option<usize> {
    /// Consonants easily taken for one another.
    const ALIKE: [&[u8]; 8] = [b"pb", b"tdT", b"kg", b"fv", b"sST", b"CJS", b"mn", b"lr"];
    let weak = |c: u8| if b"AEOhwyr".contains(&c) { 50 } else { 100 };
    let change = |x: u8, y: u8| {
        let both = |of: &[u8]| of.contains(&x) && of.contains(&y);
        if x == y {
            0
        } else if both(b"AEO") {
            30
        } else if ALIKE.iter().any(|of| both(of)) {
            50
        } else {
            100
        }
    };
    if 50 * a.len().abs_diff(b.len()) > most {
        return None;
    }
    // The way from nothing of `a` to each beginning of `b`; then from one sound more of it each time.
    let mut row = vec![0];
    for &y in b {
        row.push(row.last().copied().unwrap_or(0) + weak(y));
    }
    for &x in a {
        let mut across = 0;
        let mut left = 0;
        for (k, cell) in row.iter_mut().enumerate() {
            let above = *cell;
            *cell = match k.checked_sub(1).and_then(|k| b.get(k)) {
                None => above + weak(x),
                Some(&y) => (across + change(x, y)).min(above + weak(x)).min(left + weak(y)),
            };
            (across, left) = (above, *cell);
        }
        if row.iter().all(|c| *c > most) {
            return None;
        }
    }
    row.last().copied().filter(|apart| *apart <= most)
}

/// How far apart two names may sound and still be taken for the same, the longer `long` sounds long;
/// `None`: not at all. One word may differ in a vowel, a long one in about a consonant, and a short
/// one is never taken by its sound: much of everyday speech is near to those. Several words
/// (`words`: what was said, the name) say more: where both are, a fifth of them may differ, two and
/// a half consonants at most. `nearly`: only little of several words, or of a word heard as several
/// ("on stitch", "otto constrain").
fn near(long: usize, words: [bool; 2], nearly: bool) -> Option<usize> {
    match (words, long) {
        (_, ..5) => None,
        ([true, true], ..8) | ([true, false], ..7) | ([false, _], _) if nearly => None,
        ([true, true], _) if nearly => Some((14 * long).min(150)),
        _ if nearly => Some((7 * long).min(100)),
        ([true, true], _) => Some((19 * long).min(250)),
        (_, 5 | 6) => Some(30),
        _ => Some((11 * long).min(150)),
    }
}

/// A text's words: lower case, runs of letters and runs of digits, everything else between them;
/// an apostrophe is left out ("let's" is "lets"), a number up to nineteen is its digits ("three"
/// is "3"), and "centre" and "colour" are spelled as SolidCraft's labels spell them.
pub fn words(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    // What the last character was: 0 nothing of a word, 1 a letter, 2 a digit.
    let mut last = 0;
    for c in text.chars().take(MAX_CHARS).flat_map(char::to_lowercase) {
        let kind = match c {
            '\'' | '\u{2019}' => continue,
            c if c.is_ascii_digit() => 2,
            c if c.is_alphanumeric() => 1,
            _ => 0,
        };
        if kind != 0 {
            if kind != last {
                if out.len() >= MAX_WORDS {
                    break;
                }
                out.push(String::new());
            }
            if let Some(word) = out.last_mut() {
                word.push(c);
            }
        }
        last = kind;
    }
    for word in &mut out {
        if let Some(n) = crate::spoken::small(word) {
            *word = format!("{n:.0}");
        } else if word.contains("centre") || word.contains("colour") {
            *word = word.replace("centre", "center").replace("colour", "color");
        }
    }
    out
}

/// How a tool's `label` is said, each as its words, and whether it is the whole of the label (not
/// one side of its slash).
fn spoken_forms(label: &str) -> Vec<(Vec<String>, bool)> {
    let mut pieces = label.split('/').take(MAX_SIDES).map(words);
    let Some(first) = pieces.next() else { return Vec::new() };
    let rest: Vec<Vec<String>> = pieces.filter(|p| !p.is_empty()).collect();
    if rest.is_empty() || first.is_empty() {
        return vec![(first, true)];
    }
    let mut whole = first.clone();
    let mut with_or = first.clone();
    for piece in &rest {
        whole.extend(piece.iter().cloned());
        with_or.push("or".to_string());
        with_or.extend(piece.iter().cloned());
    }
    let mut out = vec![(whole, true), (with_or, true)];
    // A slash stands between one word and one word: what is before the first and after the last is
    // said with each side ("Axis Through Cylinder/Cone", "Show/Hide Planes").
    let before = first.get(..first.len().saturating_sub(1)).unwrap_or_default();
    let after = rest.last().and_then(|p| p.get(1..)).unwrap_or_default();
    for side in first.last().into_iter().chain(rest.iter().filter_map(|p| p.first())) {
        out.push((before.iter().chain([side]).chain(after).cloned().collect(), false));
    }
    out
}

/// Whether `words` begins with the phrase `with`.
fn begins_with(words: &[impl AsRef<str>], with: &[impl AsRef<str>]) -> bool {
    words.len() >= with.len() && words.iter().zip(with).all(|(a, b)| a.as_ref() == b.as_ref())
}

/// How many words the longest of `phrases` that `said` begins with has; 0 with none.
fn longest(said: &[String], phrases: &[&[&str]]) -> usize {
    phrases.iter().filter(|p| begins_with(said, p)).map(|p| p.len()).max().unwrap_or(0)
}

/// Where a name may begin in what was `said`: at its first word, and after each thing said before
/// names that it begins with.
fn starts(said: &[String]) -> Vec<usize> {
    let mut out = vec![0];
    let mut at = 0;
    while let Some(rest) = said.get(at..) {
        let n = longest(rest, BEFORE);
        if n == 0 {
            break;
        }
        at += n;
        out.push(at);
    }
    out
}

/// Where a name may end in what was `said`: after its last word, and before each thing said after
/// names that it ends with.
fn ends(said: &[String]) -> Vec<usize> {
    let mut out = vec![said.len()];
    let mut at = said.len();
    while let Some(n) = AFTER.iter().filter(|p| at >= p.len() && said.get(at - p.len()..).is_some_and(|s| begins_with(s, p))).map(|p| p.len()).max() {
        at -= n;
        out.push(at);
    }
    out
}

/// Which of the words `said` are only said around names.
fn around(said: &[String]) -> Vec<bool> {
    let mut out = vec![false; said.len()];
    for at in 0..said.len() {
        let rest = said.get(at..).unwrap_or_default();
        let n = longest(rest, BEFORE).max(longest(rest, AFTER));
        for a in out.iter_mut().skip(at).take(n) {
            *a = true;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tools as the headset's ribbon has them, by number.
    const TOOLS: &[&str] = &[
        "Extrude",                          // 0
        "Revolve",                          // 1
        "Fillet",                           // 2
        "Move/Copy",                        // 3
        "Pattern",                          // 4
        "Circular Pattern",                 // 5
        "3-Point Arc",                      // 6
        "Center Rectangle",                 // 7
        "Point",                            // 8
        "Point Along Path",                 // 9
        "Axis Through Cylinder/Cone/Torus", // 10
        "Cone",                             // 11
        "Fillet",                           // 12
        "Insert PCB",                       // 13
        "Centerline",                       // 14
        "Open",                             // 15
        "Show/Hide Planes",                 // 16
        "Close Design",                     // 17
        "Draft",                            // 18
        "Show/Hide",                        // 19
        "Make Group",                       // 20
        "Hole",                             // 21
        "Torus",                            // 22
        "Chamfer",                          // 23
        "Midplane",                         // 24
        "Plane Along Path",                 // 25
        "Finish Sketch",                    // 26
        "Sketch",                           // 27
        "Drive Joints",                     // 28
        "Fit Point Spline",                 // 29
        "Press/Pull",                       // 30
        "Sphere",                           // 31
        "Tab",                              // 32
        "Note",                             // 33
        "Line",                             // 34
        "Loft",                             // 35
        "Unstitch",                         // 36
        "Stitch",                           // 37
        "AutoConstrain",                    // 38
        "Constrain",                        // 39
        "2-Tangent Circle",                 // 40
        "Circle",                           // 41
    ];

    fn names() -> Names {
        let mut names = Names::default();
        for (i, label) in TOOLS.iter().enumerate() {
            names.add(i, label, true);
        }
        names.add(2, "round", false);
        names
    }

    /// The tool the words ask for (the first of them), and whether at once.
    fn tool(heard: &str) -> Option<(usize, bool)> {
        match names().read(heard)? {
            Call { what: What::Tools(tools), exact } => tools.first().map(|t| (*t, exact)),
            Call { what: What::Close, .. } => None,
        }
    }

    fn close(heard: &str) -> bool {
        matches!(names().read(heard), Some(Call { what: What::Close, .. }))
    }

    #[test]
    fn a_name_alone_or_with_what_is_said_around_it_is_taken_at_once() {
        for heard in [
            "extrude",
            "Extrude.",
            "open the extrude tool",
            "extrude please",
            "I want an extrude",
            "um, extrude",
            "let's do an extrude",
            "Now, extrude tool please",
        ] {
            assert_eq!(tool(heard), Some((0, true)), "{heard}");
        }
        for heard in ["what does the draft tool do", "how does draft work", "tell me about draft", "what is draft", "what's draft"] {
            assert_eq!(tool(heard), Some((18, true)), "{heard}");
        }
    }

    #[test]
    fn a_name_among_other_words_waits_and_the_last_one_said_counts() {
        assert_eq!(tool("extrude, no, revolve"), Some((1, false)));
        assert_eq!(tool("fillet, fillet"), Some((2, false)));
        assert_eq!(tool("well maybe the circular pattern then"), Some((5, false)), "the longest of those that end together");
        assert_eq!(tool("the pattern of the extrude"), None, "one word among others that say something");
        assert_eq!(tool("I had one of those extrudes there when he called"), None, "talk, not a call");
        assert_eq!(tool("the circular pattern of those"), Some((5, false)), "a name of two words may have a few others");
    }

    /// A tool's name of one word is an everyday word too: only what is said around names, or while
    /// thinking, may stand around it, and names that were taken back before it.
    #[test]
    fn a_name_of_one_word_counts_only_by_itself() {
        let mut names = names();
        for (i, other) in [(0, "cut"), (21, "drill"), (30, "pull")] {
            names.add(i, other, false);
        }
        let tool = |heard: &str| match names.read(heard)?.what {
            What::Tools(tools) => tools.first().copied(),
            What::Close => None,
        };
        for heard in [
            "cut it out",
            "cut it",
            "hold the line",
            "hold it",
            "drop me a line",
            "cut the line",
            "that is the point",
            "no point",
            "not the point",
            "there's no point",
            "pull it together",
            "copy that",
            "move over",
            "run it round again",
            "extrude, no",
            "extrude, not revolve",
            "extrude or revolve",
            "the line of the circle",
        ] {
            assert_eq!(tool(heard), None, "{heard}");
        }
        for (heard, wanted) in [
            ("cut", 0),
            ("a cut please", 0),
            ("well, maybe a hole then", 21),
            ("oh right, the line", 34),
            ("add a hole", 21),
            ("draw a line", 34),
            ("the extrude, no, sorry, the revolve", 1),
            ("circular pattern, no, revolve", 1),
            ("extrude, no, revolve, no wait, a hole", 21),
            ("hole, no, hole", 21),
            ("actually, a hole", 21),
        ] {
            assert_eq!(tool(heard), Some(wanted), "{heard}");
        }
    }

    #[test]
    fn a_name_that_begins_a_longer_one_waits_for_it() {
        assert_eq!(tool("point"), Some((8, false)));
        assert_eq!(tool("point along path"), Some((9, true)));
        assert_eq!(tool("point tool"), Some((8, true)), "said to be done");
    }

    #[test]
    fn spelling_joining_and_numbers_do_not_matter() {
        for heard in ["three point arc", "3-point arc", "3 point arc", "Three-Point Arc"] {
            assert_eq!(tool(heard), Some((6, true)), "{heard}");
        }
        assert_eq!(tool("centre rectangle"), Some((7, true)));
        assert_eq!(tool("center line"), Some((14, true)));
        assert_eq!(tool("insert P C B"), Some((13, true)));
    }

    #[test]
    fn a_slash_label_answers_to_each_side_after_the_tools_whose_own_name_it_is() {
        for heard in ["move copy", "move or copy", "copy"] {
            assert_eq!(tool(heard), Some((3, true)), "{heard}");
        }
        assert_eq!(tool("move").map(|t| t.0), Some(3));
        assert_eq!(tool("axis through cone"), Some((10, true)));
        assert_eq!(tool("cone"), Some((11, true)), "not one side of the axis's label");
        assert_eq!(tool("hide planes"), Some((16, true)));
        let mut one = Names::default();
        one.add(0, "Trim/Extend", true);
        one.add(1, "Extend", true);
        assert_eq!(one.read("extend").map(|c| c.what), Some(What::Tools(vec![1, 0])), "its own name first");
    }

    #[test]
    fn every_tool_of_a_name_is_given_in_order() {
        let found = names().read("fillet").map(|c| c.what);
        assert_eq!(found, Some(What::Tools(vec![2, 12])));
        assert_eq!(tool("round"), Some((2, true)));
    }

    #[test]
    fn what_is_said_around_names_is_no_name_by_itself_until_the_speaker_is_done() {
        assert_eq!(tool("open"), Some((15, false)));
        assert_eq!(tool("open the"), None);
        assert_eq!(tool("can you open that"), None);
        assert_eq!(tool("show"), Some((19, false)), "may be going to be \"show me\"");
        assert_eq!(tool("show me"), None);
        assert_eq!(tool("make group"), Some((20, true)));
    }

    #[test]
    fn close_closes_and_starts_nothing() {
        for heard in ["close", "Close it.", "close that", "close this", "please close it", "close the card", "close the extrude"] {
            assert!(close(heard), "{heard}");
        }
        assert_eq!(tool("close design"), Some((17, true)));
        assert_eq!(names().read("close").map(|c| c.exact), Some(false), "may be going to be \"close design\"");
        assert_eq!(names().read("close it").map(|c| c.exact), Some(true));
    }

    #[test]
    fn other_words_name_nothing() {
        for heard in ["", "  ", "...", "hmm, let me think", "where did that go", "thirty five", "\u{1f600}"] {
            assert_eq!(names().read(heard), None, "{heard}");
        }
        assert_eq!(Names::default().read("extrude"), None);
    }

    #[test]
    fn a_word_counts_in_any_of_its_forms() {
        for (heard, wanted) in
            [("revolved", 1), ("moved", 3), ("extruding", 0), ("holes please", 21), ("finished sketch", 26), ("open circular patterns", 5)]
        {
            assert_eq!(tool(heard), Some((wanted, false)), "{heard}");
        }
        assert_eq!(tool("extrude, no, revolved"), Some((1, false)));
        assert_eq!(tool("well not"), None, "no note");
        for (one, other) in [("saves", "saving"), ("trimmed", "trim"), ("shell", "shells"), ("body", "bodies"), ("boxes", "box")] {
            assert_eq!(form(one), form(other), "{one} {other}");
        }
        for (word, other) in [("string", "str"), ("ring", "r"), ("bed", "b"), ("is", "i")] {
            assert_ne!(form(word), other, "{word}");
        }
    }

    /// As a recogniser wrote names said to it.
    #[test]
    fn what_recognisers_mishear_is_still_the_name() {
        for (heard, wanted) in [
            ("WHOLE", 21),
            ("GIVE ME THE WHOLE TOOL", 21),
            ("SPEAR", 31),
            ("TAD", 32),
            ("CHAMFORT PLEASE", 23),
            ("CHAMPHER", 23),
            ("EXTREWD", 0),
            ("I'M EXTREWD", 0),
            ("AM EXTREWD", 0),
            ("OPEN EXTREW", 0),
            ("TORRES", 22),
            ("MID PLAIN", 24),
            ("PLAIN A LONG PATH", 25),
            ("PLAYING ALONG PATH", 25),
            ("CIRCLAR PATTERN", 5),
            ("CIRCLE A PATTERN", 5),
            ("FILL IT", 2),
            ("DRY OF JOINTS", 28),
            ("FIT POINTS BLIND", 29),
            ("WHAT IS PRESS POLE", 30),
            ("EXTREWED NO REVOLVE", 1),
            ("PASSING", 4),
            ("HO", 21),
            ("ON STITCH", 36),
            ("OTTO CONSTRAIN", 38),
            ("TOO TANGENTS CIRCLE", 40),
        ] {
            assert_eq!(tool(heard), Some((wanted, false)), "{heard}");
        }
        for heard in ["CLOTHES", "CLOTHES IT", "closed"] {
            assert!(close(heard), "{heard}");
            assert_eq!(names().read(heard).map(|c| c.exact), Some(false), "{heard}: once the speaker is done");
        }
        for heard in ["MOTH", "SECOND", "O", "OH", "WELL"] {
            assert_eq!(tool(heard), None, "{heard}: heard for two tools, or said while thinking");
        }
    }

    /// As the headset's own recogniser wrote them: capitals, full stops, numbers as digits.
    #[test]
    fn the_headsets_spelling_of_a_name_is_the_name() {
        for (heard, wanted, at_once) in [
            ("3. Point Arc", 6, true),
            ("3 point arc.", 6, true),
            ("2. Tangent circle", 40, true),
            ("Taurus", 22, false),
            ("Fill it", 2, false),
            ("Shamfer", 23, false),
            ("Schamfer", 23, false),
            ("Champ.", 23, false),
            ("Champ her", 23, false),
            ("open the champ her tool", 23, false),
            ("whole tool", 21, false),
            ("Play a long path", 25, false),
            ("Playing a long path", 25, false),
            ("Fit Points blind", 29, false),
        ] {
            assert_eq!(tool(heard), Some((wanted, at_once)), "{heard}");
        }
        assert_eq!(tool("Transfer"), Some((23, false)), "no tool is called that");
    }

    /// Words that may be made up count only where they are a name, or known to be heard for one.
    #[test]
    fn doubted_words_count_only_as_a_name() {
        let surely = |heard: &str| names().read_surely(heard).map(|call| call.what);
        for (heard, wanted) in [("Tab.", 32), ("Hole", 21), ("Round.", 2), ("Taurus.", 22), ("Whole.", 21), ("open the sphere tool", 31)] {
            assert_eq!(
                surely(heard).and_then(|what| if let What::Tools(tools) = what { tools.first().copied() } else { None }),
                Some(wanted),
                "{heard}"
            );
        }
        assert_eq!((surely("Close."), surely("Clothes.")), (Some(What::Close), Some(What::Close)));
        for heard in ["Holes.", "Champher tool now then", "Extrood.", "well a hole", "N.", "Hey, Meta.", "Hi.", "Music.", "Okay.", "Back.", ""] {
            assert_eq!(surely(heard), None, "{heard}");
        }
        assert!(names().read("Holes.").is_some() && names().read("Extrood.").is_some(), "words that were shown as they were said count for more");
    }

    #[test]
    fn a_name_as_near_to_another_tools_is_neither() {
        let mut names = Names::default();
        names.add(0, "Sheet Bender", true);
        names.add(1, "Sheet Binder", true);
        assert_eq!(names.read("sheet bander"), None);
        names = Names::default();
        names.add(0, "Sheet Bender", true);
        assert_eq!(names.read("sheet bander").map(|c| c.what), Some(What::Tools(vec![0])));
    }

    #[test]
    fn ordinary_talk_names_nothing() {
        for heard in [
            "I need to save some money for the holidays and there is no point in waiting.",
            "Hold on a second, somebody is at the door.",
            "hang on a second",
            "hold on",
            "well",
            "oh",
            "I think the whole thing took about two hours.",
            "We should draw a line under it and start again tomorrow.",
            "What is the point of that, he never listens anyway.",
            "Can you move your car, it is in front of the door.",
            "Is there any coffee left in the pot?",
            "that looks about right",
            "what time is it",
        ] {
            assert_eq!(names().read(heard), None, "{heard}");
        }
    }

    #[test]
    fn words_said_before_can_be_left_out() {
        let heard = "so where on earth did they put the thing now, extrude";
        assert_eq!(names().read(heard), None, "among too many others");
        assert_eq!(names().read_after(heard, 9).map(|c| c.what), Some(What::Tools(vec![0])));
        assert_eq!(names().read_after(heard, 500), None);
    }

    #[test]
    fn how_far_apart_two_names_sound() {
        let sound = |text: &str| String::from_utf8(sounds(&words(text))).unwrap();
        assert_eq!(
            (sound("phillip"), sound("knight"), sound("extrewd"), sound("wreck")),
            ("fElEp".into(), "nEt".into(), "EkstrOd".into(), "rEk".into())
        );
        assert_eq!(sound("press pole"), sound("press pull"));
        assert_eq!(apart(b"abc", b"abc", 0), Some(0));
        assert_eq!(apart(b"tEb", b"tEp", 100), Some(50), "easily taken for the other");
        assert_eq!(apart(b"tEb", b"tEbl", 100), Some(100));
        assert_eq!(apart(b"tEb", b"tEbl", 99), None);
        assert_eq!((apart(b"", b"tE", 200), apart(b"tE", b"", 200), apart(b"", b"", 0)), (Some(150), Some(150), Some(0)));
    }

    #[test]
    fn hostile_words_and_names_end() {
        let mut names = names();
        names.add(99, &"a/".repeat(5000), true);
        names.add(99, &"word ".repeat(5000), true);
        names.add(99, "/", true);
        names.add(99, "", true);
        for heard in ["extrude ".repeat(100_000), "extrude no ".repeat(9000), "line no the ".repeat(9000), "\u{130}\u{1f1e6}\u{0301}'".repeat(9000), "9".repeat(9000), "open ".repeat(9000)] {
            let _ = names.read(&heard);
        }
        for i in 0..MAX_NAMES + 10 {
            names.add(i, &format!("name {i}"), true);
        }
        assert!(names.tools.len() <= MAX_NAMES);
    }
}
