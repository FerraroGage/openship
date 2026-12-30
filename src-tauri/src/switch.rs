//! "Move from ShipStation": first a look at what is there, then what was ticked comes over, in one go and after a backup.
//! What this app knows already stays as it is: only blanks are filled, and counts are never touched. Everything that was
//! done is written down in the table `moves`, so that one press takes it back, and a second time adds nothing twice.
//! shipstation.rs does the reading. ShipStation itself never hears of any of this.
//!
//! Shipments from there are orders with the store "past", and their label has the state "moved": it was never bought
//! here, so nothing here offers to cancel it, to print it, to make a return label for it, to write to the buyer about it
//! or to tell a store. When the store itself brings such an order later, `orders.rs` makes the two one.

use crate::db::{now, squash, Db, Finder, Item, MOCKUP};
use crate::orders::{key, Address, Line};
use crate::shipstation::{self, lately, Api, Found, Past, Waiting, MOST_PAST, STOP};
use crate::{picker, say, station, stores, web, App, Out, St};
use anyhow::{ensure, Context, Result};
use chrono::Local;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::Ordering::SeqCst;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};

pub const TABLES: &str = "
 CREATE TABLE IF NOT EXISTS moves(id INTEGER PRIMARY KEY, run INTEGER NOT NULL, kind TEXT NOT NULL, what TEXT NOT NULL, was TEXT NOT NULL, now TEXT NOT NULL);";

/// The store of shipments that this app has no order for.
pub const PAST: &str = "past";
/// The state of a label that was bought at ShipStation.
pub const MOVED: &str = "moved";
/// The name that the key has in the password store.
const KEY: &str = "shipstation";

/// What was found last, until it is taken over or the app closes.
static FOUND: Mutex<Option<Found>> = Mutex::new(None);
/// One look or move at a time.
static ONE: Mutex<()> = Mutex::new(());

/// What to take over.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Want {
    pub products: bool,
    pub tags: bool,
    pub places: bool,
    pub sizes: bool,
    pub buyers: bool,
    /// Tags, notes, holds, people and boxes for orders that are here already.
    pub orders: bool,
    /// Orders that no linked store has.
    pub lonely: bool,
    /// Shipments of the last so many months, 0 for none and 999 for all.
    pub past: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Row {
    pub what: String,
    pub n: usize,
    /// A few of them, by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub some: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub run: i64,
    pub at: String,
    pub did: Vec<Row>,
    pub left: Vec<Row>,
}

impl Report {
    fn did(&mut self, n: usize, one: &str, more: &str) {
        if n > 0 {
            self.did.push(Row { what: if n == 1 { one } else { more }.into(), n, some: vec![] });
        }
    }
    fn left(&mut self, some: &[String], one: &str, more: &str) {
        self.left_n(some.len(), some, one, more);
    }
    fn left_n(&mut self, n: usize, some: &[String], one: &str, more: &str) {
        if n > 0 {
            self.left.push(Row { what: if n == 1 { one } else { more }.into(), n, some: some.iter().take(8).cloned().collect() });
        }
    }
}

/// An order as far as matching needs it.
#[derive(Clone, Debug)]
struct Here {
    id: i64,
    shop: String,
    store: String,
    ext: String,
    no: String,
    status: String,
    label: String,
    tracking: String,
    note: String,
    tags: String,
    until: String,
    whose: String,
    alone: bool,
    piece_of: i64,
    addr: String,
}

/// "#1003" and "1003" are the same number.
pub fn bare(no: &str) -> String {
    squash(no.trim().trim_start_matches('#'))
}

/// Everything that is here, to look orders up in.
struct Desk {
    all: Vec<Here>,
    by: HashMap<String, Vec<usize>>,
}

impl Desk {
    fn of(d: &Db) -> Result<Self> {
        let mut q = d.conn.prepare(
            "SELECT id,CASE WHEN via<>'' THEN via WHEN store IN ('file','hand','past') THEN '' ELSE store END,store,ext,no,status,l_state,l_tracking,note,tags,until,whose,joined=0 AND piece_of=0 AND id NOT IN (SELECT piece_of FROM orders) AND id NOT IN (SELECT joined FROM orders),piece_of,addr FROM orders WHERE store<>'sample' ORDER BY id",
        )?;
        let all: Vec<Here> = q
            .query_map([], |r| Ok(Here { id: r.get(0)?, shop: r.get(1)?, store: r.get(2)?, ext: r.get(3)?, no: r.get(4)?, status: r.get(5)?, label: r.get(6)?, tracking: r.get(7)?, note: r.get(8)?, tags: r.get(9)?, until: r.get(10)?, whose: r.get(11)?, alone: r.get(12)?, piece_of: r.get(13)?, addr: r.get(14)? }))?
            .collect::<rusqlite::Result<_>>()?;
        let mut x = Self { all: vec![], by: HashMap::new() };
        for h in all {
            x.put(h);
        }
        Ok(x)
    }

    fn put(&mut self, h: Here) {
        // A replacement and a second box aren't what a store calls by that number.
        if !crate::resends::is(&h.ext) && h.piece_of == 0 {
            let mut nos = vec![bare(&h.no)];
            if h.store != PAST && bare(&h.ext) != nos[0] {
                nos.push(bare(&h.ext));
            }
            for n in nos.into_iter().filter(|n| !n.is_empty()) {
                self.by.entry(n).or_default().push(self.all.len());
            }
        }
        self.all.push(h);
    }

    /// The order with one of these numbers, from that store when both sides know the store.
    fn find(&self, shop: &str, nos: &[&str]) -> Option<usize> {
        let fits = |h: &Here| h.shop == shop || h.shop.is_empty() || shop.is_empty();
        let mut all: Vec<usize> = nos.iter().filter_map(|n| self.by.get(&bare(n))).flatten().copied().filter(|i| fits(&self.all[*i])).collect();
        all.sort_unstable();
        all.dedup();
        // The same number at two stores says nothing when nobody knows which of them it is.
        let sure = |i: &usize| !shop.is_empty() && self.all[*i].shop == shop;
        all.iter().copied().find(|i| sure(i)).or_else(|| (all.len() == 1).then(|| all[0]))
    }
}

/// The items that a SKU means: whose own number it is, and what it would lead to otherwise.
struct Shelf {
    finder: Finder,
    own: HashMap<String, i64>,
}
impl Shelf {
    fn of(d: &Db) -> Result<Self> {
        let items = d.items()?;
        let mut own = HashMap::new();
        // The own SKU counts before a part number.
        for of in [|i: &Item| i.sku.clone(), |i: &Item| i.part_no.clone()] {
            for i in items.iter().filter(|i| i.deleted.is_none() && !i.sample) {
                let k = squash(&of(i));
                if !k.is_empty() {
                    own.entry(k).or_insert(i.id);
                }
            }
        }
        Ok(Self { finder: Finder::new(&items, false), own })
    }
    /// The item, and whether the number is its own, so that its blanks may be filled.
    fn find(&self, sku: &str) -> Option<(i64, bool)> {
        self.own.get(&squash(sku)).map(|i| (*i, true)).or_else(|| self.finder.find(sku).map(|i| (i, false)))
    }
}

fn near(a: &Address, b: &Address) -> bool {
    a.street1.trim().eq_ignore_ascii_case(b.street1.trim()) && a.zip.get(..5) == b.zip.get(..5)
}

/// The colors that tags have here, with the gray one last. The nearest one is picked.
const COLORS: [[i32; 3]; 8] = [[0xc2, 0x41, 0x0c], [0xb4, 0x53, 0x09], [0x4d, 0x7c, 0x0f], [0x0f, 0x76, 0x6e], [0x1d, 0x4e, 0xd8], [0x7e, 0x22, 0xce], [0xbe, 0x18, 0x5d], [0x52, 0x52, 0x5b]];

/// How far round the wheel of colors, and nothing for a gray.
fn hue(c: [i32; 3]) -> Option<f64> {
    let (hi, lo) = (*c.iter().max()?, *c.iter().min()?);
    let d = f64::from(hi - lo);
    if d < 30.0 {
        return None;
    }
    let [r, g, b] = c.map(f64::from);
    let h = if hi == c[0] { (g - b) / d } else if hi == c[1] { 2.0 + (b - r) / d } else { 4.0 + (r - g) / d };
    Some((h * 60.0).rem_euclid(360.0))
}
fn color(hex: &str) -> usize {
    let n = |at: usize| hex.trim_start_matches('#').get(at..at + 2).and_then(|x| i32::from_str_radix(x, 16).ok());
    let Some(h) = (|| hue([n(0)?, n(2)?, n(4)?]))() else { return 7 };
    let far = |c: [i32; 3]| hue(c).map_or(999.0, |x| { let d = (x - h).abs(); d.min(360.0 - d) });
    (0..7).min_by(|a, b| far(COLORS[*a]).total_cmp(&far(COLORS[*b]))).unwrap_or(7)
}

fn sides_name(b: [f64; 3]) -> String {
    b.map(|n| n.to_string()).join(" × ")
}

/// What goes over the buyers' addresses stays only as long as Settings say.
fn kept_address(a: &Address, whole: bool) -> Address {
    if whole { a.clone() } else { Address { name: a.name.clone(), city: a.city.clone(), state: a.state.clone(), country: a.country.clone(), ..Default::default() } }
}

/// What an order here gets from its twin at ShipStation: the fields that change, before and after.
fn patch(h: &Here, w: &Waiting) -> (Map<String, Value>, Map<String, Value>) {
    let (mut was, mut is) = (Map::new(), Map::new());
    let mut put = |k: &str, a: &str, b: &str| {
        if a != b {
            was.insert(k.into(), a.into());
            is.insert(k.into(), b.into());
        }
    };
    let mut tags = crate::boxes::tags(&h.tags);
    for t in &w.tags {
        if !tags.contains(t) {
            tags.push(t.clone());
        }
    }
    put("tags", &h.tags, &tags.join("\n"));
    if h.note.is_empty() {
        put("note", "", w.note.trim());
    }
    if h.whose.is_empty() {
        put("whose", "", w.whose.trim());
    }
    // An order that the store hasn't been paid for keeps waiting for that, whatever day was picked.
    if h.note != "Not paid yet" {
        let today = Local::now().date_naive();
        let until = w.until.filter(|d| *d > today).map_or(String::new(), |d| d.to_string());
        let hold = !until.is_empty() || w.held && w.until.is_none();
        if hold && h.until.is_empty() {
            put("status", &h.status, "hold");
            put("until", "", &until);
        }
    }
    (was, is)
}

impl Db {
    fn wrote(&self, run: i64, kind: &str, what: &str, was: &Value, is: &Value) -> Result<()> {
        self.conn.prepare_cached("INSERT INTO moves(run,kind,what,was,now) VALUES(?,?,?,?,?)")?.execute(params![run, kind, what, was.to_string(), is.to_string()])?;
        Ok(())
    }

    /// A setting that holds a list, before and after.
    fn list_of(&self, k: &str) -> Result<Vec<Value>> {
        Ok(self.settings()?.get(k).and_then(|v| serde_json::from_str(v).ok()).unwrap_or_default())
    }

    /// Orders with the same buyer and the same things in them, for stores that number an order in another way there.
    fn twin(&self, desk: &Desk, w: &Waiting) -> Result<Option<usize>> {
        let (to, want) = (&w.order.to, key(&w.order.lines));
        if to.name.is_empty() || want.is_empty() || to.zip.len() < 5 {
            return Ok(None);
        }
        let mut hit = vec![];
        for (n, h) in desk.all.iter().enumerate() {
            if !matches!(h.status.as_str(), "ready" | "hold") || !h.alone || !(h.shop == w.shop || w.shop.is_empty()) {
                continue;
            }
            let a: Address = serde_json::from_str(&h.addr).unwrap_or_default();
            if squash(&a.name) == squash(&to.name) && a.zip.get(..5) == to.zip.get(..5) && key(&self.lines_of(h.id)?) == want {
                hit.push(n);
            }
        }
        Ok((hit.len() == 1).then(|| hit[0]))
    }

    fn lines_of(&self, id: i64) -> Result<Vec<Line>> {
        let mut q = self.conn.prepare_cached("SELECT sku,name,options,count FROM lines WHERE ord=?")?;
        let all = q.query_map([id], |r| Ok(Line { sku: r.get(0)?, name: r.get(1)?, options: r.get(2)?, count: r.get(3)?, ..Default::default() }))?.collect::<rusqlite::Result<_>>()?;
        Ok(all)
    }

    /// For each order that waits there, the one here. Two there never lead to the same one here by looks alone.
    fn pairs(&self, desk: &Desk, all: &[Waiting]) -> Result<Vec<Option<usize>>> {
        let mut out: Vec<Option<usize>> = all.iter().map(|w| desk.find(&w.shop, &[&w.order.no, &w.key])).collect();
        let taken: HashSet<usize> = out.iter().flatten().copied().collect();
        let mut looks: HashMap<usize, usize> = HashMap::new();
        for (n, w) in all.iter().enumerate().filter(|(n, _)| out[*n].is_none()).collect::<Vec<_>>() {
            if let Some(t) = self.twin(desk, w)?.filter(|t| !taken.contains(t)) {
                *looks.entry(t).or_default() += 1;
                out[n] = Some(t);
            }
        }
        Ok(out.into_iter().map(|t| t.filter(|t| looks.get(t).is_none_or(|n| *n == 1))).collect())
    }

    /// What a look shows. Nothing changes.
    pub fn switch_view(&self, x: &Found, linked: &[String]) -> Result<Value> {
        let (shelf, desk) = (Shelf::of(self)?, Desk::of(self)?);
        let known = x.products.iter().filter(|p| shelf.find(&p.item.sku).is_some()).count();
        let tags: Vec<String> = self.list_of("tags")?.iter().filter_map(|t| t[0].as_str().map(String::from)).collect();
        let places = self.places();
        let boxes = self.box_sides()?;
        let pairs = self.pairs(&desk, &x.waiting)?;
        let (mut here, mut more, mut gone, mut away, mut lonely, mut held) = (0, 0, 0, HashMap::<String, usize>::new(), vec![], 0);
        for (w, at) in x.waiting.iter().zip(&pairs) {
            match at.map(|n| &desk.all[n]) {
                Some(h) if matches!(h.status.as_str(), "ready" | "hold") && matches!(h.label.as_str(), "" | "practice") => {
                    here += 1;
                    let p = patch(h, w).1;
                    more += usize::from(!p.is_empty());
                    held += usize::from(p.contains_key("status"));
                }
                Some(_) => gone += 1,
                None if linked.contains(&w.shop) => *away.entry(w.shop.clone()).or_default() += 1,
                None => lonely.push(json!({ "no": w.order.no, "shop": w.shop, "name": w.shop_name })),
            }
        }
        let mut unlinked: Vec<&String> = x.waiting.iter().map(|w| &w.shop).chain(x.stores.iter().map(|s| &s.0)).filter(|s| !s.is_empty() && !linked.contains(s)).collect();
        unlinked.sort();
        unlinked.dedup();
        Ok(json!({
            "api": x.api,
            "files": x.files,
            "products": { "all": x.products.len(), "known": known, "new": x.products.len() - known, "bare": x.without_sku, "boxes": x.products.iter().filter(|p| p.parcel.is_some()).count(), "customs": x.products.iter().filter(|p| p.goods.iter().any(|g| !g.is_empty())).count() },
            "tags": x.tags.iter().map(|t| json!({ "name": t.0, "color": color(&t.1), "known": tags.contains(&t.0) })).collect::<Vec<_>>(),
            "places": x.places.iter().map(|p| json!({ "title": p.title, "line": format!("{}, {}, {} {}", p.at.street1, p.at.city, p.at.state, p.at.zip), "main": p.main, "known": places.iter().any(|h| near(&h.at, &p.at)) })).collect::<Vec<_>>(),
            "sizes": x.sizes.iter().map(|b| json!({ "name": sides_name(b.0), "n": b.1, "known": boxes.contains(&b.0) })).collect::<Vec<_>>(),
            "buyers": { "all": x.buyers_all, "book": x.buyers.len() },
            "waiting": { "all": x.waiting.len(), "here": here, "more": more, "held": held, "gone": gone, "away": away, "lonely": lonely.len(), "some": lonely.into_iter().take(8).collect::<Vec<_>>() },
            "past": x.past_count,
            "stores": x.stores.iter().map(|s| json!({ "id": s.0, "name": s.1, "linked": linked.contains(&s.0) })).collect::<Vec<_>>(),
            "unlinked": unlinked,
        }))
    }

    /// The sides of the saved boxes, the longest first.
    fn box_sides(&self) -> Result<Vec<[f64; 3]>> {
        Ok(self.list_of("boxes")?.iter().map(|b| {
            let mut s = ["long", "wide", "high"].map(|k| b[k].as_f64().unwrap_or(0.0));
            s.sort_by(|a, b| b.total_cmp(a));
            s
        }).collect())
    }

    /// Takes over what was ticked. All of it, or nothing when something goes wrong.
    pub fn switch_run(&mut self, x: &Found, past: &[Past], want: &Want, linked: &[String]) -> Result<Report> {
        ensure!(!self.mockup(), MOCKUP);
        self.backup(&format!("{} before ShipStation", Local::now().format("%Y-%m-%d %H%M%S")))?;
        let run: i64 = self.conn.query_row("SELECT COALESCE(MAX(run),0)+1 FROM moves", [], |r| r.get(0))?;
        let mut rep = Report { run, at: now(), ..Default::default() };
        self.step(|d, _| {
            if want.products {
                d.take_products(run, x, &mut rep)?;
            }
            if want.tags {
                d.take_tags(run, x, &mut rep)?;
            }
            if want.places {
                d.take_places(run, x, &mut rep)?;
            }
            if want.sizes {
                d.take_sizes(run, x, &mut rep)?;
            }
            if want.buyers {
                d.take_buyers(run, x, &mut rep)?;
            }
            Ok(())
        })?;
        // Orders that no store has come in first, like orders from any file. After that they get their tags too.
        let lonely = if want.lonely { self.take_lonely(run, x, linked, &mut rep)? } else { HashSet::new() };
        self.step(|d, _| {
            if want.orders || want.lonely {
                d.take_notes(run, x, linked, want, &lonely, &mut rep)?;
            }
            if want.past > 0 {
                d.take_past(run, past, want.past, &mut rep)?;
                rep.left_n(x.void, &[], "cancelled label or return label", "cancelled labels and return labels");
            }
            Ok(())
        })?;
        self.set("switched", &serde_json::to_string(&rep)?)?;
        Ok(rep)
    }

    fn take_products(&mut self, run: i64, x: &Found, rep: &mut Report) -> Result<()> {
        let mut shelf = Shelf::of(self)?;
        let (mut new, mut filled, mut same, mut boxes, mut customs, mut other) = (0, 0, 0, 0, 0, vec![]);
        for p in &x.products {
            let sku = squash(&p.item.sku);
            let (id, part_no) = match shelf.find(&p.item.sku) {
                None => {
                    let id = self.put(&Item { id: 0, count: 0, ..Db::clean(p.item.clone())? })?;
                    self.log(id, "new", "", "Added from ShipStation")?;
                    let is = self.get(id)?.context("The item was not saved.")?;
                    self.wrote(run, "item", &id.to_string(), &Value::Null, &json!(is))?;
                    shelf.own.insert(sku, id);
                    new += 1;
                    (id, p.item.part_no.clone())
                }
                // An older number of something, or one of several. It isn't sure enough that this is the same thing.
                Some((_, false)) => {
                    other.push(p.item.sku.clone());
                    continue;
                }
                Some((id, true)) => {
                    let old = self.get(id)?.context("This item is gone.")?;
                    let mut i = old.clone();
                    for (is, new) in [(&mut i.sku, &p.item.sku), (&mut i.part_no, &p.item.part_no), (&mut i.place, &p.item.place), (&mut i.notes, &p.item.notes), (&mut i.upc, &p.item.upc), (&mut i.alt, &p.item.alt), (&mut i.price, &p.item.price), (&mut i.cost, &p.item.cost), (&mut i.weight, &p.item.weight)] {
                        if is.trim().is_empty() {
                            *is = new.clone();
                        }
                    }
                    let i = Db::clean(i)?;
                    if i == old {
                        same += 1;
                    } else {
                        self.put(&i)?;
                        if old.place != i.place {
                            self.log(id, "place", &old.place, &i.place)?;
                        }
                        self.log(id, "filled", "", "Filled in from ShipStation")?;
                        self.wrote(run, "item", &id.to_string(), &json!(old), &json!(i))?;
                        filled += 1;
                    }
                    (id, i.part_no)
                }
            };
            let _ = id;
            if let Some(b) = &p.parcel {
                boxes += self.take_box(run, &key(&[Line { sku: p.item.sku.clone(), count: 1, ..Default::default() }]), b)?;
            }
            if p.goods.iter().any(|g| !g.is_empty()) {
                // Customs forms look a part up by its part number.
                let k = squash(if part_no.is_empty() { &p.item.sku } else { &part_no });
                if self.conn.execute("INSERT OR IGNORE INTO goods(key,words,origin,hs) VALUES(?,?,?,?)", params![k, p.goods[0], p.goods[1], p.goods[2]])? == 1 {
                    self.wrote(run, "goods", &k, &Value::Null, &json!(p.goods))?;
                    customs += 1;
                }
            }
        }
        // Orders that came in before their parts were here find them now.
        if new > 0 {
            let finder = Finder::new(&self.items()?, false);
            let bare: Vec<(i64, String)> = {
                let mut q = self.conn.prepare("SELECT l.rowid,l.sku FROM lines l JOIN orders o ON o.id=l.ord WHERE o.store<>'sample' AND l.sku<>'' AND l.item NOT IN (SELECT id FROM items)")?;
                let v = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
                v
            };
            for (row, sku) in bare {
                if let Some(i) = finder.find(&sku) {
                    self.conn.execute("UPDATE lines SET item=? WHERE rowid=?", params![i, row])?;
                }
            }
        }
        rep.did(new, "new product", "new products");
        rep.did(filled, "product with blanks filled in", "products with blanks filled in");
        rep.did(boxes, "weight and box size remembered", "weights and box sizes remembered");
        rep.did(customs, "product with its customs details", "products with their customs details");
        rep.left_n(same, &[], "product that was here already, with nothing new", "products that were here already, with nothing new");
        rep.left(&other, "product whose SKU is an older or other number of a part here", "products whose SKU is an older or other number of a part here");
        rep.left_n(x.without_sku, &[], "product without a SKU", "products without a SKU");
        Ok(())
    }

    /// What was weighed here stays.
    fn take_box(&self, run: i64, key: &str, b: &crate::orders::Parcel) -> Result<usize> {
        let n = self.conn.execute("INSERT OR IGNORE INTO parcels(key,ounces,long,wide,high) VALUES(?,?,?,?,?)", params![key, b.ounces, b.long, b.wide, b.high])?;
        if n == 1 {
            self.wrote(run, "parcel", key, &Value::Null, &json!([b.ounces, b.long, b.wide, b.high]))?;
        }
        Ok(n)
    }

    /// Adds to a setting that is a list, and writes down what was added.
    fn add_to(&self, run: i64, k: &str, new: Vec<Value>, first: bool) -> Result<usize> {
        if new.is_empty() {
            return Ok(0);
        }
        let n = new.len();
        // Who is in the address book isn't written down a second time.
        let told: Vec<Value> = if k == "book" { new.iter().map(book_id).collect() } else { new.clone() };
        let mut all = self.list_of(k)?;
        if first {
            all.splice(0..0, new);
        } else {
            all.extend(new);
        }
        self.set(k, &json!(all).to_string())?;
        self.wrote(run, "list", k, &Value::Null, &json!(told))?;
        Ok(n)
    }

    fn take_tags(&self, run: i64, x: &Found, rep: &mut Report) -> Result<()> {
        let mut had: Vec<String> = self.list_of("tags")?.iter().filter_map(|t| t[0].as_str().map(String::from)).collect();
        let mut new = vec![];
        for (name, hex) in &x.tags {
            if !had.contains(name) {
                had.push(name.clone());
                new.push(json!([name, color(hex)]));
            }
        }
        let same = x.tags.len() - new.len();
        rep.did(self.add_to(run, "tags", new, false)?, "tag", "tags");
        rep.left_n(same, &[], "tag that was here already", "tags that were here already");
        Ok(())
    }

    fn take_places(&self, run: i64, x: &Found, rep: &mut Report) -> Result<()> {
        let all = self.settings()?;
        let main: Address = all.get("from").and_then(|f| serde_json::from_str(f).ok()).unwrap_or_default();
        let mut had: Vec<Address> = self.places().iter().map(|p| p.at.clone()).filter(|a| !a.street1.is_empty()).collect();
        let (mut n, mut same) = (0, 0);
        let mut sorted: Vec<_> = x.places.iter().collect();
        sorted.sort_by_key(|p| !p.main);
        // The usual one there becomes the main one here, when nobody has typed one in yet.
        if main.street1.is_empty() {
            if let Some(p) = sorted.first() {
                let mut a = p.at.clone();
                for (is, was) in [(&mut a.name, &main.name), (&mut a.phone, &main.phone), (&mut a.company, &main.company)] {
                    if !was.is_empty() {
                        *is = was.clone();
                    }
                }
                if a.name.is_empty() {
                    a.name = if a.company.is_empty() { p.title.clone() } else { a.company.clone() };
                }
                let is = serde_json::to_string(&a)?;
                self.wrote(run, "setting", "from", &all.get("from").cloned().unwrap_or_default().into(), &is.clone().into())?;
                self.set("from", &is)?;
                if all.get("fromTitle").is_none_or(String::is_empty) && !p.title.is_empty() {
                    self.wrote(run, "setting", "fromTitle", &"".into(), &p.title.clone().into())?;
                    self.set("fromTitle", &p.title)?;
                }
                had.push(p.at.clone());
                sorted.remove(0);
                n += 1;
            }
        }
        let mut new = vec![];
        for p in sorted {
            if had.iter().any(|a| near(a, &p.at)) {
                same += 1;
                continue;
            }
            had.push(p.at.clone());
            new.push(json!(crate::origins::Place { id: format!("s{run}x{}", new.len() + 1), title: if p.title.is_empty() { p.at.city.clone() } else { p.title.clone() }, email: String::new(), at: p.at.clone() }));
        }
        n += self.add_to(run, "froms", new, false)?;
        rep.did(n, "address that you ship from", "addresses that you ship from");
        rep.left_n(same, &[], "address that was here already", "addresses that were here already");
        Ok(())
    }

    fn take_sizes(&self, run: i64, x: &Found, rep: &mut Report) -> Result<()> {
        let had = self.box_sides()?;
        let new: Vec<Value> = x.sizes.iter().filter(|b| !had.contains(&b.0)).map(|(b, _)| json!({ "name": sides_name(*b), "long": b[0], "wide": b[1], "high": b[2], "weight": 0 })).collect();
        rep.did(self.add_to(run, "boxes", new, false)?, "box that you use a lot", "boxes that you use a lot");
        Ok(())
    }

    fn take_buyers(&self, run: i64, x: &Found, rep: &mut Report) -> Result<()> {
        let mut had: HashSet<String> = self.list_of("book")?.iter().map(|k| book_id(k).to_string()).collect();
        let room = 1900usize.saturating_sub(had.len());
        let new: Vec<Value> = x.buyers.iter().map(|k| json!(k)).filter(|k| had.insert(book_id(k).to_string())).take(room).collect();
        rep.did(self.add_to(run, "book", new, false)?, "buyer in the address book", "buyers in the address book");
        Ok(())
    }

    fn take_lonely(&mut self, run: i64, x: &Found, linked: &[String], rep: &mut Report) -> Result<HashSet<String>> {
        let desk = Desk::of(self)?;
        let pairs = self.pairs(&desk, &x.waiting)?;
        let (mut come, mut empty) = (vec![], vec![]);
        for w in x.waiting.iter().zip(&pairs).filter(|(w, at)| at.is_none() && !linked.contains(&w.shop)).map(|x| x.0) {
            if w.order.lines.is_empty() || !w.order.to.whole() {
                empty.push(w.order.no.clone());
            } else {
                come.push(w.order.clone());
            }
        }
        rep.left(&empty, "order without its parts or address. The file with order line items has them", "orders without their parts or address. The file with order line items has them");
        self.take_orders("file", &come)?;
        for o in &come {
            let id: i64 = self.conn.query_row("SELECT id FROM orders WHERE store='file' AND ext=?", [&o.ext], |r| r.get(0))?;
            self.wrote(run, "new", &id.to_string(), &Value::Null, &Value::Null)?;
        }
        rep.did(come.len(), "waiting order that no linked store has", "waiting orders that no linked store has");
        Ok(come.into_iter().map(|o| o.no).collect())
    }

    /// Tags, notes, days, people and boxes, onto the orders that are here.
    fn take_notes(&mut self, run: i64, x: &Found, linked: &[String], want: &Want, came: &HashSet<String>, rep: &mut Report) -> Result<()> {
        let desk = Desk::of(self)?;
        let pairs = self.pairs(&desk, &x.waiting)?;
        let (mut n, mut held, mut boxes, mut gone, mut away, mut lonely) = (0, 0, 0, vec![], vec![], vec![]);
        for (w, at) in x.waiting.iter().zip(&pairs) {
            let Some(h) = at.map(|n| &desk.all[n]) else {
                if linked.contains(&w.shop) { &mut away } else { &mut lonely }.push(w.order.no.clone());
                continue;
            };
            if !(want.orders || came.contains(&w.order.no)) {
                continue;
            }
            if !matches!(h.status.as_str(), "ready" | "hold") || !matches!(h.label.as_str(), "" | "practice") {
                gone.push(w.order.no.clone());
                continue;
            }
            let (was, is) = patch(h, w);
            if !is.is_empty() {
                for (k, v) in &is {
                    self.conn.execute(&format!("UPDATE orders SET {}=? WHERE id=?", column(k)?), params![v.as_str(), h.id])?;
                }
                held += usize::from(is.contains_key("status"));
                self.wrote(run, "order", &h.id.to_string(), &Value::Object(was), &Value::Object(is))?;
                n += 1;
            }
            // The box was picked for exactly these things, so it only counts when they are the same here.
            if let Some(b) = &w.parcel {
                let k = key(&self.lines_of(h.id)?);
                if w.order.lines.is_empty() || key(&w.order.lines) == k {
                    boxes += self.take_box(run, &k, b)?;
                }
            }
        }
        rep.did(n, "waiting order with its tags, notes and days", "waiting orders with their tags, notes and days");
        rep.did(held, "of them is on hold now, as it is there", "of them are on hold now, as they are there");
        rep.did(boxes, "weight and box of a waiting order", "weights and boxes of waiting orders");
        rep.left(&gone, "order that waits there, but has a label or is cancelled here. Don’t ship it again", "orders that wait there, but have a label or are cancelled here. Don’t ship them again");
        rep.left(&away, "order that your linked stores haven’t brought yet. Look for new orders, then run this again for its tags and notes", "orders that your linked stores haven’t brought yet. Look for new orders, then run this again for their tags and notes");
        if !want.lonely {
            rep.left(&lonely, "waiting order that no linked store has. Link its store, or ship it at ShipStation", "waiting orders that no linked store has. Link their store, or ship them at ShipStation");
        }
        Ok(())
    }

    fn take_past(&mut self, run: i64, past: &[Past], months: u32, rep: &mut Report) -> Result<()> {
        let mut desk = Desk::of(self)?;
        let finder = Finder::new(&self.items()?, false);
        let keep = (Local::now() - chrono::Duration::days(self.number("keepDays", 30).clamp(1, 3650))).format("%Y-%m-%d %H:%M:%S").to_string();
        let mut numbers: HashSet<String> = desk.all.iter().filter(|h| !h.tracking.is_empty()).map(|h| crate::carriers::tidy(&h.tracking)).collect();
        let mut exts: HashSet<String> = desk.all.iter().filter(|h| h.store == PAST).map(|h| h.ext.clone()).collect();
        let (mut new, mut onto, mut out, mut same, mut waits) = (0, 0, 0, 0, vec![]);
        // The newest ones count when there are too many.
        let some: Vec<&Past> = past.iter().filter(|p| lately(&p.shipped, months)).collect();
        let over = some.len().saturating_sub(MOST_PAST);
        for p in some.into_iter().skip(over) {
            let number = crate::carriers::tidy(&p.tracking);
            if !number.is_empty() && !numbers.insert(number.clone()) || exts.contains(&p.ext) {
                same += 1;
                continue;
            }
            let at = desk.find(&p.shop, &[&p.no]);
            let label = json!({ "l_state": MOVED, "l_carrier": p.carrier, "l_service": p.service, "l_tracking": number, "l_cost": p.cost, "l_at": p.shipped, "l_told": 1 });
            let mut first = 0;
            if let Some(n) = at {
                let h = &mut desk.all[n];
                let open = matches!(h.status.as_str(), "ready" | "hold") && matches!(h.label.as_str(), "" | "practice");
                if open && !(p.whole && h.alone) {
                    waits.push(p.no.clone());
                    continue;
                }
                if open || h.status == "shipped" && h.label.is_empty() && h.tracking.is_empty() {
                    // The store's own order, with the number that it went out with. Nothing comes off the shelf for it,
                    // because the counts here are only about what is there now.
                    let mut was = json!({ "l_state": h.label, "l_carrier": "", "l_service": "", "l_tracking": "", "l_cost": 0, "l_at": "", "l_told": 0 });
                    let mut is = label;
                    if open {
                        was["status"] = h.status.clone().into();
                        is["status"] = "shipped".into();
                        out += 1;
                    }
                    let shipped: String = self.conn.query_row("SELECT shipped FROM orders WHERE id=?", [h.id], |r| r.get(0))?;
                    was["shipped"] = shipped.into();
                    is["shipped"] = p.shipped.clone().into();
                    self.fields(h.id, &is)?;
                    self.wrote(run, "label", &h.id.to_string(), &was, &is)?;
                    (h.status, h.label, h.tracking) = ("shipped".into(), MOVED.into(), number);
                    onto += 1;
                    continue;
                }
                if h.label != MOVED || number.is_empty() {
                    same += 1;
                    continue;
                }
                // Another box of one that is here since a moment ago, or since the last time.
                first = h.id;
            }
            // Its parts already stand on the store's own order, so another box of that has none.
            let whole = first == 0 || at.is_some_and(|n| desk.all[n].store == PAST);
            let to = serde_json::to_string(&kept_address(&p.to, p.shipped > keep))?;
            self.conn.prepare_cached(
                "INSERT INTO orders(store,ext,no,addr,total,placed,due,service,status,shipped,via,mail,ship_paid,piece_of,l_state,l_carrier,l_service,l_tracking,l_cost,l_at,l_told) VALUES('past',?,?,?,?,?,'','','shipped',?,?,?,?,?,'moved',?,?,?,?,?,1)",
            )?.execute(params![p.ext, if first == 0 { p.no.clone() } else { format!("{}-{}", p.no, 2 + self.more_boxes(first)?) }, to, if first == 0 { p.total } else { 0 }, p.placed, p.shipped, p.shop, if p.shipped > keep { p.mail.trim() } else { "" }, if first == 0 { p.ship_paid } else { 0 }, first, p.carrier, p.service, number, p.cost, p.shipped])?;
            let id = self.conn.last_insert_rowid();
            for l in p.lines.iter().filter(|_| whole) {
                self.conn.prepare_cached("INSERT INTO lines(ord,ext,sku,name,options,count,price,item,image) VALUES(?,?,?,?,?,?,?,?,?)")?
                    .execute(params![id, l.ext, l.sku.trim(), l.name.trim(), l.options.trim(), l.count.max(1), l.price, finder.find(&l.sku).unwrap_or(0), l.image])?;
            }
            self.wrote(run, "new", &id.to_string(), &Value::Null, &Value::Null)?;
            exts.insert(p.ext.clone());
            desk.put(Here { id, shop: p.shop.clone(), store: PAST.into(), ext: p.ext.clone(), no: p.no.clone(), status: "shipped".into(), label: MOVED.into(), tracking: number, note: String::new(), tags: String::new(), until: String::new(), whose: String::new(), alone: true, piece_of: first, addr: String::new() });
            new += 1;
        }
        rep.did(new, "past shipment", "past shipments");
        rep.did(onto, "order that has its tracking number now", "orders that have their tracking number now");
        rep.did(out, "of them still waited here and counts as shipped now", "of them still waited here and count as shipped now");
        rep.left_n(same, &[], "past shipment that was here already", "past shipments that were here already");
        rep.left(&waits, "order that went out there at least in part, but still waits here. Look at it before you ship it", "orders that went out there at least in part, but still wait here. Look at them before you ship them");
        rep.left_n(over, &[], "older shipment, because more than 30,000 would make the app slow", "older shipments, because more than 30,000 would make the app slow");
        Ok(())
    }

    fn more_boxes(&self, id: i64) -> Result<i64> {
        Ok(self.conn.query_row("SELECT COUNT(*) FROM orders WHERE piece_of=?", [id], |r| r.get(0))?)
    }

    fn fields(&self, id: i64, all: &Value) -> Result<()> {
        for (k, v) in all.as_object().into_iter().flatten() {
            let sql = format!("UPDATE orders SET {}=? WHERE id=?", column(k)?);
            match v.as_i64() {
                Some(n) => self.conn.prepare_cached(&sql)?.execute(params![n, id])?,
                None => self.conn.prepare_cached(&sql)?.execute(params![v.as_str().unwrap_or(""), id])?,
            };
        }
        Ok(())
    }

    /// The last move that can still be taken back, or 0.
    pub fn switch_last(&self) -> Result<i64> {
        Ok(self.conn.query_row("SELECT COALESCE(MAX(run),0) FROM moves", [], |r| r.get(0))?)
    }

    /// Takes the last move back. What somebody has changed since stays as they left it.
    pub fn switch_undo(&mut self) -> Result<Report> {
        ensure!(!self.mockup(), MOCKUP);
        let run = self.switch_last()?;
        ensure!(run > 0, "There is no move to take back.");
        self.backup(&format!("{} before undoing the move", Local::now().format("%Y-%m-%d %H%M%S")))?;
        let log: Vec<(String, String, Value, Value)> = {
            let mut q = self.conn.prepare("SELECT kind,what,was,now FROM moves WHERE run=? ORDER BY id DESC")?;
            let v = q.query_map([run], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
            v.into_iter().map(|(k, w, a, b)| (k, w, serde_json::from_str(&a).unwrap_or_default(), serde_json::from_str(&b).unwrap_or_default())).collect()
        };
        let mut rep = Report { run, at: now(), ..Default::default() };
        let mut undone = vec![];
        self.step(|d, _| {
            let (mut n, mut kept) = (0, vec![]);
            for (kind, what, was, is) in &log {
                match d.take_back(kind, what, was, is)? {
                    None => n += 1,
                    Some(name) => kept.push(name),
                }
                if kind == "new" {
                    undone.push(what.clone());
                }
            }
            d.conn.execute("DELETE FROM moves WHERE run=?", [run])?;
            rep.did(n, "thing is as it was before the move", "things are as they were before the move");
            rep.left(&kept, "that you have used or changed since. It stays", "that you have used or changed since. They stay");
            Ok(())
        })?;
        self.loosen()?;
        // An earlier move can be taken back after this one.
        self.set("switched", "")?;
        Ok(rep)
    }

    /// One line of the list, backwards. Gives back the name of what stays because it was used since.
    fn take_back(&mut self, kind: &str, what: &str, was: &Value, is: &Value) -> Result<Option<String>> {
        let id: i64 = what.parse().unwrap_or(0);
        match kind {
            "item" => {
                let Some(now) = self.get(id)? else { return Ok(None) };
                let mut v = json!(now);
                if was.is_null() {
                    // What the search on the web has filled in since doesn't count as a change of somebody's.
                    let same = |k: &str| matches!(k, "photo" | "upc" | "asin" | "brand" | "kind" | "rooms" | "kit") || v.get(k) == is.get(k);
                    let used: bool = self.conn.query_row("SELECT EXISTS(SELECT 1 FROM kits WHERE kit=?1 OR item=?1) OR EXISTS(SELECT 1 FROM buy_lines WHERE item=?1)", [id], |r| r.get(0))?;
                    if used || !v.as_object().into_iter().flatten().all(|(k, _)| same(k)) {
                        return Ok(Some(now.name));
                    }
                    self.conn.execute("UPDATE lines SET item=0 WHERE item=?", [id])?;
                    self.conn.execute("DELETE FROM history WHERE item=?", [id])?;
                    self.conn.execute("DELETE FROM items WHERE id=?", [id])?;
                    let _ = std::fs::remove_file(crate::photos::file(&self.dir, id));
                    return Ok(None);
                }
                for (k, old) in was.as_object().into_iter().flatten() {
                    if is.get(k) != Some(old) && v.get(k) == is.get(k) {
                        v[k] = old.clone();
                    }
                }
                let mut i: Item = serde_json::from_value(v)?;
                (i.deleted, i.sample) = (now.deleted, now.sample);
                self.put(&i)?;
                self.log(id, "undo", "", "The move from ShipStation was taken back")?;
            }
            "parcel" => {
                let n = |k: usize| is[k].as_f64().unwrap_or(0.0);
                self.conn.execute("DELETE FROM parcels WHERE key=? AND ounces=? AND long=? AND wide=? AND high=?", params![what, n(0), n(1), n(2), n(3)])?;
            }
            "goods" => {
                let t = |k: usize| is[k].as_str().unwrap_or("").to_string();
                self.conn.execute("DELETE FROM goods WHERE key=? AND words=? AND origin=? AND hs=?", params![what, t(0), t(1), t(2)])?;
            }
            "setting" => {
                if self.settings()?.get(what).map(String::as_str) == is.as_str() {
                    self.set(what, was.as_str().unwrap_or(""))?;
                }
            }
            "list" => {
                let gone = is.as_array().cloned().unwrap_or_default();
                let mut all = self.list_of(what)?;
                if what == "froms" {
                    // One that an order ships from has to stay, or it would go from somewhere else.
                    let mut q = self.conn.prepare("SELECT DISTINCT ship_from FROM orders WHERE ship_from<>''")?;
                    let used: Vec<String> = q.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
                    all.retain(|p| !gone.contains(p) || p["id"].as_str().is_some_and(|i| used.iter().any(|u| u == i)));
                } else if what == "tags" {
                    let mut q = self.conn.prepare("SELECT DISTINCT tags FROM orders WHERE tags<>''")?;
                    let used: Vec<String> = q.query_map([], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?.iter().flat_map(|t| crate::boxes::tags(t)).collect();
                    all.retain(|t| !gone.contains(t) || t[0].as_str().is_some_and(|t| used.iter().any(|u| u == t)));
                } else if what == "book" {
                    all.retain(|k| !gone.contains(&book_id(k)));
                } else {
                    all.retain(|x| !gone.contains(x));
                }
                self.set(what, &json!(all).to_string())?;
            }
            "order" => {
                let now: Option<(String, String, String, String, String, String)> = self.conn.query_row("SELECT status,note,tags,until,whose,no FROM orders WHERE id=?", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))).optional()?;
                let Some((status, note, tags, until, whose, _)) = now else { return Ok(None) };
                for (k, v) in [("status", status), ("note", note), ("until", until), ("whose", whose)] {
                    if is.get(k).and_then(Value::as_str) == Some(&v) {
                        self.fields(id, &json!({ k: was[k] }))?;
                    }
                }
                // Tags that somebody has added since stay.
                if let (Some(a), Some(b)) = (was["tags"].as_str(), is["tags"].as_str()) {
                    let old = crate::boxes::tags(a);
                    let came: Vec<String> = crate::boxes::tags(b).into_iter().filter(|t| !old.contains(t)).collect();
                    let left: Vec<String> = crate::boxes::tags(&tags).into_iter().filter(|t| !came.contains(t)).collect();
                    self.fields(id, &json!({ "tags": left.join("\n") }))?;
                }
            }
            "label" => {
                let ours: bool = self.conn.query_row("SELECT EXISTS(SELECT 1 FROM orders WHERE id=? AND l_state='moved' AND l_tracking=?)", params![id, is["l_tracking"].as_str()], |r| r.get(0))?;
                if ours {
                    self.fields(id, was)?;
                }
            }
            "new" => {
                let Some((store, no, status, label, packed)) = self.conn.query_row("SELECT store,no,status,l_state,packed FROM orders WHERE id=?", [id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, bool>(4)?))).optional()? else { return Ok(None) };
                let used: bool = self.conn.query_row("SELECT EXISTS(SELECT 1 FROM returned WHERE ord=?1) OR EXISTS(SELECT 1 FROM resends WHERE of=?1) OR EXISTS(SELECT 1 FROM orders WHERE joined=?1 OR piece_of=?1 AND l_state<>'moved' OR id=?1 AND joined<>0)", [id], |r| r.get(0))?;
                let open = store == "file" && matches!(status.as_str(), "ready" | "hold" | "cancelled") && matches!(label.as_str(), "" | "practice") && !packed;
                if used || !(store == PAST || open) {
                    // The store has brought it itself since, so it is the store's. Only the label from there goes.
                    if label == MOVED && store != PAST {
                        self.fields(id, &json!({ "l_state": "", "l_carrier": "", "l_service": "", "l_tracking": "", "l_cost": 0, "l_at": "", "l_told": 0 }))?;
                        return Ok(None);
                    }
                    return Ok(Some(no));
                }
                for t in ["lines", "tracks", "checks", "backs", "mails", "customs"] {
                    self.conn.prepare_cached(&format!("DELETE FROM {t} WHERE ord=?"))?.execute([id])?;
                }
                self.conn.prepare_cached("DELETE FROM orders WHERE id=?")?.execute([id])?;
            }
            _ => {}
        }
        Ok(None)
    }

    /// Orders that came from ShipStation, and that this store may bring itself now, by their numbers.
    pub fn from_elsewhere(&self, store: &str) -> Result<HashMap<String, i64>> {
        let mut q = self.conn.prepare("SELECT no,id FROM orders WHERE store IN ('past','file') AND via=? AND piece_of=0 AND no<>'' ORDER BY id DESC")?;
        let all = q.query_map([store], |r| Ok((bare(&r.get::<_, String>(0)?), r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(all)
    }

    /// The store has it too, so from now on it is that store's own order. Its lines are the store's, so other boxes that
    /// came with it have none, or they would count twice. `gone` says that the store knows that it was sent.
    pub fn belongs_to(&self, id: i64, store: &str, ext: &str, gone: bool) -> Result<()> {
        self.conn.execute("UPDATE orders SET store=?, ext=?, via='', l_told=MAX(l_told,?) WHERE id=?", params![store, ext, gone, id])?;
        self.conn.execute("DELETE FROM lines WHERE ord IN (SELECT id FROM orders WHERE store='past' AND piece_of=?)", [id])?;
        Ok(())
    }
}

fn book_id(k: &Value) -> Value {
    let t = |f: &str| squash(k["to"][f].as_str().unwrap_or(""));
    json!(format!("{}|{}", t("name"), t("zip")))
}

/// Only these go into a statement by name.
fn column(k: &str) -> Result<&'static str> {
    ["status", "note", "tags", "until", "whose", "shipped", "l_state", "l_carrier", "l_service", "l_tracking", "l_cost", "l_at", "l_told"].into_iter().find(|c| *c == k).context("That can't be changed.")
}

// Commands

fn linked(s: &App) -> Vec<String> {
    stores::ALL.iter().filter(|x| crate::linked(s, x.0)).map(|x| x.0.to_string()).collect()
}
fn kept_key() -> Result<Option<(String, String)>> {
    Ok(web::keys::get(KEY)?.map(|k| (k["id"].as_str().unwrap_or("").into(), k["secret"].as_str().unwrap_or("").into())))
}
fn tell(app: &AppHandle) -> impl Fn(&str, usize, usize) + '_ {
    move |what, at, of| {
        let _ = app.emit("switching", json!({ "what": what, "at": at, "of": of }));
    }
}
fn shows(s: &App, x: &Found) -> Result<Value> {
    let linked = linked(s);
    s.with(|d| d.switch_view(x, &linked))
}

/// Whether there is a key, and whether a move can be taken back. Never the key itself.
#[tauri::command(async)]
pub fn switch_now(s: St) -> Out<Value> {
    let last = say(s.with(|d| d.switch_last()))?;
    Ok(json!({ "key": kept_key().is_ok_and(|k| k.is_some()), "undo": last > 0 }))
}

/// Looks at everything over the API. A key that works is kept. Without one, the kept one is used.
#[tauri::command(async)]
pub fn switch_look(app: AppHandle, s: St, key: String, secret: String) -> Out<Value> {
    say((|| {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        STOP.store(false, SeqCst);
        let typed = !key.trim().is_empty() || !secret.trim().is_empty();
        ensure!(!typed || !key.trim().is_empty() && !secret.trim().is_empty(), "ShipStation gives a key and a secret. Paste both.");
        let (key, secret) = if typed { (key.trim().to_string(), secret.trim().to_string()) } else { kept_key()?.context("Paste the key and the secret first.")? };
        let x = Api::new(&key, &secret).look(&tell(&app))?;
        if typed {
            web::keys::put(KEY, &json!({ "id": key, "secret": secret }))?;
        }
        let v = shows(&s, &x)?;
        *FOUND.lock().unwrap_or_else(|e| e.into_inner()) = Some(x);
        Ok(v)
    })())
}

#[cfg(not(feature = "alone"))]
fn pick(app: &AppHandle) -> Vec<std::path::PathBuf> {
    picker(app).add_filter("Files from ShipStation (CSV)", &["csv", "tsv", "txt"]).blocking_pick_files().unwrap_or_default().into_iter().filter_map(|f| f.into_path().ok()).collect()
}
/// A phone picks one file at a time.
#[cfg(feature = "alone")]
fn pick(app: &AppHandle) -> Vec<std::path::PathBuf> {
    picker(app).add_filter("Files from ShipStation (CSV)", &["csv", "tsv", "txt"]).blocking_pick_file().and_then(|f| f.into_path().ok()).into_iter().collect()
}

/// Reads exported files: the ones that were dropped on the window, or picked ones. They add up until `anew`.
#[tauri::command(async)]
pub fn switch_files(app: AppHandle, s: St, paths: Vec<String>, anew: bool) -> Out<Option<Value>> {
    say((|| {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let paths = if paths.is_empty() { pick(&app) } else { paths.into_iter().map(Into::into).collect() };
        if paths.is_empty() {
            return Ok(None);
        }
        let mut x = FOUND.lock().unwrap_or_else(|e| e.into_inner()).clone().filter(|x| !x.api && !anew).unwrap_or_default();
        for p in &paths {
            shipstation::file(p, &mut x)?;
        }
        let v = shows(&s, &x)?;
        *FOUND.lock().unwrap_or_else(|e| e.into_inner()) = Some(x);
        Ok(Some(v))
    })())
}

#[tauri::command(async)]
pub fn switch_run(app: AppHandle, s: St, want: Want) -> Out<Report> {
    say((|| {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        STOP.store(false, SeqCst);
        ensure!(!s.with(|d| Ok(d.mockup()))?, MOCKUP);
        let mut x = FOUND.lock().unwrap_or_else(|e| e.into_inner()).clone().context("Look at ShipStation first.")?;
        // All that has to be asked for is asked before anything changes here.
        let past = if want.past > 0 && x.api {
            let (key, secret) = kept_key()?.context("The key was taken out. Paste it again.")?;
            Api::new(&key, &secret).past(want.past, &mut x, &tell(&app))?
        } else {
            std::mem::take(&mut x.past)
        };
        tell(&app)("saving", 0, 0);
        let linked = linked(&s);
        // Not while a store is bringing orders.
        let _still = s.selling.lock().unwrap_or_else(|e| e.into_inner());
        let r = s.with(|d| d.switch_run(&x, &past, &want, &linked))?;
        after(&app, &s);
        Ok(r)
    })())
}

#[tauri::command(async)]
pub fn switch_undo(app: AppHandle, s: St) -> Out<Report> {
    say((|| {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let _still = s.selling.lock().unwrap_or_else(|e| e.into_inner());
        let r = s.with(|d| d.switch_undo())?;
        after(&app, &s);
        Ok(r)
    })())
}

fn after(app: &AppHandle, s: &App) {
    s.photos.nudge();
    crate::origins::forget_prices(app, s, None);
    station::learn(s);
    station::arrived(app);
    let _ = app.emit("items", ());
    let _ = app.emit("orders", ());
}

/// Stops the asking. What was read by then is thrown away.
#[tauri::command(async)]
pub fn switch_stop() {
    STOP.store(true, SeqCst);
}

/// Takes the key out of this computer. It still works at ShipStation until it is deleted there.
#[tauri::command(async)]
pub fn switch_forget() -> Out<()> {
    say(web::keys::clear(KEY))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orders::{FromStore, Is};
    use crate::shipstation::tests::{ago, pretend, quiet};

    fn all() -> Want {
        Want { products: true, tags: true, places: true, sizes: true, buyers: true, orders: true, lonely: false, past: 3 }
    }
    fn line(ext: &str, sku: &str, count: i64) -> Line {
        Line { ext: ext.into(), sku: sku.into(), name: format!("Part {sku}"), count, price: 1050, ..Default::default() }
    }
    fn buyer(name: &str, zip: &str) -> Address {
        Address { name: name.into(), street1: "12 Example St".into(), city: "Boise".into(), state: "ID".into(), zip: zip.into(), country: "US".into(), ..Default::default() }
    }
    fn from(ext: &str, no: &str, name: &str, zip: &str, is: Is, lines: Vec<Line>) -> FromStore {
        FromStore { ext: ext.into(), no: no.into(), to: buyer(name, zip), is, total: 1550, placed: "2026-12-20T16:46:27Z".into(), lines, ..Default::default() }
    }
    /// A shop with one part of its own, two orders at eBay, and one at BigCommerce.
    fn shop() -> (tempfile::TempDir, Db) {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        d.add(Item { name: "My belt".into(), sku: "p-1".into(), part_no: "B-1".into(), count: 6, weight: "9".into(), ..Default::default() }, "Added").unwrap();
        d.take_orders("ebay", &[from("e1", "03-1", "Ann Doe", "83702", Is::Ready, vec![line("7", "P-1", 1)]), from("e9", "03-9", "Ann Doe", "83702", Is::Shipped, vec![line("8", "P-1", 1)])]).unwrap();
        d.take_orders("bigcommerce", &[from("1003", "1003", "Cy Poe", "83704", Is::Ready, vec![line("9", "P-1", 1)])]).unwrap();
        (t, d)
    }
    fn links() -> Vec<String> {
        vec!["ebay".into(), "bigcommerce".into()]
    }
    /// Everything that a move can touch, to see that it is as it was.
    fn state(d: &Db) -> String {
        let mut out = vec![];
        for (t, cols) in [("items", "id,name,sku,part_no,count,place,notes,weight,upc,price"), ("orders", "id,store,ext,no,addr,status,note,tags,until,whose,shipped,l_state,l_tracking,l_cost,l_told"), ("lines", "ord,sku,count,item"), ("parcels", "key,ounces"), ("goods", "key,words"), ("settings", "k,v")] {
            let mut q = d.conn.prepare(&format!("SELECT {} FROM {t} ORDER BY 1,2", cols.split(',').map(|c| format!("quote({c})")).collect::<Vec<_>>().join("||'|'||"), )).unwrap_or_else(|_| d.conn.prepare(&format!("SELECT {} FROM {t} ORDER BY 1", cols.split(',').map(|c| format!("quote({c})")).collect::<Vec<_>>().join("||'|'||"))).unwrap());
            let rows: Vec<String> = q.query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).filter(|r: &String| !["'switched'|''", "'boxes'|'[]'", "'tags'|'[]'", "'froms'|'[]'", "'book'|'[]'", "'from'|''", "'fromTitle'|''"].contains(&r.as_str())).collect();
            out.push(format!("{t}: {}", rows.join("; ")));
        }
        out.join("\n")
    }
    fn did(r: &Report, word: &str) -> usize {
        r.did.iter().chain(&r.left).find(|x| x.what.contains(word)).map_or(0, |x| x.n)
    }

    #[test]
    fn a_shop_moves_over_once_and_back() {
        let (api, asked) = pretend();
        let mut x = api.look(&quiet).unwrap();
        let past = api.past(3, &mut x, &quiet).unwrap();
        let (_t, mut d) = shop();
        let before = state(&d);
        let v = d.switch_view(&x, &links()).unwrap();
        assert_eq!((v["products"]["known"].as_i64(), v["products"]["new"].as_i64(), v["waiting"]["here"].as_i64(), v["waiting"]["more"].as_i64(), v["waiting"]["lonely"].as_i64()), (Some(1), Some(2), Some(2), Some(2), Some(1)), "{v}");
        assert_eq!(state(&d), before);

        let r = d.switch_run(&x, &past, &all(), &links()).unwrap();
        // The part that was here keeps its name, its weight and its count, and gets a shelf and a note.
        let mine = d.get(1).unwrap().unwrap();
        assert_eq!((mine.name.as_str(), mine.count, mine.weight.as_str(), mine.part_no.as_str(), mine.place.as_str(), mine.notes.as_str()), ("My belt", 6, "9", "B-1", "A-04", "Count twice"));
        assert_eq!((d.items().unwrap().len(), did(&r, "new products"), did(&r, "blanks filled"), did(&r, "without a SKU")), (3, 2, 1, 1));
        assert!(d.items().unwrap().iter().filter(|i| i.id != 1).all(|i| i.count == 0));
        // Its weight and box, and what customs want to know, under the number that a form looks for.
        let o = d.order(1).unwrap();
        assert_eq!((o.parcel.clone().unwrap().ounces, d.conn.query_row("SELECT words FROM goods WHERE key='b1'", [], |r| r.get::<_, String>(0)).unwrap()), (8.0, "Rubber belt".into()));
        assert_eq!((o.tags.join(","), o.note.as_str(), o.whose.as_str(), o.status.as_str()), ("Fragile,Ask first".into(), "Call first", "Kim", "ready"));
        // "#1003" there is "1003" here, and waits until its day.
        let o = d.order(3).unwrap();
        assert_eq!((o.status.as_str(), o.until), ("hold", ago(-9)));
        let s = d.settings().unwrap();
        assert_eq!(s["tags"], r#"[["Fragile",0],["Ask first",5]]"#);
        assert!(s["from"].contains("83702") && s["fromTitle"] == "Main" && s["froms"].contains("Garage") && s["froms"].contains("83705"));
        assert!(s["boxes"].contains("9 × 6 × 4"));
        assert_eq!(d.known().len(), 1);
        // The store's own order got the number that it went out with. The other one is new, in two boxes.
        let o = d.order(2).unwrap();
        assert_eq!((o.label.state.as_str(), o.label.tracking.as_str(), o.label.cost, o.label.told, &o.shipped_at[..10]), ("moved", "9400100000000000000001", 700, true, ago(10).as_str()));
        let p: Vec<_> = d.orders(None).unwrap().into_iter().filter(|o| o.store == "past").collect();
        assert_eq!(p.len(), 2);
        let (one, two) = (p.iter().find(|o| o.piece_of == 0).unwrap(), p.iter().find(|o| o.piece_of != 0).unwrap());
        assert_eq!((one.no.as_str(), one.via.as_str(), one.total, two.total, two.no.as_str(), two.piece_of, one.status.as_str()), ("2001", "bigcommerce", 4000, 0, "2001-2", one.id, "shipped"));
        assert_eq!((one.mail.as_str(), one.to.name.as_str(), one.lines[0].item), ("ann@example.com", "Ann Doe", 1));
        // The one that no store has stays out, and the list says so.
        assert_eq!((did(&r, "no linked store"), did(&r, "cancelled label")), (1, 1));
        assert!(d.orders(None).unwrap().iter().all(|o| o.no != "M-7"));
        // No store hears about any of it, nobody looks for the parcels, and there is a backup.
        assert!(d.untold().unwrap().is_empty() && d.to_look_for(4).unwrap().is_empty());
        assert!(d.backups().unwrap().iter().any(|b| b.ends_with("before ShipStation")));
        assert!(d.log_is_plain());

        // A second time nothing is new.
        let after = state(&d);
        let r = d.switch_run(&x, &past, &all(), &links()).unwrap();
        assert!(r.did.is_empty(), "{:?}", r.did);
        let same = |s: &str| s.lines().filter(|l| !l.starts_with("settings")).collect::<Vec<_>>().join("\n");
        assert_eq!(same(&state(&d)), same(&after));

        // And back to where it was.
        d.switch_undo().unwrap();
        assert_eq!(state(&d), before);
        assert!(d.switch_undo().is_err());
        assert!(asked.lock().unwrap().iter().all(|a| a.starts_with("GET ")));
    }

    impl Db {
        /// Addresses and mail stand on the orders, not a second time in the list of what was done.
        fn log_is_plain(&self) -> bool {
            !self.conn.query_row("SELECT group_concat(was||now) FROM moves", [], |r| r.get::<_, String>(0)).unwrap().contains("ann@example.com")
        }
    }

    #[test]
    fn what_was_used_since_stays() {
        let (api, _) = pretend();
        let mut x = api.look(&quiet).unwrap();
        let past = api.past(3, &mut x, &quiet).unwrap();
        let (_t, mut d) = shop();
        d.switch_run(&x, &past, &Want { lonely: true, ..all() }, &links()).unwrap();
        let lonely = d.orders(None).unwrap().into_iter().find(|o| o.no == "M-7").unwrap();
        assert_eq!((lonely.store.as_str(), lonely.status.as_str(), lonely.lines.len()), ("file", "ready", 1));
        // Somebody counted one of the new parts, changed a note, and took the order off hold.
        let i = d.items().unwrap().into_iter().find(|i| i.sku == "P-2").unwrap();
        d.save(Item { count: 4, ..i }).unwrap();
        d.note(1, "Called").unwrap();
        d.tag(&[1], "Mine", true).unwrap();
        d.hold(&[3], false).unwrap();
        let r = d.switch_undo().unwrap();
        assert_eq!(r.left[0].some, ["Second"]);
        assert_eq!(d.items().unwrap().len(), 2);
        let o = d.order(1).unwrap();
        assert_eq!((o.note.as_str(), o.tags.join(","), o.whose.as_str(), d.order(3).unwrap().status.as_str()), ("Called", "Mine".into(), "", "ready"));
        assert!(d.orders(None).unwrap().iter().all(|o| o.no != "M-7" && o.store != "past"));
        assert_eq!(d.order(2).unwrap().label.tracking, "");
    }

    #[test]
    fn an_order_that_its_store_brings_later_is_one_order() {
        let (api, _) = pretend();
        let mut x = api.look(&quiet).unwrap();
        let past = api.past(3, &mut x, &quiet).unwrap();
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        // No store is linked yet, so everything that waits comes from ShipStation.
        let r = d.switch_run(&x, &past, &Want { lonely: true, ..all() }, &[]).unwrap();
        assert_eq!(did(&r, "no linked store has"), 3);
        let n = d.orders(None).unwrap().len();
        let id = |d: &Db, no: &str| d.orders(None).unwrap().into_iter().find(|o| o.no == no).unwrap();
        let (a, b) = (id(&d, "03-1"), id(&d, "03-9"));
        assert_eq!((a.store.as_str(), a.via.as_str(), a.note.as_str(), b.store.as_str()), ("file", "ebay", "Call first", "past"));
        let come = [from("e1", "03-1", "Ann Doe", "83702", Is::Ready, vec![line("7", "P-1", 1)]), from("e9", "03-9", "Ann Doe", "83702", Is::Shipped, vec![line("8", "P-1", 1)])];
        assert_eq!(d.take_orders("ebay", &come).unwrap(), 0);
        d.take_orders("ebay", &come).unwrap();
        assert_eq!(d.orders(None).unwrap().len(), n);
        let (a, b) = (d.order(a.id).unwrap(), d.order(b.id).unwrap());
        assert_eq!((a.store.as_str(), a.ext.as_str(), a.via.as_str(), a.note.as_str(), a.lines[0].ext.as_str(), a.status.as_str()), ("ebay", "e1", "", "Call first", "7", "ready"));
        assert_eq!((b.store.as_str(), b.label.state.as_str(), b.label.tracking.as_str(), &b.shipped_at[..10], b.lines.len()), ("ebay", "moved", "9400100000000000000001", ago(10).as_str(), 1));
        assert!(d.untold().unwrap().is_empty());
        // Run again, they are known.
        assert!(d.switch_run(&x, &past, &Want { lonely: true, ..all() }, &["ebay".into()]).unwrap().did.is_empty());
        // Taking it back leaves the store what is the store's.
        d.switch_undo().unwrap();
        assert_eq!((d.order(a.id).unwrap().store.as_str(), d.order(b.id).unwrap().label.state.as_str()), ("ebay", ""));
    }

    #[test]
    fn an_order_that_went_out_there_does_not_wait_here() {
        let (_t, mut d) = shop();
        let sent = |no: &str, track: &str, whole| Past { ext: track.into(), no: no.into(), shop: "ebay".into(), shipped: format!("{} 10:00:00", ago(1)), tracking: track.into(), carrier: "USPS".into(), whole, ..Default::default() };
        let want = Want { past: 3, ..Default::default() };
        let r = d.switch_run(&Found::default(), &[sent("03-1", "9400100000000000000005", false)], &want, &links()).unwrap();
        // Only a part of it may have gone, so somebody has to look.
        assert_eq!((d.order(1).unwrap().status.as_str(), did(&r, "still waits here")), ("ready", 1));
        let r = d.switch_run(&Found::default(), &[sent("03-1", "9400100000000000000005", true)], &want, &links()).unwrap();
        assert_eq!((d.order(1).unwrap().status.as_str(), did(&r, "still waited here"), d.get(1).unwrap().unwrap().count), ("shipped", 1, 6));
        d.switch_undo().unwrap();
        assert_eq!((d.order(1).unwrap().status.as_str(), d.order(1).unwrap().shipped_at.as_str()), ("ready", ""));
        // With a label from here, it is told about and left alone.
        d.labelled(1, &crate::orders::Label { state: "bought".into(), tracking: "9400100000000000000006".into(), ..Default::default() }).unwrap();
        let w = Waiting { shop: "ebay".into(), tags: vec!["Late".into()], order: from("03-1", "03-1", "Ann Doe", "83702", Is::Ready, vec![]), ..Default::default() };
        let x = Found { waiting: vec![w], ..Default::default() };
        let r = d.switch_run(&x, &[], &Want { orders: true, ..Default::default() }, &links()).unwrap();
        assert_eq!((did(&r, "Don’t ship it again"), d.order(1).unwrap().tags.len()), (1, 0));
    }

    #[test]
    fn finds_an_order_by_its_buyer_when_the_numbers_differ() {
        let (_t, mut d) = shop();
        let w = |no: &str| Waiting { shop: "ebay".into(), note: "Hi".into(), order: from(no, no, "ann doe", "83702-1234", Is::Ready, vec![line("1", "p1", 1)]), ..Default::default() };
        let run = |d: &mut Db, l: Vec<Waiting>| d.switch_run(&Found { waiting: l, ..Default::default() }, &[], &Want { orders: true, ..Default::default() }, &links()).unwrap();
        // Two that look alike could be either one.
        run(&mut d, vec![w("5511"), w("5512")]);
        assert_eq!(d.order(1).unwrap().note, "");
        run(&mut d, vec![w("5511")]);
        assert_eq!(d.order(1).unwrap().note, "Hi");
    }

    #[test]
    fn a_tag_keeps_its_color_as_well_as_it_can() {
        for (hex, n) in [("#FF0000", 0), ("#800080", 5), ("#008000", 2), ("#0000FF", 4), ("#808080", 7), ("#FFFFFF", 7), ("", 7), ("red", 7), ("#FF1493", 6), ("#00CED1", 3)] {
            assert_eq!(color(hex), n, "{hex}");
        }
    }

    #[test]
    fn old_shipments_leave_no_street_and_their_age_counts() {
        let (_t, mut d) = shop();
        let p = |days: i64, no: &str| Past { ext: no.into(), no: no.into(), shipped: format!("{} 10:00:00", ago(days)), placed: format!("{}T10:00:00Z", ago(days)), to: buyer("Di Moe", "83709"), mail: "di@example.com".into(), lines: vec![line("1", "P-1", 2)], ..Default::default() };
        let all = [p(5, "a"), p(60, "b"), p(200, "c")];
        d.switch_run(&Found::default(), &all, &Want { past: 3, ..Default::default() }, &[]).unwrap();
        let get = |d: &Db, no: &str| d.orders(None).unwrap().into_iter().find(|o| o.no == no);
        let (a, b) = (get(&d, "a").unwrap(), get(&d, "b").unwrap());
        assert_eq!((a.to.street1.as_str(), a.mail.as_str(), b.to.street1.as_str(), b.mail.as_str(), b.to.city.as_str()), ("12 Example St", "di@example.com", "", "", "Boise"));
        assert!(get(&d, "c").is_none());
        // More of them later doesn't bring the first ones twice.
        let r = d.switch_run(&Found::default(), &all, &Want { past: 999, ..Default::default() }, &[]).unwrap();
        assert_eq!((did(&r, "past shipment"), did(&r, "here already")), (1, 2));
    }
}
