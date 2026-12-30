//! Serial and lot numbers: which ones went out with which order. A part says whether it wants one on each, or one for
//! all of them in a box. A number belongs to an order and a part, so it stays right when a store sends the order again, and it
//! works for the parts in a kit too.

use crate::db::Db;
use crate::orders::Order;
use crate::{say, station, App, Out, St};
use anyhow::{ensure, Result};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use std::collections::HashMap;
use tauri::{AppHandle, Emitter};

pub const TABLES: &str = "
    CREATE TABLE IF NOT EXISTS serials(
      id INTEGER PRIMARY KEY, ord INTEGER NOT NULL, item INTEGER NOT NULL, no TEXT NOT NULL, at TEXT NOT NULL);
    CREATE INDEX IF NOT EXISTS serials_ord ON serials(ord);
    CREATE INDEX IF NOT EXISTS serials_no ON serials(no);";

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Serial {
    pub item: i64,
    pub no: String,
}

/// How a number is kept: no spaces around it, and capitals, because the same plate gets typed both ways.
fn tidy(no: &str) -> String {
    no.split_whitespace().collect::<Vec<_>>().join(" ").to_uppercase()
}

/// How many of each part in this order need a number. Of a lot, one number is enough for all of them.
pub fn needed(o: &Order) -> HashMap<i64, i64> {
    let mut all = HashMap::new();
    let mut put = |item, n, lot| {
        let x = all.entry(item).or_default();
        *x = if lot { 1 } else { *x + n };
    };
    for l in &o.lines {
        if l.inside.is_empty() {
            if l.serials {
                put(l.item, l.count, l.lot);
            }
        } else {
            for p in l.inside.iter().filter(|p| p.serials) {
                put(p.item, p.count * l.count, p.lot);
            }
        }
    }
    all
}

/// Whether this part has a lot number, which many orders share.
fn lot(o: &Order, item: i64) -> bool {
    o.lines.iter().any(|l| l.lot && l.item == item || l.inside.iter().any(|p| p.lot && p.item == item))
}

/// How many are still missing.
pub fn lacks(o: &Order) -> i64 {
    needed(o).into_iter().map(|(item, n)| (n - o.serials.iter().filter(|s| s.item == item).count() as i64).max(0)).sum()
}

impl Db {
    pub fn serials(&self) -> Result<HashMap<i64, Vec<Serial>>> {
        let mut q = self.conn.prepare("SELECT ord,item,no FROM serials ORDER BY id")?;
        let mut all: HashMap<i64, Vec<Serial>> = HashMap::new();
        for r in q.query_map([], |r| Ok((r.get(0)?, Serial { item: r.get(1)?, no: r.get(2)? })))? {
            let (ord, s): (i64, Serial) = r?;
            all.entry(ord).or_default().push(s);
        }
        Ok(all)
    }

    /// The numbers of one part in one order, in place of those from before.
    pub fn set_serials(&mut self, ord: i64, item: i64, nos: &[String]) -> Result<()> {
        let o = self.order(ord)?;
        let most = needed(&o).get(&item).copied().unwrap_or_default().max(o.serials.iter().filter(|s| s.item == item).count() as i64);
        let nos: Vec<String> = nos.iter().map(|n| tidy(n)).filter(|n| !n.is_empty()).collect();
        ensure!(nos.iter().all(|n| n.len() <= 60), "That is too long for a serial number.");
        for (k, n) in nos.iter().enumerate().filter(|_| !lot(&o, item)) {
            ensure!(!nos[..k].contains(n), "{n} is there already.");
            // The same number can go out twice only when the first order came back or never left.
            let other: Option<String> = self
                .conn
                .query_row("SELECT o.no FROM serials s JOIN orders o ON o.id=s.ord WHERE s.no=? AND s.item=? AND s.ord<>? AND o.status<>'cancelled' AND o.refunded=0 AND o.why='' LIMIT 1", params![n, item, ord], |r| r.get(0))
                .optional()?;
            if let Some(no) = other {
                anyhow::bail!("{n} is already on order {no}.");
            }
        }
        ensure!(nos.len() as i64 <= most, "This order needs only {most} of these.");
        let t = self.conn.transaction()?;
        t.execute("DELETE FROM serials WHERE ord=? AND item=?", params![ord, item])?;
        for n in &nos {
            t.execute("INSERT INTO serials(ord,item,no,at) VALUES(?,?,?,datetime('now','localtime'))", params![ord, item, n])?;
        }
        Ok(t.commit()?)
    }
}

/// Keeps them, and tells the packing list how many are still missing.
pub fn keep(app: &AppHandle, s: &App, id: i64, item: i64, nos: &[String]) -> Result<()> {
    let left = s.with(|d| {
        d.set_serials(id, item, nos)?;
        Ok(lacks(&d.order(id)?))
    })?;
    if let Some(r) = &mut *s.station.run.lock().unwrap() {
        r.lacks(id, left);
    }
    station::show(app);
    let _ = app.emit("orders", ());
    Ok(())
}

#[tauri::command(async)]
pub fn serial_set(app: AppHandle, s: St, id: i64, item: i64, nos: Vec<String>) -> Out<()> {
    say(keep(&app, &s, id, item, &nos))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Item;
    use crate::orders::{FromStore, Line};
    use crate::shelf::Piece;

    #[test]
    fn numbers_go_with_the_order() {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        let pump = d.add(Item { name: "Pump".into(), part_no: "P1".into(), count: 9, serials: "1".into(), ..Default::default() }, "Added").unwrap().id;
        let belt = d.add(Item { name: "Belt".into(), part_no: "B1".into(), count: 9, ..Default::default() }, "Added").unwrap().id;
        let kit = d.add(Item { name: "Set".into(), part_no: "K1".into(), ..Default::default() }, "Added").unwrap().id;
        d.kit_set(kit, &[Piece { item: pump, count: 1 }, Piece { item: belt, count: 2 }]).unwrap();
        let one = |n: &str, sku: &str, count| FromStore { ext: n.into(), no: n.into(), lines: vec![Line { ext: "x".into(), sku: sku.into(), name: sku.into(), count, ..Default::default() }], ..Default::default() };
        let all = [one("1", "P1", 2), one("2", "K1", 1), one("3", "B1", 1)];
        d.take_orders("shopify", &all).unwrap();
        let left = |d: &Db| (1..=3).map(|i| lacks(&d.order(i).unwrap())).collect::<Vec<_>>();
        assert_eq!(left(&d), [2, 1, 0]);
        d.set_serials(1, pump, &["  ab  12 ".into(), "".into(), "C3".into()]).unwrap();
        d.set_serials(2, pump, &["d4".into()]).unwrap();
        assert_eq!(left(&d), [0, 0, 0]);
        assert_eq!(d.order(1).unwrap().serials, [Serial { item: pump, no: "AB 12".into() }, Serial { item: pump, no: "C3".into() }]);
        let why = |r: Result<()>| r.unwrap_err().to_string();
        assert_eq!(why(d.set_serials(2, pump, &["c3".into()])), "C3 is already on order 1.");
        assert_eq!(why(d.set_serials(1, pump, &["X".into(), "x".into()])), "X is there already.");
        assert_eq!(why(d.set_serials(2, pump, &["X".into(), "Y".into()])), "This order needs only 1 of these.");
        assert_eq!(why(d.set_serials(3, belt, &["X".into()])), "This order needs only 0 of these.");
        // The store sends it again, and they stay.
        d.take_orders("shopify", &all).unwrap();
        assert_eq!(left(&d), [0, 0, 0]);
        // One that came back can be sold again.
        d.conn.execute("UPDATE orders SET why='wrong' WHERE id=1", []).unwrap();
        d.set_serials(2, pump, &["c3".into()]).unwrap();
        // A lot is one number for all of them, and the next order may have the same one.
        let as_ = |d: &mut Db, how: &str| { let i = Item { serials: how.into(), ..d.get(pump).unwrap().unwrap() }; d.save(i).unwrap(); };
        as_(&mut d, "lot");
        d.set_serials(1, pump, &[]).unwrap();
        d.set_serials(2, pump, &[]).unwrap();
        assert_eq!(left(&d), [1, 1, 0]);
        d.set_serials(1, pump, &["l-7".into()]).unwrap();
        d.set_serials(2, pump, &["l-7".into()]).unwrap();
        assert_eq!(left(&d), [0, 0, 0]);
        as_(&mut d, "1");
        d.set_serials(1, pump, &["ab 12".into(), "c4".into()]).unwrap();
        // Unticked, nothing is asked for any more, and what was noted stays.
        let i = Item { serials: String::new(), ..d.get(pump).unwrap().unwrap() };
        d.save(i).unwrap();
        d.set_serials(2, pump, &[]).unwrap();
        assert_eq!((left(&d), d.order(1).unwrap().serials.len()), (vec![0, 0, 0], 2));
    }
}
