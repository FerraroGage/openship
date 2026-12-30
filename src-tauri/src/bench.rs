//! What Settings and the first setup need to try out microphones, speakers, the voice and the label printer.
//! Nothing here touches an order.

use crate::orders::{Address, Line, Order};
use crate::sound::{self, Dev, Found, Want};
use crate::voice::{self, tone};
use crate::words::{self, Ask, Cmd, Heard};
use crate::{helper, labels, print_ship, say, station, App, Out};
use serde::Serialize;
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Default)]
pub struct Bench {
    /// While this is ahead, what is heard is only shown. The screen asks again every few seconds, so that it ends
    /// by itself when the screen is gone.
    until: Mutex<Option<Instant>>,
    /// The voice was off before, so it goes off again.
    mine: AtomicBool,
    /// The same for the level bars.
    bars: Mutex<Option<Instant>>,
    drawing: AtomicBool,
    finding: AtomicBool,
}

const STAY: Duration = Duration::from_secs(8);

fn ahead(t: &Mutex<Option<Instant>>) -> bool {
    t.lock().unwrap().is_some_and(|u| u > Instant::now())
}

impl Bench {
    /// Someone is trying things out, so nothing that is said may reach the orders.
    pub fn busy(&self) -> bool {
        self.finding.load(SeqCst) || ahead(&self.until)
    }
}

fn wishes(s: &App) -> Want {
    Want::of(&s.with(|d| d.settings()).unwrap_or_default())
}

#[derive(Serialize)]
pub struct Sounds {
    mics: Vec<Dev>,
    speakers: Vec<Dev>,
}

/// What is plugged in. With `watch`, the level of every microphone comes along as "mics" until nobody asks any more.
#[tauri::command(async)]
pub fn sound_now(app: AppHandle, s: State<App>, watch: bool) -> Sounds {
    let b = &s.station.bench;
    *b.bars.lock().unwrap() = watch.then(|| Instant::now() + STAY);
    if watch && !b.drawing.swap(true, SeqCst) {
        let app = app.clone();
        std::thread::spawn(move || {
            let s = app.state::<App>();
            let b = &s.station.bench;
            sound::bars(false, || !ahead(&b.bars) || b.finding.load(SeqCst), |all| _ = app.emit("mics", all));
            b.drawing.store(false, SeqCst);
        });
    }
    let all = sound::now(Duration::from_secs(1));
    Sounds { mics: all.0.clone(), speakers: all.1.clone() }
}

/// Listens with every microphone while someone speaks. The answer is kept, so that the next best is known when the
/// best one is gone.
#[tauri::command(async)]
pub fn mic_find(app: AppHandle, s: State<App>) -> Out<Found> {
    let b = &s.station.bench;
    if b.finding.swap(true, SeqCst) {
        return Err("It is already listening.".into());
    }
    let f = sound::search(&voice::home(&s.dir), Duration::from_secs(9), |all| _ = app.emit("mics", all));
    b.finding.store(false, SeqCst);
    let rank: Vec<(&str, f32)> = f.all.iter().filter(|e| e.points > 0.0).map(|e| (e.id.as_str(), e.voice)).collect();
    if !rank.is_empty() {
        say(s.with(|d| d.set("micRank", &json!(rank).to_string())))?;
        station::sounds(&app);
    }
    Ok(f)
}

/// Lets the picked speakers be heard: a sentence, or a few tones while there are no voice files.
#[tauri::command(async)]
pub fn speaker_test(app: AppHandle, s: State<App>) -> Out<()> {
    if voice::ready(&voice::home(&s.dir)) {
        say(station::say_here(&app, "This is what you will hear while you pack."))
    } else {
        say(sound::beep(&wishes(&s), &tone(sound::RATE as u64)))
    }
}

/// Turns "Try it out" on or off. The voice listens meanwhile, also when it was off.
#[tauri::command(async)]
pub fn bench(app: AppHandle, s: State<App>, on: bool) -> Out<()> {
    let b = &s.station.bench;
    if !on {
        done(&app);
        return Ok(());
    }
    let was = b.until.lock().unwrap().replace(Instant::now() + STAY).is_some();
    if was || s.station.listens() {
        if !was {
            b.mine.store(false, SeqCst);
            watch(&app);
        }
        return Ok(());
    }
    b.mine.store(true, SeqCst);
    // Starting takes a few seconds, and nobody may think meanwhile that the screen is gone.
    *b.until.lock().unwrap() = Some(Instant::now() + Duration::from_secs(120));
    if let Err(e) = station::voice_on(&app, true) {
        *b.until.lock().unwrap() = None;
        return Err(e.to_string());
    }
    let mut until = b.until.lock().unwrap();
    if until.is_none() {
        // Someone left before it was ready.
        drop(until);
        b.mine.store(false, SeqCst);
        station::voice_off(&app);
        return Ok(());
    }
    *until = Some(Instant::now() + STAY);
    drop(until);
    watch(&app);
    Ok(())
}

fn watch(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        while ahead(&app.state::<App>().station.bench.until) {
            std::thread::sleep(Duration::from_millis(500));
        }
        done(&app);
    });
}

fn done(app: &AppHandle) {
    let s = app.state::<App>();
    let b = &s.station.bench;
    // Whoever takes the time out also puts the voice back, so that this happens once.
    if b.until.lock().unwrap().take().is_some() && !s.station.starting.load(SeqCst) && b.mine.swap(false, SeqCst) {
        station::voice_off(app);
    }
}

/// What the app takes a sentence for, in words for the screen. The second part is whether it would do something.
fn means(text: &str, keys: &[String], secs: f32) -> (String, bool) {
    let what = match words::decide(text, keys, secs, &[]) {
        Heard::Do(c) => match c {
            Cmd::Print => "Print the labels",
            Cmd::Buy => "Buy the labels. That only works right after a price was read out",
            Cmd::Cancel => "Cancel",
            Cmd::Next => "Packed, on to the next one",
            Cmd::Skip => "Skip this one",
            Cmd::Pause => "Pause",
            Cmd::Continue => "Keep going",
            Cmd::Back => "Go back",
            Cmd::Repeat => "Say it again",
            Cmd::Undo => "Take the last change back, or go back",
            Cmd::Add => "Add the new orders",
            Cmd::Later => "Leave the new orders for later",
        }
        .into(),
        Heard::Ask(a) => match a {
            Ask::HowMany => "A question: how many are left".into(),
            Ask::Ounces(n) => format!("The box weighs {} ounces", (n * 100.0).round() / 100.0),
            Ask::Grams(n) => format!("The box weighs {} grams", n.round()),
            Ask::Size([a, b, c], _) => format!("The box is {a} by {b} by {c}"),
            Ask::Sides => "The size of the box, with a side missing".into(),
            Ask::Carton(n) => format!("Use the box called {n}"),
            Ask::Bigger => "Use a bigger box".into(),
            Ask::Smaller => "Use a smaller box".into(),
            Ask::Usual => "Back to the usual box".into(),
            Ask::PutBack => "Take the last change back".into(),
            Ask::Again => "Print it again".into(),
            Ask::Price => "A question: what it costs to send".into(),
            Ask::Find(x) | Ask::Part(x) => format!("A question: where is {x}"),
            Ask::Order(x) => format!("A question about order {x}"),
            Ask::Hold => "Put this one on hold".into(),
            _ => "A question about packing".into(),
        },
        Heard::Free(_) if helper::state().is_some() => return ("Not a command. The helper would be asked".into(), false),
        Heard::Free(_) | Heard::Nothing => return ("Not a command, so nothing happens".into(), false),
    };
    (what, true)
}

/// Shows what was heard instead of doing it. False when nobody is trying things out.
pub fn takes(app: &AppHandle, text: &str, keys: &[String], secs: f32, over: &str, ended: Instant) -> bool {
    let s = app.state::<App>();
    let b = &s.station.bench;
    if !b.busy() {
        return false;
    }
    let text = if over.is_empty() { text.to_string() } else { words::without_echo(text, over) };
    if !ahead(&b.until) || words::plain(&text).is_empty() && keys.is_empty() {
        return true;
    }
    let (what, did) = means(&text, keys, secs);
    if did {
        station::chime(&s);
    }
    let _ = app.emit("bench", json!({ "text": if text.is_empty() { &keys[0] } else { &text }, "means": what, "did": did, "ms": ended.elapsed().as_millis() as u64, "secs": secs }));
    true
}

/// One practice label, to see whether the printer takes it.
#[tauri::command(async)]
pub fn test_page(app: AppHandle, s: State<App>) -> Out<()> {
    let (from, _) = station::from(&s);
    let to = Address { name: if from.name.is_empty() { "Your shop".into() } else { from.name }, street1: "This is a test page".into(), city: "It should fill".into(), state: "4 × 6 in".into(), ..Default::default() };
    let o = Order { no: "TEST".into(), to, lines: vec![Line { name: "Test page".into(), count: 1, ..Default::default() }], ..Default::default() };
    say(print_ship(&app, &[labels::practice(&o)], "Test page"))
}

#[cfg(test)]
mod tests {
    use super::means;

    #[test]
    fn says_what_a_sentence_would_do() {
        let m = |t: &str| means(t, &[], 1.5);
        assert_eq!(m("Print labels."), ("Print the labels".into(), true));
        assert!(m("Pay for the labels").0.contains("only works right after a price"));
        assert_eq!(m("It weighs twelve ounces").0, "The box weighs 12 ounces");
        assert!(m("How many are left?").1);
        assert!(!m("Did you skip lunch today?").1);
    }
}
