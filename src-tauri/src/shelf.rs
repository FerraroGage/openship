//! Work at the shelves: a delivery that is scanned in, a shelf that is counted, what was ordered from a supplier and
//! is still on its way, and kits. A kit is a product that is made of other parts when it is packed. It has no count of
//! its own: there are as many as its parts allow, and shipping one takes its parts off the shelf.

use crate::db::{now, Db, Item};
use crate::orders::{Line, Order};
use crate::{say, station, Out, St};
use anyhow::{bail, ensure, Context, Result};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tauri::{AppHandle, Emitter};

pub const TABLES: &str = "CREATE TABLE IF NOT EXISTS kits(kit INTEGER NOT NULL, item INTEGER NOT NULL, count INTEGER NOT NULL, PRIMARY KEY(kit,item));
 CREATE TABLE IF NOT EXISTS buys(id INTEGER PRIMARY KEY AUTOINCREMENT, who TEXT NOT NULL, at TEXT NOT NULL, done TEXT NOT NULL DEFAULT '', sample INTEGER NOT NULL DEFAULT 0);
 CREATE TABLE IF NOT EXISTS buy_lines(buy INTEGER NOT NULL, item INTEGER NOT NULL, count INTEGER NOT NULL, came INTEGER NOT NULL DEFAULT 0, PRIMARY KEY(buy,item));";

/// So many of one part.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    pub item: i64,
    pub count: i64,
}

/// A part that goes into a kit, the way the person who packs needs to see it.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inside {
    pub item: i64,
    /// In one kit.
    pub count: i64,
    pub name: String,
    pub part_no: String,
    pub place: String,
    /// Whether the number on each one is noted before it ships.
    pub serials: bool,
    /// One lot number for all of them, in place of a number on each.
    pub lot: bool,
    /// How to pack it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub care: String,
}

/// What was ordered from a supplier.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Buy {
    pub id: i64,
    pub who: String,
    pub at: String,
    /// When all of it had come, or nobody waited for the rest any more.
    pub done: String,
    pub lines: Vec<BuyLine>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct BuyLine {
    pub item: i64,
    pub count: i64,
    pub came: i64,
}

const KIT: &str = "A kit has no count of its own. It goes by the parts in it.";

/// The same part twice becomes one line, in the order they came.
fn together(lines: &[Piece]) -> Vec<Piece> {
    let mut all: Vec<Piece> = vec![];
    for l in lines {
        match all.iter_mut().find(|x| x.item == l.item) {
            Some(x) => x.count += l.count,
            None => all.push(l.clone()),
        }
    }
    all
}

impl Db {
    pub fn kits(&self) -> Result<HashMap<i64, Vec<Piece>>> {
        let mut q = self.conn.prepare("SELECT kit,item,count FROM kits ORDER BY rowid")?;
        let mut all: HashMap<i64, Vec<Piece>> = HashMap::new();
        for r in q.query_map([], |r| Ok((r.get::<_, i64>(0)?, Piece { item: r.get(1)?, count: r.get(2)? })))? {
            let (kit, p) = r?;
            all.entry(kit).or_default().push(p);
        }
        Ok(all)
    }

    /// Gives each kit what is in it, and as many as its parts allow.
    pub fn fill_kits(&self, items: &mut [Item]) -> Result<()> {
        let kits = self.kits()?;
        if kits.is_empty() {
            return Ok(());
        }
        let shelf: HashMap<i64, i64> = {
            let mut q = self.conn.prepare("SELECT id,count FROM items WHERE deleted IS NULL")?;
            let v = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
            v
        };
        for i in items {
            if let Some(k) = kits.get(&i.id) {
                i.count = enough(k, |p| shelf.get(&p).copied().unwrap_or(0));
                i.kit = k.clone();
            }
        }
        Ok(())
    }

    /// What is in the kits on these orders.
    pub fn open_kits(&self, orders: &mut [Order]) -> Result<()> {
        let kits = self.kits()?;
        if kits.is_empty() {
            return Ok(());
        }
        let mut q = self.conn.prepare("SELECT id,name,part_no,place,serials<>'',serials='lot',care FROM items WHERE id IN (SELECT item FROM kits)")?;
        let parts: HashMap<i64, Inside> = q.query_map([], |r| Ok((r.get(0)?, Inside { item: r.get(0)?, count: 0, name: r.get(1)?, part_no: r.get(2)?, place: r.get(3)?, serials: r.get(4)?, lot: r.get(5)?, care: r.get(6)? })))?.collect::<rusqlite::Result<_>>()?;
        for l in orders.iter_mut().flat_map(|o| &mut o.lines) {
            if let Some(k) = kits.get(&l.item) {
                l.inside = k.iter().filter_map(|p| parts.get(&p.item).map(|i| Inside { count: p.count, ..i.clone() })).collect();
            }
        }
        Ok(())
    }

    /// Takes what one line of an order needs off the shelf, or puts it back.
    pub fn shelve(&self, l: &Line, back: bool, real: bool, order: &str, from: &str) -> Result<()> {
        let kit = self.kits()?.remove(&l.item);
        let parts = kit.clone().unwrap_or_else(|| vec![Piece { item: l.item, count: 1 }]);
        for p in parts {
            let n = p.count * l.count;
            // A practice order never takes anything real off the shelf.
            if self.conn.execute("UPDATE items SET count=MAX(0,count+?) WHERE id=? AND (sample=1 OR ?)", params![if back { n } else { -n }, p.item, real])? == 0 {
                continue;
            }
            self.room_by(p.item, from, if back { n } else { -n })?;
            self.trim_rooms(p.item)?;
            if back {
                self.log(p.item, "count", "", &format!("{n} back on the shelf, the label for order {order} was cancelled"))?;
            } else {
                self.log(p.item, "sold", "", &format!("Shipped {n} for order {order}{}", if kit.is_some() { ", in a kit" } else { "" }))?;
            }
        }
        if kit.is_some() && !back {
            self.log(l.item, "sold", "", &format!("Shipped {} for order {order}", l.count))?;
        }
        Ok(())
    }

    /// Makes a kit out of a product, or a product out of a kit when nothing is left in it.
    pub fn kit_set(&mut self, kit: i64, parts: &[Piece]) -> Result<()> {
        let it = self.get(kit)?.context("This item is gone.")?;
        let (parts, kits) = (together(parts), self.kits()?);
        for p in &parts {
            let i = self.get(p.item)?.filter(|i| i.deleted.is_none() && i.sample == it.sample).context("One of these parts is gone.")?;
            ensure!(p.item != kit, "A kit can't be inside itself.");
            ensure!(!kits.contains_key(&p.item), "{} is a kit itself. Add its parts instead.", i.name);
            ensure!((1..=1000).contains(&p.count), "How many of {} go in one kit?", i.name);
        }
        ensure!(parts.is_empty() || !kits.values().flatten().any(|p| p.item == kit), "{} is part of another kit, so it can't be one itself.", it.name);
        let t = self.conn.transaction()?;
        t.execute("DELETE FROM kits WHERE kit=?", [kit])?;
        for p in &parts {
            t.execute("INSERT INTO kits(kit,item,count) VALUES(?,?,?)", params![kit, p.item, p.count])?;
        }
        // Its old count means nothing any more, and neither does what the parts allowed.
        if parts.is_empty() != it.kit.is_empty() {
            t.execute("UPDATE items SET count=0 WHERE id=?", [kit])?;
        }
        t.commit()?;
        self.undo.clear();
        if parts.is_empty() != it.kit.is_empty() {
            self.log(kit, "kit", "", if parts.is_empty() { "No kit any more" } else { "Made into a kit" })?;
        }
        Ok(())
    }

    /// Puts what came on the shelf. With the order it belongs to, that knows what is still on its way.
    pub fn stock_in(&mut self, lines: &[Piece], buy: Option<i64>, at: &str) -> Result<i64> {
        let lines = together(lines);
        let who: Option<String> = match buy {
            Some(id) => Some(self.conn.query_row("SELECT who FROM buys WHERE id=? AND done=''", [id], |r| r.get(0)).context("This order isn't open any more.")?),
            None => None,
        };
        let all = lines.iter().map(|l| l.count).sum();
        self.step(|d, before| {
            for l in &lines {
                ensure!((1..=1_000_000).contains(&l.count), "How many came?");
                let old = d.get(l.item)?.filter(|i| i.deleted.is_none()).context("One of these parts is gone.")?;
                ensure!(old.kit.is_empty(), "{}: {KIT}", old.name);
                d.conn.execute("UPDATE items SET count=count+? WHERE id=?", params![l.count, l.item])?;
                d.room_by(l.item, at, l.count)?;
                d.log(l.item, "in", "", &match who.as_deref() {
                    Some(w) if !w.is_empty() => format!("{} came in from {w}", l.count),
                    _ => format!("{} came in", l.count),
                })?;
                if let Some(b) = buy {
                    d.conn.execute("UPDATE buy_lines SET came=came+? WHERE buy=? AND item=?", params![l.count, b, l.item])?;
                }
                before.push((l.item, Some(old)));
            }
            if let Some(b) = buy {
                d.conn.execute("UPDATE buys SET done=? WHERE id=? AND NOT EXISTS(SELECT 1 FROM buy_lines WHERE buy=buys.id AND came<count)", params![now(), b])?;
            }
            Ok(())
        })?;
        // Undo knows about counts, not about what was ordered.
        if buy.is_some() {
            self.undo.clear();
        }
        Ok(all)
    }

    /// A shelf was counted: these are the counts now. Gives back how many were different.
    pub fn stock_counted(&mut self, lines: &[Piece]) -> Result<usize> {
        let mut n = 0;
        self.step(|d, before| {
            for l in lines {
                ensure!((0..=1_000_000).contains(&l.count), "How many are there?");
                let old = d.get(l.item)?.filter(|i| i.deleted.is_none()).context("One of these parts is gone.")?;
                ensure!(old.kit.is_empty(), "{}: {KIT}", old.name);
                if old.count == l.count {
                    continue;
                }
                d.conn.execute("UPDATE items SET count=? WHERE id=?", params![l.count, l.item])?;
                d.log(l.item, "counted", "", &format!("Counted {}, there should have been {}", l.count, old.count))?;
                before.push((l.item, Some(old)));
                n += 1;
            }
            Ok(())
        })?;
        Ok(n)
    }

    /// What was ordered: all that is on its way, and the last ones that came.
    pub fn buys(&self) -> Result<Vec<Buy>> {
        let mut q = self.conn.prepare("SELECT id,who,at,done FROM buys WHERE sample=? ORDER BY done<>'', id DESC LIMIT 60")?;
        let mut all: Vec<Buy> = q.query_map([self.mockup()], |r| Ok(Buy { id: r.get(0)?, who: r.get(1)?, at: r.get(2)?, done: r.get(3)?, lines: vec![] }))?.collect::<rusqlite::Result<_>>()?;
        let mut q = self.conn.prepare("SELECT item,count,came FROM buy_lines WHERE buy=? ORDER BY rowid")?;
        for b in &mut all {
            b.lines = q.query_map([b.id], |r| Ok(BuyLine { item: r.get(0)?, count: r.get(1)?, came: r.get(2)? }))?.collect::<rusqlite::Result<_>>()?;
        }
        Ok(all)
    }

    pub fn buy_add(&mut self, who: &str, lines: &[Piece]) -> Result<i64> {
        let lines = together(lines);
        ensure!(!lines.is_empty(), "There is nothing on this list.");
        let made_up = self.mockup();
        for l in &lines {
            ensure!((1..=1_000_000).contains(&l.count), "How many did you order?");
            ensure!(self.get(l.item)?.is_some_and(|i| i.deleted.is_none() && i.sample == made_up && i.kit.is_empty()), "One of these parts can't be ordered.");
        }
        let t = self.conn.transaction()?;
        t.execute("INSERT INTO buys(who,at,sample) VALUES(?,?,?)", params![who.trim(), now(), made_up])?;
        let id = t.last_insert_rowid();
        for l in &lines {
            t.execute("INSERT INTO buy_lines(buy,item,count) VALUES(?,?,?)", params![id, l.item, l.count])?;
        }
        t.commit()?;
        Ok(id)
    }

    /// The rest isn't coming. An order that nothing came from is forgotten.
    pub fn buy_end(&self, id: i64) -> Result<()> {
        let came: i64 = self.conn.query_row("SELECT COALESCE(SUM(came),0) FROM buy_lines WHERE buy=?", [id], |r| r.get(0))?;
        if came > 0 {
            self.conn.execute("UPDATE buys SET done=? WHERE id=? AND done=''", params![now(), id])?;
        } else if self.conn.execute("DELETE FROM buys WHERE id=? AND done=''", [id])? > 0 {
            self.conn.execute("DELETE FROM buy_lines WHERE buy=?", [id])?;
        } else {
            bail!("This order isn't open any more.");
        }
        Ok(())
    }
}

/// How many kits can be made of what there is.
pub fn enough(kit: &[Piece], there: impl Fn(i64) -> i64) -> i64 {
    kit.iter().map(|p| there(p.item).max(0) / p.count.max(1)).min().unwrap_or(0)
}

#[tauri::command(async)]
pub fn stock_in(s: St, lines: Vec<Piece>, buy: Option<i64>, at: Option<String>) -> Out<i64> {
    say(s.with(|d| d.stock_in(&lines, buy, at.as_deref().unwrap_or(""))))
}

#[tauri::command(async)]
pub fn stock_counted(s: St, lines: Vec<Piece>) -> Out<usize> {
    say(s.with(|d| d.stock_counted(&lines)))
}

#[tauri::command(async)]
pub fn buys_now(s: St) -> Out<Vec<Buy>> {
    say(s.with(|d| d.buys()))
}

#[tauri::command(async)]
pub fn buy_add(s: St, who: String, lines: Vec<Piece>) -> Out<i64> {
    say(s.with(|d| d.buy_add(&who, &lines)))
}

#[tauri::command(async)]
pub fn buy_end(s: St, id: i64) -> Out<()> {
    say(s.with(|d| d.buy_end(id)))
}

#[tauri::command(async)]
pub fn kit_set(app: AppHandle, s: St, id: i64, parts: Vec<Piece>) -> Out<()> {
    say(s.with(|d| d.kit_set(id, &parts)))?;
    // Orders on the table show what goes into the box.
    station::arrived(&app);
    let _ = app.emit("orders", ());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orders::{FromStore, Label};

    fn p(item: i64, count: i64) -> Piece {
        Piece { item, count }
    }

    fn db() -> (tempfile::TempDir, Db) {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Db::open(dir.path()).unwrap();
        for (name, no, count) in [("Pump", "P1", 5), ("Clamp", "C1", 9), ("Pump kit", "K1", 0)] {
            d.add(Item { name: name.into(), part_no: no.into(), count, place: format!("Shelf {no}"), ..Default::default() }, "Added").unwrap();
        }
        (dir, d)
    }

    fn counts(d: &Db) -> Vec<i64> {
        (1..=3).map(|i| d.get(i).unwrap().unwrap().count).collect()
    }

    fn order(ext: &str, sku: &str, count: i64) -> FromStore {
        FromStore { ext: ext.into(), no: ext.into(), lines: vec![Line { ext: "1".into(), sku: sku.into(), name: sku.into(), count, ..Default::default() }], ..Default::default() }
    }

    #[test]
    fn deliveries_and_counting() {
        let (_t, mut d) = db();
        assert_eq!(d.stock_in(&[p(1, 2), p(2, 1), p(1, 1)], None, "").unwrap(), 4);
        assert_eq!(counts(&d), [8, 10, 0]);
        d.undo().unwrap();
        assert_eq!(counts(&d), [5, 9, 0]);
        // One that can't be counted in leaves everything as it was.
        assert!(d.stock_in(&[p(1, 2), p(99, 1)], None, "").is_err());
        assert!(d.stock_in(&[p(1, -2)], None, "").is_err());
        assert_eq!(counts(&d), [5, 9, 0]);
        assert_eq!(d.stock_counted(&[p(1, 4), p(2, 9)]).unwrap(), 1);
        assert_eq!((counts(&d), d.history(1).unwrap()[0].what.as_str()), (vec![4, 9, 0], "Counted 4, there should have been 5"));
    }

    #[test]
    fn what_was_ordered_comes_in_parts() {
        let (_t, mut d) = db();
        let id = d.buy_add(" Marcone ", &[p(1, 10), p(2, 4)]).unwrap();
        d.stock_in(&[p(1, 6)], Some(id), "").unwrap();
        let b = &d.buys().unwrap()[0];
        assert_eq!((b.who.as_str(), b.done.as_str(), b.lines[0].came, b.lines[1].came), ("Marcone", "", 6, 0));
        assert!(d.history(1).unwrap()[0].what.contains("6 came in from Marcone"));
        d.stock_in(&[p(1, 4), p(2, 5)], Some(id), "").unwrap();
        assert!(!d.buys().unwrap()[0].done.is_empty());
        assert_eq!(counts(&d), [15, 14, 0]);
        // It is closed, and nothing is counted twice.
        assert!(d.stock_in(&[p(1, 4)], Some(id), "").is_err());
        assert_eq!(counts(&d), [15, 14, 0]);
        let two = d.buy_add("", &[p(1, 1)]).unwrap();
        d.buy_end(two).unwrap();
        assert!(d.buy_end(two).is_err());
        assert_eq!(d.buys().unwrap().len(), 1);
        assert!(d.buy_add("x", &[]).is_err());
    }

    #[test]
    fn a_kit_is_its_parts() {
        let (_t, mut d) = db();
        assert!(d.kit_set(3, &[p(3, 1)]).is_err());
        d.kit_set(3, &[p(1, 1), p(2, 2)]).unwrap();
        assert_eq!(counts(&d), [5, 9, 4]);
        assert!(d.kit_set(1, &[p(3, 1)]).is_err() && d.kit_set(1, &[p(2, 1)]).is_err());
        assert!(d.stock_in(&[p(3, 1)], None, "").is_err() && d.stock_counted(&[p(3, 1)]).is_err() && d.buy_add("", &[p(3, 1)]).is_err());
        assert!(d.raise(3, 1).is_err());
        // The rest of it can still be changed.
        let k = d.get(3).unwrap().unwrap();
        d.save(Item { place: "Table".into(), count: 77, ..k }).unwrap();
        assert_eq!(counts(&d), [5, 9, 4]);
        // Two kits in an order: their parts are promised, shipped and come back.
        d.take_orders("ebay", &[order("a", "K1", 2)]).unwrap();
        let o = d.order(1).unwrap();
        assert_eq!(o.lines[0].inside.iter().map(|i| (i.name.as_str(), i.count)).collect::<Vec<_>>(), [("Pump", 1), ("Clamp", 2)]);
        d.buying(1, "r").unwrap();
        d.labelled(1, &Label { state: "bought".into(), ..Default::default() }).unwrap();
        assert_eq!(counts(&d), [3, 5, 2]);
        assert!(d.history(2).unwrap()[0].what.contains("Shipped 4 for order a, in a kit"));
        d.unship(1).unwrap();
        assert_eq!(counts(&d), [5, 9, 4]);
        // A part in the trash can't go into a kit.
        d.trash(2, true).unwrap();
        assert_eq!(d.get(3).unwrap().unwrap().count, 0);
        d.trash(2, false).unwrap();
        d.kit_set(3, &[]).unwrap();
        assert_eq!((counts(&d), d.get(3).unwrap().unwrap().kit.len()), (vec![5, 9, 0], 0));
        d.raise(3, 1).unwrap();
    }
}
