//! Where parcels are, whether an address is right, and what the shipping companies say about both. The companies
//! themselves are in carriers.rs, ship.rs and usps.rs. This keeps what they said, and gives it to the screens.

use crate::carriers::{self, Carrier, Checked, Place, Sent, Service, Track, SERVICES};
use crate::db::{now, Db};
use crate::orders::{Address, Order};
use crate::usps::{self, Usps};
use crate::{station, App, Out, St};
use anyhow::{bail, Context, Result};
use rusqlite::params;
use serde::Serialize;
use std::collections::HashMap;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

/// Nobody looks for a parcel after this many days.
const GIVE_UP: i64 = 45;
/// Never sooner than this many hours after the last look.
const SOONEST: i64 = 2;

pub const TABLES: &str = "
 CREATE TABLE IF NOT EXISTS tracks(
   ord INTEGER PRIMARY KEY, state TEXT NOT NULL, what TEXT NOT NULL, place TEXT NOT NULL, at TEXT NOT NULL, due TEXT NOT NULL, looked TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS checks(
   ord INTEGER PRIMARY KEY, was TEXT NOT NULL, state TEXT NOT NULL, other TEXT NOT NULL, why TEXT NOT NULL);";

/// What is odd about an address, until the person has decided.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Doubt {
    /// How USPS would write it, when it knows.
    pub other: Option<Address>,
    pub why: String,
}

fn utc(hours_ago: i64) -> String {
    (chrono::Utc::now() - chrono::Duration::hours(hours_ago)).format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

impl Db {
    pub fn tracks(&self) -> Result<HashMap<i64, Track>> {
        let mut q = self.conn.prepare("SELECT ord,state,what,place,at,due,looked FROM tracks")?;
        let v = q.query_map([], |r| Ok((r.get(0)?, Track { state: Place::of(&r.get::<_, String>(1)?), what: r.get(2)?, place: r.get(3)?, at: r.get(4)?, due: r.get(5)?, looked: r.get(6)? })))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    pub fn tracked(&self, order: i64, t: &Track) -> Result<()> {
        self.conn.execute("INSERT OR REPLACE INTO tracks(ord,state,what,place,at,due,looked) VALUES(?,?,?,?,?,?,?)", params![order, t.state.word(), t.what, t.place, t.at, t.due, utc(0)])?;
        Ok(())
    }

    /// There was no answer. What is known stays, and it isn't asked again right away.
    fn not_tracked(&self, order: i64) -> Result<()> {
        self.conn.execute("INSERT INTO tracks(ord,state,what,place,at,due,looked) VALUES(?1,'label','','','','',?2) ON CONFLICT(ord) DO UPDATE SET looked=?2", params![order, utc(0)])?;
        Ok(())
    }

    fn on_the_way(&self, which: &str, with: impl rusqlite::Params) -> Result<Vec<Sent>> {
        let mut q = self.conn.prepare(&format!("SELECT o.id,o.l_carrier,o.l_tracking,o.l_state='bought' FROM orders o LEFT JOIN tracks t ON t.ord=o.id WHERE o.status='shipped' AND o.store<>'sample' AND o.l_tracking<>'' AND o.l_state IN ('bought','') AND {which}"))?;
        let v = q.query_map(with, |r| Ok(Sent { order: r.get(0)?, carrier: r.get(1)?, number: r.get(2)?, ours: r.get(3)? }))?.collect::<rusqlite::Result<Vec<Sent>>>()?;
        Ok(v.into_iter().map(|mut s| {
            if s.carrier.is_empty() {
                s.carrier = Carrier::of_number(&s.number).map_or(String::new(), |c| c.name().into());
            }
            s
        }).collect())
    }

    /// The ones to look for now: not there yet, not given up on, and not looked for lately. One that is out for delivery comes sooner.
    pub fn to_look_for(&self, hours: i64) -> Result<Vec<Sent>> {
        let since = (chrono::Local::now() - chrono::Duration::days(GIVE_UP)).format("%Y-%m-%d %H:%M:%S").to_string();
        self.on_the_way("o.l_at>=? AND COALESCE(t.state,'')<>'delivered' AND COALESCE(t.looked,'')<CASE WHEN t.state='out' THEN ? ELSE ? END ORDER BY COALESCE(t.looked,'') LIMIT 35", params![since, utc(SOONEST), utc(hours.max(SOONEST))])
    }

    /// A number for something that was sent some other way.
    pub fn sent_with(&self, order: i64, number: &str) -> Result<()> {
        let n = carriers::tidy(number);
        if !n.is_empty() && !(8..=40).contains(&n.len()) {
            bail!("That doesn't look like a tracking number.");
        }
        let c = Carrier::of_number(&n).map_or("", |c| c.name());
        if self.conn.execute("UPDATE orders SET l_tracking=?, l_carrier=?, l_at=? WHERE id=? AND status='shipped' AND l_state='' AND store<>'sample'", params![n, c, now(), order])? == 0 {
            bail!("That order has a label from here, or hasn't shipped yet.");
        }
        self.conn.execute("DELETE FROM tracks WHERE ord=?", [order])?;
        Ok(())
    }

    /// What was said about an address, as long as it is still the same one.
    fn checked(&self, order: i64) -> Result<bool> {
        Ok(self.conn.query_row("SELECT EXISTS(SELECT 1 FROM checks c JOIN orders o ON o.id=c.ord WHERE o.id=? AND o.addr=CASE WHEN c.state='taken' THEN c.other ELSE c.was END)", [order], |r| r.get(0))?)
    }

    pub fn doubts(&self) -> Result<HashMap<i64, Doubt>> {
        let mut q = self.conn.prepare("SELECT c.ord,c.other,c.why FROM checks c JOIN orders o ON o.id=c.ord WHERE c.state IN ('other','unsure') AND o.addr=c.was")?;
        let v = q.query_map([], |r| Ok((r.get(0)?, Doubt { other: serde_json::from_str(&r.get::<_, String>(1)?).ok(), why: r.get(2)? })))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    pub fn keep_check(&self, order: i64, c: &Checked) -> Result<()> {
        let (state, other, why) = match c {
            Checked::Fine => ("fine", String::new(), String::new()),
            Checked::Other(a) => ("other", serde_json::to_string(a)?, "USPS writes this address another way.".into()),
            Checked::Unsure(why) => ("unsure", String::new(), why.clone()),
        };
        self.conn.execute("INSERT OR REPLACE INTO checks(ord,was,state,other,why) SELECT id,addr,?,?,? FROM orders WHERE id=?", params![state, other, why, order])?;
        Ok(())
    }

    /// The person decided. The address only ever changes here, to the one that was shown.
    pub fn decide(&self, order: i64, take: bool) -> Result<()> {
        let doubt = self.doubts()?.remove(&order).context("There is nothing to decide about that address any more.")?;
        if take {
            let new = serde_json::to_string(&doubt.other.context("USPS has no other address for that one.")?)?;
            if self.conn.execute("UPDATE orders SET addr=? WHERE id=? AND status IN ('ready','hold') AND l_state IN ('','practice')", params![new, order])? == 0 {
                bail!("That order already has its label.");
            }
            // Written the same way as the order, so that it is known again.
            self.conn.execute("UPDATE checks SET state='taken', other=? WHERE ord=?", params![new, order])?;
        } else {
            self.conn.execute("UPDATE checks SET state='kept' WHERE ord=?", [order])?;
        }
        Ok(())
    }

    /// Whether the store's address, `addr`, was already put right here.
    pub fn put_right(&self, order: i64, addr: &str) -> Result<bool> {
        Ok(self.conn.query_row("SELECT EXISTS(SELECT 1 FROM checks WHERE ord=? AND state='taken' AND was=?)", params![order, addr], |r| r.get(0))?)
    }
}

/// Before anything is priced, when the person wants that. Nothing is changed here: a doubt stops the price and waits
/// for them. If USPS can't answer, that is noted under Stores and nobody has to wait for it.
pub fn check_first(s: &App, all: &[Order]) -> Result<()> {
    if s.with(|d| d.settings())?.get("checkAddress").is_none_or(|v| v != "1") || !Usps.linked() {
        return Ok(());
    }
    for o in all.iter().filter(|o| o.store != "sample") {
        if s.with(|d| d.checked(o.id))? {
            continue;
        }
        match Usps.check(&o.to) {
            Ok(c) => s.with(|d| d.keep_check(o.id, &c))?,
            Err(e) => {
                s.woes.lock().unwrap().insert("usps".into(), e.to_string());
                return Ok(());
            }
        }
        s.woes.lock().unwrap().remove("usps");
    }
    let doubts = s.with(|d| d.doubts())?;
    if let Some((o, d)) = all.iter().find_map(|o| Some((o, doubts.get(&o.id)?))) {
        bail!("Look at the address of order {} first, under Orders. {}", o.no, d.why);
    }
    Ok(())
}

/// Asks about these, each at the first place that knows. Gives back how many have news, and why others have none.
fn look(s: &App, mut left: Vec<Sent>) -> Result<(usize, String)> {
    let (mut news, mut why) = (0, String::new());
    for sv in SERVICES {
        let (mine, rest): (Vec<Sent>, Vec<Sent>) = left.into_iter().partition(|p| sv.linked() && sv.knows(p));
        left = rest;
        for (p, got) in mine.iter().zip(sv.track(&mine)) {
            match got {
                Ok(t) => {
                    s.with(|d| d.tracked(p.order, &t))?;
                    news += 1;
                }
                Err(e) => {
                    why = e.to_string();
                    left.push(p.clone());
                }
            }
        }
    }
    for p in &left {
        s.with(|d| d.not_tracked(p.order))?;
    }
    Ok((news, why))
}

/// Looks for parcels in the background, a few at a time.
pub fn work(app: &AppHandle) {
    std::thread::sleep(Duration::from_secs(45));
    loop {
        let s = app.state::<App>();
        let all = s.with(|d| {
            let on = d.settings()?.get("track").is_none_or(|v| v != "0");
            if on { d.to_look_for(d.number("trackHours", 4)) } else { Ok(vec![]) }
        }).unwrap_or_default();
        if !crate::resting() && !all.is_empty() && look(&s, all).is_ok_and(|n| n.0 > 0) {
            let _ = app.emit("orders", ());
        }
        std::thread::sleep(Duration::from_secs(600));
    }
}

#[tauri::command(async)]
pub fn track_now(s: St, id: i64) -> Out<()> {
    crate::say((|| {
        let all = s.with(|d| d.on_the_way("o.id=?", [id]))?;
        if all.is_empty() {
            bail!("There is no tracking number for that order.");
        }
        let (news, why) = look(&s, all)?;
        if news == 0 {
            bail!("{}", if why.is_empty() { "Only the carrier's own page can say where that one is." } else { &why });
        }
        Ok(())
    })())
}

/// Opens the carrier's own page. The screens only say which order.
#[tauri::command(async)]
pub fn track_page(s: St, id: i64) -> Out<()> {
    let l = crate::say(s.with(|d| d.order(id)))?.label;
    let page = Carrier::of(&l.carrier).or_else(|| Carrier::of_number(&l.tracking)).and_then(|c| c.page(&l.tracking));
    crate::browse(&page.ok_or("There is no page for that number.")?)
}

#[tauri::command(async)]
pub fn track_number(s: St, id: i64, number: String) -> Out<()> {
    crate::say(s.with(|d| d.sent_with(id, &number)))
}

/// Takes the address that USPS wrote, or keeps the one from the store. Any price for the old one is gone.
#[tauri::command(async)]
pub fn address_decide(app: AppHandle, s: St, id: i64, take: bool) -> Out<()> {
    crate::say(s.with(|d| d.decide(id, take)))?;
    if take {
        s.quotes.lock().unwrap().retain(|_, q| q.rates.iter().all(|r| r.0 != id));
        if let Some(r) = &mut *s.station.run.lock().unwrap() {
            r.changed(id);
        }
        station::show(&app);
    }
    Ok(())
}

#[derive(Serialize)]
pub struct Compared {
    service: String,
    total: i64,
}

/// What USPS itself asks for these, only to compare. Nothing can be bought at these prices here.
#[tauri::command(async)]
pub fn usps_prices(s: St, ids: Vec<i64>) -> Out<Vec<Compared>> {
    if !Usps.linked() || ids.is_empty() || ids.len() > 5 {
        return Ok(vec![]);
    }
    let all = crate::say(s.with(|d| d.orders(Some(&ids))))?;
    let places = crate::origins::all(&s);
    let mut found = vec![];
    for o in &all {
        found.push(crate::say(Usps.rates(o, &places.of(o).at, ""))?);
    }
    // Only a service that every one of them can go with.
    let sum = |name: &str| found.iter().map(|f| f.iter().find(|r| r.service == name).map(|r| r.cents)).sum::<Option<i64>>();
    Ok(found.first().into_iter().flatten().filter_map(|r| Some(Compared { service: r.service.clone(), total: sum(&r.service)? })).collect())
}

/// Another of the prices that were just shown. It gets a new number, and the old one can't be bought any more.
#[tauri::command(async)]
pub fn pick_rate(s: St, quote: u64, key: String) -> Out<crate::pack::Quote> {
    let mut all = s.quotes.lock().unwrap();
    let mut new = all.get(&quote).ok_or("That price is too old. Ask for it again.")?.with(&key).ok_or("That one isn't on offer any more. Ask for the price again.")?;
    all.remove(&quote);
    new.id = station::next_quote(&s);
    all.insert(new.id, new.clone());
    Ok(new)
}

#[derive(Serialize)]
pub struct Company {
    id: &'static str,
    name: &'static str,
    linked: bool,
    woe: String,
}

/// The companies that can be connected directly.
#[tauri::command(async)]
pub fn carriers_now(s: St) -> Vec<Company> {
    vec![Company { id: Usps.id(), name: Carrier::Usps.name(), linked: Usps.linked(), woe: s.woes.lock().unwrap().get("usps").cloned().unwrap_or_default() }]
}

#[tauri::command(async)]
pub fn carrier_link(s: St, carrier: Carrier, typed: HashMap<String, String>) -> Out<()> {
    let get = |k: &str| typed.get(k).cloned().unwrap_or_default();
    if carrier != Carrier::Usps {
        return Err(format!("{} can't be connected directly yet.", carrier.name()));
    }
    crate::say(usps::link(&get("id"), &get("secret")))?;
    s.woes.lock().unwrap().remove("usps");
    Ok(())
}

#[tauri::command(async)]
pub fn carrier_unlink(s: St, carrier: Carrier) -> Out<()> {
    if carrier == Carrier::Usps {
        s.woes.lock().unwrap().remove("usps");
        crate::say(usps::unlink())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orders::{sample, Label};

    fn db() -> (tempfile::TempDir, Db) {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        d.take_orders("shop", &sample()).unwrap();
        (t, d)
    }
    fn bought(d: &mut Db, id: i64, number: &str) {
        d.buying(id, "r").unwrap();
        d.labelled(id, &Label { state: "bought".into(), carrier: "USPS".into(), tracking: number.into(), cost: 500, ..Default::default() }).unwrap();
    }

    #[test]
    fn looks_for_what_is_still_on_its_way() {
        let (_t, mut d) = db();
        for id in 1..=6 {
            bought(&mut d, id, &format!("940000000000000000000{id}"));
        }
        let ids = |d: &Db, h| { let mut v: Vec<i64> = d.to_look_for(h).unwrap().iter().map(|s| s.order).collect(); v.sort(); v };
        assert_eq!(ids(&d, 4).len(), 6);
        let see = |d: &Db, id, state, hours: i64| {
            d.tracked(id, &Track { state, ..Default::default() }).unwrap();
            d.conn.execute("UPDATE tracks SET looked=? WHERE ord=?", params![utc(hours), id]).unwrap();
        };
        see(&d, 1, Place::Delivered, 100);
        see(&d, 2, Place::Moving, 3);
        see(&d, 3, Place::Moving, 5);
        see(&d, 4, Place::Out, 3);
        see(&d, 5, Place::Problem, 1);
        d.conn.execute("UPDATE orders SET l_at='2020-01-01 00:00:00' WHERE id=6", []).unwrap();
        assert_eq!(ids(&d, 4), [3, 4]);
        // Never more often than every two hours, whatever is set.
        assert_eq!(ids(&d, 0), [2, 3, 4]);
        // Without an answer, what was known stays.
        d.not_tracked(3).unwrap();
        assert_eq!((ids(&d, 4), d.tracks().unwrap()[&3].state), (vec![4], Place::Moving));
        d.not_tracked(6).unwrap();
        assert_eq!(d.order(6).unwrap().track.unwrap().state, Place::Label);
    }

    #[test]
    fn nobody_looks_for_samples_or_practice() {
        let (_t, mut d) = db();
        d.samples(true).unwrap();
        d.labelled(1, &Label { state: "practice".into(), tracking: "9400000000000000000001".into(), ..Default::default() }).unwrap();
        assert!(d.to_look_for(4).unwrap().is_empty());
    }

    #[test]
    fn a_number_from_somewhere_else_can_be_typed_in() {
        let (_t, mut d) = db();
        assert!(d.sent_with(1, "9400 1000 0000 0000 0000 01").is_err());
        d.ship(&[1]).unwrap();
        d.sent_with(1, "9400 1000 0000 0000 0000 01").unwrap();
        let s = &d.to_look_for(4).unwrap()[0];
        assert_eq!((s.carrier.as_str(), s.number.as_str(), s.ours), ("USPS", "9400100000000000000001", false));
        // The stores only hear about labels that were bought here.
        assert!(d.untold().unwrap().is_empty());
        assert!(d.sent_with(1, "x").is_err());
        bought(&mut d, 2, "9400100000000000000002");
        assert!(d.sent_with(2, "9400100000000000000003").is_err());
    }

    #[test]
    fn an_address_changes_only_when_the_person_says_so() {
        let (_t, mut d) = db();
        let was = d.order(1).unwrap().to;
        let other = Address { zip: "83702-1234".into(), street1: "100 EXAMPLE ST".into(), ..was.clone() };
        d.keep_check(1, &Checked::Other(other.clone())).unwrap();
        let o = d.order(1).unwrap();
        assert_eq!((o.to.clone(), o.check.unwrap().other), (was.clone(), Some(other.clone())));
        d.decide(1, true).unwrap();
        assert_eq!(d.order(1).unwrap().to, other);
        assert!(d.order(1).unwrap().check.is_none() && d.checked(1).unwrap() && d.decide(1, true).is_err());
        // The store still has the old one, and that doesn't undo it.
        d.take_orders("shop", &sample()).unwrap();
        assert_eq!(d.order(1).unwrap().to, other);
        // A new one from the store counts, and has to be looked at again.
        let mut all = sample();
        all[0].to.street1 = "7 New Street".into();
        d.take_orders("shop", &all).unwrap();
        assert_eq!(d.order(1).unwrap().to.street1, "7 New Street");
        assert!(!d.checked(1).unwrap());
        // Kept as it is.
        d.keep_check(2, &Checked::Unsure("USPS can't find that address.".into())).unwrap();
        assert!(d.decide(2, true).is_err());
        d.decide(2, false).unwrap();
        assert!(d.order(2).unwrap().check.is_none() && d.checked(2).unwrap());
        // With a label it is too late.
        d.keep_check(3, &Checked::Other(other.clone())).unwrap();
        bought(&mut d, 3, "9400100000000000000009");
        assert!(d.decide(3, true).is_err());
        // Where people live doesn't stay behind.
        d.forget_addresses().unwrap();
        assert_eq!(d.conn.query_row("SELECT group_concat(ord) FROM checks", [], |r| r.get::<_, String>(0)).unwrap(), "1,2");
        d.drop_store("shop").unwrap();
        assert_eq!(d.conn.query_row("SELECT (SELECT COUNT(*) FROM checks)+(SELECT COUNT(*) FROM tracks)", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    }

    #[test]
    fn what_a_label_costs_outlives_a_crash() {
        let (_t, d) = db();
        d.buying(1, "r1").unwrap();
        d.expects(1, "UPS", "UPS Ground", 910).unwrap();
        let l = d.order(1).unwrap().label;
        assert_eq!((l.state.as_str(), l.carrier.as_str(), l.service.as_str(), l.cost), ("buying", "UPS", "UPS Ground", 910));
        d.not_bought(1).unwrap();
        assert_eq!(d.order(1).unwrap().label, Label::default());
        // Only for one that is being bought.
        d.expects(1, "UPS", "UPS Ground", 910).unwrap();
        assert_eq!(d.order(1).unwrap().label.cost, 0);
    }
}
