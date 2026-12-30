//! What sold, for the books. QuickBooks Online takes journal entries from a file: one entry for each day or month, with
//! the money on one side and the sales on the other. A direct link would need a developer account at Intuit and its
//! approval, and this needs neither.
//!
//! An order counts on the day it ships. What went into a file is written down, so nothing goes in twice, and an order
//! that comes back or changes afterwards is put right in the next file.

use crate::db::{now, Db};
use crate::{say, Out, St};
use anyhow::{ensure, Context, Result};
use chrono::{Datelike, Days, Local, NaiveDate};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use tauri::{AppHandle, Emitter, Manager};

pub const TABLES: &str = "
 CREATE TABLE IF NOT EXISTS books(
   id INTEGER PRIMARY KEY, ord INTEGER NOT NULL, kind TEXT NOT NULL, cents INTEGER NOT NULL, entry TEXT NOT NULL, file INTEGER NOT NULL, at TEXT NOT NULL);
 CREATE INDEX IF NOT EXISTS books_ord ON books(ord);";

/// QuickBooks takes fewer than 1,000 rows at once.
const ROWS: usize = 950;

/// How somebody wants it, and what their accounts are called in QuickBooks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Want {
    /// The first day, like 2026-12-01.
    pub from: String,
    pub monthly: bool,
    pub money: String,
    pub sales: String,
    pub post: bool,
    pub post_to: String,
    pub post_from: String,
    pub cost: bool,
    pub cost_to: String,
    pub cost_from: String,
}

impl Default for Want {
    /// The names that a new company has in QuickBooks Online.
    fn default() -> Self {
        let first = Local::now().date_naive().with_day(1).unwrap_or_default();
        Self {
            from: first.to_string(), monthly: false, money: "Undeposited Funds".into(), sales: "Sales of Product Income".into(), post: false, post_to: "Shipping".into(), post_from: String::new(), cost: false,
            cost_to: "Cost of Goods Sold".into(), cost_from: "Inventory Asset".into(),
        }
    }
}

/// What one order adds up to now.
struct Sold {
    day: Option<NaiveDate>,
    shop: String,
    sale: i64,
    post: i64,
    cost: i64,
}

#[derive(Clone, Debug, PartialEq)]
struct Move {
    order: i64,
    kind: &'static str,
    cents: i64,
    shop: String,
}

#[derive(Debug, Default)]
struct Entry {
    no: String,
    day: NaiveDate,
    /// Puts something right that was in an earlier file.
    fix: bool,
    moves: Vec<Move>,
}

#[derive(Debug, Default, Serialize)]
pub struct Plan {
    pub entries: usize,
    pub orders: usize,
    /// Cents of new sales, and what earlier ones are changed by.
    pub sales: i64,
    pub fixes: i64,
    pub first: String,
    pub last: String,
    /// Orders that went out with a part whose cost isn't known.
    pub no_cost: usize,
    /// Entries that wait for the next file, because this one is full.
    pub more: usize,
    /// When the last file was made, and how many orders it had.
    pub file_at: String,
    pub file_orders: usize,
}

fn shop_name(id: &str) -> &str {
    match id {
        "ebay" => "eBay",
        "shopify" => "Shopify",
        "walmart" => "Walmart",
        "amazon" => "Amazon",
        "etsy" => "Etsy",
        "wix" => "Wix",
        "godaddy" => "GoDaddy",
        "woo" => "WooCommerce",
        "bigcommerce" => "BigCommerce",
        "magento" => "Magento",
        "squarespace" => "Squarespace",
        "site" => "Website",
        "tiktok" => "TikTok Shop",
        "file" | "" => "Order file",
        "hand" => "By phone or in person",
        other => other,
    }
}

fn money(cents: i64) -> String {
    format!("{}.{:02}", cents.abs() / 100, cents.abs() % 100)
}

impl Db {
    /// All orders, with what was split into several boxes as one, and how many have a part without a cost.
    fn sold(&self) -> Result<(HashMap<i64, Sold>, HashMap<i64, bool>)> {
        let mut costs: HashMap<i64, i64> = HashMap::new();
        let mut open: HashMap<i64, bool> = HashMap::new();
        let mut q = self.conn.prepare("SELECT l.ord,l.count,COALESCE(i.cost,'') FROM lines l LEFT JOIN items i ON i.id=l.item")?;
        for r in q.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?)))? {
            let (ord, count, cost) = r?;
            let each = crate::web::cents(&serde_json::Value::String(cost));
            *costs.entry(ord).or_default() += each * count;
            *open.entry(ord).or_default() |= each <= 0;
        }
        let mut q = self.conn.prepare("SELECT id,CASE WHEN piece_of<>0 THEN piece_of ELSE id END,CASE WHEN via<>'' THEN via ELSE store END,total,status,refunded,shipped,l_state,l_cost,l_at,placed FROM orders WHERE store NOT IN ('sample','past') ORDER BY id")?;
        // Shipments that came over from ShipStation are in somebody's books already.
        let mut all: HashMap<i64, Sold> = HashMap::new();
        let mut bare: HashMap<i64, bool> = HashMap::new();
        let rows = q.query_map([], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?, r.get::<_, String>(4)?, r.get::<_, bool>(5)?, [r.get::<_, String>(6)?, r.get::<_, String>(9)?, r.get::<_, String>(10)?], r.get::<_, String>(7)?, r.get::<_, i64>(8)?))
        })?;
        for r in rows {
            let (id, whole, shop, total, status, refunded, [shipped, label, placed], state, post) = r?;
            let s = all.entry(whole).or_insert(Sold { day: None, shop, sale: 0, post: 0, cost: 0 });
            if status == "shipped" {
                // The store may only say when it was bought, in UTC.
                let day = [&shipped, &label].into_iter().find_map(|d| NaiveDate::parse_from_str(d.get(..10)?, "%Y-%m-%d").ok()).or_else(|| Some(chrono::DateTime::parse_from_rfc3339(&placed).ok()?.with_timezone(&Local).date_naive()));
                s.day = s.day.min(day).or(day);
                if !refunded {
                    s.sale += total;
                    s.cost += costs.get(&id).copied().unwrap_or(0);
                    *bare.entry(whole).or_default() |= open.get(&id).copied().unwrap_or(true);
                }
                if state == "bought" {
                    s.post += post;
                }
            }
        }
        Ok((all, bare))
    }

    /// What goes into the next file.
    fn books_plan(&self, w: &Want, today: NaiveDate) -> Result<(Vec<Entry>, Plan)> {
        let from = NaiveDate::parse_from_str(&w.from, "%Y-%m-%d").ok().context("Pick the first day.")?;
        // A day or month that isn't over could still get more.
        let until = if w.monthly { today.with_day(1).unwrap_or(today) } else { today } - Days::new(1);
        let mut had: HashMap<(i64, String), i64> = HashMap::new();
        let mut q = self.conn.prepare("SELECT ord,kind,SUM(cents) FROM books GROUP BY ord,kind")?;
        for r in q.query_map([], |r| Ok(((r.get(0)?, r.get(1)?), r.get(2)?)))? {
            let (k, v) = r?;
            had.insert(k, v);
        }
        let (all, bare) = self.sold()?;
        let mut by: BTreeMap<(bool, NaiveDate), Vec<Move>> = BTreeMap::new();
        let mut plan = Plan::default();
        let mut ids: Vec<&i64> = all.keys().collect();
        ids.sort();
        for id in ids {
            let s = &all[id];
            for (kind, on, want) in [("sale", true, s.sale), ("post", w.post, s.post), ("cost", w.cost, s.cost)] {
                if !on {
                    continue;
                }
                let one = |cents| Move { order: *id, kind, cents, shop: s.shop.clone() };
                match (had.get(&(*id, kind.to_string())), s.day) {
                    (None, Some(day)) if want != 0 && day >= from && day <= until => {
                        let day = if w.monthly { last_of(day) } else { day };
                        by.entry((false, day)).or_default().push(one(want));
                        if kind == "sale" {
                            plan.orders += 1;
                            plan.no_cost += usize::from(w.cost && bare.get(id) == Some(&true));
                        }
                    }
                    // What a part costs today doesn't change what it cost then.
                    (Some(was), _) if *was != want && (kind != "cost" || want == 0 || *was == 0) => by.entry((true, today)).or_default().push(one(want - was)),
                    _ => {}
                }
            }
        }
        let mut entries = vec![];
        let mut rows = 0;
        for ((fix, day), moves) in by {
            let mut e = Entry { no: String::new(), day, fix, moves };
            let n = e.rows(w).len();
            if n == 0 || rows + n > ROWS {
                plan.more += usize::from(n > 0);
                continue;
            }
            rows += n;
            e.no = self.entry_no(&if fix { format!("OS{}C", day.format("%Y%m%d")) } else if w.monthly { format!("OS{}", day.format("%Y%m")) } else { format!("OS{}", day.format("%Y%m%d")) })?;
            let sales: i64 = e.moves.iter().filter(|m| m.kind == "sale").map(|m| m.cents).sum();
            *(if fix { &mut plan.fixes } else { &mut plan.sales }) += sales;
            entries.push(e);
        }
        plan.entries = entries.len();
        let days = || entries.iter().filter(|e| !e.fix).map(|e| e.day);
        plan.first = days().min().map(|d| d.to_string()).unwrap_or_default();
        plan.last = days().max().map(|d| d.to_string()).unwrap_or_default();
        (plan.file_at, plan.file_orders) = self.conn.query_row("SELECT COALESCE(MAX(at),''),COUNT(DISTINCT ord) FROM books WHERE file=(SELECT MAX(file) FROM books)", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok((entries, plan))
    }

    /// QuickBooks may turn away a number that it has, so a second entry for the same day gets a -2.
    fn entry_no(&self, base: &str) -> Result<String> {
        let mut q = self.conn.prepare("SELECT 1 FROM books WHERE entry=?")?;
        for n in 1.. {
            let no = if n == 1 { base.to_string() } else { format!("{base}-{n}") };
            if !q.exists([&no])? {
                return Ok(no);
            }
        }
        unreachable!()
    }

    fn books_keep(&mut self, entries: &[Entry]) -> Result<()> {
        let t = self.conn.transaction()?;
        let file: i64 = t.query_row("SELECT COALESCE(MAX(file),0)+1 FROM books", [], |r| r.get(0))?;
        for e in entries {
            for m in &e.moves {
                t.execute("INSERT INTO books(ord,kind,cents,entry,file,at) VALUES(?,?,?,?,?,?)", params![m.order, m.kind, m.cents, e.no, file, now()])?;
            }
        }
        Ok(t.commit()?)
    }

    /// Forgets the last file, as if it had never been made.
    fn books_back(&self) -> Result<usize> {
        Ok(self.conn.execute("DELETE FROM books WHERE file=(SELECT MAX(file) FROM books)", [])?)
    }
}

fn last_of(day: NaiveDate) -> NaiveDate {
    let next = if day.month() == 12 { NaiveDate::from_ymd_opt(day.year() + 1, 1, 1) } else { NaiveDate::from_ymd_opt(day.year(), day.month() + 1, 1) };
    next.unwrap_or(day) - Days::new(1)
}

impl Entry {
    /// Account, words, and cents: what goes on the left is over 0, and what goes on the right is under it.
    fn rows(&self, w: &Want) -> Vec<(String, String, i64)> {
        let mut out = vec![];
        let mut shops: BTreeMap<&str, (i64, usize)> = BTreeMap::new();
        for m in self.moves.iter().filter(|m| m.kind == "sale") {
            let x = shops.entry(shop_name(&m.shop)).or_default();
            *x = (x.0 + m.cents, x.1 + 1);
        }
        for (shop, (cents, n)) in &shops {
            let what = if self.fix { "changed or refunded" } else { "sold" };
            out.push((w.money.clone(), format!("{shop}: {n} {} {what}", if *n == 1 { "order" } else { "orders" }), *cents));
        }
        let total = |kind: &str| self.moves.iter().filter(|m| m.kind == kind).map(|m| m.cents).sum::<i64>();
        out.push((w.sales.clone(), if self.fix { "Changes to earlier sales" } else { "Sales" }.into(), -total("sale")));
        for (kind, to, from, words) in [("post", &w.post_to, &w.post_from, "Postage"), ("cost", &w.cost_to, &w.cost_from, "Parts that went out")] {
            out.push((to.clone(), words.into(), total(kind)));
            out.push((from.clone(), words.into(), -total(kind)));
        }
        out.retain(|r| r.2 != 0);
        out
    }
}

fn table(entries: &[Entry], w: &Want) -> Result<Vec<u8>> {
    let mut f = csv::Writer::from_writer(vec![]);
    f.write_record(["Journal No.", "Journal Date", "Account Name", "Description", "Debits", "Credits"])?;
    for e in entries {
        for (account, words, cents) in e.rows(w) {
            let (left, right) = if cents > 0 { (money(cents), String::new()) } else { (String::new(), money(cents)) };
            f.write_record([&e.no, &e.day.format("%m/%d/%Y").to_string(), account.trim(), &words, &left, &right])?;
        }
    }
    Ok(f.into_inner()?)
}

/// How it was wanted the last time.
fn wanted(d: &Db) -> Want {
    d.settings().ok().and_then(|s| serde_json::from_str(s.get("books")?).ok()).unwrap_or_default()
}

#[derive(Serialize)]
pub struct Now {
    want: Want,
    plan: Plan,
}

/// What the next file would hold. Without `want` it is as the last time.
#[tauri::command(async)]
pub fn books_now(s: St, want: Option<Want>) -> Out<Now> {
    say(s.with(|d| {
        let want = want.unwrap_or_else(|| wanted(d));
        let plan = d.books_plan(&want, Local::now().date_naive())?.1;
        Ok(Now { want, plan })
    }))
}

/// Makes the file, in Downloads, and remembers what is in it.
#[tauri::command(async)]
pub fn books_file(app: AppHandle, s: St, want: Want) -> Out<Plan> {
    say((|| {
        for (on, name) in [(true, &want.money), (true, &want.sales), (want.post, &want.post_to), (want.post, &want.post_from), (want.cost, &want.cost_to), (want.cost, &want.cost_from)] {
            ensure!(!on || !name.trim().is_empty(), "Type the name of every account.");
        }
        let dir = app.path().download_dir().unwrap_or_else(|_| s.dir.clone());
        let (plan, file) = s.with(|d| {
            d.set("books", &serde_json::to_string(&want)?)?;
            let (entries, plan) = d.books_plan(&want, Local::now().date_naive())?;
            ensure!(!entries.is_empty(), "There is nothing new for QuickBooks.");
            let day = Local::now().format("%Y-%m-%d").to_string();
            let file = (1..).map(|n| dir.join(if n == 1 { format!("QuickBooks {day}.csv") } else { format!("QuickBooks {day} {n}.csv") })).find(|p| !p.exists()).context("Couldn't save the file.")?;
            std::fs::write(&file, table(&entries, &want)?).with_context(|| format!("Couldn't save to {}.", file.display()))?;
            // Without this it would all be in the next file again, so then this file goes too.
            d.books_keep(&entries).inspect_err(|_| _ = std::fs::remove_file(&file))?;
            Ok((plan, file))
        })?;
        let _ = app.emit("saved", file.to_string_lossy());
        Ok(plan)
    })())
}

/// The last file wasn't used, so its orders go into the next one again.
#[tauri::command(async)]
pub fn books_undo(s: St) -> Out<()> {
    say(s.with(|d| d.books_back())).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Item;
    use crate::orders::{FromStore, Line};

    fn day(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    fn shop() -> (tempfile::TempDir, Db) {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        d.add(Item { name: "Pump".into(), part_no: "P1".into(), count: 9, cost: "4.50".into(), ..Default::default() }, "Added").unwrap();
        let one = |n: &str, total| FromStore { ext: n.into(), no: n.into(), total, lines: vec![Line { ext: "x".into(), sku: "P1".into(), name: "Pump".into(), count: 2, price: total / 2, ..Default::default() }], ..Default::default() };
        d.take_orders("ebay", &[one("1", 2000), one("2", 3001)]).unwrap();
        d.take_orders("shopify", &[one("3", 1000), one("4", 9900)]).unwrap();
        for (id, at) in [(1, "2026-12-01"), (2, "2026-12-01"), (3, "2026-12-01"), (4, "2026-12-03")] {
            d.conn.execute("UPDATE orders SET status='shipped', shipped=?1||' 10:00:00', l_state='bought', l_cost=500, l_at=?1||' 10:00:00' WHERE id=?2", params![at, id]).unwrap();
        }
        (t, d)
    }

    fn text(e: &[Entry], w: &Want) -> Vec<String> {
        String::from_utf8(table(e, w).unwrap()).unwrap().lines().skip(1).map(String::from).collect()
    }

    /// Every entry has as much on the left as on the right.
    fn even(e: &[Entry], w: &Want) {
        for e in e {
            assert_eq!(e.rows(w).iter().map(|r| r.2).sum::<i64>(), 0, "{e:?}");
        }
    }

    #[test]
    fn each_day_once() {
        let (_t, mut d) = shop();
        let w = Want { from: "2026-12-01".into(), ..Default::default() };
        let (e, p) = d.books_plan(&w, day("2026-12-03")).unwrap();
        // The third isn't over yet.
        assert_eq!(text(&e, &w), [
            "OS20261201,12/01/2026,Undeposited Funds,Shopify: 1 order sold,10.00,",
            "OS20261201,12/01/2026,Undeposited Funds,eBay: 2 orders sold,50.01,",
            "OS20261201,12/01/2026,Sales of Product Income,Sales,,60.01",
        ]);
        assert_eq!((p.entries, p.orders, p.sales, p.fixes, p.first.as_str(), p.more), (1, 3, 6001, 0, "2026-12-01", 0));
        d.books_keep(&e).unwrap();
        assert!(d.books_plan(&w, day("2026-12-03")).unwrap().0.is_empty());
        let (e, p) = d.books_plan(&w, day("2026-12-04")).unwrap();
        assert_eq!((e.len(), p.sales, p.file_orders), (1, 9900, 3));
        // The file was thrown away.
        d.books_back().unwrap();
        assert_eq!(d.books_plan(&w, day("2026-12-04")).unwrap().1.orders, 4);
    }

    #[test]
    fn what_comes_back_is_put_right() {
        let (_t, mut d) = shop();
        let w = Want { from: "2026-12-01".into(), post: true, post_from: "Checking".into(), cost: true, ..Default::default() };
        let (e, p) = d.books_plan(&w, day("2026-12-05")).unwrap();
        even(&e, &w);
        assert_eq!((e.len(), p.no_cost), (2, 0));
        assert!(text(&e, &w).contains(&"OS20261201,12/01/2026,Checking,Postage,,15.00".to_string()) && text(&e, &w).contains(&"OS20261201,12/01/2026,Cost of Goods Sold,Parts that went out,27.00,".to_string()));
        d.books_keep(&e).unwrap();
        // One is refunded, one label costs more in the end, and the price of the part goes up, which changes nothing.
        d.conn.execute("UPDATE orders SET refunded=1 WHERE id=2", []).unwrap();
        d.conn.execute("UPDATE orders SET l_cost=650 WHERE id=3", []).unwrap();
        d.conn.execute("UPDATE items SET cost='9'", []).unwrap();
        let (e, p) = d.books_plan(&w, day("2026-12-05")).unwrap();
        even(&e, &w);
        assert_eq!(text(&e, &w), [
            "OS20261205C,12/05/2026,Undeposited Funds,eBay: 1 order changed or refunded,,30.01",
            "OS20261205C,12/05/2026,Sales of Product Income,Changes to earlier sales,30.01,",
            "OS20261205C,12/05/2026,Shipping,Postage,1.50,",
            "OS20261205C,12/05/2026,Checking,Postage,,1.50",
            "OS20261205C,12/05/2026,Cost of Goods Sold,Parts that went out,,9.00",
            "OS20261205C,12/05/2026,Inventory Asset,Parts that went out,9.00,",
        ]);
        assert_eq!((p.orders, p.fixes), (0, -3001));
        d.books_keep(&e).unwrap();
        assert!(d.books_plan(&w, day("2026-12-05")).unwrap().0.is_empty());
        // Again on the same day, so the number is another one.
        d.conn.execute("UPDATE orders SET refunded=1 WHERE id=1", []).unwrap();
        assert_eq!(d.books_plan(&w, day("2026-12-05")).unwrap().0[0].no, "OS20261205C-2");
    }

    #[test]
    fn months_and_split_orders() {
        let (_t, mut d) = shop();
        let w = Want { from: "2026-12-01".into(), monthly: true, ..Default::default() };
        assert!(d.books_plan(&w, day("2026-12-31")).unwrap().0.is_empty());
        let (e, _) = d.books_plan(&w, day("2027-01-01")).unwrap();
        assert_eq!((e.len(), e[0].no.as_str(), e[0].day), (1, "OS202612", day("2026-12-31")));
        d.books_keep(&e).unwrap();
        // One order in two boxes is still one order with the same money.
        d.conn.execute("INSERT INTO orders(store,ext,no,addr,total,placed,due,service,status,shipped,piece_of) SELECT store,'1b','1b',addr,800,placed,due,service,status,shipped,1 FROM orders WHERE id=1", []).unwrap();
        d.conn.execute("UPDATE orders SET total=1200 WHERE id=1", []).unwrap();
        assert!(d.books_plan(&w, day("2027-01-01")).unwrap().0.is_empty());
    }

    #[test]
    fn a_long_time_takes_several_files() {
        let (_t, mut d) = shop();
        d.conn.execute_batch("WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i+1 FROM n WHERE i<599) INSERT INTO orders(store,ext,no,addr,total,placed,due,service,status,shipped) SELECT 'ebay','n'||i,'n'||i,'{}',100,'','','','shipped',date('2025-01-01','+'||i||' days')||' 09:00:00' FROM n").unwrap();
        let w = Want { from: "2025-01-01".into(), ..Default::default() };
        let (e, p) = d.books_plan(&w, day("2026-12-31")).unwrap();
        assert_eq!((e.len(), p.more), (475, 127));
        assert!(text(&e, &w).len() < 1000);
        d.books_keep(&e).unwrap();
        assert_eq!(d.books_plan(&w, day("2026-12-31")).unwrap().1.more, 0);
    }
}
