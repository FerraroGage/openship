//! Microphones and speakers: which there are, which one counts, and what to do when it goes away.
//!
//! A device is remembered by the id that the system gives it, and by its name when that id is gone, for example after
//! it was plugged in somewhere else. A locked microphone is the only one that is ever used. Otherwise the app moves
//! on when the picked one is gone or gives no sound at all, says so, and goes back when it is there again.

use crate::afar::{self, PHONE};
use crate::voice::resample;
use anyhow::{bail, Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde::Serialize;
use sherpa_onnx::*;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How many samples a second the words have on their way to the speakers. Each speaker gets them at its own speed.
pub const RATE: i32 = 48000;

#[derive(Clone, Debug, PartialEq, Default, Serialize)]
pub struct Dev {
    pub id: String,
    pub name: String,
    /// The one that Windows uses when nobody picks.
    pub usual: bool,
    /// It records what the computer plays, so it would only hear the app itself.
    pub own: bool,
    /// Turning it on makes a Bluetooth headset sound like a phone call, so that isn't done unasked.
    pub call: bool,
}

pub type All = (Vec<Dev>, Vec<Dev>);

// What there is

/// Test builds can pretend. OPENSHIP_MIC is a folder: wav files that land in it are heard once. With folders in it,
/// each of those is a microphone of its own, and OPENSHIP_SPEAKER works the same way with files to play into.
/// A folder whose name begins with a dot is unplugged. In a microphone's folder, `level` holds a number to make it
/// quieter with, `noise` how much it hums, and `mute` makes it give no sound at all.
#[cfg(debug_assertions)]
fn pretend(input: bool) -> Option<Vec<(Dev, PathBuf)>> {
    let root = PathBuf::from(std::env::var_os(if input { "OPENSHIP_MIC" } else { "OPENSHIP_SPEAKER" })?);
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(&root).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.is_dir()).collect();
    if dirs.is_empty() {
        let name = if input { "Pretend microphone" } else { "Pretend speaker" };
        return Some(vec![(Dev { id: name.into(), name: name.into(), usual: true, ..Default::default() }, root)]);
    }
    dirs.retain(|p| !p.file_name().unwrap().to_string_lossy().starts_with('.'));
    dirs.sort();
    Some(dirs.into_iter().enumerate().map(|(k, p)| { let name = p.file_name().unwrap().to_string_lossy().into_owned(); (named(format!("pretend:{name}"), name, k == 0), p) }).collect())
}

/// What was said into each pretend microphone. Everyone who listens to it hears all of it, as with a real one.
#[cfg(debug_assertions)]
type Spoken = HashMap<PathBuf, Vec<Arc<Vec<f32>>>>;
#[cfg(debug_assertions)]
static SPOKEN: Mutex<Option<Spoken>> = Mutex::new(None);

/// Takes in new files, and gives what comes after the first `from`.
#[cfg(debug_assertions)]
fn said_into(dir: &Path, from: usize) -> Vec<Arc<Vec<f32>>> {
    let mut all = SPOKEN.lock().unwrap();
    let list = all.get_or_insert_default().entry(dir.into()).or_default();
    let mut new: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "wav")).collect();
    new.sort();
    for f in new {
        if let Some(w) = Wave::read(&f.to_string_lossy()) {
            list.push(Arc::new(resample(w.samples(), w.sample_rate(), 16000)));
        }
        let _ = std::fs::remove_file(f);
    }
    list[from.min(list.len())..].to_vec()
}

fn named(id: String, name: String, usual: bool) -> Dev {
    let n = name.to_lowercase();
    let has = |all: &[&str]| all.iter().any(|x| n.contains(x));
    Dev { own: has(&["stereo mix", "what u hear", "loopback", "wave out", "monitor of"]), call: has(&["hands-free", "handsfree", "ag audio"]), id, name, usual }
}

/// "Microphone (USB Audio Device)" where the system gives that, because two of them are often both a "Microphone".
fn title(d: &cpal::Device) -> String {
    d.description().map(|d| d.extended().iter().find(|l| l.starts_with(d.name()) && l.ends_with(')')).cloned().unwrap_or_else(|| d.name().to_string())).unwrap_or_default()
}

fn devices(input: bool) -> Vec<(Dev, cpal::Device)> {
    let host = cpal::default_host();
    let id = |d: &cpal::Device| d.id().map(|i| i.to_string()).unwrap_or_else(|_| title(d));
    let usual = if input { host.default_input_device() } else { host.default_output_device() }.map(|d| id(&d)).unwrap_or_default();
    let all: Vec<cpal::Device> = if input { host.input_devices().map(|d| d.collect()) } else { host.output_devices().map(|d| d.collect()) }.unwrap_or_default();
    let mut out: Vec<(Dev, cpal::Device)> = vec![];
    for d in all {
        let (i, mut name) = (id(&d), title(&d));
        if name.is_empty() || out.iter().any(|o| o.0.id == i) {
            continue;
        }
        let twins = out.iter().filter(|o| o.0.name == name).count();
        if twins > 0 {
            name = format!("{name} {}", twins + 1);
        }
        out.push((named(i.clone(), name, i == usual), d));
    }
    out
}

fn list(input: bool) -> Vec<Dev> {
    let mut all = plugged(input);
    all.extend(afar::dev());
    all
}

fn plugged(input: bool) -> Vec<Dev> {
    #[cfg(debug_assertions)]
    if let Some(all) = pretend(input) {
        return all.into_iter().map(|d| d.0).collect();
    }
    devices(input).into_iter().map(|d| d.0).collect()
}

static SEEN: Mutex<Option<(Instant, Arc<All>)>> = Mutex::new(None);

/// What is plugged in, looked up again when the last look is older than `age`. Looking can take a moment, so
/// whoever is busy with sound uses `seen` instead.
pub fn now(age: Duration) -> Arc<All> {
    let old = SEEN.lock().unwrap().clone();
    if let Some((_, all)) = old.filter(|o| o.0.elapsed() < age) {
        return all;
    }
    let all = Arc::new((list(true), list(false)));
    *SEEN.lock().unwrap() = Some((Instant::now(), all.clone()));
    all
}
fn seen() -> Option<Arc<All>> {
    SEEN.lock().unwrap().as_ref().map(|s| s.1.clone())
}
/// Looks every second and a half, until `off`.
pub fn watch(off: Arc<AtomicBool>) {
    std::thread::spawn(move || while !off.load(SeqCst) {
        now(Duration::from_millis(1400));
        std::thread::sleep(Duration::from_millis(500));
    });
}

// What the person wants

#[derive(Clone, Debug, PartialEq)]
pub struct Want {
    pub mic: String,
    pub mic_name: String,
    pub locked: bool,
    /// How much louder, or none for automatic.
    pub boost: Option<f32>,
    /// The microphones from the last time that the best one was looked for: the best one first, with how loud a voice was.
    pub rank: Vec<(String, f32)>,
    pub speaker: String,
    pub speaker_name: String,
    pub volume: f32,
}

/// The settings that belong here. A change to one of them counts right away.
pub const KEYS: &[&str] = &["mic", "micName", "micLock", "micRank", "boost", "speaker", "speakerName", "volume"];

impl Want {
    pub fn of(all: &HashMap<String, String>) -> Want {
        let get = |k: &str| all.get(k).cloned().unwrap_or_default();
        Want {
            mic: get("mic"),
            mic_name: get("micName"),
            locked: get("micLock") == "1",
            boost: get("boost").parse::<f32>().ok().map(|db| 10f32.powf(db.clamp(0.0, 30.0) / 20.0)),
            rank: serde_json::from_str(&get("micRank")).unwrap_or_default(),
            speaker: get("speaker"),
            speaker_name: get("speakerName"),
            volume: get("volume").parse::<f32>().unwrap_or(1.0).clamp(0.05, 2.0),
        }
    }
}

/// The device that was picked, when it is plugged in. By its id, or by its name when it came back with another id.
pub fn find<'a>(all: &'a [Dev], id: &str, name: &str) -> Option<&'a Dev> {
    if id.is_empty() {
        return None;
    }
    all.iter().find(|d| d.id == id).or_else(|| all.iter().find(|d| !name.is_empty() && d.name == name)).or_else(|| all.iter().find(|d| d.name == id))
}

/// Which one to use. A phone that is talking comes before everything, because somebody has just pressed the button on it. `deaf` are the ones that gave no sound or didn't open. None means to wait.
pub fn choose<'a>(all: &'a [Dev], id: &str, name: &str, locked: bool, rank: &[(String, f32)], deaf: &[String]) -> Option<&'a Dev> {
    if let Some(d) = all.iter().find(|d| d.id == PHONE && !deaf.contains(&d.id)) {
        return Some(d);
    }
    let picked = find(all, id, name);
    if locked && !id.is_empty() {
        return picked;
    }
    let fine = |d: &&Dev| !deaf.contains(&d.id);
    let others = || all.iter().filter(fine).filter(|d| !d.own);
    picked.filter(fine).or_else(|| if id.is_empty() { others().find(|d| d.usual) } else { None }).or_else(|| rank.iter().find_map(|r| others().find(|d| d.id == r.0))).or_else(|| others().find(|d| d.usual)).or_else(|| others().min_by_key(|d| d.call))
}

// A microphone that is open

/// Windows has a switch that keeps apps away from every microphone. This is what it answers then.
fn refused(why: &str) -> bool {
    why.contains("-2147024891") || why.to_lowercase().contains("0x80070005") || why.contains("(os error 5)") || why.contains("(os error 13)")
}
pub const BLOCKED: &str = "Windows keeps desktop apps away from the microphone. In its privacy settings, turn on “Let desktop apps access your microphone”.";

/// Whether that switch is off. Asked only when there is no sound, since some computers answer with silence.
#[cfg(windows)]
fn shut_out() -> bool {
    use windows::core::{w, PCWSTR};
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    const AT: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone");
    const DESKTOP: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone\\NonPackaged");
    [(HKEY_LOCAL_MACHINE, AT), (HKEY_CURRENT_USER, AT), (HKEY_CURRENT_USER, DESKTOP)].into_iter().any(|(root, at)| {
        let mut b = [0u16; 32];
        let mut n = size_of_val(&b) as u32;
        // SAFETY: `b` has room for `n` bytes, and Windows writes no more than that.
        let r = unsafe { RegGetValueW(root, at, w!("Value"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr().cast()), Some(&mut n)) };
        r.is_ok() && String::from_utf16_lossy(&b).trim_end_matches('\0') == "Deny"
    })
}
#[cfg(not(windows))]
fn shut_out() -> bool {
    false
}

#[derive(Default)]
struct Line {
    broke: AtomicBool,
    blocked: AtomicBool,
    why: Mutex<String>,
}

/// Something that has to stay alive for the sound to keep going.
type Keep = Box<dyn std::any::Any>;

/// An open microphone. It has a thread of its own, so one that doesn't answer holds up nobody. Closes when dropped.
pub struct Tap {
    pub dev: Dev,
    /// 16,000 samples a second.
    pub sound: Receiver<Vec<f32>>,
    line: Arc<Line>,
    off: Arc<AtomicBool>,
    began: Instant,
    /// When something came in at all, and when it last was more than complete silence.
    came: Instant,
    live: Instant,
}

impl Drop for Tap {
    fn drop(&mut self) {
        self.off.store(true, SeqCst);
    }
}

impl Tap {
    pub fn open(dev: &Dev) -> Tap {
        let (to, sound) = channel();
        let (line, off) = (Arc::new(Line::default()), Arc::new(AtomicBool::new(false)));
        let (l, o, d) = (line.clone(), off.clone(), dev.clone());
        std::thread::spawn(move || {
            let (raw, heard) = channel::<Vec<f32>>();
            let (rate, _keep) = match record(&d, raw, l.clone(), o.clone()) {
                Ok(r) => r,
                Err(e) => {
                    let why = format!("{e:#}");
                    l.blocked.store(refused(&why), SeqCst);
                    *l.why.lock().unwrap() = e.to_string();
                    l.broke.store(true, SeqCst);
                    return;
                }
            };
            let change = (rate != 16000).then(|| LinearResampler::create(rate, 16000)).flatten();
            while !o.load(SeqCst) {
                let Ok(s) = heard.recv_timeout(Duration::from_millis(300)) else { continue };
                let s = change.as_ref().map_or_else(|| s.clone(), |c| c.resample(&s, false));
                if to.send(s).is_err() {
                    return;
                }
            }
        });
        let t = Instant::now();
        Tap { dev: dev.clone(), sound, line, off, began: t, came: t, live: t }
    }
    /// What came in, waiting for it a little. Keeps count of how long there was nothing.
    pub fn next(&mut self, wait: Duration) -> Option<Vec<f32>> {
        let s = self.sound.recv_timeout(wait).ok()?;
        self.came = Instant::now();
        // Phones take the noise out so well that a pause is complete silence.
        if self.dev.id == PHONE || s.iter().any(|x| x.abs() > 1e-7) {
            self.live = self.came;
        }
        Some(s)
    }
    pub fn broke(&self) -> bool {
        // Opening one over Bluetooth can take a few seconds.
        self.line.broke.load(SeqCst) || self.came.elapsed() > Duration::from_secs(if self.came == self.began { 9 } else { 4 })
    }
    /// How long it has given nothing but complete silence.
    fn dead(&self) -> Duration {
        self.live.elapsed()
    }
    pub fn blocked(&self) -> bool {
        self.line.blocked.load(SeqCst)
    }
    pub fn why(&self) -> String {
        self.line.why.lock().unwrap().clone()
    }
}

fn record(dev: &Dev, to: std::sync::mpsc::Sender<Vec<f32>>, line: Arc<Line>, off: Arc<AtomicBool>) -> Result<(i32, Keep)> {
    if dev.id == PHONE {
        if !afar::hear(to) {
            bail!("It isn't linked any more.");
        }
        return Ok((16000, Box::new(())));
    }
    #[cfg(debug_assertions)]
    if let Some(all) = pretend(true) {
        let dir = all.into_iter().find(|d| d.0.id == dev.id).context("It isn't plugged in any more.")?.1;
        std::thread::spawn(move || {
            let number = |n: &str, or: f32| std::fs::read_to_string(dir.join(n)).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(or);
            let (mut next, mut seed, mut had) = (VecDeque::<f32>::new(), 7u32, said_into(&dir, 0).len());
            while !off.load(SeqCst) {
                std::thread::sleep(Duration::from_millis(100));
                if !dir.is_dir() {
                    return line.broke.store(true, SeqCst);
                }
                for one in said_into(&dir, had) {
                    had += 1;
                    next.extend(one.iter());
                }
                let (level, noise) = if dir.join("mute").exists() { (0.0, 0.0) } else { (number("level", 1.0), number("noise", 0.0001)) };
                let s = (0..1600).map(|_| {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    next.pop_front().unwrap_or(0.0) * level + (seed >> 16) as f32 / 32768.0 * noise - noise
                });
                if to.send(s.collect()).is_err() {
                    return;
                }
            }
        });
        return Ok((16000, Box::new(())));
    }
    let _ = off;
    let d = devices(true).into_iter().find(|d| d.0.id == dev.id).context("It isn't plugged in any more.")?.1;
    let c = d.default_input_config().context("It isn't answering.")?;
    let (rate, ch, kind) = (c.sample_rate(), c.channels() as usize, c.sample_format());
    fn build<T: cpal::SizedSample>(d: &cpal::Device, c: &cpal::StreamConfig, ch: usize, to: std::sync::mpsc::Sender<Vec<f32>>, line: Arc<Line>) -> Result<cpal::Stream>
    where
        f32: cpal::FromSample<T>,
    {
        Ok(d.build_input_stream(
            c,
            move |s: &[T], _: &cpal::InputCallbackInfo| {
                let one: Vec<f32> = s.chunks(ch).map(|f| f.iter().map(|x| <f32 as cpal::FromSample<T>>::from_sample_(*x)).sum::<f32>() / ch as f32).collect();
                let _ = to.send(one);
            },
            move |e| if !matches!(e, cpal::StreamError::BufferUnderrun) { line.broke.store(true, SeqCst) },
            None,
        )?)
    }
    let cfg = c.config();
    let s = match kind {
        cpal::SampleFormat::F32 => build::<f32>(&d, &cfg, ch, to, line),
        cpal::SampleFormat::I16 => build::<i16>(&d, &cfg, ch, to, line),
        cpal::SampleFormat::I32 => build::<i32>(&d, &cfg, ch, to, line),
        cpal::SampleFormat::U8 => build::<u8>(&d, &cfg, ch, to, line),
        _ => bail!("It uses a sound format that OpenShip doesn't know."),
    }
    .context("It couldn't be opened. Another program may keep it to itself.")?;
    s.play().context("It couldn't be started.")?;
    Ok((rate as i32, Box::new(s)))
}

// Quiet microphones

fn power(s: &[f32]) -> f32 {
    (s.iter().map(|x| x * x).sum::<f32>() / s.len().max(1) as f32).sqrt()
}
fn db(x: f32) -> f32 {
    20.0 * x.max(1e-6).log10()
}

/// How loud a voice should reach the listener.
const SPEECH: f32 = 0.08;

/// Brings a quiet microphone up, gently. It follows how loud the voice is, not the room, and lets go at once when
/// something gets loud.
pub struct Boost {
    pub fixed: Option<f32>,
    by: f32,
    floor: f32,
    voice: Option<f32>,
}

impl Boost {
    /// `voice` is how loud a voice was in this microphone the last time, when that is known.
    pub fn new(fixed: Option<f32>, voice: Option<f32>) -> Boost {
        let voice = voice.filter(|v| *v > 1e-5);
        Boost { fixed, by: voice.map_or(1.0, |v| (SPEECH / v).clamp(1.0, 40.0)), floor: 0.0, voice }
    }
    fn aim(&self) -> f32 {
        if let Some(f) = self.fixed {
            return f;
        }
        // Noise is never brought up so far that it could be taken for a voice.
        let most = if self.floor > 0.0 { (0.012 / self.floor).clamp(1.0, 40.0) } else { 40.0 };
        match self.voice {
            Some(v) => (SPEECH / v).clamp(1.0, most),
            // Nobody has spoken yet. A room that is this quiet in it is a sign of a quiet microphone.
            None if self.floor > 0.0 => (0.0015 / self.floor).clamp(1.0, 6.0),
            None => 1.0,
        }
    }
    /// Makes it louder in place.
    pub fn lift(&mut self, s: &mut [f32]) {
        for part in s.chunks_mut(320) {
            let p = power(part);
            // The floor falls at once and rises slowly, so that speaking doesn't lift it.
            self.floor = if self.floor == 0.0 || p < self.floor { p } else { self.floor * 1.004 }.max(1e-6);
            if p > self.floor * 4.0 && p > 1e-4 {
                let v = self.voice.get_or_insert(p);
                *v = if p > *v { *v * 0.7 + p * 0.3 } else { *v * 0.995 + p * 0.005 };
            }
            let was = self.by;
            let aim = self.aim();
            self.by = if self.fixed.is_some() || aim < was { aim } else { (was * 1.03).min(aim) };
            let top = part.iter().fold(0f32, |m, x| m.max(x.abs()));
            // Loud all of a sudden: no part of it may crack.
            if self.fixed.is_none() && top * self.by > 0.85 {
                self.by = (0.85 / top).max(1.0);
            }
            let (n, from) = (part.len() as f32, if top * was > 0.95 { self.by } else { was });
            for (k, x) in part.iter_mut().enumerate() {
                *x = (*x * (from + (self.by - from) * k as f32 / n)).clamp(-1.0, 1.0);
            }
        }
    }
}

// Listening with the right one

/// What the screens show about the microphone in use.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Shown {
    pub id: String,
    pub name: String,
    pub woe: String,
    pub blocked: bool,
}

/// Keeps the right microphone open. `next` gives its sound, brought up to a good level.
pub struct Listener {
    want: Arc<Mutex<Want>>,
    had: Want,
    tap: Option<Tap>,
    /// The picked one, while it gives no sound and another one stands in.
    aside: Option<Tap>,
    deaf: Vec<(String, Instant)>,
    boost: Boost,
    looked: Option<Instant>,
    blocked: bool,
    why: String,
}

/// So long may a microphone be completely silent. A real one always hisses a little.
const SILENT: Duration = Duration::from_secs(8);

impl Listener {
    pub fn new(want: Arc<Mutex<Want>>) -> Listener {
        let had = want.lock().unwrap().clone();
        let boost = Boost::new(had.boost, None);
        Listener { want, had, tap: None, aside: None, deaf: vec![], boost, looked: None, blocked: false, why: String::new() }
    }

    fn look(&mut self) {
        let Some(all) = seen() else { return };
        self.looked = Some(Instant::now());
        self.deaf.retain(|d| d.1 > Instant::now());
        let deaf: Vec<String> = self.deaf.iter().map(|d| d.0.clone()).collect();
        let w = &self.had;
        let best = choose(&all.0, &w.mic, &w.mic_name, w.locked, &w.rank, &deaf);
        if best.map(|d| &d.id) == self.tap.as_ref().map(|t| &t.dev.id) {
            return;
        }
        // A locked one that doesn't open is tried again after a moment, not over and over.
        let Some(d) = best.filter(|d| !(w.locked && deaf.contains(&d.id))) else { return self.tap = None };
        self.tap = match self.aside.take() {
            Some(t) if t.dev.id == d.id => Some(t),
            t => {
                self.aside = t;
                Some(Tap::open(d))
            }
        };
        let known = w.rank.iter().find(|r| r.0 == d.id).map(|r| r.1);
        self.boost = Boost::new(w.boost, known);
    }

    fn rest(&mut self, id: String, secs: u64) {
        self.deaf.retain(|d| d.0 != id);
        self.deaf.push((id, Instant::now() + Duration::from_secs(secs)));
        self.looked = None;
    }

    pub fn next(&mut self) -> Option<Vec<f32>> {
        let new = self.want.lock().unwrap().clone();
        if new != self.had {
            if (&new.mic, new.locked) != (&self.had.mic, self.had.locked) {
                self.deaf.clear();
                self.aside = None;
            }
            self.boost.fixed = new.boost;
            self.had = new;
            self.looked = None;
        }
        if self.looked.is_none_or(|l| l.elapsed() > Duration::from_millis(700)) {
            self.look();
        }
        // The picked one makes a sound again.
        if let Some(t) = &mut self.aside {
            while t.next(Duration::ZERO).is_some() {}
            let id = t.dev.id.clone();
            if t.broke() {
                self.aside = None;
            } else if t.dead() < Duration::from_secs(1) {
                self.deaf.retain(|d| d.0 != id);
                self.looked = None;
            }
        }
        let Some(t) = &mut self.tap else {
            std::thread::sleep(Duration::from_millis(60));
            return None;
        };
        let got = t.next(Duration::from_millis(200));
        if t.broke() {
            self.blocked = t.blocked();
            self.why = t.why();
            let id = t.dev.id.clone();
            self.tap = None;
            self.rest(id, 3);
            return None;
        }
        if t.dead() > SILENT {
            self.blocked = shut_out();
            let others = seen().map_or(vec![], |a| a.0.clone());
            let (id, gone) = (t.dev.id.clone(), self.deaf.iter().map(|d| d.0.clone()).chain([t.dev.id.clone()]).collect::<Vec<_>>());
            // Only when there is another one to try. It is kept open, to hear when it comes back.
            if !self.had.locked && !self.blocked && choose(&others, &self.had.mic, &self.had.mic_name, false, &self.had.rank, &gone).is_some() {
                let was = self.tap.take();
                if find(&others, &self.had.mic, &self.had.mic_name).is_some_and(|d| d.id == id) {
                    self.aside = was;
                }
                // The picked one is heard when it comes back. Another one gets a new chance in a minute.
                self.rest(id, if self.aside.is_some() { 3600 } else { 60 });
                return None;
            }
        }
        let mut s = got?;
        if self.tap.as_ref().is_some_and(|t| t.dead() < Duration::from_secs(1)) {
            (self.blocked, self.why) = (false, String::new());
        }
        self.boost.lift(&mut s);
        Some(s)
    }

    /// Which one it is, and what is wrong, in words for the screen.
    pub fn shown(&self) -> Shown {
        let w = &self.had;
        let mut out = Shown { blocked: self.blocked, ..Default::default() };
        let picked = if w.mic_name.is_empty() { "The microphone you picked" } else { &w.mic_name };
        let there = seen().is_some_and(|a| find(&a.0, &w.mic, &w.mic_name).is_some());
        if let Some(t) = &self.tap {
            (out.id, out.name) = (t.dev.id.clone(), t.dev.name.clone());
            let moved = !w.mic.is_empty() && t.dev.id != PHONE && t.dev.id != w.mic && t.dev.name != w.mic_name && t.dev.name != w.mic;
            out.woe = if t.dead() > SILENT {
                format!("{} gives no sound at all. Look for a mute button on it.", t.dev.name)
            } else if !self.why.is_empty() {
                format!("The microphone doesn't work right now. {} Trying again.", self.why)
            } else if moved && !there {
                format!("{picked} isn't plugged in. Listening with {} until it is back.", t.dev.name)
            } else if moved {
                format!("{picked} gives no sound. Listening with {} until it does.", t.dev.name)
            } else {
                String::new()
            };
        } else if seen().is_none() {
            // Still looking for the first time.
        } else if w.locked && !w.mic.is_empty() && !there {
            out.woe = format!("{picked} isn't plugged in. It is locked, so OpenShip waits for it.");
        } else if seen().is_some_and(|a| a.0.is_empty()) {
            out.woe = "No microphone is plugged in. Listening starts by itself when one is.".into();
        } else if !self.why.is_empty() {
            out.woe = format!("The microphone doesn't work right now. {} Trying again.", self.why);
        }
        if out.blocked {
            out.woe = BLOCKED.into();
        }
        out
    }
}

// Speakers

#[derive(Default)]
pub struct Air {
    pub sound: Mutex<VecDeque<f32>>,
    /// What is being read out, and until when an echo of it can still be in the room.
    pub talk: Mutex<(String, Option<Instant>)>,
    /// A short tone, which plays before anything else.
    pub chime: Mutex<VecDeque<f32>>,
    /// How loud, as the bits of an f32. Zero bits mean that nobody set it.
    volume: AtomicU32,
    /// Nothing plays while the speakers are being changed, so that no word goes to the old ones.
    hold: AtomicBool,
    /// How long the sound is still on its way after it has left here, in thousandths of a second.
    pub late: AtomicU32,
    /// Counts what was played, to see that the speakers still take something.
    played: AtomicU64,
}

impl Air {
    /// The next `n` samples for the speakers.
    pub fn next(&self, n: usize) -> Vec<f32> {
        self.played.fetch_add(1, SeqCst);
        if self.hold.load(SeqCst) {
            return vec![0.0; n];
        }
        let mut out: Vec<f32> = { let mut c = self.chime.lock().unwrap(); let n = n.min(c.len()); c.drain(..n).collect() };
        let mut q = self.sound.lock().unwrap();
        let left = (n - out.len()).min(q.len());
        out.extend(q.drain(..left));
        drop(q);
        let by = match self.volume.load(SeqCst) { 0 => 1.0, b => f32::from_bits(b) };
        if by != 1.0 {
            crate::voices::amplify(&mut out, by);
        }
        out.resize(n, 0.0);
        out
    }
    pub fn loud(&self, by: f32) {
        self.volume.store(by.to_bits(), SeqCst);
    }
    pub fn hold(&self) {
        self.hold.store(true, SeqCst);
    }
}

/// The sound at the speed that these speakers want.
struct Tail {
    air: Arc<Air>,
    change: Option<LinearResampler>,
    ready: VecDeque<f32>,
}

impl Tail {
    fn new(air: Arc<Air>, rate: i32) -> Tail {
        Tail { air, change: (rate != RATE).then(|| LinearResampler::create(RATE, rate)).flatten(), ready: VecDeque::new() }
    }
    fn next(&mut self, n: usize) -> Vec<f32> {
        let Some(c) = &self.change else { return self.air.next(n) };
        while self.ready.len() < n {
            self.ready.extend(c.resample(&self.air.next(RATE as usize / 100), false));
        }
        self.ready.drain(..n).collect()
    }
}

fn play(dev: &Dev, air: Arc<Air>, broke: Arc<AtomicBool>, off: Arc<AtomicBool>) -> Result<Keep> {
    air.late.store(0, SeqCst);
    if dev.id == PHONE {
        air.late.store(afar::AHEAD.as_millis() as u32 + 200, SeqCst);
        let (mut tail, mut pace, mut last) = (Tail::new(air.clone(), afar::RATE), afar::Pace::new(), Instant::now());
        std::thread::spawn(move || while !off.load(SeqCst) {
            std::thread::sleep(Duration::from_millis(20));
            if !afar::here() {
                return broke.store(true, SeqCst);
            }
            let any = !air.sound.lock().unwrap().is_empty() || !air.chime.lock().unwrap().is_empty();
            let gap = last.elapsed();
            last = Instant::now();
            match pace.due(gap, any) {
                Some(n) => afar::play(&tail.next(n)),
                // Nothing to read out, and that is no sign of trouble.
                None => _ = air.next(0),
            }
        });
        return Ok(Box::new(()));
    }
    #[cfg(debug_assertions)]
    if let Some(all) = pretend(false) {
        // Plays at the usual speed into a file.
        let at = all.into_iter().find(|d| d.0.id == dev.id).context("They aren't plugged in any more.")?.1;
        let mut tail = Tail::new(air, 24000);
        std::thread::spawn(move || {
            use std::io::Write;
            let file = if at.is_dir() { at.join("spoken.raw") } else { at.clone() };
            let mut out = std::fs::File::options().create(true).append(true).open(&file).unwrap();
            while !off.load(SeqCst) {
                std::thread::sleep(Duration::from_millis(20));
                if !at.exists() {
                    return broke.store(true, SeqCst);
                }
                let b: Vec<u8> = tail.next(480).into_iter().flat_map(|s| s.to_le_bytes()).collect();
                let _ = out.write_all(&b);
            }
        });
        return Ok(Box::new(()));
    }
    let _ = off;
    let d = devices(false).into_iter().find(|d| d.0.id == dev.id).context("They aren't plugged in any more.")?.1;
    let c = d.default_output_config().context("They aren't answering.")?;
    let (rate, ch, kind) = (c.sample_rate(), c.channels() as usize, c.sample_format());
    fn build<T: cpal::SizedSample + cpal::FromSample<f32>>(d: &cpal::Device, c: &cpal::StreamConfig, ch: usize, mut tail: Tail, broke: Arc<AtomicBool>) -> Result<cpal::Stream> {
        Ok(d.build_output_stream(
            c,
            move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
                let next = tail.next(out.len() / ch);
                for (f, s) in out.chunks_mut(ch).zip(next) {
                    f.fill(T::from_sample(s.clamp(-1.0, 1.0)));
                }
            },
            move |e| if !matches!(e, cpal::StreamError::BufferUnderrun) { broke.store(true, SeqCst) },
            None,
        )?)
    }
    let (cfg, tail) = (c.config(), Tail::new(air, rate as i32));
    let s = match kind {
        cpal::SampleFormat::F32 => build::<f32>(&d, &cfg, ch, tail, broke),
        cpal::SampleFormat::I16 => build::<i16>(&d, &cfg, ch, tail, broke),
        cpal::SampleFormat::I32 => build::<i32>(&d, &cfg, ch, tail, broke),
        cpal::SampleFormat::U8 => build::<u8>(&d, &cfg, ch, tail, broke),
        _ => bail!("They use a sound format that OpenShip doesn't know."),
    }
    .context("They couldn't be opened. Another program may keep them to itself.")?;
    s.play().context("They couldn't be started.")?;
    Ok(Box::new(s))
}

/// Keeps the right speakers open until `off`, and calls `on` when they change or something is wrong.
pub fn speakers(want: &Mutex<Want>, air: &Arc<Air>, off: &AtomicBool, mut on: impl FnMut(Shown)) {
    struct Out { dev: Dev, _keep: Keep, broke: Arc<AtomicBool>, off: Arc<AtomicBool>, count: u64, moved: Instant }
    impl Drop for Out { fn drop(&mut self) { self.off.store(true, SeqCst); } }
    let mut now: Option<Out> = None;
    let mut deaf: Vec<(String, Instant)> = vec![];
    let (mut why, mut last, mut first, mut tick) = (String::new(), Shown::default(), true, Instant::now());
    while !off.load(SeqCst) {
        let w = want.lock().unwrap().clone();
        air.loud(w.volume);
        if let Some(o) = &mut now {
            let c = air.played.load(SeqCst);
            if c != o.count {
                (o.count, o.moved) = (c, Instant::now());
            }
            if o.broke.load(SeqCst) || o.moved.elapsed() > Duration::from_secs(4) {
                deaf.push((o.dev.id.clone(), Instant::now() + Duration::from_secs(3)));
                now = None;
                // Most of the time it was unplugged, and then the list has to say so.
                self::now(Duration::ZERO);
            }
        }
        deaf.retain(|d| d.1 > Instant::now());
        let gone: Vec<String> = deaf.iter().map(|d| d.0.clone()).collect();
        let all = seen();
        let there = all.as_ref().is_some_and(|a| find(&a.1, &w.speaker, &w.speaker_name).is_some());
        if let Some(all) = &all {
            let best = choose(&all.1, &w.speaker, &w.speaker_name, false, &[], &gone);
            if best.map(|d| &d.id) != now.as_ref().map(|o| &o.dev.id) {
                now = None;
                if let Some(d) = best {
                    let (broke, end) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
                    match play(d, air.clone(), broke.clone(), end.clone()) {
                        Ok(k) => {
                            why.clear();
                            now = Some(Out { dev: d.clone(), _keep: k, broke, off: end, count: air.played.load(SeqCst), moved: Instant::now() });
                        }
                        Err(e) => {
                            why = e.to_string();
                            deaf.push((d.id.clone(), Instant::now() + Duration::from_secs(3)));
                            continue;
                        }
                    }
                }
            }
            if now.is_some() || best.is_none() {
                air.hold.store(false, SeqCst);
            }
        }
        // With no speakers at all the words still pass by at their usual speed, so that nothing waits for them.
        let gap = tick.elapsed();
        tick = Instant::now();
        if now.is_none() {
            air.next((gap.as_secs_f32() * RATE as f32) as usize);
        }
        let mut s = Shown::default();
        let picked = if w.speaker_name.is_empty() { "The device you picked" } else { &w.speaker_name };
        if let Some(o) = &now {
            (s.id, s.name) = (o.dev.id.clone(), o.dev.name.clone());
            if !w.speaker.is_empty() && o.dev.id != PHONE && o.dev.id != w.speaker && o.dev.name != w.speaker_name && o.dev.name != w.speaker {
                s.woe = format!("{picked} {}. Reading out on {} until it is back.", if there { "isn't working right now" } else { "isn't plugged in" }, o.dev.name);
            }
        } else if all.is_some_and(|a| a.1.is_empty()) {
            s.woe = "No speakers are plugged in, so nothing can be heard.".into();
        } else if !why.is_empty() {
            s.woe = format!("The speakers don't work right now. {why} Trying again.");
        }
        if s != last || first {
            first = false;
            last = s.clone();
            on(s);
        }
        std::thread::sleep(Duration::from_millis(60));
    }
}

/// Two short tones on these speakers, for when there is no voice yet.
pub fn beep(want: &Want, tone: &[f32]) -> Result<()> {
    let all = now(Duration::from_secs(1));
    let d = choose(&all.1, &want.speaker, &want.speaker_name, false, &[], &[]).context("No speakers are plugged in.")?;
    let (air, off) = (Arc::new(Air::default()), Arc::new(AtomicBool::new(false)));
    air.loud(want.volume * 2.0);
    let _keep = play(d, air.clone(), Default::default(), off.clone())?;
    for _ in 0..3 {
        air.sound.lock().unwrap().extend(tone.iter().copied().chain(std::iter::repeat_n(0.0, RATE as usize / 4)));
    }
    std::thread::sleep(Duration::from_millis(1300));
    off.store(true, SeqCst);
    Ok(())
}

// All of them at once

/// One microphone while all of them are listened to.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Bar {
    #[serde(flatten)]
    pub dev: Dev,
    /// How loud it is now, 0 to 1 the way ears count.
    pub level: f32,
    /// It doesn't open, or isn't opened without being asked.
    pub shut: bool,
    pub blocked: bool,
}

fn bar(peak: f32) -> f32 {
    ((db(peak) + 66.0) / 60.0).clamp(0.0, 1.0)
}

/// Opens every microphone and says how loud each is, about eleven times a second, until `stop` gives true. New
/// ones join in. With `calls`, those that turn a headset into a phone call are opened too.
pub fn bars(calls: bool, mut stop: impl FnMut() -> bool, mut on: impl FnMut(&[Bar])) {
    let mut taps: Vec<Tap> = vec![];
    let mut looked: Option<Instant> = None;
    let mut all: Vec<Dev> = vec![];
    while !stop() {
        if looked.is_none_or(|l| l.elapsed() > Duration::from_millis(1500)) {
            looked = Some(Instant::now());
            // Somebody else may be looking already. Here a short gap in the bars harms nobody.
            all = now(Duration::from_millis(1400)).0.clone();
            let plain = all.iter().any(|d| !d.call);
            taps.retain(|t| all.iter().any(|d| d.id == t.dev.id) && !(t.broke() && t.began.elapsed() > Duration::from_secs(4)));
            for d in all.iter().filter(|d| calls || !d.call || !plain) {
                if !taps.iter().any(|t| t.dev.id == d.id) {
                    taps.push(Tap::open(d));
                }
            }
        }
        std::thread::sleep(Duration::from_millis(90));
        let out: Vec<Bar> = all.iter().map(|d| {
            let Some(t) = taps.iter_mut().find(|t| t.dev.id == d.id) else { return Bar { dev: d.clone(), shut: true, ..Default::default() } };
            let mut top = 0f32;
            while let Some(s) = t.next(Duration::ZERO) {
                top = s.iter().fold(top, |m, x| m.max(x.abs()));
            }
            Bar { dev: d.clone(), level: bar(top), shut: t.broke(), blocked: t.blocked() }
        }).collect();
        on(&out);
    }
}

/// How well a microphone heard someone.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Ear {
    pub id: String,
    pub name: String,
    /// 0 when it heard nobody.
    pub points: f32,
    pub why: String,
    #[serde(skip)]
    pub voice: f32,
}

/// The speech detector, on its own.
fn detector(home: &Path) -> Option<VoiceActivityDetector> {
    let f = home.join("silero_vad.onnx");
    if !f.is_file() {
        return None;
    }
    let mut v = VadModelConfig { sample_rate: 16000, num_threads: 1, ..Default::default() };
    v.silero_vad = SileroVadModelConfig { model: Some(f.to_string_lossy().into_owned()), threshold: 0.5, min_silence_duration: 0.3, min_speech_duration: 0.2, window_size: 512, max_speech_duration: 12.0 };
    VoiceActivityDetector::create(&v, 30.0)
}

/// Where somebody speaks, in blocks of 512 samples. Without the detector, it is wherever it gets much louder.
fn spoken(s: &[f32], vad: Option<&VoiceActivityDetector>) -> Vec<bool> {
    let blocks: Vec<f32> = s.chunks(512).map(power).collect();
    let mut sorted = blocks.clone();
    sorted.sort_by(f32::total_cmp);
    let (floor, top) = (sorted.get(sorted.len() * 15 / 100).copied().unwrap_or(0.0), sorted.get(sorted.len() * 92 / 100).copied().unwrap_or(0.0));
    let loud: Vec<bool> = blocks.iter().map(|b| *b > floor * 2.5 && *b > 2e-5).collect();
    let Some(v) = vad else { return if top > floor * 2.5 { loud } else { vec![false; blocks.len()] } };
    // Every microphone gets the same chance, however quiet it is.
    let by = 0.12 / top.max(3e-5);
    v.reset();
    v.clear();
    let mut out = vec![false; blocks.len()];
    let whole = s.len() / 512 * 512;
    for w in s[..whole].chunks(512) {
        v.accept_waveform(&w.iter().map(|x| (x * by).clamp(-1.0, 1.0)).collect::<Vec<_>>());
    }
    v.flush();
    while let Some(p) = v.front() {
        let (a, b) = (p.start().max(0) as usize / 512, (p.start().max(0) as usize + p.n() as usize) / 512);
        for k in a..=b.min(out.len().saturating_sub(1)) {
            out[k] = true;
        }
        v.pop();
    }
    out
}

/// Points for what one microphone heard, and why, in a few plain words.
pub fn judge(s: &[f32], vad: Option<&VoiceActivityDetector>) -> (f32, String, f32) {
    if s.iter().all(|x| x.abs() < 1e-7) {
        return (0.0, "Gives no sound at all".into(), 0.0);
    }
    let said = spoken(s, vad);
    let part = |yes: bool| -> Vec<f32> { s.chunks(512).zip(&said).filter(|x| *x.1 == yes).flat_map(|x| x.0.iter().copied()).collect() };
    let (voice, room) = (part(true), part(false));
    if voice.len() < 16000 * 3 / 10 {
        return (0.0, "Heard nobody".into(), 0.0);
    }
    let loud = power(&voice);
    // Between two words it is quiet too, so the calmest fifth stands for the room when everything else was speech.
    let calm = |s: &[f32]| { let mut b: Vec<f32> = s.chunks(512).map(power).collect(); b.sort_by(f32::total_cmp); b.get(b.len() / 5).copied().unwrap_or(0.0) };
    let noise = if room.len() > 8000 { calm(&room).max(power(&room) * 0.3) } else { calm(&voice) };
    let over = (db(loud) - db(noise)).clamp(0.0, 45.0);
    // A clear voice has its s and t. One from inside a pocket or over a phone line has little up there.
    let high: Vec<f32> = voice.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]) / 4.0).collect();
    let bright = db(power(&high)) - db(loud);
    let dull = (-bright - 20.0).clamp(0.0, 15.0);
    let cracks = voice.iter().filter(|x| x.abs() > 0.985).count() as f32 / voice.len() as f32;
    let quiet = (-46.0 - db(loud)).clamp(0.0, 30.0);
    let points = (over - dull * 0.6 - quiet * 0.25 - (cracks * 4000.0).min(15.0) + voice.len().min(48000) as f32 / 16000.0 * 2.0).max(1.0);
    let why = if cracks > 0.002 {
        "Too loud, so it cracks"
    } else if over < 10.0 {
        "Hears you, with a lot of noise around"
    } else if dull > 8.0 {
        "Hears you, but it sounds dull"
    } else if quiet > 0.0 {
        "Hears you clearly. It is quiet, so OpenShip turns it up"
    } else if over < 20.0 {
        "Hears you, with some noise around"
    } else {
        "Hears you clearly, with little noise"
    };
    (points, why.into(), loud)
}

#[derive(Debug, Serialize)]
pub struct Found {
    /// The best one, or nothing when nobody was heard.
    pub best: Option<Dev>,
    pub why: String,
    pub all: Vec<Ear>,
    pub blocked: bool,
}

/// Listens with every microphone at once while someone speaks, and finds the one that hears them best.
pub fn search(home: &Path, most: Duration, mut on: impl FnMut(&[Bar])) -> Found {
    let all: Vec<Dev> = now(Duration::ZERO).0.clone();
    let mut taps: Vec<(Tap, Vec<f32>)> = all.iter().filter(|d| !d.own).map(|d| (Tap::open(d), vec![])).collect();
    let vad = detector(home);
    let began = Instant::now();
    let mut checked = Instant::now();
    while began.elapsed() < most && !taps.is_empty() {
        std::thread::sleep(Duration::from_millis(90));
        let out: Vec<Bar> = taps.iter_mut().map(|(t, all)| {
            let mut top = 0f32;
            while let Some(s) = t.next(Duration::ZERO) {
                top = s.iter().fold(top, |m, x| m.max(x.abs()));
                all.extend(s);
            }
            Bar { dev: t.dev.clone(), level: bar(top), shut: t.broke(), blocked: t.blocked() }
        }).collect();
        on(&out);
        // Done as soon as someone spoke for a second and a half and then stopped.
        if began.elapsed() > Duration::from_secs(3) && checked.elapsed() > Duration::from_millis(400) {
            checked = Instant::now();
            let ended = |s: &[f32]| { let b = spoken(s, vad.as_ref()); b.iter().filter(|x| **x).count() > 47 && b.len() > 25 && b[b.len() - 25..].iter().all(|x| !x) };
            if taps.iter().filter(|t| !t.1.is_empty()).any(|t| ended(&t.1)) {
                break;
            }
        }
    }
    let blocked = taps.iter().any(|t| t.0.blocked()) || taps.iter().all(|t| t.1.iter().all(|x| *x == 0.0)) && shut_out();
    let mut ears: Vec<Ear> = taps.iter().map(|(t, s)| {
        let (points, why, voice) = if s.is_empty() { (0.0, { let w = t.why(); if w.is_empty() { "Isn't answering".into() } else { w } }, 0.0) } else { judge(s, vad.as_ref()) };
        Ear { id: t.dev.id.clone(), name: t.dev.name.clone(), points, why, voice }
    }).collect();
    ears.sort_by(|a, b| b.points.total_cmp(&a.points));
    let best = ears.first().filter(|e| e.points > 0.0).cloned();
    let why = match &best {
        Some(b) => format!("{}.", b.why),
        None if blocked => BLOCKED.into(),
        None if ears.is_empty() => "No microphone is plugged in.".into(),
        None => "No microphone heard you. Say the sentence a little louder, or look for a mute button.".into(),
    };
    Found { best: best.and_then(|b| all.into_iter().find(|d| d.id == b.id)), why, all: ears, blocked }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(id: &str, name: &str, usual: bool) -> Dev {
        named(id.into(), name.into(), usual)
    }
    fn some() -> Vec<Dev> {
        vec![dev("1", "Webcam", true), dev("2", "Headset", false), dev("3", "Stereo Mix (Realtek)", false), dev("4", "Buds Hands-Free AG Audio", false)]
    }
    fn hum(n: usize, by: f32) -> Vec<f32> {
        let mut seed = 9u32;
        (0..n).map(|_| { seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); ((seed >> 16) as f32 / 32768.0 - 1.0) * by }).collect()
    }
    /// Something like a voice: loud and quiet by turns, over a hum.
    fn talk(loud: f32, noise: f32) -> Vec<f32> {
        let mut s = hum(16000 * 4, noise);
        for (k, x) in s.iter_mut().enumerate().filter(|(k, _)| (16000..48000).contains(k)) {
            let t = k as f32 / 16000.0;
            *x += loud * (t * 180.0 * std::f32::consts::TAU).sin() * (t * 4.0 * std::f32::consts::PI).sin().abs() + loud * 0.3 * (t * 3100.0 * std::f32::consts::TAU).sin();
        }
        s
    }

    #[test]
    fn a_locked_microphone_is_the_only_one() {
        let mut all = some();
        assert_eq!(choose(&all, "2", "Headset", true, &[], &[]).unwrap().id, "2");
        // Even when it is deaf, and also when another one is better or the usual one changes.
        assert_eq!(choose(&all, "2", "Headset", true, &[("1".into(), 0.1)], &["2".into()]).unwrap().id, "2");
        all.remove(1);
        assert_eq!(choose(&all, "2", "Headset", true, &[("1".into(), 0.1)], &[]), None);
        // It comes back in another socket, with a new id.
        all.push(dev("9", "Headset", false));
        assert_eq!(choose(&all, "2", "Headset", true, &[], &[]).unwrap().id, "9");
    }

    #[test]
    fn another_one_steps_in_when_it_is_not_locked() {
        let mut all = some();
        assert_eq!(choose(&all, "2", "Headset", false, &[], &[]).unwrap().id, "2");
        assert_eq!(choose(&all, "2", "Headset", false, &[], &["2".into()]).unwrap().id, "1");
        assert_eq!(choose(&all, "2", "Headset", false, &[("2".into(), 0.1), ("4".into(), 0.1)], &["2".into()]).unwrap().id, "4");
        // Never the one that records the computer itself.
        assert_eq!(choose(&all, "2", "Headset", false, &[], &["1".into(), "2".into(), "4".into()]), None);
        all.remove(1);
        assert_eq!(choose(&all, "2", "Headset", false, &[], &[]).unwrap().id, "1");
        // Nobody picked: whatever the system uses now.
        all[0].usual = false;
        all[2].usual = true;
        assert_eq!(choose(&all, "", "", false, &[], &[]).unwrap().id, "4");
        assert_eq!(choose(&[], "", "", false, &[], &[]), None);
    }

    #[test]
    fn settings_become_wishes() {
        let w = Want::of(&HashMap::from([("mic", "2"), ("micName", "Headset"), ("micLock", "1"), ("boost", "20"), ("volume", "9"), ("micRank", "[[\"2\",0.05]]")].map(|(k, v)| (k.to_string(), v.to_string()))));
        assert_eq!((w.mic.as_str(), w.locked, w.boost, w.volume, w.rank.len()), ("2", true, Some(10.0), 2.0, 1));
        let w = Want::of(&HashMap::from([("boost".to_string(), "auto".to_string())]));
        assert_eq!((w.boost, w.locked, w.volume), (None, false, 1.0));
    }

    #[test]
    fn a_quiet_microphone_is_brought_up_and_noise_is_not() {
        let after = |s: Vec<f32>, b: &mut Boost| { let mut s = s; for c in s.chunks_mut(1600) { b.lift(c); } s };
        let mut b = Boost::new(None, None);
        after(talk(0.004, 0.00005), &mut b);
        let s = after(talk(0.004, 0.00005), &mut b);
        let loud = power(&s[20000..44000]);
        assert!((0.03..0.2).contains(&loud), "{loud}");
        // Loud enough already.
        let s = after(talk(0.3, 0.0005), &mut Boost::new(None, None));
        assert!(s.iter().all(|x| x.abs() < 0.99) && power(&s[20000..44000]) < 0.25);
        // Only a fan.
        let s = after(hum(64000, 0.02), &mut Boost::new(None, None));
        assert!(power(&s) < 0.025);
        // Known to be quiet from the last time, so the first word already counts.
        let mut b = Boost::new(None, Some(0.004));
        let s = after(talk(0.004, 0.00005), &mut b);
        assert!(power(&s[17000..20000]) > 0.03);
        // A fixed amount is just that.
        let s = after(vec![0.01; 1600], &mut Boost::new(Some(4.0), None));
        assert!((s[1599] - 0.04).abs() < 1e-3);
    }

    #[test]
    fn the_one_that_hears_best_gets_the_most_points() {
        let points = |s: &[f32]| judge(s, None);
        let near = points(&talk(0.2, 0.0005));
        let quiet = points(&talk(0.003, 0.00001));
        let noisy = points(&talk(0.05, 0.02));
        assert!(near.0 > noisy.0 && quiet.0 > noisy.0, "{near:?} {quiet:?} {noisy:?}");
        assert!(quiet.1.contains("turns it up") && noisy.1.contains("noise"), "{quiet:?} {noisy:?}");
        assert_eq!(points(&hum(64000, 0.05)).0, 0.0);
        assert_eq!(points(&[0.0; 64000]).1, "Gives no sound at all");
        let cracked: Vec<f32> = talk(0.2, 0.0005).iter().map(|x| (x * 12.0).clamp(-1.0, 1.0)).collect();
        assert!(points(&cracked).0 < near.0);
    }

    #[test]
    fn windows_saying_no_is_understood() {
        assert!(refused("It couldn't be opened: Access is denied. (os error -2147024891)") && refused("Zugriff verweigert (os error 5)"));
        assert!(!refused("The requested device is no longer available."));
    }

    fn wav(at: &Path, s: &[f32]) {
        let d: Vec<u8> = s.iter().flat_map(|x| ((x * 32000.0) as i16).to_le_bytes()).collect();
        let mut b = b"RIFF".to_vec();
        b.extend((36 + d.len() as u32).to_le_bytes());
        b.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        b.extend([16000u32.to_le_bytes(), 32000u32.to_le_bytes()].concat());
        b.extend(b"\x02\0\x10\0data");
        b.extend((d.len() as u32).to_le_bytes());
        b.extend(d);
        std::fs::write(at.with_extension("part"), b).unwrap();
        std::fs::rename(at.with_extension("part"), at).unwrap();
    }

    /// Two pretend microphones: found, locked, unplugged and back. Only this test uses OPENSHIP_MIC.
    #[test]
    fn pulling_the_cable_and_putting_it_back() {
        let t = tempfile::tempdir().unwrap();
        let (cam, set) = (t.path().join("Camera"), t.path().join("Headset"));
        for d in [&cam, &set] {
            std::fs::create_dir(d).unwrap();
        }
        std::fs::write(cam.join("noise"), "0.05").unwrap();
        std::fs::write(set.join("level"), "0.02").unwrap();
        std::fs::write(set.join("noise"), "0.00001").unwrap();
        std::env::set_var("OPENSHIP_MIC", t.path());
        let (c, h) = (cam.join("a.wav"), set.join("a.wav"));
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(500));
            [c, h].iter().for_each(|f| wav(f, &talk(0.3, 0.0)));
        });
        let f = search(Path::new("/nowhere"), Duration::from_secs(6), |_| {});
        assert_eq!(f.best.as_ref().unwrap().name, "Headset", "{f:?}");
        let id = f.best.unwrap().id;
        let want = Arc::new(Mutex::new(Want { locked: true, mic: id, mic_name: "Headset".into(), ..Want::of(&HashMap::new()) }));
        let mut l = Listener::new(want.clone());
        let mut until = |what: &str, ok: &dyn Fn(&Shown) -> bool| {
            let end = Instant::now() + Duration::from_secs(8);
            loop {
                now(Duration::from_millis(300));
                l.next();
                let s = l.shown();
                if ok(&s) {
                    return;
                }
                assert!(Instant::now() < end, "{what}: {s:?}");
            }
        };
        until("in use", &|s| s.name == "Headset" && s.woe.is_empty());
        let away = t.path().join(".Headset");
        std::fs::rename(&set, &away).unwrap();
        until("waits", &|s| s.name.is_empty() && s.woe.contains("waits for it"));
        want.lock().unwrap().locked = false;
        until("moves on", &|s| s.name == "Camera" && s.woe.contains("isn't plugged in"));
        std::fs::rename(&away, &set).unwrap();
        until("comes back", &|s| s.name == "Headset" && s.woe.is_empty());
    }

    #[test]
    fn speakers_of_any_speed_get_the_same_sound() {
        let air = Arc::new(Air::default());
        air.sound.lock().unwrap().extend((0..48000).map(|k| (k as f32 * 440.0 / 48000.0 * std::f32::consts::TAU).sin() * 0.5));
        let mut t = Tail::new(air.clone(), 44100);
        let s: Vec<f32> = (0..90).flat_map(|_| t.next(441)).collect();
        assert!(s.len() == 39690 && (power(&s) - 0.3535).abs() < 0.02, "{}", power(&s));
        // On hold nothing is lost.
        air.sound.lock().unwrap().extend([0.5; 100]);
        let n = air.sound.lock().unwrap().len();
        air.hold();
        assert_eq!((air.next(50), air.sound.lock().unwrap().len()), (vec![0.0; 50], n));
    }
}
