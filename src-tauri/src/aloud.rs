//! How things are said out loud: numbers, part numbers, units and places in words, and words in sounds.
//!
//! The voices come from people reading sentences, and "A-01" or "12 oz" isn't one. Everything that is read out
//! goes through `spoken` first. Voices that want sounds instead of letters get them from `Sounds`, which knows
//! 175,000 words and has a guess for the rest, so that no word is ever left out.

use crate::pack::{count, dollars};
use std::io::Read;

/// What stands behind a number, and how it is said for one and for more.
const UNITS: [(&str, &str, &str); 34] = [
    ("oz", "ounce", "ounces"), ("lb", "pound", "pounds"), ("lbs", "pound", "pounds"), ("in", "inch", "inches"), ("ft", "foot", "feet"), ("mm", "millimeter", "millimeters"), ("cm", "centimeter", "centimeters"), ("g", "gram", "grams"), ("kg", "kilogram", "kilograms"), ("ml", "milliliter", "milliliters"), ("l", "liter", "liters"), ("qt", "quart", "quarts"), ("gal", "gallon", "gallons"),
    ("v", "volt", "volts"), ("vac", "volt", "volts"), ("w", "watt", "watts"), ("kw", "kilowatt", "kilowatts"), ("a", "amp", "amps"), ("hz", "hertz", "hertz"), ("mhz", "megahertz", "megahertz"), ("uf", "microfarad", "microfarads"), ("mfd", "microfarad", "microfarads"), ("hp", "horsepower", "horsepower"), ("rpm", "R P M", "R P M"), ("psi", "P S I", "P S I"), ("btu", "B T U", "B T U"), ("yd", "yard", "yards"), ("pk", "pack", "pack"), ("pc", "piece", "pieces"), ("pcs", "piece", "pieces"), ("ct", "count", "count"), ("ga", "gauge", "gauge"), ("min", "minute", "minutes"), ("sq", "square", "square"),
];
/// Short words in capitals that are said letter by letter, though they could be read as a word.
const LETTERS: &[&str] = &["UPS", "USPS", "LED", "US", "USA", "ID", "PIN", "GE", "LG", "OEM", "AC", "DC", "TV", "PC", "UPC", "SKU", "OK"];
const SHORT: &[(&str, &str)] = &[("w/", "with"), ("&", "and"), ("+", "plus"), ("no.", "number"), ("approx.", "about"), ("qty", "quantity"), ("qty.", "quantity"), ("pkg", "package"), ("pkgs", "packages"), ("assy", "assembly"), ("st.", "saint"), ("mt.", "mount"), ("ft.", "fort"), ("vs", "versus"), ("vs.", "versus")];
const TENS: [&str; 8] = ["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
const TEENS: [&str; 7] = ["thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"];

/// A whole number the way people say it.
pub fn number(n: u64) -> String {
    match n {
        0 => "zero".into(),
        1..=12 => count(n as i64),
        13..=19 => TEENS[n as usize - 13].into(),
        20..=99 => format!("{}{}", TENS[n as usize / 10 - 2], if n % 10 == 0 { String::new() } else { format!(" {}", count((n % 10) as i64)) }),
        100..=999 => format!("{} hundred{}", count((n / 100) as i64), rest(n % 100)),
        1000..=999_999 => format!("{} thousand{}", number(n / 1000), rest(n % 1000)),
        _ => format!("{} million{}", number(n / 1_000_000), rest(n % 1_000_000)),
    }
}
fn rest(n: u64) -> String {
    if n == 0 { String::new() } else { format!(" {}", number(n)) }
}
fn digit(c: char) -> &'static str {
    ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"][c.to_digit(10).unwrap_or(0) as usize]
}

/// A number inside a code or a place. Short ones are numbers, long ones are read out digit by digit, four at a time.
fn run(d: &str) -> String {
    match d.len() {
        1 => digit(d.chars().next().unwrap()).into(),
        2 if d.starts_with('0') => format!("oh {}", digit(d.chars().nth(1).unwrap())),
        2 => number(d.parse().unwrap_or(0)),
        n => {
            // Five to seven break after three, like a phone number.
            let first = if (5..8).contains(&n) { 3 } else { 4 };
            let one = |c: &str| c.chars().map(digit).collect::<Vec<_>>().join(" ");
            let mut out = one(&d[..first.min(n)]);
            for c in d.as_bytes()[first.min(n)..].chunks(4) {
                out = format!("{out}, {}", one(std::str::from_utf8(c).unwrap_or("")));
            }
            out
        }
    }
}

/// Letters and digits mixed, like "A-01" or "WPW10321304".
fn code(w: &str) -> String {
    let mut parts: Vec<String> = vec![];
    let mut kind = None;
    for c in w.chars() {
        let k = if c.is_ascii_digit() { Some(true) } else if c.is_alphabetic() { Some(false) } else { None };
        if k.is_some() && k == kind {
            parts.last_mut().unwrap().push(c);
        } else if k.is_some() {
            parts.push(c.to_string());
        }
        kind = k;
    }
    let long = parts.iter().map(String::len).sum::<usize>() > 5;
    let said: Vec<String> = parts
        .iter()
        .map(|p| {
            if p.starts_with(|c: char| c.is_ascii_digit()) {
                run(p)
            } else if p.len() > 2 && p.chars().any(char::is_lowercase) {
                p.clone()
            } else {
                p.to_uppercase().chars().map(String::from).collect::<Vec<_>>().join(" ")
            }
        })
        .collect();
    // "A oh" runs together without a stop.
    said.join(if long { ", " } else { " " }).replace(" oh ", ", oh ").replace(",, oh", ", oh")
}

fn whole(s: &str) -> Option<u64> {
    let plain = s.replace(',', "");
    (!plain.is_empty() && plain.len() <= 9 && plain.bytes().all(|b| b.is_ascii_digit()) && !s.starts_with(',')).then(|| plain.parse().ok()).flatten()
}

/// "12", "1,250", "1.5", "3/4" and "1-1/2".
fn amount(s: &str) -> Option<String> {
    if let Some((a, b)) = s.split_once('/') {
        if let Some((w, a)) = a.split_once('-') {
            return Some(format!("{} and {}", amount(w)?, amount(&format!("{a}/{b}"))?));
        }
        let (a, b) = (whole(a)?, whole(b)?);
        let name = match b {
            2 => "half",
            3 => "third",
            4 => "quarter",
            8 => "eighth",
            16 => "sixteenth",
            32 => "thirty second",
            64 => "sixty fourth",
            _ => return Some(format!("{} over {}", number(a), number(b))),
        };
        return Some(format!("{} {name}{}", number(a), if a == 1 { "" } else { "s" }));
    }
    if let Some((a, b)) = s.split_once('.') {
        let a = if a.is_empty() { 0 } else { whole(a)? };
        return (!b.is_empty() && b.len() < 5 && b.bytes().all(|b| b.is_ascii_digit())).then(|| format!("{} point {}", number(a), b.chars().map(digit).collect::<Vec<_>>().join(" ")));
    }
    let n = whole(s)?;
    // Longer ones without a comma are part numbers, and so is anything with a zero in front.
    Some(if s.len() > 3 && !s.contains(',') || s.len() > 1 && s.starts_with('0') { run(s) } else { number(n) })
}

fn ordinal(w: &str) -> Option<&'static str> {
    const W: [&str; 12] = ["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth", "eleventh", "twelfth"];
    let end = w.find(|c: char| !c.is_ascii_digit())?;
    ["st", "nd", "rd", "th"].contains(&w[end..].to_ascii_lowercase().as_str()).then(|| W.get(w[..end].parse::<usize>().ok()?.checked_sub(1)?).copied())?
}

/// One word without the marks around it. `last` is true when nothing follows it closely.
fn word(w: &str, last: bool) -> String {
    let low = w.to_ascii_lowercase();
    if let Some(c) = w.strip_prefix('$').and_then(|m| m.replace(',', "").parse::<f64>().ok()) {
        return dollars((c * 100.0).round() as i64).split(' ').map(|w| whole(w).map_or(w.into(), number)).collect::<Vec<_>>().join(" ");
    }
    if let Some(n) = w.strip_prefix('#').filter(|n| !n.is_empty()) {
        return format!("number {}", word(n, last));
    }
    if let Some(n) = w.strip_suffix('%').and_then(amount) {
        return format!("{n} percent");
    }
    if let Some(n) = w.strip_suffix(['"', '\u{201d}', '\u{2033}']).and_then(amount) {
        return format!("{n} {}", if last && n != "one" { "inches" } else { "inch" });
    }
    if !w.bytes().any(|b| b.is_ascii_digit()) {
        let caps = w.len() > 1 && w.chars().all(|c| c.is_ascii_uppercase());
        let vowel = low.contains(['a', 'e', 'i', 'o', 'u', 'y']);
        return if caps && (LETTERS.contains(&w) || !vowel && w.len() < 6) { w.chars().map(String::from).collect::<Vec<_>>().join(" ") } else { w.replace('/', " ") };
    }
    if let Some(o) = ordinal(w) {
        return o.into();
    }
    if let Some(n) = amount(w) {
        return n;
    }
    // "9x6x4" and "9×6"
    let sides: Vec<&str> = low.split(['x', '\u{d7}']).collect();
    if sides.len() > 1 {
        let all: Vec<String> = sides.iter().enumerate().filter_map(|(k, s)| amount(s).or_else(|| (k == sides.len() - 1).then(|| united(s, last)).flatten())).collect();
        if all.len() == sides.len() {
            return all.join(" by ");
        }
    }
    united(w, last).unwrap_or_else(|| code(w))
}

/// "12oz" and "120V". A letter in capitals after a whole number may as well be part of a code, so only known units count.
fn united(w: &str, last: bool) -> Option<String> {
    let end = w.rfind(|c: char| c.is_ascii_digit())? + 1;
    let low = w[end..].to_ascii_lowercase();
    let u = UNITS.iter().find(|u| u.0 == low)?;
    let n = whole(&w[..end]).map(number).or_else(|| amount(w[..end].trim_end_matches('-')))?;
    Some(format!("{n} {}", if last && n != "one" { u.2 } else { u.1 }))
}

/// A sentence with everything in it written as it is said.
pub fn spoken(text: &str) -> String {
    let all: Vec<&str> = text.split_whitespace().collect();
    let mut out: Vec<String> = vec![];
    // Whether the word before was an amount, so that a unit can follow.
    let mut amt: Option<bool> = None;
    for (k, w) in all.iter().enumerate() {
        let low = w.to_ascii_lowercase();
        if let Some((_, s)) = SHORT.iter().find(|s| s.0 == low && !(s.0 == "ft." && amt.is_some()) && !(s.0 == "no." && !all.get(k + 1).is_some_and(|n| n.starts_with(|c: char| c.is_ascii_digit())))) {
            out.push(s.to_string());
            amt = None;
            continue;
        }
        let inner = w.trim_start_matches(['(', '[', '"', '\'', '\u{201c}', '\u{2018}']);
        // Some of these belong to a number: 5" and 10%.
        let core = inner.trim_end_matches([',', '.', ';', ':', '!', '?', ')', ']']);
        let core = if core.starts_with(|c: char| c.is_ascii_digit()) { core } else { core.trim_end_matches(['"', '\'', '\u{201d}', '\u{2019}']) };
        let tail = &inner[core.len()..];
        if core.is_empty() || !core.chars().any(char::is_alphanumeric) {
            // A dash on its own is a short stop.
            if let Some(l) = out.last_mut().filter(|l| !l.ends_with([',', '.', '!', '?', ';', ':'])) {
                l.push(if tail.contains(['.', '!', '?']) { '.' } else { ',' });
            }
            continue;
        }
        let end = k + 1 == all.len();
        let last = !tail.is_empty() && (tail != "." || end) || all.get(k + 1).is_none_or(|n| !n.starts_with(char::is_alphanumeric) || ["in", "and", "or", "for", "to", "of"].contains(n));
        let unit = amt.and_then(|many| UNITS.iter().find(|u| u.0 == low.trim_end_matches([',', '.', ';', ':', '!', '?', ')'])).filter(|u| core.len() > 1 && (u.0 != "in" || tail.starts_with('.') || last && !tail.is_empty())).map(|u| if last && many { u.2 } else { u.1 }));
        let next = all.get(k + 1).map(|n| n.to_ascii_lowercase());
        let before_unit = next.as_ref().is_some_and(|n| n != "a" && UNITS.iter().any(|u| u.0 == n.trim_end_matches([',', '.'])));
        let mut said = if low == "x" && amt.is_some() { "by".into() } else { unit.map(String::from).or_else(|| before_unit.then(|| whole(core).map(number)).flatten()).unwrap_or_else(|| word(core, last)) };
        amt = amount(core).map(|_| core != "1");
        // Brackets become short stops, and the dot of "oz." isn't the end of a sentence.
        if *w != inner && w.starts_with(['(', '[']) {
            if let Some(l) = out.last_mut().filter(|l| !l.ends_with([',', '.', '!', '?', ';', ':'])) {
                l.push(',');
            }
        }
        match tail.chars().find(|c| !matches!(c, '"' | '\'' | '\u{201d}' | '\u{2019}')) {
            Some(')' | ']') if !end || tail.contains('.') => said.push_str(if tail.contains(['.', '!', '?']) { "." } else { "," }),
            Some('.') if !end && unit.is_some() => {}
            Some(c @ (',' | '.' | '!' | '?' | ';' | ':')) => said.push(c),
            _ => {}
        }
        out.push(said);
    }
    out.join(" ")
}

/// Words that lose their weight inside a sentence. Reading each of them in full is what makes a machine sound like one.
const WEAK: &[(&str, &str)] = &[("and", "ænd"), ("an", "ən"), ("to", "tə"), ("of", "ʌv"), ("is", "ɪz"), ("on", "ɔn"), ("i", "I"), ("not", "nˈɑt"), ("no", "nˈO")];
/// Brands and names that the word list leaves out.
const BRANDS: &[(&str, &str)] = &[
    ("amana", "əmˈɑnə"), ("bosch", "bˈɑʃ"), ("electrolux", "əlˈɛktɹəlˌʌks"), ("etsy", "ˈɛtsi"), ("fedex", "fˈɛdˌɛks"), ("frigidaire", "fɹˌɪʤədˈɛɹ"), ("haier", "hˈIəɹ"), ("kenmore", "kˈɛnmˌɔɹ"), ("kitchenaid", "kˈɪʧənˌAd"), ("maytag", "mˈAtˌæɡ"), ("samsung", "sˈæmsˌʌŋ"), ("shopify", "ʃˈɑpəfˌI"), ("speedqueen", "spˈidkwˌin"),
];
const NAMES: [&str; 26] = ["ˈA", "bˈi", "sˈi", "dˈi", "ˈi", "ˈɛf", "ʤˈi", "ˈAʧ", "ˈI", "ʤˈA", "kˈA", "ˈɛl", "ˈɛm", "ˈɛn", "ˈO", "pˈi", "kjˈu", "ˈɑɹ", "ˈɛs", "tˈi", "jˈu", "vˈi", "dˈʌbəljˌu", "ˈɛks", "wˈI", "zˈi"];

/// What each word sounds like, in the letters that Kokoro was taught with. The list is from its own word
/// list, Misaki (Apache 2.0), sorted, one word to a line.
pub struct Sounds {
    text: String,
    lines: Vec<u32>,
}

impl Sounds {
    pub fn new() -> Sounds {
        let mut text = String::new();
        let _ = bzip2::read::BzDecoder::new(&include_bytes!("sounds.bz2")[..]).read_to_string(&mut text);
        let mut at = 0;
        let lines = text.lines().map(|l| { let a = at; at += l.len() as u32 + 1; a }).collect();
        Sounds { text, lines }
    }

    fn look(&self, w: &str) -> Option<&str> {
        if let Some(b) = BRANDS.iter().find(|b| b.0 == w) {
            return Some(b.1);
        }
        let line = |a: u32| self.text[a as usize..].split('\n').next().unwrap_or("").split_once(' ').unwrap_or_default();
        self.lines.binary_search_by(|a| line(*a).0.cmp(w)).ok().map(|n| line(self.lines[n]).1)
    }

    /// A word that isn't in the list: without its ending, as two words, or by the usual rules of spelling.
    fn guess(&self, w: &str) -> String {
        if !w.contains(['a', 'e', 'i', 'o', 'u', 'y']) {
            return w.chars().filter_map(|c| NAMES.get((c as usize).wrapping_sub(97))).copied().collect::<Vec<_>>().join(" ");
        }
        if let Some(s) = w.strip_suffix("'s").or_else(|| w.strip_suffix('s')).filter(|s| s.len() > 2).and_then(|s| self.look(s)) {
            let end = if s.ends_with(['s', 'z', 'ʃ', 'ʒ', 'ʧ', 'ʤ']) { "ᵻz" } else if s.ends_with(['p', 't', 'k', 'f', 'θ']) { "s" } else { "z" };
            return format!("{s}{end}");
        }
        // Halves that are as even as possible.
        let mut cuts: Vec<usize> = (3..w.len().saturating_sub(2)).filter(|n| w.is_char_boundary(*n)).collect();
        cuts.sort_by_key(|n| n.abs_diff(w.len() / 2));
        if let Some((a, b)) = cuts.iter().find_map(|n| Some((self.look(&w[..*n])?, self.look(&w[*n..])?))) {
            return format!("{a}{}", b.replace('ˈ', "ˌ"));
        }
        by_rule(w)
    }

    fn one(&self, w: &str) -> String {
        let low = w.to_lowercase().replace('\u{2019}', "'");
        if let Some(s) = WEAK.iter().find(|x| x.0 == low) {
            return s.1.into();
        }
        self.look(&low).map_or_else(|| self.guess(low.trim_matches('\'')), String::from)
    }

    /// The sounds of a sentence that `spoken` made, with its commas and dots.
    pub fn say(&self, s: &str) -> String {
        let all: Vec<&str> = s.split([' ', '-', '\u{2013}', '\u{2014}', '/']).filter(|w| w.chars().any(char::is_alphanumeric)).collect();
        let bare = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'').to_string();
        let mut out = String::new();
        // Backwards, because "the" and "a" depend on what follows.
        let mut next = String::new();
        for (k, w) in all.iter().enumerate().rev() {
            let b = bare(w);
            let follows = all.get(k + 1).map(|n| bare(n));
            // "A box" and the A of "A two" look the same. A small word follows the first.
            let letter = b.len() == 1 && b != "I" && b.chars().all(|c| c.is_ascii_uppercase()) && !(b == "A" && k == 0 && follows.as_ref().is_some_and(|f| f.len() > 1 && f.chars().all(char::is_lowercase)));
            let open = next.trim_start_matches(['ˈ', 'ˌ']).starts_with(['ə', 'ɪ', 'i', 'ɛ', 'æ', 'ɑ', 'ʌ', 'ɔ', 'u', 'ʊ', 'ɜ', 'A', 'I', 'O', 'W', 'Y', 'ᵻ']);
            let sound = if letter {
                NAMES[(b.as_bytes()[0] - b'A') as usize].to_string()
            } else {
                match b.to_lowercase().as_str() {
                    "a" => "ə".into(),
                    "the" if open => "ði".into(),
                    "the" => "ðə".into(),
                    _ => self.one(&b),
                }
            };
            let tail: String = w.chars().rev().take_while(|c| !c.is_alphanumeric()).filter(|c| matches!(c, ',' | '.' | '!' | '?' | ';' | ':')).collect();
            let gap = if out.is_empty() { "" } else { " " };
            out = format!("{sound}{}{gap}{out}", tail.chars().rev().collect::<String>());
            next = sound;
        }
        out
    }
}

/// Spelling to sound, for made-up brands and rare names.
fn by_rule(w: &str) -> String {
    const R: &[(&str, &str)] = &[
        ("tion", "ʃən"), ("sion", "ʒən"), ("ough", "O"), ("igh", "I"), ("tch", "ʧ"), ("dge", "ʤ"), ("eau", "O"), ("ch", "ʧ"), ("sh", "ʃ"), ("ph", "f"), ("th", "θ"), ("ck", "k"), ("qu", "kw"), ("wh", "w"), ("wr", "ɹ"), ("kn", "n"), ("ng", "ŋ"), ("ee", "i"), ("ea", "i"), ("oo", "u"), ("ou", "W"), ("ow", "O"), ("oi", "Y"), ("oy", "Y"), ("ai", "A"), ("ay", "A"), ("ei", "I"), ("ey", "i"), ("ie", "i"), ("oa", "O"), ("au", "ɔ"), ("aw", "ɔ"), ("ew", "u"), ("ue", "u"), ("er", "əɹ"), ("ir", "ɜɹ"), ("ur", "ɜɹ"), ("ar", "ɑɹ"), ("or", "ɔɹ"), ("ce", "sɛ"), ("ci", "sɪ"), ("cy", "si"), ("ge", "ʤɛ"),
        ("bb", "b"), ("dd", "d"), ("ff", "f"), ("gg", "ɡ"), ("ll", "l"), ("mm", "m"), ("nn", "n"), ("pp", "p"), ("rr", "ɹ"), ("ss", "s"), ("tt", "t"), ("zz", "z"),
        ("a", "æ"), ("b", "b"), ("c", "k"), ("d", "d"), ("e", "ɛ"), ("f", "f"), ("g", "ɡ"), ("h", "h"), ("i", "ɪ"), ("j", "ʤ"), ("k", "k"), ("l", "l"), ("m", "m"), ("n", "n"), ("o", "ɑ"), ("p", "p"), ("q", "k"), ("r", "ɹ"), ("s", "s"), ("t", "t"), ("u", "ʌ"), ("v", "v"), ("w", "w"), ("x", "ks"), ("y", "i"), ("z", "z"),
    ];
    let mut out = String::new();
    let mut at = 0;
    let mut hit = false;
    while at < w.len() {
        let r = &w[at..];
        // An e at the end is silent, and makes the vowel before it long.
        if r == "e" && at > 2 {
            break;
        }
        let long = r.len() == 3 && r.ends_with('e') && !r[1..].starts_with(['a', 'e', 'i', 'o', 'u', 'r', 'w', 'x', 'y']);
        let (n, s) = match (long, r.as_bytes()[0]) {
            (true, b'a') => (1, "A"),
            (true, b'i') => (1, "I"),
            (true, b'o') => (1, "O"),
            (true, b'u') => (1, "u"),
            _ => R.iter().find(|x| r.starts_with(x.0)).map_or((r.chars().next().map_or(1, char::len_utf8), ""), |x| (x.0.len(), x.1)),
        };
        if !hit && s.starts_with(['ə', 'ɪ', 'i', 'ɛ', 'æ', 'ɑ', 'ʌ', 'ɔ', 'u', 'ɜ', 'A', 'I', 'O', 'W', 'Y']) {
            out.push('ˈ');
            hit = true;
        }
        out.push_str(s);
        at += n;
    }
    out
}

/// The same sounds in the letters that Piper's voices were taught with, which are eSpeak's.
pub fn ipa(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut out = String::new();
    for (k, x) in c.iter().enumerate() {
        let strong = k > 0 && matches!(c[k - 1], 'ˈ' | 'ˌ');
        let r = c.get(k + 1) == Some(&'ɹ');
        match x {
            'A' => out.push_str("eɪ"),
            'I' => out.push_str("aɪ"),
            'O' => out.push_str("oʊ"),
            'W' => out.push_str("aʊ"),
            'Y' => out.push_str("ɔɪ"),
            'ʤ' => out.push_str("dʒ"),
            'ʧ' => out.push_str("tʃ"),
            'ᵊ' => out.push('ə'),
            'ə' if r => out.push('ɚ'),
            'ɜ' if r => out.push_str("ɜː"),
            'ɹ' if k > 0 && matches!(c[k - 1], 'ə' | 'ɜ') => {
                // It is part of the vowel, and only heard on its own before another one.
                if c.get(k + 1).is_some_and(|n| "ˈˌəɪiɛæɑʌɔuAIOWY".contains(*n)) {
                    out.push('ɹ');
                }
            }
            'i' | 'u' if strong => {
                out.push(*x);
                out.push('ː');
            }
            'ɑ' | 'ɔ' => {
                out.push(*x);
                out.push('ː');
            }
            _ => out.push(*x),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_codes_are_said_the_way_people_say_them() {
        for (a, b) in [
            ("Group 2 of 14.", "Group two of fourteen."),
            ("It's all in Aisle 1, bin A-01.", "It's all in Aisle one, bin A, oh one."),
            ("Drain Pump in Shelf A2.", "Drain Pump in Shelf A two."),
            ("In each box, two 12 oz mugs.", "In each box, two twelve ounce mugs."),
            ("It weighs 12 oz.", "It weighs twelve ounces."),
            ("It weighs 1 lb. and 2 oz.", "It weighs one pound and two ounces."),
            ("a 12oz mug (navy)", "a twelve ounce mug, navy"),
            ("WPW10321304", "W P W, one zero three two, one three zero four"),
            ("part 279838, DC47-00019A", "part two seven nine, eight three eight, D C, forty seven, zero zero zero, one nine, A"),
            ("a 9 x 6 box, or 9x6x4", "a nine by six box, or nine by six by four"),
            ("$21.60 with USPS 2nd Day", "twenty one dollars and sixty cents with U S P S second Day"),
            ("120V 5400W 3/4 in. valve", "one hundred twenty volt five thousand four hundred watt three quarters inch valve"),
            ("1,250 orders & 5% more", "one thousand two hundred fifty orders and five percent more"),
            ("1.5 lbs", "one point five pounds"),
            ("5\" fan - white", "five inch fan, white"),
            ("LED kit w/ UPS label", "L E D kit with U P S label"),
            ("Print labels.", "Print labels."),
            ("Order 10 42.", "Order ten forty two."),
            ("", ""),
        ] {
            assert_eq!(spoken(a), b, "{a}");
        }
    }

    #[test]
    fn every_word_has_a_sound() {
        let s = Sounds::new();
        assert!(s.lines.len() > 170_000);
        assert_eq!(s.say("The enamel mug, in a box."), "ði ɪnˈæməl mˈʌɡ, ɪn ə bˈɑks.");
        assert_eq!(s.say("The box in shelf A two"), "ðə bˈɑks ɪn ʃˈɛlf ˈA tˈu");
        assert_eq!(s.say("A label"), "ə lˈAbəl");
        for w in ["Frigidaire", "qzx", "Vornado", "doorbins", "Zorbix", "Miele's", "naïve", "crème"] {
            assert!(!s.say(w).is_empty(), "{w}");
        }
        assert_eq!(ipa("ðə ɹəfɹˈɪʤəɹˌATəɹ dˈɔɹ").replace('T', "ɾ"), "ðə ɹəfɹˈɪdʒɚɹˌeɪɾɚ dˈɔːɹ");
    }
}
