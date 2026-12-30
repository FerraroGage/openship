//! What came back: how many of each thing went back on the shelf and how many are no good. The count on the shelf goes up
//! by itself, and it follows when the entry is changed later. The money goes back in the store, never from here.

use crate::boxes::news;
use crate::db::{now, Db};
use crate::{say, Out, St};
use anyhow::{ensure, Result};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tauri::AppHandle;

pub const TABLES: &str = "CREATE TABLE IF NOT EXISTS returned(ord INTEGER PRIMARY KEY, at TEXT NOT NULL, what TEXT NOT NULL);";

/// For each line of the order, in its order.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Returned {
    pub at: String,
    pub shelf: Vec<i64>,
    pub broken: Vec<i64>,
}

impl Db {
    pub fn returned(&self) -> Result<HashMap<i64, Returned>> {
        let mut q = self.conn.prepare("SELECT ord,at,what FROM returned")?;
        let v = q.query_map([], |r| Ok((r.get(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v.into_iter().map(|(id, at, what)| (id, Returned { at, ..serde_json::from_str(&what).unwrap_or_default() })).collect())
    }

    /// Writes down what came back. With nothing at all, the entry goes away again.
    pub fn came_back(&mut self, id: i64, shelf: &[i64], broken: &[i64], why: &str) -> Result<()> {
        let o = self.order(id)?;
        ensure!(o.status == "shipped" || o.label.state == "bought", "Order {} hasn't gone out yet.", o.no);
        let n = o.lines.len();
        ensure!(shelf.len() == n && broken.len() == n && (0..n).all(|k| shelf[k] >= 0 && broken[k] >= 0 && shelf[k] + broken[k] <= o.lines[k].count), "The order changed meanwhile. Try again.");
        let was = o.returned.clone().unwrap_or_default();
        // Only the difference to what was written down before counts.
        let mut by: Vec<(i64, i64)> = vec![];
        for (k, l) in o.lines.iter().enumerate() {
            let more = shelf[k] - was.shelf.get(k).copied().unwrap_or(0);
            if more == 0 {
                continue;
            }
            if l.inside.is_empty() {
                by.push((l.item, more));
            } else {
                by.extend(l.inside.iter().map(|p| (p.item, more * p.count)));
            }
        }
        for (item, more) in by {
            // A part that was deleted since has no count to put right.
            if item != 0 && self.get(item)?.is_some_and(|i| i.deleted.is_none()) {
                self.raise(item, more)?;
            }
        }
        if shelf.iter().chain(broken).sum::<i64>() == 0 {
            self.conn.execute("DELETE FROM returned WHERE ord=?", [id])?;
        } else {
            let at = if was.at.is_empty() { now() } else { was.at };
            let what = serde_json::to_string(&Returned { at: String::new(), shelf: shelf.to_vec(), broken: broken.to_vec() })?;
            self.conn.execute("INSERT OR REPLACE INTO returned(ord,at,what) VALUES(?,?,?)", params![id, at, what])?;
        }
        self.why(id, why)
    }
}

#[tauri::command(async)]
pub fn came_back(app: AppHandle, s: St, id: i64, shelf: Vec<i64>, broken: Vec<i64>, why: String) -> Out<()> {
    say(s.with(|d| d.came_back(id, &shelf, &broken, &why)))?;
    news(&app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Item;
    use crate::orders::{Address, FromStore, Is, Label, Line};

    #[test]
    fn what_comes_back_is_on_the_shelf_once() {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        let a = d.add(Item { name: "Belt".into(), part_no: "A1".into(), count: 10, ..Default::default() }, "Added").unwrap().id;
        let line = |sku: &str, count| Line { ext: sku.into(), sku: sku.into(), name: sku.into(), count, price: 1000, ..Default::default() };
        let to = Address { name: "Ann Doe".into(), street1: "12 Example St".into(), city: "Boise".into(), state: "ID".into(), zip: "83702".into(), country: "US".into(), ..Default::default() };
        d.take_orders("ebay", &[FromStore { ext: "7".into(), no: "7".into(), to, lines: vec![line("A1", 3), line("ZZ", 1)], is: Is::Ready, ..Default::default() }]).unwrap();
        let id = d.orders_shown().unwrap()[0].id;
        assert!(d.came_back(id, &[1, 0], &[0, 0], "").is_err());
        d.labelled(id, &Label { state: "bought".into(), tracking: "T1".into(), ..Default::default() }).unwrap();
        let count = |d: &Db| d.get(a).unwrap().unwrap().count;
        let out = count(&d);
        d.came_back(id, &[2, 0], &[1, 1], "fit").unwrap();
        assert_eq!(count(&d), out + 2);
        let o = d.order(id).unwrap();
        assert_eq!((o.why.as_str(), o.returned.clone().unwrap().shelf, o.returned.unwrap().broken), ("fit", vec![2, 0], vec![1, 1]));
        // Changed, only the difference counts. Taken back, nothing is left of it.
        d.came_back(id, &[1, 0], &[2, 0], "fit").unwrap();
        assert_eq!(count(&d), out + 1);
        assert!(d.came_back(id, &[2, 0], &[2, 0], "").is_err());
        d.came_back(id, &[0, 0], &[0, 0], "").unwrap();
        assert_eq!((count(&d), d.order(id).unwrap().returned), (out, None));
    }
}
