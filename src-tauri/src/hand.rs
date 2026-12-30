//! Orders that don't come from a store: somebody called, came by, or needs something sent. They are packed, labelled and
//! counted like any other, and no store hears about them. Here too: the address book, and putting an address right.

use crate::db::{squash, Db};
use crate::orders::{Address, FromStore, Is, Line};
use crate::{say, station, Out, St};
use anyhow::{bail, ensure, Result};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

pub const STORE: &str = "hand";
const MOST: usize = 2000;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Typed {
    /// 0 for a new one.
    pub id: i64,
    pub no: String,
    pub to: Address,
    pub mail: String,
    pub service: String,
    pub note: String,
    pub due: String,
    /// What the buyer paid for shipping, in cents. The parts have their own prices.
    pub shipping: i64,
    pub lines: Vec<Line>,
    /// Keeps the buyer in the address book.
    pub keep: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Known {
    pub to: Address,
    pub mail: String,
}

fn tidy(a: &Address) -> Address {
    let t = |s: &str| s.trim().chars().take(200).collect::<String>();
    let country = t(&a.country).to_uppercase();
    Address {
        name: t(&a.name), company: t(&a.company), street1: t(&a.street1), street2: t(&a.street2), city: t(&a.city), state: t(&a.state), zip: t(&a.zip),
        country: if country.is_empty() { "US".into() } else { country }, phone: t(&a.phone),
    }
}

fn right(a: &Address) -> Result<Address> {
    let a = tidy(a);
    ensure!(!a.name.is_empty(), "Type who it goes to.");
    ensure!(a.whole(), "The street, the city and the ZIP code are needed.");
    ensure!(a.country.len() == 2 && a.country.bytes().all(|c| c.is_ascii_uppercase()), "The country is two letters, like US or CA.");
    ensure!(a.country != "US" || !a.state.is_empty(), "The state is missing.");
    Ok(a)
}

impl Db {
    pub fn known(&self) -> Vec<Known> {
        self.settings().ok().and_then(|s| serde_json::from_str(s.get("book")?).ok()).unwrap_or_default()
    }

    /// One entry for each name and ZIP code. The newest one counts.
    fn keep_known(&mut self, k: Known) -> Result<()> {
        let id = |k: &Known| (squash(&k.to.name), squash(&k.to.zip));
        let mut all: Vec<Known> = self.known().into_iter().filter(|x| id(x) != id(&k)).collect();
        ensure!(all.len() < MOST, "The address book is full. Take somebody out first.");
        all.insert(0, k);
        self.set("book", &serde_json::to_string(&all)?)
    }

    pub fn forget_known(&mut self, name: &str, zip: &str) -> Result<()> {
        let all: Vec<Known> = self.known().into_iter().filter(|k| (k.to.name.as_str(), k.to.zip.as_str()) != (name, zip)).collect();
        self.set("book", &serde_json::to_string(&all)?)
    }

    /// Makes an order, or changes one that was made here. Gives back its id.
    pub fn by_hand(&mut self, t: &Typed) -> Result<i64> {
        ensure!(!self.mockup(), crate::db::MOCKUP);
        let to = right(&t.to)?;
        let mail = t.mail.trim().to_string();
        ensure!(mail.is_empty() || mail.contains('@') && !mail.contains(char::is_whitespace), "That email address isn't right.");
        let lines: Vec<Line> = t.lines.iter().filter(|l| l.count > 0 && !l.name.trim().is_empty()).enumerate()
            .map(|(k, l)| Line { ext: k.to_string(), count: l.count.min(100_000), price: l.price.max(0), ..l.clone() }).collect();
        ensure!(!lines.is_empty(), "Put at least one thing in the box.");
        ensure!(t.shipping >= 0, "What they paid for shipping can't be less than nothing.");
        let ext = if t.id == 0 {
            let last: i64 = self.conn.query_row("SELECT COALESCE(MAX(CAST(ext AS INTEGER)),1000) FROM orders WHERE store=?", [STORE], |r| r.get(0))?;
            (last + 1).to_string()
        } else {
            let o = self.order(t.id)?;
            ensure!(o.store == STORE, "That order comes from a store, so it's changed there.");
            ensure!(matches!(o.status.as_str(), "ready" | "hold") && matches!(o.label.state.as_str(), "" | "practice"), "That order already has its label.");
            ensure!(!o.pieces && o.piece_of == 0, "Put its boxes together again first.");
            o.ext
        };
        let no = match t.no.trim() { "" => format!("H{ext}"), n => n.chars().take(40).collect() };
        let total = lines.iter().map(|l| l.price * l.count).sum::<i64>() + t.shipping;
        self.take_orders(STORE, &[FromStore {
            ext: ext.clone(), no: no.clone(), to: to.clone(), mail: mail.clone(), total, ship_paid: t.shipping, placed: chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
            due: t.due.trim().into(), service: t.service.trim().chars().take(80).collect(), is: Is::Ready, lines: lines.clone(), ..Default::default()
        }])?;
        let id: i64 = self.conn.query_row("SELECT id FROM orders WHERE store=? AND ext=?", [STORE, &ext], |r| r.get(0))?;
        self.conn.execute("UPDATE orders SET no=?, mail=? WHERE id=?", params![no, mail, id])?;
        for l in &lines {
            // The part that was picked counts, whatever number stands on it.
            self.conn.execute("UPDATE lines SET item=? WHERE ord=? AND ext=? AND EXISTS(SELECT 1 FROM items WHERE id=?1)", params![l.item, id, l.ext])?;
        }
        if t.id == 0 {
            let _ = self.route(&[id]);
        }
        if t.id != 0 || !t.note.trim().is_empty() {
            self.note(id, &t.note)?;
        }
        if t.keep {
            self.keep_known(Known { to, mail })?;
        }
        Ok(id)
    }

    /// Takes one away that was made here and never got a label.
    pub fn drop_by_hand(&mut self, id: i64) -> Result<()> {
        let o = self.order(id)?;
        ensure!(o.store == STORE, "That order comes from a store, so it's cancelled there.");
        ensure!(matches!(o.label.state.as_str(), "" | "practice") && o.status != "shipped" && !o.pieces && o.piece_of == 0 && o.with.is_empty() && o.joined == 0, "That order has a label or shares a box, so it stays.");
        for t in ["lines", "tracks", "checks", "backs", "mails", "customs"] {
            self.conn.execute(&format!("DELETE FROM {t} WHERE ord=?"), [id])?;
        }
        self.conn.execute("DELETE FROM orders WHERE id=?", [id])?;
        self.loosen()
    }

    /// Another address for an order that has no label yet. What the store says next time doesn't undo it, unless the
    /// buyer has changed the address there since.
    pub fn send_to(&self, id: i64, to: &Address) -> Result<()> {
        let to = right(to)?;
        let o = self.order(id)?;
        if !matches!(o.status.as_str(), "ready" | "hold") || !matches!(o.label.state.as_str(), "" | "practice") {
            bail!("That order already has its label.");
        }
        let new = serde_json::to_string(&to)?;
        self.conn.execute(
            "INSERT INTO checks(ord,was,state,other,why) SELECT id,addr,'taken',?1,'' FROM orders WHERE id=?2
             ON CONFLICT(ord) DO UPDATE SET was=CASE WHEN state='taken' THEN was ELSE excluded.was END, state='taken', other=excluded.other, why=''", params![new, id])?;
        self.conn.execute("UPDATE orders SET addr=?1 WHERE id=?2 OR piece_of=?2 AND l_state='' AND status IN ('ready','hold')", params![new, id])?;
        Ok(())
    }
}

#[tauri::command]
pub fn hand_make(app: AppHandle, s: St, order: Typed) -> Out<i64> {
    let id = say(s.with(|d| d.by_hand(&order)))?;
    if order.id == 0 {
        station::arrived(&app);
    }
    told(&app);
    Ok(id)
}
#[tauri::command]
pub fn hand_drop(app: AppHandle, s: St, id: i64) -> Out<()> {
    say(s.with(|d| d.drop_by_hand(id)))?;
    told(&app);
    Ok(())
}
#[tauri::command]
pub fn order_to(app: AppHandle, s: St, id: i64, to: Address) -> Out<()> {
    say(s.with(|d| d.send_to(id, &to)))?;
    told(&app);
    Ok(())
}
#[tauri::command]
pub fn known_drop(s: St, name: String, zip: String) -> Out<()> {
    say(s.with(|d| d.forget_known(&name, &zip)))
}
fn told(app: &AppHandle) {
    station::show(app);
    let _ = app.emit("orders", ());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(street: &str) -> Address {
        Address { name: "Jo Day".into(), street1: street.into(), city: "Kent".into(), state: "WA".into(), zip: "98032".into(), ..Default::default() }
    }

    #[test]
    fn an_order_made_here_is_like_any_other() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Db::open(dir.path()).unwrap();
        let part = Line { name: "Door gasket".into(), count: 2, price: 1250, ..Default::default() };
        let mut t = Typed { to: at("1 Main St"), mail: "jo@example.com".into(), shipping: 500, lines: vec![part.clone()], keep: true, note: "Called twice".into(), ..Default::default() };
        let id = d.by_hand(&t).unwrap();
        let o = d.order(id).unwrap();
        assert_eq!(o.ship_paid, o.total - o.lines.iter().map(|l| l.price * l.count).sum::<i64>());
        assert_eq!((o.no.as_str(), o.status.as_str(), o.total, o.to.country.as_str(), o.note.as_str(), o.lines[0].count), ("H1001", "ready", 3000, "US", "Called twice", 2));
        // Changed, it stays the same order.
        t.id = id;
        t.no = "PHONE-7".into();
        t.lines.push(Line { name: "Screw".into(), count: 4, ..Default::default() });
        t.to = at("2 Main St");
        assert_eq!(d.by_hand(&t).unwrap(), id);
        let o = d.order(id).unwrap();
        assert_eq!((o.no.as_str(), o.lines.len(), o.to.street1.as_str()), ("PHONE-7", 2, "2 Main St"));
        // The address book has the newest address, once.
        assert_eq!(d.known().iter().map(|k| k.to.street1.as_str()).collect::<Vec<_>>(), ["2 Main St"]);
        assert!(d.untold().unwrap().is_empty());
        t.id = 0;
        t.no.clear();
        t.keep = false;
        let two = d.by_hand(&t).unwrap();
        assert_eq!(d.order(two).unwrap().no, "H1002");
        d.drop_by_hand(two).unwrap();
        assert!(d.order(two).is_err());
        d.forget_known("Jo Day", "98032").unwrap();
        assert!(d.known().is_empty());
        for bad in [Typed { lines: vec![], ..t.clone() }, Typed { to: Address { zip: String::new(), ..at("1 Main St") }, ..t.clone() }, Typed { mail: "jo".into(), ..t.clone() }] {
            assert!(d.by_hand(&bad).is_err());
        }
    }

    #[test]
    fn an_address_that_was_put_right_stays() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Db::open(dir.path()).unwrap();
        let from = |a: Address| FromStore { ext: "1".into(), no: "1".into(), is: Is::Ready, to: a, lines: vec![Line { name: "Belt".into(), count: 1, ..Default::default() }], ..Default::default() };
        d.take_orders("ebay", &[from(at("1 Man St"))]).unwrap();
        let id = d.orders_shown().unwrap()[0].id;
        d.send_to(id, &at("1 Mane St")).unwrap();
        d.send_to(id, &at("1 Main St")).unwrap();
        d.take_orders("ebay", &[from(at("1 Man St"))]).unwrap();
        assert_eq!(d.order(id).unwrap().to.street1, "1 Main St");
        // The buyer has moved since, and the store knows.
        d.take_orders("ebay", &[from(at("9 New Rd"))]).unwrap();
        assert_eq!(d.order(id).unwrap().to.street1, "9 New Rd");
        assert!(d.by_hand(&Typed { id, to: at("1 Main St"), lines: vec![Line { name: "Belt".into(), count: 1, ..Default::default() }], ..Default::default() }).is_err());
        assert!(d.drop_by_hand(id).is_err());
    }
}
