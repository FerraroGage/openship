//! What a label can do beyond getting a box there: cover, a signature, the way back, being cancelled, the price of a
//! box before there is an order, and the page that USPS scans in place of every box.

use crate::carriers::Rate;
use crate::db::{now, Db};
use crate::orders::{Address, Label, Order, Parcel};
use crate::ship::{self, Bought, Kind};
use crate::{labels, say, station, App, Out, St};
use anyhow::{bail, ensure, Context, Result};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tauri::{AppHandle, Emitter, Manager};

pub const TABLES: &str = "
 CREATE TABLE IF NOT EXISTS backs(
   ord INTEGER PRIMARY KEY, state TEXT NOT NULL, rate TEXT NOT NULL, carrier TEXT NOT NULL, service TEXT NOT NULL,
   tracking TEXT NOT NULL DEFAULT '', cost INTEGER NOT NULL, file TEXT NOT NULL DEFAULT '', at TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS cancelled(
   id INTEGER PRIMARY KEY, ord INTEGER NOT NULL, no TEXT NOT NULL, carrier TEXT NOT NULL, tracking TEXT NOT NULL, cost INTEGER NOT NULL, at TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS forms(txn TEXT PRIMARY KEY, day TEXT NOT NULL);";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Extra {
    /// Cents that it is covered for, or 0.
    pub cover: i64,
    /// standard, adult, or nothing.
    pub sign: String,
    /// What it goes with, as carriers.rs names it, or nothing for how the settings pick.
    pub by: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Back {
    /// buying, bought or practice.
    pub state: String,
    #[serde(skip)]
    pub rate: String,
    pub carrier: String,
    pub service: String,
    pub tracking: String,
    pub cost: i64,
    pub at: String,
}

/// What the settings want for an order that nobody picked anything for.
pub fn usual(o: &Order, cover_over: i64, sign_over: i64) -> Option<Extra> {
    let e = Extra { cover: if cover_over > 0 && o.total >= cover_over * 100 { o.total } else { 0 }, sign: if sign_over > 0 && o.total >= sign_over * 100 { "standard".into() } else { String::new() }, by: String::new() };
    (e != Extra::default()).then_some(e)
}

impl Db {
    pub fn backs(&self) -> Result<HashMap<i64, Back>> {
        let mut q = self.conn.prepare("SELECT ord,state,rate,carrier,service,tracking,cost,at FROM backs")?;
        let all = q.query_map([], |r| Ok((r.get(0)?, Back { state: r.get(1)?, rate: r.get(2)?, carrier: r.get(3)?, service: r.get(4)?, tracking: r.get(5)?, cost: r.get(6)?, at: r.get(7)? })))?.collect::<rusqlite::Result<_>>()?;
        Ok(all)
    }

    pub fn set_extra(&self, ids: &[i64], e: &Extra) -> Result<()> {
        ensure!((0..=1_000_000).contains(&e.cover), "A parcel can be covered for up to $10,000.");
        ensure!(["", "standard", "adult"].contains(&e.sign.as_str()), "That isn't a kind of signature.");
        ensure!(crate::carriers::known_by(&e.by), "That isn't a way to send it.");
        for id in ids {
            self.conn.execute("UPDATE orders SET extra=? WHERE id=?", params![serde_json::to_string(e)?, id])?;
        }
        Ok(())
    }

    /// Fills in what the settings want where nobody picked anything.
    pub fn with_extras(&self, all: &mut [Order]) {
        let (cover, sign) = (self.number("coverOver", 0), self.number("signOver", 0));
        for o in all.iter_mut().filter(|o| o.extra.is_none()) {
            o.extra = usual(o, cover, sign);
        }
    }

    /// The label is cancelled, so the order waits again and its things are back on the shelf. Gives back whether a
    /// store still thinks that it is on its way.
    pub fn unship(&mut self, id: i64) -> Result<bool> {
        let o = self.order(id)?;
        ensure!(o.status == "shipped" && o.label.state == "bought", "Order {} has no label that can be cancelled.", o.no);
        self.conn.execute_batch("SAVEPOINT unship")?;
        let done = (|| -> Result<bool> {
            let told: bool = self.conn.query_row("SELECT MAX(l_told OR again) FROM orders WHERE id=?1 OR joined=?1", [id], |r| r.get(0))?;
            self.conn.execute("INSERT INTO cancelled(ord,no,carrier,tracking,cost,at) VALUES(?,?,?,?,?,?)", params![id, o.no, o.label.carrier, o.label.tracking, o.label.cost, now()])?;
            self.conn.execute(
                "UPDATE orders SET status='ready', shipped='', packed=0, packed_at='', again=(l_told OR again), l_told=0, l_state='', l_rate='', l_file='', l_carrier='', l_service='', l_tracking='', l_cost=0, l_at='', l_txn='' WHERE id=?1 OR joined=?1",
                [id],
            )?;
            self.goes_in(id, None)?;
            self.conn.execute("DELETE FROM mails WHERE ord=?1 OR ord IN (SELECT id FROM orders WHERE joined=?1)", [id])?;
            self.conn.execute("DELETE FROM tracks WHERE ord=?1 OR ord IN (SELECT id FROM orders WHERE joined=?1)", [id])?;
            for l in o.lines.iter().filter(|l| l.item != 0) {
                self.shelve(l, true, o.store != "sample", &o.no, &o.from)?;
            }
            Ok(told)
        })();
        self.conn.execute_batch(if done.is_ok() { "RELEASE unship" } else { "ROLLBACK TO unship; RELEASE unship" })?;
        done
    }

    /// Written down before any money can move, like a label on the way there.
    fn buying_back(&self, id: i64, r: &Rate) -> Result<()> {
        let was: Option<String> = self.conn.query_row("SELECT state FROM backs WHERE ord=?", [id], |r| r.get(0)).optional()?;
        ensure!(!matches!(was.as_deref(), Some("buying" | "bought")), "This order already has a return label.");
        self.conn.execute("INSERT OR REPLACE INTO backs(ord,state,rate,carrier,service,cost,at) VALUES(?,'buying',?,?,?,?,?)", params![id, r.id, r.carrier, r.service, r.cents, now()])?;
        Ok(())
    }

    /// The USPS labels of a day that aren't on a page yet: Shippo's number, the rate and the place of each.
    fn on_no_form(&self, day: &str) -> Result<Vec<(String, String, String)>> {
        let mut q = self.conn.prepare("SELECT l_txn,l_rate,ship_from FROM orders WHERE l_state='bought' AND l_carrier='USPS' AND joined=0 AND l_at>=? AND l_rate<>'' AND l_txn NOT IN (SELECT txn FROM forms)")?;
        let all = q.query_map([day], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(all)
    }
}

fn news(app: &AppHandle) {
    station::arrived(app);
    let _ = app.emit("orders", ());
}

fn mockup(s: &App) -> bool {
    s.with(|d| Ok(d.mockup())).unwrap_or_default()
}

#[tauri::command(async)]
pub fn order_extra(app: AppHandle, s: St, ids: Vec<i64>, extra: Extra) -> Out<()> {
    say(s.with(|d| d.set_extra(&ids, &extra)))?;
    let _ = app.emit("orders", ());
    Ok(())
}

/// Cancels a label that was bought. True when the store has its number and has to be put right by hand.
#[tauri::command(async)]
pub fn label_cancel(app: AppHandle, s: St, id: i64) -> Out<bool> {
    let _one = s.buying.lock().unwrap_or_else(|e| e.into_inner());
    let told = say((|| {
        let o = s.with(|d| d.order(id))?;
        ensure!(o.status == "shipped" && o.label.state == "bought", "Order {} has no label that can be cancelled.", o.no);
        let rate: String = s.with(|d| Ok(d.conn.query_row("SELECT l_rate FROM orders WHERE id=?", [id], |r| r.get(0))?))?;
        ship::cancel(&o.label.txn, &rate)?;
        s.with(|d| d.unship(id))
    })())?;
    news(&app);
    Ok(told)
}

#[derive(Serialize, Deserialize)]
pub struct Way {
    id: String,
    carrier: String,
    service: String,
    cents: i64,
    days: i64,
}

fn ways(all: Vec<Rate>) -> Vec<Way> {
    all.into_iter().map(|r| Way { id: r.id, carrier: r.carrier, service: r.service, cents: r.cents, days: r.days }).collect()
}

fn may_return(s: &App, id: i64) -> Result<Order> {
    let o = s.with(|d| d.order(id))?;
    ensure!(o.status == "shipped", "Order {} hasn't gone out yet.", o.no);
    ensure!(o.label.state != crate::switch::MOVED, "Order {} went out at ShipStation, so make its return label there.", o.no);
    Ok(o)
}

/// What sending it back would cost. Practice orders get one for free.
#[tauri::command(async)]
pub fn back_price(s: St, id: i64) -> Out<Vec<Way>> {
    say((|| {
        let mut o = may_return(&s, id)?;
        if o.store == "sample" {
            return Ok(vec![Way { id: "practice".into(), carrier: "USPS".into(), service: "Practice".into(), cents: 0, days: 3 }]);
        }
        // Without a weight from here, a guess would only cost the buyer time at the counter.
        if o.label.state != "bought" {
            o.label = Label::default();
        }
        let places = crate::origins::all(&s);
        let p = places.of(&o);
        Ok(ways(ship::rates_back(&o, &p.at, &p.email)?))
    })())
}

/// Makes the return label. Carriers charge for it when it is used.
#[tauri::command(async)]
pub fn back_buy(app: AppHandle, s: St, id: i64, way: Way) -> Out<()> {
    let _one = s.buying.lock().unwrap_or_else(|e| e.into_inner());
    say((|| {
        let o = may_return(&s, id)?;
        if o.store == "sample" {
            return s.with(|d| Ok(d.conn.execute("INSERT OR REPLACE INTO backs(ord,state,rate,carrier,service,cost,at) VALUES(?,'practice','','USPS','Practice',0,?)", params![id, now()]).map(|_| ())?));
        }
        // One that never got an answer is cleared up first.
        let waiting = o.back.as_ref().filter(|b| b.state == "buying").map(|b| b.rate.clone());
        let bought = match waiting {
            Some(r) => ship::look_up(&r),
            None => {
                let r = Rate { id: way.id.clone(), carrier: way.carrier.clone(), service: way.service.clone(), cents: way.cents, days: way.days };
                s.with(|d| d.buying_back(id, &r))?;
                ship::buy(&r.id, &format!("OpenShip return {id}"), false)
            }
        };
        match bought {
            Bought::Yes(l, png) => {
                let file = format!("return-{id}.png");
                if !png.is_empty() {
                    std::fs::create_dir_all(s.dir.join("labels"))?;
                    std::fs::write(s.dir.join("labels").join(&file), png)?;
                }
                let state = if ship::kind() == Kind::Live { "bought" } else { "practice" };
                s.with(|d| Ok(d.conn.execute("UPDATE backs SET state=?, tracking=?, file=? WHERE ord=?", params![state, l.tracking, file, id]).map(|_| ())?))
            }
            Bought::No(e) => {
                s.with(|d| Ok(d.conn.execute("DELETE FROM backs WHERE ord=? AND state='buying'", [id]).map(|_| ())?))?;
                bail!("No return label was made. {e}")
            }
            Bought::Unsure => bail!("Shippo didn't answer. Press it again in a minute, and I'll look whether it's there before I ask for another one."),
        }
    })())?;
    let _ = app.emit("orders", ());
    Ok(())
}

pub fn back_page(s: &App, id: i64) -> Result<Vec<labels::Op>> {
    let o = s.with(|d| d.order(id))?;
    let b = o.back.clone().context("This order has no return label.")?;
    let file: String = s.with(|d| Ok(d.conn.query_row("SELECT file FROM backs WHERE ord=?", [id], |r| r.get(0))?))?;
    if o.store == "sample" {
        return Ok(labels::practice(&Order { no: format!("{}, return", o.no), to: crate::origins::all(s).of(&o).at.clone(), ..o }));
    }
    let path = s.dir.join("labels").join(&file);
    if file.is_empty() || !path.is_file() {
        let Bought::Yes(_, png) = ship::look_up(&b.rate) else { bail!("The return label is there, but it didn't download. Try again in a minute.") };
        ensure!(!png.is_empty(), "The return label is there, but it didn't download. Try again in a minute.");
        std::fs::create_dir_all(s.dir.join("labels"))?;
        std::fs::write(s.dir.join("labels").join(format!("return-{id}.png")), &png)?;
        return Ok(labels::shipping(labels::picture(&png)?));
    }
    Ok(labels::shipping(labels::picture(&std::fs::read(path)?)?))
}

/// Prints the return label, or saves it as a PDF to send to the buyer.
#[tauri::command(async)]
pub fn back_out(app: AppHandle, s: St, id: i64, save: bool) -> Out<()> {
    if mockup(&s) {
        let _ = app.emit("pretend-print", vec![id]);
        return Ok(());
    }
    say((|| {
        let page = back_page(&s, id)?;
        if !save {
            return crate::print_ship(&app, &[page], "Return label");
        }
        let no: String = s.with(|d| d.order(id))?.no.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
        let file = app.path().download_dir().unwrap_or_else(|_| s.dir.clone()).join(format!("Return label {no}.pdf"));
        std::fs::write(&file, labels::pdf_of(labels::SHIP, &[page])?)?;
        let _ = app.emit("saved", file.to_string_lossy());
        Ok(())
    })())
}

/// What a box would cost to a ZIP code.
#[tauri::command(async)]
pub fn price_guess(s: St, zip: String, parcel: Parcel) -> Out<Vec<Way>> {
    let zip = zip.trim();
    if zip.len() < 5 || !zip.chars().all(|c| c.is_ascii_digit() || c == '-') {
        return Err("Type the ZIP code it goes to.".into());
    }
    if parcel.ounces <= 0.0 || parcel.long <= 0.0 || parcel.wide <= 0.0 || parcel.high <= 0.0 {
        return Err("Type what it weighs and how big the box is.".into());
    }
    if ship::kind() == Kind::None {
        return Err("Connect your postage account first, under Stores.".into());
    }
    let from: Address = station::from(&s).0;
    say(ship::guess(&from, zip, &parcel).map(ways))
}

/// How many USPS labels of today aren't on a form yet.
#[tauri::command(async)]
pub fn form_waits(s: St) -> usize {
    let day = chrono::Local::now().format("%Y-%m-%d").to_string();
    s.with(|d| d.on_no_form(&day)).map_or(0, |v| v.len())
}

/// Makes the page for the USPS driver, and puts it in Downloads.
#[tauri::command(async)]
pub fn day_form(app: AppHandle, s: St) -> Out<usize> {
    say((|| {
        let day = chrono::Local::now().format("%Y-%m-%d").to_string();
        let all = s.with(|d| d.on_no_form(&day))?;
        ensure!(!all.is_empty(), "There are no USPS labels from today.");
        let (places, dir) = (crate::origins::all(&s), app.path().download_dir().unwrap_or_else(|_| s.dir.clone()));
        let (mut on, mut woe) = (0, None);
        // USPS wants a page for each address that boxes leave from.
        for p in places.iter() {
            let here: Vec<(String, String)> = all.iter().filter(|a| places.real(&a.2) == p.id).map(|a| (a.0.clone(), a.1.clone())).collect();
            if here.is_empty() {
                continue;
            }
            let made = ship::day_form(&here, &p.at, &p.email, &day).and_then(|(pages, txns)| {
                ensure!(!pages.is_empty(), "Shippo made the form but didn't send it. It is on Shippo's own page.");
                Ok((pages, txns))
            });
            let (pages, txns) = match made {
                Ok(x) => x,
                Err(e) => {
                    woe.get_or_insert(e);
                    continue;
                }
            };
            s.with(|d| {
                for t in &txns {
                    d.conn.execute("INSERT OR IGNORE INTO forms(txn,day) VALUES(?,?)", [t, &day])?;
                }
                Ok(())
            })?;
            on += txns.len();
            for page in &pages {
                let name = format!("USPS form {}", chrono::Local::now().format("%Y-%m-%d %H%M"));
                let file = (1..).map(|n| dir.join(if n == 1 { format!("{name}.pdf") } else { format!("{name} {n}.pdf") })).find(|f| !f.exists()).context("Couldn't save the form.")?;
                std::fs::write(&file, page)?;
                let _ = app.emit("saved", file.to_string_lossy());
            }
        }
        match woe {
            Some(e) if on == 0 => Err(e),
            Some(e) => bail!("{on} are on a form, but not all of them. {e}"),
            None => Ok(on),
        }
    })())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Item;
    use crate::orders::{FromStore, Is, Line};

    #[test]
    fn a_cancelled_label_puts_everything_back() {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        d.add(Item { name: "Pump".into(), part_no: "P1".into(), count: 5, ..Default::default() }, "Added").unwrap();
        let to = Address { name: "Ann".into(), street1: "1 Example St".into(), city: "Boise".into(), zip: "83702".into(), ..Default::default() };
        let one = |n: &str| FromStore { ext: n.into(), no: n.into(), to: to.clone(), lines: vec![Line { ext: "x".into(), sku: "P1".into(), name: "Pump".into(), count: 1, ..Default::default() }], ..Default::default() };
        let mut all = [one("1"), one("2")];
        d.take_orders("shopify", &all).unwrap();
        d.join(&[1, 2]).unwrap();
        assert!(d.unship(1).is_err());
        d.buying(1, "r").unwrap();
        d.labelled(1, &Label { state: "bought".into(), carrier: "USPS".into(), tracking: "94".into(), cost: 500, txn: "t".into(), ..Default::default() }).unwrap();
        assert_eq!((d.items().unwrap()[0].count, d.on_no_form("2020").unwrap()), (3, vec![("t".to_string(), "r".to_string(), String::new())]));
        // The first store has the number already.
        d.told(1).unwrap();
        assert!(d.unship(1).unwrap());
        let o = d.order(1).unwrap();
        assert_eq!((o.status.as_str(), o.label.state.as_str(), o.label.tracking.as_str(), o.again, o.with.len(), d.items().unwrap()[0].count), ("ready", "", "", true, 1, 5));
        // The store says that it is on its way. It isn't.
        all[0].is = Is::Shipped;
        d.take_orders("shopify", &all).unwrap();
        assert_eq!(d.order(1).unwrap().status, "ready");
        // Bought again. Only the store that never heard of it is told.
        d.buying(1, "r2").unwrap();
        d.labelled(1, &Label { state: "bought".into(), carrier: "USPS".into(), tracking: "95".into(), cost: 500, ..Default::default() }).unwrap();
        assert_eq!(d.untold().unwrap().iter().map(|o| o.ext.as_str()).collect::<Vec<_>>(), ["2"]);
        assert_eq!(d.items().unwrap()[0].count, 3);
    }

    #[test]
    fn settings_say_what_is_covered() {
        let o = Order { total: 12_000, ..Default::default() };
        assert_eq!(usual(&o, 0, 0), None);
        assert_eq!(usual(&o, 100, 500), Some(Extra { cover: 12_000, sign: String::new(), ..Default::default() }));
        assert_eq!(usual(&o, 0, 120), Some(Extra { cover: 0, sign: "standard".into(), ..Default::default() }));
        let t = tempfile::tempdir().unwrap();
        let d = Db::open(t.path()).unwrap();
        assert!(d.set_extra(&[1], &Extra { cover: 2_000_000, ..Default::default() }).is_err() && d.set_extra(&[1], &Extra { sign: "x".into(), ..Default::default() }).is_err() && d.set_extra(&[1], &Extra { by: "x".into(), ..Default::default() }).is_err());
    }

    #[test]
    fn one_return_label_for_each_order() {
        let t = tempfile::tempdir().unwrap();
        let d = Db::open(t.path()).unwrap();
        let r = Rate { id: "r".into(), carrier: "USPS".into(), cents: 700, ..Default::default() };
        d.buying_back(3, &r).unwrap();
        assert!(d.buying_back(3, &r).is_err());
        assert_eq!(d.backs().unwrap()[&3].cost, 700);
    }
}
