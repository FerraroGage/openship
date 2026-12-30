//! Changing the weight or the box by voice, and looking things up, by plain rules and with no AI.
//!
//! As in words.rs, it only counts when it is everything that was said. "No, make it 22 pounds" sets the weight, and
//! "my dog weighs 20 pounds" does nothing. None of this can buy. `preview/change.js` has a smaller copy for the preview,
//! and `scripts/phrases.json` has sentences that both are tried with.

use crate::words::{digits, off_key, once, saved_boxes, Ask, AFTER, BEFORE};

/// What a sentence means here, or that its phrase was switched off.
#[derive(Debug, PartialEq)]
pub enum Found {
    Is(Ask),
    Off,
}

/// In front of what was meant instead. After these a number may stand on its own: "I mean 22 pounds".
const SURE: &[&str] = &["thats wrong", "that was wrong", "that isnt right", "thats not right", "thats incorrect", "its wrong", "correction", "corrections", "i mean", "i meant", "i meant to say", "actually", "my mistake", "my bad", "oops", "that strong", "thats strong", "that wrong", "thats long"];
/// After these at least an "it's" has to be there: "no, it's 22 pounds".
const NO: &[&str] = &["no", "no no", "nope", "wait", "sorry", "wrong", "hold on", "hang on", "not that"];
const LEADS: &[&str] = &["oh", "hmm", "could you", "would you", "will you", "can we", "could we", "lets", "go ahead and", "i want to", "i need to", "id like to", "tell me"];
const TAILS: &[&str] = &["instead", "for this one", "for that one", "on this one", "for this", "for these", "for it", "for this box", "for this order", "for this group", "for each box", "each", "right now", "real quick", "actually"];

const CHANGE: &[&str] = &["change", "changed", "changes", "chain", "chains", "set", "sat", "sit", "make", "update", "fix", "correct", "switch", "edit", "adjust", "enter"];
/// How the listener writes these down.
const WEIGHT: &[&str] = &["weight", "weights", "waits", "wait", "waite", "weigh", "weighs", "weighed", "way", "wade"];
const WEIGHS: &[&str] = &["weighs", "weigh", "weighed", "weight", "weights", "waits", "wait", "ways", "way", "whey"];
const BOX: &[&str] = &["box", "boxes", "bucks", "books", "fox", "boxed"];
const HOLDS: &[&str] = &["box", "carton", "mailer", "envelope", "bag", "tube", "one"];
const BY: &[&str] = &["by", "buy", "bye", "bi", "x", "times"];
/// Stands between "weight" or "box" and the number, and means nothing.
const LINK: &[&str] = &["to", "at", "as", "is", "be", "should", "now", "about", "around", "only", "exactly", "its", "it", "of", "a", "the"];
const MAKE: &[&str] = &["make it", "make that", "make this", "makes it", "may get", "make them", "make each", "make each one", "call it", "set it to", "set that to", "set it at", "change it to", "change that to", "changed it to", "change this to", "change to", "switch it to", "correct it to", "update it to", "put it at", "it should be", "that should be", "this should be", "should be", "its supposed to be", "it needs to be", "it should say"];
const WHO: &[&str] = &["it", "this", "that", "this one", "that one", "the box", "this box", "the package", "this package", "each", "each one", "each box", "they each", "it only", "it just", "it really", "it actually", "this only"];
const TAKE: &[&str] = &["use", "use the", "use a", "use my", "switch to", "switch to the", "switch to a", "change to", "change to the", "change to a", "go with", "go with the", "go with a", "try", "try the", "try a", "take the", "take a", "put it in", "put it in the", "put it in a", "put them in the", "put them in a", "put this in the", "put this in a", "pack it in the", "pack it in a", "pack them in the", "make it the", "make it a", "it goes in the", "it goes in a", "they go in the"];
/// Sizes that people call their boxes. When no box has that name, it is said, and "use the tool box" stays talk.
const SIZES: &[&str] = &["small", "medium", "large", "big", "little", "flat", "long", "tall", "extra large", "extra small"];

/// All of these are written the way `tidy` and `alias` leave them.
const FIXED: &[(Ask, &[&str])] = &[
    (Ask::Bigger, &["use a bigger box", "use the bigger box", "use bigger box", "bigger box", "a bigger box", "the bigger box", "use the next bigger box", "next bigger box", "use a larger box", "use the larger box", "larger box", "a larger box", "try a bigger box", "take a bigger box", "switch to a bigger box", "change to a bigger box", "change the box to a bigger one", "use a bigger one", "make the box bigger", "i need a bigger box", "it needs a bigger box", "this needs a bigger box", "next size up", "one size up", "use the next size up", "go up a size", "go up one size"]),
    (Ask::Smaller, &["use a smaller box", "use the smaller box", "use smaller box", "smaller box", "a smaller box", "the smaller box", "use the next smaller box", "next smaller box", "try a smaller box", "take a smaller box", "switch to a smaller box", "change to a smaller box", "change the box to a smaller one", "use a smaller one", "make the box smaller", "i need a smaller box", "it needs a smaller box", "this needs a smaller box", "next size down", "one size down", "use the next size down", "go down a size", "go down one size"]),
    (Ask::Usual, &["back to the usual box", "go back to the usual box", "use the usual box", "use my usual box", "the usual box", "usual box", "back to the normal box", "go back to the normal box", "use the normal box", "back to the regular box", "use the regular box", "change the box back", "switch back to the usual box", "change back to the usual box"]),
    (Ask::PutBack, &["put it back", "put that back", "put it back the way it was", "put it back how it was", "change it back", "change that back", "undo the change", "undo that change", "undo my change", "take that back", "back to what it was", "go back to what it was"]),
    (Ask::Price, &["whats the rate", "whats the rate of this", "whats the rate on this", "what are the rate", "get the rate", "check the rate", "look up the rate", "the rate", "rate", "how much is shipping", "how much is the shipping", "how much is it to ship", "how much to ship", "how much to ship it", "how much to ship this", "how much is it to ship this", "how much does it cost to ship", "how much does it cost to ship this", "how much does shipping cost", "how much will shipping be", "what does shipping cost", "whats the shipping", "whats the shipping cost", "how much is postage", "how much is the postage", "whats the postage", "how much is the label", "how much are the labels", "how much is a label", "what does the label cost", "whats the price", "get the price", "check the price", "look up the price", "what does it cost", "what does this cost", "what will it cost", "what would it cost", "how much does it cost", "how much will it cost", "how much would it cost", "how much is it", "how much is this", "how much is this one", "how much is it going to cost"]),
    (Ask::Least, &["whats the cheapest", "whats the cheapest rate", "whats the cheapest way", "whats the cheapest shipping", "whats the cheapest option", "whats cheapest", "which one is the cheapest", "which is the cheapest", "which is cheapest", "whos the cheapest", "whos cheapest", "whats the lowest rate", "whats the lowest price", "whats the best rate", "whats the best price"]),
    (Ask::Soonest, &["whats the fastest", "whats the fastest rate", "whats the fastest way", "whats the fastest shipping", "whats the fastest option", "whats fastest", "whats the quickest", "whats the quickest way", "which one is the fastest", "which is the fastest", "which is fastest", "whos the fastest", "whos fastest"]),
    (Ask::Cheapest, &["use the cheapest", "cheapest", "the cheapest", "use cheapest", "cheapest one", "use the cheapest one", "cheapest shipping", "use the cheapest shipping", "ship it cheap"]),
    (Ask::Fastest, &["use the fastest", "fastest", "the fastest", "use fastest", "fastest one", "use the fastest one", "fastest shipping", "use the fastest shipping", "ship it fast"]),
    (Ask::Hold, &["hold this order", "hold this one", "put it on hold", "put this on hold", "put this one on hold", "put this order on hold"]),
    (Ask::Weight, &["what does it weigh", "what does this weigh", "what does this one weigh", "what does the box weigh", "what do they weigh", "how much does it weigh", "how much does this weigh", "how much does the box weigh", "how heavy is it", "how heavy is this", "how heavy is this one", "how heavy is the box", "whats the weight", "whats it weigh", "tell me the weight", "read the weight"]),
    (Ask::Box, &["whats the box", "which box is it", "whats the size of the box"]),
    (Ask::Who, &["where does it go", "where does this go", "where does this one go", "where do they go", "where does it ship to", "who does it go to", "who gets it", "who gets this", "whos the buyer", "whos the customer", "wheres it shipping to"]),
    (Ask::Due, &["whens it due", "whens this due", "whens this one due", "whens it going out", "when does it have to go out", "when does it have to ship", "when does it need to ship", "when does this have to go out", "when does this need to ship", "when does it need to go out", "when do they need it", "whats the due date", "whats the ship by date", "is this one late", "is this order late", "is it due today"]),
    (Ask::Paid, &["what did they pay for shipping", "how much did they pay for shipping", "what did the buyer pay for shipping", "how much did the buyer pay for shipping", "what did the customer pay for shipping", "how much did the customer pay for shipping", "did they pay for shipping", "who paid for shipping", "what did they pay to ship", "what did they pay for postage", "how much shipping did they pay"]),
    (Ask::Stock, &["how many do we have", "how many do we have left", "how many do i have", "how many do i have left", "how many have we got", "how many do we got", "how many are in stock", "how many are left in stock", "how many are on the shelf", "how many are left on the shelf", "how many of these do we have", "how many of these are left", "how many of them do we have", "whats in stock", "is it in stock", "do we have more", "do we have any more"]),
    (Ask::Sku, &["whats the sku", "whats the sku number", "whats its sku", "read the sku", "tell me the sku", "what sku is it", "what sku is this", "which sku is it", "read me the sku"]),
    (Ask::PartNo, &["whats the part number", "whats its part number", "read the part number", "tell me the part number", "what part number is it", "what part number is this", "which part number is it", "read me the part number"]),
    (Ask::Again, &["print it again", "print them again", "print that again", "print this again", "print again", "print the label again", "print the labels again", "print another one", "print another copy", "print another label", "reprint", "reprint it", "reprint them", "reprint the label", "reprint the labels"]),
];

fn unit(w: &str) -> Option<(bool, f64)> {
    Some(match w {
        "pound" | "pounds" | "lb" | "lbs" | "pounce" => (false, 16.0),
        "ounce" | "ounces" | "oz" | "announces" => (false, 1.0),
        "kg" | "kgs" | "kilo" | "kilos" | "kilogram" | "kilograms" | "kilogramme" | "kilogrammes" => (true, 1000.0),
        "g" | "gram" | "grams" | "gramme" | "grammes" => (true, 1.0),
        _ => return None,
    })
}
fn length(w: &str) -> Option<bool> {
    match w {
        "inch" | "inches" | "in" | "ins" => Some(false),
        "cm" | "cms" | "centimeter" | "centimeters" | "centimetre" | "centimetres" => Some(true),
        _ => None,
    }
}

/// Small letters and single words, with the numbers in one shape: "14x10x6", "22lbs", "1 1/2" and ".5" too.
pub fn tidy(text: &str) -> String {
    let c: Vec<char> = text.to_lowercase().chars().collect();
    let digit = |n: Option<usize>| n.and_then(|n| c.get(n)).is_some_and(char::is_ascii_digit);
    let mut s = String::new();
    for (n, ch) in c.iter().enumerate() {
        let (before, after) = (digit(n.checked_sub(1)), digit(Some(n + 1)));
        match ch {
            '.' if after => s += if before { "." } else { " 0." },
            '/' if before && after => s.push('/'),
            '-' if after && !before && n.checked_sub(1).is_none_or(|p| c[p] == ' ') => s += " minus ",
            '\u{d7}' | '*' => s += " by ",
            '"' | '\u{2033}' if before => s += " inches ",
            '\u{bd}' => s += " 1/2 ",
            '\u{bc}' => s += " 1/4 ",
            '\u{be}' => s += " 3/4 ",
            '\'' | '\u{2019}' => {}
            c if c.is_alphanumeric() => s.push(*c),
            _ => s.push(' '),
        }
    }
    let mut out: Vec<String> = vec![];
    for w in s.split_whitespace() {
        // "22lbs" and "14x10" are several words, and "wpw103" is one.
        let mut parts: Vec<String> = vec![];
        for ch in w.chars() {
            let number = |c: char| c.is_ascii_digit() || matches!(c, '.' | '/');
            match parts.last_mut() {
                Some(p) if p.starts_with(|c: char| c.is_ascii_digit()) == number(ch) => p.push(ch),
                _ => parts.push(ch.into()),
            }
        }
        let known = |p: &String| p.starts_with(|c: char| c.is_ascii_digit()) || p == "x" || unit(p).is_some() || length(p).is_some();
        if parts.len() < 2 || !w.starts_with(|c: char| c.is_ascii_digit()) || !parts.iter().all(known) {
            parts = vec![w.into()];
        }
        for p in parts {
            // A fraction goes to the whole number in front of it.
            if let Some(f) = p.split_once('/').and_then(|(a, b)| Some(a.parse::<f64>().ok()? / b.parse::<f64>().ok().filter(|b| *b > 0.0)?)) {
                let whole = out.last().and_then(|w| w.parse::<u32>().ok()).filter(|_| f < 1.0);
                if whole.is_some() {
                    out.pop();
                }
                out.push((f64::from(whole.unwrap_or(0)) + f).to_string());
                continue;
            }
            if p == "is" {
                if let Some(l) = out.last_mut().filter(|l| matches!(l.as_str(), "what" | "that" | "it" | "who" | "when" | "where")) {
                    l.push('s');
                    continue;
                }
            }
            out.push(p);
        }
    }
    once(&out.join(" ")).into()
}

/// One number: "22", "twenty two", "two point five", "one and a half", "a hundred and twenty".
fn number(w: &[&str]) -> Option<f64> {
    if let Some((rest, part)) = [("half", 0.5), ("quarter", 0.25)].iter().find_map(|(n, v)| Some((w.strip_suffix(&[*n])?, *v))) {
        return match rest {
            [] | ["a"] => Some(part),
            [a @ .., "and", "a"] | [a @ .., "and"] => Some(number(a)? + part),
            _ => None,
        };
    }
    match w {
        ["half", "a"] => return Some(0.5),
        ["three", "quarters" | "quarter"] | ["three", "quarters", "of", "a"] => return Some(0.75),
        [a @ .., "and", "three", "quarters"] => return Some(number(a)? + 0.75),
        ["a" | "an"] => return Some(1.0),
        [a, "hundred", b @ ..] => {
            let b = b.strip_prefix(&["and"]).unwrap_or(b);
            return Some(number(&[*a])? * 100.0 + if b.is_empty() { 0.0 } else { number(b)? });
        }
        _ => {}
    }
    if let Some(p) = w.iter().position(|x| *x == "point") {
        let (a, b) = (if p == 0 { "0".into() } else { whole(&w[..p])? }, digits(&w[p + 1..])?);
        return format!("{a}.{b}").parse().ok();
    }
    if let [one] = w {
        if let Ok(n) = one.parse::<f64>() {
            return n.is_finite().then_some(n);
        }
    }
    whole(w)?.parse().ok()
}
/// The same sounds, written down differently. Only when it is the whole number, so that "to 22" isn't 222.
fn whole(w: &[&str]) -> Option<String> {
    let same = match w {
        ["to" | "too"] => "2",
        ["for" | "fore"] => "4",
        ["won"] => "1",
        ["sex" | "sicks"] => "6",
        ["ate"] => "8",
        ["tin"] => "10",
        _ => return digits(w),
    };
    Some(same.into())
}

/// A whole weight and nothing else, as ounces, or as grams when it was said in those.
fn heavy(w: &[&str]) -> Option<Ask> {
    let (mut total, mut part, mut last): (f64, Vec<&str>, Option<(bool, f64)>) = (0.0, vec![], None);
    for x in w {
        let Some(u) = unit(x) else {
            if !(*x == "and" && part.is_empty()) {
                part.push(x);
            }
            continue;
        };
        // Pounds and then ounces, never twice the same.
        if last.is_some_and(|l| l.0 != u.0 || l.1 <= u.1) {
            return None;
        }
        total += number(&part)? * u.1;
        last = Some(u);
        part.clear();
    }
    let last = last?;
    match &part[..] {
        [] => {}
        ["a", "half"] | ["half"] => total += last.1 / 2.0,
        ["a", "quarter"] | ["quarter"] => total += last.1 / 4.0,
        // "One pound four."
        w if last == (false, 16.0) => total += number(w).filter(|n| *n < 16.0)?,
        _ => return None,
    }
    Some(if last.0 { Ask::Grams(total) } else { Ask::Ounces(total) })
}

/// The sides of a box and nothing else: "14 by 10 by 6 inches". Two of them are enough to know what somebody wants.
fn sides(w: &[&str]) -> Option<Ask> {
    let w = match w {
        ["a" | "an" | "the", r @ ..] => r,
        _ => w,
    };
    let w = match w {
        [r @ .., "one"] if r.iter().any(|x| BY.contains(x)) && r.last().is_some_and(|x| !BY.contains(x)) => r,
        [r @ .., last] if BOX.contains(last) || HOLDS[1..5].contains(last) => r,
        _ => w,
    };
    let mut cm = None;
    let mut chunks: Vec<Vec<&str>> = vec![vec![]];
    for x in w {
        if BY.contains(x) {
            chunks.push(vec![]);
        } else if let Some(u) = length(x) {
            if cm.is_some_and(|c| c != u) || chunks.last().is_some_and(Vec::is_empty) {
                return None;
            }
            cm = Some(u);
        } else {
            chunks.last_mut()?.push(x);
        }
    }
    if let [one] = &chunks[..] {
        // "14 10 6", when "by" got lost.
        if one.len() != 3 {
            return None;
        }
        chunks = one.iter().map(|x| vec![*x]).collect();
    }
    let all: Vec<f64> = chunks.iter().map(|c| number(c)).collect::<Option<_>>()?;
    match all[..] {
        [a, b, c] => Some(Ask::Size([a, b, c], cm)),
        [_, _] => Some(Ask::Sides),
        _ => None,
    }
}

fn front<'a>(w: &'a [&'a str], all: &[&str]) -> Vec<&'a [&'a str]> {
    let mut hits: Vec<&[&str]> = all.iter().filter(|a| a.split(' ').enumerate().all(|(n, x)| w.get(n) == Some(&x))).map(|a| &w[a.split(' ').count()..]).collect();
    // The longest first.
    hits.sort_by_key(|h| h.len());
    hits
}

/// Goes past "to" and the like. A "two" there is often only how "to" was written down.
fn after<T>(w: &[&str], read: impl Fn(&[&str]) -> Option<T>) -> Option<T> {
    let mut n = 0;
    loop {
        let r = &w[n..];
        if n > 0 && r.first().is_some_and(|x| matches!(*x, "to" | "too")) || r.first().is_none_or(|x| !LINK.contains(x) && !matches!(*x, "two" | "too" | "2")) {
            if let Some(t) = read(r) {
                return Some(t);
            }
        }
        match r {
            ["two" | "too" | "2", x, ..] => {
                // "Weight two 22 pounds" is 22, and "two and a half" is a number.
                let link = !w[..n].contains(&"to") && !matches!(*x, "and" | "point" | "hundred") && !BY.contains(x);
                return link.then(|| read(&r[1..])).flatten().or_else(|| read(r));
            }
            [x, ..] if LINK.contains(x) && n < 5 => {
                if matches!(*x, "a" | "the") {
                    if let Some(t) = read(r) {
                        return Some(t);
                    }
                }
                n += 1;
            }
            _ => return None,
        }
    }
}

/// The words in front of a number, for switching a phrase off whatever number stands in it.
fn frame(w: &[&str]) -> String {
    let mut out: Vec<&str> = vec![];
    for (n, x) in w.iter().enumerate() {
        let is = digits(&[x]).is_some() || x.parse::<f64>().is_ok() || unit(x).is_some() || length(x).is_some() || matches!(*x, "point" | "half" | "hundred" | "quarter" | "quarters") || BY.contains(x) || matches!(*x, "and" | "a") && out.last() == Some(&"#") || *x == "a" && w.get(n + 1).is_some_and(|x| unit(x).is_some());
        match (is, out.last()) {
            (true, Some(&"#")) => {}
            (true, _) => out.push("#"),
            _ => out.push(x),
        }
    }
    out.join(" ")
}

/// A weight that is set.
fn weight(w: &[&str], sure: u8) -> Option<Ask> {
    let verb = front(w, CHANGE);
    let r = verb.first().copied().unwrap_or(w);
    let r = front(r, &["the", "its", "this", "that", "my", "a"]).first().copied().unwrap_or(r);
    let r = front(r, &["box", "boxs", "package", "packages"]).into_iter().find(|r| r.first().is_some_and(|x| matches!(*x, "weight" | "weights"))).unwrap_or(r);
    if let Some((_, r)) = r.split_first().filter(|(x, _)| if verb.is_empty() { matches!(**x, "weight" | "weights") } else { WEIGHT.contains(x) }) {
        let r = front(r, &["of the box", "of this box", "of the package", "of this package", "of this one", "of this order", "of it", "for this box"]).first().copied().unwrap_or(r);
        // "From 2 to 22 pounds."
        let r = if r.first() == Some(&"from") { r.iter().rposition(|x| *x == "to").map_or(r, |n| &r[n..]) } else { r };
        if let Some(a) = after(r, heavy) {
            return Some(a);
        }
    }
    let quick = |r: &[&str]| heavy(r).or_else(|| after(r, heavy));
    if let Some(a) = front(w, MAKE).into_iter().find_map(quick) {
        return Some(a);
    }
    for r in front(w, WHO).into_iter().chain([w]) {
        if let Some((x, r)) = r.split_first() {
            // Without anybody in front it has to be written right.
            let alone = r.len() + 1 == w.len();
            if *x == "weighs" || !alone && WEIGHS.contains(x) {
                if let Some(a) = quick(r) {
                    return Some(a);
                }
            }
        }
    }
    match sure {
        0 => None,
        _ => heavy(w).filter(|_| sure > 1).or_else(|| front(w, &["its", "thats", "it was"]).into_iter().find_map(quick)),
    }
}

/// The size of the box.
fn size(w: &[&str], sure: u8) -> Option<Ask> {
    let whole = |r: &[&str]| sides(r).filter(|a| *a != Ask::Sides);
    let verb = front(w, CHANGE);
    let r = verb.first().copied().unwrap_or(w);
    let r = front(r, &["the", "its", "this", "that", "my"]).first().copied().unwrap_or(r);
    let sized = |r: &[&str]| -> Option<Ask> {
        let r = front(r, &["of the box", "of this box", "of the bucks"]).first().copied().unwrap_or(r);
        if verb.is_empty() { after(r, whole) } else { after(r, sides) }
    };
    match r {
        [b, "size" | "sizes" | "dimensions", r @ ..] if BOX.contains(b) => if let Some(a) = sized(r) { return Some(a) },
        ["size" | "sizes" | "dimensions", r @ ..] if !verb.is_empty() => if let Some(a) = sized(r) { return Some(a) },
        [b, r @ ..] if BOX.contains(b) => if let Some(a) = sized(r) { return Some(a) },
        _ => {}
    }
    if let Some(a) = front(w, MAKE).into_iter().chain(front(w, TAKE)).find_map(whole) {
        return Some(a);
    }
    match sure {
        0 => None,
        _ => whole(w).filter(|_| sure > 1).or_else(|| front(w, &["its", "its a", "thats", "it was"]).into_iter().find_map(whole)),
    }
}

/// The name of a box, whichever way its numbers were written.
fn called(name: &str) -> String {
    tidy(name).split(' ').map(|w| digits(&[w]).or_else(|| whole(&[w])).unwrap_or_else(|| match w { w if BOX.contains(&w) => "box".into(), w if BY.contains(&w) => "by".into(), w => w.into() })).collect::<Vec<_>>().join(" ")
}

/// A saved box by its name. `any` takes whatever stands there, to know a phrase that was switched off.
fn named(w: &[&str], any: bool) -> Option<(Ask, String)> {
    let change: Vec<&[&str]> = front(w, CHANGE).into_iter().flat_map(|r| front(r, &["the box to", "the box to the", "the box to a", "box to", "box to the", "this box to the", "the bucks to", "the bucks to the", "the box size to"])).collect();
    let boxy = change.len();
    for (n, r) in change.into_iter().chain(front(w, TAKE)).enumerate() {
        if r.is_empty() || r.len() > 6 {
            continue;
        }
        let put = w.len() - r.len();
        let said = called(&r.join(" "));
        let short = r.split_last().filter(|(l, r)| !r.is_empty() && (HOLDS.contains(l) || BOX.contains(l))).map(|(_, r)| called(&r.join(" ")));
        let loose = w[..put].iter().any(|x| matches!(*x, "put" | "pack" | "make" | "goes" | "go")) && w[0] != "go";
        let key = |tail: &str| format!("{} @{tail}", w[..put].join(" "));
        if any && (short.is_some() || n < boxy) {
            return Some((Ask::Carton(String::new()), key(if short.is_some() { " box" } else { "" })));
        }
        for name in saved_boxes() {
            let is = called(&name);
            let bare = is.rsplit_once(' ').filter(|x| HOLDS.contains(&x.1)).map_or(is.as_str(), |x| x.0);
            let hit = said == is || short.as_deref() == Some(bare) || short.as_deref() == Some(is.as_str()) || said == bare && !loose;
            if hit && !is.is_empty() {
                return Some((Ask::Carton(name), key(if short.is_some() { " box" } else { "" })));
            }
        }
        if let Some(s) = short.filter(|s| SIZES.contains(&s.as_str()) && (n < boxy || said.ends_with(" box"))) {
            return Some((Ask::Carton(s), key(" box")));
        }
    }
    None
}

/// The usual ways in which the listener gets the words of a question wrong.
fn alias(w: &[&str]) -> String {
    let mut out: Vec<&str> = vec![];
    for (n, x) in w.iter().enumerate() {
        let end = n + 1 == w.len();
        let y = match *x {
            "bucks" | "books" | "fox" | "boxed" => "box",
            "raid" | "rates" | "raids" | "rait" => "rate",
            "skew" | "skews" | "skus" | "sk" => "sku",
            "k" if out.ends_with(&["s"]) && w.get(n + 1) == Some(&"u") => {
                out.pop();
                "sku"
            }
            "u" if out.last() == Some(&"sku") => continue,
            "dew" | "do" if end && n > 0 => "due",
            "way" | "wait" | "weight" | "weighs" | "waits" | "whey" if end && matches!(out.last(), Some(&("it" | "this" | "one" | "box" | "they" | "its"))) => "weigh",
            "wait" | "way" if end && out.last() == Some(&"the") && n == 2 => "weight",
            "stalk" => "stock",
            "partner" if w.get(n + 1) == Some(&"number") => "part",
            "vigor" if w.get(n + 1).is_some_and(|x| BOX.contains(x)) => "bigger",
            "the" if n == 1 && w[0] == "what" => {
                out[0] = "whats";
                "the"
            }
            x => x,
        };
        // "What did they pay for for shipping?"
        if out.last() != Some(&y) {
            out.push(y);
        }
    }
    out.join(" ").replace("small or box", "smaller box").replace("big or box", "bigger box").replace("large or box", "larger box")
}

/// What the words mean when they are all there is, and what the phrase is called, for switching it off.
fn form(w: &[&str], sure: u8, any: bool) -> Option<(Ask, String)> {
    let is = alias(w);
    if let Some(f) = FIXED.iter().find(|f| f.1.contains(&is.as_str())) {
        return Some((f.0.clone(), is));
    }
    let one = |w: &[&str], sure: u8| weight(w, sure).or_else(|| size(w, sure)).map(|a| { let what = if matches!(a, Ask::Ounces(_) | Ask::Grams(_)) { "weight" } else { "box" }; (a, format!("{} {what}", frame(w))) });
    if let Some(f) = one(w, sure) {
        return Some(f);
    }
    // "It's 1 pound, not 2 pounds" and "it's not 2 pounds, it's 1 pound".
    if let Some(n) = w.iter().rposition(|x| *x == "not") {
        let value = |r: &[&str]| { let r = r.strip_prefix(&["its"]).unwrap_or(r); heavy(r).is_some() || sides(r).is_some() || number(r).is_some() };
        if n > 0 && value(&w[n + 1..]) {
            if let Some(f) = one(&w[..n], 2) {
                return Some(f);
            }
        }
        if matches!(w[..n], ["its"] | ["thats"] | []) {
            if let Some(f) = (n + 2..w.len()).filter(|k| value(&w[n + 1..*k])).find_map(|k| { let r = &w[k..]; one(r.strip_prefix(&["but"]).unwrap_or(r), 2) }) {
                return Some(f);
            }
        }
    }
    named(w, any)
}

fn search(text: &str, any: bool) -> Option<(Ask, String)> {
    let s = tidy(text);
    let mut w: Vec<&str> = s.split(' ').filter(|w| !w.is_empty()).collect();
    if w.len() > 24 {
        return None;
    }
    let mut sure = 0;
    while !w.is_empty() {
        if let Some(f) = form(&w, sure, any) {
            return Some(f);
        }
        let lead = [(SURE, 2), (NO, 1), (LEADS, 0), (BEFORE, 0)].iter().find_map(|(l, n)| Some((front(&w, l).first()?.len(), *n)));
        if let Some((left, n)) = lead {
            sure = sure.max(n);
            w.drain(..w.len() - left);
            continue;
        }
        let tail = TAILS.iter().chain(AFTER).map(|t| t.split(' ').collect::<Vec<_>>()).filter(|t| w.ends_with(t)).map(|t| t.len()).max()?;
        w.truncate(w.len() - tail);
    }
    None
}

pub fn read(text: &str) -> Option<Found> {
    search(text, false).map(|(a, key)| if off_key(&key) { Found::Off } else { Found::Is(a) })
}

/// What a phrase from the list of switched off ones is called here.
pub fn key(phrase: &str) -> Option<String> {
    search(phrase, true).map(|f| f.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::{know_boxes, silence, understand, Heard};

    fn boxes() {
        know_boxes(["Small box", "Medium box", "Flat", "Bubble mailer", "Box 4", "10x8 mailer"].map(String::from).to_vec());
    }
    /// In short words, which scripts/phrases.json has too.
    fn means(t: &str) -> String {
        match understand(t, &["mug".into(), "pump".into()]) {
            Heard::Do(c) => format!("do {c:?}"),
            Heard::Free(_) | Heard::Nothing => String::new(),
            Heard::Ask(a) => match a {
                Ask::Ounces(n) => format!("weight {}", (n * 100.0).round() / 100.0),
                Ask::Grams(n) => format!("grams {}", n.round()),
                Ask::Size([a, b, c], cm) => format!("size {a} {b} {c}{}", if cm == Some(true) { " cm" } else { "" }),
                Ask::Carton(n) => format!("box {n}"),
                a => format!("{a:?}"),
            },
        }
    }

    #[test]
    fn understands_all_of_these() {
        boxes();
        let all: Vec<(String, String)> = serde_json::from_str(include_str!("../../scripts/phrases.json")).unwrap();
        let bad: Vec<String> = all.iter().filter(|(s, m)| means(s) != *m).map(|(s, m)| format!("{s}: {} and not {m}", means(s))).collect();
        assert!(bad.is_empty(), "{} of {}\n{}", bad.len(), all.len(), bad.join("\n"));
        assert!(all.iter().filter(|a| a.1.is_empty()).count() >= 30 && all.iter().filter(|a| !a.1.is_empty()).count() >= 80);
    }

    #[test]
    fn the_fixed_ones_are_written_right() {
        let mut seen = std::collections::HashSet::new();
        for (a, all) in FIXED {
            for p in *all {
                let t = tidy(p);
                assert_eq!(alias(&t.split(' ').collect::<Vec<_>>()), *p);
                assert!(seen.insert(*p), "{p} is there twice");
                assert_eq!(read(p), Some(Found::Is(a.clone())), "{p}");
                assert_eq!(crate::words::command(p), None, "{p} is a command too");
            }
        }
    }

    /// Everything that is listed here has to be in the guide too, because that is where it can be switched off.
    #[test]
    fn the_guide_has_the_fixed_ones() {
        let js: String = include_str!("../../ui/guide.js").split('"').map(tidy).map(|s| format!("|{}|", alias(&s.split(' ').collect::<Vec<_>>()))).collect();
        let lacks: Vec<&str> = FIXED.iter().flat_map(|f| f.1).filter(|p| !js.contains(&format!("|{p}|"))).copied().collect();
        assert!(lacks.is_empty(), "{lacks:?}");
    }

    #[test]
    fn a_phrase_can_be_switched_off() {
        boxes();
        silence(r#"["Change the weight to 2 pounds","Use a bigger box","Use the medium box","What's the rate?"]"#);
        for s in ["Change the weight to 22 pounds", "No, change the weight to three pounds and four ounces", "Use a bigger box, please", "Use the small box", "What is the rate for this?"] {
            assert_eq!(means(s), "", "{s}");
        }
        for (s, m) in [("Make it 22 pounds", "weight 352"), ("Bigger box", "Bigger"), ("Switch to the medium box", "box Medium box"), ("How much is shipping?", "Price")] {
            assert_eq!(means(s), m, "{s}");
        }
        silence("");
        assert_eq!(means("Use a bigger box"), "Bigger");
    }

    #[test]
    fn numbers_in_any_shape() {
        let n = |s: &str| number(&s.split(' ').collect::<Vec<_>>());
        for (s, v) in [("22", 22.0), ("twenty two", 22.0), ("one hundred and twenty", 120.0), ("a hundred", 100.0), ("two point five", 2.5), ("point five", 0.5), ("one and a half", 1.5), ("half a", 0.5), ("three quarters of a", 0.75), ("two and a quarter", 2.25), ("to", 2.0), ("for", 4.0)] {
            assert_eq!(n(s), Some(v), "{s}");
        }
        for s in ["", "to 22", "some", "and", "a few", "hundred"] {
            assert_eq!(n(s), None, "{s}");
        }
        assert_eq!(tidy("It's 22lbs, 14x10x6 or 1 1/2 and .5; WPW103x1 is 2\" off"), "its 22 lbs 14 x 10 x 6 or 1.5 and 0.5 wpw103x1 is 2 inches off");
    }
}
