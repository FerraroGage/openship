//! Stock in more than one building. The count of a part is all there is of it, and this says how many of those are at
//! one of the other addresses that orders ship from. The rest is at the main one. So whoever has one address never
//! notices any of it, and an address that is taken away gives its parts back to the main one by itself.

use crate::db::{Db, Item};
use crate::orders::Order;
use crate::{say, Out, St};
use anyhow::{ensure, Context, Result};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use std::collections::HashMap;
use tauri::{AppHandle, Emitter};

pub const TABLES: &str = "CREATE TABLE IF NOT EXISTS rooms(item INTEGER NOT NULL, place TEXT NOT NULL, count INTEGER NOT NULL, PRIMARY KEY(item,place));";

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Room {
    /// The number of the address, never the main one.
    pub place: String,
    pub count: i64,
}

impl Db {
    pub fn fill_rooms(&self, items: &mut [Item]) -> Result<()> {
        let mut q = self.conn.prepare("SELECT item,place,count FROM rooms WHERE count>0 ORDER BY place")?;
        let rows = q.query_map([], |r| Ok((r.get::<_, i64>(0)?, Room { place: r.get(1)?, count: r.get(2)? })))?.collect::<rusqlite::Result<Vec<_>>>()?;
        if rows.is_empty() {
            return Ok(());
        }
        let there: Vec<String> = self.places().iter().map(|p| p.id.clone()).filter(|p| !p.is_empty()).collect();
        let mut all: HashMap<i64, Vec<Room>> = HashMap::new();
        for (item, r) in rows.into_iter().filter(|(_, r)| there.contains(&r.place)) {
            all.entry(item).or_default().push(r);
        }
        for i in items.iter_mut().filter(|i| i.kit.is_empty()) {
            let mut left = i.count;
            for mut r in all.remove(&i.id).unwrap_or_default() {
                // A smaller count that was typed in is right, and the buildings have to share it.
                r.count = r.count.min(left);
                left -= r.count;
                if r.count > 0 {
                    i.rooms.push(r);
                }
            }
        }
        Ok(())
    }

    /// So many of a part are in this building from now on. How many there are of it in all stays the same.
    pub fn room_set(&self, item: i64, place: &str, count: i64) -> Result<()> {
        ensure!(!place.is_empty() && self.places().real(place) == place, "That address isn't there any more.");
        let i = self.get(item)?.filter(|i| i.deleted.is_none()).context("This item is gone.")?;
        ensure!(i.kit.is_empty(), "A kit has no count of its own. It goes by the parts in it.");
        let was = i.rooms.iter().find(|r| r.place == place).map_or(0, |r| r.count);
        let most = i.count - i.rooms.iter().map(|r| r.count).sum::<i64>() + was;
        ensure!((0..=most).contains(&count), "Only {most} can be there. Change the count of the part first.");
        self.in_room(item, place, count)?;
        if was != count {
            let p = self.places();
            let name = |id: &str| Some(p.get(id).title.clone()).filter(|t| !t.is_empty()).unwrap_or("the main address".into());
            self.log(item, "room", "", &if count > was { format!("{} moved to {}", count - was, name(place)) } else { format!("{} moved from {} to {}", was - count, name(place), name("")) })?;
        }
        Ok(())
    }

    fn in_room(&self, item: i64, place: &str, count: i64) -> Result<()> {
        if count > 0 {
            self.conn.execute("INSERT OR REPLACE INTO rooms(item,place,count) VALUES(?,?,?)", params![item, place, count])?;
        } else {
            self.conn.execute("DELETE FROM rooms WHERE item=? AND place=?", params![item, place])?;
        }
        Ok(())
    }

    /// More never stands in a building than there is of a part, also after its count went down.
    pub fn trim_rooms(&self, item: i64) -> Result<()> {
        self.conn.execute("UPDATE rooms SET count=MIN(count,(SELECT count FROM items WHERE id=?1)) WHERE item=?1", [item])?;
        Ok(())
    }

    /// Some of a part came to a building or left it. The count of the part itself is changed by whoever asks.
    pub fn room_by(&self, item: i64, place: &str, by: i64) -> Result<()> {
        if place.is_empty() || by == 0 {
            return Ok(());
        }
        let was: Option<i64> = self.conn.query_row("SELECT count FROM rooms WHERE item=? AND place=?", params![item, place], |r| r.get(0)).optional()?;
        self.in_room(item, place, (was.unwrap_or(0) + by).max(0))
    }

    /// Sends new orders from the building that has everything for them, when the main one hasn't. Whatever a person or
    /// a rule picked stays.
    pub fn route(&self, ids: &[i64]) -> Result<()> {
        if self.number("fromStock", 0) != 1 || ids.is_empty() {
            return Ok(());
        }
        let places = self.places();
        let others: Vec<&str> = places.iter().map(|p| p.id.as_str()).filter(|p| !p.is_empty()).collect();
        if others.is_empty() {
            return Ok(());
        }
        // What is there now, less what waiting orders will take.
        let mut there: HashMap<(i64, &str), i64> = HashMap::new();
        for i in self.items()?.iter().filter(|i| i.deleted.is_none()) {
            there.insert((i.id, ""), i.count - i.rooms.iter().map(|r| r.count).sum::<i64>());
            for r in &i.rooms {
                if let Some(p) = others.iter().find(|p| **p == r.place) {
                    there.insert((i.id, p), r.count);
                }
            }
        }
        let waits = self.orders_shown()?.into_iter().filter(|o| matches!(o.status.as_str(), "ready" | "hold") && matches!(o.label.state.as_str(), "" | "practice"));
        let (new, old): (Vec<Order>, Vec<Order>) = waits.partition(|o| ids.contains(&o.id) && o.from.is_empty());
        let mut take = |o: &Order, from: &str| for (item, n) in needs(o) {
            let at = others.iter().copied().find(|p| *p == from).unwrap_or("");
            *there.entry((item, at)).or_default() -= n;
        };
        old.iter().for_each(|o| take(o, &o.from));
        for o in new {
            let need = needs(&o);
            let has = |p: &str| need.iter().all(|(item, n)| there.get(&(*item, others.iter().copied().find(|x| *x == p).unwrap_or(""))).copied().unwrap_or(0) >= *n);
            let at = if need.is_empty() || has("") { "" } else { others.iter().copied().find(|p| has(p)).unwrap_or("") };
            if !at.is_empty() {
                self.send_from(&[o.id], at)?;
            }
            for (item, n) in need {
                *there.entry((item, at)).or_default() -= n;
            }
        }
        Ok(())
    }
}

/// How many of each known part go into this box.
fn needs(o: &Order) -> HashMap<i64, i64> {
    let mut all = HashMap::new();
    for l in &o.lines {
        if l.inside.is_empty() {
            if l.item != 0 {
                *all.entry(l.item).or_default() += l.count;
            }
        } else {
            for p in &l.inside {
                *all.entry(p.item).or_default() += p.count * l.count;
            }
        }
    }
    all
}

#[tauri::command(async)]
pub fn room_set(app: AppHandle, s: St, item: i64, place: String, count: i64) -> Out<()> {
    say(s.with(|d| d.room_set(item, &place, count)))?;
    let _ = app.emit("orders", ());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orders::{FromStore, Is, Label, Line};

    #[test]
    fn a_part_can_be_in_two_buildings() {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        d.set("from", r#"{"name":"Shop","street1":"1 Main St","city":"Boise","state":"ID","zip":"83702","country":"US","phone":"1"}"#).unwrap();
        d.set("froms", r#"[{"id":"2","title":"Garage","street1":"9 Side St","city":"Kent","state":"WA","zip":"98030"}]"#).unwrap();
        d.set("fromStock", "1").unwrap();
        let mut part = |n: &str, count| d.add(Item { name: n.into(), part_no: n.into(), count, ..Default::default() }, "Added").unwrap().id;
        let (a, b) = (part("A1", 5), part("B1", 2));
        assert!(d.room_set(a, "7", 1).is_err() && d.room_set(a, "", 1).is_err() && d.room_set(a, "2", 6).is_err());
        d.room_set(a, "2", 3).unwrap();
        d.room_set(b, "2", 1).unwrap();
        let at = |d: &Db, i| { let i = d.get(i).unwrap().unwrap(); (i.count, i.rooms.iter().map(|r| r.count).sum::<i64>()) };
        assert_eq!((at(&d, a), at(&d, b)), ((5, 3), (2, 1)));
        // Two are at the main address, so the second order that wants two goes from the garage, and the third has to wait.
        let one = |n: &str, l: &[(&str, i64)]| FromStore { ext: n.into(), no: n.into(), is: Is::Ready, lines: l.iter().map(|(s, c)| Line { ext: s.to_string(), sku: s.to_string(), name: s.to_string(), count: *c, ..Default::default() }).collect(), ..Default::default() };
        d.take_orders("ebay", &[one("1", &[("A1", 2)]), one("2", &[("A1", 2)]), one("3", &[("A1", 2), ("B1", 1)])]).unwrap();
        let from = |d: &Db| { let mut l: Vec<_> = d.orders_shown().unwrap().into_iter().map(|o| (o.no, o.from)).collect(); l.sort(); l.into_iter().map(|x| x.1).collect::<Vec<_>>() };
        assert_eq!(from(&d), ["", "2", ""]);
        // What ships comes off the shelf of its own building, and goes back there when the label is cancelled.
        let id = d.orders_shown().unwrap().iter().find(|o| o.no == "2").unwrap().id;
        d.labelled(id, &Label { state: "bought".into(), tracking: "T".into(), ..Default::default() }).unwrap();
        assert_eq!(at(&d, a), (3, 1));
        d.unship(id).unwrap();
        assert_eq!(at(&d, a), (5, 3));
        // A smaller count is right, and more never stands in a building than there is.
        let i = Item { count: 2, ..d.get(a).unwrap().unwrap() };
        d.save(i).unwrap();
        assert_eq!(at(&d, a), (2, 2));
        d.raise(a, 4).unwrap();
        assert_eq!(at(&d, a), (6, 2));
        // Without the building, everything is at the main one.
        d.set("froms", "[]").unwrap();
        assert_eq!(at(&d, a), (6, 0));
    }
}
