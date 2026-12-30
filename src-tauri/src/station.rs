//! The packing table: joins the list (pack.rs), the ears and voice (voice.rs), postage (ship.rs) and the
//! helper (helper.rs). Commands are answered at once, and anything slow runs beside them, never in front.

use crate::carriers::{Carrier, Want};
use crate::customs;
use crate::orders::Label;
use crate::pack::{Before, Do, Labels, Mode, Quote, Run, Scan};
use crate::ship::{self, Bought, Kind};
use crate::sound::{Shown, Want as Sounds};
use crate::voice::{Ev, Voice};
use crate::voices::{Places, Secrets, Tone};
use crate::words::{self, Ask, Cmd, Heard};
use crate::{afar, helper, labels, orders, App};
use anyhow::{bail, Result};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::channel;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Clone, Serialize)]
struct Line {
    text: String,
    /// What it led to: done, helper, nothing.
    did: &'static str,
}

#[derive(Default)]
pub struct Station {
    pub run: Mutex<Option<Run>>,
    voice: Mutex<Option<Voice>>,
    saying: Mutex<String>,
    heard: Mutex<VecDeque<Line>>,
    speaking: AtomicBool,
    listening: AtomicBool,
    /// How often somebody turned the voice off, so that one that is still starting doesn't come on after that.
    pub offs: AtomicU64,
    pub starting: AtomicBool,
    thinking: AtomicU64,
    trouble: Mutex<String>,
    quotes: AtomicU64,
    /// The last command word caught while talking, so that the sentence it came in isn't acted on again.
    caught: Mutex<Option<(Cmd, Instant)>>,
    pub phone: Mutex<Option<crate::phone::Link>>,
    /// The number of the last news about the list, and the groups as they were then.
    told: Mutex<(u64, Vec<crate::pack::Stop>)>,
    /// The voice was turned on from a phone, so it goes off again when that phone is gone.
    lent: AtomicBool,
    /// The microphone and the speakers in use, and what is wrong with them.
    mic: Mutex<Shown>,
    out: Mutex<Shown>,
    pub bench: crate::bench::Bench,
}

impl Station {
    pub fn listens(&self) -> bool {
        self.listening.load(SeqCst) && self.voice.lock().unwrap().is_some()
    }
}

fn st(app: &AppHandle) -> tauri::State<'_, App> {
    app.state::<App>()
}

fn setting(s: &App, k: &str) -> String {
    s.with(|d| d.settings()).ok().and_then(|mut v| v.remove(k)).unwrap_or_default()
}

pub fn tone(s: &App) -> Tone {
    let all = s.with(|d| d.settings()).unwrap_or_default();
    let get = |k: &str| all.get(k).map_or("", String::as_str);
    Tone::new(get("voice"), get("speed").parse().unwrap_or(1.05), get("voiceSpare"), get("fishModel"))
}

/// Everything about buyers that an online voice may never hear, from every order there is.
fn secrets(s: &App) -> Secrets {
    hidden(&s.with(|d| d.orders(None)).unwrap_or_default())
}
pub fn hidden(all: &[orders::Order]) -> Secrets {
    let (mut who, mut numbers, mut things) = (vec![], vec![], vec![]);
    let notes: Vec<String> = all.iter().flat_map(crate::pack::own_words).collect();
    for o in all.iter().cloned() {
        numbers.extend([o.no, o.to.zip, o.to.phone]);
        who.extend([o.to.name, o.to.company, o.to.street1, o.to.street2, o.to.city]);
        things.extend(o.lines.into_iter().flat_map(|l| [l.name, l.options, l.place, l.kind]));
    }
    Secrets::new(&who, &numbers, &things).with(notes)
}

/// A switch in Settings, and how it stands when nobody has touched it.
fn on(s: &App, k: &str, usual: bool) -> bool {
    match setting(s, k).as_str() {
        "" => usual,
        v => v != "0",
    }
}

/// How much is read out, 1 to 5. Earlier versions only had a switch for part numbers.
fn words(s: &App) -> u8 {
    match setting(s, "words").parse() {
        Ok(n @ 1..=5) => n,
        _ if setting(s, "readParts") == "1" => 4,
        _ => 3,
    }
}

/// What was said wasn't for anybody, or wasn't understood. With few words it only shows on the screen.
fn puzzled(app: &AppHandle) {
    match words(&st(app)) {
        1 | 2 => show(app),
        3 => speak(app, "I didn't get that."),
        _ => speak(app, "I didn't get that. Ask what can I say to hear the commands."),
    }
}

/// What is read out follows Settings, in the middle of packing too.
pub fn tune(s: &App) {
    let (words, cm, nicks) = (words(s), setting(s, "sizeUnit") == "cm", setting(s, "sayParts") == "nick");
    if let Some(r) = &mut *s.station.run.lock().unwrap() {
        r.words = words;
        r.cm = cm;
        r.by_nick(nicks);
        r.auto = setting(s, "autoNext") == "1";
    }
}

/// Another microphone, other speakers, or how loud they are. Counts right away, in the middle of packing too.
pub fn sounds(app: &AppHandle) {
    let s = st(app);
    let want = Sounds::of(&s.with(|d| d.settings()).unwrap_or_default());
    let voice = s.station.voice.lock().unwrap();
    if let Some(v) = &*voice {
        v.wish(want);
    }
}

/// Another voice or speed, from the next sentence on. What comes next is made again with it.
pub fn retone(app: &AppHandle) {
    let s = st(app);
    if let Some(v) = &*s.station.voice.lock().unwrap() {
        v.retone(tone(&s));
        // Gets a voice ready that wasn't used yet.
        v.warm("OK, next one.", tone(&s));
    }
    warm(app);
}

pub fn chime(s: &App) {
    if !s.station.speaking.load(SeqCst) && on(s, "sounds", true) {
        if let Some(v) = &*s.station.voice.lock().unwrap() {
            v.chime();
        }
    }
}

/// What the packing screens show.
pub fn view(s: &App) -> Value {
    let no = s.station.told.lock().unwrap().0;
    let run = json!(&*s.station.run.lock().unwrap());
    around(s, no, run)
}

/// The list itself with what stands around it. `no` is the number of the news that it belongs to.
fn around(s: &App, no: u64, run: Value) -> Value {
    let p = &s.station;
    json!({
        "no": no,
        "run": run,
        "fresh": p.run.lock().unwrap().as_ref().map(Run::fresh),
        "saying": &*p.saying.lock().unwrap(),
        "heard": &*p.heard.lock().unwrap(),
        "speaking": p.speaking.load(SeqCst),
        "listening": p.listening.load(SeqCst),
        "voice": p.voice.lock().unwrap().is_some(),
        "starting": p.starting.load(SeqCst),
        "thinking": p.thinking.load(SeqCst) % 2 == 1,
        "trouble": &*p.trouble.lock().unwrap(),
        "mic": &*p.mic.lock().unwrap(),
        "speakers": &*p.out.lock().unwrap(),
        "phone": p.phone.lock().unwrap().as_ref().map(|l| l.url.clone()),
    })
}

/// The same for a phone, with nothing in it about who buys.
pub fn phone_view(s: &App) -> Value {
    let p = &s.station;
    let run = p.run.lock().unwrap();
    let left = run.as_ref().map(|r| r.stops.iter().filter(|s| !s.done).map(|s| s.boxes.len()).sum::<usize>());
    json!({
        "at": run.as_ref().map(|r| r.at + 1), "of": run.as_ref().map(|r| r.stops.len()), "left": left,
        "mode": run.as_ref().map(|r| r.mode),
        "now": run.as_ref().and_then(|r| r.now()).map(|s| json!({ "boxes": s.boxes.len(), "things": s.things, "labels": s.labels })),
        "saying": &*p.saying.lock().unwrap(),
    })
}

/// Tells the screens what is new. With thousands of orders the list is long, so only the groups that changed go along,
/// in `some`. A screen that missed one before it asks for everything (`packNews` in ui/board.js).
pub fn show(app: &AppHandle) {
    let s = st(app);
    let mut told = s.station.told.lock().unwrap();
    let (run, some) = match &*s.station.run.lock().unwrap() {
        None => {
            told.1 = vec![];
            (Value::Null, None)
        }
        Some(r) => {
            let new: Vec<usize> = if r.stops.len() == told.1.len() { (0..r.stops.len()).filter(|n| r.stops[*n] != told.1[*n]).collect() } else { vec![] };
            if r.stops.len() != told.1.len() || new.len() > r.stops.len() / 4 + 2 {
                told.1 = r.stops.clone();
                (json!(r), None)
            } else {
                for n in &new {
                    told.1[*n] = r.stops[*n].clone();
                }
                (json!({ "at": r.at, "mode": r.mode, "quote": r.quote, "fast": r.fast }), Some(new.iter().map(|n| json!([n, r.stops[*n]])).collect::<Vec<_>>()))
            }
        }
    };
    told.0 += 1;
    let mut v = around(&s, told.0, run);
    if let Some(l) = some {
        v["some"] = json!(l);
    }
    let _ = app.emit("pack", v);
}

fn said(d: Do) -> Option<String> {
    if let Do::Say(t) = d { Some(t) } else { None }
}

/// Carries out what the list decided, and shows the result.
pub fn carry_out(app: &AppHandle, todo: Vec<Do>) {
    let s = st(app);
    let mut say: Vec<String> = vec![];
    let mut touched = false;
    for d in todo {
        match d {
            Do::Say(t) => say.push(t),
            Do::Hush => {
                if let Some(v) = &*s.station.voice.lock().unwrap() {
                    v.hush();
                }
            }
            Do::Packed(ids, yes) => {
                touched = true;
                let _ = s.with(|d| d.packed(&ids, yes));
            }
            Do::Hold(ids) => {
                touched = true;
                let _ = s.with(|d| d.hold(&ids, true));
            }
            Do::Weigh(key, oz) => {
                let kept = s.with(|d| d.box_kept(&key)).unwrap_or_default();
                let old = kept_box(&s, &key);
                let p = orders::Parcel { ounces: oz, ..old };
                if s.with(|d| d.parcel(&key, &p)).is_ok() {
                    if let Some(r) = &mut *s.station.run.lock().unwrap() {
                        r.weighed(&key, &p);
                        r.remember(Before { key, weight: true, kept });
                    }
                }
                touched = true;
            }
            Do::Rebox { key, id, how, from } => {
                let kept = s.with(|d| d.box_kept(&key)).unwrap_or_default();
                let got = s.with(|d| d.rebox(id, &how, from)).map_err(|e| e.to_string());
                touched |= got.is_ok();
                if let Some(r) = &mut *s.station.run.lock().unwrap() {
                    say.extend(r.reboxed(&key, &how, got, kept).into_iter().filter_map(said));
                }
            }
            Do::PutBack(b, id) => {
                let now = s.with(|d| d.box_back(&b.key, &b.kept).and_then(|()| d.order(id)));
                touched = true;
                if let (Ok(o), Some(r)) = (now, &mut *s.station.run.lock().unwrap()) {
                    say.extend(r.restored(&b, o.parcel.as_ref(), &o.carton).into_iter().filter_map(said));
                }
            }
            Do::Count(parts) => {
                let all = s.with(|d| d.items_shown()).unwrap_or_default();
                say.push(crate::pack::in_stock(&parts.into_iter().map(|(id, name)| (name, all.iter().find(|i| i.id == id).map(|i| i.count))).collect::<Vec<_>>()));
            }
            Do::Reprint(ids) => {
                let app = app.clone();
                std::thread::spawn(move || {
                    if let Err(e) = reprint(&app, &ids, false) {
                        speak(&app, &e.to_string());
                    }
                });
            }
            Do::Compare { key, ids, look, turn } => {
                let app = app.clone();
                std::thread::spawn(move || {
                    let q = price(&app, &ids, false, None);
                    let next = st(&app).station.run.lock().unwrap().as_mut().filter(|r| r.current(turn)).map(|r| r.compared(&key, look, q.map_err(|e| e.to_string()))).unwrap_or_default();
                    carry_out(&app, next);
                });
            }
            Do::Price { key, ids, fast, only, turn } => {
                let app = app.clone();
                std::thread::spawn(move || {
                    let q = price(&app, &ids, fast, only);
                    let next = st(&app).station.run.lock().unwrap().as_mut().filter(|r| r.current(turn)).map(|r| r.priced(&key, q.map_err(|e| e.to_string()))).unwrap_or_default();
                    carry_out(&app, next);
                });
            }
            Do::Buy(q) => {
                let app = app.clone();
                std::thread::spawn(move || {
                    let key = st(&app).station.run.lock().unwrap().as_ref().and_then(|r| r.stops.iter().find(|s| s.boxes.iter().any(|b| Some(b.id) == q.rates.first().map(|r| r.0))).map(|s| s.key.clone())).unwrap_or_default();
                    let (left, why) = buy(&app, &q);
                    let next = st(&app).station.run.lock().unwrap().as_mut().map(|r| r.bought(&key, &q, &left, &why)).unwrap_or_default();
                    carry_out(&app, next);
                });
            }
        }
    }
    if !say.is_empty() {
        speak(app, &say.join(" "));
    } else {
        show(app);
    }
    if touched {
        let _ = app.emit("orders", ());
    }
    warm(app);
}

pub fn speak(app: &AppHandle, text: &str) {
    let s = st(app);
    *s.station.saying.lock().unwrap() = text.to_string();
    if let Some(v) = &*s.station.voice.lock().unwrap() {
        v.say(text, tone(&s));
    }
    show(app);
}

/// Has the next group's words made before they are asked for.
fn warm(app: &AppHandle) {
    let s = st(app);
    let next = {
        let run = s.station.run.lock().unwrap();
        run.as_ref().filter(|r| r.mode == Mode::Going).and_then(|r| {
            let mut r = r.clone();
            r.stops[r.at].labels = Labels::Printed;
            r.command(Cmd::Next).into_iter().find_map(|d| if let Do::Say(t) = d { Some(t) } else { None })
        })
    };
    let Some(t) = next else { return };
    let voice = s.station.voice.lock().unwrap();
    if let Some(v) = &*voice {
        v.warm(&t, tone(&s));
    }
}

/// The box that the group on the table goes in, for when somebody says what it weighs.
fn kept_box(s: &App, key: &str) -> orders::Parcel {
    let known = s.station.run.lock().unwrap().as_ref().and_then(|r| r.stops.iter().find(|s| s.key == key).map(|s| s.parcel.clone().filter(|p| p.long > 0.0).unwrap_or_else(|| s.carton.weighing(0.0))));
    if let Some(p) = known.filter(|p| p.long > 0.0) {
        return p;
    }
    let get = |k: &str, or: f64| setting(s, k).parse().ok().filter(|n| *n > 0.0).unwrap_or(or);
    orders::Parcel { ounces: 0.0, long: get("boxLong", 9.0), wide: get("boxWide", 6.0), high: get("boxHigh", 4.0) }
}

pub fn from(s: &App) -> (orders::Address, String) {
    (serde_json::from_str(&setting(s, "from")).unwrap_or_default(), setting(s, "email"))
}
#[cfg(feature = "alone")]
pub fn from_of(d: &crate::db::Db) -> orders::Address {
    d.settings().ok().and_then(|v| serde_json::from_str(v.get("from")?).ok()).unwrap_or_default()
}

/// Clears up a purchase that was cut off, before anything else is bought for that order.
fn clear_up(app: &AppHandle, id: i64) -> Result<bool> {
    let s = st(app);
    let Some(rate) = s.with(|d| d.unfinished(id))? else { return Ok(false) };
    match ship::look_up(&rate) {
        Bought::Yes(l, png) => {
            keep(app, id, l, &png, &Default::default())?;
            Ok(true)
        }
        Bought::No(_) => {
            s.with(|d| d.not_bought(id))?;
            Ok(false)
        }
        Bought::Unsure => {
            let no = s.with(|d| d.order(id))?.no;
            bail!("I can't tell whether the label for order {no} was already bought. Look at your labels on Shippo, then try again.")
        }
    }
}

pub fn next_quote(s: &App) -> u64 {
    s.station.quotes.fetch_add(1, SeqCst) + 1
}

/// How to pick a price, as Settings say. Until someone picks another one, USPS is preferred.
fn want(s: &App, fast: bool, only: Option<Carrier>) -> Want {
    let all = s.with(|d| d.settings()).unwrap_or_default();
    let prefer = Carrier::of(all.get("prefer").map_or("usps", |v| v));
    Want { fast, prefer, up_to: all.get("preferUpTo").and_then(|v| v.parse().ok()).unwrap_or(50), only, said: only.is_some() || fast && all.get("fast").is_none_or(|v| v != "1") }
}

pub fn price(app: &AppHandle, ids: &[i64], fast: bool, only: Option<Carrier>) -> Result<Quote> {
    crate::crew::may_buy()?;
    let s = st(app);
    let mut have = vec![];
    for id in ids {
        if clear_up(app, *id)? {
            have.push(*id);
        }
    }
    if !have.is_empty() {
        let _ = app.emit("orders", ());
        bail!("{} already had a label from before, so nothing was bought. Look at it under Orders.", if have.len() == 1 { "One of these" } else { "Some of these" });
    }
    let all = s.with(|d| {
        let mut all = d.orders(Some(ids))?;
        d.with_extras(&mut all);
        Ok(all)
    })?;
    if let Some(o) = all.iter().find(|o| o.status != "ready") {
        bail!("Order {} isn't waiting to ship any more.", o.no);
    }
    // With real postage nobody would take these. A practice order is there to show that.
    if let Some(o) = all.iter().find(|o| o.store == "sample" && !o.to.whole()) {
        bail!("Order {} has no full address. Skip it, or put it on hold and ask the buyer.", o.no);
    }
    let id = next_quote(&s);
    let made_up = all.iter().any(|o| o.store == "sample");
    if ship::kind() == Kind::None && !made_up {
        bail!("Connect your postage account first, under Stores.");
    }
    if made_up && ship::kind() != Kind::Test {
        // Sample orders never cost anything, whatever key is in.
        return Ok(Quote { id, practice: true, service: "practice".into(), rates: ids.iter().map(|i| (*i, String::new(), 0)).collect(), ..Default::default() });
    }
    if let Some(e) = all.iter().filter(|o| customs::needs(&o.to)).find_map(|o| customs::form_of(o).err()) {
        bail!(e);
    }
    crate::parcels::check_first(&s, &all).inspect_err(|_| _ = app.emit("orders", ()))?;
    // A box that somebody picked stays, and that is known in there.
    let boxes = if on(&s, "tryBoxes", true) { s.with(|d| d.boxes()).ok() } else { None };
    let mut q = ship::quote(&all, crate::origins::all(&s), &want(&s, fast, only), boxes.as_ref())?;
    q.id = id;
    let get = |k: &str| setting(&s, k).parse::<i64>().unwrap_or(0);
    let (each, day) = (get("limitEach"), get("limitDay"));
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let spent: i64 = s.with(|d| Ok(d.conn.query_row("SELECT COALESCE(SUM(l_cost),0) FROM orders WHERE l_state='bought' AND l_at>=?", [today], |r| r.get(0))?))?;
    q.allowed = each > 0 && !q.missed && q.rates.iter().all(|r| r.2 <= each) && spent + q.total <= day;
    Ok(q)
}

fn keep(app: &AppHandle, id: i64, mut l: Label, png: &[u8], q: &Quote) -> Result<()> {
    let s = st(app);
    if !png.is_empty() {
        let dir = s.dir.join("labels");
        std::fs::create_dir_all(&dir)?;
        l.file = format!("{id}.{}", if png.starts_with(b"%PDF") { "pdf" } else { "png" });
        std::fs::write(dir.join(&l.file), png)?;
    }
    // What was written down when it was bought, which is also there after a crash.
    let o = s.with(|d| d.order(id))?;
    let said = o.label;
    if !l.papers.is_empty() {
        // Lost papers are no reason to lose the label.
        let _ = customs::hand_over(app, &o.no, "Customs papers", &l.papers);
    }
    l.cost = q.rates.iter().find(|r| r.0 == id).map_or(said.cost, |r| r.2);
    if l.service.is_empty() {
        l.service = said.service;
    }
    if l.carrier.is_empty() {
        l.carrier = said.carrier;
    }
    if ship::kind() != Kind::Live {
        l.state = "practice".into();
    }
    s.with(|d| d.labelled(id, &l))
}

/// Buys, prints, and lets the stores know. Gives back the orders that have no label, and why.
pub fn buy(app: &AppHandle, q: &Quote) -> (Vec<i64>, String) {
    let s = st(app);
    // One purchase at a time, so that two presses can never buy the same thing.
    let _one = s.buying.lock().unwrap_or_else(|e| e.into_inner());
    if q.practice {
        for r in &q.rates {
            let _ = s.with(|d| d.goes_in(r.0, None).and_then(|()| d.labelled(r.0, &Label { state: "practice".into(), service: "Practice".into(), ..Default::default() })));
        }
        let ids: Vec<i64> = q.rates.iter().map(|r| r.0).collect();
        let why = reprint(app, &ids, true).err().map(|e| e.to_string()).unwrap_or_default();
        let _ = app.emit("orders", ());
        return if why.is_empty() { (vec![], why) } else { (ids, why) };
    }
    // The key may have changed since the price was read out. Samples never meet a real one.
    let ids: Vec<i64> = q.rates.iter().map(|r| r.0).collect();
    if ship::kind() == Kind::Live && s.with(|d| d.orders(Some(&ids))).is_ok_and(|all| all.iter().any(|o| o.store == "sample")) {
        return (ids, "Those are sample orders, so nothing was bought.".into());
    }
    let (mut left, mut got, mut why) = (vec![], vec![], String::new());
    for some in q.rates.chunks(4) {
        let done: Vec<(i64, Bought)> = std::thread::scope(|t| {
            let all: Vec<_> = some
                .iter()
                .map(|(id, rate, cost)| {
                    let s = &s;
                    let (_, carrier, service) = q.named.iter().find(|n| n.0 == *id).cloned().unwrap_or_default();
                    t.spawn(move || match s.with(|d| d.buying(*id, rate).and_then(|()| d.expects(*id, &carrier, &service, *cost)).and_then(|()| d.goes_in(*id, q.box_of(*id)))) {
                        Err(e) => (*id, Bought::No(e.to_string())),
                        Ok(()) => (*id, ship::buy(rate, &format!("OpenShip order {id}"), s.with(|d| d.order(*id)).is_ok_and(|o| customs::needs(&o.to)))),
                    })
                })
                .collect();
            all.into_iter().zip(some).map(|(t, r)| t.join().unwrap_or((r.0, Bought::Unsure))).collect()
        });
        for (id, b) in done {
            match b {
                Bought::Yes(l, png) => match keep(app, id, l, &png, q) {
                    Ok(()) => got.push(id),
                    Err(e) => {
                        why = format!("A label was bought but couldn't be saved. {e}");
                        left.push(id);
                    }
                },
                Bought::No(e) => {
                    let _ = s.with(|d| d.not_bought(id));
                    (why, _) = (e, left.push(id));
                }
                Bought::Unsure => {
                    why = "Shippo didn't answer, so I'll check before I try again.".into();
                    left.push(id);
                }
            }
        }
    }
    if !got.is_empty() {
        if let Err(e) = reprint(app, &got, true) {
            why = format!("{why} The labels are bought, but they didn't print. {e}").trim().to_string();
            speak(app, &why);
        }
        let app2 = app.clone();
        std::thread::spawn(move || crate::tell_stores(&app2));
    }
    let _ = app.emit("orders", ());
    (left, why)
}

/// The PDF of a label that goes abroad, and nothing for all others.
fn abroad(s: &App, id: i64) -> Result<Option<(String, Vec<u8>)>> {
    let o = s.with(|d| d.order(id))?;
    if o.store == "sample" || !customs::needs(&o.to) || !["bought", "practice"].contains(&o.label.state.as_str()) {
        return Ok(None);
    }
    let file = s.dir.join("labels").join(format!("{id}.pdf"));
    if !file.is_file() {
        let rate: String = s.with(|d| Ok(d.conn.query_row("SELECT l_rate FROM orders WHERE id=?", [id], |r| r.get(0))?))?;
        let Bought::Yes(_, pdf) = ship::look_up(&rate) else { bail!("The label for order {} is bought, but it didn't download. You can print it from Shippo.", o.no) };
        if !pdf.starts_with(b"%PDF") {
            bail!("The label for order {} is bought, but it didn't download. You can print it from Shippo.", o.no);
        }
        std::fs::create_dir_all(s.dir.join("labels"))?;
        std::fs::write(&file, &pdf)?;
    }
    Ok(Some((o.no, std::fs::read(&file)?)))
}

/// The label of each order, ready for paper.
pub fn pages(s: &App, ids: &[i64]) -> Result<Vec<Vec<labels::Op>>> {
    ids.iter()
        .map(|id| {
            let o = s.with(|d| d.order(*id))?;
            let file = s.dir.join("labels").join(if o.label.file.is_empty() { format!("{id}.png") } else { o.label.file.clone() });
            // A sample is drawn here, always. Nobody is asked about it.
            if o.label.state == "practice" && (o.label.file.is_empty() || o.store == "sample" && !file.is_file()) {
                return Ok(labels::practice(&o));
            }
            if o.label.state.is_empty() || o.label.state == "buying" {
                bail!("Order {} has no label yet.", o.no);
            }
            if !file.is_file() {
                // It was bought, but its picture never arrived.
                let rate: String = s.with(|d| Ok(d.conn.query_row("SELECT l_rate FROM orders WHERE id=?", [id], |r| r.get(0))?))?;
                let Bought::Yes(_, png) = ship::look_up(&rate) else { bail!("The label for order {} is bought, but it didn't download. You can print it from Shippo.", o.no) };
                if png.is_empty() {
                    bail!("The label for order {} is bought, but it didn't download. Try again in a minute.", o.no);
                }
                std::fs::create_dir_all(s.dir.join("labels"))?;
                std::fs::write(&file, png)?;
            }
            Ok(labels::shipping(labels::picture(&std::fs::read(&file)?)?))
        })
        .collect()
}

/// The first time, each label comes as often as Settings say, with its packing slip. Another copy is just that.
pub fn reprint(app: &AppHandle, ids: &[i64], first: bool) -> Result<()> {
    let s = st(app);
    if s.with(|d| Ok(d.mockup()))? {
        // In the made-up shop a label only comes out on the screen.
        let _ = app.emit("pretend-print", ids);
        return Ok(());
    }
    // The ones for abroad have pages of their own, and open to be printed from there.
    let mut here = vec![];
    for id in ids {
        match abroad(&s, *id)? {
            Some((no, pdf)) => customs::hand_over(app, &no, "Label", &pdf)?,
            None => here.push(*id),
        }
    }
    let ids = &here[..];
    if ids.is_empty() {
        return Ok(());
    }
    let mut p = pages(&s, ids)?;
    let mut later = vec![];
    if first {
        let look = s.with(|d| crate::slips::looks(d))?;
        let mut slips = vec![];
        if on(&s, "slipToo", false) {
            let all = ids.iter().map(|id| s.with(|d| d.order(*id))).collect::<Result<Vec<_>>>()?;
            // On the label's paper each one comes right behind its label. Full sheets are for the other printer.
            if look.sheet { later = all } else { slips = all.iter().map(|o| crate::slips::slip(o, &look)).collect() }
        }
        p = stack(p, slips, setting(&s, "copies").parse().unwrap_or(1));
    }
    crate::print_ship(app, &p, "Labels")?;
    if later.is_empty() { Ok(()) } else { crate::slips::print(app, &later) }
}

/// Each label as many times as wanted, and then its slip, which can have several pages.
fn stack<T: Clone>(labels: Vec<T>, slips: Vec<Vec<T>>, copies: usize) -> Vec<T> {
    let mut slips = slips.into_iter();
    labels.into_iter().flat_map(|l| std::iter::repeat_n(l, copies.clamp(1, 5)).chain(slips.next().unwrap_or_default()).collect::<Vec<_>>()).collect()
}

/// Takes in again which words were switched off, and what the saved boxes are called.
pub fn learn(s: &App) {
    words::know_boxes(s.with(|d| Ok(d.boxes_saved())).unwrap_or_default().into_iter().map(|b| b.name).filter(|n| !n.trim().is_empty()).collect());
    words::silence(&setting(s, "wordsOff"));
}

/// Starts packing with these orders, or with everything that is ready.
pub fn start(app: &AppHandle, ids: Option<Vec<i64>>) -> Result<()> {
    let s = st(app);
    let all = s.with(|d| if ids.is_some() { d.orders(ids.as_deref()) } else { d.orders_shown() })?;
    let mut run = Run::sorted(&all, &setting(&s, "packOrder"));
    run.whole = ids.is_none();
    run.knows(s.with(|d| d.on_table(&[]))?.iter().map(|o| o.id));
    run.fast = setting(&s, "fast") == "1";
    run.words = words(&s);
    run.cm = setting(&s, "sizeUnit") == "cm";
    run.by_nick(setting(&s, "sayParts") == "nick");
    run.auto = setting(&s, "autoNext") == "1";
    let first = run.start();
    let hidden = secrets(&s);
    if let Some(v) = &*s.station.voice.lock().unwrap() {
        v.names(&run.hot());
        v.secrets(hidden);
    }
    *s.station.run.lock().unwrap() = Some(run);
    s.station.heard.lock().unwrap().clear();
    carry_out(app, first);
    Ok(())
}

/// Orders came in, were cancelled, or were changed under Orders. The list on the table takes note.
pub fn arrived(app: &AppHandle) {
    let s = st(app);
    let Some(ids) = s.station.run.lock().unwrap().as_ref().map(Run::ids) else { return };
    let Ok(mut all) = s.with(|d| d.on_table(&ids)) else { return };
    // Orders from the other side of Mockup mode aren't news.
    let made_up = s.with(|d| Ok(d.mockup())).unwrap_or_default();
    all.retain(|o| (o.store == "sample") == made_up);
    let hidden = s.station.voice.lock().unwrap().is_some().then(|| secrets(&s));
    let (next, hot) = match &mut *s.station.run.lock().unwrap() {
        Some(r) => (r.arrived(&all), r.hot()),
        None => return,
    };
    if let (Some(v), Some(h)) = (&*s.station.voice.lock().unwrap(), hidden) {
        // New buyers are kept from online voices before anything is said about them.
        v.secrets(h);
        v.names(&hot);
    }
    let said = next.iter().any(|d| matches!(d, Do::Say(_)));
    carry_out(app, next);
    // Never in the middle of a sentence. When it ends, voice_on asks again.
    if !said && !s.station.speaking.load(SeqCst) {
        tell_news(app);
    }
}

/// A note was written for a part or an order. The group on the table shows it right away.
pub fn noted(app: &AppHandle) {
    if st(app).station.run.lock().unwrap().is_some() {
        arrived(app);
        show(app);
    }
}

fn tell_news(app: &AppHandle) {
    let news = st(app).station.run.lock().unwrap().as_mut().and_then(Run::news);
    if let Some(t) = news {
        speak(app, &t);
    }
}

pub fn end(app: &AppHandle) {
    let s = st(app);
    *s.station.run.lock().unwrap() = None;
    if let Some(v) = &*s.station.voice.lock().unwrap() {
        v.hush();
    }
    s.station.saying.lock().unwrap().clear();
    show(app);
}

pub fn command(app: &AppHandle, c: Cmd) {
    let s = st(app);
    // An answer that is still on its way from the helper is no longer wanted.
    let n = s.station.thinking.load(SeqCst);
    if n % 2 == 1 {
        let _ = s.station.thinking.compare_exchange(n, n + 1, SeqCst, SeqCst);
    }
    let next = s.station.run.lock().unwrap().as_mut().map(|r| r.command(c)).unwrap_or_default();
    carry_out(app, next);
}

pub fn jump(app: &AppHandle, to: usize) {
    let next = st(app).station.run.lock().unwrap().as_mut().map(|r| r.jump(to)).unwrap_or_default();
    carry_out(app, next);
}

pub fn scanned(app: &AppHandle, what: Scan, item: i64) {
    let s = st(app);
    // A second scan cuts off what is still being said about the first.
    if let Some(v) = &*s.station.voice.lock().unwrap() {
        v.hush();
    }
    // For a serial number it is the order that it was noted for.
    let name = match what {
        Scan::Noted => s.with(|d| d.order(item)).map(|o| o.to.name).unwrap_or_default(),
        _ => s.with(|d| d.items_shown()).ok().and_then(|v| v.into_iter().find(|i| i.id == item)).map(|i| i.name).unwrap_or_default(),
    };
    let next = s.station.run.lock().unwrap().as_ref().map(|r| r.scanned(what, &name)).unwrap_or_default();
    carry_out(app, next);
}

fn ask(app: &AppHandle, a: &Ask) {
    let next = st(app).station.run.lock().unwrap().as_mut().map(|r| r.ask(a)).unwrap_or_default();
    carry_out(app, next);
}

fn note(app: &AppHandle, text: &str, did: &'static str) {
    let s = st(app);
    let mut h = s.station.heard.lock().unwrap();
    h.push_front(Line { text: text.into(), did });
    h.truncate(6);
}

/// Something that was said, or typed in its place.
pub fn heard(app: &AppHandle, text: &str, keys: &[String], secs: f32, over: &str) {
    let s = st(app);
    let text = if over.is_empty() { text.to_string() } else { words::without_echo(text, over) };
    if words::plain(&text).is_empty() && keys.is_empty() {
        return;
    }
    let (names, paused) = match &*s.station.run.lock().unwrap() {
        Some(r) => (r.names(), r.mode == Mode::Paused),
        None => return,
    };
    // Echo leaves stray words behind, so while the app talks only what was written down counts.
    let keys = if over.is_empty() { keys } else { &[] };
    let means = if paused && words::wakes(&text, keys) { Heard::Do(Cmd::Continue) } else { words::decide(&text, keys, secs, &names) };
    match means {
        Heard::Do(c) => {
            // "Pause", caught a moment ago by the quick listener, isn't a second pause.
            if s.station.caught.lock().unwrap().take_if(|k| k.0 == c && k.1.elapsed().as_secs_f32() < 4.0).is_some() {
                return;
            }
            note(app, if text.is_empty() { &keys[0] } else { &text }, "done");
            if over.is_empty() && (!paused || c == Cmd::Continue) {
                chime(&s);
            }
            obey(app, c);
        }
        _ if paused => {}
        Heard::Ask(a) => {
            note(app, &text, "done");
            if over.is_empty() {
                chime(&s);
            }
            if by_phone(&s) { far(app, |r| r.ask(&a)) } else { ask(app, &a) }
        }
        Heard::Free(t) if helper::state().is_some() && setting(&s, "helperOff") != "1" => {
            note(app, &text, "helper");
            think(app, t);
        }
        Heard::Free(_) => {
            note(app, &text, "nothing");
            puzzled(app);
        }
        Heard::Nothing => {
            note(app, &text, "nothing");
            show(app);
        }
    }
}

/// Was that said into a phone? Then it can't pay, unless somebody allowed that in Settings here.
fn by_phone(s: &App) -> bool {
    afar::lately() && setting(s, "phonePays") != "1"
}

/// Carries out what somebody said.
fn obey(app: &AppHandle, c: Cmd) {
    if !by_phone(&st(app)) {
        return command(app, c);
    }
    if c == Cmd::Buy {
        return speak(app, "Press Buy on the computer.");
    }
    far(app, |r| r.command(c));
}

/// Is there a voice that a phone can lend its microphone to?
pub fn voice_here(app: &AppHandle) -> bool {
    let s = st(app);
    s.station.starting.load(SeqCst) || s.station.voice.lock().unwrap().is_some()
}

/// A phone lends its microphone and speaker, or takes them back.
pub fn phone_voice(app: &AppHandle, who: String, name: String, on: bool) -> std::result::Result<(), String> {
    let s = st(app);
    let back = |app: &AppHandle| if st(app).station.lent.swap(false, SeqCst) { voice_off(app) };
    if !on {
        afar::end(Some(&who));
        back(app);
        return Ok(());
    }
    if !crate::voice::ready(&Places::of(&s.dir).files) {
        return Err("Get the voice files on the PC first. They are on its Pack page.".into());
    }
    if !s.station.listens() {
        crate::say(voice_on(app, true))?;
        s.station.lent.store(true, SeqCst);
    }
    afar::begin(&who, &name);
    let app = app.clone();
    std::thread::spawn(move || {
        // Whoever is busy with sound sees the phone at once.
        crate::sound::now(Duration::ZERO);
        let mut gone = 0;
        while afar::is(&who) {
            std::thread::sleep(Duration::from_secs(1));
            gone = if afar::here() { 0 } else { gone + 1 };
            if gone > 4 {
                afar::end(Some(&who));
                back(&app);
            }
        }
    });
    Ok(())
}

/// Asks the helper beside everything else. Commands go on working, and one of them makes its answer moot.
fn think(app: &AppHandle, said: String) {
    let s = st(app);
    let Some(about) = s.station.run.lock().unwrap().as_ref().map(helper::context) else { return };
    let mine = {
        // Odd means that an answer is on its way.
        let n = s.station.thinking.load(SeqCst);
        let n = if n % 2 == 1 { n + 2 } else { n + 1 };
        s.station.thinking.store(n, SeqCst);
        n
    };
    show(app);
    let app = app.clone();
    std::thread::spawn(move || {
        let r = helper::think(&said, &about);
        let s = st(&app);
        if s.station.thinking.compare_exchange(mine, mine + 1, SeqCst, SeqCst).is_err() {
            return;
        }
        match r {
            Ok(helper::Reply::Say(t)) => speak(&app, &t),
            Ok(helper::Reply::Ask(a)) => if by_phone(&s) { far(&app, |r| r.ask(&a)) } else { ask(&app, &a) },
            Ok(helper::Reply::Do(c)) => obey(&app, c),
            Ok(helper::Reply::Nothing) => show(&app),
            Err(e) => {
                *s.station.trouble.lock().unwrap() = e.to_string();
                show(&app);
            }
        }
    });
}

/// Turns the voice on, with or without listening.
pub fn voice_on(app: &AppHandle, listen: bool) -> Result<()> {
    let s = st(app);
    let _one = s.voicing.lock().unwrap_or_else(|e| e.into_inner());
    voice_off(app);
    s.station.starting.store(true, SeqCst);
    let offs = s.station.offs.load(SeqCst);
    show(app);
    let (tell, news) = channel();
    let made = Voice::start(Places::of(&s.dir), &tone(&s), Sounds::of(&s.with(|d| d.settings()).unwrap_or_default()), listen, tell);
    s.station.starting.store(false, SeqCst);
    let v = made.inspect_err(|_| show(app))?;
    if s.station.offs.load(SeqCst) != offs {
        drop(v);
        show(app);
        return Ok(());
    }
    v.secrets(secrets(&s));
    if let Some(r) = &*s.station.run.lock().unwrap() {
        v.names(&r.hot());
    }
    *s.station.voice.lock().unwrap() = Some(v);
    s.station.listening.store(listen, SeqCst);
    s.station.trouble.lock().unwrap().clear();
    show(app);
    let app = app.clone();
    std::thread::spawn(move || {
        for e in news {
            let s = st(&app);
            match e {
                Ev::Level(l) => {
                    let _ = app.emit("level", l);
                }
                Ev::Speaking(on) => {
                    s.station.speaking.store(on, SeqCst);
                    show(&app);
                    if !on {
                        // It also goes quiet for an instant between two sentences, and the second one comes first.
                        let app = app.clone();
                        std::thread::spawn(move || {
                            std::thread::sleep(std::time::Duration::from_millis(400));
                            if !st(&app).station.speaking.load(SeqCst) {
                                tell_news(&app);
                            }
                        });
                    }
                }
                Ev::Trouble(t) => {
                    *s.station.trouble.lock().unwrap() = t;
                    s.station.listening.store(false, SeqCst);
                    show(&app);
                }
                Ev::Notice(t) => {
                    *s.station.trouble.lock().unwrap() = t;
                    show(&app);
                }
                Ev::Mic(m) => {
                    *s.station.mic.lock().unwrap() = m;
                    show(&app);
                }
                Ev::Speaker(o) => {
                    *s.station.out.lock().unwrap() = o;
                    show(&app);
                }
                // Someone is trying things out, and nothing may come of it.
                Ev::Key(_) if s.station.bench.busy() => {}
                Ev::Key(k) => {
                    if let Some(c) = words::command(&k) {
                        *s.station.caught.lock().unwrap() = Some((c, Instant::now()));
                        note(&app, &k, "done");
                        obey(&app, c);
                    }
                }
                Ev::Heard { text, keys, secs, over, ended } => {
                    if !crate::bench::takes(&app, &text, &keys, secs, &over, ended) {
                        heard(&app, &text, &keys, secs, &over);
                    }
                }
            }
        }
    });
    Ok(())
}

/// Off because somebody said so, also when it is only just starting.
pub fn silence(app: &AppHandle) {
    st(app).station.offs.fetch_add(1, SeqCst);
    voice_off(app);
}

pub fn voice_off(app: &AppHandle) {
    let s = st(app);
    *s.station.voice.lock().unwrap() = None;
    s.station.listening.store(false, SeqCst);
    s.station.speaking.store(false, SeqCst);
    *s.station.mic.lock().unwrap() = Shown::default();
    *s.station.out.lock().unwrap() = Shown::default();
    show(app);
}

/// Reads out a sentence with the picked voice, on the picked speakers.
pub fn say_here(app: &AppHandle, text: &str) -> Result<()> {
    let s = st(app);
    if s.station.voice.lock().unwrap().is_none() {
        voice_on(app, false)?;
    }
    if let Some(v) = &*s.station.voice.lock().unwrap() {
        v.say(text, tone(&s));
    }
    Ok(())
}

/// Says something with a voice. For an online one, gives back how many thousandths of a second it took to begin.
pub fn try_voice(app: &AppHandle, voice: &str) -> Result<Option<u64>> {
    let s = st(app);
    if s.station.voice.lock().unwrap().is_none() {
        voice_on(app, false)?;
    }
    let tone = Tone { voice: crate::voices::known(voice), ..tone(&s) };
    let booth = s.station.voice.lock().unwrap().as_ref().map(|v| {
        v.forgive();
        v.booth()
    });
    let took = booth.map(|b| b.fetch(crate::voice::sentences(crate::voices::SAMPLE), &tone)).transpose()?.flatten();
    if let Some(v) = &*s.station.voice.lock().unwrap() {
        v.say(crate::voices::SAMPLE, tone);
    }
    Ok(took.map(|d| d.as_millis() as u64))
}

/// A key or a voice changed, so what was wrong before says nothing any more.
pub fn forgive(app: &AppHandle) {
    let s = st(app);
    if let Some(v) = &*s.station.voice.lock().unwrap() {
        v.forgive();
        s.station.trouble.lock().unwrap().clear();
    }
    retone(app);
    show(app);
}

/// Starts over with an online service: nothing that it said is kept.
pub fn forget_said(app: &AppHandle, service: &str) {
    let s = st(app);
    crate::voices::clear_said(&Places::of(&s.dir), service);
    if let Some(v) = &*s.station.voice.lock().unwrap() {
        v.booth().forget(service);
    };
}

/// Tests Fish Audio line by line, and shows each line as soon as it is known. The last one is that it can be heard.
pub fn check_fish(app: &AppHandle, voice: &str) -> Vec<crate::online::Step> {
    use crate::online::{check, Step, TEST};
    let s = st(app);
    let base = tone(&s);
    let mut all = vec![];
    let mut add = |x: Step| {
        let _ = app.emit("checked", &x);
        all.push(x);
    };
    if let Some((id, sound)) = check(voice.strip_prefix("fish:").unwrap_or(""), &base.model, &mut add) {
        let what = "Your speakers";
        let t = Tone { voice: format!("fish:{id}"), ..base };
        add(match played(app, TEST, t, &sound) {
            Ok(()) => Step::new(what, "yes", "It was played. If you didn't hear it, pick other speakers below."),
            Err(e) => Step::new(what, "no", e.to_string()),
        });
    }
    all
}
fn played(app: &AppHandle, text: &str, t: Tone, sound: &[f32]) -> Result<()> {
    let s = st(app);
    if s.station.voice.lock().unwrap().is_none() {
        voice_on(app, false)?;
    }
    let end = Instant::now() + std::time::Duration::from_secs(15);
    let wait = |want: bool| {
        while s.station.speaking.load(SeqCst) != want {
            if Instant::now() > end {
                return false;
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        true
    };
    // Whatever is being said stops first. Then the sentence has to begin, and come to its end.
    if let Some(v) = &*s.station.voice.lock().unwrap() {
        v.hush();
    }
    wait(false);
    if let Some(v) = &*s.station.voice.lock().unwrap() {
        v.forgive();
        v.booth().take(text, &t, sound);
        v.say(text, t);
    }
    s.station.trouble.lock().unwrap().clear();
    if !(wait(true) && wait(false)) {
        anyhow::bail!("The sound is here, but your speakers don't play it. Pick other ones below, and test those.");
    }
    show(app);
    Ok(())
}

/// Something asked for from another device. It can do everything here except pay, also when Settings allow
/// buying without asking.
pub fn far(app: &AppHandle, f: impl FnOnce(&mut Run) -> Vec<Do>) {
    let s = st(app);
    let n = s.station.thinking.load(SeqCst);
    if n % 2 == 1 {
        let _ = s.station.thinking.compare_exchange(n, n + 1, SeqCst, SeqCst);
    }
    let next = s.station.run.lock().unwrap().as_mut().map(|r| {
        r.far = true;
        let next = f(r);
        r.far = false;
        next
    });
    carry_out(app, next.unwrap_or_default());
}

fn waits(app: &AppHandle) -> bool {
    st(app).station.run.lock().unwrap().as_ref().is_some_and(|r| r.mode == Mode::Paused)
}

/// The same as typing it here, without the helper. False when it would pay.
pub fn far_typed(app: &AppHandle, text: &str) -> bool {
    let Some(names) = st(app).station.run.lock().unwrap().as_ref().map(|r| r.names()) else { return true };
    let paused = waits(app);
    let heard = if paused && words::wakes(text, &[]) { Heard::Do(Cmd::Continue) } else { words::decide(text, &[], 9.0, &names) };
    if heard == Heard::Do(Cmd::Buy) {
        return false;
    }
    note(app, text, if matches!(heard, Heard::Do(_) | Heard::Ask(_)) { "done" } else { "nothing" });
    match heard {
        Heard::Do(c) => far(app, |r| r.command(c)),
        Heard::Ask(a) => far(app, |r| r.ask(&a)),
        Heard::Free(_) => puzzled(app),
        Heard::Nothing => show(app),
    }
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn labels_come_with_copies_and_slips() {
        use super::stack;
        assert_eq!(stack(vec!["a", "b"], vec![], 1), ["a", "b"]);
        assert_eq!(stack(vec!["a", "b"], vec![vec!["sa", "sc"], vec!["sb"]], 2), ["a", "a", "sa", "sc", "b", "b", "sb"]);
        assert_eq!(stack(vec!["a"], vec![], 0), ["a"]);
        assert_eq!(stack(vec!["a"], vec![], 99).len(), 5);
    }
}
