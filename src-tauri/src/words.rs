//! What a spoken sentence means, decided by plain rules and with no AI.
//!
//! A command only counts when it is everything that was said. "Skip" skips, and "did you skip lunch"
//! does nothing. Anything that spends money has its own words, which only count right after a price was read out.

use crate::carriers::Carrier;
use serde::{Deserialize, Serialize};
use std::sync::RwLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Cmd {
    Print,
    Buy,
    Cancel,
    Next,
    Skip,
    Pause,
    Continue,
    Back,
    Repeat,
    /// Orders that came in while packing: put them on the list, or leave them for another time.
    Add,
    Later,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    HowMany,
    Where,
    WhatsIn,
    Who,
    Price,
    /// An order, by the end of its number.
    Order(String),
    Find(String),
    /// A part, by its number or the end of it, in small letters with nothing in between.
    Part(String),
    Ounces(f64),
    Cheapest,
    Fastest,
    /// What one carrier would ask, and using it for this group. Neither buys anything.
    Costs(Carrier),
    Use(Carrier),
    Hold,
    Help,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    Do(Cmd),
    Ask(Ask),
    /// About the work, but not in words that the rules know. The helper may be able to.
    Free(String),
    /// Someone talking, and not to the app.
    Nothing,
}

const COMMANDS: &[(Cmd, &[&str])] = &[
    (Cmd::Print, &["print labels", "print label", "print the labels", "print the label", "print these labels", "print this label", "print my labels", "print all labels", "print it", "print them", "print that", "print this", "print this one", "print out the labels", "print out the label", "print the shipping labels", "print the shipping label", "print shipping labels", "print shipping label", "print my label", "print all the labels", "print all of them", "print them all", "print them out", "print it out", "print those", "print these", "print those labels", "print that label"]),
    (Cmd::Buy, &["pay for the labels", "pay for the label", "pay for them", "pay for it", "yes pay for the labels", "yes pay for the label", "yes pay for them", "yes pay for it", "buy them", "buy it", "yes buy them", "yes buy it", "buy the labels", "buy the label", "buy labels", "yes buy the labels", "yes buy the label", "pay the labels", "pay the label", // The same sounds, written down differently. They only count right after a price was read out.
        "yes by them", "yes by it", "by them", "by it", "by the labels", "by the label", "bye the labels", "bye the label", "by labels", "yes by the labels", "yes by the label", "paid for the labels", "paid for the label", "paid for them"]),
    (Cmd::Cancel, &["cancel", "cancel that", "cancel it", "cancels", "canceled", "cancelled", "never mind", "nevermind", "dont buy them", "do not buy them", "no", "dont buy it", "do not buy it", "dont pay", "dont do it", "dont", "forget it", "forget about it", "scratch that", "no cancel", "no dont"]),
    (Cmd::Next, &["next", "next one", "next order", "next group", "next box", "packed", "all packed", "its packed", "pact", "all pact", "all pack", "done", "all done", "thats done", "ready for the next one", "next up", "go next", "go to next", "go to the next one", "go to the next", "on to the next one", "on to the next", "move on", "moving on", "move on to the next one", "move to the next one", "finished", "im finished", "im done", "this ones done", "this one is done", "that ones done", "this one is packed", "that one is packed", "thats packed", "packed it", "i packed it", "packed that one", "boxed up", "all boxed up", "its boxed up", "taped up", "ready for the next"]),
    (Cmd::Skip, &["skip", "skip it", "skip this", "skip this one", "skip that", "skip that one", "skip this order", "skip this group", "pass", "pass on this one", "skip ahead", "skip to the next one", "skip over it", "skip over this one", "leave this one", "leave this one for later", "save it for later", "save this one for later", "do it later", "do this one later", "ill do it later", "ill do this one later", "come back to it later", "come back to this one later", "come back to this one", "set it aside", "set this one aside", "put it aside"]),
    (Cmd::Pause, &["pause", "paws", "boss", "pause it", "pause packing", "pause that", "pause for a second", "pause for a minute", "hold on", "hold on a second", "hold on a minute", "hold up", "hang on", "hang on a second", "hang on a minute", "wait", "wait up", "wait a second", "wait a minute", "wait a moment", "one second", "one minute", "one moment", "just a second", "just a minute", "just a moment", "give me a second", "give me a minute", "give me a moment", "stop", "stop for now", "stop for a second", "stop for a minute", "stop packing", "take a break", "i need a break", "time for a break", "break time", "lunch break", "be right back", "ill be right back", "i have to go", "pause this", "pause here", "pause the packing", "pause for a moment", "pause a second", "pause a minute", "put it on pause", "take a pause", "freeze", "hold", "hold it", "hold it right there", "hold that thought", "hold on one second", "hold on one minute", "hold on a moment", "hang on one second", "hang on a moment", "hang tight", "sit tight", "stand by", "time out", "one sec", "just a sec", "give me a sec", "wait a sec", "hold on a sec", "hang on a sec", "just one second", "just one minute", "wait for me", "wait there", "wait one second", "wait one minute", "i need a minute", "i need a second", "i need a moment", "stop it", "stop there", "stop here", "stop right there", "stop talking", "be quiet", "quiet", "hush", "im on the phone", "phone call", "im taking a break", "taking a break", "let me take a break", "coffee break", "water break", "bathroom break", "lunch time"]),
    // The last ones are how the listener sometimes writes "unpause" down.
    (Cmd::Continue, &["keep going", "keep packing", "continue", "continue packing", "carry on", "go on", "go ahead", "resume", "resume packing", "unpause", "unpause it", "start again", "start packing", "start packing again", "start back up", "lets go", "lets get going", "lets pack", "im back", "im here", "im ready", "im good", "ready to go", "ready to pack", "back to work", "back to packing", "where were we", "where was i", "pick it back up", "un pause", "un pause it", "unpaused", "un paused", "on pause", "unpausing", "started again", "and break", "and the break", "pick up where we leapt off", "unpause that", "unpause this", "unpause packing", "unpause the packing", "end pause", "end the pause", "end break", "end the break", "stop pausing", "undo pause", "take it off pause", "keep moving", "keep it moving", "keep it going", "continue on", "continue it", "proceed", "resume it", "resume the packing", "go", "go again", "go on then", "start", "start up", "start it back up", "start up again", "start it again", "begin", "begin again", "play", "press play", "hit play", "pick up where we left off", "where did we leave off", "where did i leave off", "lets continue", "lets keep going", "lets do this", "lets do it", "lets roll", "lets get back to it", "back to it", "i am back", "i am here", "i am ready", "were back", "were good", "were ready", "ready", "ready again", "all set", "good to go", "im all set", "im good to go", "wake up", "break is over", "the break is over", "breaks over"]),
    (Cmd::Back, &["back", "go back", "back up", "go back one", "previous", "previous one", "last one again", "back one", "one back", "go back to the last one", "go to the last one", "go to the previous one", "last one", "the last one", "the one before", "the previous one", "go backwards", "take me back", "previous order", "previous group", "undo", "undo that"]),
    (Cmd::Repeat, &["repeat", "repeat that", "say that again", "say it again", "say again", "again", "one more time", "what was that", "what did you say", "i miss that", "read it again", "pardon", "repeat it", "repeat this", "repeat that one", "come again", "read that again", "read it one more time", "read it out again", "tell me again", "what was it", "what did you just say", "say what", "i didnt hear that", "i didnt hear you", "i didnt catch that", "didnt catch that", "i missed that", "say that one more time", "say it one more time", "sorry what was that"]),
    // These two only do something while the app offers new orders.
    (Cmd::Add, &["add them", "add it", "add them too", "add them all", "add those", "add the new orders", "add the new order", "add them to this group", "add them to the list", "add these", "at it", "at them", "at all of them", "at all of those", "add all of them", "add all of those", "put them on the list", "put them in", "include them"]),
    (Cmd::Later, &["not now", "leave them for later", "leave it for later", "maybe later", "later", "not yet", "save them for later"]),
];

/// Said around a command without changing it.
const BEFORE: &[&str] = &["okay", "ok", "alright", "please", "um", "uh", "hey", "and", "now", "so", "yeah", "yep", "yes", "well", "computer", "lets", "just", "you can", "can you"];
const AFTER: &[&str] = &["please", "now", "thanks", "thank you", "okay", "then"];

pub fn plain(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        match c {
            c if c.is_alphanumeric() => out.push(c),
            '\'' | '\u{2019}' => {}
            // The dot in 1.5 stays, and the one at the end of a sentence goes.
            '.' if out.ends_with(|c: char| c.is_ascii_digit()) => out.push('.'),
            _ => out.push(' '),
        }
    }
    let words: Vec<&str> = out.split_whitespace().map(|w| w.trim_end_matches('.')).filter(|w| !w.is_empty()).collect();
    words.join(" ")
}

/// The listener sometimes writes a phrase several times over when it was said once.
fn once(s: &str) -> &str {
    let w: Vec<(usize, &str)> = s.split(' ').scan(0, |at, w| { let a = *at; *at += w.len() + 1; Some((a, w)) }).collect();
    for n in 1..=w.len() / 2 {
        if w.len() % n == 0 && w.iter().enumerate().all(|(k, x)| x.1 == w[k % n].1) {
            return s[..w[n].0].trim_end();
        }
    }
    s
}

/// Words that somebody picked for themselves. They mean the same as something that is known already.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Own {
    pub say: String,
    /// The first line of its row in ui/guide.js, like "Keep going".
    #[serde(rename = "as")]
    pub means: String,
}

static OWN: RwLock<Vec<Own>> = RwLock::new(vec![]);

fn own() -> std::sync::RwLockReadGuard<'static, Vec<Own>> {
    OWN.read().unwrap_or_else(|e| e.into_inner())
}

/// What somebody's own words stand for.
fn stands_for(s: &str) -> Option<String> {
    own().iter().find(|o| plain(&o.say) == s).map(|o| o.means.clone())
}

/// Takes the list from the settings. Lines that wouldn't be let in today are left out.
pub fn learn(all: &str) {
    let mut good: Vec<Own> = vec![];
    for o in serde_json::from_str::<Vec<Own>>(all).unwrap_or_default() {
        if let Ok(o) = fits(&o.say, &o.means, &good) {
            good.push(o);
        }
    }
    *OWN.write().unwrap_or_else(|e| e.into_inner()) = good;
}

/// The words for the listener to expect. It only knows plain letters.
pub fn own_hot() -> Vec<String> {
    own().iter().filter(|o| o.say.chars().all(|c| c.is_ascii_alphabetic() || c == ' ' || c == '\'')).map(|o| { let mut c = o.say.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()) }).collect()
}

/// Whether these words can stand for that. `had` are the ones that are there already.
pub fn fits(typed: &str, means: &str, had: &[Own]) -> Result<Own, String> {
    let say = plain(typed);
    let n = say.split(' ').count();
    if say.chars().filter(|c| c.is_alphabetic()).count() < 2 {
        return Err("Type the words you want to say.".into());
    }
    if n > 8 || say.len() > 60 {
        return Err("Keep it to eight words, so that it is heard right.".into());
    }
    let is = known(&plain(means));
    match is {
        Heard::Nothing | Heard::Free(_) => return Err("Pick what it should do.".into()),
        Heard::Do(Cmd::Buy) => return Err("Paying keeps its own words, so that nothing is bought by accident.".into()),
        Heard::Do(Cmd::Print) if n < 2 => return Err("Use at least two words for printing, so that talk doesn't set it off.".into()),
        _ => {}
    }
    let now = known(&say);
    if now == is {
        return Err(format!("“{say}” does that already."));
    }
    if matches!(now, Heard::Do(_)) || matches!(&now, Heard::Ask(a) if !matches!(a, Ask::Find(_))) {
        return Err(format!("“{say}” already means something else."));
    }
    if had.iter().any(|o| plain(&o.say) == say) {
        return Err(format!("“{say}” is on your list already."));
    }
    // It stands on the list the way it was typed.
    let shown = typed.trim().trim_end_matches(['.', '!', '?', ',']).replace('\u{2019}', "'");
    Ok(Own { say: shown.split_whitespace().collect::<Vec<_>>().join(" "), means: means.trim().into() })
}

/// The words around a command are taken off one by one, until what is left is known.
fn bare<T>(said: &str, find: impl Fn(&str) -> Option<T>) -> Option<T> {
    let mut s = once(said);
    loop {
        if let Some(c) = find(s) {
            return Some(c);
        }
        let cut = BEFORE.iter().find_map(|b| s.strip_prefix(b)?.strip_prefix(' ')).or_else(|| AFTER.iter().find_map(|a| s.strip_suffix(a)?.strip_suffix(' ')));
        s = cut?;
    }
}

fn built_in(said: &str) -> Option<Cmd> {
    bare(said, |s| COMMANDS.iter().find(|c| c.1.contains(&s)).map(|c| c.0))
}

pub fn command(said: &str) -> Option<Cmd> {
    built_in(said).or_else(|| built_in(&plain(&bare(said, stands_for)?)))
}

/// "twelve", "one zero four two", "ten forty two" and "1042".
pub fn digits(words: &[&str]) -> Option<String> {
    const ONES: [&str; 20] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"];
    const TENS: [&str; 8] = ["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    let mut out = String::new();
    let mut n = 0;
    while n < words.len() {
        let w = words[n];
        if w.bytes().all(|b| b.is_ascii_digit()) {
            out += w;
        } else if let Some(t) = TENS.iter().position(|t| *t == w) {
            let one = words.get(n + 1).and_then(|w| ONES[1..10].iter().position(|o| o == w).map(|o| o + 1));
            out += &((t + 2) * 10 + one.unwrap_or(0)).to_string();
            n += usize::from(one.is_some());
        } else if let Some(o) = ONES.iter().position(|o| *o == w).or((w == "oh" || w == "o").then_some(0)) {
            out += &o.to_string();
        } else {
            return None;
        }
        n += 1;
    }
    (!out.is_empty()).then_some(out)
}

/// A part number as it was heard: "W P W one zero three" and "dc47 00019a".
fn code(words: &[&str]) -> Option<String> {
    let mut out = String::new();
    let mut n = 0;
    while n < words.len() {
        let run = words[n..].iter().take_while(|w| digits(&[w]).is_some()).count();
        if run > 0 {
            out += &digits(&words[n..n + run])?;
        } else {
            out += words[n];
        }
        n += run.max(1);
    }
    (out.len() >= 3 && out.bytes().any(|b| b.is_ascii_digit())).then_some(out)
}

fn amount(words: &[&str]) -> Option<f64> {
    match words {
        ["a" | "an" | "one"] => Some(1.0),
        ["half", "a"] | ["half"] => Some(0.5),
        [a @ .., "and", "a", "half"] => Some(amount(a)? + 0.5),
        [one] if one.contains('.') => one.parse().ok(),
        w => match w.iter().position(|x| *x == "point") {
            Some(p) => format!("{}.{}", digits(&w[..p])?, digits(&w[p + 1..])?).parse().ok(),
            None => digits(w)?.parse().ok(),
        },
    }
}

fn ounces(s: &str) -> Option<f64> {
    let w: Vec<&str> = s.split(' ').collect();
    let start = w.iter().position(|w| matches!(*w, "weighs" | "weight" | "weigh"))? + 1;
    let mut rest = &w[start..];
    while let ["is" | "to" | "at" | "about" | "of" | "its" | "it", r @ ..] = rest {
        rest = r;
    }
    let (mut total, mut part, mut unit) = (0.0, vec![], 0.0);
    for w in rest {
        let by = match *w {
            "pound" | "pounds" | "lb" | "lbs" => 16.0,
            "ounce" | "ounces" | "oz" => 1.0,
            "and" if part.is_empty() => continue,
            _ => {
                part.push(*w);
                continue;
            }
        };
        total += amount(&part)? * by;
        unit = by;
        part.clear();
    }
    if part == ["a", "half"] {
        total += unit / 2.0;
        part.clear();
    }
    (total > 0.0 && part.is_empty()).then_some(total)
}

const CARRIERS: &[(Carrier, &[&str])] = &[
    (Carrier::Usps, &["usps", "u s p s", "the usps", "the post office", "post office", "the postal service"]),
    (Carrier::Ups, &["ups", "u p s"]),
    (Carrier::Fedex, &["fedex", "fed ex", "federal express"]),
    (Carrier::Dhl, &["dhl", "d h l"]),
];
const COSTS: &[(&str, &str)] = &[("what does", "cost"), ("what would", "cost"), ("how much does", "cost"), ("how much would", "cost"), ("how much would", "be"), ("how much is", ""), ("whats the price with", ""), ("how much is it with", ""), ("what does it cost with", ""), ("how much does it cost with", ""), ("what about", "")];
const USE: &[(&str, &str)] = &[("use", ""), ("use", "instead"), ("switch to", ""), ("change to", ""), ("go with", ""), ("ship it with", ""), ("ship them with", ""), ("ship with", ""), ("send it with", ""), ("send them with", "")];

/// Only when a carrier's name is all that is left of the sentence.
fn carrier(s: &str) -> Option<Ask> {
    let in_ = |ways: &[(&str, &str)]| {
        ways.iter().find_map(|(a, b)| {
            let mid = s.strip_prefix(a)?.strip_prefix(' ')?;
            let mid = if b.is_empty() { mid } else { mid.strip_suffix(b)?.strip_suffix(' ')? };
            CARRIERS.iter().find(|c| c.1.contains(&mid)).map(|c| c.0)
        })
    };
    in_(COSTS).map(Ask::Costs).or_else(|| in_(USE).map(Ask::Use))
}

fn ask(s: &str) -> Option<Ask> {
    let has = |all: &[&str]| all.iter().any(|a| s == *a || s.starts_with(&format!("{a} ")));
    if let Some(oz) = ounces(s) {
        return Some(Ask::Ounces(oz));
    }
    if let Some(a) = carrier(s) {
        return Some(a);
    }
    if has(&["how many to go", "how far along am i", "how far am i", "how many are left", "how many left", "how many more", "how many orders", "how many groups", "how much is left", "whats left", "what is left"]) {
        return Some(Ask::HowMany);
    }
    // Before "where is it", because "where is it going" starts the same.
    if has(&["who is it for", "whos it for", "who is this for", "whos this for", "where is it going", "wheres it going", "where is this going", "who bought"]) {
        return Some(Ask::Who);
    }
    if has(&["where is it", "where are they", "wheres it", "where is that", "where are those", "where do i find", "wheres that", "what shelf", "which shelf"]) {
        return Some(Ask::Where);
    }
    if has(&["whats in it", "what is in it", "whats in this", "what goes in", "whats in the box", "what do i pack", "what am i packing", "read me the whole order", "read the order"]) {
        return Some(Ask::WhatsIn);
    }
    if has(&["how much is postage", "how much is shipping", "how much is the label", "how much are the labels", "whats the price", "what does it cost", "how much does it cost", "how much is it"]) {
        return Some(Ask::Price);
    }
    if has(&["use the cheapest", "cheapest", "the cheapest", "use cheapest", "cheapest one", "cheapest shipping", "ship it cheap"]) {
        return Some(Ask::Cheapest);
    }
    if has(&["use the fastest", "fastest", "the fastest", "use fastest", "fastest one", "fastest shipping", "ship it fast"]) {
        return Some(Ask::Fastest);
    }
    if has(&["hold this order", "hold this one", "put it on hold", "put this on hold", "put this one on hold"]) {
        return Some(Ask::Hold);
    }
    if has(&["what can i say", "help", "what are the commands", "what are the words"]) {
        return Some(Ask::Help);
    }
    for go in ["go to order", "open order", "jump to order", "show order", "find order", "go to order number", "order number", "go to number"] {
        if let Some(rest) = s.strip_prefix(go) {
            let w: Vec<&str> = rest.split(' ').filter(|w| !w.is_empty() && *w != "number").collect();
            // A letter in front, as in "S 1042", isn't needed to find it.
            if let Some(d) = digits(&w).or_else(|| digits(w.get(1..)?)) {
                return Some(Ask::Order(d));
            }
        }
    }
    for go in ["where is", "wheres", "find", "go to", "jump to"] {
        if let Some(rest) = s.strip_prefix(go).and_then(|r| r.strip_prefix(" part ")) {
            if let Some(c) = code(&rest.split(' ').filter(|w| *w != "number").collect::<Vec<_>>()) {
                return Some(Ask::Part(c));
            }
        }
    }
    for go in ["go to the", "go to", "jump to the", "jump to", "find the", "find", "do the", "where are the", "where is the", "wheres the"] {
        if let Some(rest) = s.strip_prefix(go).and_then(|r| r.strip_prefix(' ')) {
            let what = rest.trim_end_matches(" order").trim_end_matches(" orders").trim_end_matches(" one").trim();
            if what.len() > 2 {
                return Some(Ask::Find(what.into()));
            }
        }
    }
    None
}

/// Words that show that a sentence is about the work on the table.
const WORK: &[&str] = &["order", "orders", "label", "labels", "box", "boxes", "pack", "packing", "package", "packages", "ship", "shipping", "postage", "weight", "weigh", "weighs", "ounces", "pounds", "group", "groups", "printer", "tracking", "usps", "ups", "fedex", "customer", "buyer", "envelope", "mailer"];

/// What a sentence means without anybody's own words.
fn known(s: &str) -> Heard {
    built_in(s).map(Heard::Do).or_else(|| ask(s).map(Heard::Ask)).unwrap_or(Heard::Nothing)
}

/// `named` holds words from the names of the things being packed.
pub fn understand(text: &str, named: &[String]) -> Heard {
    let s = plain(text);
    if s.is_empty() {
        return Heard::Nothing;
    }
    if let Some(c) = built_in(&s) {
        return Heard::Do(c);
    }
    if let Some(m) = bare(&s, stands_for) {
        return known(&plain(&m));
    }
    // "Unpause" has only one meaning, so it may have a few words around it.
    let few: Vec<&str> = s.split(' ').collect();
    if few.len() <= 5 && (few.iter().any(|w| w.starts_with("unpaus")) || few.windows(2).any(|w| w[0] == "un" && w[1].starts_with("paus"))) && !few.iter().any(|w| matches!(*w, "dont" | "not" | "never" | "didnt" | "why" | "who")) {
        return Heard::Do(Cmd::Continue);
    }
    let called = s.strip_prefix("hey computer ").or_else(|| s.strip_prefix("okay computer ")).or_else(|| s.strip_prefix("computer "));
    let t = called.unwrap_or(&s);
    let t = t.strip_prefix("okay ").or_else(|| t.strip_prefix("please ")).unwrap_or(t);
    if let Some(a) = ask(t) {
        return Heard::Ask(a);
    }
    let words: Vec<&str> = t.split(' ').collect();
    let about = called.is_some() || words.iter().any(|w| WORK.contains(w) || named.iter().any(|n| n == w));
    if words.len() >= 3 && about { Heard::Free(t.into()) } else { Heard::Nothing }
}

/// While it waits, a "pause" with a short sound in front was "unpause". The listener often writes that down as "and
/// pause" or "I'm pause".
pub fn wakes(text: &str, keys: &[String]) -> bool {
    let s = plain(text);
    let w: Vec<&str> = s.split(' ').collect();
    let quick = keys.iter().any(|k| k == "unpause");
    let at = w.iter().position(|x| matches!(*x, "pause" | "paused" | "pauses" | "pausing" | "paws" | "pose" | "pas" | "pass"));
    let front = |n: usize| w[..n].iter().all(|x| BEFORE.contains(x) || matches!(*x, "un" | "an" | "on" | "in" | "end" | "the" | "under" | "undo" | "im" | "i" | "am" | "a" | "are" | "hun" | "one" | "onto" | "own" | "our" | "ann" | "add" | "at" | "hum"));
    let real = |n: usize| w[..n].iter().any(|x| !matches!(*x, "okay" | "ok" | "alright" | "please" | "hey" | "now" | "so" | "yeah" | "yep" | "yes" | "well" | "computer" | "just" | "you" | "can" | "the" | "lets"));
    w.len() <= 6 && at.is_some_and(|n| front(n) && (real(n) || quick)) || quick && w.len() <= 3
}

/// Puts both listeners together. One short word alone is hard to write down right, and the small listener is
/// better at those, so it may fill in for commands that do no harm. It never prints and never pays.
pub fn decide(text: &str, keys: &[String], secs: f32, named: &[String]) -> Heard {
    let h = understand(text, named);
    if h != Heard::Nothing || secs > 1.4 || plain(text).split(' ').count() > 3 {
        return h;
    }
    let mut all: Vec<Cmd> = keys.iter().filter_map(|k| command(k)).collect();
    all.dedup();
    match all[..] {
        [c] if !matches!(c, Cmd::Print | Cmd::Buy) => Heard::Do(c),
        _ => h,
    }
}

/// Takes the app's own voice out of what the microphone heard, in case it came back from the speakers.
pub fn without_echo(heard: &str, spoken: &str) -> String {
    let (h, s) = (plain(heard), plain(spoken));
    let own: Vec<&str> = s.split(' ').collect();
    let w: Vec<&str> = h.split(' ').collect();
    // From each end, runs of two or more words that were just said are dropped.
    let run = |from: usize| (from..w.len()).take_while(|k| own.windows(k - from + 1).any(|x| x == &w[from..=*k])).count();
    let mut keep = vec![];
    let mut n = 0;
    while n < w.len() {
        let r = run(n);
        if r >= 2 || (r == 1 && (w.len() == 1 || command(w[n]).is_none())) {
            n += r;
        } else {
            keep.push(w[n]);
            n += 1;
        }
    }
    keep.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(s: &str) -> Heard {
        understand(s, &["mug".into(), "mugs".into()])
    }

    #[test]
    fn commands_count_only_on_their_own() {
        for (s, c) in [("Skip.", Cmd::Skip), ("Okay, skip this one please.", Cmd::Skip), ("Pause!", Cmd::Pause), ("Print labels, print labels.", Cmd::Print), ("Go back", Cmd::Back), ("Yes, buy them.", Cmd::Buy), ("Paid for the labels.", Cmd::Buy), ("Yes, paid for them", Cmd::Buy), ("Pay the labels", Cmd::Buy), ("All packed.", Cmd::Next), ("Keep going", Cmd::Continue), ("Okay, hold on a second.", Cmd::Pause), ("Stop!", Cmd::Pause), ("Give me a minute please", Cmd::Pause), ("I'll be right back.", Cmd::Pause), ("Un-pause.", Cmd::Continue), ("Okay, I'm back now.", Cmd::Continue), ("Alright, let's go", Cmd::Continue), ("Back to work.", Cmd::Continue), ("Say that again?", Cmd::Repeat), ("Yes, add them.", Cmd::Add), ("Okay add the new orders please", Cmd::Add), ("Not now.", Cmd::Later)] {
            assert_eq!(u(s), Heard::Do(c), "{s}");
        }
        for s in ["Did you skip lunch today?", "My back hurts.", "He said to pause the movie and continue later.", "I sprinted labelled boxes", "Yeah I know, it's done already, I told him yesterday.", "the next one is on me", "I'll be back", "Print", "Buy", "I would buy it if I had the money", "I paid for the labels yesterday", "She paid for them", "no way", "add them to the invoice", "did you add them", "can we add it up", "not now I am on the phone", "add", "stop it that tickles", "wait for me at the door", "one second it was here and then it was gone", "I'm here for the package", "go ahead and take my car", "the lunch break was too short"] {
            assert!(!matches!(u(s), Heard::Do(_)), "{s} is {:?}", u(s));
        }
        assert_eq!(u("My back hurts."), Heard::Nothing);
        assert_eq!(u("Hey can you grab me a drink?"), Heard::Nothing);
    }

    #[test]
    fn unpause_in_any_words() {
        for s in ["Un-pause.", "Unpause that for me", "okay you can unpause it now", "un pause everything", "Hey, unpause", "Unpausing now"] {
            assert_eq!(u(s), Heard::Do(Cmd::Continue), "{s}");
        }
        for s in ["Don't unpause", "Why did you unpause", "He told me to unpause the movie because he was back"] {
            assert_ne!(u(s), Heard::Do(Cmd::Continue), "{s}");
        }
    }

    #[test]
    fn wakes_up_when_unpause_is_written_down_wrong() {
        for s in ["and pause.", "And Pause it.", "I'm Pause packing.", "Under pause", "End the pause.", "okay, on pause", "Un pause"] {
            assert!(wakes(s, &[]), "{s}");
        }
        for s in ["Pause", "Okay, pause.", "Let's pause", "please pause it", "he said to pause", "and then we can pause it for dinner tomorrow", "Hello", ""] {
            assert!(!wakes(s, &[]), "{s}");
        }
        assert!(wakes("", &["unpause".into()]) && wakes("Pause it", &["unpause".into()]) && !wakes("did you pause the movie before you left", &["unpause".into()]));
    }

    /// The only test that teaches words, because they are kept for the whole app.
    #[test]
    fn learns_words() {
        let why = |a: &str, b: &str| fits(a, b, &[]).unwrap_err();
        assert!(why("money time", "Pay for the labels").contains("Paying keeps") && why("paper", "Print labels").contains("two words") && why("Unpause!", "Keep going").contains("already") && why("skip it", "Keep going").contains("something else"));
        assert!(why(" ?", "Pause").contains("Type") && why("pizza rolls", "Fly away").contains("Pick") && why("a b c d e f g h i", "Pause").contains("eight") && why("how many are left", "Pause").contains("something else"));
        learn(r#"[{"say":"Pizza rolls!","as":"Keep going"},{"say":"paper time","as":"Print labels"},{"say":"shelf check","as":"Where is it?"},{"say":"skip","as":"Pause"},{"say":"gold rush","as":"Buy them"},{"say":"find the tape gun","as":"Pause"},{"say":"señor","as":"Next"}]"#);
        assert_eq!((u("Okay, pizza rolls please."), u("Paper time"), u("Shelf check?")), (Heard::Do(Cmd::Continue), Heard::Do(Cmd::Print), Heard::Ask(Ask::Where)));
        assert_eq!((u("skip"), u("I want pizza rolls for lunch"), command("pizza rolls"), u("Gold rush")), (Heard::Do(Cmd::Skip), Heard::Nothing, Some(Cmd::Continue), Heard::Nothing));
        assert_eq!((u("find the tape gun"), u("Señor.")), (Heard::Do(Cmd::Pause), Heard::Do(Cmd::Next)));
        // Quiet, so the small listener may only do harmless things.
        assert_eq!(decide("", &["paper time".into()], 0.8, &[]), Heard::Nothing);
        assert_eq!(own_hot(), ["Pizza rolls", "Paper time", "Shelf check", "Find the tape gun"]);
        learn("");
    }

    #[test]
    fn no_command_sounds_like_two_things() {
        let mut seen = std::collections::HashMap::new();
        for (c, all) in COMMANDS {
            for a in *all {
                assert_eq!(plain(a), *a);
                assert!(seen.insert(*a, c).is_none(), "{a} means two things");
                assert_eq!(command(a), Some(*c), "{a}");
            }
        }
    }

    /// The guide in the app lists everything that can be said, so it has to be right and complete.
    #[test]
    fn the_guide_is_right() {
        let js = include_str!("../../ui/guide.js");
        let from = js.find("const GUIDE = ").unwrap() + 14;
        let all: Vec<(String, Vec<(String, String, Vec<String>, String)>)> = serde_json::from_str(&js[from..from + js[from..].find("\n];").unwrap() + 2]).unwrap();
        let mut told = std::collections::HashSet::new();
        for (first, _, more, means) in all.into_iter().flat_map(|g| g.1) {
            for s in more.iter().chain([&first]) {
                assert!(format!("{:?}", u(s)).starts_with(&means), "{s} is {:?} and not {means}", u(s));
                told.insert(plain(s));
            }
        }
        // Left out: the same sounds written down differently, which only the listener needs.
        let odd = ["paws", "boss", "by", "bye", "paid", "pact", "pack", "cancels", "canceled", "cancelled", "nevermind", "un", "on pause", "unpaused", "unpausing", "started again", "and break", "and the break", "i miss that", "at it", "at them", "at all of them", "at all of those", "leapt"];
        for (_, ways) in COMMANDS {
            for w in ways.iter().filter(|w| !odd.contains(w) && !w.split(' ').any(|x| odd.contains(&x))) {
                assert!(told.contains(*w), "the guide doesn't have: {w}");
            }
        }
    }

    #[test]
    fn answers_plain_questions() {
        for (s, a) in [
            ("How many are left?", Ask::HowMany),
            ("Where are they?", Ask::Where),
            ("Who's this for?", Ask::Who),
            ("Where is it going?", Ask::Who),
            ("Go to order one zero four two", Ask::Order("1042".into())),
            ("Go to order 1042.", Ask::Order("1042".into())),
            ("open order S ten forty two", Ask::Order("1042".into())),
            ("Set the weight to twelve ounces.", Ask::Ounces(12.0)),
            ("It weighs two pounds and four ounces", Ask::Ounces(36.0)),
            ("the weight is 1.5 pounds.", Ask::Ounces(24.0)),
            ("it weighs a pound and a half", Ask::Ounces(24.0)),
            ("Where are the enamel mugs?", Ask::Find("enamel mugs".into())),
            ("Where is part number 279838?", Ask::Part("279838".into())),
            ("Where's part DC47-00019A?", Ask::Part("dc4700019a".into())),
            ("find part W P W one zero three two one three zero four", Ask::Part("wpw10321304".into())),
            ("find part bin", Ask::Find("part bin".into())),
            ("Computer, find the brass lamp", Ask::Find("brass lamp".into())),
            ("What can I say?", Ask::Help),
            ("What does UPS cost?", Ask::Costs(Carrier::Ups)),
            ("How much would U.P.S. be?", Ask::Costs(Carrier::Ups)),
            ("How much is it with FedEx?", Ask::Costs(Carrier::Fedex)),
            ("How much is it?", Ask::Price),
            ("Use USPS.", Ask::Use(Carrier::Usps)),
            ("Okay, use the post office instead", Ask::Use(Carrier::Usps)),
            ("ship them with ups", Ask::Use(Carrier::Ups)),
        ] {
            assert_eq!(u(s), Heard::Ask(a), "{s}");
        }
        for s in ["use ups to buy it", "does ups cost more than usps", "use the tape", "ups"] {
            assert!(!matches!(u(s), Heard::Ask(_) | Heard::Do(_)), "{s}");
        }
        assert!(matches!(u("does this order have a gift note"), Heard::Free(_)));
        assert!(matches!(u("computer tell me something nice"), Heard::Free(_)));
        assert!(matches!(u("are the mugs fragile"), Heard::Free(_)));
    }

    #[test]
    fn its_own_voice_is_left_out() {
        let said = "Group two of four. In each box, two of the Enamel Mug, blue. They are on shelf A.";
        assert_eq!(without_echo("In each box, two of the enamel mug", said), "");
        assert_eq!(without_echo("two of the enamel mug skip this one", said), "skip this one");
        assert_eq!(without_echo("skip", said), "skip");
        assert_eq!(without_echo("print labels", said), "print labels");
    }
}
