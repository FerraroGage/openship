//! Practice orders, to try packing with as if a real day were going on. They are made up from the sample parts, or from
//! the person's own products. Their store is always "sample": no store is told, nothing is bought, and nothing real
//! comes off the shelf (orders.rs and station.rs see to that).

use crate::db::{Db, Item};
use crate::orders::{key, Address, FromStore, Is, Line, Order, Parcel, Samples, SAMPLES};
use crate::{say, station, App, Out};
use anyhow::{bail, Result};
use serde_json::{json, Value};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

const FIRST: [&str; 32] = ["Alma", "Barrett", "Celeste", "Dominic", "Edith", "Farid", "Greta", "Hollis", "Ines", "Jerome", "Katya", "Lamont", "Maribel", "Nolan", "Odette", "Prakash", "Quentin", "Rosalind", "Sanjay", "Tamsin", "Ulises", "Verna", "Wade", "Ximena", "Yolanda", "Zeke", "Anneke", "Bruno", "Clarice", "Desmond", "Esther", "Floyd"];
const LAST: [&str; 32] = ["Ashworth", "Bellamy", "Carver", "Dufresne", "Eastman", "Fontaine", "Garrison", "Holloway", "Ibarra", "Jessup", "Kowalski", "Lindgren", "Mercado", "Norwood", "Oakes", "Pemberton", "Quintana", "Rutledge", "Sorensen", "Thackeray", "Underhill", "Vasquez", "Whitcomb", "Yarrow", "Zimmer", "Ahmadi", "Birch", "Castellan", "Dagostino", "Ekwueme", "Farrow", "Gallo"];
const TOWNS: [(&str, &str, &str); 24] = [
    ("Bangor", "ME", "04401"), ("Concord", "NH", "03301"), ("Erie", "PA", "16501"), ("Dover", "DE", "19901"), ("Norfolk", "VA", "23510"), ("Greensboro", "NC", "27401"),
    ("Macon", "GA", "31201"), ("Mobile", "AL", "36602"), ("Jackson", "MS", "39201"), ("Lexington", "KY", "40507"), ("Dayton", "OH", "45402"), ("Muncie", "IN", "47305"),
    ("Peoria", "IL", "61602"), ("Madison", "WI", "53703"), ("Fargo", "ND", "58102"), ("Omaha", "NE", "68102"), ("Topeka", "KS", "66603"), ("Tulsa", "OK", "74103"),
    ("Waco", "TX", "76701"), ("Santa Fe", "NM", "87501"), ("Pueblo", "CO", "81003"), ("Reno", "NV", "89501"), ("Spokane", "WA", "99201"), ("Eugene", "OR", "97401"),
];
const STORES: [&str; 5] = ["ebay", "shopify", "walmart", "amazon", "etsy"];
/// More than this waiting is no practice any more, so orders that keep coming stop here.
const ENOUGH: i64 = 200;

/// Something to throw. The same start gives the same orders, which the tests need.
pub struct Dice(u64);
impl Dice {
    pub fn new(seed: u64) -> Self {
        Self(seed | 1)
    }
    fn thrown() -> Self {
        let mut b = [0; 8];
        let _ = getrandom::fill(&mut b);
        Self::new(u64::from_le_bytes(b))
    }
    fn n(&mut self, to: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 20) % to.max(1) as u64) as usize
    }
    fn of<'a, T>(&mut self, all: &'a [T]) -> &'a T {
        &all[self.n(all.len())]
    }
}

/// What is wrong with an order, for every sixth one, in turn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Odd {
    Stock,
    Address,
    /// It is cancelled a little while after it came in.
    Cancelled,
    Weight,
}
fn odd(no: i64) -> Option<Odd> {
    (no % 6 == 4).then(|| [Odd::Stock, Odd::Address, Odd::Cancelled, Odd::Weight][(no / 6 % 4) as usize])
}

fn order_no(store: &str, no: i64) -> String {
    let n = 2000 + no;
    match store {
        "ebay" => format!("00-00000-{n:05}"),
        "walmart" => format!("2{n:012}"),
        "amazon" => format!("000-0000000-{n:07}"),
        "etsy" => format!("3{n:09}"),
        _ => format!("#{n}"),
    }
}

/// `n` new orders. `have` are the practice orders that wait to be packed, because some of the new ones match those.
pub fn make(parts: &[Item], have: &[Vec<Line>], n: usize, from: i64, dice: &mut Dice) -> Vec<(FromStore, Option<Odd>)> {
    let mut have = have.to_vec();
    let line = |p: &Item, count: i64| {
        let sku = [&p.sku, &p.part_no].into_iter().find(|s| !s.is_empty()).unwrap_or(&p.no);
        Line { sku: sku.clone(), name: p.name.clone(), count, price: crate::web::cents(&p.price.clone().into()), item: p.id, ..Default::default() }
    };
    let mut out = vec![];
    for k in 0..n as i64 {
        let no = from + k;
        let odd = odd(no);
        let fine: Vec<&Item> = parts.iter().filter(|p| p.count > 0).collect();
        let mut lines = match odd {
            // One more than there is, of whatever there is the least of.
            Some(Odd::Stock) => parts.iter().min_by_key(|p| p.count).map(|p| vec![line(p, (p.count + 1).min(99))]).unwrap_or_default(),
            // Things that were never packed together, so nobody knows what the box weighs.
            Some(Odd::Weight) => {
                let mut l: Vec<Line> = vec![];
                for _ in 0..3 {
                    let p = dice.of(parts);
                    if l.iter().all(|x| x.item != p.id) {
                        l.push(line(p, 2 + dice.n(2) as i64));
                    }
                }
                l
            }
            _ if !have.is_empty() && dice.n(100) < 50 => dice.of(&have[have.len().saturating_sub(8)..]).clone(),
            _ => {
                let from = if fine.is_empty() { parts.iter().collect() } else { fine };
                let mut l = vec![line(from[dice.n(from.len())], [1, 1, 1, 1, 1, 1, 1, 2, 2, 3][dice.n(10)])];
                if dice.n(5) == 0 {
                    let p = from[dice.n(from.len())];
                    if p.id != l[0].item {
                        l.push(line(p, 1));
                    }
                }
                l
            }
        };
        for (n, l) in lines.iter_mut().enumerate() {
            l.ext = n.to_string();
        }
        if odd.is_none() {
            have.push(lines.clone());
        }
        let (city, state, zip) = *dice.of(&TOWNS);
        let mut to = Address { name: format!("{} {}", dice.of(&FIRST), dice.of(&LAST)), street1: format!("{} Example Street", 100 + dice.n(880)), city: city.into(), state: state.into(), zip: zip.into(), country: "US".into(), ..Default::default() };
        if odd == Some(Odd::Address) {
            if dice.n(2) == 0 { to.street1.clear() } else { to.zip.clear() }
        }
        let via = *dice.of(&STORES);
        let at = |hours: i64| (chrono::Utc::now() + chrono::Duration::hours(hours)).format("%Y-%m-%dT%H:%M:%SZ").to_string();
        out.push((
            FromStore {
                ext: format!("practice-{no}"),
                no: order_no(via, no),
                to,
                total: lines.iter().map(|l| l.price * l.count).sum(),
                placed: at(0),
                due: at([8, 24, 48, 48, 72][dice.n(5)]),
                service: if dice.n(6) == 0 { "Expedited" } else { "Standard" }.into(),
                is: Is::Ready,
                lines,
                via: via.into(),
            },
            odd,
        ));
    }
    out
}

impl Db {
    fn practice_from(&mut self, mine: bool) -> Result<Vec<Item>> {
        let pick = |d: &Db| -> Result<Vec<Item>> { Ok(d.items()?.into_iter().filter(|i| i.deleted.is_none() && i.sample != mine).collect()) };
        let mut parts = pick(self)?;
        if parts.is_empty() && !mine {
            self.add_samples(serde_json::from_str::<Samples>(SAMPLES)?.parts)?;
            parts = pick(self)?;
        }
        if parts.is_empty() {
            bail!("{}", if mine { "You have no products of your own yet." } else { "The sample parts are in the trash. Put one back first." });
        }
        Ok(parts)
    }

    /// Lets practice orders come in, the same way as real ones. Gives back the ones that will be cancelled.
    pub fn practice(&mut self, n: usize, mine: bool, dice: &mut Dice) -> Result<Vec<String>> {
        let parts = self.practice_from(mine)?;
        let from: i64 = self.conn.query_row("SELECT COALESCE(MAX(CAST(SUBSTR(ext,10) AS INTEGER)),0) FROM orders WHERE store='sample' AND ext LIKE 'practice-%'", [], |r| r.get(0))?;
        let ids: Vec<i64> = parts.iter().map(|p| p.id).collect();
        let have: Vec<Vec<Line>> = self.on_table(&[])?.into_iter().rev().filter(|o| o.store == "sample" && o.lines.iter().all(|l| ids.contains(&l.item))).map(|o| o.lines).collect();
        let made = make(&parts, &have, n.clamp(1, 50), from + 1, dice);
        self.take_orders("sample", &made.iter().map(|m| m.0.clone()).collect::<Vec<_>>())?;
        if !mine {
            for (o, _) in made.iter().filter(|m| m.1 != Some(Odd::Weight)) {
                self.guess_weight(&parts, &o.lines)?;
            }
        }
        Ok(made.into_iter().filter(|m| m.1 == Some(Odd::Cancelled)).map(|m| m.0.ext).collect())
    }

    /// Only for sample parts. What someone's own box weighs is theirs to say.
    pub fn guess_weight(&self, parts: &[Item], lines: &[Line]) -> Result<()> {
        let each: Option<Vec<f64>> = lines.iter().map(|l| parts.iter().find(|p| p.sample && p.id == l.item)?.weight.parse::<f64>().ok().map(|w| w * l.count as f64)).collect();
        if let Some(w) = each.filter(|e| !e.is_empty()) {
            let get = |k: &str, or| self.number(k, or) as f64;
            let p = Parcel { ounces: w.iter().sum::<f64>().ceil() + 4.0, long: get("boxLong", 9), wide: get("boxWide", 6), high: get("boxHigh", 4) };
            self.conn.execute("INSERT OR IGNORE INTO parcels(key,ounces,long,wide,high) VALUES(?,?,?,?,?)", rusqlite::params![key(lines), p.ounces, p.long, p.wide, p.high])?;
        }
        Ok(())
    }

    /// The buyer has changed their mind. It goes the same way as when a store says so.
    pub fn practice_cancel(&mut self, ext: &str) -> Result<bool> {
        let Some(o) = self.on_table(&[])?.into_iter().find(|o| o.store == "sample" && o.ext == ext) else { return Ok(false) };
        let Order { ext, no, to, total, placed, due, service, lines, via, .. } = o;
        self.take_orders("sample", &[FromStore { ext, no, to, total, placed, due, service, is: Is::Cancelled, lines, via }])?;
        Ok(true)
    }
}

/// How fast they keep coming, and which of the people who asked for that was the last.
static FLOW: Mutex<(u64, String, bool)> = Mutex::new((0, String::new(), false));

fn flow() -> std::sync::MutexGuard<'static, (u64, String, bool)> {
    FLOW.lock().unwrap_or_else(|e| e.into_inner())
}

fn now() -> Value {
    let f = flow();
    json!({ "pace": f.1, "mine": f.2 })
}

pub fn stop(app: &AppHandle) {
    let was = {
        let mut f = flow();
        f.0 += 1;
        std::mem::take(&mut f.1)
    };
    if !was.is_empty() {
        let _ = app.emit("practice", now());
    }
}

fn send(app: &AppHandle, n: usize, mine: bool) -> Result<()> {
    let s = app.state::<App>();
    let had = s.with(|d| Ok(d.items()?.len()))?;
    let going = s.with(|d| d.practice(n, mine, &mut Dice::thrown()))?;
    if s.with(|d| Ok(d.items()?.len()))? != had {
        let _ = app.emit("items", ());
        s.photos.nudge();
    }
    let _ = app.emit("orders", ());
    station::arrived(app);
    if !going.is_empty() {
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(if cfg!(debug_assertions) { 5 } else { 30 }));
            for ext in going {
                if app.state::<App>().with(|d| d.practice_cancel(&ext)).unwrap_or(false) {
                    let _ = app.emit("orders", ());
                    station::arrived(&app);
                }
            }
        });
    }
    Ok(())
}

/// Seconds between two orders, before some come sooner and some later.
fn every(pace: &str) -> Option<u64> {
    Some(match pace {
        "slow" => 180,
        "normal" => 60,
        "busy" => 15,
        _ => return None,
    })
}

#[tauri::command(async)]
pub fn practice(app: AppHandle, n: usize, mine: bool) -> Out<()> {
    say(send(&app, n, mine))
}

/// "slow", "normal" or "busy" keeps them coming, and anything else stops them. It is never kept, so it ends with the app.
#[tauri::command(async)]
pub fn practice_flow(app: AppHandle, pace: String, mine: bool) -> Out<Value> {
    let Some(secs) = every(&pace) else {
        stop(&app);
        return Ok(now());
    };
    // The first one comes at once, and says it when there is nothing to make them from.
    say(send(&app, 1, mine))?;
    let me = {
        let mut f = flow();
        *f = (f.0 + 1, pace, mine);
        f.0
    };
    let _ = app.emit("practice", now());
    std::thread::spawn(move || {
        let mut dice = Dice::thrown();
        loop {
            let wait = secs * (50 + dice.n(101) as u64) / 100;
            for _ in 0..wait.max(1) {
                std::thread::sleep(Duration::from_secs(1));
                if flow().0 != me {
                    return;
                }
            }
            let waiting: i64 = app.state::<App>().with(|d| Ok(d.conn.query_row("SELECT COUNT(*) FROM orders WHERE store='sample' AND status='ready' AND packed=0", [], |r| r.get(0))?)).unwrap_or(ENOUGH);
            if waiting >= ENOUGH || send(&app, 1, mine).is_err() {
                if flow().0 == me {
                    stop(&app);
                }
                return;
            }
        }
    });
    Ok(now())
}

#[tauri::command(async)]
pub fn practice_now() -> Value {
    now()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orders::Label;

    #[test]
    fn they_look_like_a_real_day() {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        let mut dice = Dice::new(7);
        // Without samples, only the parts are added and not a month of orders.
        d.practice(1, false, &mut dice).unwrap();
        assert_eq!((d.items().unwrap().len(), d.orders(None).unwrap().len()), (14, 1));
        let mut going = vec![];
        for _ in 0..3 {
            going.extend(d.practice(20, false, &mut dice).unwrap());
        }
        let all = d.orders(None).unwrap();
        assert_eq!(all.len(), 61);
        assert!(all.iter().all(|o| o.store == "sample" && !o.via.is_empty() && o.status == "ready" && !o.lines.is_empty() && o.lines.iter().all(|l| l.item != 0) && o.total > 0));
        let mut nos: Vec<&str> = all.iter().map(|o| o.no.as_str()).collect();
        nos.sort();
        nos.dedup();
        assert_eq!(nos.len(), 61);
        let vias: std::collections::HashSet<_> = all.iter().map(|o| &o.via).collect();
        let keys: std::collections::HashSet<_> = all.iter().map(|o| &o.key).collect();
        assert!(vias.len() == 5 && keys.len() < 45 && keys.len() > 8, "{} {}", vias.len(), keys.len());
        // Every kind of trouble turns up, and most orders have none.
        let short = all.iter().filter(|o| o.lines.iter().any(|l| l.count > d.get(l.item).unwrap().unwrap().count)).count();
        let (odd, bare) = (all.iter().filter(|o| !o.to.whole()).count(), all.iter().filter(|o| o.parcel.is_none()).count());
        assert!(short >= 2 && odd >= 2 && bare >= 1 && odd + bare < 12, "{short} {odd} {bare}");
        assert!((2..=4).contains(&going.len()), "{going:?}");
        assert!(d.practice_cancel(&going[0]).unwrap() && !d.practice_cancel(&going[0]).unwrap());
        assert_eq!(d.orders(None).unwrap().iter().filter(|o| o.status == "cancelled").count(), 1);
        d.samples(false).unwrap();
        assert_eq!((d.items().unwrap().len(), d.orders(None).unwrap().len(), d.conn.query_row("SELECT COUNT(*) FROM parcels", [], |r| r.get::<_, i64>(0)).unwrap()), (0, 0, 0));
    }

    #[test]
    fn with_your_own_products_nothing_real_changes() {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        assert!(d.practice(5, true, &mut Dice::new(1)).unwrap_err().to_string().contains("no products of your own"));
        let mine = d.add(Item { name: "Drain pump".into(), part_no: "W1".into(), count: 6, price: "42.50".into(), weight: "20".into(), ..Default::default() }, "Added").unwrap();
        d.practice(20, true, &mut Dice::new(1)).unwrap();
        let all = d.orders(None).unwrap();
        assert!(all.len() == 20 && all.iter().all(|o| o.store == "sample" && o.lines.iter().all(|l| l.item == mine.id)));
        assert_eq!(d.items().unwrap().len(), 1);
        // A guess never becomes the weight of a real box.
        assert!(all.iter().all(|o| o.parcel.is_none()));
        let ids: Vec<i64> = all.iter().map(|o| o.id).collect();
        d.ship(&ids[..5]).unwrap();
        d.labelled(ids[6], &Label { state: "bought".into(), tracking: "9400".into(), ..Default::default() }).unwrap();
        assert_eq!(d.get(mine.id).unwrap().unwrap().count, 6);
        assert!(d.untold().unwrap().is_empty());
        d.samples(false).unwrap();
        assert_eq!((d.items().unwrap().len(), d.orders(None).unwrap().len()), (1, 0));
    }
}
