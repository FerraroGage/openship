//! What a phone, a tablet or another computer may do over the link (phone.rs). Every command of the app stands in
//! one of the two lists here. A new command goes into LEFT unless there is a reason to let it out.
//!
//! The rules: nothing that spends money or could, nothing with keys, accounts, files or settings of this computer.
//! Streets, ZIP codes and phone numbers of buyers stay here, because the link isn't encrypted. A setting lets them out.

use crate::orders::{Order, Parcel};
use crate::phone::{self, Desk};
use crate::words::Cmd;
use crate::{db, icons, photos, station, web, App};
use anyhow::Result;
use serde::de::DeserializeOwned;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Listener, Manager};

/// The answer to everything that isn't allowed from afar. The screens there say the same.
pub const NO: &str = "Do this on the PC.";

/// What another device may ask for. Each has its line in `answer`.
pub const OPEN: &[&str] = &[
    // Looking
    "start", "items", "orders_now", "orders_since", "history", "stores_now", "photo", "line_photo", "icon", "videos_now", "pack_view",
    // Products
    "add", "save", "raise", "trash", "undo", "rename_place", "photo_find", "stock_in", "stock_counted", "room_set", "buys_now",
    // Orders
    "hold", "hold_until", "order_whose", "order_note", "line_note", "order_why", "order_tag", "box_join", "box_part", "box_split", "box_unsplit", "resend", "resend_drop", "came_back", "parcel", "carton", "reprint", "serial_set",
    // Packing. None of these buys: `station::far` sees to that.
    "pack_start", "pack_end", "pack_do", "pack_jump", "pack_type", "pack_scan",
    // Its microphone and speaker instead of the ones here
    "phone_voice",
];

/// What only the app's own window may do.
#[cfg_attr(not(test), allow(dead_code))]
pub const LEFT: &[&str] = &[
    // Money
    "price", "buy", "books_now", "books_file", "books_undo", "pickup_now", "pickup_ask", "scale_now", "postage", "postage_link", "postage_unlink", "pick_rate", "usps_prices", "order_extra", "order_from", "crew_now", "crew_in", "crew_out", "crew_keep", "crew_drop", "customs_start", "customs_keep", "label_cancel", "back_price", "back_buy", "back_out", "price_guess", "form_waits", "day_form",
    // Carriers and parcels
    "track_now", "track_page", "track_number", "address_decide", "carriers_now", "carrier_link", "carrier_unlink",
    // Stores, and what they are told
    "store_link", "store_unlink", "site_kind", "stock_now", "stock_look", "stock_send", "stock_off", "stock_parts", "ebay_begin", "ebay_finish", "etsy_begin", "etsy_finish", "login_begin", "login_stop", "ebay_send", "sync", "mark_shipped",
    // Practice orders
    "practice", "practice_flow", "practice_now",
    // Files and pictures from this computer
    "pick_sheet", "import", "import_orders", "export", "ebay", "photo_pick", "photo_drop", "photos_more", "photo_take", "save_labels", "export_rows",
    // Tags are made and given up on the PC, and so are rules
    "tag_gone", "rule_try", "rules_run", "block", "unblock", "hand_make", "hand_drop", "order_to", "known_drop", "slip_look", "slip_logo", "slip_logo_there",
    // What was ordered, and what kits are made of
    "buy_add", "buy_end", "kit_set",
    // Emails to buyers
    "mail_now", "mail_link", "mail_unlink", "mail_auto", "mail_page", "mail_words", "mail_send", "mail_try",
    "fronts", "front_put", "front_forget", "front_open", "front_ask", "front_auto", "front_ready", "inbox_now", "inbox_on", "inbox_off", "inbox_look", "letters_read", "letters_seen", "letters_away", "letter_send", "letter_pictures", "letter_file", "news_now", "news_save", "news_live", "news_drop", "news_try", "people_now", "people_add", "people_from", "people_off",
    // Which video goes to buyers is picked on the PC, and so is the key for finding them
    "video_find", "video_again", "video_set", "video_add", "video_open", "video_state", "video_link", "video_unlink",
    // Paper, other than another copy of a label
    "printers", "print", "preview", "slips", "pick_print",
    // The voice and the helper
    "voices", "voice_fetch", "voice_stop", "voice_on", "voice_off", "voice_try", "voice_more", "voice_file", "voice_drop", "voice_link", "voice_unlink", "voice_check", "voice_search", "voice_keep", "sound_now", "mic_find", "speaker_test", "bench", "test_page", "helper_now", "helper_link", "helper_pick", "helper_unlink",
    // The app itself
    "set", "mockup", "move_take", "move_out", "move_back", "switch_now", "switch_look", "switch_files", "switch_run", "switch_undo", "switch_stop", "switch_forget", "backups", "restore", "open_page", "check_update", "install_update", "screens_now", "orders_left", "screen_edit", "screen_open", "screens_point", "phone_on", "phone_off", "phone_allow", "phone_now", "phone_let", "programs_now", "tell_link", "tell_unlink", "ask_key",
];

/// Settings that are about how things look, or that a screen needs to show things right. Nothing else goes out.
const LOOKS: &[&str] = &[
    "mockup", "colors", "clock", "scanBeep", "weightUnit", "sizeUnit", "showImages", "startPage", "groupOrders", "orderSort", "orderView", "packShows", "packLook", "packSort", "orderCols", "sideBar", "homeBoard", "partShow", "pageParts", "sizes", "motion", "packSize", "packList", "packFar", "packPics", "packWho", "packSay", "packWords", "packVoice", "packButtons", "autoVoice", "tags", "views", "fromTitle", "wordsOff", "itemSort", "lowAt", "keepDays", "boxLong", "boxWide", "boxHigh", "boxes",
    // For the reports
    "coverDays", "fee_shopify", "fee_ebay", "fee_walmart", "fee_amazon", "fee_etsy", "fee_file", "fee_wix", "fee_godaddy", "fee_woo", "fee_squarespace", "fee_bigcommerce", "fee_magento", "fee_site",
];

fn looks(all: HashMap<String, String>) -> HashMap<String, String> {
    // Of the addresses that orders ship from, only what they are called.
    let names = all.get("froms").and_then(|f| serde_json::from_str::<Vec<Value>>(f).ok()).unwrap_or_default().iter().map(|p| json!({ "id": p["id"], "title": p["title"] })).collect::<Vec<_>>();
    let mut out: HashMap<String, String> = all.into_iter().filter(|(k, _)| LOOKS.contains(&k.as_str())).collect();
    if !names.is_empty() {
        out.insert("froms".into(), json!(names).to_string());
    }
    out
}

/// Orders as another device sees them.
fn veiled(mut all: Vec<Order>, addresses: bool) -> Vec<Order> {
    if !addresses {
        for o in &mut all {
            for part in [&mut o.to.street1, &mut o.to.street2, &mut o.to.zip, &mut o.to.phone, &mut o.mail] {
                part.clear();
            }
        }
    }
    all
}

/// The packing list without the link's own address, and without the numbers that a label is bought with.
fn bare_view(mut v: Value) -> Value {
    if let Some(o) = v.as_object_mut() {
        for k in ["phone", "mic", "speakers"] {
            o.remove(k);
        }
    }
    if let Some(r) = v.pointer_mut("/run/quote/rates").and_then(Value::as_array_mut) {
        r.iter_mut().for_each(|x| *x = Value::Null);
    }
    v
}

fn want<T: DeserializeOwned>(args: &Value, name: &str) -> Result<T, String> {
    serde_json::from_value(args.get(name).cloned().unwrap_or_default()).map_err(|_| "The PC didn't understand that.".into())
}

/// Puts what was changed on the other device into the item as it is now, so that a screen that is a little behind
/// can't put an old count back.
fn mixed(now: &db::Item, change: &Map<String, Value>) -> Result<db::Item, String> {
    let mut v = json!(now);
    for (k, x) in change {
        if !matches!(k.as_str(), "id" | "no" | "deleted" | "photo" | "sample") && (v.get(k).is_some() || k == "care") {
            v[k] = x.clone();
        }
    }
    serde_json::from_value(v).map_err(|_| "The PC didn't understand that.".into())
}

fn answer(app: &AppHandle, name: &str, a: &Value) -> Result<Value, String> {
    if !OPEN.contains(&name) {
        return Err(NO.into());
    }
    let s = app.state::<App>();
    let addresses = || s.with(|d| d.settings()).is_ok_and(|v| v.get("phoneAddresses").is_some_and(|x| x == "1"));
    let items = |s: &App| {
        s.photos.nudge();
        let _ = app.emit("items", ());
    };
    let done = Ok(Value::Null);
    match name {
        "start" => {
            let v = crate::start(app.clone(), s)?;
            Ok(json!({ "items": v.items, "orders": veiled(v.orders, addresses_of(&v.settings)), "orders_no": v.orders_no * 2 + u64::from(addresses_of(&v.settings)), "settings": looks(v.settings), "version": v.version, "update": null }))
        }
        "items" => crate::items(s).map(|v| json!(v)),
        "orders_now" => crate::orders_now(s.clone()).map(|v| json!(veiled(v, addresses()))),
        // Whether addresses may be seen is part of the number, so once that changes, all of them are sent again.
        "orders_since" => {
            let (seen, may) = (want::<u64>(a, "seen")?, addresses());
            let n = crate::since::orders_since(s.clone(), if seen % 2 == u64::from(may) { seen / 2 } else { 0 })?;
            Ok(json!({ "no": n.no * 2 + u64::from(may), "ids": n.ids, "some": veiled(n.some, may) }))
        }
        "history" => crate::history(s, want(a, "id")?).map(|v| json!(v)),
        // What went wrong at a store can hold an answer from it, so only that something did.
        "stores_now" => Ok(json!(crate::stores_now(s).into_iter().map(|x| json!({ "id": x.id, "name": x.name, "linked": x.linked, "woe": if x.woe.is_empty() { "" } else { "Something needs you here. Look at it on the PC." } })).collect::<Vec<_>>())),
        "photo" => crate::say(photos::show(&s, want(a, "id")?)).map(|v| json!(v)),
        "videos_now" => crate::say(crate::videos::show(&s, want(a, "id")?)).map(|v| json!(v)),
        "icon" => Ok(json!(icons::icon(&s.dir, &want::<String>(a, "store")?))),
        "pack_view" => Ok(bare_view(station::view(&s))),

        "add" => {
            let i = crate::say(s.with(|d| d.add(want(a, "item").map_err(anyhow::Error::msg)?, "Added")))?;
            items(&s);
            Ok(json!(i))
        }
        "save" => {
            let (id, change) = (want::<i64>(a, "id")?, want::<Map<String, Value>>(a, "change")?);
            let i = crate::say(s.with(|d| {
                let now = d.get(id)?.ok_or_else(|| anyhow::anyhow!("This item is gone."))?;
                d.save(mixed(&now, &change).map_err(anyhow::Error::msg)?)
            }))?;
            items(&s);
            if change.contains_key("care") {
                station::noted(app);
            }
            Ok(json!(i))
        }
        "raise" => crate::raise(s.clone(), want(a, "id")?, want(a, "by")?).map(|()| items(&s)).and(done),
        "trash" => crate::trash(s.clone(), want(a, "id")?, want(a, "away")?).map(|()| items(&s)).and(done),
        "stock_in" => {
            let n = crate::shelf::stock_in(s.clone(), want(a, "lines")?, want(a, "buy").unwrap_or_default(), want(a, "at").unwrap_or_default())?;
            items(&s);
            Ok(json!(n))
        }
        "room_set" => crate::rooms::room_set(app.clone(), s.clone(), want(a, "item")?, want(a, "place")?, want(a, "count")?).map(|()| items(&s)).and(done),
        "stock_counted" => {
            let n = crate::shelf::stock_counted(s.clone(), want(a, "lines")?)?;
            items(&s);
            Ok(json!(n))
        }
        "buys_now" => crate::shelf::buys_now(s).map(|v| json!(v)),
        "undo" => crate::undo(s.clone()).map(|()| items(&s)).and(done),
        "rename_place" => crate::rename_place(s.clone(), want(a, "from")?, want(a, "to")?).map(|()| items(&s)).and(done),
        "line_photo" => crate::say(photos::of_line(&s, want(a, "id")?, want(a, "n")?)).map(|v| json!(v)),
        "photo_find" => crate::photo_find(app.clone(), want(a, "id")?).map(|v| json!(v)),

        "hold" => crate::hold(app.clone(), s, want(a, "ids")?, want(a, "hold")?).map(|()| app.emit("orders", ()).unwrap_or(())).and(done),
        "order_tag" => crate::boxes::order_tag(s, want(a, "ids")?, want(a, "tag")?, want(a, "on")?).map(|()| app.emit("orders", ()).unwrap_or(())).and(done),
        "box_join" => crate::boxes::box_join(app.clone(), s, want(a, "ids")?).map(|v| json!(v)),
        "box_part" => crate::boxes::box_part(app.clone(), s, want(a, "id")?).and(done),
        "box_split" => crate::boxes::box_split(app.clone(), s, want(a, "id")?, want(a, "take")?).map(|v| json!(v)),
        "resend" => crate::resends::resend(app.clone(), s, want(a, "id")?, want(a, "take")?, want(a, "why")?, want(a, "to")?).map(|v| json!(v)),
        "came_back" => crate::returns::came_back(app.clone(), s, want(a, "id")?, want(a, "shelf")?, want(a, "broken")?, want(a, "why")?).map(|v| json!(v)),
        "resend_drop" => crate::resends::resend_drop(app.clone(), s, want(a, "id")?).map(|v| json!(v)),
        "box_unsplit" => crate::boxes::box_unsplit(app.clone(), s, want(a, "id")?).map(|v| json!(v)),
        "serial_set" => crate::say(crate::serials::keep(app, &s, want(a, "id")?, want(a, "item")?, &want::<Vec<String>>(a, "nos")?)).and(done),
        "hold_until" => crate::hold_until(app.clone(), s, want(a, "ids")?, want(a, "day")?).and(done),
        "order_whose" => crate::order_whose(app.clone(), s, want(a, "ids")?, want(a, "who")?).and(done),
        "order_why" => crate::order_why(s, want(a, "id")?, want(a, "why")?).map(|()| app.emit("orders", ()).unwrap_or(())).and(done),
        "order_note" => crate::order_note(app.clone(), s, want(a, "id")?, want(a, "note")?).map(|()| app.emit("orders", ()).unwrap_or(())).and(done),
        "line_note" => crate::line_note(app.clone(), s, want(a, "id")?, want(a, "n")?, want(a, "name")?, want(a, "note")?).and(done),
        "parcel" => crate::parcel(app.clone(), s, want(a, "key")?, want::<Parcel>(a, "parcel")?).map(|()| app.emit("orders", ()).unwrap_or(())).and(done),
        "carton" => crate::carton(app.clone(), s, want(a, "key")?, want(a, "long")?, want(a, "wide")?, want(a, "high")?).map(|_| app.emit("orders", ()).unwrap_or(())).and(done),
        "reprint" => crate::reprint(app.clone(), want(a, "ids")?).and(done),

        "pack_start" => crate::pack_start(app.clone(), want(a, "ids")?).and(done),
        "pack_end" => {
            crate::pack_end(app.clone());
            done
        }
        "pack_do" => match want::<Cmd>(a, "what")? {
            Cmd::Buy => Err(NO.into()),
            c => {
                station::far(app, |r| r.command(c));
                done
            }
        },
        "pack_jump" => {
            let to = want(a, "to")?;
            station::far(app, |r| r.jump(to));
            done
        }
        "phone_voice" => station::phone_voice(app, want(a, "who")?, want(a, "name")?, want(a, "on")?).and(done),
        "pack_scan" => {
            station::scanned(app, want(a, "what")?, want(a, "item")?);
            done
        }
        "pack_type" => {
            let text: String = want(a, "text")?;
            if station::far_typed(app, &text.chars().take(300).collect::<String>()) { done } else { Err(NO.into()) }
        }
        _ => Err(NO.into()),
    }
}

fn addresses_of(settings: &HashMap<String, String>) -> bool {
    settings.get("phoneAddresses").is_some_and(|x| x == "1")
}

struct Here(AppHandle);

impl Desk for Here {
    fn see(&self) -> Value {
        station::phone_view(&self.0.state::<App>())
    }
    fn act(&self, what: &str) {
        // A phone can do everything except pay.
        if let Some(c) = serde_json::from_value::<Cmd>(json!(what)).ok().filter(|c| *c != Cmd::Buy) {
            station::far(&self.0, |r| r.command(c));
        }
    }
    fn call(&self, name: &str, args: Value) -> Result<Value, String> {
        answer(&self.0, name, &args)
    }
    fn voice(&self, who: &str, heard: &[u8]) -> Option<Vec<u8>> {
        // Once the voice is turned off here, the phone has to stop listening as well.
        station::voice_here(&self.0).then(|| crate::afar::swap(who, heard)).flatten()
    }
    fn program(&self, key: &str, how: &str, path: &str, asked: &str, body: &[u8]) -> Option<(u16, Value)> {
        crate::programs::may_ask(key).then(|| crate::programs::answer(&self.0, how, path, asked, body))
    }
    fn met(&self) {
        let _ = self.0.emit("phone-met", ());
    }
    fn finds(&self) -> bool {
        self.0.state::<App>().with(|d| d.settings()).is_ok_and(|v| v.get("phoneFind").is_none_or(|x| x == "1"))
    }
    fn knocks(&self, asks: Value) {
        // Somebody stands there with a phone, so the button in the taskbar lights up too.
        #[cfg(not(feature = "alone"))]
        if let Some(w) = self.0.get_webview_window("main").filter(|_| asks.as_array().is_some_and(|a| !a.is_empty())) {
            let _ = w.request_user_attention(Some(tauri::UserAttentionType::Informational));
        }
        let _ = self.0.emit("knock", asks);
    }
    fn bring(&self, salt: &str, piece: Option<(u32, u32, Vec<u8>)>) -> Option<Vec<u8>> {
        match piece {
            Some((n, of, b)) => crate::moving::takes(&self.0, salt, n, of, b),
            None => crate::moving::stands(salt),
        }
    }
    fn mark(&self) -> u64 {
        self.0.state::<App>().with(|d| Ok(d.conn.total_changes())).unwrap_or(0)
    }
}

/// Turns the link on, or gives back the one that is on already. The key stays the same until the link is turned off,
/// so a phone that was linked once finds this computer again.
pub fn on(app: &AppHandle) -> Result<String> {
    let s = app.state::<App>();
    let mut held = s.station.phone.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(l) = held.as_ref().filter(|l| phone::here() == Some(l.ip)) {
        return Ok(l.url.clone());
    }
    *held = None;
    let kept = web::keys::get("phone").ok().flatten().and_then(|v| Some(v["key"].as_str()?.to_string())).filter(|k| k.len() == 32);
    let key = match kept {
        Some(k) => k,
        None => phone::new_key()?,
    };
    let l = phone::start(Arc::new(Here(app.clone())), &key)?;
    // Without a password store the link still works, only not after a restart.
    let _ = web::keys::put("phone", &json!({ "key": key }));
    hear(app);
    *NEWS.lock().unwrap_or_else(|e| e.into_inner()) = Some(l.news.clone());
    let url = l.url.clone();
    *held = Some(l);
    drop(held);
    station::show(app);
    Ok(url)
}

/// The link as it is now: who is on it, and who would like to be.
pub fn now(app: &AppHandle) -> Value {
    let s = app.state::<App>();
    let held = s.station.phone.lock().unwrap_or_else(|e| e.into_inner());
    match held.as_ref() {
        Some(l) => json!({ "on": true, "url": l.url, "short": l.short(), "seen": l.doors.seen(), "asks": l.doors.asks() }),
        None => json!({ "on": false, "seen": [], "asks": [] }),
    }
}

/// Lets somebody in who asked, or doesn't.
pub fn let_in(app: &AppHandle, id: &str, yes: bool) -> bool {
    let s = app.state::<App>();
    let held = s.station.phone.lock().unwrap_or_else(|e| e.into_inner());
    held.as_ref().is_some_and(|l| l.doors.say(id, yes))
}

/// Turns it off for good. Whoever has the old address is out.
pub fn off(app: &AppHandle) {
    *app.state::<App>().station.phone.lock().unwrap_or_else(|e| e.into_inner()) = None;
    let _ = web::keys::clear("phone");
    station::show(app);
}

/// Was the link on when the app was last closed? Then it comes back, as soon as there is a network.
pub fn again(app: AppHandle) {
    std::thread::spawn(move || loop {
        let s = app.state::<App>();
        if !s.with(|d| d.settings()).is_ok_and(|v| v.get("phoneStay").is_none_or(|x| x == "1")) || !web::keys::get("phone").is_ok_and(|k| k.is_some()) || on(&app).is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_secs(20));
    });
}

/// Where the news goes while the link is on.
static NEWS: Mutex<Option<Arc<phone::News>>> = Mutex::new(None);

/// Passes on what happens here. What isn't named stays here.
fn hear(app: &AppHandle) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        for name in ["pack", "orders", "items", "photo", "saved", "mockup", "pretend-print"] {
            app.listen_any(name, move |e| {
                let what: Value = match name {
                    "pack" => bare_view(serde_json::from_str(e.payload()).unwrap_or_default()),
                    "photo" | "mockup" | "pretend-print" => serde_json::from_str(e.payload()).unwrap_or_default(),
                    // Where on this computer it was saved is nobody's business.
                    "saved" => json!("in Downloads on the PC"),
                    _ => Value::Null,
                };
                if let Some(n) = &*NEWS.lock().unwrap_or_else(|e| e.into_inner()) {
                    n.tell(name, what);
                }
            });
        }
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::orders::Address;

    /// The commands that main.rs hands to the screens.
    fn commands() -> Vec<String> {
        let all = include_str!("main.rs").split("generate_handler![").nth(1).unwrap().split(']').next().unwrap();
        all.split(',').map(|c| c.trim().rsplit("::").next().unwrap().to_string()).filter(|c| !c.is_empty()).collect()
    }

    #[test]
    fn every_command_is_let_out_or_left_here_on_purpose() {
        let all = commands();
        assert!(all.len() > 60);
        for c in &all {
            let (a, b) = (OPEN.contains(&c.as_str()), LEFT.contains(&c.as_str()));
            assert!(a || b, "{c} is new. Put it in LEFT in remote.rs, or in OPEN when a phone may do it.");
            assert!(!(a && b), "{c} is in both lists.");
        }
        for c in OPEN.iter().chain(LEFT) {
            assert!(all.iter().any(|a| a == c), "{c} isn't a command any more.");
        }
        // Whatever is let out is also answered, and the other way round.
        let here = include_str!("remote.rs").split("mod tests").next().unwrap().split("match name {").nth(1).unwrap();
        for c in OPEN {
            assert!(here.contains(&format!("\"{c}\" =>")), "{c} has no answer.");
        }
        for c in LEFT {
            assert!(!here.contains(&format!("\"{c}\" =>")), "{c} has an answer.");
        }
    }

    #[test]
    fn what_must_stay_here_stays_here() {
        for c in ["buy", "price", "postage_link", "store_link", "store_unlink", "helper_link", "export", "import", "backups", "restore", "install_update", "print", "open_page", "mockup", "phone_on", "phone_off", "phone_let", "set", "nonsense", "", "Buy", "buy "] {
            assert!(!OPEN.contains(&c), "{c}");
        }
    }

    #[test]
    fn streets_and_phone_numbers_stay_here() {
        let o = Order { no: "1".into(), to: Address { name: "Ann Example".into(), company: "Example Co".into(), street1: "12 Long Street".into(), street2: "Unit 9".into(), city: "Boise".into(), state: "ID".into(), zip: "83702".into(), country: "US".into(), phone: "5550100".into() }, ..Default::default() };
        let out = json!(veiled(vec![o.clone()], false)).to_string();
        for w in ["12 Long Street", "Unit 9", "83702", "5550100"] {
            assert!(!out.contains(w), "{w}");
        }
        assert!(out.contains("Ann Example") && out.contains("Boise"));
        assert!(json!(veiled(vec![o], true)).to_string().contains("12 Long Street"));
        assert!(!addresses_of(&HashMap::new()) && !addresses_of(&HashMap::from([("phoneAddresses".into(), "0".into())])));
        assert!(addresses_of(&HashMap::from([("phoneAddresses".into(), "1".into())])));
    }

    #[test]
    fn only_looks_go_out() {
        let all = [("froms", "[{\"id\":\"2\",\"title\":\"Garage\",\"street1\":\"9 Side Way\"}]"), ("from", "{\"street1\":\"1 Shop Way\"}"), ("email", "shop@example.com"), ("limitEach", "900"), ("since_ebay", "x"), ("shipPrinter", "Zebra"), ("mic", "x"), ("colors", "{}"), ("clock", "24")];
        let mut out: Vec<String> = looks(all.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()).into_keys().collect();
        out.sort();
        assert_eq!(out, ["clock", "colors", "froms"]);
        let v = bare_view(json!({ "phone": "http://1.2.3.4/key/", "saying": "x", "run": { "quote": { "total": 540, "rates": [[1, "rate-abc", 540]] } } }));
        assert!(!v.to_string().contains("key") && !v.to_string().contains("rate-abc"));
        assert_eq!(v["run"]["quote"]["rates"].as_array().unwrap().len(), 1);
        assert_eq!(bare_view(Value::Null), Value::Null);
    }

    #[test]
    fn an_old_screen_only_changes_what_was_changed_on_it() {
        let now = db::Item { id: 4, no: "WH-1004".into(), name: "Pump".into(), count: 2, photo: "w1".into(), place: "A1".into(), ..Default::default() };
        let i = mixed(&now, json!({ "place": "B2", "id": 9, "photo": "none", "sample": true, "onEbay": true, "other": 1 }).as_object().unwrap()).unwrap();
        assert_eq!((i.id, i.count, i.place.as_str(), i.photo.as_str(), i.sample, i.on_ebay), (4, 2, "B2", "w1", false, true));
        assert!(mixed(&now, json!({ "count": "many" }).as_object().unwrap()).is_err());
    }
}
