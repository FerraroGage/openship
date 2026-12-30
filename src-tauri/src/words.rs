//! What a spoken sentence means, decided by plain rules and with no AI.
//!
//! A command only counts when it is everything that was said. "Skip" skips, and "did you skip lunch"
//! does nothing. Anything that spends money has its own words, which only count right after a price was read out.

use crate::carriers::Carrier;
use crate::change::Found;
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
    /// The last weight or box that was said goes back to what it was. Without one it is the same as going back.
    Undo,
    /// Orders that came in while packing: put them on the list, or leave them for another time.
    Add,
    Later,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    HowMany,
    Where,
    WhatsIn,
    /// Which box it goes in.
    Box,
    /// How to pack it, and whatever else was noted.
    Note,
    Who,
    Price,
    /// An order, by the end of its number.
    Order(String),
    Find(String),
    /// A part, by its number or the end of it, in small letters with nothing in between.
    Part(String),
    Ounces(f64),
    Grams(f64),
    /// The box: its sides, in centimeters or in inches when somebody said so, or its name, or the next one.
    Size([f64; 3], Option<bool>),
    /// Only two of the three sides were said.
    Sides,
    Carton(String),
    Bigger,
    Smaller,
    Usual,
    /// Takes back the last change like these.
    PutBack,
    Cheapest,
    Fastest,
    /// The lowest price and the quickest way, without picking them.
    Least,
    Soonest,
    /// What it weighs, when it has to go out, what the buyer paid for shipping, how many there are, and its numbers.
    Weight,
    Due,
    Paid,
    Stock,
    Sku,
    PartNo,
    /// Another copy of a label.
    Again,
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
    (Cmd::Back, &["back", "go back", "back up", "go back one", "previous", "previous one", "last one again", "back one", "one back", "go back to the last one", "go to the last one", "go to the previous one", "last one", "the last one", "the one before", "the previous one", "go backwards", "take me back", "previous order", "previous group"]),
    (Cmd::Undo, &["undo", "undo that", "undo it"]),
    (Cmd::Repeat, &["repeat", "repeat that", "say that again", "say it again", "say again", "again", "one more time", "what was that", "what did you say", "i miss that", "read it again", "pardon", "repeat it", "repeat this", "repeat that one", "come again", "read that again", "read it one more time", "read it out again", "tell me again", "what was it", "what did you just say", "say what", "i didnt hear that", "i didnt hear you", "i didnt catch that", "didnt catch that", "i missed that", "say that one more time", "say it one more time", "sorry what was that"]),
    // These two only do something while the app offers new orders.
    (Cmd::Add, &["add them", "add it", "add them too", "add them all", "add those", "add the new orders", "add the new order", "add them to this group", "add them to the list", "add these", "at it", "at them", "at all of them", "at all of those", "add all of them", "add all of those", "put them on the list", "put them in", "include them"]),
    (Cmd::Later, &["not now", "leave them for later", "leave it for later", "maybe later", "later", "not yet", "save them for later"]),
];

/// Said around a command without changing it.
pub const BEFORE: &[&str] = &["okay", "ok", "alright", "please", "um", "uh", "hey", "and", "now", "so", "yeah", "yep", "yes", "well", "computer", "lets", "just", "you can", "can you"];
pub const AFTER: &[&str] = &["please", "now", "thanks", "thank you", "okay", "then"];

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
pub fn once(s: &str) -> &str {
    let w: Vec<(usize, &str)> = s.split(' ').scan(0, |at, w| { let a = *at; *at += w.len() + 1; Some((a, w)) }).collect();
    for n in 1..=w.len() / 2 {
        if w.len() % n == 0 && w.iter().enumerate().all(|(k, x)| x.1 == w[k % n].1) {
            return s[..w[n].0].trim_end();
        }
    }
    s
}

/// Phrases that were switched off in Settings, the way `plain` writes them.
#[cfg(not(test))]
static OFF: RwLock<Vec<String>> = RwLock::new(vec![]);
// Tests run side by side, so each gets a list of its own.
#[cfg(test)]
thread_local!(static OFF: RwLock<Vec<String>> = const { RwLock::new(vec![]) });

fn with_off<T>(f: impl FnOnce(&RwLock<Vec<String>>) -> T) -> T {
    #[cfg(not(test))]
    return f(&OFF);
    #[cfg(test)]
    OFF.with(f)
}

/// Takes the phrases to leave alone from the settings.
pub fn silence(all: &str) {
    let list: Vec<String> = serde_json::from_str(all).unwrap_or_default();
    // Phrases with a number or a name in them go by the words around it, with a sign in front.
    let keys = list.iter().filter_map(|s| crate::change::key(s)).map(|k| format!("={k}"));
    let all: Vec<String> = list.iter().map(|s| plain(s)).chain(keys).collect();
    with_off(|o| *o.write().unwrap_or_else(|e| e.into_inner()) = all);
}

/// Whether a phrase of change.rs was switched off.
pub fn off_key(key: &str) -> bool {
    with_off(|o| o.read().unwrap_or_else(|e| e.into_inner()).iter().any(|k| k.strip_prefix('=') == Some(key)))
}

/// The names of the boxes in Settings, so that "use the medium box" is known and "use the tool box" isn't.
#[cfg(not(test))]
static BOXES: RwLock<Vec<String>> = RwLock::new(vec![]);
#[cfg(test)]
thread_local!(static BOXES: RwLock<Vec<String>> = const { RwLock::new(vec![]) });

fn with_boxes<T>(f: impl FnOnce(&RwLock<Vec<String>>) -> T) -> T {
    #[cfg(not(test))]
    return f(&BOXES);
    #[cfg(test)]
    BOXES.with(f)
}
pub fn know_boxes(all: Vec<String>) {
    with_boxes(|b| *b.write().unwrap_or_else(|e| e.into_inner()) = all);
}
pub fn saved_boxes() -> Vec<String> {
    with_boxes(|b| b.read().unwrap_or_else(|e| e.into_inner()).clone())
}

/// How the listener writes some phrases down, and what was said. Switching one off takes these along.
fn meant(s: &str) -> String {
    match s {
        "paws" | "boss" => "pause".into(),
        "cancels" | "canceled" | "cancelled" => "cancel".into(),
        "nevermind" => "never mind".into(),
        "pact" => "packed".into(),
        "all pact" | "all pack" => "all packed".into(),
        "un pause" | "unpaused" | "un paused" | "on pause" | "unpausing" => "unpause".into(),
        "un pause it" => "unpause it".into(),
        "started again" => "start again".into(),
        "and break" => "end break".into(),
        "and the break" => "end the break".into(),
        "pick up where we leapt off" => "pick up where we left off".into(),
        "i miss that" => "i missed that".into(),
        "at it" | "at them" | "at all of them" | "at all of those" => s.replacen("at", "add", 1),
        _ => s.split(' ').map(|w| match w { "by" | "bye" => "buy", "paid" => "pay", w => w }).collect::<Vec<_>>().join(" "),
    }
}

fn off(s: &str) -> bool {
    with_off(|o| {
        let all = o.read().unwrap_or_else(|e| e.into_inner());
        !all.is_empty() && all.contains(&meant(s))
    })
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

fn phrase(said: &str) -> Option<(Cmd, bool)> {
    bare(said, |s| COMMANDS.iter().find(|c| c.1.contains(&s)).map(|c| (c.0, off(s))))
}

pub fn command(said: &str) -> Option<Cmd> {
    phrase(said).filter(|p| !p.1).map(|p| p.0)
}

/// A command, but one that was switched off.
fn silent(said: &str) -> bool {
    phrase(said).is_some_and(|p| p.1)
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

const CARRIERS: &[(Carrier, &[&str])] = &[
    (Carrier::Usps, &["usps", "u s p s", "the usps", "the post office", "post office", "the postal service"]),
    (Carrier::Ups, &["ups", "u p s"]),
    (Carrier::Fedex, &["fedex", "fed ex", "federal express"]),
    (Carrier::Dhl, &["dhl", "d h l"]),
];
const COSTS: &[(&str, &str)] = &[("what does", "cost"), ("what would", "cost"), ("how much does", "cost"), ("how much would", "cost"), ("how much would", "be"), ("how much is", ""), ("whats the price with", ""), ("whats the price for", ""), ("whats the rate for", ""), ("whats the rate with", ""), ("what is the rate for", ""), ("what is the rate with", ""), ("the rate for", ""), ("how much is it with", ""), ("what does it cost with", ""), ("how much does it cost with", ""), ("what about", "")];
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
    if has(&["what box", "which box", "what size box", "which size box", "what size is the box", "what size of box", "how big is the box", "how big a box", "what is the box size", "whats the box size", "box size", "what kind of box", "what does it go in", "what do i put it in"]) {
        return Some(Ask::Box);
    }
    if has(&["whats the note", "what is the note", "what was the note", "what does the note say", "read the note", "read the notes", "read me the note", "read me the notes", "what are the notes", "is there a note", "are there any notes", "any notes", "how do i pack it", "how do i pack this", "how do i pack these", "how do i pack them", "how should i pack it", "how should i pack this"]) {
        return Some(Ask::Note);
    }
    if has(&["whats in it", "what is in it", "whats in this", "what goes in", "whats in the box", "what do i pack", "what am i packing", "read me the whole order", "read the order"]) {
        return Some(Ask::WhatsIn);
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

/// `named` holds words from the names of the things being packed.
pub fn understand(text: &str, named: &[String]) -> Heard {
    let s = plain(text);
    if s.is_empty() {
        return Heard::Nothing;
    }
    match phrase(&s) {
        Some((c, false)) => return Heard::Do(c),
        Some(_) => return Heard::Nothing,
        None => {}
    }
    // "Unpause" has only one meaning, so it may have a few words around it.
    let few: Vec<&str> = s.split(' ').collect();
    if few.len() <= 5 && !off("unpause") && (few.iter().any(|w| w.starts_with("unpaus")) || few.windows(2).any(|w| w[0] == "un" && w[1].starts_with("paus"))) && !few.iter().any(|w| matches!(*w, "dont" | "not" | "never" | "didnt" | "why" | "who")) {
        return Heard::Do(Cmd::Continue);
    }
    let called = s.strip_prefix("hey computer ").or_else(|| s.strip_prefix("okay computer ")).or_else(|| s.strip_prefix("computer "));
    let t = called.unwrap_or(&s);
    let t = t.strip_prefix("okay ").or_else(|| t.strip_prefix("please ")).unwrap_or(t);
    match crate::change::read(text) {
        Some(Found::Is(a)) => return Heard::Ask(a),
        Some(Found::Off) => return Heard::Nothing,
        None => {}
    }
    if let Some(a) = ask(t) {
        return if off(t) { Heard::Nothing } else { Heard::Ask(a) };
    }
    let words: Vec<&str> = t.split(' ').collect();
    let about = called.is_some() || words.iter().any(|w| WORK.contains(w) || named.iter().any(|n| n == w));
    if words.len() >= 3 && about { Heard::Free(t.into()) } else { Heard::Nothing }
}

/// While it waits, a "pause" with a short sound in front was "unpause". The listener often writes that down as "and
/// pause" or "I'm pause".
pub fn wakes(text: &str, keys: &[String]) -> bool {
    let s = plain(text);
    if off("unpause") || silent(&s) {
        return false;
    }
    let w: Vec<&str> = s.split(' ').collect();
    let quick = keys.iter().any(|k| k == "unpause");
    let at = w.iter().position(|x| matches!(*x, "pause" | "paused" | "pauses" | "pausing" | "paws" | "pose" | "pas" | "pass"));
    let front = |n: usize| w[..n].iter().all(|x| BEFORE.contains(x) || matches!(*x, "un" | "an" | "on" | "in" | "end" | "the" | "under" | "undo" | "im" | "i" | "am" | "a" | "are" | "hun" | "one" | "onto" | "own" | "our" | "ann" | "add" | "at" | "hum" | "then"));
    let real = |n: usize| w[..n].iter().any(|x| !matches!(*x, "okay" | "ok" | "alright" | "please" | "hey" | "now" | "so" | "yeah" | "yep" | "yes" | "well" | "computer" | "just" | "you" | "can" | "the" | "lets"));
    w.len() <= 6 && at.is_some_and(|n| front(n) && (real(n) || quick)) || quick && w.len() <= 3
}

/// Puts both listeners together. One short word alone is hard to write down right, and the small listener is
/// better at those, so it may fill in for commands that do no harm. It never prints and never pays.
pub fn decide(text: &str, keys: &[String], secs: f32, named: &[String]) -> Heard {
    let h = understand(text, named);
    if h != Heard::Nothing || silent(&plain(text)) || secs > 1.4 || plain(text).split(' ').count() > 3 {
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
        for (s, c) in [("Skip.", Cmd::Skip), ("Okay, skip this one please.", Cmd::Skip), ("Pause!", Cmd::Pause), ("Print labels, print labels.", Cmd::Print), ("Go back", Cmd::Back), ("Yes, buy them.", Cmd::Buy), ("Paid for the labels.", Cmd::Buy), ("Paid for them", Cmd::Buy), ("Pay the labels", Cmd::Buy), ("All packed.", Cmd::Next), ("Keep going", Cmd::Continue), ("Okay, hold on a second.", Cmd::Pause), ("Stop!", Cmd::Pause), ("Give me a minute please", Cmd::Pause), ("I'll be right back.", Cmd::Pause), ("Un-pause.", Cmd::Continue), ("Okay, I'm back now.", Cmd::Continue), ("Alright, let's go", Cmd::Continue), ("Back to work.", Cmd::Continue), ("Say that again?", Cmd::Repeat), ("Yes, add them.", Cmd::Add), ("Okay add the new orders please", Cmd::Add), ("Not now.", Cmd::Later)] {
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
        for s in ["and pause.", "And Pause it.", "I'm Pause packing.", "Under pause", "Then pause.", "End the pause.", "okay, on pause", "Un pause"] {
            assert!(wakes(s, &[]), "{s}");
        }
        for s in ["Pause", "Okay, pause.", "Let's pause", "please pause it", "he said to pause", "and then we can pause it for dinner tomorrow", "Hello", ""] {
            assert!(!wakes(s, &[]), "{s}");
        }
        assert!(wakes("", &["unpause".into()]) && wakes("Pause it", &["unpause".into()]) && !wakes("did you pause the movie before you left", &["unpause".into()]));
    }

    #[test]
    fn leaves_words_alone() {
        silence(r#"["Lunch break","Finished","Scratch that","Pay for them","Print those labels","End the break"]"#);
        for s in ["Lunch break.", "Okay, lunch break", "Finished!", "Scratch that", "Yes, paid for them", "Print those labels", "and the break", "End the break"] {
            assert_eq!(u(s), Heard::Nothing, "{s}");
        }
        assert_eq!(decide("Finished", &["next".into()], 0.8, &[]), Heard::Nothing);
        assert_eq!((u("I'm finished"), u("Break time"), u("Print that label")), (Heard::Do(Cmd::Next), Heard::Do(Cmd::Pause), Heard::Do(Cmd::Print)));
        silence("");
        assert_eq!(u("Lunch break"), Heard::Do(Cmd::Pause));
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
        know_boxes(vec!["Medium box".into()]);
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
        // The listener's own spellings aren't in it, but what they stand for is.
        for (_, ways) in COMMANDS {
            for w in *ways {
                assert!(told.contains(*w) || told.contains(&meant(w)), "the guide doesn't have: {w}");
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
