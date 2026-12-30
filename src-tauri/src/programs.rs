//! Other programs. Two ways, and neither is on until somebody asks for it:
//! - Telling: when an order comes in, ships or comes back, a small message goes to one https address. Services like Zapier
//!   and Make take it from there. It is kept what was told, so nothing is told twice, and a service that is down gets
//!   it later.
//! - Asking: a program on the same network can read orders and parts, type an order in and put a count right, with a key
//!   of its own. phone.rs listens for it, so it works while phones can connect.

use crate::db::{now, Db};
use crate::hand::Typed;
use crate::orders::{Address, Line, Order};
use crate::web::{self, keys, Body};
use crate::{say, station, App, Out, St};
use anyhow::{ensure, Context, Result};
use rusqlite::params;
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

pub const TABLES: &str = "CREATE TABLE IF NOT EXISTS hooked(ord INTEGER NOT NULL, what TEXT NOT NULL, at TEXT NOT NULL, PRIMARY KEY(ord,what)) WITHOUT ROWID;";

const TELL: &str = "tell";
const ASK: &str = "ask";
/// What can be told, and which orders have it. What went out at ShipStation before the move is no news.
const WHATS: [(&str, &str); 3] = [
    ("order.new", "o.status IN ('ready','hold','shipped') AND o.l_state<>'moved'"),
    ("order.shipped", "o.status='shipped' AND o.l_state<>'moved'"),
    ("order.returned", "EXISTS(SELECT 1 FROM returned r WHERE r.ord=o.id)"),
];
static WOE: Mutex<String> = Mutex::new(String::new());

fn woe(t: &str) {
    *WOE.lock().unwrap_or_else(|e| e.into_inner()) = t.into();
}

fn text(v: &Option<Value>, k: &str) -> String {
    v.as_ref().and_then(|v| v[k].as_str()).unwrap_or_default().to_string()
}

/// An order as other programs see it. Who bought it only goes along when that is wanted.
fn told(o: &Order, buyer: bool) -> Value {
    let mut v = json!({
        "id": o.id, "number": o.no, "store": o.store, "status": o.status, "placed": o.placed, "ship_by": o.due, "total": dollars(o.total), "note": o.note, "tags": o.tags,
        "lines": o.lines.iter().map(|l| json!({ "part_number": l.part_no, "sku": l.sku, "name": l.name, "options": l.picked(), "count": l.count, "price": dollars(l.price) })).collect::<Vec<_>>(),
    });
    if o.label.state == "bought" {
        v["label"] = json!({ "carrier": o.label.carrier, "service": o.label.service, "tracking": o.label.tracking, "cost": dollars(o.label.cost) });
    }
    if let Some(r) = &o.returned {
        v["returned"] = json!({ "good": r.shelf, "broken": r.broken, "why": o.why });
    }
    if buyer {
        v["buyer"] = json!({ "email": o.mail, "name": o.to.name, "company": o.to.company, "street1": o.to.street1, "street2": o.to.street2, "city": o.to.city, "state": o.to.state, "zip": o.to.zip, "country": o.to.country, "phone": o.to.phone });
    }
    v
}

fn dollars(cents: i64) -> String {
    format!("{}{}.{:02}", if cents < 0 { "-" } else { "" }, cents.abs() / 100, cents.abs() % 100)
}

impl Db {
    /// What still has to be told, the oldest first.
    fn untold_programs(&self, most: usize) -> Result<Vec<(i64, &'static str)>> {
        let mut all = vec![];
        for (what, which) in WHATS {
            let mut q = self.conn.prepare(&format!("SELECT o.id FROM orders o WHERE o.store<>'sample' AND {which} AND NOT EXISTS(SELECT 1 FROM hooked h WHERE h.ord=o.id AND h.what=?) ORDER BY o.id LIMIT {most}"))?;
            all.extend(q.query_map([what], |r| r.get::<_, i64>(0))?.collect::<rusqlite::Result<Vec<_>>>()?.into_iter().map(|id| (id, what)));
        }
        all.sort_by_key(|x| x.0);
        all.truncate(most);
        Ok(all)
    }

    fn hooked(&self, ord: i64, what: &str) -> Result<()> {
        self.conn.execute("INSERT OR IGNORE INTO hooked(ord,what,at) VALUES(?,?,?)", params![ord, what, now()])?;
        Ok(())
    }

    /// Everything until now counts as told, so that turning it on doesn't send years of orders.
    fn hooked_all(&self) -> Result<()> {
        for (what, which) in WHATS {
            self.conn.execute(&format!("INSERT OR IGNORE INTO hooked(ord,what,at) SELECT o.id,?,? FROM orders o WHERE {which}"), params![what, now()])?;
        }
        Ok(())
    }
}

/// Test builds may tell the stand-in.
fn right_place(url: &str) -> bool {
    web::https(url).is_some() || cfg!(debug_assertions) && std::env::var("OPENSHIP_WEB").is_ok_and(|w| url.starts_with(&format!("{w}/")))
}

fn tell(url: &str, secret: &str, what: &str, order: Value) -> Result<()> {
    let body = json!({ "event": what, "sent": chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(), "order": order });
    // Signed over the very letters that are sent.
    let sign = format!("sha256={}", crate::doors::proof(secret, &body.to_string()));
    let a = web::ask_within("The other program", "POST", url, &[("X-OpenShip-Event", what), ("X-OpenShip-Signature", &sign)], Some(&Body::Json(body)), 20)?;
    ensure!(a.ok(), "The other program answered with error {}.", a.status);
    Ok(())
}

/// Tells what is new. Gives back whether the other side can take more right now.
fn round(s: &App) -> bool {
    let Ok(Some(v)) = keys::get(TELL) else { return true };
    let (url, secret) = (text(&Some(v.clone()), "url"), text(&Some(v), "secret"));
    let Ok(list) = s.with(|d| {
        let buyer = d.number("tellBuyer", 0) == 1;
        d.untold_programs(20)?.into_iter().map(|(id, what)| Ok((id, what, told(&d.order(id)?, buyer)))).collect::<Result<Vec<_>>>()
    }) else { return true };
    for (id, what, order) in list {
        if let Err(e) = tell(&url, &secret, what, order) {
            woe(&format!("{e:#}"));
            return false;
        }
        woe("");
        let _ = s.with(|d| d.hooked(id, what));
    }
    true
}

pub fn work(app: &AppHandle) {
    let every = std::env::var("OPENSHIP_TELL_EVERY").ok().filter(|_| cfg!(debug_assertions)).and_then(|v| v.parse().ok()).unwrap_or(20);
    let mut wait = every;
    loop {
        std::thread::sleep(Duration::from_secs(wait));
        // One that is down is asked less and less, up to once in half an hour.
        wait = if crate::resting() || round(&app.state::<App>()) { every } else { (wait * 2).min(1800) };
    }
}

#[derive(Serialize)]
pub struct Shown {
    url: String,
    secret: String,
    buyer: bool,
    woe: String,
    /// How many messages went out until now.
    sent: i64,
    ask: String,
    /// Where a program on this network asks, while phones can connect.
    at: String,
}

#[tauri::command(async)]
pub fn programs_now(app: AppHandle, s: St) -> Out<Shown> {
    let (t, a) = (say(keys::get(TELL))?, say(keys::get(ASK))?);
    let at = crate::remote::now(&app)["short"].as_str().map(|l| format!("http://{l}/api")).unwrap_or_default();
    let since = text(&t, "since");
    say(s.with(|d| {
        Ok(Shown {
            url: text(&t, "url"), secret: text(&t, "secret"), buyer: d.number("tellBuyer", 0) == 1, woe: WOE.lock().unwrap_or_else(|e| e.into_inner()).clone(),
            sent: d.conn.query_row("SELECT COUNT(*) FROM hooked WHERE at>?", [&since], |r| r.get(0))?, ask: text(&a, "key"), at,
        })
    }))
}

/// Sends a try first, and keeps the address only when it is taken.
#[tauri::command(async)]
pub fn tell_link(s: St, url: String) -> Out<()> {
    say((|| {
        let url = url.trim();
        ensure!(right_place(url), "Paste the whole address. It starts with https://.");
        let old = keys::get(TELL)?;
        let secret = Some(text(&old, "secret")).filter(|x| !x.is_empty()).map_or_else(crate::phone::new_key, Ok)?;
        tell(url, &secret, "test", json!({ "number": "TEST-1", "status": "ready", "lines": [] }))?;
        s.with(|d| d.hooked_all())?;
        // A second later than what was just written down, so that only what really goes out is counted.
        std::thread::sleep(Duration::from_millis(1100));
        keys::put(TELL, &json!({ "url": url, "secret": secret, "since": now() }))?;
        woe("");
        Ok(())
    })())
}

#[tauri::command(async)]
pub fn tell_unlink() -> Out<()> {
    woe("");
    say(keys::clear(TELL))
}

/// A key for programs that ask, a new one each time, or none any more.
#[tauri::command(async)]
pub fn ask_key(on: bool) -> Out<()> {
    say(if on { crate::phone::new_key().and_then(|k| keys::put(ASK, &json!({ "key": k }))) } else { keys::clear(ASK) })
}

fn field(v: &Value, k: &str) -> String {
    match &v[k] {
        Value::String(s) => s.trim().chars().take(300).collect(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

/// One question from a program with the right key: the number of the answer, and the answer.
pub fn answer(app: &AppHandle, how: &str, path: &str, asked: &str, body: &[u8]) -> (u16, Value) {
    let s = app.state::<App>();
    let done = (|| -> Result<Option<Value>> {
        let given = || serde_json::from_slice::<Value>(body).context("The message isn't JSON.");
        Ok(Some(match (how, path) {
            ("GET", "orders") => {
                let status = asked.split('&').find_map(|p| p.strip_prefix("status=")).unwrap_or("ready");
                ensure!(["ready", "hold", "shipped", "cancelled"].contains(&status), "The status is ready, hold, shipped or cancelled.");
                let l: Vec<Value> = s.with(|d| d.orders_shown())?.iter().filter(|o| o.status == status).take(1000).map(|o| told(o, true)).collect();
                json!({ "orders": l })
            }
            ("GET", "parts") => json!({ "parts": s.with(|d| d.items_shown())?.iter().filter(|i| i.deleted.is_none()).map(|i| json!({ "id": i.id, "part_number": i.part_no, "sku": i.sku, "upc": i.upc, "name": i.name, "brand": i.brand, "count": i.count, "place": i.place, "price": i.price, "cost": i.cost })).collect::<Vec<_>>() }),
            ("POST", "orders") => {
                let v = given()?;
                let t = |k: &str| field(&v["buyer"], k);
                let to = Address { name: t("name"), company: t("company"), street1: t("street1"), street2: t("street2"), city: t("city"), state: t("state"), zip: t("zip"), country: t("country"), phone: t("phone") };
                let items = s.with(|d| d.items_shown())?;
                let lines = v["lines"].as_array().context("The order has no lines.")?.iter().map(|l| {
                    let no = Some(field(l, "part_number")).filter(|n| !n.is_empty()).unwrap_or_else(|| field(l, "sku"));
                    let is = |x: &str| !x.is_empty() && crate::db::squash(x) == crate::db::squash(&no);
                    let i = items.iter().find(|i| i.deleted.is_none() && (is(&i.part_no) || is(&i.sku)));
                    let name = Some(field(l, "name")).filter(|n| !n.is_empty()).or(i.map(|i| i.name.clone())).unwrap_or_else(|| no.clone());
                    Ok(Line { sku: i.map_or(no, |i| if i.sku.is_empty() { i.part_no.clone() } else { i.sku.clone() }), name, item: i.map_or(0, |i| i.id), count: l["count"].as_i64().unwrap_or(1), price: web::cents(&l["price"]), ..Default::default() })
                }).collect::<Result<Vec<_>>>()?;
                let id = s.with(|d| d.by_hand(&Typed { no: field(&v, "number"), to, mail: field(&v["buyer"], "email"), service: field(&v, "service"), note: field(&v, "note"), shipping: web::cents(&v["shipping"]), lines, ..Default::default() }))?;
                station::arrived(app);
                station::show(app);
                let _ = app.emit("orders", ());
                told(&s.with(|d| d.order(id))?, true)
            }
            ("POST", "count") => {
                let v = given()?;
                let (no, n) = (field(&v, "part_number"), v["count"].as_i64().filter(|n| (0..=1_000_000).contains(n)).context("The count is a number from 0 on.")?);
                let l = s.with(|d| {
                    let l: Vec<_> = d.items_shown()?.into_iter().filter(|i| i.deleted.is_none() && !no.is_empty() && [&i.part_no, &i.sku].iter().any(|x| crate::db::squash(x) == crate::db::squash(&no))).collect();
                    ensure!(l.len() == 1, "{}", if l.is_empty() { "No part has this number." } else { "More than one part has this number." });
                    d.stock_counted(&[crate::shelf::Piece { item: l[0].id, count: n }])?;
                    d.get(l[0].id)?.context("This item is gone.")
                })?;
                let _ = app.emit("items", ());
                json!({ "part_number": l.part_no, "count": l.count })
            }
            _ => return Ok(None),
        }))
    })();
    match done {
        Ok(Some(v)) => (200, v),
        Ok(None) => (404, json!({ "error": "There is nothing at this address. Try orders, parts or count." })),
        Err(e) => (400, json!({ "error": format!("{e:#}") })),
    }
}

/// Whether this is the key that programs ask with.
pub fn may_ask(given: &str) -> bool {
    matches!(keys::get(ASK), Ok(v) if { let k = text(&v, "key"); !k.is_empty() && crate::phone::same(given, &k) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orders::{FromStore, Is, Label};

    #[test]
    fn everything_is_told_once() {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        let one = |n: &str| FromStore { ext: n.into(), no: n.into(), is: Is::Ready, total: 1005, mail: "ann@example.com".into(), lines: vec![Line { ext: "x".into(), sku: "A".into(), name: "Belt".into(), count: 1, price: 1005, ..Default::default() }], ..Default::default() };
        d.take_orders("ebay", &[one("1")]).unwrap();
        // What was there before it was turned on isn't told.
        d.hooked_all().unwrap();
        assert!(d.untold_programs(20).unwrap().is_empty());
        d.take_orders("ebay", &[one("2")]).unwrap();
        assert_eq!(d.untold_programs(20).unwrap(), [(2, "order.new")]);
        d.hooked(2, "order.new").unwrap();
        d.labelled(1, &Label { state: "bought".into(), tracking: "T1".into(), cost: 540, ..Default::default() }).unwrap();
        d.came_back(1, &[1], &[0], "fit").unwrap();
        assert_eq!(d.untold_programs(20).unwrap(), [(1, "order.shipped"), (1, "order.returned")]);
        let o = d.order(1).unwrap();
        let v = told(&o, false);
        assert_eq!((v["total"].as_str(), v["label"]["cost"].as_str(), v["label"]["tracking"].as_str(), v.get("buyer")), (Some("10.05"), Some("5.40"), Some("T1"), None));
        assert_eq!(told(&o, true)["buyer"]["email"], "ann@example.com");
        assert!(right_place("https://hooks.example.com/a") && !right_place("http://hooks.example.com/a") && !right_place("hooks.example.com"));
    }
}
