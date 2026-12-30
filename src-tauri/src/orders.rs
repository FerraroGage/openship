//! Orders from every store: what was bought, where it goes, and what has happened to it here.

use crate::db::{now, number, squash, Db, Finder, Item};
use anyhow::{bail, Context, Result};
use rusqlite::{params, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Address {
    pub name: String,
    pub company: String,
    pub street1: String,
    pub street2: String,
    pub city: String,
    pub state: String,
    pub zip: String,
    pub country: String,
    pub phone: String,
}

impl Address {
    pub fn whole(&self) -> bool {
        !(self.street1.is_empty() || self.city.is_empty() || self.zip.is_empty())
    }
}

fn there<S: serde::Serializer>(s: &str, to: S) -> std::result::Result<S::Ok, S::Error> {
    to.serialize_bool(!s.is_empty())
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Line {
    /// The store's own number for this line, needed to tell it that the line has shipped.
    pub ext: String,
    pub sku: String,
    pub name: String,
    pub options: String,
    pub count: i64,
    /// Cents for one.
    pub price: i64,
    /// The item in the list of products, or 0.
    pub item: i64,
    pub place: String,
    /// These two come from the item.
    pub part_no: String,
    pub kind: String,
    /// Where the store keeps its picture of the thing, when it says so. The screens only hear whether there is one.
    #[serde(skip_deserializing, serialize_with = "there")]
    pub image: String,
    /// Whether the number on each one is noted before it ships.
    #[serde(skip_deserializing)]
    pub serials: bool,
    /// One lot number for all of them, in place of a number on each.
    #[serde(skip_deserializing)]
    pub lot: bool,
    /// What the buyer wrote about this one, like a name to put on it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub said: String,
    /// A note of your own about this one. It never goes to a buyer, a store or a slip.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// How to pack it, from the item. The screens have the item for that.
    #[serde(skip)]
    pub care: String,
    /// The parts that go into the box for it, when it is a kit.
    #[serde(skip_deserializing, skip_serializing_if = "Vec::is_empty")]
    pub inside: Vec<crate::shelf::Inside>,
}

impl Line {
    /// The same thing with the same words on it, so that two of them can be one line.
    pub fn alike(&self, x: &Line) -> bool {
        (x.item != 0 && x.item == self.item || x.item == 0 && self.item == 0 && squash(&x.sku) == squash(&self.sku) && x.name == self.name) && x.options == self.options && x.said == self.said && x.note == self.note
    }
    /// The same line of the same order, also when some of it went into another box since.
    fn is_line(&self, x: &Line) -> bool {
        squash(&self.sku) == squash(&x.sku) && self.name == x.name.trim() && (self.ext == x.ext || self.ext.split(',').any(|a| x.ext.split(',').any(|b| a == b)))
    }
    /// What was picked, and what the buyer wrote to go with it.
    pub fn picked(&self) -> String {
        [self.options.as_str(), &self.said.replace('\n', ", ")].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ")
    }
}

/// One order as a store describes it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FromStore {
    pub ext: String,
    pub no: String,
    pub to: Address,
    /// The buyer's email address, when the store gives it.
    pub mail: String,
    pub total: i64,
    /// What the buyer paid for shipping, in cents. It is part of the total, except in order files, whose total is the parts alone. 0 when the store doesn't say.
    pub ship_paid: i64,
    /// UTC, like 2026-12-28T23:00:00Z.
    pub placed: String,
    pub due: String,
    pub service: String,
    pub is: Is,
    pub lines: Vec<Line>,
    /// For samples, the store that they pretend to come from.
    pub via: String,
    /// What the buyer wrote with the order, and what is to be written on a card for whoever gets it.
    pub said: String,
    pub gift: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Is {
    #[default]
    Ready,
    Unpaid,
    Shipped,
    Cancelled,
    Refunded,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Parcel {
    pub ounces: f64,
    pub long: f64,
    pub wide: f64,
    pub high: f64,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Order {
    pub id: i64,
    pub store: String,
    pub ext: String,
    pub no: String,
    pub to: Address,
    pub mail: String,
    /// What the buyer wrote with the order, and the words for a gift. Most orders have none of
    /// these four, and 10,000 of them open sooner without.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub said: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub gift: String,
    /// The day that it comes off hold by itself.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub until: String,
    /// Who packs it, when somebody was picked.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub whose: String,
    /// What was written to the buyer from here.
    pub mails: Vec<crate::mail::Sent>,
    pub total: i64,
    /// What the buyer paid for shipping, in cents.
    #[serde(skip_serializing_if = "nothing")]
    pub ship_paid: i64,
    pub placed: String,
    pub due: String,
    pub service: String,
    /// ready, hold, shipped or cancelled.
    pub status: String,
    pub refunded: bool,
    pub packed: bool,
    /// When it was marked as packed and when it was shipped, in this computer's time. Empty when that isn't known.
    pub packed_at: String,
    pub shipped_at: String,
    /// Who packed it, when the app knows its people.
    pub packed_by: String,
    pub note: String,
    /// Why it came back or was cancelled: one of `WHYS`, or nothing.
    pub why: String,
    pub lines: Vec<Line>,
    pub label: Label,
    /// Orders with the same key hold exactly the same things.
    pub key: String,
    pub parcel: Option<Parcel>,
    /// The box that it goes in, as far as anybody can tell.
    pub carton: crate::cartons::Carton,
    /// The store that a sample order pretends to come from. Its `store` is still "sample", and that is what counts.
    pub via: String,
    /// Where the parcel is, once somebody has said so.
    pub track: Option<crate::carriers::Track>,
    /// Something about the address that the person has to decide.
    pub check: Option<crate::parcels::Doubt>,
    pub tags: Vec<String>,
    /// Cover and a signature, when somebody has picked them for this order. Without that, the settings say.
    pub extra: Option<crate::extras::Extra>,
    /// Whether it needs a customs form: nothing, need or done.
    pub customs: String,
    #[serde(skip)]
    pub form: Option<crate::customs::Form>,
    /// The label for sending it back.
    pub back: Option<crate::extras::Back>,
    /// Its first label was cancelled after the store had its number, so the store thinks that it is gone.
    pub again: bool,
    /// The order whose box this one goes in, or 0. Only the stores are told about it by itself.
    pub joined: i64,
    /// The place that it ships from, or nothing for the main address. origins.rs has them.
    pub from: String,
    /// The orders that go in this one's box.
    pub with: Vec<crate::boxes::Mate>,
    /// For the second box of an order, the first one.
    pub piece_of: i64,
    /// Whether other boxes were split off from this one.
    pub pieces: bool,
    /// The numbers on the parts that went into it.
    pub serials: Vec<crate::serials::Serial>,
    /// For a replacement, the order that it makes good.
    pub resend: Option<crate::resends::Resend>,
    /// What of it came back.
    pub returned: Option<crate::returns::Returned>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Label {
    /// Nothing yet, buying, bought or practice.
    pub state: String,
    pub file: String,
    pub carrier: String,
    pub service: String,
    pub tracking: String,
    pub cost: i64,
    pub at: String,
    /// Whether the store has the tracking number.
    pub told: bool,
    /// Shippo's own number for it, to cancel it with.
    #[serde(skip)]
    pub txn: String,
    /// Papers for customs, only right after it was bought.
    #[serde(skip)]
    pub papers: Vec<u8>,
}

fn nothing(n: &i64) -> bool {
    *n == 0
}

pub const TABLES: &str = "
 CREATE TABLE IF NOT EXISTS orders(
   id INTEGER PRIMARY KEY AUTOINCREMENT, store TEXT NOT NULL, ext TEXT NOT NULL, no TEXT NOT NULL,
   addr TEXT NOT NULL, total INTEGER NOT NULL, placed TEXT NOT NULL, due TEXT NOT NULL, service TEXT NOT NULL,
   status TEXT NOT NULL, refunded INTEGER NOT NULL DEFAULT 0, packed INTEGER NOT NULL DEFAULT 0, note TEXT NOT NULL DEFAULT '',
   shipped TEXT NOT NULL DEFAULT '', l_state TEXT NOT NULL DEFAULT '', l_rate TEXT NOT NULL DEFAULT '', l_file TEXT NOT NULL DEFAULT '',
   l_carrier TEXT NOT NULL DEFAULT '', l_service TEXT NOT NULL DEFAULT '', l_tracking TEXT NOT NULL DEFAULT '',
   l_cost INTEGER NOT NULL DEFAULT 0, l_at TEXT NOT NULL DEFAULT '', l_told INTEGER NOT NULL DEFAULT 0,
   UNIQUE(store,ext));
 CREATE TABLE IF NOT EXISTS lines(
   id INTEGER PRIMARY KEY, ord INTEGER NOT NULL, ext TEXT NOT NULL, sku TEXT NOT NULL, name TEXT NOT NULL,
   options TEXT NOT NULL, count INTEGER NOT NULL, price INTEGER NOT NULL, item INTEGER NOT NULL);
 CREATE INDEX IF NOT EXISTS lines_ord ON lines(ord);
 CREATE TABLE IF NOT EXISTS parcels(key TEXT PRIMARY KEY, ounces REAL NOT NULL, long REAL NOT NULL, wide REAL NOT NULL, high REAL NOT NULL);";

/// The same things in the same amounts, whatever order the store lists them in.
pub fn key(lines: &[Line]) -> String {
    let mut all: BTreeMap<String, i64> = BTreeMap::new();
    for l in lines {
        let what = if l.sku.trim().is_empty() { format!("{}|{}", l.name.trim().to_lowercase(), l.options.trim().to_lowercase()) } else { squash(&l.sku) };
        *all.entry(what).or_default() += l.count;
    }
    all.iter().map(|(k, n)| format!("{n}x{k}")).collect::<Vec<_>>().join("\n")
}

/// The reasons that Reports count. The screens have the words for them.
pub const WHYS: [&str; 6] = ["wrong", "broken", "fit", "unneeded", "late", "other"];

const COLS: &str = "id,store,ext,no,addr,total,placed,due,service,status,refunded,packed,note,l_state,l_file,l_carrier,l_service,l_tracking,l_cost,l_at,l_told,via,packed_at,shipped,why,tags,joined,piece_of,extra,again,l_txn,mail,packed_by,ship_from,said,gift,until,whose,ship_paid";

fn read(r: &Row) -> rusqlite::Result<Order> {
    let addr: String = r.get(4)?;
    Ok(Order {
        id: r.get(0)?,
        store: r.get(1)?,
        ext: r.get(2)?,
        no: r.get(3)?,
        to: serde_json::from_str(&addr).unwrap_or_default(),
        total: r.get(5)?,
        placed: r.get(6)?,
        due: r.get(7)?,
        service: r.get(8)?,
        status: r.get(9)?,
        refunded: r.get(10)?,
        packed: r.get(11)?,
        note: r.get(12)?,
        label: Label { state: r.get(13)?, file: r.get(14)?, carrier: r.get(15)?, service: r.get(16)?, tracking: r.get(17)?, cost: r.get(18)?, at: r.get(19)?, told: r.get(20)?, txn: r.get(30)?, papers: vec![] },
        via: r.get(21)?,
        packed_at: r.get(22)?,
        shipped_at: r.get(23)?,
        why: r.get(24)?,
        tags: crate::boxes::tags(&r.get::<_, String>(25)?),
        joined: r.get(26)?,
        piece_of: r.get(27)?,
        extra: serde_json::from_str(&r.get::<_, String>(28)?).ok(),
        again: r.get(29)?,
        mail: r.get(31)?,
        packed_by: r.get(32)?,
        from: r.get(33)?,
        said: r.get(34)?,
        gift: r.get(35)?,
        until: r.get(36)?,
        whose: r.get(37)?,
        ship_paid: r.get(38)?,
        ..Default::default()
    })
}

impl Db {
    /// Newest first. Old ones are kept for the reports, without their addresses.
    /// Orders that share a box are one here, under the first of them.
    pub fn orders(&self, only: Option<&[i64]>) -> Result<Vec<Order>> {
        let mut all = self.merged(self.rows(only)?, |ids| self.rows(Some(ids)))?;
        let mut q = self.conn.prepare("SELECT key,ounces,long,wide,high FROM parcels")?;
        let parcels: HashMap<String, Parcel> =
            q.query_map([], |r| Ok((r.get(0)?, Parcel { ounces: r.get(1)?, long: r.get(2)?, wide: r.get(3)?, high: r.get(4)? })))?.collect::<rusqlite::Result<_>>()?;
        for o in &mut all {
            o.key = key(&o.lines);
            o.parcel = parcels.get(&o.key).cloned();
        }
        self.with_cartons(&mut all)?;
        self.with_customs(&mut all)?;
        Ok(all)
    }

    /// The same as the stores know them, each by itself.
    fn rows(&self, only: Option<&[i64]>) -> Result<Vec<Order>> {
        let pick = only.map(|ids| ids.iter().map(i64::to_string).collect::<Vec<_>>().join(","));
        let (a, b) = pick.map_or(("".into(), "".into()), |p| (format!("WHERE id IN ({p})"), format!("WHERE l.ord IN ({p})")));
        let mut q = self.conn.prepare(&format!("SELECT {COLS} FROM orders {a} ORDER BY placed DESC, id DESC"))?;
        let mut all: Vec<Order> = q.query_map([], read)?.collect::<rusqlite::Result<_>>()?;
        let mut q = self.conn.prepare(&format!(
            "SELECT l.ord,l.ext,l.sku,l.name,l.options,l.count,l.price,l.item,COALESCE(i.place,''),COALESCE(i.part_no,''),COALESCE(i.kind,''),l.image,COALESCE(i.serials,'')<>'',COALESCE(i.serials,'')='lot',l.said,l.note,COALESCE(i.care,'') FROM lines l LEFT JOIN items i ON i.id=l.item AND i.deleted IS NULL {b} ORDER BY l.id"
        ))?;
        let mut lines: HashMap<i64, Vec<Line>> = HashMap::new();
        for l in q.query_map([], |r| {
            Ok((r.get(0)?, Line { ext: r.get(1)?, sku: r.get(2)?, name: r.get(3)?, options: r.get(4)?, count: r.get(5)?, price: r.get(6)?, item: r.get(7)?, place: r.get(8)?, part_no: r.get(9)?, kind: r.get(10)?, image: r.get(11)?, serials: r.get(12)?, lot: r.get(13)?, said: r.get(14)?, note: r.get(15)?, care: r.get(16)?, inside: vec![] }))
        })? {
            let (id, l): (i64, Line) = l?;
            lines.entry(id).or_default().push(l);
        }
        let mut q = self.conn.prepare("SELECT DISTINCT piece_of FROM orders WHERE piece_of<>0")?;
        let split: Vec<i64> = q.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        let (mut tracks, mut doubts, mut backs, mut mails, mut serials) = (self.tracks()?, self.doubts()?, self.backs()?, self.mails()?, self.serials()?);
        let resends = self.resends()?;
        let mut returned = self.returned()?;
        for o in &mut all {
            (o.track, o.check, o.back) = (tracks.remove(&o.id), doubts.remove(&o.id), backs.remove(&o.id));
            o.mails = mails.remove(&o.id).unwrap_or_default();
            o.lines = lines.remove(&o.id).unwrap_or_default();
            o.pieces = split.contains(&o.id);
            o.serials = serials.remove(&o.id).unwrap_or_default();
            // A second box of a replacement is one too.
            o.returned = returned.remove(&o.id);
            o.resend = resends.get(&o.id).or_else(|| resends.get(&o.piece_of)).cloned();
        }
        self.open_kits(&mut all)?;
        Ok(all)
    }

    /// The orders that the screens show: the made-up ones in Mockup mode, and otherwise the real ones.
    pub fn orders_shown(&self) -> Result<Vec<Order>> {
        let made_up = self.mockup();
        Ok(self.orders(None)?.into_iter().filter(|o| o.joined == 0 && (o.store == "sample") == made_up).collect())
    }

    /// What packing has to know about: every order that waits to be packed, and these.
    pub fn on_table(&self, ids: &[i64]) -> Result<Vec<Order>> {
        let these = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
        let mut q = self.conn.prepare(&format!("SELECT id FROM orders WHERE status='ready' AND packed=0 AND joined=0 OR id IN ({these})"))?;
        let all: Vec<i64> = q.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        self.orders(Some(&all))
    }

    pub fn order(&self, id: i64) -> Result<Order> {
        self.orders(Some(&[id]))?.pop().context("That order is gone.")
    }

    /// Takes in what a store says. Returns how many orders are new and still have to ship.
    pub fn take_orders(&mut self, store: &str, from: &[FromStore]) -> Result<usize> {
        let mut new = 0;
        let mut came: Vec<i64> = vec![];
        let items = Finder::new(&self.items()?, store == "sample");
        // What came over from ShipStation for this store before the store itself said it.
        let mut theirs = self.from_elsewhere(store)?;
        self.conn.execute_batch("BEGIN")?;
        let done = (|| {
            for o in from {
                let (mut gone, mut noted) = (vec![], vec![]);
                let look = || self.conn.query_row("SELECT id,status,l_state FROM orders WHERE store=? AND ext=?", [store, &o.ext], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional();
                let mut was: Option<(i64, String, String)> = look()?;
                let mut taken = false;
                if let Some(id) = was.is_none().then(|| theirs.remove(&crate::switch::bare(&o.no)).or_else(|| theirs.remove(&crate::switch::bare(&o.ext)))).flatten() {
                    self.belongs_to(id, store, &o.ext, o.is == Is::Shipped)?;
                    (was, taken) = (look()?, true);
                }
                let says = match o.is {
                    Is::Ready | Is::Refunded => "ready",
                    Is::Unpaid => "hold",
                    Is::Shipped => "shipped",
                    Is::Cancelled => "cancelled",
                };
                // A full refund with nothing sent means that there is nothing left to send.
                let says = if o.is == Is::Refunded && was.as_ref().is_none_or(|w| w.1 != "shipped") { "cancelled" } else { says };
                let addr = serde_json::to_string(&o.to)?;
                let id = match was {
                    None => {
                        self.conn.execute(
                            "INSERT INTO orders(store,ext,no,addr,total,placed,due,service,status,refunded,shipped,note,via,mail,said,gift,ship_paid) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
                            params![store, o.ext, o.no, addr, o.total, o.placed, o.due, o.service, says, o.is == Is::Refunded, if says == "shipped" { now() } else { String::new() }, if o.is == Is::Unpaid { "Not paid yet" } else { "" }, o.via, o.mail.trim(), o.said.trim(), o.gift.trim(), o.ship_paid.max(0)],
                        )?;
                        new += usize::from(says == "ready");
                        let id = self.conn.last_insert_rowid();
                        came.push(id);
                        id
                    }
                    Some((id, is, label)) => {
                        // What was done here stands, unless the store knows more.
                        let paid: bool = is == "hold" && says == "ready" && self.conn.query_row("SELECT note='Not paid yet' FROM orders WHERE id=?", [id], |r| r.get(0))?;
                        let next = match (is.as_str(), says) {
                            ("shipped", _) => "shipped",
                            (_, "cancelled") => "cancelled",
                            // Its label was cancelled here after the store had heard of it. It still has to go out.
                            (is, "shipped") if self.conn.query_row("SELECT again FROM orders WHERE id=?", [id], |r| r.get(0))? => is,
                            (_, "shipped") => "shipped",
                            ("hold", _) if paid => "ready",
                            (is, _) => is,
                        };
                        // What went into other boxes isn't in this one any more.
                        let (lines, paid_there) = self.elsewhere(id)?;
                        gone = lines;
                        self.conn.execute("UPDATE orders SET status=?, refunded=MAX(refunded,?), due=?, service=?, total=?, ship_paid=? WHERE id=?", params![next, o.is == Is::Refunded, o.due, o.service, o.total - paid_there, o.ship_paid.max(0), id])?;
                        if next == "cancelled" || next == "shipped" && is != "shipped" {
                            self.conn.execute("UPDATE orders SET status=?, shipped=? WHERE piece_of=? AND status IN ('ready','hold') AND l_state IN ('','practice')", params![next, if next == "shipped" { now() } else { String::new() }, id])?;
                        }
                        if paid {
                            self.conn.execute("UPDATE orders SET note='' WHERE id=?", [id])?;
                        }
                        if !o.mail.trim().is_empty() && is != "shipped" {
                            self.conn.execute("UPDATE orders SET mail=?1 WHERE id=?2 OR piece_of=?2", params![o.mail.trim(), id])?;
                        }
                        if !(o.said.trim().is_empty() && o.gift.trim().is_empty()) && is != "shipped" {
                            self.conn.execute("UPDATE orders SET said=?1, gift=?2 WHERE id=?3 OR piece_of=?3", params![o.said.trim(), o.gift.trim(), id])?;
                        }
                        // One that came from ShipStation gets the store's own lines, because the store knows them by its numbers.
                        if (!label.is_empty() || is == "shipped") && !taken {
                            continue;
                        }
                        if next == "shipped" && is != "shipped" {
                            self.conn.execute("UPDATE orders SET shipped=? WHERE id=?", params![now(), id])?;
                        }
                        if o.to.whole() && is != "shipped" && !self.put_right(id, &addr)? {
                            self.conn.execute("UPDATE orders SET addr=?1 WHERE id=?2 OR piece_of=?2 AND l_state='' AND status IN ('ready','hold')", params![addr, id])?;
                        }
                        // What was noted here for a line stays with it.
                        noted = self.line_notes(id)?;
                        self.conn.execute("DELETE FROM lines WHERE ord=?", [id])?;
                        id
                    }
                };
                for l in o.lines.iter().filter_map(|l| crate::boxes::left(Line { count: l.count.max(1), ..l.clone() }, &gone)) {
                    let note = noted.iter().position(|n| n.is_line(&l)).map_or_else(|| l.note.trim().to_string(), |k| noted.remove(k).note);
                    // Practice orders say which part they mean. Everything else goes by the store's own number.
                    let item = if store == "sample" && l.item != 0 { l.item } else { items.find(&l.sku).unwrap_or(0) };
                    self.conn.execute(
                        "INSERT INTO lines(ord,ext,sku,name,options,count,price,item,image,said,note) VALUES(?,?,?,?,?,?,?,?,?,?,?)",
                        params![id, l.ext, l.sku.trim(), l.name.trim(), l.options.trim(), l.count, l.price, item, l.image, l.said.trim(), note],
                    )?;
                }
            }
            Ok(new)
        })();
        self.conn.execute_batch(if done.is_ok() { "COMMIT" } else { "ROLLBACK" })?;
        self.loosen()?;
        if done.is_ok() {
            // What a rule trips over never keeps an order from coming in.
            let rules = self.rules();
            let _ = self.apply(&rules, &came);
            let _ = self.hold_said(&came);
            let _ = self.route(&came);
            let _ = self.stop_blocked(&came);
        }
        done
    }

    pub fn hold(&self, ids: &[i64], hold: bool) -> Result<()> {
        for id in ids {
            let (to, from) = if hold { ("hold", "ready") } else { ("ready", "hold") };
            self.conn.execute("UPDATE orders SET status=?1, note='', until='' WHERE (id=?2 OR joined=?2) AND status=?3", params![to, id, from])?;
        }
        Ok(())
    }

    /// On hold until a day, or until somebody takes it off when there is none.
    pub fn hold_until(&self, ids: &[i64], day: &str) -> Result<()> {
        anyhow::ensure!(day.is_empty() || chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d").is_ok(), "That isn't a day.");
        for id in ids {
            self.conn.execute("UPDATE orders SET until=?1 WHERE (id=?2 OR joined=?2) AND status='hold'", params![day, id])?;
        }
        Ok(())
    }

    /// Takes off hold whatever waited for today. Gives back how many that were.
    pub fn wake_held(&self) -> Result<usize> {
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        Ok(self.conn.execute("UPDATE orders SET status='ready', note='', until='' WHERE status='hold' AND until<>'' AND until<=?", [today])?)
    }

    /// Orders with a message wait until somebody has read it, for whoever wants that.
    fn hold_said(&self, ids: &[i64]) -> Result<()> {
        if self.number("holdSaid", 0) == 1 {
            for id in ids {
                self.conn.execute("UPDATE orders SET status='hold', note='Read what the buyer wrote' WHERE id=? AND status='ready' AND said<>''", [id])?;
            }
        }
        Ok(())
    }

    /// Gives orders to somebody, or to nobody.
    pub fn give_to(&self, ids: &[i64], who: &str) -> Result<()> {
        for id in ids {
            self.conn.execute("UPDATE orders SET whose=?1 WHERE id=?2 OR joined=?2", params![who.trim(), id])?;
        }
        Ok(())
    }

    pub fn note(&self, id: i64, note: &str) -> Result<()> {
        self.conn.execute("UPDATE orders SET note=? WHERE id=?", params![note.trim(), id])?;
        Ok(())
    }

    /// The lines of an order that have a note of your own.
    fn line_notes(&self, id: i64) -> Result<Vec<Line>> {
        let mut q = self.conn.prepare("SELECT ext,sku,name,note FROM lines WHERE ord=? AND note<>''")?;
        let all = q.query_map([id], |r| Ok(Line { ext: r.get(0)?, sku: r.get(1)?, name: r.get(2)?, note: r.get(3)?, ..Default::default() }))?.collect::<rusqlite::Result<_>>()?;
        Ok(all)
    }

    /// Writes a note for line `n` of an order as the screens show it. `name` says that it is still the same one.
    /// One line there can stand for lines of several orders that share a box, and then each of them gets it.
    pub fn line_note(&self, id: i64, n: usize, name: &str, note: &str) -> Result<()> {
        let o = self.order(id)?;
        let l = o.lines.get(n).filter(|l| l.name == name).context("The order changed meanwhile. Try again.")?;
        let mut q = self.conn.prepare("SELECT rowid,ord,ext,sku,name,options,item,said,note FROM lines WHERE ord=?1 OR ord IN (SELECT id FROM orders WHERE joined=?1)")?;
        let all: Vec<(i64, i64, Line)> = q.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, Line { ext: r.get(2)?, sku: r.get(3)?, name: r.get(4)?, options: r.get(5)?, item: r.get(6)?, said: r.get(7)?, note: r.get(8)?, ..Default::default() })))?.collect::<rusqlite::Result<_>>()?;
        let note: String = note.trim().chars().take(500).collect();
        for (row, _, _) in all.iter().filter(|(_, ord, x)| l.alike(x) && (*ord != id || x.ext == l.ext)) {
            self.conn.execute("UPDATE lines SET note=? WHERE rowid=?", params![note, row])?;
        }
        Ok(())
    }

    pub fn why(&self, id: i64, why: &str) -> Result<()> {
        anyhow::ensure!(why.is_empty() || WHYS.contains(&why), "That isn't one of the reasons.");
        self.conn.execute("UPDATE orders SET why=? WHERE id=?", params![why, id])?;
        Ok(())
    }

    /// Remembered for everything with the same contents, so it is only asked for once.
    pub fn parcel(&self, key: &str, p: &Parcel) -> Result<()> {
        if !(p.ounces > 0.0 && p.ounces <= 1120.0) {
            bail!("The weight has to be between 0 and 70 pounds.");
        }
        if ![p.long, p.wide, p.high].iter().all(|n| (0.0..=108.0).contains(n)) {
            bail!("Check the size of the box.");
        }
        self.conn.execute("INSERT OR REPLACE INTO parcels(key,ounces,long,wide,high) VALUES(?,?,?,?,?)", params![key, p.ounces, p.long, p.wide, p.high])?;
        Ok(())
    }

    pub fn packed(&self, ids: &[i64], packed: bool) -> Result<()> {
        // One moment for the whole group, because that is how the reports see which ones were packed together.
        let at = if packed { now() } else { String::new() };
        for id in ids {
            self.conn.execute("UPDATE orders SET packed=?1, packed_at=?2, packed_by=CASE WHEN ?1 THEN COALESCE((SELECT v FROM settings WHERE k='who'),'') ELSE '' END WHERE id=?3", params![packed, at, id])?;
        }
        Ok(())
    }

    /// Written down before any money moves, so that a crash can never lead to buying twice.
    pub fn buying(&self, id: i64, rate: &str) -> Result<()> {
        let n = self.conn.execute("UPDATE orders SET l_state='buying', l_rate=?, l_at=? WHERE id=? AND l_state IN ('','practice') AND status='ready'", params![rate, now(), id])?;
        if n == 0 {
            bail!("That order already has a label.");
        }
        Ok(())
    }

    /// What is being bought, in case the answer never comes. A label that turns up later then still has its price.
    pub fn expects(&self, id: i64, carrier: &str, service: &str, cost: i64) -> Result<()> {
        self.conn.execute("UPDATE orders SET l_carrier=?, l_service=?, l_cost=? WHERE id=? AND l_state='buying'", params![carrier, service, cost, id])?;
        Ok(())
    }

    /// The rate an unfinished purchase was made with.
    pub fn unfinished(&self, id: i64) -> Result<Option<String>> {
        Ok(self.conn.query_row("SELECT l_rate FROM orders WHERE id=? AND l_state='buying'", [id], |r| r.get(0)).optional()?)
    }

    /// Nothing was bought after all.
    pub fn not_bought(&self, id: i64) -> Result<()> {
        self.conn.execute("UPDATE orders SET l_state='', l_rate='', l_at='', l_carrier='', l_service='', l_cost=0 WHERE id=? AND l_state='buying'", [id])?;
        self.goes_in(id, None)?;
        Ok(())
    }

    pub fn labelled(&mut self, id: i64, l: &Label) -> Result<()> {
        self.conn.execute(
            "UPDATE orders SET l_state=?, l_file=?, l_carrier=?, l_service=?, l_tracking=?, l_cost=?, l_at=?, l_txn=? WHERE id=?",
            params![l.state, l.file, l.carrier, l.service, l.tracking, l.cost, now(), l.txn, id],
        )?;
        if l.state == "bought" {
            self.ship(&[id])?;
        }
        Ok(())
    }

    /// The order is on its way, so its things come off the shelf.
    pub fn ship(&mut self, ids: &[i64]) -> Result<()> {
        for o in self.orders(Some(ids))? {
            if o.status == "shipped" {
                continue;
            }
            self.conn.execute("UPDATE orders SET status='shipped', shipped=? WHERE id=?", params![now(), o.id])?;
            self.along(o.id)?;
            for l in o.lines.iter().filter(|l| l.item != 0) {
                self.shelve(l, false, o.store != "sample", &o.no, &o.from)?;
            }
        }
        Ok(())
    }

    pub fn told(&self, id: i64) -> Result<()> {
        self.conn.execute("UPDATE orders SET l_told=1 WHERE id=?", [id])?;
        Ok(())
    }

    /// Bought here, but the store hasn't been given the tracking number yet. Each order stands by itself, also when it
    /// went in a box with others, with the number that its store knows.
    pub fn untold(&self) -> Result<Vec<Order>> {
        let mut all = self.rows(None)?;
        all.retain(|o| o.label.state == "bought" && !o.label.told && !o.again && !crate::resends::is(&o.ext) && !matches!(o.store.as_str(), "sample" | "file" | "hand"));
        for o in &mut all {
            o.ext = crate::boxes::real(&o.ext).to_string();
        }
        Ok(all)
    }

    /// Where someone lives isn't needed once their order has been gone for a while. The label's file goes too.
    pub fn forget_addresses(&self) -> Result<()> {
        self.conn.execute("DELETE FROM checks WHERE ord NOT IN (SELECT id FROM orders WHERE status IN ('ready','hold'))", [])?;
        let days = self.number("keepDays", 30).clamp(1, 3650);
        let limit = (chrono::Local::now() - chrono::Duration::days(days)).format("%Y-%m-%d %H:%M:%S").to_string();
        let old: Vec<(i64, String, String)> = {
            let mut q = self.conn.prepare("SELECT id,addr,l_file FROM orders WHERE status='shipped' AND shipped<>'' AND shipped<? AND addr LIKE '%\"street1\":\"_%'")?;
            let v = q.query_map([&limit], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
            v
        };
        for (id, addr, file) in old {
            let a: Address = serde_json::from_str(&addr).unwrap_or_default();
            let kept = Address { name: a.name, city: a.city, state: a.state, country: a.country, ..Default::default() };
            self.conn.execute("UPDATE orders SET addr=?, l_file='', mail='', said='', gift='' WHERE id=?", params![serde_json::to_string(&kept)?, id])?;
            self.conn.execute("UPDATE lines SET said='' WHERE ord=? AND said<>''", [id])?;
            self.conn.execute("DELETE FROM customs WHERE ord=?", [id])?;
            if !file.is_empty() && !file.contains(['/', '\\']) {
                let _ = std::fs::remove_file(self.dir.join("labels").join(file));
            }
        }
        Ok(())
    }

    pub fn drop_store(&self, store: &str) -> Result<()> {
        for t in ["lines", "tracks", "checks", "backs", "mails", "customs"] {
            self.conn.execute(&format!("DELETE FROM {t} WHERE ord IN (SELECT id FROM orders WHERE store=?)"), [store])?;
        }
        self.conn.execute("DELETE FROM orders WHERE store=?", [store])?;
        self.loosen()
    }

    /// Earlier versions put made-up orders beside the real ones. Without Mockup mode they go, after a backup.
    pub fn no_leftovers(&mut self) -> Result<()> {
        let there: bool = self.conn.query_row("SELECT EXISTS(SELECT 1 FROM orders WHERE store='sample') OR EXISTS(SELECT 1 FROM items WHERE sample=1)", [], |r| r.get(0))?;
        if there && !self.mockup() {
            self.backup(&format!("{} before restore", chrono::Local::now().format("%Y-%m-%d %H%M%S")))?;
            self.samples(false)?;
        }
        Ok(())
    }

    /// Made-up parts and a month of orders to try things out with. Their store is "sample", so no store is
    /// ever told about them, and their labels are practice ones, so nothing is bought or looked up for them.
    pub fn samples(&mut self, on: bool) -> Result<()> {
        if !on {
            // The weights that came with them go too, unless a real order has the same things in it.
            let (made, real): (Vec<Order>, Vec<Order>) = self.orders(None)?.into_iter().partition(|o| o.store == "sample");
            let parts: Vec<i64> = self.items()?.iter().filter(|i| i.sample).map(|i| i.id).collect();
            for o in made.iter().filter(|o| o.parcel.is_some() && o.lines.iter().all(|l| parts.contains(&l.item)) && !real.iter().any(|r| r.key == o.key)) {
                self.conn.execute("DELETE FROM parcels WHERE key=?", [&o.key])?;
            }
            self.drop_store("sample")?;
            return self.drop_samples();
        }
        let s: Samples = serde_json::from_str(SAMPLES)?;
        let Some(ids) = self.add_samples(s.parts)? else { return Ok(()) };
        // Any from an older version make room.
        self.drop_store("sample")?;
        let utc = |hours: i64| (chrono::Utc::now() - chrono::Duration::hours(hours)).format("%Y-%m-%dT%H:%M:%SZ").to_string();
        let parts = ids.iter().map(|id| self.get(*id)?.context("A sample part is missing.")).collect::<Result<Vec<Item>>>()?;
        let mut all = vec![];
        for (n, o) in s.orders.iter().enumerate() {
            let lines = o.lines.iter().enumerate().map(|(k, (at, count))| {
                let p = parts.get(*at).context("A sample order has no part.")?;
                let sku = if p.sku.is_empty() { &p.part_no } else { &p.sku };
                Ok(Line { ext: k.to_string(), sku: sku.clone(), name: p.name.clone(), count: *count, price: crate::web::cents(&p.price.clone().into()), said: if k == 0 { o.asks.clone() } else { String::new() }, note: if k == 0 { o.mark.clone() } else { String::new() }, ..Default::default() })
            }).collect::<Result<Vec<Line>>>()?;
            all.push(FromStore {
                ext: format!("sample-{n}"),
                no: o.no.clone(),
                to: Address { name: o.name.clone(), street1: o.street.clone(), city: o.city.clone(), state: o.state.clone(), zip: o.zip.clone(), country: "US".into(), ..Default::default() },
                total: lines.iter().map(|l| l.price * l.count).sum::<i64>() + o.shipping,
                ship_paid: o.shipping,
                mail: String::new(),
                placed: utc(o.hours),
                due: utc(o.hours - 48),
                service: o.service.clone(),
                is: match o.status.as_str() { "shipped" => Is::Shipped, "cancelled" => Is::Cancelled, _ => Is::Ready },
                lines,
                via: o.via.clone(),
                said: o.said.clone(),
                ..Default::default()
            });
        }
        self.take_orders("sample", &all)?;
        // The boxes with one thing in them have a weight, so that labels print right away. The others ask for it.
        for l in self.orders(None)?.into_iter().filter(|o| o.store == "sample" && o.status == "ready").map(|o| o.lines) {
            if l.len() == 1 {
                self.guess_weight(&parts, &l)?;
            }
        }
        for (n, o) in s.orders.iter().enumerate() {
            let ext = format!("sample-{n}");
            self.conn.execute("UPDATE orders SET refunded=?, why=? WHERE store='sample' AND ext=?", params![o.refunded, o.why, ext])?;
            if o.status == "shipped" {
                // Most went out the day after they came in.
                let gone = (chrono::Local::now() - chrono::Duration::hours((o.hours - 20).max(1))).format("%Y-%m-%d %H:%M:%S").to_string();
                self.conn.execute("UPDATE orders SET shipped=?1, l_at=?1, l_state='practice', l_cost=?2, l_carrier=?3, l_service=?3 WHERE store='sample' AND ext=?4", params![gone, o.postage, o.carrier, ext])?;
            }
        }
        Ok(())
    }

    /// The store's own picture for an item, from the newest order that had one.
    pub fn picture_of(&self, item: i64) -> Result<Option<String>> {
        Ok(self.conn.query_row("SELECT image FROM lines WHERE item=? AND image<>'' ORDER BY id DESC LIMIT 1", [item], |r| r.get(0)).optional()?)
    }

    /// Every picture that the stores have of a part, the newest first: from its orders, and from its listings on eBay.
    /// The store, and where the picture is.
    pub fn pictures_of(&self, item: i64) -> Result<Vec<(String, String)>> {
        let mut q = self.conn.prepare("SELECT o.store,l.image FROM lines l JOIN orders o ON o.id=l.ord WHERE l.item=? AND l.image<>'' GROUP BY l.image ORDER BY MAX(l.id) DESC LIMIT 6")?;
        let mut all: Vec<(String, String)> = q.query_map([item], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        for l in self.listings("ebay")?.into_iter().filter(|l| l.item == item) {
            let at = ("ebay".to_string(), format!("ebay:{}", l.ext.split('/').next().unwrap_or("")));
            if !all.contains(&at) && all.len() < 8 {
                all.push(at);
            }
        }
        Ok(all)
    }
}

pub const SAMPLES: &str = include_str!("sample.json");

#[derive(Deserialize)]
pub struct Samples {
    pub parts: Vec<Item>,
    orders: Vec<Sample>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Sample {
    via: String,
    no: String,
    name: String,
    street: String,
    city: String,
    state: String,
    zip: String,
    hours: i64,
    status: String,
    service: String,
    refunded: bool,
    why: String,
    postage: i64,
    /// What the buyer paid for shipping, in cents.
    shipping: i64,
    carrier: String,
    said: String,
    /// About its first part: what the buyer wrote, and a note of the shop's own.
    asks: String,
    mark: String,
    /// Which part, and how many.
    lines: Vec<(usize, i64)>,
}

/// Nine made-up orders for the tests.
#[cfg(test)]
pub fn sample() -> Vec<FromStore> {
    let at = |hours: i64| (chrono::Utc::now() - chrono::Duration::hours(hours)).format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let mug = |n| ("MUG-BLUE", "Enamel Mug, 12 oz", "Blue", n, 1400);
    let coaster = |n| ("CORK-4", "Cork Coaster Set", "Set of 4", n, 950);
    let lamp = |n| ("LAMP-BR", "Brass Desk Lamp", "", n, 4800);
    let strap = |n| ("STRAP-20", "Canvas Watch Strap", "20 mm, Olive", n, 1800);
    let deck = |n| ("CARDS-52", "Playing Cards, National Parks", "", n, 1200);
    type Thing = (&'static str, &'static str, &'static str, i64, i64);
    let all: Vec<(&str, &str, &str, &str, i64, Vec<Thing>)> = vec![
        ("Dana Whitlock", "Boise", "ID", "83702", 3, vec![mug(1)]),
        ("Marcus Oyelaran", "Tulsa", "OK", "74103", 5, vec![lamp(1), deck(2)]),
        ("Priscilla Nunn", "Duluth", "MN", "55802", 6, vec![mug(1)]),
        ("Theo Lindqvist", "Asheville", "NC", "28801", 9, vec![mug(2), coaster(1)]),
        ("Renee Castellano", "Flagstaff", "AZ", "86001", 11, vec![mug(1)]),
        ("Walt Abernathy", "Portland", "ME", "04101", 15, vec![strap(1)]),
        ("Imani Brooks", "Toledo", "OH", "43604", 20, vec![mug(2), coaster(1)]),
        ("Sofia Petrakis", "Laramie", "WY", "82070", 22, vec![strap(1)]),
        ("Glenn Fujimoto", "Fresno", "CA", "93721", 26, vec![mug(1)]),
    ];
    all.into_iter()
        .enumerate()
        .map(|(n, (name, city, state, zip, hours, things))| FromStore {
            ext: format!("sample-{n}"),
            no: format!("S-{}", 1041 + n),
            mail: String::new(),
            to: Address { name: name.into(), street1: format!("{} Example Street", 100 + n * 12), city: city.into(), state: state.into(), zip: zip.into(), country: "US".into(), ..Default::default() },
            total: things.iter().map(|t| t.3 * t.4).sum(),
            ship_paid: 0,
            placed: at(hours),
            due: at(hours - 48),
            service: "Standard".into(),
            is: Is::Ready,
            said: String::new(),
            gift: String::new(),
            via: String::new(),
            lines: things.into_iter().enumerate().map(|(k, (sku, name, options, count, price))| Line { ext: k.to_string(), sku: sku.into(), name: name.into(), options: options.into(), count, price, ..Default::default() }).collect(),
        })
        .collect()
}

/// Gives "WH-1004" its item back for reading aloud and for labels.
pub fn number_of(l: &Line) -> String {
    if l.item != 0 { number(l.item) } else { l.sku.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Item;

    fn db() -> (tempfile::TempDir, Db) {
        let t = tempfile::tempdir().unwrap();
        let d = Db::open(t.path()).unwrap();
        (t, d)
    }

    #[test]
    fn same_things_have_the_same_key() {
        let l = |sku: &str, name: &str, count| Line { sku: sku.into(), name: name.into(), count, ..Default::default() };
        assert_eq!(key(&[l("A-1", "x", 1), l("", "Mug", 2)]), key(&[l("", " mug ", 1), l("a1", "other words", 1), l("", "Mug", 1)]));
        assert_ne!(key(&[l("A-1", "", 1)]), key(&[l("A-1", "", 2)]));
    }

    #[test]
    fn takes_orders_once_and_keeps_what_was_done_here() {
        let (_t, mut d) = db();
        d.add(Item { name: "Mug".into(), part_no: "mug blue".into(), count: 5, place: "Shelf A".into(), ..Default::default() }, "Added").unwrap();
        let mut all = sample();
        assert_eq!(d.take_orders("shop", &all).unwrap(), 9);
        assert_eq!(d.take_orders("shop", &all).unwrap(), 0);
        let first = d.orders(None).unwrap().into_iter().find(|o| o.no == "S-1041").unwrap();
        assert_eq!((first.lines.len(), first.lines[0].item, first.lines[0].place.as_str()), (1, 1, "Shelf A"));
        d.hold(&[first.id], true).unwrap();
        d.take_orders("shop", &all).unwrap();
        assert_eq!(d.order(first.id).unwrap().status, "hold");
        d.hold(&[first.id], false).unwrap();
        // Bought: the count goes down once, and a second purchase is refused.
        d.buying(first.id, "r1").unwrap();
        assert!(d.buying(first.id, "r2").is_err());
        assert_eq!(d.unfinished(first.id).unwrap().unwrap(), "r1");
        d.labelled(first.id, &Label { state: "bought".into(), tracking: "9400".into(), cost: 512, ..Default::default() }).unwrap();
        d.ship(&[first.id]).unwrap();
        assert_eq!(d.get(1).unwrap().unwrap().count, 4);
        assert!(d.buying(first.id, "r3").is_err());
        assert_eq!(d.untold().unwrap().len(), 1);
        // The store catches up, and cancels another.
        all[0].is = Is::Shipped;
        all[1].is = Is::Cancelled;
        d.take_orders("shop", &all).unwrap();
        assert_eq!((d.order(first.id).unwrap().status.as_str(), d.orders(None).unwrap().iter().filter(|o| o.status == "cancelled").count()), ("shipped", 1));
        assert_eq!(d.get(1).unwrap().unwrap().count, 4);
    }

    #[test]
    fn keeps_why_an_order_came_back() {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        d.take_orders("sample", &sample()).unwrap();
        d.why(1, "fit").unwrap();
        assert_eq!(d.order(1).unwrap().why, "fit");
        assert!(d.why(1, "<b>").is_err());
        d.why(1, "").unwrap();
        assert_eq!(d.order(1).unwrap().why, "");
    }

    #[test]
    fn unpaid_orders_wait_and_refunds_stop() {
        let (_t, mut d) = db();
        let mut o = sample().remove(0);
        o.is = Is::Unpaid;
        assert_eq!(d.take_orders("s", std::slice::from_ref(&o)).unwrap(), 0);
        assert_eq!(d.order(1).unwrap().status, "hold");
        o.is = Is::Ready;
        d.take_orders("s", std::slice::from_ref(&o)).unwrap();
        assert_eq!(d.order(1).unwrap().status, "ready");
        o.is = Is::Refunded;
        d.take_orders("s", std::slice::from_ref(&o)).unwrap();
        let o = d.order(1).unwrap();
        assert!(o.status == "cancelled" && o.refunded);
    }

    #[test]
    fn addresses_go_after_a_month() {
        let (_t, mut d) = db();
        d.take_orders("s", &sample()[..2]).unwrap();
        d.ship(&[1, 2]).unwrap();
        d.conn.execute("UPDATE orders SET shipped='2020-01-01 00:00:00' WHERE id=1", []).unwrap();
        d.forget_addresses().unwrap();
        assert!(!d.order(1).unwrap().to.whole() && d.order(2).unwrap().to.whole());
        assert_eq!(d.order(1).unwrap().to.name, "Dana Whitlock");
    }

    #[test]
    fn addresses_go_when_the_person_wants() {
        let (_t, mut d) = db();
        d.take_orders("s", &sample()[..1]).unwrap();
        d.ship(&[1]).unwrap();
        d.conn.execute("UPDATE orders SET shipped=?", [(chrono::Local::now() - chrono::Duration::days(10)).format("%Y-%m-%d %H:%M:%S").to_string()]).unwrap();
        for (keep, there) in [("", true), ("11", true), ("9", false)] {
            d.set("keepDays", keep).unwrap();
            d.forget_addresses().unwrap();
            assert_eq!(d.order(1).unwrap().to.whole(), there, "{keep}");
        }
    }

    #[test]
    fn samples_come_and_go_without_touching_anything_real() {
        let (t, mut d) = db();
        // The same part, for real, and an order for it.
        let first: Samples = serde_json::from_str(SAMPLES).unwrap();
        let mine = d.add(Item { sample: false, count: 5, ..first.parts[0].clone() }, "Added").unwrap();
        let real = FromStore { ext: "r1".into(), no: "R-1".into(), lines: vec![Line { sku: mine.part_no.clone(), name: "Bin".into(), count: 1, ..Default::default() }], ..Default::default() };
        d.samples(true).unwrap();
        d.samples(true).unwrap();
        d.take_orders("ebay", &[real]).unwrap();
        let (items, orders) = (d.items().unwrap(), d.orders(None).unwrap());
        assert_eq!((items.len(), orders.len()), (first.parts.len() + 1, first.orders.len() + 1));
        assert_eq!(items.iter().filter(|i| i.sample).count(), first.parts.len());
        for o in &orders {
            assert!(!o.lines.is_empty() && o.lines.iter().all(|l| l.item != 0 && !l.part_no.is_empty()), "{}", o.no);
            assert_eq!(o.lines.iter().any(|l| l.item == mine.id), o.store == "ebay");
            assert_eq!(o.store == "sample", !o.via.is_empty());
            assert_eq!(o.status == "shipped", o.label.state == "practice" && o.label.cost > 0, "{}", o.no);
        }
        assert!(orders.iter().any(|o| o.store == "sample" && o.status == "ready") && orders.iter().any(|o| o.status == "shipped"));
        // Nothing to tell a store, and nothing that could be bought again.
        assert!(d.untold().unwrap().is_empty());
        for o in orders.iter().filter(|o| o.store == "sample" && o.status == "shipped") {
            assert!(d.buying(o.id, "r").is_err());
        }
        // Even a label from a test key leaves nothing for a store to hear.
        let o = orders.iter().find(|o| o.store == "sample" && o.status == "ready").unwrap();
        d.labelled(o.id, &Label { state: "bought".into(), tracking: "9400".into(), ..Default::default() }).unwrap();
        assert!(d.untold().unwrap().is_empty());
        // A spreadsheet with a sample part in it makes a real item.
        let row = Item { name: "x".into(), part_no: first.parts[1].part_no.clone(), place: first.parts[1].place.clone(), count: 3, ..Default::default() };
        assert_eq!(d.import(vec![row], crate::db::Repeat::Add).unwrap().added, 1);
        std::fs::create_dir_all(t.path().join("photos")).unwrap();
        let photo = crate::photos::file(t.path(), items.iter().find(|i| i.sample).unwrap().id);
        std::fs::write(&photo, "x").unwrap();
        d.samples(false).unwrap();
        assert!(!photo.exists());
        let left = d.items().unwrap();
        assert_eq!((left.len(), left.iter().any(|i| i.sample), d.get(mine.id).unwrap().unwrap().count, d.orders(None).unwrap().len()), (2, false, 5, 1));
        d.samples(true).unwrap();
        assert_eq!(d.orders(None).unwrap().len(), first.orders.len() + 1);
    }

    #[test]
    fn a_weight_is_remembered_for_the_same_things() {
        let (_t, mut d) = db();
        d.take_orders("s", &sample()).unwrap();
        let o = d.order(1).unwrap();
        d.parcel(&o.key, &Parcel { ounces: 12.0, long: 6.0, wide: 6.0, high: 5.0 }).unwrap();
        assert_eq!(d.orders(None).unwrap().iter().filter(|o| o.parcel.is_some()).count(), 4);
        assert!(d.parcel("x", &Parcel { ounces: 0.0, ..Default::default() }).is_err());
    }
}

#[cfg(test)]
mod waits {
    use super::*;

    #[test]
    fn what_the_buyer_wrote_and_when_it_waits() {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        let one = |n: &str, said: &str| FromStore { ext: n.into(), no: n.into(), said: said.into(), lines: vec![Line { ext: "x".into(), name: "Belt".into(), count: 1, ..Default::default() }], ..Default::default() };
        d.take_orders("etsy", &[one("1", " Back door, please ")]).unwrap();
        assert_eq!((d.order(1).unwrap().said.as_str(), d.order(1).unwrap().status.as_str()), ("Back door, please", "ready"));
        // An empty answer later doesn't take it away.
        d.take_orders("etsy", &[one("1", "")]).unwrap();
        assert_eq!(d.order(1).unwrap().said, "Back door, please");
        d.set("holdSaid", "1").unwrap();
        d.take_orders("etsy", &[one("2", "Is it black?"), one("3", "")]).unwrap();
        let status = |d: &Db| (1..=3).map(|i| d.order(i).unwrap().status).collect::<Vec<_>>();
        assert_eq!(status(&d), ["ready", "hold", "ready"]);
        // Until a day, and then by itself. Without a day it waits for somebody.
        let day = |n: i64| (chrono::Local::now() + chrono::Duration::days(n)).format("%Y-%m-%d").to_string();
        assert!(d.hold_until(&[2], "soon").is_err());
        d.hold(&[3], true).unwrap();
        d.hold_until(&[2], &day(2)).unwrap();
        assert_eq!((d.wake_held().unwrap(), status(&d)), (0, vec!["ready".to_string(), "hold".into(), "hold".into()]));
        d.hold_until(&[2], &day(0)).unwrap();
        assert_eq!((d.wake_held().unwrap(), status(&d)), (1, vec!["ready".to_string(), "ready".into(), "hold".into()]));
        d.give_to(&[1, 2], " Ann ").unwrap();
        assert_eq!((d.order(1).unwrap().whose, d.order(3).unwrap().whose), ("Ann".to_string(), String::new()));
    }
}
