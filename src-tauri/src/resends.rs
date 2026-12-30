//! Replacements: something was lost, broken, wrong or missing, so it goes out once more, for nothing.
//! A replacement is an order of its own, with the same buyer and store, so packing, labels, weights and stock need to
//! know nothing about it. Its number is the first one's with R1, R2 and so on, also in `ext`, and that is how
//! `untold` sees that no store ever hears about it: the store thinks that its order went out long ago.

use crate::boxes::{news, BOX};
use crate::db::Db;
use crate::orders::{Address, Line};
use crate::{say, Out, St};
use anyhow::{ensure, Result};
use rusqlite::params;
use serde::Serialize;
use std::collections::HashMap;
use tauri::AppHandle;

pub const TABLES: &str = "CREATE TABLE IF NOT EXISTS resends(ord INTEGER PRIMARY KEY, of INTEGER NOT NULL, why TEXT NOT NULL, at TEXT NOT NULL);";

/// Why it goes out again. The screens have the words for them, in `SENDWHY`.
pub const WHYS: [&str; 5] = ["lost", "broken", "wrong", "missing", "other"];

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Resend {
    /// The order that it makes good, and its number.
    pub of: i64,
    pub no: String,
    pub why: String,
}

/// Whether this number is one of a replacement, or of a second box of one.
pub fn is(ext: &str) -> bool {
    ext.split(BOX).nth(1).is_some_and(|p| p.starts_with('R'))
}

impl Db {
    pub fn resends(&self) -> Result<HashMap<i64, Resend>> {
        let mut q = self.conn.prepare("SELECT r.ord,r.of,o.no,r.why FROM resends r JOIN orders o ON o.id=r.of")?;
        let v = q.query_map([], |r| Ok((r.get(0)?, Resend { of: r.get(1)?, no: r.get(2)?, why: r.get(3)? })))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    /// Makes the replacement: `take` says how many of each line go out again. An address is only given when it goes
    /// somewhere else, or when the old one was already forgotten.
    pub fn resend(&self, id: i64, take: &[i64], why: &str, to: Option<Address>) -> Result<i64> {
        let mut o = self.order(id)?;
        // Of a replacement that got lost too, the next one still belongs to what the buyer ordered.
        if let Some(r) = &o.resend {
            o = crate::orders::Order { lines: o.lines.clone(), status: o.status.clone(), to: o.to.clone(), ..self.order(r.of)? };
        }
        ensure!(o.status == "shipped", "Order {} hasn't gone out yet.", o.no);
        ensure!(WHYS.contains(&why), "Pick what went wrong.");
        ensure!(take.len() == o.lines.len() && take.iter().zip(&o.lines).all(|(n, l)| (0..=l.count).contains(n)), "The order changed meanwhile. Try again.");
        ensure!(take.iter().sum::<i64>() > 0, "Pick at least one thing to send.");
        let to = Address { country: o.to.country.clone(), ..to.map(tidy).unwrap_or(o.to.clone()) };
        ensure!(to.whole() && !to.name.is_empty(), "The address of order {} was removed a while after it shipped. Type it in again.", o.no);
        // Without its own marks, the order starts from the bare number, also when it was a second box.
        let base = crate::boxes::real(&o.ext).to_string();
        let no = if o.piece_of != 0 { self.order(o.piece_of)?.no } else { o.no.clone() };
        let taken = |n: &i64| self.conn.query_row("SELECT EXISTS(SELECT 1 FROM orders WHERE store=? AND ext=?)", params![o.store, format!("{base}{BOX}R{n}")], |r| r.get::<_, bool>(0)).unwrap_or(false);
        let n = (1..100).find(|n| !taken(n)).unwrap_or(100);
        let lines: Vec<Line> = o.lines.iter().zip(take).filter(|(_, n)| **n > 0).map(|(l, n)| Line { count: *n, price: 0, ..l.clone() }).collect();
        // The buyer has waited long enough, so it stands with what has to go out by tomorrow.
        let now = chrono::Utc::now();
        let utc = |t: chrono::DateTime<chrono::Utc>| t.format("%Y-%m-%dT%H:%M:%SZ").to_string();
        self.conn.execute_batch("SAVEPOINT resend")?;
        let done = (|| -> Result<i64> {
            self.conn.execute(
                "INSERT INTO orders(store,ext,no,addr,mail,total,placed,due,service,status,via,tags,ship_from,extra) SELECT store,?,?,?,mail,0,?,?,service,'ready',via,tags,ship_from,extra FROM orders WHERE id=?",
                params![format!("{base}{BOX}R{n}"), format!("{no}-R{n}"), serde_json::to_string(&to)?, utc(now), utc(now + chrono::Duration::days(1)), o.id],
            )?;
            let new = self.conn.last_insert_rowid();
            self.put_lines(new, lines.iter())?;
            self.conn.execute("INSERT INTO resends(ord,of,why,at) VALUES(?,?,?,?)", params![new, o.id, why, crate::db::now()])?;
            Ok(new)
        })();
        self.conn.execute_batch(if done.is_ok() { "RELEASE resend" } else { "ROLLBACK TO resend; RELEASE resend" })?;
        done
    }

    /// It doesn't have to go out after all. Gives back the order that it was for.
    pub fn resend_drop(&self, id: i64) -> Result<i64> {
        let o = self.order(id)?;
        let Some(r) = o.resend.filter(|_| is(&o.ext) && o.piece_of == 0) else { anyhow::bail!("Order {} isn't a replacement.", o.no) };
        ensure!(matches!(o.status.as_str(), "ready" | "hold") && matches!(o.label.state.as_str(), "" | "practice"), "Order {} already has its label.", o.no);
        ensure!(o.with.is_empty() && o.joined == 0 && !o.pieces, "Order {} shares a box or is in two. Undo that first.", o.no);
        self.conn.execute_batch("SAVEPOINT undo")?;
        let done = (|| -> Result<i64> {
            for t in ["lines", "checks", "serials", "customs", "resends"] {
                self.conn.execute(&format!("DELETE FROM {t} WHERE ord=?"), [id])?;
            }
            self.conn.execute("DELETE FROM orders WHERE id=?", [id])?;
            Ok(r.of)
        })();
        self.conn.execute_batch(if done.is_ok() { "RELEASE undo" } else { "ROLLBACK TO undo; RELEASE undo" })?;
        done
    }
}

fn tidy(a: Address) -> Address {
    let t = |s: String| s.split_whitespace().collect::<Vec<_>>().join(" ");
    Address { name: t(a.name), company: t(a.company), street1: t(a.street1), street2: t(a.street2), city: t(a.city), state: t(a.state), zip: t(a.zip), country: t(a.country), phone: t(a.phone) }
}

#[tauri::command(async)]
pub fn resend(app: AppHandle, s: St, id: i64, take: Vec<i64>, why: String, to: Option<Address>) -> Out<i64> {
    let new = say(s.with(|d| d.resend(id, &take, &why, to)))?;
    news(&app);
    Ok(new)
}

#[tauri::command(async)]
pub fn resend_drop(app: AppHandle, s: St, id: i64) -> Out<i64> {
    let of = say(s.with(|d| d.resend_drop(id)))?;
    news(&app);
    Ok(of)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Item;
    use crate::orders::{FromStore, Is, Label};

    fn shop() -> (tempfile::TempDir, Db, i64) {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        for sku in ["A1", "B2"] {
            d.add(Item { name: sku.into(), part_no: sku.into(), count: 10, ..Default::default() }, "Added").unwrap();
        }
        let line = |ext: &str, sku: &str, count| Line { ext: ext.into(), sku: sku.into(), name: format!("Part {sku}"), count, price: 1000, ..Default::default() };
        d.take_orders("shopify", &[sold(vec![line("x", "A1", 2), line("y", "B2", 1)], Is::Ready)]).unwrap();
        let id = d.orders_shown().unwrap()[0].id;
        d.labelled(id, &bought()).unwrap();
        d.told(id).unwrap();
        (t, d, id)
    }

    fn sold(lines: Vec<Line>, is: Is) -> FromStore {
        let to = Address { name: "Ann Doe".into(), street1: "12 Example St.".into(), city: "Boise".into(), state: "ID".into(), zip: "83702".into(), country: "US".into(), ..Default::default() };
        FromStore { ext: "77".into(), no: "#1042".into(), to, mail: "ann@example.com".into(), total: 3000, lines, is, ..Default::default() }
    }

    fn bought() -> Label {
        Label { state: "bought".into(), carrier: "USPS".into(), tracking: "9400".into(), cost: 512, ..Default::default() }
    }

    fn count(d: &Db, sku: &str) -> i64 {
        d.items().unwrap().iter().find(|i| i.part_no == sku).unwrap().count
    }

    #[test]
    fn a_part_goes_out_again_and_no_store_hears_of_it() {
        let (_t, mut d, id) = shop();
        assert_eq!((count(&d, "A1"), count(&d, "B2")), (8, 9));
        let new = d.resend(id, &[1, 0], "broken", None).unwrap();
        let o = d.order(new).unwrap();
        assert_eq!((o.no.as_str(), o.total, o.status.as_str(), o.to.name.as_str(), o.mail.as_str()), ("#1042-R1", 0, "ready", "Ann Doe", "ann@example.com"));
        assert_eq!(o.lines.iter().map(|l| (l.sku.as_str(), l.count, l.price)).collect::<Vec<_>>(), [("A1", 1, 0)]);
        assert_eq!(o.resend, Some(Resend { of: id, no: "#1042".into(), why: "broken".into() }));
        // It ships like any other, and only the shelf and the label know.
        d.labelled(new, &bought()).unwrap();
        assert_eq!((count(&d, "A1"), count(&d, "B2")), (7, 9));
        assert!(d.untold().unwrap().is_empty());
        // The store sends its own order again and again, which changes nothing here.
        let l = Line { ext: "x".into(), sku: "A1".into(), name: "Part A1".into(), count: 2, price: 1000, ..Default::default() };
        d.take_orders("shopify", &[sold(vec![l], Is::Shipped)]).unwrap();
        assert_eq!(d.orders_shown().unwrap().len(), 2);
        // That one got lost as well.
        let third = d.resend(new, &[1], "lost", None).unwrap();
        let o = d.order(third).unwrap();
        assert_eq!((o.no.as_str(), o.resend.unwrap().of), ("#1042-R2", id));
    }

    #[test]
    fn a_second_box_of_a_replacement_is_one_too() {
        let (_t, mut d, id) = shop();
        let new = d.resend(id, &[2, 1], "lost", None).unwrap();
        let half = d.split(new, &[1, 0]).unwrap();
        assert_eq!(d.order(half).unwrap().resend.unwrap().of, id);
        d.labelled(half, &bought()).unwrap();
        d.labelled(new, &bought()).unwrap();
        assert!(d.untold().unwrap().is_empty());
        assert!(d.resend_drop(new).is_err());
    }

    #[test]
    fn what_can_not_go_out_says_why() {
        let (_t, mut d, id) = shop();
        assert!(d.resend(id, &[0, 0], "lost", None).is_err());
        assert!(d.resend(id, &[3, 0], "lost", None).is_err());
        assert!(d.resend(id, &[1, 0], "whim", None).is_err());
        let new = d.resend(id, &[1, 0], "lost", None).unwrap();
        assert!(d.resend(new, &[1], "lost", None).unwrap_err().to_string().contains("hasn't gone out"));
        // Not needed after all: everything is as it was, and the number is free again.
        assert_eq!(d.resend_drop(new).unwrap(), id);
        assert_eq!((d.orders_shown().unwrap().len(), count(&d, "A1")), (1, 8));
        assert!(d.resend_drop(id).is_err());
        // A month later the street is gone, so it has to be typed in.
        d.conn.execute("UPDATE orders SET shipped='2020-01-01 10:00:00'", []).unwrap();
        d.forget_addresses().unwrap();
        assert!(d.resend(id, &[1, 0], "lost", None).unwrap_err().to_string().contains("Type it in again"));
        let to = Address { name: " Ann  Doe".into(), street1: "9 New Rd".into(), city: "Boise".into(), state: "ID".into(), zip: "83702".into(), ..Default::default() };
        let o = d.order(d.resend(id, &[1, 0], "lost", Some(to)).unwrap()).unwrap();
        assert_eq!((o.no.as_str(), o.to.name.as_str(), o.to.street1.as_str(), o.to.country.as_str()), ("#1042-R1", "Ann Doe", "9 New Rd", "US"));
        d.labelled(o.id, &bought()).unwrap();
    }

    #[test]
    fn in_a_box_with_something_new_the_new_order_leads() {
        let (_t, mut d, id) = shop();
        let again = d.resend(id, &[1, 0], "missing", None).unwrap();
        let next = FromStore { ext: "78".into(), no: "#1050".into(), ..sold(vec![Line { ext: "z".into(), sku: "B2".into(), name: "Part B2".into(), count: 1, price: 1000, ..Default::default() }], Is::Ready) };
        d.take_orders("shopify", &[next]).unwrap();
        let new = d.orders_shown().unwrap().iter().find(|o| o.no == "#1050").unwrap().id;
        assert_eq!(d.join(&[again, new]).unwrap(), new);
        d.labelled(new, &bought()).unwrap();
        assert_eq!(d.untold().unwrap().iter().map(|o| o.no.as_str()).collect::<Vec<_>>(), ["#1050"]);
    }
}
