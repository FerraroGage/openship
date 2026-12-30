//! The people who work with one copy of the app. With nobody in the list everything is as it always was. Once there is
//! somebody, the app asks who is there, writes down who packed what, and keeps those who only pack away from the rest.
//!
//! This keeps people apart who share a computer. It is no wall against somebody who knows their way around Windows.

use crate::db::Db;
use crate::{say, station, App, Out, St};
use anyhow::{ensure, Context, Result};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::Mutex;
use tauri::ipc::InvokeBody;
use tauri::{AppHandle, Emitter, Manager};

pub const TABLES: &str = "
 CREATE TABLE IF NOT EXISTS crew(id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, may INTEGER NOT NULL, salt TEXT NOT NULL DEFAULT '', pin TEXT NOT NULL DEFAULT '');";

/// Only packs. Everything about money, stores and settings is closed.
const PACKS: i64 = 0;
/// Packs, and may buy labels.
const BUYS: i64 = 1;
/// May do everything.
const ALL: i64 = 2;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Person {
    pub id: i64,
    pub name: String,
    pub may: i64,
    /// Whether there is a PIN.
    pub pin: bool,
}

/// What the gate goes by, so that it doesn't ask the list for every command: whether there is anybody at all, and what
/// the one who is there may do.
struct Gate {
    known: bool,
    some: bool,
    now: Option<Person>,
}
static GATE: Mutex<Gate> = Mutex::new(Gate { known: false, some: false, now: None });

/// Told apart from everything else by the screens, which then ask who is there.
pub const NOBODY: &str = "Say who you are first.";
const NOT_YOU: &str = "Somebody who may do everything has to do this.";

/// What the screens need before anybody has said who they are.
const FIRST: &[&str] = &["crew_now", "crew_in", "start", "pack_view", "screens_now", "orders_left", "photo", "line_photo", "icon"];
/// What somebody who packs may do besides what a linked phone may.
const PACKERS: &[&str] = &[
    "crew_now", "crew_in", "crew_out",
    "postage", "usps_prices", "customs_start", "customs_keep", "back_out", "price_guess", "form_waits", "day_form", "pickup_now", "scale_now", "track_now", "track_page", "track_number", "address_decide",
    "stores_now", "stock_now", "carriers_now", "fronts", "mail_now", "sync", "mark_shipped", "practice_now",
    "printers", "print", "preview", "slips", "pick_print", "save_labels",
    "voices", "voice_fetch", "voice_stop", "voice_on", "voice_off", "voice_try", "sound_now", "mic_find", "speaker_test", "helper_now",
    "video_open",
    "set", "check_update", "install_update", "screens_now", "orders_left", "screen_edit", "screen_open", "screens_point",
];
/// What costs money.
const MONEY: &[&str] = &["price", "buy", "pick_rate", "order_extra", "order_from", "back_price", "back_buy", "pickup_ask"];
/// Settings about how the packing looks and sounds.
const THEIRS: &[&str] = &[
    "colors", "scanBeep", "showImages", "groupOrders", "orderSort", "orderView", "itemSort", "packShows", "packSize", "packList", "packFar", "packPics", "packWho", "packSay", "packWords", "packVoice", "packButtons", "packOrder",
    "words", "sayParts", "speed", "volume", "sounds", "mic", "micName", "speaker", "speakerName", "boost", "screens", "bigScreen", "nextSpot", "autoNext", "packLook", "packSort", "orderCols", "partShow", "pageParts",
];

fn hidden(pin: &str, salt: &str) -> String {
    let mut h = Sha256::digest(format!("{salt}:{pin}"));
    for _ in 0..200_000 {
        h = Sha256::digest(h);
    }
    h.iter().map(|b| format!("{b:02x}")).collect()
}

/// The rule itself: whether somebody may do this, or what they are told.
fn may(some: bool, now: Option<&Person>, what: &str, key: &str) -> Result<(), &'static str> {
    if !some {
        return Ok(());
    }
    let Some(p) = now else {
        return if FIRST.contains(&what) { Ok(()) } else { Err(NOBODY) };
    };
    let fine = match p.may {
        ALL => true,
        _ if what == "set" => THEIRS.contains(&key),
        m => FIRST.contains(&what) || crate::remote::OPEN.contains(&what) || PACKERS.contains(&what) || m >= BUYS && MONEY.contains(&what),
    };
    if fine { Ok(()) } else { Err(NOT_YOU) }
}

/// Stands before every command of the app's own windows. Gives back why it can't be done, if it can't.
pub fn stops(app: &AppHandle, what: &str, with: &InvokeBody) -> Option<&'static str> {
    let key = match with {
        InvokeBody::Json(v) => v["key"].as_str().unwrap_or(""),
        InvokeBody::Raw(_) => "",
    };
    // Who is there is never written like a setting.
    if what == "set" && key == "who" {
        return Some(NOT_YOU);
    }
    look(app);
    let g = GATE.lock().unwrap_or_else(|e| e.into_inner());
    may(g.some, g.now.as_ref(), what, key).err()
}

/// Whether labels may be bought right now, also by voice.
pub fn may_buy() -> Result<()> {
    let g = GATE.lock().unwrap_or_else(|e| e.into_inner());
    ensure!(!g.some || g.now.as_ref().is_some_and(|p| p.may >= BUYS), "Labels are printed by somebody who may buy them. Go on to the next one, and they come later.");
    Ok(())
}

fn look(app: &AppHandle) {
    let mut g = GATE.lock().unwrap_or_else(|e| e.into_inner());
    if g.known {
        return;
    }
    let s = app.state::<App>();
    // When the list can't be read, no other command can read it either, and that one says why.
    if let Ok(all) = s.with(|d| d.crew()) {
        *g = Gate { known: true, some: !all.is_empty(), now: None };
        drop(g);
        let _ = s.with(|d| d.set("who", ""));
    }
}

impl Db {
    pub fn crew(&self) -> Result<Vec<Person>> {
        let mut q = self.conn.prepare("SELECT id,name,may,pin<>'' FROM crew ORDER BY may DESC,name COLLATE NOCASE")?;
        let all = q.query_map([], |r| Ok(Person { id: r.get(0)?, name: r.get(1)?, may: r.get(2)?, pin: r.get(3)? }))?.collect::<rusqlite::Result<_>>()?;
        Ok(all)
    }

    /// Somebody new, or a change. An empty PIN leaves the old one as it is.
    fn crew_keep(&self, p: &Person, pin: &str) -> Result<i64> {
        let name = p.name.trim();
        ensure!(!name.is_empty() && name.chars().count() <= 30, "Type a name.");
        ensure!((PACKS..=ALL).contains(&p.may), "Pick what they may do.");
        ensure!(pin.is_empty() || (4..=8).contains(&pin.len()) && pin.bytes().all(|b| b.is_ascii_digit()), "A PIN has 4 to 8 digits.");
        let all = self.crew()?;
        ensure!(!all.iter().any(|x| x.id != p.id && x.name.eq_ignore_ascii_case(name)), "There is a {name} already.");
        let has = !pin.is_empty() || all.iter().any(|x| x.id == p.id && x.pin);
        ensure!(p.may != ALL || has, "Somebody who may do everything needs a PIN, or anybody could pick their name.");
        ensure!(p.may == ALL || all.iter().any(|x| x.id != p.id && x.may == ALL), "Somebody has to be able to do everything. Start with yourself.");
        let id = if p.id == 0 {
            self.conn.execute("INSERT INTO crew(name,may) VALUES(?,?)", params![name, p.may])?;
            self.conn.last_insert_rowid()
        } else {
            ensure!(self.conn.execute("UPDATE crew SET name=?, may=? WHERE id=?", params![name, p.may, p.id])? == 1, "That person is gone.");
            p.id
        };
        if !pin.is_empty() {
            let mut b = [0u8; 16];
            getrandom::fill(&mut b).ok().context("Couldn't keep the PIN. Try again.")?;
            let salt: String = b.iter().map(|b| format!("{b:02x}")).collect();
            self.conn.execute("UPDATE crew SET salt=?, pin=? WHERE id=?", params![salt, hidden(pin, &salt), id])?;
        }
        Ok(id)
    }

    fn crew_drop(&self, id: i64) -> Result<()> {
        let all = self.crew()?;
        let last = all.iter().filter(|p| p.may == ALL).count() == 1 && all.iter().any(|p| p.id == id && p.may == ALL);
        ensure!(!last || all.len() == 1, "Somebody has to be able to do everything. Remove the others first.");
        self.conn.execute("DELETE FROM crew WHERE id=?", [id])?;
        Ok(())
    }

    /// The person, when the PIN is right.
    fn crew_meet(&self, id: i64, pin: &str) -> Result<Person> {
        let (salt, kept): (String, String) = self.conn.query_row("SELECT salt,pin FROM crew WHERE id=?", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?.context("That person is gone.")?;
        ensure!(kept.is_empty() || hidden(pin, &salt) == kept, "That PIN isn't right.");
        self.crew()?.into_iter().find(|p| p.id == id).context("That person is gone.")
    }

    /// For somebody who forgot their PIN and started the app with --forget-people.
    pub fn crew_forget(&self) -> Result<()> {
        self.conn.execute("DELETE FROM crew", [])?;
        Ok(())
    }
}

#[derive(Serialize)]
pub struct Crew {
    all: Vec<Person>,
    /// Who is there, or 0.
    who: i64,
}

#[tauri::command(async)]
pub fn crew_now(s: St) -> Out<Crew> {
    let all = say(s.with(|d| d.crew()))?;
    Ok(Crew { all, who: GATE.lock().unwrap().now.as_ref().map_or(0, |p| p.id) })
}

fn is(app: &AppHandle, s: &App, p: Option<Person>) -> Result<()> {
    let all = s.with(|d| d.crew())?;
    s.with(|d| d.set("who", p.as_ref().map_or("", |p| &p.name)))?;
    *GATE.lock().unwrap() = Gate { known: true, some: !all.is_empty(), now: p };
    let _ = app.emit("crew", ());
    Ok(())
}

#[tauri::command(async)]
pub fn crew_in(app: AppHandle, s: St, id: i64, pin: String) -> Out<()> {
    // One try at a time, each with a moment in between.
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let met = s.with(|d| d.crew_meet(id, pin.trim()));
    if met.is_err() {
        std::thread::sleep(std::time::Duration::from_millis(900));
    }
    let p = say(met)?;
    say(is(&app, &s, Some(p)))
}

/// Somebody leaves. Packing stops with them.
#[tauri::command(async)]
pub fn crew_out(app: AppHandle, s: St) -> Out<()> {
    station::end(&app);
    say(is(&app, &s, None))
}

#[tauri::command(async)]
pub fn crew_keep(app: AppHandle, s: St, person: Person, pin: String) -> Out<()> {
    let first = say(s.with(|d| d.crew()))?.is_empty();
    let id = say(s.with(|d| d.crew_keep(&person, pin.trim())))?;
    let now = GATE.lock().unwrap().now.as_ref().map(|p| p.id);
    // Whoever puts the first name in the list is that person.
    let p = say(s.with(|d| d.crew()))?.into_iter().find(|p| p.id == if first { id } else { now.unwrap_or(0) });
    say(is(&app, &s, p))
}

#[tauri::command(async)]
pub fn crew_drop(app: AppHandle, s: St, id: i64) -> Out<()> {
    say(s.with(|d| d.crew_drop(id)))?;
    let now = GATE.lock().unwrap().now.clone().filter(|p| p.id != id);
    say(is(&app, &s, now))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(id: i64, name: &str, may: i64) -> Person {
        Person { id, name: name.into(), may, pin: false }
    }

    #[test]
    fn people_come_and_go() {
        let t = tempfile::tempdir().unwrap();
        let d = Db::open(t.path()).unwrap();
        let no = |p: Person, pin: &str| d.crew_keep(&p, pin).unwrap_err().to_string();
        assert!(no(p(0, "Sam", PACKS), "").contains("Start with yourself"));
        assert!(no(p(0, "Owner", ALL), "").contains("needs a PIN") && no(p(0, "Owner", ALL), "12a4").contains("digits") && no(p(0, " ", ALL), "1234").contains("name"));
        let o = d.crew_keep(&p(0, "Owner", ALL), "1234").unwrap();
        let s = d.crew_keep(&p(0, " Sam ", PACKS), "").unwrap();
        assert!(no(p(0, "sam", PACKS), "").contains("already"));
        assert_eq!(d.crew().unwrap(), [Person { pin: true, ..p(o, "Owner", ALL) }, p(s, "Sam", PACKS)]);
        assert!(d.crew_meet(o, "").is_err() && d.crew_meet(o, "1235").is_err() && d.crew_meet(o, "1234").is_ok() && d.crew_meet(s, "").is_ok());
        // A change without a PIN keeps the old one, and the last one who may do everything stays.
        d.crew_keep(&p(o, "Boss", ALL), "").unwrap();
        assert!(d.crew_meet(o, "1234").is_ok() && d.crew_keep(&p(o, "Boss", PACKS), "").is_err() && d.crew_drop(o).is_err());
        d.crew_drop(s).unwrap();
        d.crew_drop(o).unwrap();
        assert!(d.crew().unwrap().is_empty());
        // Nothing of a PIN can be read in the list.
        d.crew_keep(&p(0, "Owner", ALL), "4711").unwrap();
        let (a, b): (String, String) = d.conn.query_row("SELECT salt,pin FROM crew", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert!(!a.contains("4711") && b.len() == 64);
    }

    #[test]
    fn who_may_do_what() {
        let (all, buys, packs) = (p(1, "a", ALL), p(2, "b", BUYS), p(3, "c", PACKS));
        for (what, key, yes) in [("buy", "", [true, true, false]), ("price", "", [true, true, false]), ("pack_start", "", [true, true, true]), ("label_cancel", "", [true, false, false]), ("store_unlink", "", [true, false, false]), ("login_begin", "", [true, false, false]), ("crew_keep", "", [true, false, false]),
            ("inbox_now", "", [true, false, false]), ("restore", "", [true, false, false]), ("export", "", [true, false, false]), ("set", "limitEach", [true, false, false]), ("set", "volume", [true, true, true]), ("mockup", "", [true, false, false]), ("something_new", "", [true, false, false])] {
            assert_eq!([&all, &buys, &packs].map(|x| may(true, Some(x), what, key).is_ok()), yes, "{what} {key}");
            assert!(may(false, None, what, key).is_ok());
            assert_eq!(may(true, None, what, key), Err(NOBODY));
        }
        assert!(may(true, None, "crew_in", "").is_ok() && may(true, None, "orders_now", "").is_err());
        // Every name in the lists here is a command.
        for c in FIRST.iter().chain(PACKERS).chain(MONEY) {
            assert!(crate::remote::OPEN.contains(c) || crate::remote::LEFT.contains(c), "{c}");
        }
    }
}
