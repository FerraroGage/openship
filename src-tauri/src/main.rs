#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![cfg_attr(feature = "alone", allow(dead_code))]
// android/core compiles all of this once more, with the feature "alone", for a phone without a PC.

#[cfg(feature = "alone")]
pub mod alone;
#[cfg_attr(feature = "alone", path = "alone/afar.rs")]
mod afar;
mod blocked;
mod carriers;
mod cartons;
mod carts;
mod change;
mod crew;
mod customs;
mod aloud;
mod bench;
mod books;
mod boxes;
mod db;
mod extras;
mod ebay;
mod etsy;
mod files;
mod front;
mod imap;
mod inbox;
mod news;
mod helper;
mod icons;
mod labels;
mod logins;
mod mail;
mod moving;
mod online;
mod orders;
mod origins;
mod pack;
mod parcels;
mod doors;
mod hand;
mod phone;
mod photos;
mod pickup;
mod practice;
#[cfg_attr(feature = "alone", path = "alone/printer.rs")]
mod printer;
mod remote;
mod resends;
mod programs;
mod returns;
mod rooms;
mod rules;
mod shelf;
mod shipstation;
mod since;
mod sites;
mod slips;
#[cfg(not(feature = "alone"))]
mod slim;
#[cfg_attr(feature = "alone", path = "alone/scale.rs")]
mod scale;
mod serials;
#[cfg_attr(feature = "alone", path = "alone/screens.rs")]
mod screens;
mod ship;
#[cfg_attr(feature = "alone", path = "alone/sound.rs")]
mod sound;
mod station;
mod switch;
mod stock;
mod stores;
#[cfg_attr(feature = "alone", path = "alone/update.rs")]
mod update;
mod usps;
mod videos;
#[cfg_attr(feature = "alone", path = "alone/voice.rs")]
mod voice;
#[cfg_attr(feature = "alone", path = "alone/voices.rs")]
mod voices;
mod web;
mod words;

use anyhow::{bail, Context, Result};
use chrono::Local;
use db::{Db, Event, Imported, Item, Repeat};
use ebay::Ebay;
use labels::{Op, Size};
use orders::{Order, Parcel};
use pack::Quote;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

struct App {
    /// Err holds why the list could not be opened, for the window to show.
    db: Mutex<std::result::Result<Db, String>>,
    dir: PathBuf,
    sheet: Mutex<Option<PathBuf>>,
    ready: Mutex<Option<update::Ready>>,
    fetching: Mutex<()>,
    ebay: Ebay,
    passes: stores::Passes,
    /// One send or look at a time.
    selling: Mutex<()>,
    buying: Mutex<()>,
    voicing: Mutex<()>,
    telling: Mutex<()>,
    stocking: Mutex<()>,
    /// Why a store's counts couldn't be kept right.
    stock_woes: Mutex<HashMap<String, String>>,
    station: station::Station,
    photos: photos::Desk,
    /// Prices that were shown and can still be said yes to, each of them once.
    quotes: Mutex<HashMap<u64, Quote>>,
    /// What went wrong the last time, for each store.
    woes: Mutex<HashMap<String, String>>,
    stop: AtomicBool,
}

impl App {
    fn with<T>(&self, f: impl FnOnce(&mut Db) -> Result<T>) -> Result<T> {
        match &mut *self.db.lock().unwrap_or_else(|e| e.into_inner()) {
            Ok(d) => f(d),
            Err(e) => bail!("{e}"),
        }
    }
}

type Out<T> = std::result::Result<T, String>;
type St<'a> = State<'a, App>;

fn say<T>(r: Result<T>) -> Out<T> {
    r.map_err(|e| e.to_string())
}

/// A program outside this app. An AppImage points these at its own files, which breaks others.
fn outside(program: &str) -> Command {
    let mut c = Command::new(program);
    for (k, _) in std::env::vars_os() {
        let n = k.to_string_lossy();
        if ["LD_", "GTK_", "GDK_", "GIO_", "GST_", "GSETTINGS_", "GI_", "PYTHON", "PERL", "QT_"].iter().any(|p| n.starts_with(p)) {
            c.env_remove(&k);
        }
    }
    c
}

#[derive(Serialize)]
struct Start {
    items: Vec<Item>,
    orders: Vec<Order>,
    /// Up to where that is, for orders_since.
    orders_no: u64,
    settings: HashMap<String, String>,
    version: String,
    update: Option<String>,
}

#[tauri::command(async)]
fn start(app: AppHandle, s: St) -> Out<Start> {
    let update = s.ready.lock().unwrap().as_ref().map(|r| r.version.clone());
    let version = app.package_info().version.to_string();
    say(s.with(|d| {
        let o = d.orders_since(0)?;
        Ok(Start { items: d.items_shown()?, orders: o.some, orders_no: o.no, settings: d.settings()?, version, update })
    }))
}

#[tauri::command(async)]
fn items(s: St) -> Out<Vec<Item>> {
    say(s.with(|d| d.items_shown()))
}

#[tauri::command(async)]
fn add(s: St, item: Item) -> Out<Item> {
    let i = say(s.with(|d| d.add(item, "Added")))?;
    s.photos.nudge();
    Ok(i)
}

#[tauri::command(async)]
fn save(app: AppHandle, s: St, item: Item) -> Out<Item> {
    let was = s.with(|d| Ok(d.get(item.id)?.map(|i| i.care))).ok().flatten();
    let i = say(s.with(|d| d.save(item)))?;
    s.photos.nudge();
    if was.is_some_and(|w| w != i.care) {
        station::noted(&app);
    }
    Ok(i)
}

#[tauri::command(async)]
fn raise(s: St, id: i64, by: i64) -> Out<()> {
    say(s.with(|d| d.raise(id, by.max(0))))
}

#[tauri::command(async)]
fn trash(s: St, id: i64, away: bool) -> Out<()> {
    say(s.with(|d| d.trash(id, away)))
}

#[tauri::command(async)]
fn rename_place(s: St, from: String, to: String) -> Out<()> {
    say(s.with(|d| d.rename_place(&from, &to)))
}

#[tauri::command(async)]
fn undo(s: St) -> Out<()> {
    say(s.with(|d| d.undo()))
}

#[tauri::command(async)]
fn history(s: St, id: i64) -> Out<Vec<Event>> {
    say(s.with(|d| d.history(id)))
}

#[tauri::command(async)]
fn set(app: AppHandle, s: St, key: String, value: String) -> Out<()> {
    say(s.with(|d| d.set(&key, &value)))?;
    match key.as_str() {
        "photos" => s.photos.nudge(),
        // The last voice on this computer steps in when an online one can't speak.
        "voice" if voices::local(&value) => say(s.with(|d| d.set("voiceSpare", &voices::known(&value))))?,
        "words" | "sizeUnit" | "sayParts" | "autoNext" => {
            station::tune(&s);
            if key == "sizeUnit" {
                _ = app.emit("units", serde_json::json!({ "sizeUnit": value }));
            }
        }
        "boxes" | "boxLong" | "boxWide" | "boxHigh" => {
            station::learn(&s);
            station::arrived(&app);
            station::show(&app);
            _ = app.emit("orders", ());
        }
        "wordsOff" => {
            station::learn(&s);
            _ = app.emit("units", serde_json::json!({ "wordsOff": value }));
        }
        "from" | "froms" | "email" => origins::forget_prices(&app, &s, None),
        "screens" => screens::changed(&app),
        "weightUnit" => _ = app.emit("units", serde_json::json!({ "weightUnit": value })),
        _ => {}
    }
    if sound::KEYS.contains(&key.as_str()) {
        station::sounds(&app);
    } else if matches!(key.as_str(), "voice" | "speed" | "fishModel") {
        station::retone(&app);
    }
    Ok(())
}

#[tauri::command(async)]
fn pick_sheet(app: AppHandle, s: St) -> Out<Option<files::Sheet>> {
    let Some(f) = picker(&app).add_filter("Spreadsheet (CSV)", &["csv", "tsv", "txt"]).blocking_pick_file() else {
        return Ok(None);
    };
    let path = f.into_path().map_err(|e| e.to_string())?;
    let sheet = say(files::look(&path))?;
    *s.sheet.lock().unwrap() = Some(path);
    Ok(Some(sheet))
}

#[derive(Serialize)]
struct Import {
    #[serde(flatten)]
    done: Imported,
    bad: Vec<String>,
    /// How many products came with the weight and the size of their box.
    boxes: usize,
}

#[tauri::command(async)]
fn import(s: St, cols: Vec<Option<usize>>, repeat: Repeat) -> Out<Import> {
    say((|| {
        let path = s.sheet.lock().unwrap().clone().context("Pick a file first.")?;
        let (rows, bad, all) = files::rows(&path, &cols)?;
        let done = s.with(|d| d.import(rows, repeat))?;
        let boxes = s.with(|d| d.import_boxes(&all))?;
        s.photos.nudge();
        Ok(Import { done, bad, boxes })
    })())
}

/// A file window that stays on top of this one.
fn picker(app: &AppHandle) -> tauri_plugin_dialog::FileDialogBuilder<tauri::Wry> {
    let d = app.dialog().file();
    match app.get_webview_window("main") {
        Some(w) => d.set_parent(&w),
        None => d,
    }
}

fn ask_where(app: &AppHandle, name: &str, kind: &str, ext: &str) -> Option<PathBuf> {
    let p = picker(app).set_file_name(name).add_filter(kind, &[ext]).blocking_save_file()?.into_path().ok()?;
    // Linux's save window leaves the ending off when it was typed over.
    Some(if p.extension().is_some() { p } else { p.with_extension(ext) })
}

fn dated(what: &str, ext: &str) -> String {
    format!("{what} {}.{ext}", Local::now().format("%Y-%m-%d"))
}

#[tauri::command(async)]
fn export(app: AppHandle, s: St) -> Out<Option<usize>> {
    let mut list = say(s.with(|d| d.items_shown()))?;
    list.retain(|i| i.deleted.is_none());
    list.reverse();
    let Some(p) = ask_where(&app, &dated("Inventory", "csv"), "Spreadsheet (CSV)", "csv") else { return Ok(None) };
    say(files::export(&p, &list)).map(|()| Some(list.len()))
}

/// A table that a screen worked out, as a spreadsheet file.
#[tauri::command(async)]
fn export_rows(app: AppHandle, name: String, rows: Vec<Vec<String>>) -> Out<bool> {
    let name: String = name.chars().filter(|c| c.is_alphanumeric() || *c == ' ').take(40).collect();
    let Some(p) = ask_where(&app, &dated(name.trim(), "csv"), "Spreadsheet (CSV)", "csv") else { return Ok(false) };
    say(files::table(&p, &rows)).map(|()| true)
}

#[tauri::command(async)]
fn ebay(app: AppHandle, s: St) -> Out<Option<usize>> {
    let mut list = say(s.with(|d| d.items()))?;
    list.retain(|i| i.deleted.is_none() && i.on_ebay && !i.sample);
    let Some(p) = ask_where(&app, &dated("eBay drafts", "csv"), "eBay file (CSV)", "csv") else { return Ok(None) };
    say(files::ebay(&p, &list)).map(|()| Some(list.len()))
}

/// Checks the keys as far as it can, and opens eBay's sign-in in the browser.
#[tauri::command(async)]
fn ebay_begin(app: AppHandle, s: St, id: String, secret: String, ru: String) -> Out<()> {
    if secret.trim().is_empty() {
        return Err("Fill in all three.".into());
    }
    let door = logins::Door::open();
    browse(&say(s.ebay.begin(&id, &secret, &ru, &door.state))?)?;
    door.follow(app, "ebay", ebay_in);
    Ok(())
}

/// What eBay sent the browser back with. New photos can be looked for once it is linked.
fn ebay_in(s: &App, address: &str) -> Result<()> {
    s.ebay.finish(address)?;
    s.photos.nudge();
    Ok(())
}

#[tauri::command(async)]
fn ebay_finish(s: St, address: String) -> Out<()> {
    say(ebay_in(&s, &address))?;
    logins::stop();
    Ok(())
}

#[tauri::command(async)]
fn etsy_begin(app: AppHandle, id: String, secret: String, older: bool) -> Out<()> {
    let door = logins::Door::open();
    browse(&say(etsy::begin(&id, &secret, &door.state, if older { etsy::OLDER } else { logins::PAGE }))?)?;
    door.follow(app, "etsy", |_, a| etsy::finish(a));
    Ok(())
}

#[tauri::command(async)]
fn etsy_finish(address: String) -> Out<()> {
    say(etsy::finish(&address))?;
    logins::stop();
    Ok(())
}

/// The product photo, ready for the screen.
#[tauri::command(async)]
fn photo(s: St, id: i64) -> Out<Option<String>> {
    say(photos::show(&s, id))
}

#[tauri::command(async)]
fn line_photo(s: St, id: i64, n: usize) -> Out<Option<String>> {
    say(photos::of_line(&s, id, n))
}

#[tauri::command(async)]
fn photo_find(app: AppHandle, id: i64) -> Out<bool> {
    say(photos::find(&app, id))
}

/// Several pictures to pick from, with where each is from.
#[tauri::command(async)]
fn photos_more(s: St, id: i64) -> Out<Vec<photos::Choice>> {
    say(photos::more(&s, id))
}

#[tauri::command(async)]
fn photo_take(app: AppHandle, id: i64, n: usize) -> Out<()> {
    say(photos::pick(&app, id, n))
}

#[tauri::command(async)]
fn photo_pick(app: AppHandle, id: i64) -> Out<bool> {
    let Some(f) = picker(&app).add_filter("Pictures", &["jpg", "jpeg", "png", "webp"]).blocking_pick_file() else { return Ok(false) };
    let path = f.into_path().map_err(|e| e.to_string())?;
    say(photos::put(&app, id, &path)).map(|()| true)
}

#[tauri::command(async)]
fn photo_drop(app: AppHandle, id: i64) -> Out<()> {
    say(photos::remove(&app, id))
}

/// A store's own icon, or nothing when its website doesn't give one.
#[tauri::command(async)]
fn icon(s: St, store: String) -> Option<String> {
    icons::icon(&s.dir, &store)
}

/// How many became drafts, or none yet when eBay is still working on it.
#[tauri::command(async)]
fn ebay_send(s: St) -> Out<Option<i64>> {
    let _one = s.selling.lock().unwrap_or_else(|e| e.into_inner());
    let mut list = say(s.with(|d| d.items()))?;
    list.retain(|i| i.deleted.is_none() && i.on_ebay && !i.sample);
    if list.is_empty() {
        return Err("There is nothing to send. Sample parts stay here.".into());
    }
    let done = say(files::drafts(&list).and_then(|f| s.ebay.send(f, Duration::from_secs(45))))?;
    let ids: Vec<i64> = list.iter().map(|i| i.id).collect();
    say(s.with(|d| d.sent(&ids, "Sent to eBay as a draft")))?;
    Ok(done)
}

fn say_store(s: &App, store: &str, what: Result<usize>) -> Result<usize> {
    let mut woes = s.woes.lock().unwrap();
    match &what {
        Ok(_) => woes.remove(store),
        Err(e) => woes.insert(store.into(), e.to_string()),
    };
    what
}

/// Asks one store for its orders. Gives back how many new ones have to ship.
fn look_at(s: &App, store: &str) -> Result<usize> {
    let _one = s.selling.lock().unwrap_or_else(|e| e.into_inner());
    let key = format!("since_{store}");
    let since = s.with(|d| d.settings())?.remove(&key);
    let now = stores::ago(0);
    // The first time it looks back a month. After that it goes back a day further than it needs to.
    let from = since.unwrap_or_else(|| stores::ago(30));
    let got = (|| {
        let all = if store == "ebay" { s.ebay.orders(&from)? } else { s.passes.orders(store, &from)? };
        let new = s.with(|d| d.take_orders(store, &all))?;
        let next = (chrono::DateTime::parse_from_rfc3339(&now)? - chrono::Duration::days(1)).format("%Y-%m-%dT%H:%M:%SZ").to_string();
        s.with(|d| d.set(&key, &next))?;
        s.photos.nudge();
        Ok(new)
    })();
    say_store(s, store, got)
}

fn linked(s: &App, store: &str) -> bool {
    if store == "ebay" { s.ebay.linked() } else { web::keys::get(store).is_ok_and(|k| k.is_some()) }
}

#[derive(Serialize)]
struct Store {
    id: &'static str,
    name: &'static str,
    linked: bool,
    /// There is a log-in that needs no keys.
    login: bool,
    woe: String,
}

#[tauri::command(async)]
fn stores_now(s: St) -> Vec<Store> {
    stores::ALL.iter().map(|(id, name)| Store { id, name, linked: linked(&s, id), login: logins::can(id), woe: s.woes.lock().unwrap().get(*id).cloned().unwrap_or_default() }).collect()
}

#[tauri::command(async)]
fn store_link(s: St, store: String, typed: HashMap<String, String>) -> Out<()> {
    say(s.passes.link(&store, &typed))
}

#[tauri::command(async)]
fn store_unlink(s: St, store: String) -> Out<()> {
    s.passes.forget(&store);
    s.woes.lock().unwrap().remove(&store);
    say(s.with(|d| Ok(d.conn.execute("DELETE FROM settings WHERE k=? OR k=?", [format!("since_{store}"), format!("stock_{store}")]).and_then(|_| d.conn.execute("DELETE FROM listings WHERE store=?", [&store])).map(|_| ())?)))?;
    say(if store == "ebay" { s.ebay.unlink() } else { web::keys::clear(&store) })
}

/// Looks at every linked store, side by side with the rest of the app.
#[tauri::command(async)]
fn sync(app: AppHandle, s: St) -> Out<usize> {
    let mut new = 0;
    let mut bad = None;
    for (id, _) in stores::ALL.iter().filter(|x| linked(&s, x.0)) {
        match look_at(&s, id) {
            Ok(n) => new += n,
            Err(e) => bad = Some(e.to_string()),
        }
    }
    station::arrived(&app);
    tell_stores(&app);
    bad.map_or(Ok(new), Err)
}

/// Gives the stores the tracking numbers that they don't have yet. What fails is tried again later.
pub fn tell_stores(app: &AppHandle) {
    let s = app.state::<App>();
    let _one = s.telling.lock().unwrap_or_else(|e| e.into_inner());
    if s.with(|d| d.settings()).is_ok_and(|v| v.get("tell").is_some_and(|t| t == "0")) {
        return;
    }
    for o in s.with(|d| d.untold()).unwrap_or_default() {
        if o.label.tracking.is_empty() || !linked(&s, &o.store) {
            continue;
        }
        let r = if o.store == "ebay" { s.ebay.tell(&o) } else { s.passes.tell(&o, mail::ours(&s, &o)) };
        match r {
            Ok(()) => _ = s.with(|d| d.told(o.id)),
            Err(e) => _ = s.woes.lock().unwrap().insert(o.store.clone(), format!("Order {}: {e}", o.no)),
        }
    }
    let _ = app.emit("orders", ());
}

#[tauri::command(async)]
fn orders_now(s: St) -> Out<Vec<Order>> {
    say(s.with(|d| d.orders_shown()))
}

#[tauri::command(async)]
fn hold(app: AppHandle, s: St, ids: Vec<i64>, hold: bool) -> Out<()> {
    say(s.with(|d| d.hold(&ids, hold)))?;
    station::arrived(&app);
    Ok(())
}

/// Until a day, or until somebody takes them off when there is none.
#[tauri::command(async)]
fn hold_until(app: AppHandle, s: St, ids: Vec<i64>, day: String) -> Out<()> {
    say(s.with(|d| d.hold_until(&ids, &day)))?;
    wake(&app, &s);
    let _ = app.emit("orders", ());
    Ok(())
}

/// What waited for today is ready now.
fn wake(app: &AppHandle, s: &App) {
    if s.with(|d| d.wake_held()).is_ok_and(|n| n > 0) {
        station::arrived(app);
        let _ = app.emit("orders", ());
    }
}

/// Who packs these. Nothing for nobody in particular.
#[tauri::command(async)]
fn order_whose(app: AppHandle, s: St, ids: Vec<i64>, who: String) -> Out<()> {
    say(s.with(|d| d.give_to(&ids, &who)))?;
    let _ = app.emit("orders", ());
    Ok(())
}

#[tauri::command(async)]
fn order_why(s: St, id: i64, why: String) -> Out<()> {
    say(s.with(|d| d.why(id, &why)))
}

#[tauri::command(async)]
fn order_note(app: AppHandle, s: St, id: i64, note: String) -> Out<()> {
    say(s.with(|d| d.note(id, &note)))?;
    station::noted(&app);
    Ok(())
}

/// A note for one line of an order.
#[tauri::command(async)]
fn line_note(app: AppHandle, s: St, id: i64, n: usize, name: String, note: String) -> Out<()> {
    say(s.with(|d| d.line_note(id, n, &name, &note)))?;
    station::noted(&app);
    let _ = app.emit("orders", ());
    Ok(())
}

#[tauri::command(async)]
fn parcel(app: AppHandle, s: St, key: String, parcel: Parcel) -> Out<()> {
    say(s.with(|d| d.parcel_typed(&key, &parcel)))?;
    if let Some(r) = &mut *s.station.run.lock().unwrap() {
        r.weighed(&key, &parcel);
    }
    station::show(&app);
    Ok(())
}

/// Which box these things go in, also before anybody knows what they weigh. Without a size the app picks it again.
#[tauri::command(async)]
fn carton(app: AppHandle, s: St, key: String, long: f64, wide: f64, high: f64) -> Out<cartons::Carton> {
    let c = say(s.with(|d| if (long, wide, high) == (0.0, 0.0, 0.0) { d.carton_free(&key) } else { d.carton(&key, long, wide, high) }))?;
    if let Some(r) = &mut *s.station.run.lock().unwrap() {
        r.boxed(&key, &c);
    }
    station::show(&app);
    Ok(c)
}

/// Sent some other way, so there is no label to buy and no tracking number to pass on.
#[tauri::command(async)]
fn mark_shipped(app: AppHandle, s: St, ids: Vec<i64>) -> Out<()> {
    say(s.with(|d| d.ship(&ids)))?;
    station::arrived(&app);
    Ok(())
}

#[tauri::command(async)]
fn mockup(app: AppHandle, s: St, on: bool) -> Out<()> {
    practice::stop(&app);
    // The list on the table belongs to the other shop.
    station::end(&app);
    say(s.with(|d| {
        d.set("mockup", if on { "1" } else { "0" })?;
        d.samples(on)
    }))?;
    s.photos.nudge();
    let _ = app.emit("items", ());
    let _ = app.emit("mockup", on);
    Ok(())
}

#[tauri::command(async)]
fn import_orders(app: AppHandle, s: St) -> Out<Option<usize>> {
    let Some(f) = picker(&app).add_filter("Orders from a store", &["csv", "tsv", "txt"]).blocking_pick_file() else { return Ok(None) };
    let path = f.into_path().map_err(|e| e.to_string())?;
    if s.with(|d| Ok(d.mockup())).unwrap_or_default() {
        return Err(db::MOCKUP.into());
    }
    let all = say(files::orders(&path))?;
    let new = say(s.with(|d| d.take_orders("file", &all)))?;
    station::arrived(&app);
    Ok(Some(new))
}

/// What labels for these orders would cost. Saying yes to it is a call of its own, with its number.
#[tauri::command(async)]
fn price(app: AppHandle, s: St, ids: Vec<i64>, fast: bool) -> Out<Quote> {
    let q = say(station::price(&app, &ids, fast, None))?;
    s.quotes.lock().unwrap().insert(q.id, q.clone());
    Ok(q)
}

#[derive(Serialize)]
struct Bill {
    bought: usize,
    why: String,
}

#[tauri::command(async)]
fn buy(app: AppHandle, s: St, quote: u64) -> Out<Bill> {
    let q = s.quotes.lock().unwrap().remove(&quote).ok_or("That price is too old. Ask for it again.")?;
    let (left, why) = station::buy(&app, &q);
    Ok(Bill { bought: q.rates.len() - left.len(), why })
}

/// Prints 4 x 6 in pages. Without a printer they are kept as a PDF, so that nothing that was paid for gets lost.
pub fn print_ship(app: &AppHandle, pages: &[Vec<Op>], what: &str) -> Result<()> {
    print_on(app, pages, labels::SHIP, "shipPrinter", what)
}

/// Prints pages of one size on the printer that a setting names. Without one, on the usual printer.
pub fn print_on(app: &AppHandle, pages: &[Vec<Op>], paper: (f64, f64), which: &str, what: &str) -> Result<()> {
    let s = app.state::<App>();
    let all = printer::list();
    let want = s.with(|d| d.settings())?.remove(which).unwrap_or_default();
    if want == "pdf" || all.is_empty() {
        let dir = app.path().download_dir().unwrap_or_else(|_| s.dir.clone());
        let file = dir.join(format!("{what} {}.pdf", Local::now().format("%Y-%m-%d %H%M%S")));
        std::fs::write(&file, labels::pdf_of(paper, pages)?)?;
        let _ = app.emit("saved", file.to_string_lossy());
        return Ok(());
    }
    let printer = if want.is_empty() { all[0].clone() } else { want };
    if !all.contains(&printer) {
        bail!("The printer {printer} isn't there any more. Pick one under Settings.");
    }
    #[cfg(windows)]
    return printer::print(pages, paper, &printer);
    #[cfg(not(windows))]
    {
        let file = s.dir.join("print.pdf");
        std::fs::write(&file, labels::pdf_of(paper, pages)?)?;
        printer::print(&file, paper, &printer)
    }
}

#[tauri::command(async)]
fn reprint(app: AppHandle, ids: Vec<i64>) -> Out<()> {
    say(station::reprint(&app, &ids, false))
}

#[tauri::command(async)]
fn slips(app: AppHandle, s: St, ids: Vec<i64>) -> Out<()> {
    let all = say(s.with(|d| d.orders(Some(&ids))))?;
    if s.with(|d| Ok(d.mockup())).unwrap_or_default() {
        let _ = app.emit("pretend-print", ids);
        return Ok(());
    }
    say(slips::print(&app, &all))
}

/// The parts to fetch for these orders, on paper of the label's size.
#[tauri::command(async)]
fn pick_print(app: AppHandle, s: St, ids: Vec<i64>) -> Out<()> {
    let all = say(s.with(|d| d.orders(Some(&ids))))?;
    if s.with(|d| Ok(d.mockup())).unwrap_or_default() {
        let _ = app.emit("pretend-print", ids);
        return Ok(());
    }
    say(print_ship(&app, &labels::picks(&all), "Pick list"))
}

#[derive(Serialize)]
struct Postage {
    kind: ship::Kind,
}

#[tauri::command(async)]
fn postage() -> Postage {
    Postage { kind: ship::kind() }
}

#[tauri::command(async)]
fn postage_link(key: String) -> Out<ship::Kind> {
    say(ship::link(&key))
}

#[tauri::command(async)]
fn postage_unlink() -> Out<()> {
    say(web::keys::clear("shippo"))
}

#[tauri::command(async)]
fn pack_view(s: St) -> serde_json::Value {
    station::view(&s)
}

#[tauri::command(async)]
fn pack_start(app: AppHandle, ids: Option<Vec<i64>>) -> Out<()> {
    say(station::start(&app, ids))
}

#[tauri::command(async)]
fn pack_end(app: AppHandle) {
    station::end(&app);
}

#[tauri::command(async)]
fn pack_do(app: AppHandle, what: words::Cmd) {
    station::command(&app, what);
}

#[tauri::command(async)]
fn pack_jump(app: AppHandle, to: usize) {
    station::jump(&app, to);
}

/// The same as saying it, for when there is no microphone.
#[tauri::command(async)]
fn pack_scan(app: AppHandle, what: pack::Scan, item: i64) {
    station::scanned(&app, what, item);
}

#[tauri::command(async)]
fn pack_type(app: AppHandle, text: String) {
    station::heard(&app, &text, &[], 9.0, "");
}

#[derive(Serialize)]
struct Voices {
    ready: bool,
    megabytes: u64,
    /// The one that is picked, as "engine:id".
    voice: String,
    groups: Vec<VoiceGroup>,
    mics: Vec<sound::Dev>,
    speakers: Vec<sound::Dev>,
}

/// Voices that came from the same place. `megabytes` is what there is still to get for them.
#[derive(Serialize)]
struct VoiceGroup {
    id: &'static str,
    linked: bool,
    /// The last four characters of the key, where there is one.
    ending: String,
    megabytes: u64,
    voices: Vec<voices::One>,
}

/// Online voices that were picked, kept with the other settings.
fn kept_voices(s: &App) -> Vec<voices::One> {
    s.with(|d| d.settings()).ok().and_then(|v| serde_json::from_str(v.get("voicesKept")?).ok()).unwrap_or_default()
}

#[tauri::command(async)]
fn voices(s: St) -> Voices {
    let p = voices::Places::of(&s.dir);
    let all = sound::now(Duration::from_secs(2));
    let (extra, size) = voice::extra(&p.files);
    let some = |e: &str, all: &[(&str, i32)]| all.iter().map(|(n, i)| voices::One { id: format!("{e}:{i}"), name: n.to_string(), about: String::new(), who: if voices::WOMEN.contains(n) { "woman" } else { "man" }.into() }).collect::<Vec<_>>();
    let mut groups = vec![
        VoiceGroup { id: "supertonic", linked: true, ending: String::new(), megabytes: 0, voices: some("supertonic", &voices::FIRST) },
        VoiceGroup { id: "kokoro", linked: extra, ending: String::new(), megabytes: if extra { 0 } else { size }, voices: if extra { some("kokoro", &voices::MORE) } else { vec![] } },
        VoiceGroup { id: "file", linked: true, ending: String::new(), megabytes: 0, voices: voices::filed(&p) },
    ];
    let kept = kept_voices(&s);
    groups.extend(online::ALL.iter().map(|o| { let key = o.ending(); VoiceGroup { id: o.id, linked: key.is_some(), ending: key.unwrap_or_default(), megabytes: 0, voices: kept.iter().filter(|v| v.id.split(':').next() == Some(o.id)).cloned().collect() } }));
    Voices { ready: voice::ready(&p.files), megabytes: voice::megabytes(&p.files), voice: station::tone(&s).voice, groups, mics: all.0.clone(), speakers: all.1.clone() }
}

/// Gets the extra voices.
#[tauri::command(async)]
fn voice_more(app: AppHandle, s: St) -> Out<()> {
    let _one = s.fetching.lock().unwrap_or_else(|e| e.into_inner());
    s.stop.store(false, SeqCst);
    say(voice::fetch_extra(&voice::home(&s.dir), &s.stop, |got, all| {
        let _ = app.emit("fetched", (got, all));
    }))
}

/// Adds a voice from a folder, or from an archive or .onnx file.
#[tauri::command(async)]
fn voice_file(app: AppHandle, s: St, folder: bool) -> Out<Option<voices::One>> {
    let d = picker(&app);
    let f = if folder { d.blocking_pick_folder() } else { d.add_filter("Voices", &["onnx", "bz2", "gz", "tar"]).blocking_pick_file() };
    let Some(f) = f else { return Ok(None) };
    let path = f.into_path().map_err(|e| e.to_string())?;
    say(voices::add(&voices::Places::of(&s.dir), &path, voices::try_apart)).map(Some)
}

/// Takes a voice off the list. A file goes from the app's own folder, and an online one stays where it is.
#[tauri::command(async)]
fn voice_drop(s: St, id: String) -> Out<()> {
    let slug = |i: &str| i.split('/').next().unwrap_or("").to_string();
    if id.starts_with("file:") {
        say(voices::drop_file(&voices::Places::of(&s.dir), &id))?;
    } else {
        let left: Vec<_> = kept_voices(&s).into_iter().filter(|v| v.id != id).collect();
        say(s.with(|d| d.set("voicesKept", &serde_json::to_string(&left)?)))?;
    }
    for k in ["voice", "voiceSpare"] {
        say(s.with(|d| if d.settings()?.get(k).is_some_and(|v| slug(v) == slug(&id)) { d.set(k, "supertonic:1") } else { Ok(()) }))?;
    }
    Ok(())
}

/// Keeps a key once it works. One that was there before stays until then.
#[tauri::command(async)]
fn voice_link(app: AppHandle, service: String, key: String) -> Out<()> {
    say(online::link(&service, &key))?;
    station::forgive(&app);
    Ok(())
}

/// Takes the key out. The voice that comes from this computer reads from then on. With `all`, everything else about that
/// service goes too: its voices, its model, and the sentences that were kept.
#[tauri::command(async)]
fn voice_unlink(app: AppHandle, s: St, service: String, all: Option<bool>) -> Out<()> {
    say(online::unlink(&service))?;
    let own = format!("{service}:");
    if all == Some(true) {
        let left: Vec<_> = kept_voices(&s).into_iter().filter(|v| !v.id.starts_with(&own)).collect();
        say(s.with(|d| {
            d.set("voicesKept", &serde_json::to_string(&left)?)?;
            let mut who: HashMap<String, String> = d.settings()?.get("voiceWho").and_then(|w| serde_json::from_str(w).ok()).unwrap_or_default();
            who.retain(|k, _| !k.starts_with(&own));
            d.set("voiceWho", &serde_json::to_string(&who)?)?;
            if service == "fish" { d.set("fishModel", "") } else { Ok(()) }
        }))?;
        station::forget_said(&app, &service);
    }
    say(s.with(|d| if d.settings()?.get("voice").is_some_and(|v| v.starts_with(&own)) { let spare = d.settings()?.remove("voiceSpare").unwrap_or_default(); d.set("voice", &voices::known(&spare)) } else { Ok(()) }))?;
    station::forgive(&app);
    Ok(())
}

/// Tests Fish Audio step by step.
#[tauri::command(async)]
fn voice_check(app: AppHandle, voice: String) -> Vec<online::Step> {
    station::check_fish(&app, &voice)
}

#[tauri::command(async)]
fn voice_search(service: String, name: String, tag: String, page: u32) -> Out<Vec<online::Found>> {
    say(online::search(&service, &name, &tag, page))
}

/// Keeps an online voice: one from the search, or one whose ID or link was pasted.
#[tauri::command(async)]
fn voice_keep(s: St, service: String, voice: String, name: String, who: Option<String>) -> Out<voices::One> {
    let id = if online::sound_id(&voice) { Some(voice.clone()) } else { None }.filter(|_| !name.is_empty()).or_else(|| online::id_in(&service, &voice)).ok_or("There is no voice in that. Copy the voice's link or its ID.")?;
    let (name, who) = if name.is_empty() { say(online::name_of(&service, &id))? } else { (name, who.unwrap_or_default()) };
    let one = voices::One { id: format!("{service}:{id}"), name, about: String::new(), who };
    let mut all = kept_voices(&s);
    all.retain(|v| v.id != one.id);
    all.push(one.clone());
    say(s.with(|d| d.set("voicesKept", &serde_json::to_string(&all)?)))?;
    Ok(one)
}

#[tauri::command(async)]
fn voice_fetch(app: AppHandle, s: St) -> Out<()> {
    let _one = s.fetching.lock().unwrap_or_else(|e| e.into_inner());
    s.stop.store(false, SeqCst);
    say(voice::fetch(&voice::home(&s.dir), &s.stop, |got, all| {
        let _ = app.emit("fetched", (got, all));
    }))
}

#[tauri::command(async)]
fn voice_stop(s: St) {
    s.stop.store(true, SeqCst);
}

#[tauri::command(async)]
fn voice_on(app: AppHandle, listen: bool) -> Out<()> {
    say(station::voice_on(&app, listen))
}

#[tauri::command(async)]
fn voice_off(app: AppHandle) {
    station::silence(&app);
}

#[tauri::command(async)]
fn voice_try(app: AppHandle, voice: String) -> Out<Option<u64>> {
    say(station::try_voice(&app, &voice))
}

#[tauri::command(async)]
fn helper_now() -> Option<helper::State> {
    let mut h = helper::state()?;
    h.models = helper::models().unwrap_or_default();
    Some(h)
}

#[tauri::command(async)]
fn helper_link(kind: String, key: String, base: String) -> Out<helper::State> {
    say(helper::link(&kind, &key, &base))
}

#[tauri::command(async)]
fn helper_pick(model: String) -> Out<()> {
    say(helper::pick(&model))
}

#[tauri::command(async)]
fn helper_unlink() -> Out<()> {
    say(web::keys::clear("ai"))
}

#[derive(Serialize)]
struct Phone {
    url: String,
    code: String,
}

#[tauri::command(async)]
fn phone_on(app: AppHandle) -> Out<Phone> {
    let url = say(remote::on(&app))?;
    // What stands after the # stays between the screen and the camera. A phone with a shop of its own needs it to move here.
    Ok(Phone { code: phone::code(&format!("{url}app/{}", say(moving::secret())?)), url })
}

#[tauri::command(async)]
fn phone_now(app: AppHandle) -> serde_json::Value {
    remote::now(&app)
}

/// Yes or no to a phone that asks to be let in.
#[tauri::command(async)]
fn phone_let(app: AppHandle, id: String, yes: bool) -> Out<()> {
    if remote::let_in(&app, &id, yes) { Ok(()) } else { Err("That device doesn’t ask any more. Ask again on it.".into()) }
}

/// A phone lends its microphone. Only the link calls this.
#[tauri::command(async)]
fn phone_voice(app: AppHandle, who: String, name: String, on: bool) -> Out<()> {
    station::phone_voice(&app, who, name, on)
}

/// Lets devices on the same network through the Windows firewall. Windows asks first.
#[tauri::command(async)]
fn phone_allow() -> Out<()> {
    say(phone::allow())
}

#[tauri::command(async)]
fn phone_off(app: AppHandle) {
    remote::off(&app);
}

#[derive(Deserialize)]
struct Labels {
    ids: Vec<i64>,
    each: usize,
    size: Size,
    start: usize,
}

impl Labels {
    fn items(&self, s: &App) -> Result<Vec<(Item, usize)>> {
        let each = self.each.clamp(1, 500);
        if each * self.ids.len() > 3000 {
            bail!("That is more than 3,000 labels. Print fewer at a time.");
        }
        s.with(|d| self.ids.iter().map(|id| Ok((d.get(*id)?.context("This item is gone.")?, each))).collect())
    }
}

#[tauri::command(async)]
fn preview(s: St, labels: Labels) -> Out<String> {
    say((|| {
        let v = labels.items(&s)?;
        labels::preview(&v.first().context("There is nothing to print.")?.0, labels.size)
    })())
}

#[tauri::command(async)]
fn save_labels(app: AppHandle, s: St, labels: Labels) -> Out<bool> {
    let pdf = say(labels.items(&s).and_then(|v| labels::pdf(&v, labels.size, labels.start)))?;
    let Some(p) = ask_where(&app, &dated("Labels", "pdf"), "PDF", "pdf") else { return Ok(false) };
    std::fs::write(&p, pdf).map_err(|e| format!("Couldn't save there: {e}"))?;
    Ok(true)
}

#[tauri::command(async)]
fn printers() -> Vec<String> {
    printer::list()
}

#[tauri::command(async)]
fn print(s: St, labels: Labels, printer: String) -> Out<()> {
    say((|| {
        if !printer::list().contains(&printer) {
            bail!("That printer isn't there any more. Pick one in Settings.");
        }
        let v = labels.items(&s)?;
        #[cfg(windows)]
        return printer::print(&labels::drawn(&v, labels.size, labels.start)?, labels::paper(labels.size), &printer);
        #[cfg(not(windows))]
        {
            let file = s.dir.join("labels.pdf");
            std::fs::write(&file, labels::pdf(&v, labels.size, labels.start)?)?;
            printer::print(&file, labels::paper(labels.size), &printer)
        }
    })())
}

#[tauri::command(async)]
fn backups(s: St) -> Out<Vec<String>> {
    say(s.with(|d| d.backups()))
}

#[tauri::command(async)]
fn restore(s: St, name: String) -> Out<()> {
    say(s.with(|d| d.restore(&name)))?;
    station::learn(&s);
    Ok(())
}

/// Only these pages, so nothing else can ask for a page to be opened.
#[tauri::command(async)]
fn open_page(page: String) -> Out<()> {
    let url: String = match page.as_str() {
        "upload" => "https://www.ebay.com/sh/reports/uploads".into(),
        "categories" => "https://pages.ebay.com/sellerinformation/news/categorychanges.html".into(),
        "drafts" => "https://www.ebay.com/sh/lst/drafts".into(),
        "keys" => "https://developer.ebay.com/my/keys".into(),
        "shopify" => "https://dev.shopify.com/dashboard".into(),
        "walmart" => "https://developer.walmart.com/generateKey".into(),
        "etsy" => "https://www.etsy.com/developers/your-apps".into(),
        "amazon" => "https://sellercentral.amazon.com/sellingpartner/developerconsole".into(),
        "usps" => "https://developers.usps.com/getting-started".into(),
        "shipping" => format!("https://github.com/{}/blob/main/docs/shipping.md", update::REPO),
        "shippo" => "https://apps.goshippo.com/settings/api".into(),
        "shipstation" => "https://help.shipstation.com/hc/articles/360025856212".into(),
        "programs" => format!("https://github.com/{}/blob/main/docs/help.md#other-programs", update::REPO),
        "apppass" => "https://myaccount.google.com/apppasswords".into(),
        "wix" => "https://manage.wix.com/account/api-keys".into(),
        "wixsites" => "https://manage.wix.com/account/sites".into(),
        "godaddy" => "https://developer.godaddy.com/en/personal-access-token".into(),
        "godaddystore" => "https://developer.godaddy.com/docs/api-users/commerce#your-stores".into(),
        "website" => format!("https://github.com/{}/blob/main/docs/website.md", update::REPO),
        "grok" => "https://console.x.ai".into(),
        "openai" => "https://platform.openai.com/api-keys".into(),
        "gemini" => "https://aistudio.google.com/apikey".into(),
        "youtubeapi" => "https://console.cloud.google.com/apis/library/youtube.googleapis.com".into(),
        "googlekeys" => "https://console.cloud.google.com/apis/credentials".into(),
        "youtubeterms" => "https://www.youtube.com/t/terms".into(),
        "googleprivacy" => "https://policies.google.com/privacy".into(),
        "fish" => "https://fish.audio/app/api-keys".into(),
        "fishvoices" => "https://fish.audio".into(),
        "eleven" => "https://elevenlabs.io/app/settings/api-keys".into(),
        "cartesia" => "https://play.cartesia.ai/keys".into(),
        "piper" => "https://huggingface.co/rhasspy/piper-voices/tree/main/en".into(),
        "local" => "https://ollama.com/download".into(),
        "help" => format!("https://github.com/{}/blob/main/docs/help.md", update::REPO),
        "printers" if cfg!(windows) => "ms-settings:printers".into(),
        "micprivacy" if cfg!(windows) => "ms-settings:privacy-microphone".into(),
        "releases" => format!("https://github.com/{}/releases", update::REPO),
        _ => return Err("No such page.".into()),
    };
    browse(&url)
}

#[cfg(feature = "alone")]
pub fn browse(url: &str) -> Out<()> {
    alone::open(url);
    Ok(())
}
#[cfg(not(feature = "alone"))]
pub fn browse(url: &str) -> Out<()> {
    let r = if cfg!(windows) {
        Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).spawn()
    } else {
        outside("xdg-open").arg(url).spawn()
    };
    r.map(|_| ()).map_err(|_| "Couldn't open your browser.".into())
}

/// Opens a file that was just saved, with whatever the computer has for it.
pub fn open_file(p: &std::path::Path) {
    #[cfg(feature = "alone")]
    let _ = alone::file(p, false);
    #[cfg(not(feature = "alone"))]
    let _ = browse(&p.to_string_lossy());
}

fn look_for_update(app: &AppHandle) -> Result<Option<String>> {
    let s = app.state::<App>();
    let _one = s.fetching.lock().unwrap_or_else(|e| e.into_inner());
    let found = update::fetch(&s.dir, &app.package_info().version.to_string())?;
    let version = found.as_ref().map(|r| r.version.clone());
    *s.ready.lock().unwrap() = found;
    Ok(version)
}

#[tauri::command(async)]
fn check_update(app: AppHandle) -> Out<Option<String>> {
    say(look_for_update(&app))
}

fn put_in(s: &App, reopen: bool) -> Result<()> {
    let r = s.ready.lock().unwrap().clone().context("There is no update to install.")?;
    s.with(|d| d.backup(&format!("{} before {}", Local::now().format("%Y-%m-%d %H%M%S"), r.version)))?;
    update::install(&r, reopen)?;
    *s.ready.lock().unwrap() = None;
    Ok(())
}

#[tauri::command(async)]
fn install_update(app: AppHandle, s: St) -> Out<()> {
    say(put_in(&s, true))?;
    app.exit(0);
    Ok(())
}

fn auto(s: &App) -> bool {
    s.with(|d| d.settings()).is_ok_and(|v| v.get("auto").is_none_or(|a| a == "1"))
}

/// Every command there is.
macro_rules! handler {
    () => {
        tauri::generate_handler![
            start, items, add, save, raise, trash, rename_place, undo, history, set, pick_sheet, import, export, ebay, ebay_begin, ebay_finish, etsy_begin, etsy_finish, logins::login_begin, logins::login_stop, ebay_send, preview, save_labels,
            printers, print, moving::move_take, moving::move_out, moving::move_back, switch::switch_now, switch::switch_look, switch::switch_files, switch::switch_run, switch::switch_undo, switch::switch_stop, switch::switch_forget, backups, restore, open_page, check_update, install_update, stores_now, store_link, store_unlink, sync, orders_now, since::orders_since, hold, order_note, line_note, order_why, hold_until, order_whose, parcel, carton,
            mark_shipped, mockup, phone_voice, phone_allow, import_orders, price, buy, reprint, slips, postage, postage_link, postage_unlink, pack_view, pack_start, pack_end, pack_do, pack_jump, pack_type, pack_scan, voices,
            voice_fetch, voice_stop, voice_on, voice_off, voice_try, helper_now, helper_link, helper_pick, helper_unlink, phone_on, phone_off, phone_now, phone_let, screens::screens_now, screens::orders_left, screens::screen_edit, pick_print, origins::order_from, serials::serial_set, blocked::block, blocked::unblock, hand::hand_make, hand::hand_drop, hand::order_to, hand::known_drop, slips::slip_look, slips::slip_logo, slips::slip_logo_there, resends::resend, resends::resend_drop, returns::came_back, rooms::room_set, programs::programs_now, programs::tell_link, programs::tell_unlink, programs::ask_key, books::books_now, books::books_file, books::books_undo, pickup::pickup_now, pickup::pickup_ask, scale::scale_now, rules::rule_try, rules::rules_run, shelf::stock_in, shelf::stock_counted, shelf::buys_now, shelf::buy_add, shelf::buy_end, shelf::kit_set, sites::site_kind, mail::mail_now, mail::mail_link, mail::mail_unlink, mail::mail_auto, mail::mail_page, mail::mail_words, mail::mail_send, mail::mail_try, front::fronts, front::front_put, front::front_forget, front::front_open, front::front_ask, front::front_auto, front::front_ready, inbox::inbox_now, inbox::inbox_on, inbox::inbox_off, inbox::inbox_look, inbox::letters_read, inbox::letters_seen, inbox::letters_away, inbox::letter_send, inbox::letter_pictures, inbox::letter_file, news::news_now, news::news_save, news::news_live, news::news_drop, news::news_try, news::people_now, news::people_add, news::people_from, news::people_off, crew::crew_now, crew::crew_in, crew::crew_out, crew::crew_keep, crew::crew_drop, customs::customs_start, customs::customs_keep, extras::order_extra, extras::label_cancel, extras::back_price, extras::back_buy, extras::back_out, extras::price_guess, extras::form_waits, extras::day_form, boxes::box_join, boxes::box_part, boxes::box_split, boxes::box_unsplit, boxes::order_tag, boxes::tag_gone, stock::stock_now, stock::stock_look, stock::stock_send, stock::stock_off, stock::stock_parts, screens::screen_open, screens::screens_point,
            photo, line_photo, photo_find, photos_more, photo_take, photo_pick, photo_drop, icon, videos::videos_now, videos::video_find, videos::video_again, videos::video_set, videos::video_add, videos::video_open, videos::video_state, videos::video_link, videos::video_unlink,
            parcels::track_now, parcels::track_page, parcels::track_number, parcels::address_decide, parcels::usps_prices, parcels::pick_rate, parcels::carriers_now, parcels::carrier_link, parcels::carrier_unlink,
            voice_more, voice_file, voice_drop, voice_link, voice_unlink, voice_check, voice_search, voice_keep,
            export_rows, practice::practice, practice::practice_flow, practice::practice_now,
            bench::sound_now, bench::mic_find, bench::speaker_test, bench::bench, bench::test_page
        ]
    };
}
/// Carries out a command by its name, for a phone without a PC.
#[cfg(feature = "alone")]
fn carry(app: &AppHandle, name: &str, args: &tauri::Value) -> Option<Out<tauri::Value>> {
    handler!()(app, name, args)
}

/// Asks crew.rs before anything is done.
#[cfg(not(feature = "alone"))]
fn gate(then: impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static) -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    move |i| {
        let m = &i.message;
        match crew::stops(m.webview_ref().app_handle(), m.command(), m.payload()) {
            Some(why) => {
                i.resolver.reject(why);
                true
            }
            None => then(i),
        }
    }
}

/// While a shop moves from this phone to a PC, and after that, nothing here goes on by itself.
static RESTS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg_attr(not(feature = "alone"), allow(dead_code))]
fn rest(on: bool) {
    RESTS.store(on, std::sync::atomic::Ordering::SeqCst);
}
fn resting() -> bool {
    RESTS.load(std::sync::atomic::Ordering::SeqCst)
}

/// Opens the list in that folder, and starts everything that goes on by itself.
fn begin(app: &AppHandle, dir: PathBuf) {
    let app2 = app.clone();
    let db = Db::open(&dir)
        .and_then(|mut d| {
            d.empty_old_trash()?;
            d.forget_addresses()?;
            d.no_leftovers()?;
            if std::env::args().any(|a| a == "--forget-people") {
                d.crew_forget()?;
            }
            Ok(d)
        })
        .map_err(|e| format!("Your list couldn't be opened. {e} It is kept in {}.", dir.display()));
    app.manage(App { db: db.into(), dir, sheet: None.into(), ready: None.into(), fetching: ().into(), ebay: Ebay::default(), passes: Default::default(), selling: ().into(), buying: ().into(), voicing: ().into(), telling: ().into(), stocking: ().into(), stock_woes: Default::default(), station: Default::default(), photos: Default::default(), quotes: Default::default(), woes: Default::default(), stop: false.into() });
    station::learn(&app.state::<App>());
    rest(cfg!(feature = "alone") && app.state::<App>().with(|d| Ok(d.settings()?.contains_key("movedTo"))).unwrap_or(false));
    remote::again(app.clone());
    let app3 = app.clone();
    std::thread::spawn(move || {
        let app = app3;
        std::thread::sleep(Duration::from_secs(8));
        loop {
            let s = app.state::<App>();
            // After the first screen is up, so that opening the app never waits for a copy.
            let _ = s.with(|d| d.daily_backup());
            let _ = voice::lighter(&voice::home(&s.dir));
            if auto(&s) {
                if let Ok(Some(v)) = look_for_update(&app) {
                    let _ = app.emit("update-ready", v);
                }
            }
            let _ = s.with(|d| d.forget_addresses());
            std::thread::sleep(Duration::from_secs(3600));
        }
    });
    let app4 = app.clone();
    std::thread::spawn(move || photos::work(&app4));
    let app5 = app.clone();
    std::thread::spawn(move || parcels::work(&app5));
    let app6 = app.clone();
    std::thread::spawn(move || stock::work(&app6));
    let app7 = app.clone();
    std::thread::spawn(move || mail::work(&app7));
    let app8 = app.clone();
    std::thread::spawn(move || inbox::work(&app8));
    let app10 = app.clone();
    std::thread::spawn(move || programs::work(&app10));
    let app11 = app.clone();
    std::thread::spawn(move || videos::work(&app11));
    let app9 = app.clone();
    std::thread::spawn(move || news::work(&app9));
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(15));
        if resting() {
            continue;
        }
        let s = app2.state::<App>();
        for (id, _) in stores::ALL.iter().filter(|x| linked(&s, x.0)) {
            let _ = look_at(&s, id);
        }
        station::arrived(&app2);
        tell_stores(&app2);
        // Read again and again, so that a new setting counts right away.
        let since = Instant::now();
        while since.elapsed() + Duration::from_secs(15) < Duration::from_secs(60) * s.with(|d| Ok(d.number("syncMinutes", 10))).unwrap_or(10).clamp(1, 1440) as u32 {
            std::thread::sleep(Duration::from_secs(5));
            wake(&app2, &s);
        }
    });
}

#[cfg(not(feature = "alone"))]
fn main() {
    // A voice from a file is tried in a second copy of the app first, because a bad one can end the program.
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|a| a == "--try-voice") {
        let r = args.next().context("No voice.").and_then(|d| voices::try_out(std::path::Path::new(&d)));
        if let Err(e) = &r {
            println!("why: {e}");
        }
        std::process::exit(i32::from(r.is_err()));
    }
    // Some Linux graphics drivers show WebKit's window as a blank page without this.
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
    // Many commands wait for the web or the disk on one of these threads. With only one for each core, as it is by
    // itself, four slow answers would hold up everything else.
    let threads = tokio::runtime::Builder::new_multi_thread().worker_threads(24).enable_all().build().expect("no threads");
    tauri::async_runtime::set(threads.handle().clone());
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_window_state::Builder::default().with_filter(|l| !l.starts_with("point-")).build())
        .setup(|app| {
            let dir = match std::env::var_os("OPENSHIP_DATA") {
                Some(d) => d.into(),
                None => {
                    let dir = app.path().app_data_dir()?;
                    // The first version had another name, and its list was kept under that one.
                    let old = dir.with_file_name("io.github.ferrarogage.test1").join("inventory.db");
                    if !dir.join("inventory.db").exists() && old.exists() {
                        std::fs::create_dir_all(&dir)?;
                        rusqlite::Connection::open(&old).and_then(|c| c.execute("VACUUM INTO ?", [dir.join("inventory.db").to_string_lossy()])).map_err(|e| e.to_string())?;
                    }
                    dir
                }
            };
            begin(app.handle(), dir);
            // The app is over when its main window is closed, whatever else is still open.
            if let Some(w) = app.get_webview_window("main") {
                let app = app.handle().clone();
                w.on_window_event(move |e| {
                    if let tauri::WindowEvent::Destroyed = e {
                        app.exit(0);
                    }
                });
            }
            Ok(())
        })
        .invoke_handler(gate(handler!()))
        .build(tauri::generate_context!())
        .expect("the window could not be opened")
        .run(|app, e| {
            // A downloaded update goes in as the app closes, so it never gets in the way.
            if let tauri::RunEvent::Exit = e {
                let s = app.state::<App>();
                if s.ready.lock().unwrap().is_some() && auto(&s) {
                    let _ = put_in(&s, false);
                }
            }
        });
}
