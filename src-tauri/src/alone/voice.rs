//! On a phone that runs the shop by itself, the phone's own speech services talk and listen. This has the same
//! shape as voice.rs on the PC, so station.rs doesn't notice: what is said goes to the screen, which lets the phone
//! say it (Own.java), and what the phone hears comes back through `told`.
use crate::{alone, words};
use crate::sound::Want;
use crate::voices::{Booth, Places, Secrets, Tone};
use anyhow::{bail, Result};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub fn home(dir: &Path) -> PathBuf {
    dir.join("voice")
}
pub fn ready(_: &Path) -> bool {
    true
}
pub fn lighter(_: &Path) -> Result<()> {
    Ok(())
}
pub fn megabytes(_: &Path) -> u64 {
    0
}
pub fn extra(_: &Path) -> (bool, u64) {
    (false, 0)
}
pub fn fetch(_: &Path, _: &AtomicBool, _: impl FnMut(u64, u64)) -> Result<()> {
    Ok(())
}
pub fn fetch_extra(_: &Path, _: &AtomicBool, _: impl FnMut(u64, u64)) -> Result<()> {
    bail!("Other voices need a PC.")
}
pub fn sentences(s: &str) -> Vec<String> {
    vec![s.into()]
}

pub fn tone(_: u64) -> Vec<f32> {
    vec![]
}

#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq)]
pub enum Ev {
    Heard { text: String, keys: Vec<String>, secs: f32, over: String, ended: Instant },
    Key(String),
    Level(f32),
    Speaking(bool),
    Trouble(String),
    Notice(String),
    Mic(crate::sound::Shown),
    Speaker(crate::sound::Shown),
}

/// Where the phone's answers go while the voice is on, and which sentence it is saying.
static OUT: Mutex<Option<Sender<Ev>>> = Mutex::new(None);
static TURN: AtomicU64 = AtomicU64::new(0);

pub struct Voice;

impl Voice {
    pub fn start(_: Places, _: &Tone, _: Want, listen: bool, out: Sender<Ev>) -> Result<Voice> {
        *OUT.lock().unwrap_or_else(|e| e.into_inner()) = Some(out);
        alone::tell("own-on", json!({ "listen": listen }));
        Ok(Voice)
    }
    pub fn say(&self, text: &str, tone: Tone) {
        let n = TURN.fetch_add(1, SeqCst) + 1;
        send(Ev::Speaking(true));
        alone::tell("own-say", json!({ "text": crate::aloud::spoken(text), "speed": tone.speed, "n": n }));
    }
    pub fn chime(&self) {
        alone::tell("own-chime", Value::Null);
    }
    pub fn warm(&self, _: &str, _: Tone) {}
    pub fn hush(&self) -> u64 {
        let n = TURN.fetch_add(1, SeqCst) + 1;
        alone::tell("own-hush", Value::Null);
        send(Ev::Speaking(false));
        n
    }
    pub fn wish(&self, _: Want) {}
    pub fn retone(&self, _: Tone) {}
    pub fn secrets(&self, _: Secrets) {}
    pub fn booth(&self) -> Arc<Booth> {
        Arc::new(Booth)
    }
    pub fn forgive(&self) {}
    pub fn names(&self, _: &[String]) {}
}
impl Drop for Voice {
    fn drop(&mut self) {
        *OUT.lock().unwrap_or_else(|e| e.into_inner()) = None;
        alone::tell("own-off", Value::Null);
    }
}

fn send(e: Ev) {
    if let Some(o) = &*OUT.lock().unwrap_or_else(|e| e.into_inner()) {
        let _ = o.send(e);
    }
}

/// What the phone says about its voice and its ears.
pub fn told(v: &Value) {
    if let Some(l) = v["level"].as_f64() {
        send(Ev::Level(l as f32));
    } else if let Some(n) = v["said"].as_u64() {
        if n == TURN.load(SeqCst) {
            send(Ev::Speaking(false));
        }
    } else if let Some(all) = v["heard"].as_array() {
        // The phone gives several guesses, the likeliest first. One that is a command counts before that.
        let all: Vec<&str> = all.iter().filter_map(Value::as_str).collect();
        let best = all.iter().find(|t| words::command(t).is_some()).or_else(|| all.iter().find(|t| matches!(words::understand(t, &[]), words::Heard::Do(_) | words::Heard::Ask(_)))).or(all.first());
        if let Some(t) = best {
            send(Ev::Heard { text: t.to_string(), keys: vec![], secs: 0.0, over: String::new(), ended: Instant::now() });
        }
    } else if let Some(why) = v["stuck"].as_str() {
        send(Ev::Trouble(why.into()));
    }
}
