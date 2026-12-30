//! Packing, one group of matching orders at a time. It decides what to say and what happens next.
//! It talks to nothing itself: main.rs carries out what comes back, so all of this can be tested.

use crate::carriers::{Carrier, Choice, Swap};
use crate::cartons::{Carton, How, Kept};
use crate::db::squash;
use crate::orders::{Order, Parcel};
use crate::shelf::Inside;
use crate::words::{plain, Ask, Cmd};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Thing {
    pub name: String,
    pub options: String,
    pub sku: String,
    /// In each box.
    pub count: i64,
    pub place: String,
    pub part_no: String,
    pub kind: String,
    /// The item in the list of products, or 0.
    pub item: i64,
    /// What goes into one of them, when it is a kit.
    pub inside: Vec<Inside>,
    /// How to pack it, as it stands on the product.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub care: String,
    /// What people call it across a room: "2PK 1241" for 2PK-NOR-341241-BELT-DRYER.
    pub nick: String,
    /// Said by that instead of its name.
    #[serde(skip)]
    pub by_nick: bool,
}

/// What was written about one of the things in a box: by the buyer, and by the shop.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Told {
    /// Which of the things in the group.
    pub at: usize,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub said: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Box_ {
    pub id: i64,
    pub no: String,
    pub name: String,
    pub town: String,
    pub store: String,
    /// How many serial numbers are still missing.
    pub lacks: i64,
    /// Whether its buyer wrote something with the order or one of its parts.
    pub wrote: bool,
    /// The shop's own note on the order.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub told: Vec<Told>,
    /// When it has to go out, and what the buyer paid for shipping, in cents. Only for when somebody asks.
    #[serde(skip)]
    pub due: String,
    #[serde(skip)]
    pub paid: i64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Labels {
    #[default]
    No,
    /// Asking what they cost.
    Pricing,
    /// The price has been read out and waits for a yes.
    Asking,
    Buying,
    Printed,
    Practice,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stop {
    pub key: String,
    pub boxes: Vec<Box_>,
    pub things: Vec<Thing>,
    pub parcel: Option<Parcel>,
    /// The box that each of them goes in.
    pub carton: Carton,
    /// The one from before, while `carton` is another one that costs less with the price that was read out or bought.
    #[serde(skip)]
    pub was: Option<Carton>,
    pub labels: Labels,
    pub done: bool,
    pub skipped: bool,
    /// Which one it was to be done, counting up. A screen shows the last one.
    pub turn: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    #[default]
    Going,
    Paused,
    Finished,
}

/// What the postage for one group comes to.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Quote {
    pub id: u64,
    pub total: i64,
    pub service: String,
    /// The rate and price for each order.
    pub rates: Vec<(i64, String, i64)>,
    /// True when it is within what was allowed ahead of time in Settings.
    pub allowed: bool,
    pub practice: bool,
    /// Every way to send them, and which of those this is.
    pub choices: Vec<Choice>,
    pub picked: String,
    /// What a rule or a person picked for an order isn't offered, so it's something else.
    pub missed: bool,
    /// Where it takes another box than the orders would go in otherwise.
    pub swaps: Vec<Swap>,
    /// The company and service for each order.
    #[serde(skip)]
    pub named: Vec<(i64, String, String)>,
}

impl Quote {
    /// The other box that this order's label is for, when it is one.
    pub fn box_of(&self, id: i64) -> Option<&Carton> {
        self.swaps.iter().find(|s| s.ids.contains(&id)).map(|s| &s.to)
    }
}

/// What a scanned code is for the group on the table.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Scan {
    Right,
    /// Right, and nothing else in this box is left to check.
    All,
    Wrong,
    Unknown,
    /// It was a serial number, and it is written down now.
    Noted,
}

/// What somebody wants to know about the prices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    Of(Carrier),
    Least,
    Soonest,
}
impl From<Carrier> for Look {
    fn from(c: Carrier) -> Look {
        Look::Of(c)
    }
}

/// How it was before the last weight or box that was said.
#[derive(Clone, Debug, PartialEq)]
pub struct Before {
    pub key: String,
    /// It was the weight, and otherwise the box.
    pub weight: bool,
    pub kept: Kept,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Say(String),
    /// Find out what the labels for these orders cost. `turn` says what it was asked for, see `Run::current`.
    Price { key: String, ids: Vec<i64>, fast: bool, only: Option<Carrier>, turn: u64 },
    /// Only look something up in the prices. Nothing is ever bought for it.
    Compare { key: String, ids: Vec<i64>, look: Look, turn: u64 },
    Buy(Quote),
    Reprint(Vec<i64>),
    Packed(Vec<i64>, bool),
    Hold(Vec<i64>),
    Weigh(String, f64),
    /// Another box for a group, as somebody said it. `id` is one of its orders, and `from` the box that it is in now.
    Rebox { key: String, id: i64, how: How, from: [f64; 3] },
    PutBack(Before, i64),
    /// How many there are of these parts.
    Count(Vec<(i64, String)>),
    Hush,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub stops: Vec<Stop>,
    pub at: usize,
    pub mode: Mode,
    pub quote: Option<Quote>,
    pub fast: bool,
    /// The last thing that was read out in full.
    #[serde(skip)]
    pub last: String,
    /// Asked to go on without labels, or to print again, and waiting to hear it once more.
    #[serde(skip)]
    sure: Option<Cmd>,
    /// How much is read out: 1 is only what has to be known to pack, 5 is everything there is. 0 counts as 3.
    #[serde(skip)]
    pub words: u8,
    /// Whether sizes are read out in centimeters.
    #[serde(skip)]
    pub cm: bool,
    /// Whether parts are said by their short names.
    #[serde(skip)]
    nicks: bool,
    /// A group counts as packed the moment its labels are printed, and the next one comes by itself.
    pub auto: bool,
    /// The company that was asked for by name, for this group and no other.
    #[serde(skip)]
    only: Option<Carrier>,
    /// Set while another device asks for something. It can never pay.
    #[serde(skip)]
    pub far: bool,
    /// The price that is on its way was asked for by another device, so it waits for a yes here.
    #[serde(skip)]
    hands_off: bool,
    /// Somebody only asked for the price, so nothing is bought with it, whatever was allowed ahead of time.
    #[serde(skip)]
    look: bool,
    /// Goes up whenever a price stops counting. One that was asked for before that is for another weight or box.
    #[serde(skip)]
    turn: u64,
    /// What "undo that" goes back to, and whether it just did.
    #[serde(skip)]
    before: Option<Before>,
    #[serde(skip)]
    undone: bool,
    /// Orders that came in since the start and aren't on the list, newest first.
    #[serde(skip)]
    waiting: Vec<Order>,
    /// Orders that nobody has to be told about: they were there at the start, or were turned down.
    #[serde(skip)]
    known: HashSet<i64>,
    /// False when only some orders were picked. Then only what matches those is worth offering.
    #[serde(skip)]
    pub whole: bool,
    /// Whether the new orders still have to be named out loud, and what else has to be said when there is a moment.
    #[serde(skip)]
    untold: bool,
    #[serde(skip)]
    news: Vec<String>,
}

/// How many new orders there are to add: ones that go into the group on the table, and the rest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Fresh {
    pub same: usize,
    pub others: usize,
}

/// Listings are named for search engines, with everything in the title. Out loud, the start is enough.
pub fn short(name: &str) -> String {
    let cut = name.split(['|', '(', '\u{2013}', '\u{2014}', '/']).next().unwrap_or(name);
    let cut = cut.split(" - ").next().unwrap_or(cut).trim();
    let cut = if cut.is_empty() { name } else { cut };
    // What it fits and what it replaces are for searches too, and so are the long numbers.
    let low = cut.to_ascii_lowercase();
    let end = [" compatible with", " replacement for", " replaces", " fits ", " for "].iter().filter_map(|c| low.find(c)).filter(|n| cut[..*n].split_whitespace().count() >= 2).min();
    let cut = &cut[..end.unwrap_or(cut.len())];
    let long = |w: &&str| w.len() >= 6 && w.bytes().filter(u8::is_ascii_digit).count() >= 4;
    let mut w: Vec<&str> = cut.split_whitespace().filter(|w| !long(w)).collect();
    if w.is_empty() {
        w = cut.split_whitespace().collect();
    }
    let short = w.iter().take(8).copied().collect::<Vec<_>>().join(" ");
    short.replace(" oz", " ounce").replace('"', " inch").replace('&', "and").trim_end_matches(',').to_string()
}

/// "Drain pump" as "Drain pumps", the way a name is said after a number. Sizes and numbers behind it stay as they are.
pub fn plural(name: &str) -> String {
    // What comes after a comma, "for" or "with" only describes it.
    let low = name.to_ascii_lowercase();
    let end = [",", " for ", " with ", " of ", " to ", " in "].iter().filter_map(|c| low.find(c)).filter(|n| *n > 0).min().unwrap_or(name.len());
    let (head, rest) = name.split_at(end);
    // "Drain pump and motor" are two things.
    let done: Vec<String> = head.split(" and ").map(plural_part).collect();
    format!("{}{rest}", done.join(" and "))
}
fn plural_part(s: &str) -> String {
    // A number, a color or a maker at the end isn't the thing itself.
    const NOT: [&str; 32] = ["oem", "new", "genuine", "original", "black", "white", "gray", "grey", "silver", "blue", "almond", "bisque", "stainless", "large", "small", "left", "right", "upper", "lower", "whirlpool", "kenmore", "maytag", "samsung", "lg", "ge", "frigidaire", "bosch", "electrolux", "kitchenaid", "amana", "haier", "speed"];
    const UNITS: [&str; 12] = ["ounce", "oz", "watt", "watts", "volt", "volts", "amp", "amps", "inch", "millimeter", "mm", "cm"];
    let words: Vec<&str> = s.split(' ').collect();
    let at = (0..words.len()).rev().find(|n| {
        let w = words[*n].to_lowercase();
        w.len() > 1 && w.chars().all(char::is_alphabetic) && !NOT.contains(&w.as_str()) && !(UNITS.contains(&w.as_str()) && *n > 0)
    });
    let Some(at) = at else { return s.into() };
    words.iter().enumerate().map(|(n, w)| if n == at { plural_word(w) } else { w.to_string() }).collect::<Vec<_>>().join(" ")
}
fn plural_word(w: &str) -> String {
    let low = w.to_lowercase();
    let big = w.len() > 1 && w.chars().all(|c| !c.is_lowercase());
    let put = |cut: usize, end: &str| format!("{}{}", &w[..w.len() - cut], if big { end.to_uppercase() } else { end.into() });
    const SAME: [&str; 12] = ["hardware", "grease", "tubing", "wiring", "piping", "insulation", "equipment", "tape", "sealant", "feet", "teeth", "lint"];
    if SAME.contains(&low.as_str()) || !w.is_ascii() {
        return w.into();
    }
    match low.as_str() {
        "foot" => return format!("{}{}", &w[..1], if big { "EET" } else { "eet" }),
        "lens" | "gas" | "bus" => return put(0, "es"),
        _ => {}
    }
    let vowel = |c: Option<u8>| c.is_some_and(|c| b"aeiou".contains(&c));
    let b = low.as_bytes();
    match () {
        _ if low.ends_with("ss") || low.ends_with(['x', 'z']) || low.ends_with("ch") || low.ends_with("sh") => put(0, "es"),
        // It is more than one already.
        _ if low.ends_with('s') => w.into(),
        _ if low.ends_with('y') && !vowel(b.len().checked_sub(2).map(|n| b[n])) => put(1, "ies"),
        _ if ["shelf", "half", "calf"].contains(&low.as_str()) => put(1, "ves"),
        _ if low == "knife" => put(2, "ves"),
        _ => put(0, "s"),
    }
}

pub fn count(n: i64) -> String {
    const W: [&str; 13] = ["no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
    W.get(n as usize).map_or_else(|| n.to_string(), |w| w.to_string())
}
fn many(n: usize, one: &str) -> String {
    format!("{} {one}{}", count(n as i64), if n == 1 { "" } else if one.ends_with('x') { "es" } else { "s" })
}
pub fn dollars(c: i64) -> String {
    let (d, c) = (c / 100, c % 100);
    let one = |n: i64, w: &str| format!("{n} {w}{}", if n == 1 { "" } else { "s" });
    match (d, c) {
        (0, c) => one(c, "cent"),
        (d, 0) => one(d, "dollar"),
        (d, c) => format!("{} and {}", one(d, "dollar"), one(c, "cent")),
    }
}
fn list(v: &[String]) -> String {
    match v {
        [] => String::new(),
        [a] => a.clone(),
        [a, b] => format!("{a}, and {b}"),
        [a @ .., b] => format!("{}, and {b}", a.join(", ")),
    }
}
fn upper(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}
/// In the middle of a sentence. "GE knob" stays, and so does a short name in capitals.
fn lower(s: &str) -> String {
    let mut c = s.chars();
    match (c.next(), s.chars().nth(1)) {
        (Some(f), Some(n)) if n.is_lowercase() => f.to_lowercase().chain(c).collect(),
        _ => s.into(),
    }
}
/// "S-1042" is read as "10 42", which is how people say it.
fn read_no(no: &str) -> String {
    let d: String = no.chars().filter(char::is_ascii_digit).collect();
    let end = &d[d.len().saturating_sub(4)..];
    if end.len() == 4 && !end.contains("00") && !end.starts_with('0') && end.as_bytes()[2] != b'0' { format!("{} {}", &end[..2], &end[2..]) } else { end.chars().map(String::from).collect::<Vec<_>>().join(" ") }
}

/// Letter by letter: "WPW10321304" is read as "W P W, one zero three two, one three zero four".
fn spell(no: &str) -> String {
    let mut out: Vec<Vec<String>> = vec![];
    let mut last = None;
    for c in no.to_uppercase().chars().filter(|c| c.is_alphanumeric()) {
        let digit = c.to_digit(10);
        if last != Some(digit.is_some()) || digit.is_some() && out.last().is_some_and(|o| o.len() == 4) {
            out.push(vec![]);
        }
        last = Some(digit.is_some());
        out.last_mut().unwrap().push(digit.map_or_else(|| c.to_string(), |d| if d == 0 { "zero".into() } else { count(d.into()) }));
    }
    out.iter().map(|o| o.join(" ")).collect::<Vec<_>>().join(", ")
}

/// "2.5 kilograms", for whoever says it that way.
fn metric(g: f64) -> String {
    let (n, w) = if g >= 1000.0 { ((g / 10.0).round() / 100.0, "kilogram") } else { ((g * 10.0).round() / 10.0, "gram") };
    format!("{n} {w}{}", if n == 1.0 { "" } else { "s" })
}

/// When the first of these has to go out.
fn due_in(all: &[&str], now: chrono::DateTime<chrono::Local>) -> String {
    let day = |t: &str| chrono::DateTime::parse_from_rfc3339(t).map(|d| (d.with_timezone(&chrono::Local).date_naive(), d < now)).or_else(|_| chrono::NaiveDate::parse_from_str(t.get(..10).unwrap_or(t), "%Y-%m-%d").map(|d| (d, d < now.date_naive())));
    let Some((d, late)) = all.iter().filter_map(|t| day(t).ok()).min() else { return "The store gave no day for this one.".into() };
    let what = if all.len() == 1 { "It" } else { "The first one" };
    let on = match (d - now.date_naive()).num_days() {
        0 => "today".into(),
        1 => "tomorrow".into(),
        -1 => "yesterday".into(),
        _ => d.format("on %A, %B %-d").to_string(),
    };
    if late { format!("{what} is late. It was due {on}.") } else { format!("{what} is due {on}.") }
}

/// The answer to "how many do we have?", for each part with its count, when it is one that is counted.
pub fn in_stock(all: &[(String, Option<i64>)]) -> String {
    let n = |n: i64| if n <= 0 { "none".into() } else { count(n) };
    match all {
        [(_, None)] => "That part isn't under Products, so I don't count it.".into(),
        [(_, Some(c))] => format!("{} in stock.", upper(&n(*c))),
        _ => format!("{}.", upper(&list(&all.iter().map(|(name, c)| match c { Some(c) => format!("{} of the {}", n(*c), lower(name)), None => format!("I don't count the {}", lower(name)) }).collect::<Vec<_>>()))),
    }
}

/// 18 as "1 pound and 2 ounces".
fn weight(oz: f64) -> String {
    let (lb, o) = ((oz / 16.0).floor(), oz % 16.0);
    let part = |n: f64, w: &str| (n > 0.0).then(|| format!("{} {w}{}", (n * 10.0).round() / 10.0, if n == 1.0 { "" } else { "s" }));
    [part(lb, "pound"), part(o, "ounce")].into_iter().flatten().collect::<Vec<_>>().join(" and ")
}

/// The short name of a part, from its SKU: how many are in a pack, and the end of its number. Without a number it is the
/// first word that isn't only the shop's own letters. Each step says more, for parts that would sound the same.
pub fn nick(sku: &str, step: usize) -> String {
    let all: Vec<String> = sku.to_uppercase().split(|c: char| !c.is_alphanumeric()).filter(|t| !t.is_empty()).map(str::to_string).collect();
    if step > 1 || all.is_empty() {
        return sku.trim().to_uppercase();
    }
    let digits = |t: &str| t.chars().filter(char::is_ascii_digit).count();
    let pack = |t: &String| ["PK", "PACK", "PC", "PCS"].iter().any(|e| t.strip_suffix(e).is_some_and(|n| !n.is_empty() && n.len() < 4 && n.len() == digits(n)));
    let (packs, mut rest): (Vec<String>, Vec<String>) = all.into_iter().partition(pack);
    let core = match rest.iter().find(|t| digits(t) >= 4) {
        Some(t) => t.chars().skip(t.chars().count().saturating_sub(if step == 0 { 4 } else { 6 })).collect(),
        None => {
            while rest.len() > 1 && rest[0].chars().count() < 5 && digits(&rest[0]) == 0 {
                rest.remove(0);
            }
            match &rest[..] {
                [] => String::new(),
                [one, .., last] if step == 1 => format!("{one} {last}"),
                [one, ..] => one.clone(),
            }
        }
    };
    packs.into_iter().take(1).chain([core]).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Two parts on one list never have the same short name, because that is how the wrong one ends up in a box.
fn tell_apart(all: &mut [Stop]) {
    let number = |t: &Thing| if t.sku.trim().is_empty() { t.part_no.clone() } else { t.sku.clone() };
    for t in all.iter_mut().flat_map(|s| &mut s.things) {
        t.nick = nick(&number(t), 0);
    }
    for step in 1..3 {
        let mut who: BTreeMap<String, HashSet<String>> = BTreeMap::new();
        for t in all.iter().flat_map(|s| &s.things) {
            who.entry(t.nick.clone()).or_default().insert(squash(&number(t)));
        }
        for t in all.iter_mut().flat_map(|s| &mut s.things).filter(|t| who[&t.nick].len() > 1) {
            t.nick = nick(&number(t), step);
        }
    }
}

/// "2PK 1241" as "2 pack 12 41", and a word as a word.
fn say_nick(nick: &str) -> String {
    let one = |t: &str| match ["PK", "PACK", "PC", "PCS"].iter().find_map(|e| t.strip_suffix(e)).filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
        Some(n) => format!("{n} pack"),
        None if t.len() == 4 && t.bytes().all(|b| b.is_ascii_digit()) => read_no(t),
        None if t.bytes().any(|b| b.is_ascii_digit()) => spell(t),
        None => upper(&t.to_lowercase()),
    };
    nick.split_whitespace().map(one).collect::<Vec<_>>().join(", ")
}

/// Which of the things in a group this is. Orders in one group can call the same part by other names.
fn place_in(things: &[Thing], name: &str, options: &str, sku: &str) -> usize {
    let alike = |t: &Thing| if sku.is_empty() { t.name.eq_ignore_ascii_case(name) } else { squash(&t.sku) == squash(sku) };
    things.iter().position(|t| t.name == name && t.options == options && t.sku == sku).or_else(|| things.iter().position(alike)).unwrap_or(0)
}

/// What was written with an order, for a group with these things in each box.
fn written(o: &Order, things: &[Thing]) -> (bool, String, Vec<Told>) {
    let told = o.lines.iter().filter(|l| !(l.said.is_empty() && l.note.is_empty())).map(|l| Told { at: place_in(things, &l.name, &l.options, &l.sku), said: l.said.clone(), note: l.note.clone() }).collect();
    (!(o.said.is_empty() && o.gift.is_empty() && o.lines.iter().all(|l| l.said.is_empty())), o.note.clone(), told)
}

/// As much of a note as somebody listens to while they pack: whole sentences, or else whole words.
fn brief(t: &str) -> String {
    const MOST: usize = 110;
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() <= MOST {
        return ended(&t);
    }
    let cut = &t[..t.char_indices().nth(MOST).map_or(t.len(), |c| c.0)];
    let end = cut.rfind(['.', '!', '?', ';']).filter(|n| *n > 20).or_else(|| cut.rfind(' ')).unwrap_or(cut.len());
    format!("{} There's more to it.", ended(&cut[..end]))
}

/// With a full stop behind it, unless it has an end of its own.
fn ended(t: &str) -> String {
    let t = t.trim().trim_end_matches([',', ';', ':', ' ']);
    if t.is_empty() || t.ends_with(['.', '!', '?']) { t.into() } else { format!("{t}.") }
}

/// The notes of the shop's own in the words that are read out, so that they are kept from online voices.
pub fn own_words(o: &Order) -> Vec<String> {
    // They are made sentence by sentence, and one word on its own gives nobody away.
    let bits = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ").split_inclusive(". ").flat_map(|p| p.split_inclusive(['!', '?'])).map(plain).filter(|p| p.contains(' ')).collect::<Vec<_>>();
    std::iter::once(&o.note).chain(o.lines.iter().map(|l| &l.note)).flat_map(|t| bits(t.as_str())).collect()
}

impl Thing {
    /// Its name as it is said, for as many as go in a box.
    fn called(&self) -> String {
        if self.by_nick && !self.nick.is_empty() {
            return say_nick(&self.nick);
        }
        if self.count == 1 { short(&self.name) } else { plural(&short(&self.name)) }
    }
    /// What has to be fetched for it, and from where. A kit is put together from the shelves.
    fn spots(&self) -> Vec<(String, &str)> {
        if self.inside.is_empty() {
            return vec![(self.called(), &self.place)];
        }
        self.inside.iter().map(|i| (if i.count * self.count == 1 { short(&i.name) } else { plural(&short(&i.name)) }, i.place.as_str())).collect()
    }
    /// The parts of a kit, for all of the kits together.
    fn made_of(&self) -> String {
        if self.inside.is_empty() {
            return String::new();
        }
        let all: Vec<String> = self.inside.iter().map(|i| { let n = i.count * self.count; format!("{} {}", count(n), if n == 1 { short(&i.name) } else { plural(&short(&i.name)) }) }).collect();
        format!(", made of {}", list(&all))
    }
}

impl Stop {
    /// Goes in the box that this price is for.
    fn goes_with(&mut self, q: &Quote) {
        self.unswap();
        if let Some(c) = self.boxes.first().and_then(|b| q.box_of(b.id)) {
            self.was = Some(std::mem::replace(&mut self.carton, c.clone()));
        }
    }
    fn unswap(&mut self) {
        if let Some(c) = self.was.take() {
            self.carton = c;
        }
    }
    pub fn ids(&self) -> Vec<i64> {
        self.boxes.iter().map(|b| b.id).collect()
    }
    fn has_labels(&self) -> bool {
        matches!(self.labels, Labels::Printed | Labels::Practice)
    }
    fn contents(&self) -> String {
        let all: Vec<String> = self
            .things
            .iter()
            .map(|t| {
                let o = if t.options.is_empty() { String::new() } else { format!(", {}", t.options.replace(" mm", " millimeter")) };
                if t.by_nick && !t.nick.is_empty() {
                    // "One 2 pack" would sound like three.
                    return format!("{}{}{o}{}", if t.count == 1 { String::new() } else { format!("{} of ", count(t.count)) }, t.called(), t.made_of());
                }
                format!("{} {}{o}{}", count(t.count), t.called(), t.made_of())
            })
            .collect();
        list(&all)
    }
    fn places(&self) -> String {
        let mut out: Vec<(String, Vec<String>)> = vec![];
        let spots: Vec<(String, &str)> = self.things.iter().flat_map(Thing::spots).collect();
        for (name, place) in spots.iter().filter(|s| !s.1.is_empty()) {
            match out.iter_mut().find(|p| p.0 == *place) {
                Some(p) => p.1.push(name.clone()),
                None => out.push((place.to_string(), vec![name.clone()])),
            }
        }
        match &out[..] {
            [] => String::new(),
            [(p, _)] if spots.iter().all(|s| s.1 == p) => format!("It's all in {p}."),
            all => all.iter().map(|(p, n)| format!("{} in {p}.", upper(&list(n)))).collect::<Vec<_>>().join(" "),
        }
    }
    fn numbers(&self) -> String {
        let all: Vec<&Thing> = self.things.iter().filter(|t| !t.part_no.is_empty()).collect();
        match &all[..] {
            [t] if self.things.len() == 1 => format!("The part number is {}.", spell(&t.part_no)),
            all => all.iter().map(|t| format!("{}, part number {}.", upper(&short(&t.name)), spell(&t.part_no))).collect::<Vec<_>>().join(" "),
        }
    }
    /// The part numbers or the SKUs, letter by letter.
    fn said_as(&self, what: &str, of: impl Fn(&Thing) -> &str) -> String {
        let one = |t: &Thing| { let n = of(t).trim(); if n.is_empty() { format!("no {what}") } else { spell(n) } };
        match &self.things[..] {
            [t] if of(t).trim().is_empty() => format!("There's no {what} for this part."),
            [t] => format!("{}.", one(t)),
            all => all.iter().map(|t| format!("{}: {}.", upper(&short(&t.name)), one(t))).collect::<Vec<_>>().join(" "),
        }
    }
    /// What the buyers paid for shipping.
    fn paid(&self) -> String {
        let (n, all): (usize, i64) = self.boxes.iter().filter(|b| b.paid > 0).fold((0, 0), |(n, a), b| (n + 1, a + b.paid));
        match (n, self.boxes.len()) {
            (0, _) => "Nothing, as far as the store says.".into(),
            (_, 1) => format!("{}.", upper(&dollars(all))),
            (n, m) if n == m => format!("{} in all.", upper(&dollars(all))),
            (n, m) => format!("{} of {} paid for shipping, {} in all.", upper(&count(n as i64)), count(m as i64), dollars(all)),
        }
    }
    /// How to pack what is in it, by part when there is more than one kind.
    fn careful(&self, whole: bool) -> String {
        let all: Vec<(String, &str)> = self.things.iter().flat_map(|t| std::iter::once((t.called(), t.care.as_str())).chain(t.inside.iter().map(|i| (short(&i.name), i.care.as_str())))).filter(|c| !c.1.trim().is_empty()).collect();
        let kinds = self.things.iter().map(|t| 1 + t.inside.len()).sum::<usize>();
        let text = |t: &str| if whole { ended(&t.split_whitespace().collect::<Vec<_>>().join(" ")) } else { brief(t) };
        all.iter().map(|(name, t)| {
            // "Careful: be careful" would be odd.
            let bare = t.trim();
            let bare = if bare.to_ascii_lowercase().starts_with("careful") { bare[7..].trim_start_matches([':', ',', '.', '!', ' ', '-']) } else { bare };
            let t = text(if bare.is_empty() { t } else { bare });
            if kinds == 1 { format!("Careful: {}", lower(&t)) } else { format!("Careful with the {}: {}", lower(name), lower(&t)) }
        }).collect::<Vec<_>>().join(" ")
    }
    /// Which orders have a note of the shop's own. Its words are read when somebody asks.
    fn noted(&self) -> String {
        let with: Vec<&Box_> = self.boxes.iter().filter(|b| !b.note.is_empty() || b.told.iter().any(|t| !t.note.is_empty())).collect();
        match &with[..] {
            [] => String::new(),
            [_] if self.boxes.len() == 1 => "This order has a note.".into(),
            [b] => format!("The box for order {} has a note.", read_no(&b.no)),
            all => format!("{} of these boxes have a note.", upper(&count(all.len() as i64))),
        }
    }
    /// Everything that was written for whoever packs, for "what's the note?".
    fn notes(&self) -> String {
        let mut all = vec![self.careful(true)];
        let one = |t: &str| ended(&t.split_whitespace().collect::<Vec<_>>().join(" "));
        let with = |b: &&Box_| !b.note.is_empty() || b.told.iter().any(|t| !t.note.is_empty());
        let many = self.boxes.iter().filter(with).count();
        for b in self.boxes.iter().filter(with).take(5) {
            let for_ = if self.boxes.len() == 1 { String::new() } else { format!(" for order {}", read_no(&b.no)) };
            if !b.note.is_empty() {
                all.push(format!("Note{}: {}", if for_.is_empty() { " on the order".into() } else { for_.clone() }, one(&b.note)));
            }
            for t in b.told.iter().filter(|t| !t.note.is_empty()) {
                let part = if self.things.len() > 1 { self.things.get(t.at).map(|x| format!(" on the {}", lower(&x.called()))).unwrap_or_default() } else { String::new() };
                all.push(format!("Note{part}{for_}: {}", one(&t.note)));
            }
        }
        if many > 5 {
            all.push(format!("{} more boxes have a note, on the screen.", upper(&count(many as i64 - 5))));
        }
        // What buyers write is only ever shown.
        all.push(self.wrote());
        all.retain(|t| !t.is_empty());
        if all.is_empty() { "There's no note on this one.".into() } else { all.join(" ") }
    }
    /// The notes, when the group comes up.
    fn heed(&self, words: u8) -> String {
        if words <= 1 {
            let any = !self.careful(false).is_empty() || !self.noted().is_empty();
            return if any { "Note on this one.".into() } else { String::new() };
        }
        [self.careful(false), self.noted()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ")
    }
    /// Somebody who packs by ear would never see a message, so it is said that there is one.
    fn wrote(&self) -> String {
        match self.boxes.iter().filter(|b| b.wrote).count() {
            0 => String::new(),
            1 if self.boxes.len() == 1 => "The buyer left a message.".into(),
            1 => "One buyer left a message.".into(),
            n => format!("{} buyers left a message.", upper(&count(n as i64))),
        }
    }
    /// Read out when the group comes up. `words` says how much of it, and `left` is how many orders are still to pack.
    fn script(&self, all: usize, at: usize, words: u8, left: usize, cm: bool) -> String {
        let n = self.boxes.len();
        if words <= 2 {
            let what = if n == 1 { upper(&self.contents()) } else { format!("{}, each with {}", upper(&many(n, "box")), self.contents()) };
            let place = match (words, self.places()) {
                (1, _) => String::new(),
                (_, p) => p.strip_prefix("It's all in ").map_or(p.clone(), upper),
            };
            return [format!("{what}."), place, self.heed(words), self.carton.read(words, cm), self.wrote()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ");
        }
        let who = if n == 1 { format!("Order {}.", read_no(&self.boxes[0].no)) } else { format!("{} orders, all the same.", upper(&count(n as i64))) };
        let what = if n == 1 { upper(&self.contents()) } else { format!("In each box, {}", self.contents()) };
        // How many there are in all stands on the screen, and "Group 2." was said before, so it needs no making.
        let first = if all < 2 { String::new() } else if words >= 4 { format!("Group {} of {all}. ", at + 1) } else { format!("Group {}. ", at + 1) };
        let mut more = vec![if words >= 4 { self.numbers() } else { String::new() }, self.places(), self.heed(words), self.carton.read(words, cm)];
        if words >= 4 {
            more.push(match &self.parcel {
                Some(p) if n == 1 => format!("It weighs {}.", weight(p.ounces)),
                Some(p) => format!("Each box weighs {}.", weight(p.ounces)),
                None => "I don't know the weight yet.".into(),
            });
        }
        if words >= 5 {
            more.push(if left == n { "Nothing else is left after this.".into() } else { format!("{} left, counting this one.", upper(&many(left, "order"))) });
        }
        more.push(self.wrote());
        more.retain(|m| !m.is_empty());
        format!("{first}{who} {what}. {}", more.join(" ")).trim().to_string()
    }
}

/// Sorted so that one walk past the shelves is enough, and the biggest group comes first in each place.
pub fn stops(orders: &[Order]) -> Vec<Stop> {
    let mut out: Vec<Stop> = vec![];
    // Oldest first inside a group.
    for o in orders.iter().rev().filter(|o| o.status == "ready" && !o.packed && !o.lines.is_empty()) {
        let b = Box_ { id: o.id, no: o.no.clone(), name: o.to.name.clone(), town: [&o.to.city, &o.to.state].into_iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(", "), store: o.store.clone(), lacks: crate::serials::lacks(o), wrote: false, note: String::new(), told: vec![], due: o.due.clone(), paid: o.ship_paid };
        let labels = if o.label.state == "practice" { Labels::Practice } else { Labels::No };
        let with = |things: &[Thing]| { let (wrote, note, told) = written(o, things); Box_ { wrote, note, told, ..b.clone() } };
        if let Some(s) = out.iter_mut().find(|s| s.key == o.key && s.labels == labels) {
            let b = with(&s.things);
            s.boxes.push(b);
            continue;
        }
        let mut things: Vec<Thing> = vec![];
        for l in &o.lines {
            match things.iter_mut().find(|t| t.name == l.name && t.options == l.options && t.sku == l.sku) {
                Some(t) => t.count += l.count,
                None => things.push(Thing { name: l.name.clone(), options: l.options.clone(), sku: l.sku.clone(), count: l.count, place: l.place.clone(), part_no: l.part_no.clone(), kind: l.kind.clone(), item: l.item, inside: l.inside.clone(), care: l.care.clone(), ..Default::default() }),
            }
        }
        out.push(Stop { key: o.key.clone(), boxes: vec![with(&things)], things, parcel: o.parcel.clone(), carton: o.carton.clone(), was: None, labels, done: false, skipped: false, turn: 0 });
    }
    tell_apart(&mut out);
    let place = |s: &Stop| s.things.iter().flat_map(Thing::spots).map(|t| t.1.to_lowercase()).filter(|p| !p.is_empty()).min();
    out.sort_by_key(|s| {
        let p = place(s);
        (p.is_none(), p, std::cmp::Reverse(s.boxes.len()))
    });
    out
}

/// The same groups in another order: "big" has the biggest first, "due" what has to go out soonest, "sku" goes by
/// SKU, and "old" by what was ordered first. Anything else leaves the walk past the shelves.
fn arrange(mut all: Vec<Stop>, orders: &[Order], how: &str) -> Vec<Stop> {
    let first = |s: &Stop, f: fn(&Order) -> &String| s.boxes.iter().filter_map(|b| orders.iter().find(|o| o.id == b.id)).map(f).filter(|d| !d.is_empty()).min().cloned();
    match how {
        "big" => all.sort_by_key(|s| std::cmp::Reverse(s.boxes.len())),
        "due" => all.sort_by_cached_key(|s| { let d = first(s, |o| &o.due); (d.is_none(), d) }),
        "sku" => all.sort_by_cached_key(|s| s.things.iter().map(|t| if t.sku.is_empty() { t.name.to_lowercase() } else { t.sku.to_lowercase() }).min()),
        // Whoever paid for shipping goes first, and otherwise it stays by shelf.
        "paid" => {
            let paid: HashSet<i64> = orders.iter().filter(|o| o.ship_paid > 0).map(|o| o.id).collect();
            all.sort_by_key(|s| !s.boxes.iter().any(|b| paid.contains(&b.id)));
        }
        "old" => all.sort_by_cached_key(|s| { let d = first(s, |o| &o.placed); (d.is_none(), d) }),
        _ => {}
    }
    all
}

impl Run {
    pub fn sorted(orders: &[Order], how: &str) -> Run {
        let r = Run::new(orders);
        Run { stops: arrange(r.stops, orders, how), ..r }
    }

    pub fn new(orders: &[Order]) -> Run {
        Run { stops: stops(orders), known: orders.iter().filter(|o| o.status == "ready" && !o.packed).map(|o| o.id).collect(), whole: true, ..Default::default() }
    }

    pub fn now(&self) -> Option<&Stop> {
        (self.mode != Mode::Finished).then(|| self.stops.get(self.at)).flatten()
    }

    /// Words from the names of what is being packed, so that talk about them counts as talk about the work.
    pub fn names(&self) -> Vec<String> {
        let all: HashSet<String> = self.stops.iter().flat_map(|s| &s.things).map(|t| (&t.name, &t.kind, &t.part_no)).chain(self.waiting.iter().flat_map(|o| &o.lines).map(|l| (&l.name, &l.kind, &l.part_no))).flat_map(|t| plain(&format!("{} {} {}", t.0, t.1, t.2)).split(' ').filter(|w| w.len() > 3).map(String::from).collect::<Vec<_>>()).collect();
        all.into_iter().collect()
    }

    /// What to listen for: the names as they are said, what sort of part it is, and part numbers.
    pub fn hot(&self) -> Vec<String> {
        let mut all: Vec<String> = vec![];
        for (name, kind, part_no) in self.stops.iter().flat_map(|s| &s.things).map(|t| (&t.name, &t.kind, &t.part_no)).chain(self.waiting.iter().flat_map(|o| &o.lines).map(|l| (&l.name, &l.kind, &l.part_no))) {
            for w in [short(name), short(kind), part_no.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_uppercase()] {
                if !w.is_empty() && !all.iter().any(|a| a.eq_ignore_ascii_case(&w)) {
                    all.push(w);
                }
            }
        }
        all
    }

    fn script(&self, n: usize) -> String {
        let left = self.stops.iter().filter(|s| !s.done).map(|s| s.boxes.len()).sum();
        self.stops[n].script(self.stops.len(), n, self.much(), left, self.cm)
    }

    fn much(&self) -> u8 {
        if self.words == 0 { 3 } else { self.words }
    }

    /// The short way to say it when somebody wants few words, and otherwise the usual one.
    fn either(&self, short: &str, usual: impl Into<String>) -> String {
        if self.much() <= 2 { short.into() } else { usual.into() }
    }

    fn say(&mut self, s: impl Into<String>) -> Do {
        self.last = s.into();
        Do::Say(self.last.clone())
    }

    pub fn start(&mut self) -> Vec<Do> {
        let boxes: usize = self.stops.iter().map(|s| s.boxes.len()).sum();
        if boxes == 0 {
            self.mode = Mode::Finished;
            return vec![self.say("There's nothing to pack right now.")];
        }
        let groups = self.stops.len();
        let how = if self.much() <= 2 { format!("{}.", upper(&many(boxes, "order"))) } else if groups == boxes { format!("You have {} to pack.", many(boxes, "order")) } else { format!("You have {} to pack, in {}.", many(boxes, "order"), many(groups, "group")) };
        let first = self.script(0);
        vec![self.say(format!("{how} {first}"))]
    }

    fn read(&mut self) -> Vec<Do> {
        let s = self.script(self.at);
        vec![self.say(s)]
    }

    fn go(&mut self, to: usize) -> Vec<Do> {
        self.at = to;
        self.mode = Mode::Going;
        self.only = None;
        (self.before, self.undone) = (None, false);
        self.drop_quote();
        self.read()
    }

    fn drop_quote(&mut self) {
        self.sure = None;
        self.quote = None;
        self.turn += 1;
        for s in &mut self.stops {
            if matches!(s.labels, Labels::Asking | Labels::Pricing) {
                s.labels = Labels::No;
                s.unswap();
            }
        }
    }

    /// The next group that isn't done: first the ones not seen yet, then the ones that were skipped.
    fn onward(&mut self) -> Vec<Do> {
        let open = |s: &Stop| !s.done && !s.skipped;
        let next = (self.at + 1..self.stops.len()).chain(0..self.at).find(|n| open(&self.stops[*n]));
        if let Some(n) = next {
            return self.go(n);
        }
        let left = self.stops.iter().filter(|s| !s.done).count();
        self.drop_quote();
        self.mode = Mode::Finished;
        let new = self.offer().map_or(String::new(), |o| format!(" {o}"));
        self.untold = false;
        if left == 0 {
            return vec![self.say(if new.is_empty() { self.either("All packed.", "That was the last one. Everything is packed.") } else { format!("That was the last one.{new}") })];
        }
        if self.much() <= 2 {
            return vec![self.say(format!("End of the list. {} left. Say go back.{new}", upper(&many(left, "group"))))];
        }
        vec![self.say(format!("That's the end of the list. You left {} for later. To see {} now, say go back.{new}", many(left, "group"), if left == 1 { "it" } else { "them" }))]
    }

    /// These were there before packing started, so they aren't new.
    pub fn knows(&mut self, ids: impl IntoIterator<Item = i64>) {
        self.known.extend(ids);
    }

    /// The orders on the list, whatever has become of them.
    pub fn ids(&self) -> Vec<i64> {
        self.stops.iter().flat_map(Stop::ids).collect()
    }

    /// Only a group without labels can still grow.
    fn open(s: &Stop) -> bool {
        !s.done && matches!(s.labels, Labels::No | Labels::Pricing | Labels::Asking)
    }

    /// A label that was bought for another box stays with that box.
    fn may_change(s: &Stop) -> bool {
        s.was.is_none() || Self::open(s)
    }

    /// New orders that could be added now.
    pub fn fresh(&self) -> Fresh {
        let here = self.now().filter(|s| Self::open(s)).map(|s| s.key.as_str());
        let same = self.waiting.iter().filter(|o| Some(o.key.as_str()) == here && o.label.state.is_empty()).count();
        Fresh { same, others: self.waiting.len() - same }
    }

    fn offer(&self) -> Option<String> {
        let Fresh { same, others } = self.fresh();
        let it = if same + others == 1 { "it" } else { "them" };
        match (same, others) {
            (0, 0) => None,
            (0, n) => Some(format!("{} came in. To pack {it} too, say add {it}.", upper(&many(n, "new order")))),
            (n, 0) => Some(format!("{} {} this group. To put {it} in, say add {it}.", upper(&many(n, "new order")), if n == 1 { "matches" } else { "match" })),
            (n, _) => Some(format!("{} came in, and {} {} this group. To pack them too, say add them.", upper(&many(same + others, "new order")), count(n as i64), if n == 1 { "matches" } else { "match" })),
        }
    }

    /// What is left to say about new and cancelled orders, once, and never while a price waits for its yes.
    pub fn news(&mut self) -> Option<String> {
        if self.mode == Mode::Paused || self.now().is_some_and(|s| matches!(s.labels, Labels::Pricing | Labels::Asking | Labels::Buying)) {
            return None;
        }
        let mut all = std::mem::take(&mut self.news);
        // With the fewest words, new orders are only shown on the screen. Cancelled ones are always named.
        if std::mem::take(&mut self.untold) && self.much() > 1 {
            all.extend(self.offer());
        }
        (!all.is_empty()).then(|| all.join(" "))
    }

    /// Orders may have changed while packing went on. `all` holds every order that is ready to pack and every one on this
    /// list, newest first. New ones are only offered. Ones that are cancelled, on hold or gone leave the list.
    pub fn arrived(&mut self, all: &[Order]) -> Vec<Do> {
        let is: HashMap<i64, &Order> = all.iter().map(|o| (o.id, o)).collect();
        let was = self.now().map(|s| s.ids());
        let mut cancelled = vec![];
        for s in self.stops.iter_mut().filter(|s| s.labels != Labels::Buying) {
            let (labelled, done, key) = (s.has_labels(), s.done, s.key.clone());
            s.boxes.retain(|b| {
                let stays = is.get(&b.id).is_some_and(|o| match o.status.as_str() {
                    "ready" => labelled || done || o.key == key,
                    "shipped" => labelled || done,
                    "cancelled" => {
                        cancelled.push(read_no(&b.no));
                        false
                    }
                    _ => false,
                });
                if !stays {
                    self.known.remove(&b.id);
                }
                stays
            });
            // The box for them may be another one by now.
            if let Some(o) = s.boxes.iter().find_map(|b| is.get(&b.id)).filter(|o| o.key == s.key && o.carton.long > 0.0) {
                *s.was.as_mut().unwrap_or(&mut s.carton) = o.carton.clone();
            }
            // Notes that were written meanwhile, on the orders and on the products.
            for b in &mut s.boxes {
                let Some(o) = is.get(&b.id) else { continue };
                (b.wrote, b.note, b.told) = written(o, &s.things);
                b.due.clone_from(&o.due);
                b.paid = o.ship_paid;
                for l in o.lines.iter().filter(|l| l.item != 0) {
                    for t in s.things.iter_mut().filter(|t| t.item == l.item) {
                        t.care.clone_from(&l.care);
                        for p in &mut t.inside {
                            if let Some(i) = l.inside.iter().find(|i| i.item == p.item) {
                                p.care.clone_from(&i.care);
                            }
                        }
                    }
                }
            }
        }
        match &cancelled[..] {
            [] => {}
            [one] => self.news.push(format!("Order {one} was cancelled, so don't send it.")),
            all => self.news.push(format!("{} were cancelled, so don't send them: {}.", upper(&many(all.len(), "order")), list(all))),
        }
        let mut out = vec![];
        if self.now().map(|s| s.ids()) != was {
            // A price for a box that is gone no longer counts.
            self.drop_quote();
        }
        if self.stops.iter().any(|s| s.boxes.is_empty()) {
            let here = self.stops.get(self.at).is_some_and(|s| s.boxes.is_empty());
            let before = self.stops.iter().take(self.at).filter(|s| s.boxes.is_empty()).count();
            self.stops.retain(|s| !s.boxes.is_empty());
            self.at = (self.at - before).min(self.stops.len().saturating_sub(1));
            if self.stops.is_empty() {
                self.mode = Mode::Finished;
            } else if here && self.mode != Mode::Finished {
                let open = (self.at..self.stops.len()).chain(0..self.at).find(|n| !self.stops[*n].done && !self.stops[*n].skipped);
                out = match (open, self.mode) {
                    (Some(n), Mode::Paused) => {
                        self.at = n;
                        vec![]
                    }
                    (Some(n), _) => self.go(n),
                    (None, _) => self.onward(),
                };
            }
        }
        let on: HashSet<i64> = self.ids().into_iter().collect();
        let had = !self.waiting.is_empty();
        self.waiting = all.iter().filter(|o| o.status == "ready" && !o.packed && !o.lines.is_empty() && !on.contains(&o.id) && !self.known.contains(&o.id) && (self.whole || self.stops.iter().any(|s| Self::open(s) && s.key == o.key))).cloned().collect();
        // One offer is enough, however many more come in before it is answered.
        self.untold = !self.waiting.is_empty() && (self.untold || !had);
        // The cancelled ones first, and then what to do now.
        if !self.news.is_empty() && !out.is_empty() {
            if let Some(n) = self.news() {
                out.insert(0, Do::Say(n));
            }
        }
        out
    }

    /// This group is packed. Its turn says that it is the last one.
    fn finish(&mut self, n: usize) {
        let turn = self.stops.iter().map(|s| s.turn).max().unwrap_or(0) + 1;
        (self.stops[n].done, self.stops[n].turn) = (true, turn);
    }

    /// Whether parts are said by their short names.
    pub fn by_nick(&mut self, on: bool) {
        self.nicks = on;
        self.stops.iter_mut().flat_map(|s| &mut s.things).for_each(|t| t.by_nick = on);
    }

    /// Puts the new orders on the list: into a group with the same things that has no labels yet, or else at the end.
    fn add(&mut self) -> Vec<Do> {
        let new = stops(&std::mem::take(&mut self.waiting));
        self.untold = false;
        let going = self.mode == Mode::Going;
        let (mut here, mut later, mut first) = (0, 0, None);
        for s in new {
            let n = s.boxes.len();
            let fits = |x: &Stop| Self::open(x) && x.key == s.key && s.labels == Labels::No;
            let to = if going && self.stops.get(self.at).is_some_and(fits) { Some(self.at) } else { self.stops.iter().position(fits) };
            match to {
                Some(t) => {
                    if going && t == self.at {
                        // What was asked for fewer boxes isn't the price any more.
                        self.drop_quote();
                        here += n;
                    } else {
                        later += n;
                    }
                    let mut boxes = s.boxes;
                    for x in boxes.iter_mut().flat_map(|b| &mut b.told) {
                        if let Some(was) = s.things.get(x.at) {
                            x.at = place_in(&self.stops[t].things, &was.name, &was.options, &was.sku);
                        }
                    }
                    self.stops[t].boxes.extend(boxes);
                    first = first.or(Some(t));
                }
                None => {
                    first = first.or(Some(self.stops.len()));
                    self.stops.push(s);
                    later += n;
                }
            }
        }
        tell_apart(&mut self.stops);
        self.by_nick(self.nicks);
        let Some(first) = first else { return vec![] };
        if !going {
            return self.reopen(first);
        }
        let orders = |n: usize| if n == 1 { "One more order comes".to_string() } else { format!("{} more orders come", upper(&count(n as i64))) };
        let now = format!("This group has {} now.", many(self.stops[self.at].boxes.len(), "order"));
        vec![Do::Say(match (here, later) {
            (0, n) => format!("Added. {} later.", orders(n)),
            (_, 0) => format!("Added. {now}"),
            (_, n) => format!("Added. {now} {} later.", orders(n)),
        })]
    }

    pub fn command(&mut self, c: Cmd) -> Vec<Do> {
        if matches!(c, Cmd::Add | Cmd::Later) {
            if self.mode == Mode::Paused || self.waiting.is_empty() {
                return vec![];
            }
            if c == Cmd::Add {
                return self.add();
            }
            self.known.extend(std::mem::take(&mut self.waiting).iter().map(|o| o.id));
            self.untold = false;
            return vec![Do::Say("Okay. They stay under Orders.".into())];
        }
        if self.stops.is_empty() {
            return vec![];
        }
        // Nothing but its own word wakes it up again.
        if self.mode == Mode::Paused {
            return if c == Cmd::Continue {
                self.mode = Mode::Going;
                self.read()
            } else {
                vec![]
            };
        }
        if c == Cmd::Undo {
            return if self.now().is_some() && (self.before.is_some() || self.undone) { self.put_back() } else { self.command(Cmd::Back) };
        }
        let sure = self.sure.take();
        let asking = self.quote.is_some();
        let s = self.stops[self.at].clone();
        match c {
            Cmd::Pause if self.mode == Mode::Going => {
                self.drop_quote();
                self.mode = Mode::Paused;
                vec![Do::Hush, Do::Say("Paused.".into())]
            }
            Cmd::Continue if self.mode == Mode::Going => self.read(),
            Cmd::Repeat => vec![Do::Say(self.last.clone())],
            Cmd::Back => {
                if self.mode == Mode::Finished {
                    // Back to what was left for later, or to the last one.
                    let to = self.stops.iter().position(|s| !s.done).unwrap_or(self.at);
                    self.stops.iter_mut().for_each(|s| s.skipped = false);
                    return self.reopen(to);
                }
                if self.at == 0 {
                    return vec![self.say("This is the first one.")];
                }
                self.reopen(self.at - 1)
            }
            _ if self.mode == Mode::Finished => vec![],
            Cmd::Skip => {
                self.stops[self.at].skipped = true;
                self.onward()
            }
            Cmd::Next => {
                if matches!(s.labels, Labels::Buying) {
                    return vec![self.say(self.either("One moment.", "The labels are still on their way. One moment."))];
                }
                let lacks: i64 = s.boxes.iter().map(|b| b.lacks).sum();
                if (!s.has_labels() || lacks > 0) && sure != Some(Cmd::Next) {
                    self.sure = Some(Cmd::Next);
                    let what = if lacks == 1 { "a number to note is".to_string() } else { format!("{} numbers to note are", count(lacks)) };
                    // Everything that is missing at once, so that one more "next" is enough.
                    let (short, long) = match (s.has_labels(), lacks) {
                        (true, _) => (format!("{} missing.", upper(&what)), format!("{} still missing. To go on without {},", upper(&what), if lacks == 1 { "it" } else { "them" })),
                        (_, 0) => ("No labels yet.".into(), "This one has no labels yet. To go on without them,".into()),
                        _ => (format!("No labels yet, and {what} missing."), format!("This one has no labels yet, and {what} missing. To go on anyway,")),
                    };
                    if !s.has_labels() {
                        self.drop_quote();
                        self.sure = Some(Cmd::Next);
                    }
                    return vec![self.say(self.either(&format!("{short} Say next again."), format!("{long} say next again.")))];
                }
                self.finish(self.at);
                let mut out = vec![Do::Packed(s.ids(), true)];
                out.extend(self.onward());
                out
            }
            Cmd::Print => match s.labels {
                Labels::Pricing => {
                    // It was only looked up so far, and now it is wanted.
                    if std::mem::take(&mut self.look) {
                        self.hands_off = self.far;
                    }
                    vec![]
                }
                Labels::Buying => vec![],
                Labels::Asking => {
                    let q = self.quote.clone().unwrap_or_default();
                    vec![self.ask_price(&q)]
                }
                Labels::Printed | Labels::Practice if sure != Some(Cmd::Print) => {
                    self.sure = Some(Cmd::Print);
                    vec![self.say(self.either("Already printed. Say it again for another copy.", format!("{} already printed. For another copy, say print labels again.", if s.boxes.len() == 1 { "That label is" } else { "Those labels are" })))]
                }
                Labels::Printed | Labels::Practice => vec![Do::Reprint(s.ids()), self.say(self.either("Printing.", "Printing another copy."))],
                Labels::No if s.parcel.is_none() => vec![self.say(self.either("What does it weigh?", "I don't know what this box weighs. Say, for example, it weighs twelve ounces."))],
                Labels::No => {
                    self.stops[self.at].labels = Labels::Pricing;
                    (self.hands_off, self.look) = (self.far, false);
                    vec![Do::Price { key: s.key.clone(), ids: s.ids(), fast: self.fast, only: self.only, turn: self.turn }]
                }
            },
            Cmd::Buy if asking && !self.far => {
                let q = self.quote.take().unwrap();
                self.stops[self.at].labels = Labels::Buying;
                vec![Do::Buy(q)]
            }
            Cmd::Cancel if asking || s.labels == Labels::Pricing => {
                self.drop_quote();
                vec![self.say(self.either("Nothing bought.", "Okay, nothing was bought."))]
            }
            _ => vec![],
        }
    }

    /// A code was scanned, to check that the right part goes in the box. The screens look up what it is.
    pub fn scanned(&self, what: Scan, name: &str) -> Vec<Do> {
        if self.stops.is_empty() || self.mode == Mode::Finished {
            return vec![];
        }
        vec![Do::Say(match what {
            Scan::Right => "Right part.".into(),
            Scan::All => "That's everything.".into(),
            Scan::Wrong if name.is_empty() => "Stop. That's another part.".into(),
            Scan::Wrong => format!("Stop. That's another part, {}.", short(name)),
            Scan::Unknown => "I don't know that code.".into(),
            Scan::Noted if name.is_empty() => "Noted.".into(),
            Scan::Noted => format!("Noted, for {name}."),
        })]
    }

    /// A press on a group in the list. A press is as good as "continue".
    pub fn jump(&mut self, to: usize) -> Vec<Do> {
        if to < self.stops.len() { self.reopen(to) } else { vec![] }
    }

    fn reopen(&mut self, to: usize) -> Vec<Do> {
        let mut out = vec![];
        if self.stops[to].done {
            (self.stops[to].done, self.stops[to].turn) = (false, 0);
            out.push(Do::Packed(self.stops[to].ids(), false));
        }
        self.stops[to].skipped = false;
        out.extend(self.go(to));
        out
    }

    /// The other box that a price is for, or nothing when it is the one that it was before.
    fn box_words(&self, q: &Quote) -> String {
        let Some(x) = q.swaps.first() else { return String::new() };
        let what = x.to.brief(self.cm);
        if self.much() <= 2 || x.saves == 0 { format!("Use the {what}. ") } else { format!("Use the {what}, {} cheaper. ", dollars(x.saves)) }
    }

    fn ask_price(&mut self, q: &Quote) -> Do {
        let n = q.rates.len();
        let other = self.box_words(q);
        // The price and the words that buy are always said.
        if self.much() <= 2 {
            return self.say(format!("{}. {other}Say pay for the {}.", dollars(q.total), if n == 1 { "label" } else { "labels" }));
        }
        self.say(format!("{}, {} in all, with {}. {other}To buy, say pay for the {}.", upper(&many(n, "label")), dollars(q.total), q.service, if n == 1 { "label" } else { "labels" }))
    }

    /// Whether a price that was asked for then still is one for the same boxes with the same weight.
    pub fn current(&self, turn: u64) -> bool {
        self.turn == turn
    }

    fn stop_of(&mut self, key: &str, was: Labels) -> Option<usize> {
        self.stops.iter().position(|s| s.key == key && s.labels == was)
    }

    /// The answer to Do::Price. It counts for nothing when the person has moved on since.
    pub fn priced(&mut self, key: &str, answer: Result<Quote, String>) -> Vec<Do> {
        let Some(n) = self.stop_of(key, Labels::Pricing).filter(|n| *n == self.at && self.mode == Mode::Going) else { return vec![] };
        // Orders were added or left out since it was asked for, so this is a price for something else.
        if answer.as_ref().is_ok_and(|q| q.rates.iter().map(|r| r.0).collect::<HashSet<_>>() != self.stops[n].ids().into_iter().collect()) {
            return vec![];
        }
        match answer {
            Err(e) => {
                self.stops[n].labels = Labels::No;
                vec![self.say(e)]
            }
            Ok(q) if q.practice && self.look => {
                self.stops[n].labels = Labels::No;
                vec![Do::Say("These are practice labels, so they cost nothing.".into())]
            }
            Ok(q) if q.practice || q.allowed && !self.hands_off => {
                self.stops[n].labels = Labels::Buying;
                self.stops[n].goes_with(&q);
                // Nobody is asked, so it has to be said which box it is.
                let other = self.box_words(&q);
                let say = (!other.is_empty()).then(|| Do::Say(other.trim().into()));
                [Do::Buy(q)].into_iter().chain(say).collect()
            }
            Ok(q) => {
                self.stops[n].labels = Labels::Asking;
                self.stops[n].goes_with(&q);
                self.quote = Some(q.clone());
                vec![self.ask_price(&q)]
            }
        }
    }

    /// How buying went. `left` names the orders that have no label after all.
    pub fn bought(&mut self, key: &str, q: &Quote, left: &[i64], why: &str) -> Vec<Do> {
        let Some(n) = self.stop_of(key, Labels::Buying) else { return vec![] };
        let got = q.rates.len() - left.len().min(q.rates.len());
        if left.is_empty() {
            self.stops[n].labels = if q.practice { Labels::Practice } else { Labels::Printed };
            let paid = if q.practice { "practice ".into() } else { String::new() };
            if self.auto && why.is_empty() && n == self.at && self.mode == Mode::Going {
                // The next one comes right away, so this is the last chance to say it.
                let other = self.stops[n].was.as_ref().map_or(String::new(), |_| format!("That one goes in the {}. ", self.stops[n].carton.brief(self.cm)));
                let mut next = self.command(Cmd::Next);
                let says = next.iter_mut().find_map(|d| if let Do::Say(t) = d { Some(t) } else { None });
                if let Some(t) = says {
                    *t = format!("Printing. {other}{t}");
                }
                return next;
            }
            return if n != self.at { vec![] } else if self.much() <= 2 { vec![self.say("Printing.")] } else { vec![self.say(format!("Printing {}.", if got == 1 { format!("one {paid}label") } else { format!("{} {paid}labels", count(got as i64)) }))] };
        }
        // The ones that worked become a group of their own, so that printing again only touches the rest.
        let mut rest = self.stops[n].clone();
        rest.boxes.retain(|b| left.contains(&b.id));
        rest.labels = Labels::No;
        rest.unswap();
        self.stops[n].boxes.retain(|b| !left.contains(&b.id));
        if self.stops[n].boxes.is_empty() {
            self.stops[n] = rest;
        } else {
            self.stops[n].labels = Labels::Printed;
            self.stops.insert(n + 1, rest);
            if self.at > n {
                self.at += 1;
            }
        }
        let what = if got == 0 { "No labels were bought.".to_string() } else { format!("{} printed, and {} didn't go through.", upper(&many(got, "label")), count(left.len() as i64)) };
        vec![self.say(format!("{what} {why}"))]
    }

    /// Said when someone asks what one company would cost. It never touches the price that waits for a yes.
    fn would_cost(q: &Quote, c: Carrier, fast: bool, cm: bool) -> String {
        let n = q.rates.len();
        let place = |x: &Choice| x.swaps.first().map_or(String::new(), |s| format!(", in the {}", s.to.brief(cm)));
        match q.from(c, fast) {
            Some(x) if x.key == q.picked => format!("{}{}, with {}{}. That's the one I picked.", dollars(x.total), if n == 1 { "" } else { " in all" }, x.service, place(x)),
            Some(x) => format!("{}{}, with {}{}. To change to it, say use {}.", dollars(x.total), if n == 1 { "" } else { " in all" }, x.service, place(x), c.name()),
            None => format!("{} gave no price for {}.", c.name(), if n == 1 { "this one" } else { "these" }),
        }
    }

    /// The lowest price or the quickest way among all of them.
    fn first_of(q: &Quote, quick: bool, cm: bool) -> String {
        let days = |x: &Choice| x.days.unwrap_or(i64::MAX);
        let Some(x) = q.choices.iter().min_by_key(|x| if quick { (days(x), x.total) } else { (x.total, days(x)) }) else { return "Nobody gave a price.".into() };
        let when = x.days.map_or(String::new(), |d| format!(" {}.", upper(&many(d.max(0) as usize, "day"))));
        let place = x.swaps.first().map_or(String::new(), |s| format!(", in the {}", s.to.brief(cm)));
        let next = if x.key == q.picked { "That's the one I picked.".into() } else { format!("To look for it, say use the {}.", if quick { "fastest" } else { "cheapest" }) };
        format!("{}{}, with {}{place}.{when} {next}", dollars(x.total), if q.rates.len() == 1 { "" } else { " in all" }, x.service)
    }
    fn answer(&self, q: &Quote, look: Look) -> String {
        match look {
            Look::Of(c) => Self::would_cost(q, c, self.fast, self.cm),
            _ => Self::first_of(q, look == Look::Soonest, self.cm),
        }
    }

    /// The answer to Do::Compare.
    pub fn compared(&mut self, key: &str, look: impl Into<Look>, answer: Result<Quote, String>) -> Vec<Do> {
        if self.mode != Mode::Going || self.now().is_none_or(|s| s.key != key) {
            return vec![];
        }
        vec![Do::Say(match answer {
            Ok(q) if q.practice => "These are practice labels, so they cost nothing.".into(),
            Ok(q) => self.answer(&q, look.into()),
            Err(e) => e,
        })]
    }

    /// Something about this order changed, such as its address, so a price for it no longer counts.
    pub fn changed(&mut self, order: i64) {
        if self.now().is_some_and(|s| s.boxes.iter().any(|b| b.id == order)) {
            self.drop_quote();
        }
    }

    /// A serial number was noted or taken away.
    pub fn lacks(&mut self, order: i64, left: i64) {
        for b in self.stops.iter_mut().flat_map(|s| &mut s.boxes).filter(|b| b.id == order) {
            b.lacks = left;
        }
    }

    /// The weight or size changed on the screen or by voice.
    pub fn weighed(&mut self, key: &str, p: &Parcel) {
        for s in self.stops.iter_mut().filter(|s| s.key == key && Self::may_change(s)) {
            s.unswap();
            s.parcel = Some(p.clone());
            if p.long > 0.0 && p.wide > 0.0 && p.high > 0.0 && (s.carton.long, s.carton.wide, s.carton.high) != (p.long, p.wide, p.high) {
                s.carton = Carton { long: p.long, wide: p.wide, high: p.high, name: String::new(), why: String::new() };
            }
            s.carton.why = "kept".into();
        }
        self.touched(key);
    }

    /// Whatever was changed on the screen counts, and there is nothing to take back by voice any more.
    fn touched(&mut self, key: &str) {
        if self.now().is_some_and(|s| s.key == key) {
            (self.before, self.undone) = (None, false);
            self.drop_quote();
        }
    }

    /// Another box for this group.
    pub fn boxed(&mut self, key: &str, c: &Carton) {
        for s in self.stops.iter_mut().filter(|s| s.key == key && Self::may_change(s)) {
            s.was = None;
            s.carton = c.clone();
            if let Some(p) = &mut s.parcel {
                (p.long, p.wide, p.high) = (c.long, c.wide, c.high);
            }
        }
        self.touched(key);
    }

    /// What has to be said besides a new weight or box.
    fn aside(&self) -> &'static str {
        match self.now() {
            Some(s) if s.has_labels() => " The label that's printed stays as it is.",
            Some(_) if self.quote.is_some() && self.much() > 2 => " The price from before is gone.",
            _ => "",
        }
    }

    /// Somebody said another weight or another box for the group on the table.
    fn change(&mut self, a: &Ask, s: &Stop) -> Vec<Do> {
        if s.labels == Labels::Buying {
            return vec![Do::Say(self.either("One moment.", "The labels are still on their way. One moment."))];
        }
        let how = match a {
            Ask::Ounces(_) | Ask::Grams(_) => {
                let (oz, said) = match a {
                    Ask::Grams(g) => (g / 28.349523125, metric(*g)),
                    Ask::Ounces(oz) => (*oz, weight(*oz)),
                    _ => return vec![],
                };
                if oz <= 0.0 || said.is_empty() {
                    return vec![Do::Say("That can't be the weight, so I left it.".into())];
                }
                if oz > 1120.0 {
                    return vec![Do::Say("A box can weigh 70 pounds at most, so I left it.".into())];
                }
                let more = self.aside();
                return vec![Do::Weigh(s.key.clone(), oz), self.say(format!("{said}.{more}"))];
            }
            Ask::Sides => return vec![Do::Say("Say all three sides, like 14 by 10 by 6.".into())],
            Ask::Size(all, cm) => {
                let all = all.map(|n| if cm.unwrap_or(self.cm) { (n / 2.54 * 1000.0).round() / 1000.0 } else { n });
                if !all.iter().all(|n| *n > 0.0 && *n <= 108.0) {
                    return vec![Do::Say("A side can't be zero or longer than 108 inches, so I left it.".into())];
                }
                How::Size(all)
            }
            Ask::Carton(n) => How::Named(n.clone()),
            Ask::Bigger => How::Bigger,
            Ask::Smaller => How::Smaller,
            _ => How::Usual,
        };
        let c = &s.carton;
        vec![Do::Rebox { key: s.key.clone(), id: s.boxes[0].id, how, from: [c.long, c.wide, c.high] }]
    }

    /// Goes with a weight or a box that was said and is written down now.
    pub fn remember(&mut self, b: Before) {
        (self.before, self.undone) = (Some(b), false);
    }

    /// The answer to Do::Rebox. Whether the parts are known to be too big for it comes with it.
    pub fn reboxed(&mut self, key: &str, how: &How, answer: Result<(Carton, bool), String>, kept: Kept) -> Vec<Do> {
        let (c, small) = match answer {
            Ok(c) => c,
            Err(e) => return vec![Do::Say(e)],
        };
        let more = self.aside();
        self.boxed(key, &c);
        self.remember(Before { key: key.into(), weight: false, kept });
        let what = match how {
            How::Size(_) => format!("{} box", c.sides(self.cm)),
            How::Named(_) => c.brief(self.cm),
            _ if c.name.trim().is_empty() => c.brief(self.cm),
            _ => format!("{}, {}", c.brief(self.cm), c.sides(self.cm)),
        };
        vec![self.say(format!("The {what}.{}{more}", if small { " The parts may be too big for it." } else { "" }))]
    }

    fn put_back(&mut self) -> Vec<Do> {
        match self.now() {
            Some(s) if s.labels == Labels::Buying => vec![Do::Say("The labels are still on their way. One moment.".into())],
            Some(s) if self.before.as_ref().is_some_and(|b| b.key == s.key) => {
                let id = s.boxes[0].id;
                self.undone = true;
                self.before.take().map(|b| Do::PutBack(b, id)).into_iter().collect()
            }
            _ => vec![Do::Say("There's no change to take back.".into())],
        }
    }

    /// The answer to Do::PutBack: the weight and the box as they are again.
    pub fn restored(&mut self, b: &Before, parcel: Option<&Parcel>, c: &Carton) -> Vec<Do> {
        let more = self.aside();
        for s in self.stops.iter_mut().filter(|s| s.key == b.key && Self::may_change(s)) {
            (s.was, s.parcel, s.carton) = (None, parcel.cloned(), c.clone());
        }
        self.drop_quote();
        let what = match parcel {
            Some(p) if b.weight => format!("Back to {}", weight(p.ounces)),
            None if b.weight => "Okay, no weight again".into(),
            _ => format!("Back to the {}", c.brief(self.cm)),
        };
        vec![self.say(format!("{what}.{more}"))]
    }

    fn found(&mut self, hit: Option<usize>, what: &str) -> Vec<Do> {
        match hit {
            Some(n) if n == self.at => vec![Do::Say(match self.stops[n].places() { p if p.is_empty() => "That's this one, and I don't have a place for it.".into(), p => format!("That's this one. {p}") })],
            Some(n) => self.reopen(n),
            None => vec![Do::Say(format!("I don't see {what} on this list."))],
        }
    }

    pub fn ask(&mut self, a: &Ask) -> Vec<Do> {
        if self.mode == Mode::Paused || self.stops.is_empty() {
            return vec![];
        }
        let left = self.stops.iter().filter(|s| !s.done).map(|s| s.boxes.len()).sum::<usize>();
        if *a == Ask::HowMany {
            return vec![Do::Say(if left == 0 { "None. Everything is packed.".into() } else { format!("{} left, counting this one.", upper(&many(left, "order"))) })];
        }
        if *a == Ask::Help {
            return vec![Do::Say("You can say: print labels, next, skip, go back, say that again, pause, and continue. You can also ask where something is, how many are left or what the rate is, and say change the weight to two pounds, or use a bigger box.".into())];
        }
        let find = |r: &Run, ok: &dyn Fn(&Stop) -> bool| (r.at + 1..r.stops.len()).chain(0..(r.at + 1).min(r.stops.len())).find(|n| ok(&r.stops[*n]));
        match a {
            Ask::Order(d) => {
                let hit = find(self, &|s| s.boxes.iter().any(|b| b.no.chars().filter(char::is_ascii_digit).collect::<String>().ends_with(d.as_str())));
                return match hit {
                    Some(n) => self.reopen(n),
                    None => vec![Do::Say(format!("I don't see an order ending in {} on this list.", read_no(d)))],
                };
            }
            Ask::Find(w) => {
                let stem = |w: &str| w.trim_end_matches('s').to_string();
                let want: Vec<String> = plain(w).split(' ').map(stem).collect();
                let hit = find(self, &|s| s.things.iter().any(|t| { let n: Vec<String> = plain(&format!("{} {} {}", t.name, t.options, t.kind)).split(' ').map(stem).collect(); want.iter().all(|w| n.contains(w)) }));
                return self.found(hit, w);
            }
            Ask::Part(c) => {
                let ok = |n: &str| { let n = squash(n); n.starts_with(c.as_str()) || n.ends_with(c.as_str()) };
                return self.found(find(self, &|s| s.things.iter().any(|t| ok(&t.part_no) || ok(&t.sku))), "that part");
            }
            _ => {}
        }
        let Some(s) = self.now().cloned() else { return vec![] };
        match a {
            Ask::Where => vec![Do::Say(match s.places() { p if p.is_empty() => "I don't have a place for that. You can add one under Products.".into(), p => p })],
            Ask::WhatsIn => self.read(),
            Ask::Box => vec![Do::Say(match s.carton.answer(self.cm) { a if a.is_empty() => "I don't know which box it needs.".into(), a => a })],
            Ask::Note => vec![Do::Say(s.notes())],
            Ask::Who => {
                let all: Vec<String> = s.boxes.iter().take(4).map(|b| format!("{} in {}", b.name, b.town)).collect();
                let more = s.boxes.len().saturating_sub(4);
                vec![Do::Say(format!("{}{}.", list(&all), if more > 0 { format!(", and {} more", count(more as i64)) } else { String::new() }))]
            }
            Ask::Price => match self.quote.clone() {
                Some(q) => vec![self.ask_price(&q)],
                None if s.labels == Labels::Pricing => vec![],
                None if s.labels != Labels::No => vec![Do::Say("This one already has its label.".into())],
                None if s.parcel.is_none() => self.command(Cmd::Print),
                // Only the price. It waits for its yes like any other, also when Settings would allow it.
                None => {
                    self.stops[self.at].labels = Labels::Pricing;
                    (self.hands_off, self.look) = (true, true);
                    vec![Do::Price { key: s.key.clone(), ids: s.ids(), fast: self.fast, only: self.only, turn: self.turn }]
                }
            },
            Ask::Ounces(_) | Ask::Grams(_) | Ask::Size(..) | Ask::Sides | Ask::Carton(_) | Ask::Bigger | Ask::Smaller | Ask::Usual => self.change(a, &s),
            Ask::PutBack => self.put_back(),
            Ask::Again => {
                if s.has_labels() {
                    self.sure = Some(Cmd::Print);
                }
                self.command(Cmd::Print)
            }
            Ask::Weight => vec![Do::Say(match &s.parcel {
                Some(p) if s.boxes.len() == 1 => format!("{}.", weight(p.ounces)),
                Some(p) => format!("{} each.", weight(p.ounces)),
                None => "I don't know the weight yet. Say, for example, it weighs twelve ounces.".into(),
            })],
            Ask::Due => vec![Do::Say(due_in(&s.boxes.iter().map(|b| b.due.as_str()).filter(|d| !d.is_empty()).collect::<Vec<_>>(), chrono::Local::now()))],
            Ask::Paid => vec![Do::Say(s.paid())],
            Ask::Stock => vec![Do::Count(s.things.iter().map(|t| (t.item, plural(&short(&t.name)))).collect())],
            Ask::Sku => vec![Do::Say(s.said_as("SKU", |t| &t.sku))],
            Ask::PartNo => vec![Do::Say(s.said_as("part number", |t| &t.part_no))],
            Ask::Costs(_) | Ask::Least | Ask::Soonest => { let look = match a { Ask::Costs(c) => Look::Of(*c), Ask::Least => Look::Least, _ => Look::Soonest }; match self.quote.clone() {
                Some(q) => vec![Do::Say(self.answer(&q, look))],
                None if s.has_labels() => vec![Do::Say("This one already has its label.".into())],
                None if s.parcel.is_none() => vec![self.say("I don't know what this box weighs. Say, for example, it weighs twelve ounces.")],
                None => vec![Do::Compare { key: s.key.clone(), ids: s.ids(), look, turn: self.turn }],
            } },
            Ask::Use(c) => {
                if matches!(s.labels, Labels::Buying | Labels::Printed | Labels::Practice) {
                    return vec![self.say("This one already has its label.")];
                }
                if let Some(q) = self.quote.clone() {
                    // The new one waits for its own yes, whatever was allowed ahead of time.
                    let Some(q) = q.from(*c, self.fast).and_then(|x| q.with(&x.key)) else { return vec![self.say(format!("{} gave no price for {}.", c.name(), if s.boxes.len() == 1 { "this one" } else { "these" }))] };
                    self.only = Some(*c);
                    let at = self.at;
                    self.stops[at].goes_with(&q);
                    self.quote = Some(q.clone());
                    return vec![self.ask_price(&q)];
                }
                self.drop_quote();
                self.only = Some(*c);
                vec![self.say(format!("Okay, {} for {}.", c.name(), if s.boxes.len() == 1 { "this one" } else { "these" }))]
            }
            Ask::Cheapest | Ask::Fastest => {
                self.fast = *a == Ask::Fastest;
                self.only = None;
                self.drop_quote();
                let words = if self.fast { "Okay, I'll look for the fastest shipping." } else { "Okay, I'll look for the cheapest shipping." };
                vec![self.say(words)]
            }
            Ask::Hold => {
                if matches!(s.labels, Labels::Buying | Labels::Printed) {
                    return vec![self.say("This one already has labels, so it can't go on hold.")];
                }
                self.stops[self.at].done = true;
                let mut out = vec![Do::Hold(s.ids())];
                out.extend(self.onward());
                out
            }
            _ => vec![],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{db::Db, orders, words};

    #[test]
    fn notes_are_read_and_shown() {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        let mug = d.add(crate::db::Item { name: "Enamel Mug".into(), sku: "MUG-BLUE".into(), count: 9, care: "It breaks, wrap it twice".into(), ..Default::default() }, "Added").unwrap();
        let mut all = orders::sample();
        all[4].lines[0].said = "Print labels".into();
        d.take_orders("etsy", &all).unwrap();
        d.line_note(1, 0, "Enamel Mug, 12 oz", "Add the spoon").unwrap();
        d.note(3, "Call Dana Whitlock first.").unwrap();
        let now = |d: &Db| d.orders(None).unwrap();
        let mut r = Run::new(&now(&d));
        r.at = r.stops.iter().position(|s| s.boxes.len() == 4).unwrap();
        let s = r.now().unwrap().clone();
        // Nobody is left out of the group for a note. It says which box has it.
        assert_eq!(s.things[0].care, "It breaks, wrap it twice");
        let of = |id| s.boxes.iter().find(|b| b.id == id).unwrap().clone();
        assert_eq!((of(1).told, of(3).note, of(5).told[0].said.clone(), of(5).wrote, of(9).told.len()), (vec![Told { at: 0, note: "Add the spoon".into(), ..Default::default() }], "Call Dana Whitlock first.".into(), "Print labels".into(), true, 0));
        let v = serde_json::to_value(of(9)).unwrap();
        assert!(v.get("told").is_none() && v.get("note").is_none());
        // How much of it is read goes by the setting. What a buyer wrote is never read.
        let tail = "Careful: it breaks, wrap it twice. Two of these boxes have a note.";
        for (words, want) in [(1, "Note on this one."), (2, tail), (3, tail), (5, tail)] {
            r.words = words;
            let t = said(&r.read());
            assert!(t.contains(want) && t.contains("One buyer left a message.") && !t.contains("Print labels") && !t.contains("spoon"), "{words}: {t}");
            assert_eq!(t.contains("Careful"), words > 1);
        }
        let t = said(&r.ask(&Ask::Note));
        assert_eq!(t, format!("Careful: it breaks, wrap it twice. Note for order {}: Call Dana Whitlock first. Note for order {}: Add the spoon. One buyer left a message.", read_no(&of(3).no), read_no(&of(1).no)));
        // The shop's own notes on orders stay on this computer, and how to pack a part may go to an online voice.
        let hidden = crate::station::hidden(&now(&d));
        assert!(hidden.has("Add the spoon.") && hidden.has("Note on the order: Call Dana Whitlock first.") && !hidden.has("Careful: it breaks, wrap it twice."));
        // Written while it's on the table.
        d.save(crate::db::Item { care: String::new(), ..mug }).unwrap();
        d.note(3, "").unwrap();
        d.line_note(1, 0, "Enamel Mug, 12 oz", "").unwrap();
        r.arrived(&now(&d));
        assert_eq!((r.now().unwrap().things[0].care.clone(), said(&r.ask(&Ask::Note)).as_str()), (String::new(), "One buyer left a message."));
        r.at = r.stops.iter().position(|s| s.boxes.iter().any(|b| b.id == 6)).unwrap();
        assert_eq!(said(&r.ask(&Ask::Note)), "There's no note on this one.");
    }

    #[test]
    fn a_long_note_is_cut_short() {
        assert_eq!((brief("Wrap it "), brief("Wrap it!"), brief("")), ("Wrap it.".into(), "Wrap it!".into(), String::new()));
        let long = brief("Put the shelf in the long box with foam under it. Then two layers of paper on top, and tape every side of the box twice so that it holds.");
        assert_eq!(long, "Put the shelf in the long box with foam under it. There's more to it.");
        assert!(brief(&"word ".repeat(60)).ends_with("word. There's more to it."));
        let s = Stop { things: vec![Thing { name: "Glass Shelf".into(), count: 1, care: "Careful: glass.".into(), ..Default::default() }, Thing { name: "Knob".into(), count: 1, ..Default::default() }], ..stops(&run_orders()).remove(0) };
        assert_eq!(s.careful(false), "Careful with the glass Shelf: glass.");
    }
    fn run_orders() -> Vec<Order> {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        d.take_orders("sample", &orders::sample()).unwrap();
        d.orders(None).unwrap()
    }

    fn run() -> Run {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        d.take_orders("sample", &orders::sample()).unwrap();
        let mug = d.order(1).unwrap();
        d.parcel(&mug.key, &Parcel { ounces: 14.0, long: 6.0, wide: 6.0, high: 5.0 }).unwrap();
        let mut r = Run::new(&d.orders(None).unwrap());
        r.start();
        r
    }
    fn said(v: &[Do]) -> String {
        v.iter().filter_map(|d| if let Do::Say(s) = d { Some(s.clone()) } else { None }).collect::<Vec<_>>().join(" ")
    }
    fn quote(r: &Run) -> Quote {
        let ids = r.now().unwrap().ids();
        Quote { id: 1, total: 520 * ids.len() as i64, service: "USPS Ground Advantage".into(), rates: ids.into_iter().map(|i| (i, format!("r{i}"), 520)).collect(), ..Default::default() }
    }

    #[test]
    fn matching_orders_come_together() {
        let r = run();
        assert_eq!(r.stops.iter().map(|s| s.boxes.len()).collect::<Vec<_>>(), [4, 2, 2, 1]);
        assert_eq!(r.last, "You have nine orders to pack, in four groups. Group 1. Four orders, all the same. In each box, one Enamel Mug, 12 ounce, Blue. Use the 6 by 6 by 5 box.");
    }

    #[test]
    fn says_and_shows_the_other_box() {
        let mut r = run();
        let swapped = |r: &Run| { let ids = r.now().unwrap().ids(); Quote { swaps: vec![Swap { ids, to: Carton { long: 14.0, wide: 10.0, high: 6.0, why: "cheap".into(), ..Default::default() }, was: r.now().unwrap().carton.clone(), saves: 190 }], ..quote(r) } };
        let (q, key, was) = (swapped(&r), r.stops[0].key.clone(), r.stops[0].carton.clone());
        r.command(Cmd::Print);
        assert_eq!(said(&r.priced(&key, Ok(q.clone()))), "Four labels, 20 dollars and 80 cents in all, with USPS Ground Advantage. Use the 14 by 10 by 6 box, 1 dollar and 90 cents cheaper. To buy, say pay for the labels.");
        assert_eq!((r.stops[0].carton.long, said(&r.ask(&Ask::Box))), (14.0, "Use the 14 by 10 by 6 box.".into()));
        // Without a yes it is the box from before.
        r.command(Cmd::Cancel);
        assert_eq!(r.stops[0].carton, was);
        r.words = 1;
        r.command(Cmd::Print);
        assert_eq!(said(&r.priced(&key, Ok(q.clone()))), "20 dollars and 80 cents. Use the 14 by 10 by 6 box. Say pay for the labels.");
        // One of them doesn't go through. The rest is for that box, and it goes back to the usual one.
        assert_eq!(r.command(Cmd::Buy), [Do::Buy(q.clone())]);
        let one = r.stops[0].ids()[0];
        r.bought(&key, &q, &[one], "No.");
        assert_eq!((r.stops[0].carton.long, r.stops[1].carton.clone()), (14.0, was.clone()));
        // A new weight is for the ones that are left.
        r.weighed(&key, &Parcel { ounces: 9.0, long: 7.0, wide: 7.0, high: 5.0 });
        assert_eq!((r.stops[0].carton.long, r.stops[1].carton.long), (14.0, 7.0));

        // Within the limit nobody is asked, so the box is said by itself.
        let mut r = run();
        r.auto = true;
        r.command(Cmd::Print);
        let q = Quote { allowed: true, ..swapped(&r) };
        assert_eq!(r.priced(&key, Ok(q.clone())), [Do::Buy(q.clone()), Do::Say("Use the 14 by 10 by 6 box, 1 dollar and 90 cents cheaper.".into())]);
        assert!(said(&r.bought(&key, &q, &[], "")).starts_with("Printing. That one goes in the 14 by 10 by 6 box. Group 2."));
        assert_eq!(r.stops[0].carton.long, 14.0);
    }

    #[test]
    fn packs_in_the_order_that_was_picked() {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        d.take_orders("sample", &orders::sample()).unwrap();
        let mut all = d.orders(None).unwrap();
        let sizes = |r: Run| r.stops.iter().map(|s| s.boxes.len()).collect::<Vec<_>>();
        // The last group by shelf holds one box. It is due first, and nothing else has a date.
        let last = Run::sorted(&all, "").stops.last().unwrap().boxes[0].id;
        for o in &mut all {
            o.due = if o.id == last { "2026-01-02".into() } else { String::new() };
        }
        assert_eq!(sizes(Run::sorted(&all, "")), [4, 2, 2, 1]);
        assert_eq!(sizes(Run::sorted(&all, "due")), [1, 4, 2, 2]);
        assert_eq!(sizes(Run::sorted(&all, "big")), [4, 2, 2, 1]);
        assert_eq!(sizes(Run::sorted(&all, "something else")), [4, 2, 2, 1]);
        assert_eq!(sizes(Run::sorted(&all, "paid")), [4, 2, 2, 1]);
        // One that paid is enough for its group, and the rest stay by shelf.
        all.iter_mut().find(|o| o.id == last).unwrap().ship_paid = 988;
        assert_eq!(sizes(Run::sorted(&all, "paid")), [1, 4, 2, 2]);
    }

    #[test]
    fn a_rate_is_looked_up_and_never_bought() {
        let mut r = run();
        let (key, q) = (r.stops[0].key.clone(), quote(&r));
        // Settings would buy this one without asking, and still it waits.
        let v = r.ask(&Ask::Price);
        assert!(matches!(&v[..], [Do::Price { ids, .. }] if ids.len() == 4));
        assert!(r.ask(&Ask::Price).is_empty());
        let v = r.priced(&key, Ok(Quote { allowed: true, ..q.clone() }));
        assert!(said(&v).starts_with("Four labels, 20 dollars and 80 cents in all") && v.len() == 1);
        assert_eq!(r.stops[0].labels, Labels::Asking);
        // Its own words right after it count as always, and only here.
        r.far = true;
        assert!(r.command(Cmd::Buy).is_empty());
        r.far = false;
        assert!(matches!(r.command(Cmd::Buy)[..], [Do::Buy(_)]));
        assert_eq!(said(&r.ask(&Ask::Price)), "This one already has its label.");
        // A practice label prints without a yes, but not because somebody asked what it costs.
        let mut r = run();
        r.ask(&Ask::Price);
        assert_eq!(said(&r.priced(&key, Ok(Quote { practice: true, ..q.clone() }))), "These are practice labels, so they cost nothing.");
        assert_eq!(r.stops[0].labels, Labels::No);
        // Asked for while the price was on its way, it is wanted after all.
        r.ask(&Ask::Price);
        assert!(r.command(Cmd::Print).is_empty());
        assert!(matches!(r.priced(&key, Ok(Quote { practice: true, ..q.clone() }))[..], [Do::Buy(_)]));
        // Without a weight there is nothing to ask for.
        let mut r = run();
        r.stops[0].parcel = None;
        assert!(said(&r.ask(&Ask::Price)).starts_with("I don't know what this box weighs."));
    }

    #[test]
    fn a_new_weight_or_box_drops_the_price() {
        let mut r = run();
        let (key, q) = (r.stops[0].key.clone(), quote(&r));
        let turn = |v: &[Do]| if let [Do::Price { turn, .. }] = v { *turn } else { panic!() };
        let first = turn(&r.command(Cmd::Print));
        assert!(r.current(first));
        r.priced(&key, Ok(q.clone()));
        let v = r.ask(&Ask::Ounces(352.0));
        assert_eq!(v, [Do::Weigh(key.clone(), 352.0), Do::Say("22 pounds. The price from before is gone.".into())]);
        r.weighed(&key, &Parcel { ounces: 352.0, long: 6.0, wide: 6.0, high: 5.0 });
        r.remember(Before { key: key.clone(), weight: true, kept: Kept::default() });
        assert!(r.quote.is_none() && r.command(Cmd::Buy).is_empty() && r.stops[0].labels == Labels::No);
        assert_eq!(said(&r.ask(&Ask::Weight)), "22 pounds each.");
        // A price that was on its way for the old weight counts for nothing, also when a new one was asked for.
        assert!(!r.current(first) && turn(&r.command(Cmd::Print)) != first);
        r.command(Cmd::Cancel);

        // The box: it names what it did, and the price goes too.
        r.command(Cmd::Print);
        r.priced(&key, Ok(q.clone()));
        let size = Ask::Size([14.0, 10.0, 6.0], None);
        let v = r.ask(&size);
        assert_eq!(v, [Do::Rebox { key: key.clone(), id: r.stops[0].boxes[0].id, how: How::Size([14.0, 10.0, 6.0]), from: [6.0, 6.0, 5.0] }]);
        let c = |name: &str| Carton { long: 14.0, wide: 10.0, high: 6.0, name: name.into(), why: "kept".into() };
        assert_eq!(said(&r.reboxed(&key, &How::Size([14.0, 10.0, 6.0]), Ok((c("Medium"), false)), Kept::default())), "The 14 by 10 by 6 box. The price from before is gone.");
        assert!(r.command(Cmd::Buy).is_empty() && r.stops[0].parcel.as_ref().unwrap().long == 14.0);
        assert_eq!(said(&r.reboxed(&key, &How::Named("Medium".into()), Ok((c("Medium"), false)), Kept::default())), "The medium box.");
        assert_eq!(said(&r.reboxed(&key, &How::Bigger, Ok((c("Medium"), false)), Kept::default())), "The medium box, 14 by 10 by 6.");
        assert_eq!(said(&r.reboxed(&key, &How::Smaller, Ok((c(""), true)), Kept::default())), "The 14 by 10 by 6 box. The parts may be too big for it.");
        assert_eq!(said(&r.reboxed(&key, &How::Smaller, Err("You have no smaller box.".into()), Kept::default())), "You have no smaller box.");
        // Centimeters are turned into inches.
        assert!(matches!(&r.ask(&Ask::Size([25.4, 25.4, 5.08], Some(true)))[..], [Do::Rebox { how: How::Size(s), .. }] if *s == [10.0, 10.0, 2.0]));
        r.words = 1;
        assert_eq!(said(&r.ask(&Ask::Grams(1500.0))), "1.5 kilograms.");
    }

    #[test]
    fn what_cannot_be_changes_nothing() {
        let mut r = run();
        let (key, q) = (r.stops[0].key.clone(), quote(&r));
        r.command(Cmd::Print);
        r.priced(&key, Ok(q));
        for a in [Ask::Ounces(0.0), Ask::Ounces(4800.0), Ask::Grams(0.0), Ask::Grams(40000.0), Ask::Size([0.0, 4.0, 4.0], None), Ask::Size([200.0, 4.0, 4.0], None), Ask::Sides, Ask::PutBack] {
            let v = r.ask(&a);
            assert!(matches!(v[..], [Do::Say(_)]), "{a:?} is {v:?}");
        }
        assert_eq!(said(&r.ask(&Ask::Ounces(4800.0))), "A box can weigh 70 pounds at most, so I left it.");
        assert!(r.quote.is_some());
        // Not while the labels are being bought, nor in a pause.
        r.command(Cmd::Buy);
        assert!(matches!(r.ask(&Ask::Ounces(9.0))[..], [Do::Say(_)]) && matches!(r.ask(&Ask::Bigger)[..], [Do::Say(_)]));
        let mut r = run();
        r.command(Cmd::Pause);
        assert!(r.ask(&Ask::Ounces(9.0)).is_empty() && r.ask(&Ask::Price).is_empty() && r.command(Cmd::Undo).is_empty());
    }

    #[test]
    fn the_last_change_goes_back() {
        let mut r = run();
        let key = r.stops[0].key.clone();
        let old = r.stops[0].parcel.clone().unwrap();
        r.weighed(&key, &Parcel { ounces: 352.0, ..old.clone() });
        let b = Before { key: key.clone(), weight: true, kept: Kept::default() };
        r.remember(b.clone());
        assert_eq!(r.command(Cmd::Undo), [Do::PutBack(b.clone(), r.stops[0].boxes[0].id)]);
        let c = r.stops[0].carton.clone();
        assert_eq!(said(&r.restored(&b, Some(&old), &c)), "Back to 14 ounces.");
        assert_eq!(r.stops[0].parcel, Some(old.clone()));
        // Once more doesn't jump to another group.
        assert_eq!((said(&r.command(Cmd::Undo)), r.at), ("There's no change to take back.".into(), 0));
        assert_eq!(said(&r.restored(&b, None, &c)), "Okay, no weight again.");
        assert_eq!(said(&r.restored(&Before { weight: false, ..b.clone() }, None, &c)), "Back to the 6 by 6 by 5 box.");
        // What was changed on the screen since then stays.
        r.remember(b);
        r.weighed(&key, &old);
        assert!(matches!(r.ask(&Ask::PutBack)[..], [Do::Say(_)]));
        // With nothing to take back it goes to the one before, as it always did.
        r.command(Cmd::Skip);
        assert_eq!(r.at, 1);
        r.command(Cmd::Undo);
        assert_eq!(r.at, 0);
    }

    #[test]
    fn answers_what_was_asked_and_changes_nothing() {
        let mut r = run();
        r.at = r.stops.iter().position(|s| s.boxes.len() == 1).unwrap();
        let at = r.at;
        let b = &mut r.stops[at].boxes[0];
        (b.paid, b.due) = (988, (chrono::Local::now() + chrono::Duration::days(1)).to_rfc3339());
        assert_eq!((said(&r.ask(&Ask::Paid)), said(&r.ask(&Ask::Due))), ("9 dollars and 88 cents.".into(), "It is due tomorrow.".into()));
        r.stops[at].boxes[0].paid = 0;
        assert_eq!((said(&r.ask(&Ask::Paid)), said(&r.ask(&Ask::Weight))), ("Nothing, as far as the store says.".into(), "I don't know the weight yet. Say, for example, it weighs twelve ounces.".into()));
        let t = &mut r.stops[at].things;
        t.truncate(1);
        (t[0].sku, t[0].part_no) = ("AB-104".into(), String::new());
        assert_eq!((said(&r.ask(&Ask::Sku)), said(&r.ask(&Ask::PartNo))), ("A B, one zero four.".into(), "There's no part number for this part.".into()));
        assert!(matches!(&r.ask(&Ask::Stock)[..], [Do::Count(l)] if l.len() == 1));
        let n = |c: Option<i64>| ("Knobs".to_string(), c);
        assert_eq!((in_stock(&[n(Some(4))]), in_stock(&[n(Some(0))]), in_stock(&[n(Some(2)), n(None)])), ("Four in stock.".into(), "None in stock.".into(), "Two of the knobs, and I don't count the knobs.".into()));
        let now = chrono::NaiveDate::from_ymd_opt(2026, 1, 5).unwrap().and_hms_opt(12, 0, 0).unwrap().and_local_timezone(chrono::Local).unwrap();
        assert_eq!((due_in(&["2026-01-09", "2026-01-05"], now), due_in(&["2026-01-04"], now), due_in(&["2026-01-09"], now), due_in(&[], now)), ("The first one is due today.".into(), "It is late. It was due yesterday.".into(), "It is due on Friday, January 9.".into(), "The store gave no day for this one.".into()));

        // The lowest and the quickest, and nothing is picked.
        let x = |key: &str, total, days, service: &str| Choice { key: key.into(), total, days: Some(days), service: service.into(), ..Default::default() };
        let q = Quote { id: 1, total: 520, service: "USPS Ground Advantage".into(), rates: vec![(1, "r".into(), 520)], picked: "a".into(), choices: vec![x("a", 520, 4, "USPS Ground Advantage"), x("b", 1760, 2, "UPS 2nd Day Air")], ..Default::default() };
        r.stops[at].parcel = Some(Parcel { ounces: 14.0, long: 6.0, wide: 6.0, high: 5.0 });
        let key = r.stops[at].key.clone();
        assert!(matches!(&r.ask(&Ask::Soonest)[..], [Do::Compare { look: Look::Soonest, .. }]));
        assert_eq!(said(&r.compared(&key, Look::Soonest, Ok(q.clone()))), "17 dollars and 60 cents, with UPS 2nd Day Air. Two days. To look for it, say use the fastest.");
        assert_eq!(said(&r.compared(&key, Look::Least, Ok(q))), "5 dollars and 20 cents, with USPS Ground Advantage. Four days. That's the one I picked.");
        assert!(r.quote.is_none() && !r.fast);
        // A second copy without being asked twice, and only when there is a first one.
        assert!(matches!(r.ask(&Ask::Again)[..], [Do::Price { .. }]));
        r.stops[at].labels = Labels::Printed;
        assert!(matches!(r.ask(&Ask::Again)[0], Do::Reprint(_)));
    }

    #[test]
    fn nothing_is_bought_without_its_own_word() {
        let mut r = run();
        assert_eq!(r.command(Cmd::Buy), []);
        let Do::Price { key, ids, .. } = r.command(Cmd::Print).remove(0) else { panic!() };
        assert_eq!(ids.len(), 4);
        // No price yet, so there is nothing to say yes to.
        assert_eq!(r.command(Cmd::Buy), []);
        let q = quote(&r);
        assert_eq!(said(&r.priced(&key, Ok(q.clone()))), "Four labels, 20 dollars and 80 cents in all, with USPS Ground Advantage. To buy, say pay for the labels.");
        // Saying "print labels" again only reads the price again.
        assert!(r.command(Cmd::Print).iter().all(|d| matches!(d, Do::Say(_))));
        assert_eq!(r.command(Cmd::Buy), [Do::Buy(q.clone())]);
        assert_eq!(r.command(Cmd::Buy), []);
        assert_eq!(said(&r.bought(&key, &q, &[], "")), "Printing four labels.");
        assert_eq!(said(&r.command(Cmd::Print)), "Those labels are already printed. For another copy, say print labels again.");
        assert!(matches!(r.command(Cmd::Print)[0], Do::Reprint(_)));
    }

    #[test]
    fn a_phone_never_pays() {
        let (mut r, q) = (run(), quote(&run()));
        let far = |r: &mut Run, c| {
            r.far = true;
            let v = r.command(c);
            r.far = false;
            v
        };
        r.start();
        // Even what Settings allow without asking waits for a yes at the computer when a phone asked.
        let key = r.now().unwrap().key.clone();
        assert!(matches!(far(&mut r, Cmd::Print)[..], [Do::Price { .. }]));
        assert!(said(&r.priced(&key, Ok(Quote { allowed: true, ..q.clone() }))).contains("say pay for the labels"));
        assert!(far(&mut r, Cmd::Buy).is_empty());
        assert_eq!(r.stops[0].labels, Labels::Asking);
        assert!(matches!(r.command(Cmd::Buy)[..], [Do::Buy(_)]));
        // Practice labels cost nothing, and at the computer the limits count as before.
        let mut r = run();
        r.start();
        far(&mut r, Cmd::Print);
        assert!(matches!(r.priced(&key, Ok(Quote { practice: true, ..q.clone() }))[..], [Do::Buy(_)]));
        let mut r = run();
        r.start();
        r.command(Cmd::Print);
        assert!(matches!(r.priced(&key, Ok(Quote { allowed: true, ..q }))[..], [Do::Buy(_)]));
    }

    #[test]
    fn moving_on_takes_the_price_back() {
        for c in [Cmd::Skip, Cmd::Pause, Cmd::Cancel, Cmd::Next] {
            let mut r = run();
            let key = r.now().unwrap().key.clone();
            r.command(Cmd::Print);
            let q = quote(&r);
            r.priced(&key, Ok(q.clone()));
            r.command(c);
            assert_eq!(r.command(Cmd::Buy), [], "{c:?}");
            // A price that comes in late, after moving on, isn't one either.
            let mut r = run();
            r.command(Cmd::Print);
            r.command(Cmd::Skip);
            assert_eq!(r.priced(&key, Ok(Quote { allowed: true, ..q })), []);
        }
    }

    fn choices(r: &Run) -> Quote {
        let ids = r.now().unwrap().ids();
        let rate = |c: &str, s: &str, cents, days| crate::carriers::Rate { id: format!("{c}{cents}"), carrier: c.into(), service: s.into(), cents, days };
        let found: Vec<_> = ids.iter().map(|i| (*i, vec![rate("USPS", "Ground Advantage", 540, 4), rate("UPS", "Ground", 910, 3)])).collect();
        crate::carriers::one_box(&found, &crate::carriers::Want { prefer: Some(Carrier::Usps), up_to: 50, ..Default::default() }, &Default::default()).unwrap()
    }

    #[test]
    fn asking_about_a_carrier_never_buys() {
        let mut r = run();
        let key = r.now().unwrap().key.clone();
        // Before there is a price, it only goes and looks.
        let v = r.ask(&Ask::Costs(Carrier::Ups));
        assert!(matches!(&v[..], [Do::Compare { look: Look::Of(Carrier::Ups), .. }]));
        let q = choices(&r);
        assert_eq!(said(&r.compared(&key, Carrier::Ups, Ok(Quote { allowed: true, ..q.clone() }))), "36 dollars and 40 cents in all, with UPS Ground. To change to it, say use UPS.");
        assert!(r.quote.is_none() && r.command(Cmd::Buy).is_empty());
        r.command(Cmd::Print);
        assert!(said(&r.priced(&key, Ok(q.clone()))).contains("21 dollars and 60 cents in all, with USPS Ground Advantage."));
        assert_eq!(said(&r.ask(&Ask::Costs(Carrier::Fedex))), "FedEx gave no price for these.");
        assert!(said(&r.ask(&Ask::Costs(Carrier::Usps))).ends_with("That's the one I picked."));
        assert_eq!(r.quote.as_ref().unwrap().total, 2160);
        // Another one is read out again and waits for a yes.
        let v = r.ask(&Ask::Use(Carrier::Ups));
        assert_eq!(said(&v), "Four labels, 36 dollars and 40 cents in all, with UPS Ground. To buy, say pay for the labels.");
        assert!(v.iter().all(|d| matches!(d, Do::Say(_))));
        let Do::Buy(b) = r.command(Cmd::Buy).remove(0) else { panic!() };
        assert!((b.total, b.rates.len()) == (3640, 4) && b.rates.iter().all(|x| x.1 == "UPS910" && x.2 == 910));
        assert_eq!(said(&r.ask(&Ask::Use(Carrier::Usps))), "This one already has its label.");
    }

    #[test]
    fn a_carrier_counts_for_one_group() {
        let mut r = run();
        assert_eq!(said(&r.ask(&Ask::Use(Carrier::Ups))), "Okay, UPS for these.");
        assert!(matches!(&r.command(Cmd::Print)[..], [Do::Price { only: Some(Carrier::Ups), .. }]));
        r.command(Cmd::Skip);
        r.command(Cmd::Back);
        assert!(matches!(&r.command(Cmd::Print)[..], [Do::Price { only: None, .. }]));
        // A late answer about another group is dropped, and so is a price for an address that changed.
        let (key, q) = (r.now().unwrap().key.clone(), choices(&r));
        assert!(r.compared("other", Carrier::Ups, Ok(q.clone())).is_empty());
        r.priced(&key, Ok(q));
        r.changed(r.now().unwrap().boxes[0].id);
        assert!(r.command(Cmd::Buy).is_empty());
    }

    #[test]
    fn a_new_weight_needs_a_new_price() {
        let mut r = run();
        let key = r.now().unwrap().key.clone();
        r.command(Cmd::Print);
        let q = quote(&r);
        r.priced(&key, Ok(q));
        r.weighed(&key, &Parcel { ounces: 40.0, ..Default::default() });
        assert_eq!(r.command(Cmd::Buy), []);
        assert_eq!(r.now().unwrap().labels, Labels::No);
    }

    #[test]
    fn walks_through_the_list() {
        let mut r = run();
        assert!(said(&r.command(Cmd::Next)).contains("no labels yet"));
        // Anything in between means that it asks again.
        r.command(Cmd::Repeat);
        assert!(said(&r.command(Cmd::Next)).contains("no labels yet"));
        let v = r.command(Cmd::Next);
        assert_eq!(v[0], Do::Packed(vec![1, 3, 5, 9].into_iter().rev().collect(), true));
        assert!(said(&v).starts_with("Group 2. Two orders, all the same. In each box, one Canvas Watch Strap, 20 millimeter, Olive."), "{}", said(&v));
        assert_eq!(r.command(Cmd::Pause)[0], Do::Hush);
        for c in [Cmd::Next, Cmd::Print, Cmd::Skip, Cmd::Back] {
            assert_eq!(r.command(c), []);
        }
        assert!(said(&r.command(Cmd::Continue)).starts_with("Group 2"));
        r.command(Cmd::Skip);
        r.command(Cmd::Skip);
        let end = said(&r.command(Cmd::Skip));
        assert_eq!(end, "That's the end of the list. You left three groups for later. To see them now, say go back.");
        assert!(said(&r.command(Cmd::Back)).starts_with("Group 2"));
        assert_eq!(r.command(Cmd::Back)[0], Do::Packed(vec![9, 5, 3, 1], false));
    }

    #[test]
    fn answers_and_finds() {
        let mut r = run();
        assert_eq!(said(&r.ask(&Ask::HowMany)), "Nine orders left, counting this one.");
        assert!(said(&r.ask(&Ask::Find("brass lamps".into()))).contains("Brass Desk Lamp"));
        assert!(said(&r.ask(&Ask::Order("1046".into()))).contains("Watch Strap"));
        assert!(said(&r.ask(&Ask::Order("7777".into()))).starts_with("I don't see an order ending in 77 77"));
        assert!(said(&r.command(Cmd::Print)).contains("weighs"));
        assert!(matches!(&r.ask(&Ask::Ounces(36.0))[..], [Do::Weigh(_, oz), Do::Say(s)] if *oz == 36.0 && s == "2 pounds and 4 ounces."));
        let before = r.now().unwrap().ids();
        assert_eq!(r.ask(&Ask::Hold)[0], Do::Hold(before));
    }

    /// One group with a drain pump and a door bin.
    fn parts() -> Run {
        let line = |name: &str, kind: &str, part: &str, place: &str, item| crate::orders::Line { name: name.into(), kind: kind.into(), part_no: part.into(), sku: part.into(), count: 1, place: place.into(), item, ..Default::default() };
        let o = |id, lines: Vec<_>| Order { id, no: format!("S-{}", 1040 + id), status: "ready".into(), key: orders::key(&lines), lines, ..Default::default() };
        let pump = line("W10536347 Washer Water Pump Compatible with Whirlpool Kenmore", "Drain pump", "W10536347", "Aisle 2, bin C-01", 3);
        let bin = line("Refrigerator Door Shelf Bin WPW10321304 for Whirlpool", "Door bin", "WPW10321304", "Aisle 1, bin A-01", 1);
        Run::new(&[o(2, vec![bin.clone()]), o(1, vec![pump, bin])])
    }

    #[test]
    fn reads_places_and_part_numbers_as_asked() {
        let mut r = parts();
        r.start();
        assert!(r.last.ends_with("One Washer Water Pump, and one Refrigerator Door Shelf Bin. Washer Water Pump in Aisle 2, bin C-01. Refrigerator Door Shelf Bin in Aisle 1, bin A-01."), "{}", r.last);
        r.words = 4;
        r.start();
        assert!(r.last.contains("Shelf Bin. Washer Water Pump, part number W, one zero five three, six three four seven. Refrigerator Door Shelf Bin, part number W P W, one zero three two, one three zero four. Washer"), "{}", r.last);
        (r.words, r.at) = (1, 0);
        assert!(!said(&r.ask(&Ask::WhatsIn)).contains("bin A-01"));
        // Asked for, a place is always said.
        assert!(said(&r.ask(&Ask::Where)).contains("bin A-01"));
        assert_eq!(said(&r.command(Cmd::Skip)), "One Refrigerator Door Shelf Bin.");
        assert_eq!(spell("DC47-00019A"), "D C, four seven zero zero, zero one nine, A");
    }

    #[test]
    fn short_names_for_long_skus() {
        for (sku, want) in [
            ("2PK-NOR-341241-BELT-DRYER-4", "2PK 1241"), ("NOR-FIXKIT-DRYER-51", "FIXKIT"), ("NOR-W20190961-ICEMAKER", "0961"), ("NOR-W20195417-4PK-ROLLER", "4PK 5417"),
            ("NOR-DC97-00055G-LID", "055G"), ("NOR-KX21-SENSOR-OVEN", "KX21"), ("WP-BELT-341241", "1241"), ("WPW10321304", "1304"), ("", ""), ("KIT", "KIT"),
        ] {
            assert_eq!(nick(sku, 0), want, "{sku}");
        }
        assert_eq!([say_nick("2PK 1241"), say_nick("FIXKIT"), say_nick("0961"), say_nick("055G")], ["2 pack, 12 41", "Fixkit", "0 9 6 1", "zero five five, G"]);
        let line = |sku: &str, n| crate::orders::Line { name: format!("A long listing title {sku}"), sku: sku.into(), count: n, ..Default::default() };
        let o = |id, l| { let l = vec![l]; Order { id, no: format!("S-{id}"), status: "ready".into(), key: orders::key(&l), lines: l, ..Default::default() } };
        let all = [o(4, line("NOR-341241-BELT", 1)), o(3, line("NOR-991241-PUMP", 2)), o(2, line("NOR-FIXKIT-DRYER-51", 1)), o(1, line("NOR-FIXKIT-DRYER-38", 1))];
        let mut r = Run::sorted(&all, "sku");
        // The same ending would put the wrong part in a box.
        assert_eq!(r.stops.iter().map(|s| s.things[0].nick.as_str()).collect::<Vec<_>>(), ["341241", "991241", "FIXKIT 38", "FIXKIT 51"]);
        r.by_nick(true);
        r.start();
        assert!(r.last.contains("Three four one two, four one."), "{}", r.last);
        r.command(Cmd::Next);
        r.command(Cmd::Next);
        assert_eq!((r.stops[0].turn, r.stops[1].turn), (1, 0));
        assert!(r.last.contains("Two of nine nine one two, four one"), "{}", r.last);
        r.command(Cmd::Next);
        r.command(Cmd::Next);
        assert_eq!(r.stops[1].turn, 2);
    }

    #[test]
    fn says_as_much_as_asked() {
        let line = |name: &str, part: &str, place: &str, item| crate::orders::Line { name: name.into(), part_no: part.into(), sku: part.into(), count: 1, place: place.into(), item, ..Default::default() };
        let o = |id, lines: Vec<_>| Order { id, no: format!("S-{}", 1040 + id), status: "ready".into(), key: orders::key(&lines), lines, ..Default::default() };
        let belt = || line("Dryer Drum Belt", "341241", "Aisle 3", 1);
        let mut r = Run::new(&[o(1, vec![belt()]), o(2, vec![belt()]), o(3, vec![line("Lid Switch", "3949247V", "", 2)])]);
        r.weighed(&r.stops[0].key.clone(), &Parcel { ounces: 18.0, ..Default::default() });
        let says: Vec<String> = (1..=5).map(|n| { r.words = n; r.at = 0; r.start(); r.last.clone() }).collect();
        assert_eq!(says[0], "Three orders. Two boxes, each with one Dryer Drum Belt.");
        assert_eq!(says[1], "Three orders. Two boxes, each with one Dryer Drum Belt. Aisle 3.");
        assert_eq!(says[2], "You have three orders to pack, in two groups. Group 1. Two orders, all the same. In each box, one Dryer Drum Belt. It's all in Aisle 3.");
        assert_eq!(says[3], format!("{} Each box weighs 1 pound and 2 ounces.", says[2].replace("Group 1.", "Group 1 of 2.").replace(" It's all", " The part number is three four one two, four one. It's all")));
        assert_eq!(says[4], format!("{} Three orders left, counting this one.", says[3]));
        // The box, once more is known than the usual one.
        let small = crate::cartons::Carton { long: 9.0, wide: 6.0, high: 4.0, name: "Small".into(), why: "fits".into() };
        r.boxed(&r.stops[0].key.clone(), &small);
        (r.words, r.at) = (2, 0);
        r.start();
        assert!(r.last.ends_with("Aisle 3. Small box."), "{}", r.last);
        (r.words, r.at) = (3, 0);
        r.start();
        assert!(r.last.ends_with("It's all in Aisle 3. Use the small box."), "{}", r.last);
        assert_eq!(said(&r.ask(&Ask::Box)), "Use the small box, 9 by 6 by 4 inches.");
        // The price is always said, and so are the words that buy.
        r.words = 1;
        let q = Quote { total: 1080, service: "USPS Ground Advantage".into(), rates: vec![(1, "".into(), 540), (2, "".into(), 540)], ..Default::default() };
        assert!(matches!(&r.ask_price(&q), Do::Say(s) if s.contains("10") && s.ends_with("Say pay for the labels.")));
        assert_eq!(said(&r.ask(&Ask::Ounces(12.0))), "12 ounces.");
    }

    #[test]
    fn finds_by_kind_and_part_number() {
        let mut r = parts();
        r.at = 1;
        assert!(said(&r.ask(&Ask::Find("drain pump".into()))).contains("Washer Water Pump"));
        r.at = 1;
        assert!(said(&r.ask(&Ask::Part("w10536347".into()))).contains("Washer Water Pump"));
        assert!(said(&r.ask(&Ask::Part("6347".into()))).starts_with("That's this one."));
        assert_eq!(said(&r.ask(&Ask::Part("279838".into()))), "I don't see that part on this list.");
        assert_eq!(r.hot(), ["Washer Water Pump", "Drain pump", "W10536347", "Refrigerator Door Shelf Bin", "Door bin", "WPW10321304"]);
        assert!(r.names().contains(&"drain".to_string()) && r.names().contains(&"wpw10321304".to_string()));
    }

    /// Another order for the group with this key, the way it comes out of the database.
    fn like(r: &Run, id: i64, key: &str) -> Order {
        let t = &r.stops.iter().find(|s| s.key == key).unwrap().things;
        let lines: Vec<_> = t.iter().map(|t| crate::orders::Line { name: t.name.clone(), options: t.options.clone(), sku: t.sku.clone(), count: t.count, place: t.place.clone(), ..Default::default() }).collect();
        Order { id, no: format!("S-{}", 2000 + id), status: "ready".into(), key: orders::key(&lines), lines, ..Default::default() }
    }
    /// Everything on the list as it is, still ready.
    fn there(r: &Run) -> Vec<Order> {
        r.stops.iter().flat_map(|s| s.boxes.iter().map(|b| Order { id: b.id, no: b.no.clone(), ..like(r, 0, &s.key) })).collect()
    }
    fn new_part(id: i64) -> Order {
        let lines = vec![crate::orders::Line { name: "Dryer drum belt".into(), sku: "BELT".into(), count: 1, ..Default::default() }];
        Order { id, no: format!("S-{}", 2000 + id), status: "ready".into(), key: orders::key(&lines), lines, ..Default::default() }
    }
    fn come(r: &mut Run, all: &[Order]) -> String {
        let mut v = r.arrived(all);
        v.extend(r.news().map(Do::Say));
        said(&v)
    }

    #[test]
    fn new_orders_are_offered_once_and_added_when_asked() {
        let mut r = run();
        let same = there(&r);
        assert_eq!(come(&mut r, &same), "");
        // Saying it with nothing new does nothing.
        assert!(r.command(Cmd::Add).is_empty() && r.command(Cmd::Later).is_empty());
        let key = r.now().unwrap().key.clone();
        let mut all = vec![new_part(63), like(&r, 62, &key), like(&r, 61, &key)];
        all.extend(there(&r));
        assert_eq!(come(&mut r, &all), "Three new orders came in, and two match this group. To pack them too, say add them.");
        assert_eq!(r.fresh(), Fresh { same: 2, others: 1 });
        assert_eq!((r.stops.len(), r.now().unwrap().boxes.len()), (4, 4));
        // The same news again, and one more, isn't said again.
        all.insert(0, new_part(64));
        assert_eq!(come(&mut r, &all), "");
        assert_eq!(said(&r.command(Cmd::Add)), "Added. This group has six orders now. Two more orders come later.");
        assert_eq!((r.stops.len(), r.now().unwrap().ids().len(), r.stops[4].ids()), (5, 6, vec![63, 64]));
        assert_eq!(come(&mut r, &all), "");
        assert_eq!(r.fresh(), Fresh::default());
        // Turned down, they aren't offered again. The next ones are.
        all.insert(0, new_part(65));
        assert_eq!(come(&mut r, &all), "One new order came in. To pack it too, say add it.");
        r.command(Cmd::Later);
        assert_eq!(come(&mut r, &all), "");
        assert!(r.command(Cmd::Add).is_empty());
        all.insert(0, new_part(66));
        assert!(come(&mut r, &all).starts_with("One new order"));
    }

    #[test]
    fn a_group_with_labels_never_grows() {
        let mut r = run();
        let key = r.now().unwrap().key.clone();
        let mut all = vec![like(&r, 61, &key)];
        all.extend(there(&r));
        r.command(Cmd::Print);
        // While the price is on its way or waits for a yes, nothing is said about new orders.
        assert_eq!(come(&mut r, &all), "");
        let q = quote(&r);
        assert!(said(&r.priced(&key, Ok(q.clone()))).contains("pay for"));
        assert_eq!(come(&mut r, &all), "");
        assert_eq!(r.fresh().same, 1);
        let mut grown = r.clone();
        // Adding takes the price back, because it was for four boxes.
        assert_eq!(said(&grown.command(Cmd::Add)), "Added. This group has five orders now.");
        assert!(grown.quote.is_none() && grown.command(Cmd::Buy).is_empty());
        grown.command(Cmd::Print);
        assert!(grown.priced(&key, Ok(Quote { allowed: true, ..q.clone() })).is_empty(), "an old price for four boxes");
        assert!(matches!(grown.priced(&key, Ok(Quote { allowed: true, ..quote(&grown) }))[..], [Do::Buy(_)]));
        // With labels printed, it stands on its own at the end.
        r.command(Cmd::Buy);
        r.bought(&key, &q, &[], "");
        assert_eq!(r.fresh(), Fresh { same: 0, others: 1 });
        assert_eq!(r.news().unwrap(), "One new order came in. To pack it too, say add it.");
        assert_eq!(r.news(), None);
        assert_eq!(said(&r.command(Cmd::Add)), "Added. One more order comes later.");
        assert_eq!((r.stops[0].boxes.len(), r.stops[4].ids(), r.stops[4].labels), (4, vec![61], Labels::No));
    }

    #[test]
    fn a_phone_that_adds_still_never_pays() {
        let mut r = run();
        let key = r.now().unwrap().key.clone();
        let mut all = vec![like(&r, 61, &key)];
        all.extend(there(&r));
        come(&mut r, &all);
        r.far = true;
        assert!(r.command(Cmd::Add).iter().all(|d| matches!(d, Do::Say(_))));
        r.command(Cmd::Print);
        r.far = false;
        assert!(!matches!(r.priced(&key, Ok(Quote { allowed: true, ..quote(&r) }))[..], [Do::Buy(_)]));
    }

    #[test]
    fn only_what_matches_is_offered_for_a_few_picked_orders() {
        let mut r = run();
        r.stops.truncate(1);
        r.whole = false;
        r.knows([70]);
        let key = r.now().unwrap().key.clone();
        let mut all = vec![new_part(63), like(&r, 61, &key), like(&r, 70, &key)];
        all.extend(there(&r));
        assert_eq!(come(&mut r, &all), "One new order matches this group. To put it in, say add it.");
    }

    #[test]
    fn new_orders_are_named_at_the_end_too() {
        let mut r = run();
        r.stops.truncate(1);
        let mut all = vec![new_part(63)];
        all.extend(there(&r));
        come(&mut r, &all);
        r.command(Cmd::Next);
        assert_eq!(said(&r.command(Cmd::Next)), "That was the last one. One new order came in. To pack it too, say add it.");
        assert!(said(&r.command(Cmd::Add)).starts_with("Group 2. Order"));
        assert_eq!(r.mode, Mode::Going);
        // With nothing to pack at the start, the first order can still be added.
        let mut r = Run::new(&[]);
        r.start();
        assert_eq!(come(&mut r, &[new_part(63)]), "One new order came in. To pack it too, say add it.");
        r.command(Cmd::Add);
        assert_eq!((r.mode, r.now().unwrap().ids()), (Mode::Going, vec![63]));
    }

    #[test]
    fn cancelled_orders_leave_the_list() {
        let mut r = run();
        let key = r.now().unwrap().key.clone();
        r.command(Cmd::Print);
        let q = quote(&r);
        r.priced(&key, Ok(q));
        let mut all = there(&r);
        let mine = r.now().unwrap().ids();
        all.iter_mut().find(|o| o.id == mine[0]).unwrap().status = "cancelled".into();
        assert!(come(&mut r, &all).ends_with("was cancelled, so don't send it."));
        // The price was for one box more.
        assert_eq!((r.now().unwrap().boxes.len(), r.now().unwrap().labels), (3, Labels::No));
        assert!(r.command(Cmd::Buy).is_empty());
        assert_eq!(come(&mut r, &all), "");
        // On hold, or gone altogether: no word about it, and the next group is read out.
        let mine = r.now().unwrap().ids();
        for o in all.iter_mut().filter(|o| mine.contains(&o.id)) {
            o.status = "hold".into();
        }
        let next = come(&mut r, &all);
        assert!(next.starts_with("Group 1. Two orders"), "{next}");
        // Taken off hold, they are new again.
        all.iter_mut().for_each(|o| if o.status == "hold" { o.status = "ready".into() });
        assert!(come(&mut r, &all).starts_with("Three new orders came in."));
        assert_eq!(come(&mut r, &[]), "");
        assert!(r.stops.is_empty() && r.mode == Mode::Finished && r.command(Cmd::Next).is_empty());
    }

    #[test]
    fn being_paused_or_busy_keeps_the_news_for_later() {
        let mut r = run();
        let mut all = vec![new_part(63)];
        all.extend(there(&r));
        r.command(Cmd::Pause);
        assert_eq!(come(&mut r, &all), "");
        assert!(r.command(Cmd::Add).is_empty());
        r.command(Cmd::Continue);
        assert!(r.news().unwrap().starts_with("One new order"));
        // A bought label means shipped, and that is no reason to leave the list.
        let mut r = run();
        r.stops[0].labels = Labels::Printed;
        let mut all = there(&r);
        all.iter_mut().filter(|o| r.stops[0].ids().contains(&o.id)).for_each(|o| o.status = "shipped".into());
        assert_eq!(come(&mut r, &all), "");
        assert_eq!(r.stops[0].boxes.len(), 4);
        r.stops[1].labels = Labels::Buying;
        all.iter_mut().for_each(|o| o.status = "cancelled".into());
        come(&mut r, &all);
        assert_eq!(r.stops.len(), 1, "what is being bought right now stays until that is over");
    }

    #[test]
    fn more_than_one_is_said_that_way() {
        for (one, more) in [
            ("Refrigerator Door Shelf Bin", "Refrigerator Door Shelf Bins"), ("Washer drain pump", "Washer drain pumps"), ("Drum Belt 120V", "Drum Belts 120V"), ("Dryer thermal fuse", "Dryer thermal fuses"),
            ("Washer lid switch", "Washer lid switches"), ("Dryer heating element kit", "Dryer heating element kits"), ("Dryer heating element, 5300 watt", "Dryer heating elements, 5300 watt"), ("Washer drain pump and motor", "Washer drain pumps and motors"),
            ("Enamel Mug, 12 ounce", "Enamel Mugs, 12 ounce"), ("Playing Cards, National Parks", "Playing Cards, National Parks"), ("Dishwasher Wheels", "Dishwasher Wheels"), ("Tray for Ice", "Trays for Ice"), ("Door Shelf", "Door Shelves"),
            ("Control Board Assembly", "Control Board Assemblies"), ("Oven Knob Black", "Oven Knobs Black"), ("Drain Pump Whirlpool", "Drain Pumps Whirlpool"), ("DRAIN HOSE", "DRAIN HOSES"), ("LID SWITCH", "LID SWITCHES"), ("Leveling Foot", "Leveling Feet"),
            ("Leveling Feet", "Leveling Feet"), ("Light Lens", "Light Lenses"), ("Touch-up Paint Brush", "Touch-up Paint Brushes"), ("Mounting Hardware", "Mounting Hardware"), ("Set of Racks", "Sets of Racks"), ("279838", "279838"), ("Drying Rack Relay", "Drying Rack Relays"), ("Fuse Box", "Fuse Boxes"), ("Door Glass", "Door Glasses"), ("", ""),
        ] {
            assert_eq!(plural(one), more);
        }
        let mut r = parts();
        r.stops[0].things[1].count = 2;
        r.start();
        assert!(r.last.contains("One Washer Water Pump, and two Refrigerator Door Shelf Bins. Washer Water Pump in Aisle 2, bin C-01. Refrigerator Door Shelf Bins in Aisle 1"), "{}", r.last);
    }

    #[test]
    fn after_the_label_the_next_one_comes_by_itself() {
        let quote = |r: &Run| Quote { rates: r.stops[r.at].ids().into_iter().map(|id| (id, String::new(), 5)).collect(), ..Default::default() };
        for auto in [false, true] {
            let mut r = run();
            r.auto = auto;
            r.start();
            let (key, q) = (r.stops[0].key.clone(), quote(&r));
            r.stops[0].labels = Labels::Buying;
            let says = said(&r.bought(&key, &q, &[], ""));
            assert_eq!((r.at, r.stops[0].done, r.stops[0].turn), if auto { (1, true, 1) } else { (0, false, 0) });
            assert!(says.starts_with("Printing"), "{says}");
            assert_eq!(says.contains("Group 2"), auto, "{says}");
            // Bought, but the printer said no: it stays.
            let (at, key, q) = (r.at, r.stops[r.at].key.clone(), quote(&r));
            r.stops[at].labels = Labels::Buying;
            r.bought(&key, &q, &[], "They didn't print.");
            assert_eq!((r.at, r.stops[at].done), (at, false));
            // One that didn't go through stays on the table.
            let (key, q, id) = (r.stops[r.at].key.clone(), quote(&r), r.stops[r.at].ids()[0]);
            let at = r.at;
            r.stops[at].labels = Labels::Buying;
            r.bought(&key, &q, &[id], "The address is wrong.");
            assert_eq!((r.at, r.stops[at].done), (at, false));
        }
    }

    #[test]
    fn a_scan_says_whether_it_is_right() {
        let mut r = run();
        assert_eq!(said(&r.scanned(Scan::Right, "")), "Right part.");
        assert_eq!(said(&r.scanned(Scan::Wrong, "Washer drain pump (fits W10536347)")), "Stop. That's another part, Washer drain pump.");
        assert_eq!(said(&r.scanned(Scan::Unknown, "")), "I don't know that code.");
        r.mode = Mode::Finished;
        assert_eq!(r.scanned(Scan::Wrong, "Belt"), vec![]);
    }

    #[test]
    fn asks_once_for_a_missing_serial_number() {
        let mut r = Run::new(&[]);
        let o: Vec<Order> = (1..=2).map(|id| Order { id, status: "ready".into(), key: "k".into(), label: crate::orders::Label { state: "practice".into(), ..Default::default() }, lines: vec![crate::orders::Line { name: "Pump".into(), item: 7, count: 2, serials: true, ..Default::default() }], ..Default::default() }).collect();
        r.stops = stops(&o);
        r.mode = Mode::Going;
        assert_eq!(said(&r.command(Cmd::Next)), "Four numbers to note are still missing. To go on without them, say next again.");
        r.lacks(1, 0);
        r.lacks(2, 1);
        assert_eq!(said(&r.command(Cmd::Repeat)), "Four numbers to note are still missing. To go on without them, say next again.");
        assert_eq!(said(&r.command(Cmd::Next)), "A number to note is still missing. To go on without it, say next again.");
        assert!(matches!(r.command(Cmd::Next)[0], Do::Packed(..)));
        r.at = 0;
        r.mode = Mode::Going;
        r.stops[0].labels = Labels::No;
        assert_eq!(said(&r.command(Cmd::Next)), "This one has no labels yet, and a number to note is missing. To go on anyway, say next again.");
    }

    #[test]
    fn names_stay_short() {
        for (long, want) in [("Dryer Heating Element Kit 279838 for Whirlpool, Kenmore", "Dryer Heating Element Kit"), ("279838", "279838"), ("Tray for Ice", "Tray for Ice"), ("Enamel Mug, 12 oz", "Enamel Mug, 12 ounce"), ("WP3392519 Thermal Fuse Replaces 3388651", "Thermal Fuse"), ("Drum Belt 120V", "Drum Belt 120V")] {
            assert_eq!(short(long), want);
        }
    }

    #[test]
    fn a_purchase_that_half_worked_is_split() {
        let mut r = run();
        let key = r.now().unwrap().key.clone();
        r.command(Cmd::Print);
        let q = quote(&r);
        r.priced(&key, Ok(q.clone()));
        r.command(Cmd::Buy);
        let bad = q.rates[3].0;
        assert_eq!(said(&r.bought(&key, &q, &[bad], "The address isn't right.")), "Three labels printed, and one didn't go through. The address isn't right.");
        assert_eq!((r.stops[0].boxes.len(), r.stops[0].labels, r.stops[1].ids(), r.stops[1].labels), (3, Labels::Printed, vec![bad], Labels::No));
    }

    /// If the speakers are heard by the microphone, nothing that the app says may work as a command.
    #[test]
    fn its_own_words_are_never_a_command() {
        let mut r = run();
        let mut all = vec![r.last.clone()];
        let key = r.now().unwrap().key.clone();
        for c in [Cmd::Next, Cmd::Print] {
            all.push(said(&r.command(c)));
        }
        let q = quote(&r);
        all.push(said(&r.priced(&key, Ok(q.clone()))));
        r.command(Cmd::Buy);
        all.push(said(&r.bought(&key, &q, &[], "")));
        all.push(said(&r.command(Cmd::Print)));
        for a in [Ask::HowMany, Ask::Help, Ask::Who, Ask::Where, Ask::Ounces(3.0), Ask::Fastest, Ask::Use(Carrier::Ups)] {
            all.push(said(&r.ask(&a)));
        }
        for c in Carrier::ALL {
            all.push(Run::would_cost(&choices(&r), c, false, false));
        }
        for c in [Cmd::Next, Cmd::Skip, Cmd::Skip, Cmd::Skip] {
            all.push(said(&r.command(c)));
        }
        let mut r = parts();
        r.words = 4;
        r.start();
        all.push(r.last.clone());
        for a in [Ask::Part("6347".into()), Ask::Part("9999".into()), Ask::Where] {
            all.push(said(&r.ask(&a)));
        }
        let mut r = run();
        let key = r.now().unwrap().key.clone();
        for new in [vec![like(&r, 61, &key)], vec![like(&r, 62, &key), new_part(63), new_part(64)], vec![new_part(65)]] {
            let mut on = new;
            on.extend(there(&r));
            on[0].status = "ready".into();
            all.push(come(&mut r, &on));
            all.push(said(&r.command(Cmd::Add)));
            on[0].status = "cancelled".into();
            all.push(come(&mut r, &on));
        }
        assert_eq!(all.iter().filter(|a| a.contains("say add")).count(), 3);
        for s in &all {
            let w: Vec<&str> = s.split_whitespace().collect();
            for a in 0..w.len() {
                for b in a + 1..=w.len() {
                    let part = w[a..b].join(" ");
                    let left = words::without_echo(&part, s);
                    assert_eq!(words::command(&left), None, "{part} in {s}");
                }
            }
        }
    }
}
