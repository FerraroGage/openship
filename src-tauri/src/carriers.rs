//! The shipping companies: what they are called, which price to pick, and where a parcel can be looked up. No I/O here.
//!
//! A `Service` is somewhere to ask about postage: Shippo (ship.rs) and USPS itself (usps.rs). To ask another company
//! directly, such as UPS or FedEx, write one file with a `Service` in it, like usps.rs, and add it to `SERVICES`.
//! Buying stays in ship.rs, because Shippo is the only one that sells labels here. A second seller would need its own
//! `buy` and `look_up`, and its name kept next to `l_rate`, so that an unfinished purchase is cleared up at the right place.
//! docs/shipping.md says what each company asks for.

use crate::cartons::Carton;
use crate::orders::{Address, Order};
use crate::pack::Quote;
use anyhow::{bail, Result};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Carrier {
    Usps,
    Ups,
    Fedex,
    Dhl,
}

impl Carrier {
    pub const ALL: [Carrier; 4] = [Carrier::Usps, Carrier::Ups, Carrier::Fedex, Carrier::Dhl];

    pub fn name(self) -> &'static str {
        match self {
            Carrier::Usps => "USPS",
            Carrier::Ups => "UPS",
            Carrier::Fedex => "FedEx",
            Carrier::Dhl => "DHL",
        }
    }

    /// From a setting, or from what a service calls it, such as "DHL Express".
    pub fn of(name: &str) -> Option<Carrier> {
        let first = name.split([' ', '_', '-']).next()?.to_lowercase();
        Carrier::ALL.into_iter().find(|c| c.name().to_lowercase() == first)
    }

    /// Guessed from the look of a tracking number.
    pub fn of_number(number: &str) -> Option<Carrier> {
        let n = tidy(number);
        let digits = n.bytes().all(|b| b.is_ascii_digit());
        let mail = n.len() == 13 && n.ends_with("US") && n.bytes().take(2).all(|b| b.is_ascii_uppercase()) && n[2..11].bytes().all(|b| b.is_ascii_digit());
        match n.len() {
            18 if n.starts_with("1Z") => Some(Carrier::Ups),
            20..=22 | 26 | 30 | 34 if digits && (n.starts_with('9') && !n.starts_with("96") || n.starts_with("420")) => Some(Carrier::Usps),
            13 if mail => Some(Carrier::Usps),
            12 | 15 if digits => Some(Carrier::Fedex),
            20 | 22 if digits && n.starts_with("96") => Some(Carrier::Fedex),
            10 if digits => Some(Carrier::Dhl),
            _ => None,
        }
    }

    /// The company's own page about a parcel. The addresses are fixed, and only a plain number goes into them.
    pub fn page(self, number: &str) -> Option<String> {
        let n = tidy(number);
        if n.len() < 8 || n.len() > 40 {
            return None;
        }
        Some(match self {
            Carrier::Usps => format!("https://tools.usps.com/go/TrackConfirmAction?tLabels={n}"),
            Carrier::Ups => format!("https://www.ups.com/track?tracknum={n}"),
            Carrier::Fedex => format!("https://www.fedex.com/fedextrack/?trknbr={n}"),
            Carrier::Dhl => format!("https://www.dhl.com/us-en/home/tracking.html?tracking-id={n}&submit=1"),
        })
    }
}

/// A tracking number is letters and digits, whatever was typed between them.
pub fn tidy(number: &str) -> String {
    number.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_uppercase()
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rate {
    pub id: String,
    /// As the service spells it, because the stores are told the same.
    pub carrier: String,
    pub service: String,
    pub cents: i64,
    /// 99 when nobody says.
    pub days: i64,
}

pub const NOBODY_SAYS: i64 = 99;

impl Rate {
    pub fn name(&self) -> String {
        if self.service.to_lowercase().starts_with(&self.carrier.to_lowercase()) { self.service.clone() } else { format!("{} {}", self.carrier, self.service) }
    }
    fn is(&self, c: Carrier) -> bool {
        Carrier::of(&self.carrier) == Some(c)
    }
}

/// How the person wants the price picked.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Want {
    pub fast: bool,
    pub prefer: Option<Carrier>,
    /// Cents that the preferred company may cost more than another.
    pub up_to: i64,
    /// Asked for by name, so nothing else will do.
    pub only: Option<Carrier>,
    /// The speed or the company was asked for just now, so it comes before what a rule picked.
    pub said: bool,
}

/// The one to buy. The cheapest, or the quickest when that is wanted, but the preferred company as long as nothing
/// else is cheaper by more than `up_to`. Among the quickest, only others that are just as quick count.
pub fn pick<'a>(rates: &'a [Rate], w: &Want) -> Option<&'a Rate> {
    let first = w.prefer.unwrap_or(Carrier::Usps);
    let all: Vec<&Rate> = rates.iter().filter(|r| w.only.is_none_or(|c| r.is(c))).collect();
    let soonest = all.iter().map(|r| r.days).min()?;
    let fit: Vec<&Rate> = all.into_iter().filter(|r| !w.fast || r.days == soonest).collect();
    let cheapest = |v: &[&'a Rate]| v.iter().copied().min_by_key(|r| (r.cents, !r.is(first), r.days));
    let best = cheapest(&fit)?;
    let mine = w.prefer.and_then(|c| cheapest(&fit.iter().copied().filter(|r| r.is(c)).collect::<Vec<_>>()));
    Some(mine.filter(|m| m.cents <= best.cents + w.up_to.max(0)).unwrap_or(best))
}

/// What an order can be sent with when a rule or a person says so, by what is and isn't in a service's name.
/// The companies spell them in many ways, so only the words that tell them apart count. ui/rules.js has the names to show.
const BY: [(&str, Carrier, &[&str], &[&str]); 10] = [
    ("usps", Carrier::Usps, &[""], &[]),
    ("ups", Carrier::Ups, &[""], &[]),
    ("fedex", Carrier::Fedex, &[""], &[]),
    ("dhl", Carrier::Dhl, &[""], &[]),
    ("usps ground", Carrier::Usps, &["ground"], &[]),
    ("usps priority", Carrier::Usps, &["priority"], &["express"]),
    ("usps express", Carrier::Usps, &["express"], &[]),
    ("ups ground", Carrier::Ups, &["ground"], &["saver"]),
    ("ups 2", Carrier::Ups, &["2nd day"], &["a.m.", " am"]),
    ("fedex ground", Carrier::Fedex, &["ground", "home delivery"], &["economy"]),
];

pub fn known_by(by: &str) -> bool {
    matches!(by, "" | "fast" | "cheap") || BY.iter().any(|b| b.0 == by)
}

/// The cheapest one that fits `by`, or nothing when nobody offers that.
fn pick_by<'a>(rates: &'a [Rate], by: &str) -> Option<&'a Rate> {
    match by {
        "cheap" => rates.iter().min_by_key(|r| (r.cents, r.days)),
        "fast" => rates.iter().min_by_key(|r| (r.days, r.cents)),
        _ => {
            let b = BY.iter().find(|b| b.0 == by)?;
            let fits = |r: &&Rate| { let n = r.name().to_lowercase(); r.is(b.1) && b.2.iter().any(|w| n.contains(w)) && !b.3.iter().any(|w| n.contains(w)) };
            rates.iter().filter(fits).min_by_key(|r| (r.cents, r.days))
        }
    }
}

/// One way to send a whole group.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    pub key: String,
    /// usps, ups, fedex or dhl, and nothing for another one or for a mix.
    pub carrier: Option<Carrier>,
    pub service: String,
    pub total: i64,
    pub days: Option<i64>,
    pub cheapest: bool,
    pub quickest: bool,
    /// Where it takes another box than the orders would go in otherwise.
    pub swaps: Vec<Swap>,
    /// The order, the rate and what it costs.
    #[serde(skip)]
    pub rates: Vec<(i64, String, i64)>,
    /// The order, its company and its service.
    #[serde(skip)]
    pub named: Vec<(i64, String, String)>,
}

/// Another box, because these orders cost less to send in it.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Swap {
    pub ids: Vec<i64>,
    pub to: Carton,
    /// The one that they would have gone in.
    pub was: Carton,
    /// Cents less for all of them together, or 0 when there was nothing to compare with.
    pub saves: i64,
}

/// What all carriers ask for some orders in one box.
#[derive(Clone, Debug, Default)]
pub struct Offer {
    pub carton: Carton,
    pub found: Vec<(i64, Vec<Rate>)>,
}

/// Orders with the same things in them, so they all go in the same box. The first offer is for the box that they would
/// go in anyway, and every offer has all of the orders.
#[derive(Clone, Debug, Default)]
pub struct Batch {
    pub offers: Vec<Offer>,
}

type By = std::collections::HashMap<i64, String>;

/// What would be bought for these orders in one box.
struct Picks<'a> {
    each: Vec<(i64, &'a Rate)>,
    /// How many don't get what a rule or a person picked for them.
    missed: usize,
    /// Only counts for those that go the fastest way.
    days: i64,
    cents: i64,
    /// How many are free to go with the preferred company, and whether all of those do.
    free: i64,
    preferred: bool,
}

fn picks<'a>(found: &'a [(i64, Vec<Rate>)], w: &Want, by: &By) -> Option<Picks<'a>> {
    let mut p = Picks { each: vec![], missed: 0, days: 0, cents: 0, free: 0, preferred: true };
    for (order, rates) in found {
        let said = by.get(order).filter(|b| !b.is_empty() && !w.said);
        let mine = said.and_then(|b| pick_by(rates, b));
        p.missed += usize::from(said.is_some() && mine.is_none());
        let r = mine.or_else(|| pick(rates, w))?;
        if if mine.is_some() { said.is_some_and(|b| b == "fast") } else { w.fast } {
            p.days += r.days;
        }
        if mine.is_none() {
            p.free += 1;
            p.preferred &= w.prefer.is_some_and(|c| r.is(c));
        }
        p.cents += r.cents;
        p.each.push((*order, r));
    }
    Some(p)
}

/// The box that these orders cost the least in, by the same rules that pick a price. At the same price it stays the
/// first one. `None` when nobody has a price that will do.
fn lead<'a>(b: &'a Batch, w: &Want, by: &By) -> Option<(usize, Picks<'a>)> {
    let all: Vec<(usize, Picks)> = b.offers.iter().enumerate().filter_map(|(n, o)| Some((n, picks(&o.found, w, by)?))).collect();
    let best = all.iter().min_by_key(|(n, p)| (p.missed, p.days, p.cents, *n))?;
    // The preferred company may cost a little more, in whichever box.
    let (most, same) = (best.1.cents + w.up_to.max(0) * best.1.free, (best.1.missed, best.1.days));
    let near = all.iter().filter(|(_, p)| p.free > 0 && p.preferred && (p.missed, p.days) == same && p.cents <= most).min_by_key(|(n, p)| (p.cents, *n));
    let at = near.unwrap_or(best).0;
    all.into_iter().find(|(n, _)| *n == at)
}

impl Batch {
    /// Which box is ahead so far.
    pub fn ahead(&self, w: &Want, by: &By) -> usize {
        lead(self, w, by).map_or(0, |l| l.0)
    }
    /// What there is to say about another box, when it is one. `was` is what they would have cost in the first one.
    fn swap(&self, at: usize, cents: i64, was: Option<i64>) -> Option<Swap> {
        let (first, to) = (self.offers.first()?, self.offers.get(at).filter(|_| at > 0)?);
        Some(Swap { ids: to.found.iter().map(|f| f.0).collect(), to: to.carton.clone(), was: first.carton.clone(), saves: was.map_or(0, |w| (w - cents).max(0)) })
    }
    /// All of them with one service, in the box where that costs the least.
    fn with(&self, name: &str) -> Option<(Vec<(i64, &Rate)>, Option<Swap>)> {
        let sums: Vec<Option<(Vec<(i64, &Rate)>, i64)>> = self.offers.iter().map(|o| {
            let each: Option<Vec<(i64, &Rate)>> = o.found.iter().map(|(id, r)| r.iter().filter(|r| r.name() == name).min_by_key(|r| r.cents).map(|r| (*id, r))).collect();
            each.map(|e| { let sum = e.iter().map(|e| e.1.cents).sum(); (e, sum) })
        }).collect();
        let was = sums.first()?.as_ref().map(|s| s.1);
        let (at, (each, sum)) = sums.into_iter().enumerate().filter_map(|(n, s)| Some((n, s?))).min_by_key(|(n, s)| (s.1, *n))?;
        Some((each, self.swap(at, sum, was)))
    }
}

fn choice(key: String, each: &[(i64, &Rate)], swaps: Vec<Swap>) -> Choice {
    let companies: Vec<Option<Carrier>> = each.iter().map(|e| Carrier::of(&e.1.carrier)).collect();
    let days = each.iter().map(|e| e.1.days).max().filter(|d| *d < NOBODY_SAYS);
    Choice {
        key,
        carrier: companies.first().copied().flatten().filter(|c| companies.iter().all(|x| *x == Some(*c))),
        service: each.first().map(|e| e.1.name()).unwrap_or_default(),
        total: each.iter().map(|e| e.1.cents).sum(),
        days,
        swaps,
        rates: each.iter().map(|(o, r)| (*o, r.id.clone(), r.cents)).collect(),
        named: each.iter().map(|(o, r)| (*o, r.carrier.clone(), r.name())).collect(),
        ..Default::default()
    }
}

/// Every way to send these orders, the cheapest first, with one of them picked.
/// `by` has the orders that something was picked for. What was just asked for comes before it.
/// `ids` is every order once, in the order that they were asked for.
pub fn quote(batches: &[Batch], ids: &[i64], w: &Want, by: &By) -> Result<Quote> {
    let place = |each: &mut Vec<(i64, &Rate)>| each.sort_by_key(|e| ids.iter().position(|i| *i == e.0));
    let (mut best, mut swaps, mut missed) = (vec![], vec![], false);
    for b in batches {
        let Some((at, p)) = lead(b, w, by) else { bail!("{} gave no price for {}.", w.only.map_or("No carrier", Carrier::name), if ids.len() == 1 { "this one" } else { "one of these" }) };
        // What would have been bought in the first box, and not only what the same service costs there.
        swaps.extend(b.swap(at, p.cents, b.offers.first().and_then(|o| picks(&o.found, w, by)).map(|p| p.cents)));
        missed |= p.missed > 0;
        best.extend(p.each);
    }
    place(&mut best);
    // The services that every one of the orders can go with.
    let mut names: Vec<String> = batches.first().into_iter().flat_map(|b| &b.offers).filter_map(|o| o.found.first()).flat_map(|f| f.1.iter().map(Rate::name)).collect();
    names.sort();
    names.dedup();
    let mut all: Vec<Choice> = names
        .into_iter()
        .filter_map(|n| {
            let (mut each, mut swaps) = (vec![], vec![]);
            for b in batches {
                let (e, s) = b.with(&n)?;
                each.extend(e);
                swaps.extend(s);
            }
            place(&mut each);
            Some(choice(n, &each, swaps))
        })
        .collect();
    let mut picked = best.first().map(|b| b.1.name()).unwrap_or_default();
    if best.iter().any(|b| b.1.name() != picked) {
        // Different ones for different boxes, so that is a choice of its own.
        let mut mix = choice("mix".into(), &best, swaps);
        let mut companies: Vec<&str> = vec![];
        for b in &best {
            if !companies.contains(&b.1.carrier.as_str()) {
                companies.push(&b.1.carrier);
            }
        }
        mix.service = format!("{}, the best for each", companies.join(" and "));
        picked = mix.key.clone();
        all.push(mix);
    } else if let Some(c) = all.iter_mut().find(|c| c.key == picked) {
        let mine = choice(picked.clone(), &best, swaps);
        if mine.total <= c.total {
            *c = mine;
        }
    }
    let first = w.prefer.unwrap_or(Carrier::Usps);
    all.sort_by_key(|c| (c.total, c.carrier != Some(first), c.carrier != Some(Carrier::Usps), c.days.unwrap_or(NOBODY_SAYS)));
    if let Some(c) = all.first_mut() {
        c.cheapest = true;
    }
    if let Some(d) = all.iter().filter_map(|c| c.days).min() {
        if let Some(c) = all.iter_mut().find(|c| c.days == Some(d)) {
            c.quickest = true;
        }
    }
    let q = Quote { choices: all, ..Default::default() };
    q.with(&picked).map(|q| Quote { missed, ..q }).ok_or_else(|| anyhow::anyhow!("Couldn't get a price. Try again."))
}

/// Every order by itself, with only the box that it would go in.
#[cfg(test)]
pub fn one_box(found: &[(i64, Vec<Rate>)], w: &Want, by: &By) -> Result<Quote> {
    let ids: Vec<i64> = found.iter().map(|f| f.0).collect();
    quote(&found.iter().map(|f| Batch { offers: vec![Offer { found: vec![f.clone()], ..Default::default() }] }).collect::<Vec<_>>(), &ids, w, by)
}

impl Quote {
    /// The same prices with another one picked. It needs a yes of its own, so it is never allowed ahead of time.
    pub fn with(&self, key: &str) -> Option<Quote> {
        let c = self.choices.iter().find(|c| c.key == key)?;
        Some(Quote { id: 0, total: c.total, service: c.service.clone(), rates: c.rates.clone(), named: c.named.clone(), swaps: c.swaps.clone(), picked: c.key.clone(), missed: false, allowed: false, practice: false, choices: self.choices.clone() })
    }
    /// What this company would do it for: its cheapest, or its quickest when that is wanted.
    pub fn from(&self, c: Carrier, fast: bool) -> Option<&Choice> {
        self.choices.iter().filter(|x| x.carrier == Some(c)).min_by_key(|x| if fast { (x.days.unwrap_or(NOBODY_SAYS), x.total) } else { (x.total, 0) })
    }
}

/// Where a parcel is, in this app's own words.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    /// There is a label, and nobody has scanned it.
    #[default]
    Label,
    Moving,
    Out,
    Delivered,
    Problem,
}

impl Place {
    pub const ALL: [(Place, &'static str); 5] = [(Place::Label, "label"), (Place::Moving, "moving"), (Place::Out, "out"), (Place::Delivered, "delivered"), (Place::Problem, "problem")];
    pub fn word(self) -> &'static str {
        Place::ALL.iter().find(|p| p.0 == self).map_or("label", |p| p.1)
    }
    pub fn of(word: &str) -> Place {
        Place::ALL.iter().find(|p| p.1 == word).map_or(Place::Label, |p| p.0)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub state: Place,
    /// The last scan in the company's own words, then where and when it was.
    pub what: String,
    pub place: String,
    pub at: String,
    /// The day it should come, like 2026-12-31.
    pub due: String,
    /// When this app last asked, in UTC.
    pub looked: String,
}

/// Day and nothing else, from a date in any of the usual forms.
pub fn day(s: &str) -> String {
    s.get(..10).filter(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").is_ok()).unwrap_or("").to_string()
}

pub fn town(city: &str, state: &str) -> String {
    let city: Vec<String> = city.split_whitespace().map(|w| { let mut c = w.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().chain(c.flat_map(char::to_lowercase)).collect()) }).collect();
    [city.join(" "), state.trim().to_uppercase()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ")
}

/// A parcel that someone wants to know about.
#[derive(Clone, Debug, PartialEq)]
pub struct Sent {
    pub order: i64,
    pub carrier: String,
    pub number: String,
    /// Whether the label was bought here, and not typed in from somewhere else.
    pub ours: bool,
}

/// What a company thinks of an address.
#[derive(Clone, Debug, PartialEq)]
pub enum Checked {
    Fine,
    /// It would write it like this.
    Other(Address),
    /// It doesn't know it, or something is missing. In plain words.
    Unsure(String),
}

/// Somewhere to ask. Each does what it can, and says no to the rest.
pub trait Service: Sync {
    /// The name that its key is kept under.
    fn id(&self) -> &'static str;
    fn linked(&self) -> bool;
    /// What sending this order would cost.
    fn rates(&self, order: &Order, from: &Address, email: &str) -> Result<Vec<Rate>>;
    /// Whether it can say where this one is, at no cost.
    fn knows(&self, parcel: &Sent) -> bool;
    /// One answer for each, in the same order.
    fn track(&self, parcels: &[Sent]) -> Vec<Result<Track>>;
    fn check(&self, _address: &Address) -> Result<Checked> {
        bail!("There is no address check here.")
    }
}

pub const SERVICES: [&dyn Service; 2] = [&crate::ship::Shippo, &crate::usps::Usps];

#[cfg(test)]
mod tests {
    use super::*;

    pub fn rate(carrier: &str, service: &str, cents: i64, days: i64) -> Rate {
        Rate { id: format!("{carrier}-{service}-{cents}"), carrier: carrier.into(), service: service.into(), cents, days }
    }
    fn some() -> Vec<Rate> {
        vec![rate("UPS", "Ground Saver", 515, 5), rate("USPS", "Ground Advantage", 540, 4), rate("FedEx", "Home Delivery", 840, 3), rate("USPS", "Priority Mail", 895, 2), rate("UPS", "2nd Day Air", 1810, 2)]
    }
    fn picked(w: Want) -> i64 {
        pick(&some(), &w).map_or(0, |r| r.cents)
    }

    #[test]
    fn the_preferred_one_may_cost_a_little_more() {
        let w = Want { prefer: Some(Carrier::Usps), up_to: 50, ..Default::default() };
        assert_eq!(picked(w), 540);
        // Exactly that much more is still fine, and a cent past it isn't.
        assert_eq!(picked(Want { up_to: 25, ..w }), 540);
        assert_eq!(picked(Want { up_to: 24, ..w }), 515);
        assert_eq!(picked(Want { up_to: -5, ..w }), 515);
        assert_eq!(picked(Want::default()), 515);
        assert_eq!(picked(Want { prefer: Some(Carrier::Fedex), ..w }), 515);
        // One that isn't there is no reason to give up.
        assert_eq!(picked(Want { prefer: Some(Carrier::Dhl), ..w }), 515);
    }

    #[test]
    fn the_quickest_stays_the_quickest() {
        let w = Want { fast: true, prefer: Some(Carrier::Ups), up_to: 50, ..Default::default() };
        assert_eq!(picked(w), 895);
        assert_eq!(picked(Want { up_to: 1000, ..w }), 1810);
        assert_eq!(picked(Want { prefer: Some(Carrier::Fedex), ..w }), 895);
        // Without any days, the price decides.
        let v = [rate("USPS", "A", 700, NOBODY_SAYS), rate("UPS", "B", 600, NOBODY_SAYS)];
        assert_eq!(pick(&v, &Want { fast: true, ..Default::default() }).unwrap().cents, 600);
    }

    #[test]
    fn usps_comes_first_at_the_same_price() {
        let v = [rate("UPS", "Ground", 600, 2), rate("USPS", "Ground Advantage", 600, 4), rate("USPS", "Priority Mail", 600, 3)];
        assert_eq!(pick(&v, &Want::default()).unwrap().service, "Priority Mail");
        assert_eq!(pick(&v, &Want { prefer: Some(Carrier::Ups), ..Default::default() }).unwrap().service, "Ground");
        let q = one_box(&[(1, v.to_vec())], &Want::default(), &Default::default()).unwrap();
        assert_eq!(q.choices.iter().map(|c| c.service.as_str()).collect::<Vec<_>>(), ["USPS Priority Mail", "USPS Ground Advantage", "UPS Ground"]);
        assert!(q.choices[0].cheapest && !q.choices[0].quickest && q.choices[2].quickest);
    }

    #[test]
    fn a_carrier_asked_for_by_name_is_the_only_one() {
        assert_eq!(picked(Want { only: Some(Carrier::Fedex), prefer: Some(Carrier::Usps), up_to: 50, ..Default::default() }), 840);
        assert_eq!(picked(Want { only: Some(Carrier::Dhl), ..Default::default() }), 0);
        assert_eq!(one_box(&[(1, some())], &Want { only: Some(Carrier::Dhl), ..Default::default() }, &Default::default()).unwrap_err().to_string(), "DHL gave no price for this one.");
    }

    #[test]
    fn a_group_shows_what_all_of_it_can_go_with() {
        let near = vec![rate("USPS", "Ground Advantage", 540, 3), rate("UPS", "Ground", 900, 2)];
        let far = vec![rate("USPS", "Ground Advantage", 640, 5), rate("UPS", "Ground", 1100, 4), rate("DHL Express", "Worldwide", 5000, 1)];
        let q = one_box(&[(7, near.clone()), (8, far)], &Want { prefer: Some(Carrier::Usps), up_to: 50, ..Default::default() }, &Default::default()).unwrap();
        assert_eq!((q.total, q.service.as_str(), q.rates.len(), q.choices.len()), (1180, "USPS Ground Advantage", 2, 2));
        assert_eq!(q.choices[0].days, Some(5));
        // Another one takes its own rates along, and asks for its own yes.
        let u = Quote { allowed: true, ..q.clone() }.with("UPS Ground").unwrap();
        assert_eq!((u.total, u.allowed, u.rates[1].clone()), (2000, false, (8, "UPS-Ground-1100".into(), 1100)));
        assert_eq!(u.named[0], (7, "UPS".into(), "UPS Ground".into()));
        assert!(q.with("DHL Express Worldwide").is_none());
        assert_eq!((q.from(Carrier::Ups, false).unwrap().total, q.from(Carrier::Dhl, false)), (2000, None));
        // The best for each can be a mix.
        let odd = vec![rate("USPS", "Ground Advantage", 2000, 5), rate("UPS", "Ground", 1100, 4)];
        let q = one_box(&[(7, near), (8, odd)], &Want { prefer: Some(Carrier::Usps), up_to: 50, ..Default::default() }, &Default::default()).unwrap();
        assert_eq!((q.total, q.service.as_str(), q.picked.as_str(), q.choices.len()), (1640, "USPS and UPS, the best for each", "mix", 3));
        assert_eq!(q.named[1].1, "UPS");
    }

    #[test]
    fn a_name_is_said_once() {
        assert_eq!(rate("UPS", "UPS Ground", 1, 1).name(), "UPS Ground");
        assert_eq!(rate("USPS", "Priority Mail", 1, 1).name(), "USPS Priority Mail");
        assert_eq!([Carrier::of("USPS"), Carrier::of("FedEx"), Carrier::of("dhl_express"), Carrier::of("DHL eCommerce"), Carrier::of("OnTrac"), Carrier::of("")], [Some(Carrier::Usps), Some(Carrier::Fedex), Some(Carrier::Dhl), Some(Carrier::Dhl), None, None]);
    }

    #[test]
    fn pages_are_fixed_and_only_take_a_number() {
        assert_eq!(Carrier::Usps.page("9400 1000 0000 0000 0000 00").unwrap(), "https://tools.usps.com/go/TrackConfirmAction?tLabels=9400100000000000000000");
        assert_eq!(Carrier::Ups.page("1Z&x=https://evil.com/").unwrap(), "https://www.ups.com/track?tracknum=1ZXHTTPSEVILCOM");
        assert_eq!(Carrier::Fedex.page("../"), None);
        for c in Carrier::ALL {
            assert!(crate::web::https(&c.page("123456789012").unwrap()).is_some());
        }
        assert_eq!(["9400100000000000000000", "1Z999AA10123456784", "123456789012", "EA123456789US", "PREVIEW1001", "9612019000000000000000"].map(Carrier::of_number), [Some(Carrier::Usps), Some(Carrier::Ups), Some(Carrier::Fedex), Some(Carrier::Usps), None, Some(Carrier::Fedex)]);
    }

    #[test]
    fn an_order_can_have_its_own_way() {
        let r = |id: &str, carrier: &str, service: &str, cents, days| Rate { id: id.into(), carrier: carrier.into(), service: service.into(), cents, days };
        let all = vec![r("a", "USPS", "Ground Advantage", 700, 4), r("b", "USPS", "Priority Mail", 900, 2), r("c", "USPS", "Priority Mail Express", 3000, 1), r("d", "UPS", "Ground Saver", 650, 5), r("e", "UPS", "Ground", 1100, 3), r("f", "UPS", "2nd Day Air® A.M.", 2500, 2), r("g", "UPS", "2nd Day Air®", 2600, 2), r("h", "FedEx", "Home Delivery", 1200, 3)];
        let w = Want { prefer: Some(Carrier::Usps), up_to: 50, ..Default::default() };
        let got = |by: &str, w: &Want| { let q = one_box(&[(7, all.clone())], w, &[(7, by.to_string())].into()).unwrap(); (q.rates[0].1.clone(), q.missed) };
        for (by, id) in [("", "a"), ("cheap", "d"), ("fast", "c"), ("usps ground", "a"), ("usps priority", "b"), ("usps express", "c"), ("ups", "d"), ("ups ground", "e"), ("ups 2", "g"), ("fedex ground", "h")] {
            assert_eq!(got(by, &w), (id.to_string(), false), "{by}");
            assert!(known_by(by));
        }
        // Nobody offers it, so it is picked as usual, and somebody has to say yes.
        assert_eq!(got("dhl", &w), ("a".into(), true));
        // What was just asked for comes first.
        assert_eq!(got("usps ground", &Want { only: Some(Carrier::Fedex), said: true, ..w }), ("h".into(), false));
        assert!(!known_by("pigeon"));
    }
}
