//! How many of each part the stores show as left to sell, kept the same as what is on the shelf.
//!
//! A listing belongs to a part when the store's SKU is one of the part's numbers. The app never guesses: a listing
//! without a part is left alone. What a store should show is what is on the shelf, less what is sold and not shipped
//! yet, less what the person wants to keep back. Nothing is sent before someone has turned it on for that store.

use crate::db::{Db, Finder, Item, MOCKUP};
use crate::shelf::enough;
use crate::sites::counts;
use crate::{linked, look_at, stores, App, Out, St};
use anyhow::{bail, Result};
use rusqlite::params;
use serde::Serialize;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

pub const TABLES: &str = "CREATE TABLE IF NOT EXISTS listings(
   store TEXT NOT NULL, ext TEXT NOT NULL, sku TEXT NOT NULL, title TEXT NOT NULL, there INTEGER, more TEXT NOT NULL DEFAULT '',
   woe TEXT NOT NULL DEFAULT '', PRIMARY KEY(store,ext));";

/// Something for sale in a store.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Listing {
    pub store: String,
    /// The store's own number for it. One kind of something with several kinds has its SKU behind a slash.
    pub ext: String,
    pub sku: String,
    pub title: String,
    /// How many the store shows as left. None when it doesn't count them.
    pub there: Option<i64>,
    /// What the store needs to hear besides, such as a place.
    #[serde(skip)]
    pub more: String,
    /// Why it couldn't be changed the last time.
    pub woe: String,
    /// The part, or 0.
    pub item: i64,
    /// How many it should show.
    pub want: i64,
}

impl Listing {
    fn off(&self) -> bool {
        self.item != 0 && self.there.is_some_and(|n| n != self.want)
    }
}

/// What may be sold: what is on the shelf, less what is promised, less what is kept back.
pub fn left(shelf: i64, promised: i64, keep: i64) -> i64 {
    (shelf - promised - keep.max(0)).max(0)
}

/// Whether so much would go to nothing at once that a person should look first. A count that was never filled in
/// looks the same as an empty shelf.
fn odd(all: &[Listing]) -> usize {
    let gone = all.iter().filter(|l| l.off() && l.want == 0).count();
    let known = all.iter().filter(|l| l.item != 0).count();
    if gone >= 5 && gone * 4 > known { gone } else { 0 }
}

impl Db {
    /// How many of each part are sold and still have to go out.
    fn promised(&self) -> Result<HashMap<i64, i64>> {
        let mut q = self.conn.prepare("SELECT l.item,SUM(l.count) FROM lines l JOIN orders o ON o.id=l.ord WHERE l.item<>0 AND o.store<>'sample' AND o.status NOT IN ('shipped','cancelled') GROUP BY l.item")?;
        let mut all: HashMap<i64, i64> = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        // A kit that is sold is its parts that are sold.
        for (kit, parts) in self.kits()? {
            let n = all.remove(&kit).unwrap_or(0);
            for p in parts {
                *all.entry(p.item).or_default() += n * p.count;
            }
        }
        Ok(all)
    }

    /// Orders that came in before their part was in the list get it now, or they would not be taken off.
    fn meet(&self, find: &Finder) -> Result<()> {
        let mut q = self.conn.prepare("SELECT l.rowid,l.sku FROM lines l JOIN orders o ON o.id=l.ord WHERE l.item=0 AND l.sku<>'' AND o.store<>'sample' AND o.status NOT IN ('shipped','cancelled')")?;
        let lone = q.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
        for (row, sku) in lone {
            if let Some(item) = find.find(&sku) {
                self.conn.execute("UPDATE lines SET item=? WHERE rowid=?", [item, row])?;
            }
        }
        Ok(())
    }

    /// How many of a part this store sold that still have to go out.
    fn sold_at(&self, store: &str, item: i64) -> Result<i64> {
        Ok(self.conn.query_row("SELECT COALESCE(SUM(l.count),0) FROM lines l JOIN orders o ON o.id=l.ord WHERE l.item=? AND o.store=? AND o.status NOT IN ('shipped','cancelled')", params![item, store], |r| r.get(0))?)
    }

    /// How many of a part may be sold now.
    pub fn left_of(&self, item: i64) -> Result<i64> {
        let count = |i: i64| -> Result<i64> { Ok(self.get(i)?.filter(|i| i.deleted.is_none()).map_or(0, |i| i.count)) };
        let (promised, keep) = (self.promised()?, self.number("stockKeep", 0));
        let can = |i: i64| -> Result<i64> { Ok(left(count(i)?, promised.get(&i).copied().unwrap_or(0), keep)) };
        match self.kits()?.get(&item) {
            Some(k) => {
                let each: HashMap<i64, i64> = k.iter().map(|p| Ok((p.item, can(p.item)?))).collect::<Result<_>>()?;
                Ok(enough(k, |i| each.get(&i).copied().unwrap_or(0)))
            }
            None => can(item),
        }
    }

    /// Whether a store has a listing with one of this part's numbers.
    pub fn sold_there(&self, store: &str, item: i64) -> Result<bool> {
        Ok(self.listings(store)?.iter().any(|l| l.item == item))
    }

    pub fn listings(&self, store: &str) -> Result<Vec<Listing>> {
        let items = self.items()?;
        self.meet(&Finder::new(&items, false))?;
        let (find, promised, keep, kits) = (Finder::new(&items, false), self.promised()?, self.number("stockKeep", 0), self.kits()?);
        let shelf: HashMap<i64, i64> = items.iter().filter(|i| i.deleted.is_none()).map(|i| (i.id, i.count)).collect();
        let mut q = self.conn.prepare("SELECT store,ext,sku,title,there,more,woe FROM listings WHERE store=? ORDER BY title,ext")?;
        let mut all: Vec<Listing> = q
            .query_map([store], |r| Ok(Listing { store: r.get(0)?, ext: r.get(1)?, sku: r.get(2)?, title: r.get(3)?, there: r.get(4)?, more: r.get(5)?, woe: r.get(6)?, ..Default::default() }))?
            .collect::<rusqlite::Result<_>>()?;
        for l in &mut all {
            l.item = Some(&l.sku).filter(|s| !s.is_empty()).and_then(|s| find.find(s)).unwrap_or(0);
            let can = |i: i64| left(shelf.get(&i).copied().unwrap_or(0), promised.get(&i).copied().unwrap_or(0), keep);
            l.want = kits.get(&l.item).map_or_else(|| can(l.item), |k| enough(k, can));
        }
        Ok(all)
    }

    /// What the store lists now takes the place of what it listed before.
    fn keep_listings(&mut self, store: &str, all: &[Listing]) -> Result<()> {
        let t = self.conn.transaction()?;
        t.execute("DELETE FROM listings WHERE store=?", [store])?;
        for l in all {
            t.execute("INSERT OR REPLACE INTO listings(store,ext,sku,title,there,more) VALUES(?,?,?,?,?,?)", params![store, l.ext, l.sku, l.title, l.there, l.more])?;
        }
        Ok(t.commit()?)
    }

    fn sent_count(&self, l: &Listing, r: &Result<(), String>) -> Result<()> {
        match r {
            Ok(()) => self.conn.execute("UPDATE listings SET there=?, woe='' WHERE store=? AND ext=?", params![l.want, l.store, l.ext])?,
            Err(e) => self.conn.execute("UPDATE listings SET woe=? WHERE store=? AND ext=?", params![e, l.store, l.ext])?,
        };
        Ok(())
    }

    /// Makes a part out of each listing that has none, with the count that the store shows.
    fn parts_from(&mut self, store: &str) -> Result<usize> {
        let mut n = 0;
        // The same thing in two listings becomes one part, so it is looked up again each time.
        for l in self.listings(store)?.into_iter().filter(|l| l.item == 0 && !l.sku.is_empty()) {
            if self.listings(store)?.iter().any(|x| x.ext == l.ext && x.item != 0) {
                continue;
            }
            let i = Item { name: l.title.chars().take(200).collect(), sku: l.sku.clone(), part_no: l.sku.clone(), count: l.there.unwrap_or(0).max(0), ..Default::default() };
            let made = self.add(i, &format!("Added from {}", stores::name(store)))?;
            // The store took its own sales off already, and those are still on the shelf.
            self.meet(&Finder::new(&self.items()?, false))?;
            let sold = self.sold_at(store, made.id)?;
            self.conn.execute("UPDATE items SET count=count+? WHERE id=?", [sold, made.id])?;
            n += 1;
        }
        Ok(n)
    }
}

fn on(s: &App, store: &str) -> bool {
    s.with(|d| Ok(d.number(&format!("stock_{store}"), 0) == 1 && !d.mockup())).unwrap_or(false)
}

/// Asks a store what it lists.
pub fn look(s: &App, store: &str) -> Result<()> {
    let all = if store == "ebay" { s.ebay.listings()? } else { s.passes.listings(store)? };
    s.with(|d| d.keep_listings(store, &all))
}

/// Tells a store every count that isn't right there. Gives back how many it took.
fn send(s: &App, store: &str) -> Result<usize> {
    let all: Vec<Listing> = s.with(|d| d.listings(store))?.into_iter().filter(Listing::off).collect();
    let mut took = 0;
    // eBay takes four at a time, the others one.
    for some in all.chunks(4) {
        let got: Vec<Result<(), String>> = if store == "ebay" { s.ebay.put(some) } else { some.iter().map(|l| s.passes.put(store, l).map_err(|e| e.to_string())).collect() };
        for (l, r) in some.iter().zip(&got) {
            s.with(|d| d.sent_count(l, r))?;
            took += usize::from(r.is_ok());
        }
    }
    Ok(took)
}

/// Keeps the stores right that this is turned on for. `fresh` asks them first what they show now.
pub fn keep(app: &AppHandle, fresh: bool) {
    let s = app.state::<App>();
    let _one = s.stocking.lock().unwrap_or_else(|e| e.into_inner());
    for (store, _) in stores::ALL.iter().filter(|x| counts(x.0) && on(&s, x.0) && linked(&s, x.0)) {
        let done = (|| -> Result<bool> {
            if fresh {
                look(&s, store)?;
            }
            let all = s.with(|d| d.listings(store))?;
            if !all.iter().any(Listing::off) {
                return Ok(false);
            }
            let n = odd(&all);
            if n > 0 {
                bail!("{n} listings would go to 0 at once, so nothing was changed. Open Stock counts and see whether that is right.");
            }
            // What was sold a moment ago has to be known, or it would be put up for sale again.
            look_at(&s, store)?;
            send(&s, store)?;
            Ok(true)
        })();
        let mut woes = s.stock_woes.lock().unwrap();
        match &done {
            Ok(_) => _ = woes.remove(*store),
            Err(e) => _ = woes.insert(store.to_string(), e.to_string()),
        }
        drop(woes);
        if !matches!(done, Ok(false)) {
            let _ = app.emit("stock", ());
        }
    }
}

/// Something went up just now, so the next round asks the stores what they list.
pub static AGAIN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Goes on for as long as the app runs. A change on the shelf goes out within half a minute.
pub fn work(app: &AppHandle) {
    let s = app.state::<App>();
    let mut looked: Option<Instant> = None;
    loop {
        std::thread::sleep(Duration::from_secs(if cfg!(debug_assertions) && std::env::var_os("OPENSHIP_QUICK").is_some() { 2 } else { 20 }));
        if crate::resting() {
            continue;
        }
        let every = Duration::from_secs(60) * s.with(|d| Ok(d.number("syncMinutes", 10))).unwrap_or(10).clamp(5, 1440) as u32;
        let fresh = AGAIN.swap(false, std::sync::atomic::Ordering::SeqCst) || looked.is_none_or(|t| t.elapsed() >= every);
        if fresh {
            looked = Some(Instant::now());
        }
        keep(app, fresh);
        crate::front::keep(app);
    }
}

#[derive(Serialize)]
pub struct Counts {
    store: &'static str,
    name: &'static str,
    on: bool,
    woe: String,
    list: Vec<Listing>,
}

#[tauri::command(async)]
pub fn stock_now(s: St) -> Vec<Counts> {
    let woes = s.stock_woes.lock().unwrap().clone();
    stores::ALL.iter().filter(|x| counts(x.0) && linked(&s, x.0)).map(|(store, name)| Counts { store, name, on: on(&s, store), woe: woes.get(*store).cloned().unwrap_or_default(), list: s.with(|d| d.listings(store)).unwrap_or_default() }).collect()
}

fn ready(s: &App, store: &str) -> Out<()> {
    if s.with(|d| Ok(d.mockup())).unwrap_or(false) {
        return Err(MOCKUP.into());
    }
    if !stores::ALL.iter().any(|x| x.0 == store && counts(x.0)) || !linked(s, store) {
        return Err("Connect that store first.".into());
    }
    Ok(())
}

#[tauri::command(async)]
pub fn stock_look(s: St, store: String) -> Out<()> {
    ready(&s, &store)?;
    let _one = s.stocking.lock().unwrap_or_else(|e| e.into_inner());
    look(&s, &store).map_err(|e| e.to_string())
}

/// The person has seen the list and wants the store to show it. `always` keeps it that way from now on.
#[tauri::command(async)]
pub fn stock_send(s: St, store: String, always: bool) -> Out<usize> {
    ready(&s, &store)?;
    let _one = s.stocking.lock().unwrap_or_else(|e| e.into_inner());
    look_at(&s, &store).map_err(|e| e.to_string())?;
    let n = send(&s, &store).map_err(|e| e.to_string())?;
    if always {
        s.with(|d| d.set(&format!("stock_{store}"), "1")).map_err(|e| e.to_string())?;
    }
    s.stock_woes.lock().unwrap().remove(&store);
    Ok(n)
}

#[tauri::command(async)]
pub fn stock_off(s: St, store: String) -> Out<()> {
    ready(&s, &store)?;
    s.stock_woes.lock().unwrap().remove(&store);
    s.with(|d| d.set(&format!("stock_{store}"), "0")).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn stock_parts(s: St, store: String) -> Out<usize> {
    ready(&s, &store)?;
    let n = s.with(|d| d.parts_from(&store)).map_err(|e| e.to_string())?;
    s.photos.nudge();
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orders::{FromStore, Line};

    fn one(ext: &str, sku: &str, there: i64) -> Listing {
        Listing { store: "ebay".into(), ext: ext.into(), sku: sku.into(), title: format!("Part {sku}"), there: Some(there), ..Default::default() }
    }

    #[test]
    fn shows_what_may_be_sold() {
        assert_eq!((left(5, 0, 0), left(5, 2, 0), left(5, 2, 1), left(1, 3, 0), left(3, 0, -4)), (5, 3, 2, 0, 3));
    }

    #[test]
    fn knows_the_part_and_what_is_promised() {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        let bin = d.add(Item { name: "Bin".into(), part_no: "WPW-10321304".into(), count: 6, ..Default::default() }, "Added").unwrap();
        d.keep_listings("ebay", &[one("1", "WPW10321304", 9), one("2", "other", 4), one("3", "", 1)]).unwrap();
        let get = |d: &Db| d.listings("ebay").unwrap().iter().map(|l| (l.item, l.want, l.off())).collect::<Vec<_>>();
        assert_eq!(get(&d), [(0, 0, false), (bin.id, 6, true), (0, 0, false)]);
        // Two are sold and wait to be packed.
        let o = FromStore { ext: "o1".into(), no: "1".into(), lines: vec![Line { sku: "WPW10321304".into(), name: "Bin".into(), count: 2, ..Default::default() }], ..Default::default() };
        d.take_orders("shopify", &[o]).unwrap();
        assert_eq!(get(&d)[1], (bin.id, 4, true));
        d.set("stockKeep", "1").unwrap();
        assert_eq!(get(&d)[1].1, 3);
        d.set("stockKeep", "0").unwrap();
        // Once they are gone the shelf holds two less, and the store shows the same as before.
        let id = d.orders(None).unwrap()[0].id;
        d.ship(&[id]).unwrap();
        assert_eq!(get(&d)[1], (bin.id, 4, true));
        let l = d.listings("ebay").unwrap().remove(1);
        d.sent_count(&l, &Err("No.".into())).unwrap();
        assert_eq!((d.listings("ebay").unwrap()[1].woe.as_str(), get(&d)[1].2), ("No.", true));
        d.sent_count(&l, &Ok(())).unwrap();
        assert_eq!((d.listings("ebay").unwrap()[1].woe.as_str(), get(&d)[1].2), ("", false));
    }

    #[test]
    fn makes_parts_from_listings_once() {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        d.keep_listings("ebay", &[one("1", "A-1", 3), one("2", "a1", 3), one("3", "B2", 7), one("4", "", 1)]).unwrap();
        assert_eq!(d.parts_from("ebay").unwrap(), 2);
        assert_eq!(d.parts_from("ebay").unwrap(), 0);
        let l = d.listings("ebay").unwrap();
        assert!(l.iter().filter(|l| l.item != 0).count() == 3 && !l.iter().any(Listing::off));
        // Sold before the part was known here: two on eBay itself, and three elsewhere.
        for (store, count) in [("ebay", 2), ("shopify", 3)] {
            let o = FromStore { ext: "o1".into(), no: "1".into(), lines: vec![Line { sku: "C3".into(), name: "C".into(), count, ..Default::default() }], ..Default::default() };
            d.take_orders(store, &[o]).unwrap();
        }
        d.keep_listings("ebay", &[one("5", "C3", 9)]).unwrap();
        assert_eq!(d.parts_from("ebay").unwrap(), 1);
        assert_eq!(d.listings("ebay").unwrap()[0].want, 6);
        assert_eq!(d.items().unwrap().iter().find(|i| i.sku == "C3").unwrap().count, 11);
    }

    #[test]
    fn stops_when_everything_would_go_to_nothing() {
        let l = |want: i64| Listing { item: 1, there: Some(4), want, ..Default::default() };
        let list = |gone: usize, fine: usize| (0..gone).map(|_| l(0)).chain((0..fine).map(|_| l(4))).collect::<Vec<_>>();
        assert_eq!((odd(&list(4, 0)), odd(&list(6, 2)), odd(&list(6, 60))), (0, 6, 0));
    }
}
