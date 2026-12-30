//! Every way to get a voice, and everything that keeps it quick and even.
//!
//! A voice is written "engine:id". `supertonic` came first and is always there. `kokoro` is a bigger download
//! that sounds more like a person. `file` is a Piper voice from the person's own disk. `fish`, `eleven` and
//! `cartesia` live on the internet (online.rs). A new one needs an `Engine` here and a line in `load`.
//!
//! `Booth` is what the rest of the app talks to. It keeps what was said before, gives a sentence with a buyer's
//! name in it to a voice on this computer, and does the same when an online voice is late or fails.

use crate::aloud::{ipa, spoken, Sounds};
use crate::online::{self, Final};
use crate::voice::{resample, threads, Ev, Reader};
use crate::web::cut;
use crate::words::plain;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sherpa_onnx::*;
use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

/// The ten voices that come with the first engine, by the number it knows them by.
pub const FIRST: [(&str, i32); 10] = [("June", 0), ("Ada", 1), ("Mara", 2), ("Nell", 3), ("Rosa", 4), ("Hank", 5), ("Cole", 6), ("Dean", 7), ("Omar", 8), ("Theo", 9)];
/// Kokoro's best American voices, the best one first, going by the grades that its makers give them.
pub const MORE: [(&str, i32); 8] = [("Claire", 3), ("Nina", 2), ("Tess", 9), ("Ivy", 5), ("Lena", 1), ("Grant", 16), ("Reed", 14), ("Jack", 18)];
/// Which of them are women's voices. The rest are men's.
pub const WOMEN: [&str; 10] = ["June", "Ada", "Mara", "Nell", "Rosa", "Claire", "Nina", "Tess", "Ivy", "Lena"];
pub const KOKORO: &str = "kokoro-multi-lang-v1_0";
/// What a voice says when someone tries it.
pub const SAMPLE: &str = "Group 2 of 5. Three orders, all the same. In each box, one dryer drum belt.";

const USUAL: &str = "supertonic:1";
/// How long an online voice has to begin, in thousandths of a second: at first, and the least and most that it
/// becomes once it is known how fast this one is. The free model of Fish Audio takes its time, and promises nothing.
const PATIENCE: u64 = 6000;
const PATIENT: (u64, u64) = (2500, 6000);
/// How long someone who tries a voice waits for it, or for the reason why it stays quiet. Sentences that are made
/// ahead get as long. online.rs is done before, also with its second try.
const TRYING: Duration = Duration::from_secs(40);
const REST: Duration = Duration::from_secs(300);
const ROOM: u64 = 200_000_000;
/// Goes up when sentences are made differently, so that old ones aren't played any more.
const MAKE: &str = "1";

/// A voice as it is kept in Settings. The first version kept a number.
pub fn known(v: &str) -> String {
    let ok = |e: &str| e == "supertonic" || e == "kokoro" || e == "file" || online::service(e).is_some();
    match v.split_once(':') {
        Some((e, id)) if ok(e) && !id.is_empty() => v.into(),
        None if v.parse::<i32>().is_ok_and(|n| (0..10).contains(&n)) => format!("supertonic:{v}"),
        _ => USUAL.into(),
    }
}
fn halves(v: &str) -> (&str, &str) {
    v.split_once(':').unwrap_or(("supertonic", "1"))
}
/// Whether a voice runs on this computer, so that anything may be said with it.
pub fn local(v: &str) -> bool {
    online::service(halves(v).0).is_none()
}

#[derive(Clone, PartialEq, Debug)]
pub struct Tone {
    pub voice: String,
    pub speed: f32,
    /// A voice on this computer, for what the other one can't or may not say.
    pub spare: String,
    /// Which model Fish Audio should use.
    pub model: String,
}

impl Tone {
    pub fn new(voice: &str, speed: f32, spare: &str, model: &str) -> Tone {
        let (voice, spare) = (known(voice), known(spare));
        Tone { spare: if local(&spare) && spare != voice { spare } else { USUAL.into() }, voice, speed, model: online::FISH.iter().find(|m| **m == model).unwrap_or(&online::FISH[0]).to_string() }
    }
}

/// Where things are kept.
#[derive(Clone)]
pub struct Places {
    /// The files that the app downloads.
    pub files: PathBuf,
    /// Voices that the person added.
    pub own: PathBuf,
    /// Sentences that were made before.
    pub said: PathBuf,
}

impl Places {
    pub fn of(dir: &Path) -> Places {
        Places { files: crate::voice::home(dir), own: dir.join("voices"), said: dir.join("said") }
    }
}

/// Something on this computer that turns words into sound.
trait Engine: Send + Sync {
    /// `text` has been through `spoken`. Gives back the sound and how many samples a second it has.
    fn speak(&self, text: &str, id: &str, speed: f32) -> (Vec<f32>, i32);
}

impl Engine for Reader {
    fn speak(&self, text: &str, id: &str, speed: f32) -> (Vec<f32>, i32) {
        self.read(&for_letters(text), id.parse().unwrap_or(1), speed)
    }
}

/// The first engine reads letters, and stumbles over two things that packing is full of: the A of "shelf A two",
/// which it takes for the small word, and "aisle". Written like this it gets them right.
fn for_letters(s: &str) -> String {
    let w: Vec<&str> = s.split(' ').collect();
    let code = |x: &str| crate::words::digits(&[&x.trim_end_matches([',', '.']).to_lowercase()]).is_some() || x.trim_end_matches([',', '.']).len() == 1;
    let one = |(k, x): (usize, &&str)| match x.trim_end_matches([',', '.']) {
        "A" if w.get(k + 1).map_or(k > 0, |n| code(n)) => x.replacen('A', "Ay", 1),
        y if y.eq_ignore_ascii_case("aisle") => x.replacen(y, "isle", 1),
        _ => x.to_string(),
    };
    w.iter().enumerate().map(one).collect::<Vec<_>>().join(" ")
}

/// Shared by every voice that wants sounds instead of letters. Unpacked once.
fn sounds() -> &'static Sounds {
    static S: OnceLock<Sounds> = OnceLock::new();
    S.get_or_init(Sounds::new)
}

fn at(p: PathBuf) -> Option<String> {
    Some(p.to_string_lossy().into_owned())
}
fn codes(s: &str) -> Option<Vec<Vec<i32>>> {
    Some(vec![s.chars().map(|c| c as i32).collect()])
}
fn made(a: Option<GeneratedAudio>) -> (Vec<f32>, i32) {
    a.map(|a| (a.samples().to_vec(), a.sample_rate())).unwrap_or((vec![], 24000))
}

struct Kokoro(OfflineTts);

impl Kokoro {
    fn new(files: &Path) -> Result<Kokoro> {
        let d = files.join(KOKORO);
        crate::slim::folder(&d);
        let mut c = OfflineTtsConfig::default();
        c.model.kokoro = OfflineTtsKokoroModelConfig { model: at(d.join("model.onnx")), voices: at(d.join("voices.bin")), tokens: at(d.join("tokens.txt")), lexicon: at(d.join("lexicon-us-en.txt")), ..Default::default() };
        c.model.provider = crate::slim::way(files);
        // It has more to work out than the others, so it gets more of the processor.
        c.model.num_threads = std::thread::available_parallelism().map_or(2, |n| n.get() * 3 / 4).clamp(2, 6) as i32;
        if !d.join("model.onnx").is_file() {
            bail!("These voices aren't on this computer yet.");
        }
        Ok(Kokoro(OfflineTts::create(&c).context("These voices couldn't start. Get them again under Settings.")?))
    }
}

impl Engine for Kokoro {
    fn speak(&self, text: &str, id: &str, speed: f32) -> (Vec<f32>, i32) {
        let s = sounds().say(text);
        let g = GenerationConfig { sid: id.parse().unwrap_or(3), speed: speed.clamp(0.7, 1.6), phoneme_codepoints: codes(&s), ..Default::default() };
        made(self.0.generate_with_config(text, &g, None::<fn(&[f32], f32) -> bool>))
    }
}

/// A Piper or other VITS voice from a file. Those with a word list of their own use that.
struct Filed(OfflineTts, bool);

impl Filed {
    fn new(d: &Path) -> Result<Filed> {
        let list = d.join("lexicon.txt").is_file();
        crate::slim::folder(d);
        let mut c = OfflineTtsConfig::default();
        c.model.vits = OfflineTtsVitsModelConfig { model: at(d.join("model.onnx")), tokens: at(d.join("tokens.txt")), lexicon: if list { at(d.join("lexicon.txt")) } else { None }, ..Default::default() };
        c.model.provider = d.parent().and_then(crate::slim::way);
        c.model.num_threads = threads(4);
        Ok(Filed(OfflineTts::create(&c).context("This voice couldn't start. Remove it and add it again.")?, list))
    }
}

impl Engine for Filed {
    fn speak(&self, text: &str, id: &str, speed: f32) -> (Vec<f32>, i32) {
        let sid = id.split_once('/').and_then(|i| i.1.parse().ok()).unwrap_or(0);
        let mut g = GenerationConfig { sid, speed: speed.clamp(0.7, 1.6), ..Default::default() };
        if !self.1 {
            g.phoneme_codepoints = codes(&ipa(&sounds().say(text)));
        }
        made(self.0.generate_with_config(text, &g, None::<fn(&[f32], f32) -> bool>))
    }
}

fn load(p: &Places, engine: &str) -> Result<Arc<dyn Engine>> {
    Ok(match engine.split_once(':').unwrap_or((engine, "")) {
        ("kokoro", _) => Arc::new(Kokoro::new(&p.files)?),
        ("file", slug) => Arc::new(Filed::new(&folder(p, slug)?)?),
        _ => Arc::new(Reader::new(&p.files)?),
    })
}
/// What has to be loaded for a voice. Each file is one of its own.
fn engine_of(v: &str) -> String {
    match halves(v) {
        ("file", id) => format!("file:{}", id.split('/').next().unwrap_or(id)),
        (e, _) => e.into(),
    }
}

// Evening out

fn power(s: &[f32]) -> f32 {
    (s.iter().map(|x| x * x).sum::<f32>() / s.len().max(1) as f32).sqrt()
}
/// How loud the speaking parts are, without the gaps.
pub fn loudness(s: &[f32], rate: i32) -> f32 {
    let all: Vec<f32> = s.chunks((rate as usize / 50).max(1)).map(power).collect();
    let top = all.iter().fold(0f32, |m, x| m.max(*x));
    let some: Vec<f32> = all.into_iter().filter(|x| *x > top * 0.1).collect();
    power(&some)
}
/// Every voice comes out this loud.
const LEVEL: f32 = 0.11;
fn gain(loud: f32) -> f32 {
    if loud < 1e-4 { 1.0 } else { (LEVEL / loud).clamp(0.1, 6.0) }
}
/// Louder or softer, with the tops rounded off so that nothing cracks.
pub fn amplify(s: &mut [f32], by: f32) {
    for x in s {
        let y = *x * by;
        *x = if y.abs() <= 0.7 { y } else { y.signum() * (0.7 + 0.28 * ((y.abs() - 0.7) / 0.28).tanh()) };
    }
}

/// Where the speaking starts and ends, with a little room on both sides.
fn edges(s: &[f32], rate: i32) -> Option<(usize, usize)> {
    let n = (rate as usize / 100).max(1);
    let all: Vec<f32> = s.chunks(n).map(power).collect();
    let floor = (all.iter().fold(0f32, |m, x| m.max(*x)) * 0.02).max(5e-4);
    let (a, b) = (all.iter().position(|x| *x > floor)?, all.iter().rposition(|x| *x > floor)?);
    Some(((a * n).saturating_sub(3 * n), ((b + 1 + 6) * n).min(s.len())))
}

/// A sentence without the silence around it, as loud as every other one. Empty when there is nothing to hear.
fn finish(s: &[f32], rate: i32) -> Vec<f32> {
    let Some((a, b)) = edges(s, rate) else { return vec![] };
    let mut s = s[a..b].to_vec();
    let by = gain(loudness(&s, rate));
    amplify(&mut s, by);
    let n = (rate as usize / 200).min(s.len() / 2);
    let len = s.len();
    for k in 0..n {
        s[k] *= k as f32 / n as f32;
        s[len - 1 - k] *= k as f32 / n as f32;
    }
    s
}

/// The same evening out for sound that is still arriving. It starts from how loud this voice was before.
struct Live {
    by: Option<f32>,
    held: Vec<f32>,
    begun: bool,
}

impl Live {
    fn new(by: Option<f32>) -> Live {
        Live { by, held: vec![], begun: false }
    }
    fn add(&mut self, s: Vec<f32>, rate: i32) -> Vec<f32> {
        self.held.extend(s);
        if !self.begun {
            // The first voice ever heard from a service waits a moment longer, to be measured.
            let Some((a, b)) = edges(&self.held, rate).filter(|(a, b)| b - a > rate as usize / if self.by.is_some() { 25 } else { 4 }) else { return vec![] };
            let by = *self.by.get_or_insert_with(|| gain(loudness(&self.held[a..b], rate)));
            self.begun = true;
            self.held.drain(..a);
            debug_assert!(by > 0.0);
        }
        let mut out = std::mem::take(&mut self.held);
        amplify(&mut out, self.by.unwrap_or(1.0));
        out
    }
    fn end(&mut self, rate: i32) -> Vec<f32> {
        if self.begun { vec![] } else { finish(&std::mem::take(&mut self.held), rate) }
    }
}

/// Makes speech quicker or slower without changing its pitch, for voices that only know one speed.
/// Pieces of 30 ms are laid over each other where they fit best.
struct Stretch {
    speed: f64,
    win: usize,
    held: Vec<f32>,
    at: f64,
    last: Vec<f32>,
}

impl Stretch {
    fn new(speed: f32, rate: i32) -> Stretch {
        let win = rate as usize * 3 / 100 / 2 * 2;
        Stretch { speed: speed.into(), win, held: vec![], at: 0.0, last: vec![] }
    }
    fn add(&mut self, s: &[f32]) -> Vec<f32> {
        if (self.speed - 1.0).abs() < 0.02 {
            return s.to_vec();
        }
        self.held.extend_from_slice(s);
        let (half, look) = (self.win / 2, self.win / 3);
        let mut out = vec![];
        while self.held.len() > self.at as usize + 2 * look + self.win {
            let from = self.at as usize;
            let best = if self.last.is_empty() {
                from
            } else {
                // Every fourth sample is enough to find the place.
                let fit = |o: usize| { let (mut a, mut b) = (0f32, 1e-6f32); for k in (0..half).step_by(4) { let x = self.held[o + k]; a += x * self.last[k]; b += x * x; } a / b.sqrt() };
                (from..from + 2 * look).step_by(2).map(|o| (o, fit(o))).max_by(|a, b| a.1.total_cmp(&b.1)).map_or(from, |b| b.0)
            };
            for k in 0..half {
                let w = k as f32 / half as f32;
                let old = self.last.get(k).copied().unwrap_or(self.held[best + k]);
                out.push(old * (1.0 - w) + self.held[best + k] * w);
            }
            self.last = self.held[best + half..best + self.win].to_vec();
            self.at += half as f64 * self.speed;
            let gone = (self.at as usize).min(self.held.len());
            self.held.drain(..gone);
            self.at -= gone as f64;
        }
        out
    }
    fn end(&mut self) -> Vec<f32> {
        if (self.speed - 1.0).abs() < 0.02 {
            return vec![];
        }
        let quiet = vec![0.0; self.win * 3];
        self.add(&quiet)
    }
}

// What was said before

/// Sentences on disk, named so that nobody can read from the outside what they say.
struct Shelf {
    dir: PathBuf,
    room: u64,
    used: Mutex<Option<u64>>,
}

fn name_for(voice: &str, speed: f32, model: &str, text: &str) -> String {
    let mut h = Sha256::new();
    for p in [MAKE, voice, &format!("{speed:.2}"), model, text] {
        h.update(p);
        h.update([0]);
    }
    h.finalize().iter().take(16).map(|b| format!("{b:02x}")).collect()
}

/// What came over the internet has the service in its name, so that it can go when someone starts over there.
fn shelf_name(service: &str, voice: &str, speed: f32, model: &str, text: &str) -> String {
    format!("{service}-{}", name_for(voice, speed, model, text))
}
/// Takes the sentences of one service off the disk. Those without a service in their name are from this computer, or
/// from before version 0.24, and are made again when they are needed.
pub fn clear_said(p: &Places, service: &str) {
    for f in std::fs::read_dir(&p.said).into_iter().flatten().flatten() {
        let n = f.file_name().to_string_lossy().into_owned();
        if n.starts_with(&format!("{service}-")) || !n.contains('-') {
            let _ = std::fs::remove_file(f.path());
        }
    }
}

impl Shelf {
    fn get(&self, name: &str) -> Option<(Vec<f32>, i32)> {
        let p = self.dir.join(format!("{name}.pcm"));
        let b = std::fs::read(&p).ok().filter(|b| b.len() > 4)?;
        // Used again, so it stays longer.
        let _ = std::fs::File::options().append(true).open(&p).and_then(|f| f.set_modified(SystemTime::now()));
        let rate = i32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        (8000..=96000).contains(&rate).then(|| (b[4..].chunks_exact(2).map(|c| f32::from(i16::from_le_bytes([c[0], c[1]])) / 32767.0).collect(), rate))
    }

    /// Keeping a sentence is only for speed, so when it can't be done nothing is said about it.
    fn put(&self, name: &str, s: &[f32], rate: i32) {
        let mut b = rate.to_le_bytes().to_vec();
        b.extend(s.iter().flat_map(|x| ((x.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()));
        let mut used = self.used.lock().unwrap();
        let tmp = self.dir.join(format!("{name}.part"));
        if std::fs::create_dir_all(&self.dir).and_then(|()| std::fs::write(&tmp, &b)).and_then(|()| std::fs::rename(&tmp, self.dir.join(format!("{name}.pcm")))).is_err() {
            let _ = std::fs::remove_file(tmp);
            return;
        }
        let now = used.map_or_else(|| self.all().iter().map(|f| f.1).sum(), |u| u + b.len() as u64);
        *used = Some(if now > self.room { self.clear_to(self.room * 9 / 10) } else { now });
    }
    fn all(&self) -> Vec<(SystemTime, u64, PathBuf)> {
        std::fs::read_dir(&self.dir).into_iter().flatten().flatten().filter_map(|f| { let m = f.metadata().ok()?; m.is_file().then(|| (m.modified().unwrap_or(SystemTime::UNIX_EPOCH), m.len(), f.path())) }).collect()
    }
    /// The ones that weren't used for the longest time go first.
    fn clear_to(&self, room: u64) -> u64 {
        let mut all = self.all();
        all.sort();
        let mut used: u64 = all.iter().map(|f| f.1).sum();
        for (_, n, p) in all {
            if used <= room {
                break;
            }
            if std::fs::remove_file(p).is_ok() {
                used -= n;
            }
        }
        used
    }
}

// Who it is for

/// The buyers' names, addresses and order numbers. A sentence with any of it stays on this computer.
#[derive(Default)]
pub struct Secrets {
    words: HashSet<String>,
    phrases: Vec<String>,
    numbers: HashSet<String>,
}

impl Secrets {
    /// `who` are names, streets and towns, `numbers` are order numbers, ZIP codes and phone numbers, and
    /// `things` are the names of products and places, whose words are no secret even when a buyer is called White.
    pub fn new(who: &[String], numbers: &[String], things: &[String]) -> Secrets {
        let open: HashSet<String> = things.iter().flat_map(|t| plain(t).split(' ').map(String::from).collect::<Vec<_>>()).collect();
        let mut s = Secrets::default();
        for w in who {
            let p = plain(w);
            s.words.extend(p.split(' ').filter(|x| x.chars().count() > 1 && !open.contains(*x) && !SMALL.contains(x) && !x.bytes().all(|b| b.is_ascii_digit())).map(String::from));
            if p.len() > 1 {
                s.phrases.push(format!(" {p} "));
            }
        }
        s.phrases.sort();
        s.phrases.dedup();
        for n in numbers {
            let d: String = n.chars().filter(char::is_ascii_digit).collect();
            if d.len() >= 4 {
                s.numbers.insert(d[d.len() - 4..].into());
                s.numbers.insert(d);
            }
        }
        s
    }

    /// Whole phrases that stay here too, already as `plain` writes them.
    pub fn with(mut self, more: Vec<String>) -> Secrets {
        self.phrases.extend(more.into_iter().map(|p| format!(" {p} ")));
        self.phrases.sort();
        self.phrases.dedup();
        self
    }

    pub fn has(&self, sentence: &str) -> bool {
        let p = plain(sentence);
        let w: Vec<&str> = p.split(' ').collect();
        let number = |x: &str| x.bytes().any(|b| b.is_ascii_digit()) || crate::words::digits(&[x]).is_some();
        // "Order 10 42", "order number 7", "an order ending in 1 0 0 4".
        let order = w.iter().enumerate().any(|(k, x)| *x == "order" && w[k + 1..].iter().find(|y| !["number", "no", "ending", "in", "with"].contains(y)).is_some_and(|y| number(y)));
        let runs: Vec<String> = p.split(|c: char| !c.is_ascii_digit() && c != ' ').map(|r| r.replace(' ', "")).filter(|r| r.len() >= 4).collect();
        order || sentence.contains('@') || w.iter().any(|x| self.words.contains(*x)) || runs.iter().any(|r| self.numbers.contains(r)) || { let p = format!(" {p} "); self.phrases.iter().any(|q| p.contains(q.as_str())) }
    }
}
/// Too small or too common to give anyone away on their own. A whole name with one of these in it still counts.
const SMALL: &[&str] = &["the", "of", "and", "in", "on", "to", "at", "apt", "unit", "box", "po", "st", "ave", "rd", "dr", "ln", "ct", "north", "south", "east", "west", "street", "road", "avenue", "drive", "lane", "court", "way", "jr", "sr", "mr", "mrs", "ms", "no", "all", "or", "an", "is", "it"];

// The booth

type Key = (String, String);
/// Service, voice, model, text and speed, and where the sound goes. It is online::speak, except in tests.
type Ask = fn(&str, &str, &str, &str, f32, &mut dyn FnMut(Vec<f32>)) -> Result<()>;

pub struct Booth {
    places: Places,
    /// The two engines that were used last.
    local: Mutex<VecDeque<(String, Arc<dyn Engine>)>>,
    shelf: Arc<Shelf>,
    /// The last sentences, ready for the speakers. The oldest makes room.
    fresh: Arc<Mutex<VecDeque<(Key, Arc<Vec<f32>>)>>>,
    /// Sentences that are being made at this moment.
    making: Arc<(Mutex<HashSet<Key>>, Condvar)>,
    secrets: Mutex<Secrets>,
    trust: Arc<Trust>,
    /// How much louder each online voice has to be.
    gains: Arc<Mutex<Vec<(String, f32)>>>,
    pub rate: AtomicI32,
    ask: Ask,
    patience: Arc<AtomicU64>,
}

/// How an online voice has been doing.
struct Trust {
    now: Mutex<Lately>,
    tell: Sender<Ev>,
}
#[derive(Default)]
struct Lately {
    /// How often in a row it let us down.
    misses: u32,
    /// Until when it is left alone.
    until: Option<Instant>,
    /// It works, but takes too long to begin. Then it still makes what comes next.
    slow: bool,
    /// What it said was wrong, which says more than that nothing came in time.
    why: String,
}

impl Trust {
    fn resting(&self, ahead: bool) -> bool {
        let m = self.now.lock().unwrap();
        m.until.is_some_and(|u| u > Instant::now()) && !(m.slow && ahead)
    }

    /// It said no, or broke off. `counted` is for a sentence that was already given up on because it was late.
    fn failed(&self, service: &str, why: &anyhow::Error, counted: bool) {
        let mut m = self.now.lock().unwrap();
        m.why = cut(&why.to_string());
        if m.until.is_some_and(|u| u > Instant::now()) {
            // It was only thought to be slow. Now the real reason is there.
            if m.slow {
                self.rest(service, &mut m, false);
            }
            return;
        }
        m.misses += u32::from(!counted);
        if m.misses >= 3 || why.downcast_ref::<Final>().is_some() {
            self.rest(service, &mut m, false);
        }
    }

    fn late(&self, service: &str, waited: Duration) {
        let mut m = self.now.lock().unwrap();
        if m.until.is_some_and(|u| u > Instant::now()) {
            return;
        }
        m.misses += 1;
        if m.misses >= 3 {
            let slow = m.why.is_empty();
            if slow {
                m.why = format!("{} takes longer than {} seconds to begin.", online::service(service).map_or("The online voice", |s| s.name), waited.as_secs().max(1));
            }
            self.rest(service, &mut m, slow);
        }
    }

    fn rest(&self, service: &str, m: &mut Lately, slow: bool) {
        let more = if slow { "A voice on this computer reads what isn't ready yet." } else { "A voice on this computer reads for the next five minutes." };
        let test = if service == "fish" { " Test Fish Audio under Settings, Voice, shows more." } else { "" };
        let _ = self.tell.send(Ev::Notice(format!("{} {more}{test}", m.why)));
        *m = Lately { until: Some(Instant::now() + REST), slow, ..Lately::default() };
    }

    /// A whole sentence came. `soon` is false when it would have been too late to be heard.
    fn answered(&self, soon: bool) {
        let mut m = self.now.lock().unwrap();
        if m.slow && !soon {
            return;
        }
        // The line on the screen goes away once the online voice is back.
        if m.until.is_some() {
            let _ = self.tell.send(Ev::Notice(String::new()));
        }
        *m = Lately::default();
    }
}

/// Takes a sentence off the list of those that are being made, however that ends.
struct Doing(Arc<(Mutex<HashSet<Key>>, Condvar)>, Key);
impl Drop for Doing {
    fn drop(&mut self) {
        self.0 .0.lock().unwrap().remove(&self.1);
        self.0 .1.notify_all();
    }
}

fn keep(fresh: &Mutex<VecDeque<(Key, Arc<Vec<f32>>)>>, key: Key, s: Arc<Vec<f32>>) {
    let mut f = fresh.lock().unwrap();
    if f.len() >= 20 {
        f.pop_front();
    }
    f.push_back((key, s));
}

impl Booth {
    /// Fails only when no voice at all can start.
    pub fn new(places: Places, tone: &Tone, tell: Sender<Ev>) -> Result<Booth> {
        let shelf = Shelf { dir: places.said.clone(), room: ROOM, used: Mutex::default() };
        let b = Booth { places, local: Mutex::default(), shelf: shelf.into(), fresh: Default::default(), making: Default::default(), secrets: Mutex::default(), trust: Trust { now: Mutex::default(), tell }.into(), gains: Default::default(), rate: 24000.into(), ask: online::speak, patience: Arc::new(PATIENCE.into()) };
        let first = if local(&tone.voice) { &tone.voice } else { &tone.spare };
        if let Err(e) = b.engine(&engine_of(first)) {
            if engine_of(first) == "supertonic" {
                return Err(e);
            }
            b.engine("supertonic")?;
            let _ = b.trust.tell.send(Ev::Notice(e.to_string()));
        }
        Ok(b)
    }

    pub fn secrets(&self, s: Secrets) {
        *self.secrets.lock().unwrap() = s;
    }

    fn engine(&self, name: &str) -> Result<Arc<dyn Engine>> {
        let mut all = self.local.lock().unwrap();
        if let Some(n) = all.iter().position(|e| e.0 == name) {
            let e = all.remove(n).unwrap();
            all.push_back(e);
        } else {
            all.push_back((name.into(), load(&self.places, name)?));
            // Each of them takes room in memory.
            if all.len() > 2 {
                all.pop_front();
            }
        }
        Ok(all.back().unwrap().1.clone())
    }

    /// Someone picked a voice or changed a key, so the last trouble no longer says anything.
    pub fn forgive(&self) {
        *self.trust.now.lock().unwrap() = Lately::default();
    }

    /// Starts over with one service: what it said, how loud it was and how long it took are gone.
    pub fn forget(&self, service: &str) {
        let own = format!("{service}:");
        self.fresh.lock().unwrap().retain(|f| !f.0 .0.starts_with(&own));
        self.gains.lock().unwrap().retain(|g| !g.0.starts_with(&own));
        self.patience.store(PATIENCE, SeqCst);
        *self.shelf.used.lock().unwrap() = None;
        self.forgive();
    }

    /// Takes in sound that an online voice made for a test, so that it is what is heard next. False when it is silent.
    pub fn take(&self, s: &str, t: &Tone, sound: &[f32]) -> bool {
        let (service, _) = halves(&t.voice);
        let mut change = Stretch::new(t.speed, online::RATE);
        let mut all = change.add(sound);
        all.extend(change.end());
        let a = finish(&all, online::RATE);
        if a.is_empty() {
            return false;
        }
        let key = (format!("{} {:.2} {}", t.voice, t.speed, if service == "fish" { t.model.as_str() } else { "" }), s.to_string());
        self.fresh.lock().unwrap().retain(|f| f.0 != key);
        keep(&self.fresh, key, Arc::new(resample(&a, online::RATE, self.rate.load(SeqCst))));
        true
    }

    /// Makes one sentence and hands it to `on` in pieces, as early as there are any. `on` gives back false once
    /// nobody wants to hear it any more. `ahead` is for later, so there is no hurry and nothing to hand on.
    pub fn make(&self, s: &str, t: &Tone, ahead: bool, on: &mut dyn FnMut(&[f32]) -> bool) {
        let secret = self.secrets.lock().unwrap().has(s);
        if local(&t.voice) {
            if !self.here(s, &t.voice, t, secret, on) && t.voice != t.spare {
                self.here(s, &t.spare, t, secret, on);
            }
            return;
        }
        if secret || !self.there(s, t, ahead, on) {
            self.here(s, &t.spare, t, secret, on);
        }
    }

    /// Plays it when it was made before. Waits for it while someone else is making it, but no longer than `most`.
    fn before(&self, key: &Key, name: Option<&str>, most: Duration, on: &mut dyn FnMut(&[f32]) -> bool) -> std::result::Result<bool, Doing> {
        let end = Instant::now() + most;
        let mut now = self.making.0.lock().unwrap();
        loop {
            let hit = self.fresh.lock().unwrap().iter().find(|f| &f.0 == key).map(|f| f.1.clone());
            if let Some(a) = hit {
                drop(now);
                on(&a);
                return Ok(true);
            }
            if !now.contains(key) {
                break;
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(false);
            }
            now = self.making.1.wait_timeout(now, left).unwrap().0;
        }
        now.insert(key.clone());
        drop(now);
        let mine = Doing(self.making.clone(), key.clone());
        if let Some((a, r)) = name.and_then(|n| self.shelf.get(n)) {
            let a = Arc::new(resample(&a, r, self.rate.load(SeqCst)));
            keep(&self.fresh, key.clone(), a.clone());
            drop(mine);
            on(&a);
            return Ok(true);
        }
        Err(mine)
    }

    /// For someone who tries an online voice: gets every sentence before the first one is said, so that no other
    /// voice steps in, and says what is wrong when nothing comes. Gives back how long the first one took to begin.
    pub fn fetch(self: &Arc<Self>, all: Vec<String>, t: &Tone) -> Result<Option<Duration>> {
        if local(&t.voice) {
            return Ok(None);
        }
        let (service, voice) = halves(&t.voice);
        let (to, done) = channel();
        for (n, s) in all.iter().cloned().enumerate() {
            let (b, t, to, service, voice) = (self.clone(), t.clone(), to.clone(), service.to_string(), voice.to_string());
            std::thread::spawn(move || {
                let model = if service == "fish" { t.model.as_str() } else { "" };
                let key = (format!("{} {:.2} {model}", t.voice, t.speed), s.clone());
                let name = shelf_name(&service, &t.voice, t.speed, model, &s);
                let mine = match b.before(&key, Some(&name), TRYING, &mut |_| true) {
                    Ok(_) => return to.send((n, Ok(None))),
                    Err(m) => m,
                };
                let pace = online::service(&service).map_or(1.0, |x| x.pace(t.speed, &t.model));
                let (mut change, mut sound, mut first, asked) = (Stretch::new(t.speed / pace, online::RATE), vec![], None, Instant::now());
                let r = (b.ask)(&service, &voice, &t.model, &spoken(&s), pace, &mut |p| {
                    first.get_or_insert_with(|| asked.elapsed());
                    sound.extend(change.add(&p));
                });
                sound.extend(change.end());
                let a = finish(&sound, online::RATE);
                let r = r.and_then(|()| if a.is_empty() { Err(anyhow::anyhow!("Only silence came back. Try another voice.")) } else { Ok(first) });
                if r.is_ok() {
                    keep(&b.fresh, key, Arc::new(resample(&a, online::RATE, b.rate.load(SeqCst))));
                    b.shelf.put(&name, &a, online::RATE);
                }
                drop(mine);
                to.send((n, r))
            });
        }
        let end = Instant::now() + TRYING;
        let mut took = None;
        for _ in 0..all.len() {
            let (_, r) = done.recv_timeout(end.saturating_duration_since(Instant::now())).map_err(|_| anyhow::anyhow!("{} took more than {} seconds to answer.", online::service(service).map_or("It", |s| s.name), TRYING.as_secs()))?;
            took = took.max(r?);
        }
        if let Some(d) = took {
            self.patience.store((d.as_millis() as u64 * 3 / 2 + 300).clamp(PATIENT.0, PATIENT.1), SeqCst);
        }
        self.trust.answered(true);
        Ok(took)
    }

    /// With a voice on this computer. False when it couldn't.
    fn here(&self, s: &str, voice: &str, t: &Tone, secret: bool, on: &mut dyn FnMut(&[f32]) -> bool) -> bool {
        let key = (format!("{voice} {:.2}", t.speed), s.to_string());
        let name = name_for(voice, t.speed, "", s);
        let name = (!secret).then_some(name.as_str());
        let mine = match self.before(&key, name, Duration::from_secs(20), on) {
            Ok(done) => return done,
            Err(m) => m,
        };
        let Ok(e) = self.engine(&engine_of(voice)) else { return false };
        let (a, r) = e.speak(&spoken(s), halves(voice).1, t.speed);
        let a = finish(&a, r);
        if a.is_empty() {
            return false;
        }
        let out = Arc::new(resample(&a, r, self.rate.load(SeqCst)));
        keep(&self.fresh, key, out.clone());
        drop(mine);
        on(&out);
        if let Some(n) = name {
            self.shelf.put(n, &a, r);
        }
        true
    }

    /// With an online voice. False when it was late, broke off or is resting. What was sent is paid for, so a
    /// sentence that comes too late, or that nobody waits for any more, is still kept for the next time.
    fn there(&self, s: &str, t: &Tone, ahead: bool, on: &mut dyn FnMut(&[f32]) -> bool) -> bool {
        let (service, voice) = halves(&t.voice);
        let model = if service == "fish" { t.model.as_str() } else { "" };
        let key = (format!("{} {:.2} {model}", t.voice, t.speed), s.to_string());
        let name = shelf_name(service, &t.voice, t.speed, model, s);
        let patience = Duration::from_millis(self.patience.load(SeqCst));
        let mine = match self.before(&key, Some(&name), if ahead { TRYING } else { patience }, on) {
            Ok(done) => return done,
            Err(m) => m,
        };
        if self.trust.resting(ahead) {
            return false;
        }
        let Some(pace) = online::service(service).map(|x| x.pace(t.speed, &t.model)) else { return false };
        let (to, parts) = channel::<Result<Vec<f32>>>();
        let rate = self.rate.load(SeqCst);
        let (shelf, fresh, gains) = (self.shelf.clone(), self.fresh.clone(), self.gains.clone());
        let (service, voice, model, text, key2, tone) = (service.to_string(), voice.to_string(), t.model.clone(), spoken(s), key, t.voice.clone());
        let left = t.speed / pace;
        let (name_of, ask, learnt, trust) = (service.clone(), self.ask, self.patience.clone(), self.trust.clone());
        std::thread::spawn(move || {
            let mut change = Stretch::new(left, online::RATE);
            let mut all: Vec<f32> = vec![];
            let asked = Instant::now();
            let mut one = |p: Vec<f32>| {
                if all.is_empty() {
                    learnt.store((asked.elapsed().as_millis() as u64 * 3 / 2 + 300).clamp(PATIENT.0, PATIENT.1), SeqCst);
                }
                all.extend_from_slice(&p);
                let _ = to.send(Ok(p));
            };
            let r = ask(&service, &voice, &model, &text, pace, &mut |p| one(change.add(&p)));
            // When nobody waits any more, why it went wrong still counts.
            let bad = |e: anyhow::Error| if let Err(std::sync::mpsc::SendError(Err(e))) = to.send(Err(e)) { trust.failed(&service, &e, true) };
            if let Err(e) = r {
                bad(e);
                return drop(mine);
            }
            one(change.end());
            let loud = edges(&all, online::RATE).map_or(0.0, |(a, b)| loudness(&all[a..b], online::RATE));
            let a = finish(&all, online::RATE);
            if a.is_empty() {
                bad(anyhow::anyhow!("{} sent only silence.", online::service(&service).map_or("The online voice", |s| s.name)));
                return drop(mine);
            }
            {
                let mut g = gains.lock().unwrap();
                match g.iter_mut().find(|g| g.0 == tone) {
                    Some(g) => g.1 = g.1 * 0.7 + gain(loud) * 0.3,
                    None => g.push((tone, gain(loud))),
                }
            }
            keep(&fresh, key2, Arc::new(resample(&a, online::RATE, rate)));
            drop(mine);
            shelf.put(&name, &a, online::RATE);
        });
        let known = self.gains.lock().unwrap().iter().find(|g| g.0 == t.voice).map(|g| g.1);
        let mut live = Live::new(known);
        let turn = (rate != online::RATE).then(|| LinearResampler::create(online::RATE, rate)).flatten();
        let shape = |s: &[f32], end: bool| turn.as_ref().map_or_else(|| s.to_vec(), |t| t.resample(s, end));
        let begun = Instant::now();
        let mut heard = false;
        let mut first = None;
        loop {
            // Once it has started, a gap may be longer: what already came is still playing.
            let wait = if ahead { TRYING } else if heard { Duration::from_secs(3) } else { patience.saturating_sub(begun.elapsed()) };
            match parts.recv_timeout(wait) {
                Ok(Ok(p)) => {
                    first.get_or_insert_with(|| begun.elapsed());
                    if ahead {
                        continue;
                    }
                    let p = live.add(p, online::RATE);
                    if p.is_empty() {
                        continue;
                    }
                    heard = true;
                    if !on(&shape(&p, false)) {
                        return true;
                    }
                }
                Ok(Err(e)) => {
                    self.trust.failed(&name_of, &e, false);
                    return false;
                }
                Err(RecvTimeoutError::Disconnected) => {
                    self.trust.answered(first.unwrap_or_default() < Duration::from_millis(PATIENT.1));
                    if !ahead {
                        on(&shape(&live.end(online::RATE), true));
                    }
                    return true;
                }
                Err(RecvTimeoutError::Timeout) => {
                    self.trust.late(&name_of, patience);
                    return false;
                }
            }
        }
    }
}

// Voices from a file

/// A folder of a voice that was added. Its name holds nothing that could lead elsewhere.
fn folder(p: &Places, slug: &str) -> Result<PathBuf> {
    if slug.is_empty() || !slug.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
        bail!("That voice is gone.");
    }
    Ok(p.own.join(slug))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct One {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub about: String,
    /// "woman", "man", or nothing when it isn't known. The list is sorted by it.
    #[serde(default)]
    pub who: String,
}

/// The voices that came from files. One with many speakers shows the first ten.
pub fn filed(p: &Places) -> Vec<One> {
    let mut out = vec![];
    for d in std::fs::read_dir(&p.own).into_iter().flatten().flatten() {
        let slug = d.file_name().to_string_lossy().into_owned();
        let Some(v) = std::fs::read(d.path().join("voice.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { continue };
        let (name, many) = (v["name"].as_str().unwrap_or("Voice"), v["speakers"].as_u64().unwrap_or(1));
        if many < 2 {
            out.push(One { id: format!("file:{slug}"), name: name.into(), about: String::new(), who: String::new() });
        } else {
            out.extend((0..many.min(10)).map(|n| One { id: format!("file:{slug}/{n}"), name: format!("{name} {}", n + 1), about: String::new(), who: String::new() }));
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}
pub fn drop_file(p: &Places, id: &str) -> Result<()> {
    let slug = id.trim_start_matches("file:").split('/').next().unwrap_or("");
    std::fs::remove_dir_all(folder(p, slug)?).context("That voice couldn't be removed. Turn the voice off first.")
}

/// Reads the notes that a model file carries about itself. Without them the engine would take the whole app down.
fn notes(b: &[u8]) -> Option<Vec<(String, String)>> {
    fn whole(b: &[u8], i: &mut usize) -> Option<u64> {
        let (mut r, mut s) = (0u64, 0);
        loop {
            let c = *b.get(*i)?;
            *i += 1;
            r |= u64::from(c & 127).checked_shl(s)?;
            s += 7;
            if c < 128 {
                return Some(r);
            }
        }
    }
    fn parts<'a>(b: &'a [u8], mut on: impl FnMut(u64, &'a [u8])) -> Option<()> {
        let mut i = 0;
        while i < b.len() {
            let t = whole(b, &mut i)?;
            let from = i;
            match t & 7 {
                0 => _ = whole(b, &mut i)?,
                1 => i += 8,
                5 => i += 4,
                2 => {
                    let n = whole(b, &mut i)? as usize;
                    let part = b.get(i..i.checked_add(n)?)?;
                    on(t >> 3, part);
                    i += n;
                }
                _ => return None,
            }
            if i > b.len() || i <= from && i == 0 {
                return None;
            }
        }
        Some(())
    }
    let mut out = vec![];
    parts(b, |n, p| {
        if n == 14 {
            let mut kv = [String::new(), String::new()];
            let _ = parts(p, |n, s| if let 1 | 2 = n { kv[n as usize - 1] = String::from_utf8_lossy(s).into_owned() });
            let [k, v] = kv;
            out.push((k, v));
        }
    })?;
    Some(out)
}
/// The same notes, to go at the end of a model file that has none.
fn note(k: &str, v: &str) -> Vec<u8> {
    let part = |n: u8, s: &str| [&[n << 3 | 2, s.len() as u8][..], s.as_bytes()].concat();
    let body = [part(1, k), part(2, v)].concat();
    [&[14 << 3 | 2, body.len() as u8][..], &body].concat()
}

const WHICH: &str = "OpenShip can use Piper voices. Each one has a file that ends in .onnx, and one that ends in .onnx.json or is called tokens.txt.";
const MOST: u64 = 700_000_000;

/// Files of a voice, wherever they came from: the model, and the small ones that belong to it.
struct Kit {
    name: String,
    model: PathBuf,
    small: Vec<PathBuf>,
}

fn kit(dir: &Path, only: Option<&Path>) -> Result<Kit> {
    let all: Vec<PathBuf> = std::fs::read_dir(dir).context("That folder can't be opened.")?.flatten().map(|f| f.path()).filter(|f| f.is_file()).collect();
    let is = |f: &Path, e: &str| f.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().ends_with(e));
    let models: Vec<&PathBuf> = all.iter().filter(|f| is(f, ".onnx") && only.is_none_or(|o| o == f.as_path())).collect();
    if models.is_empty() {
        // Many archives hold one folder with everything in it.
        let subs: Vec<PathBuf> = std::fs::read_dir(dir)?.flatten().map(|f| f.path()).filter(|f| f.is_dir() && std::fs::read_dir(f).is_ok_and(|d| d.flatten().any(|f| is(&f.path(), ".onnx")))).collect();
        return if let [d] = &subs[..] { kit(d, None) } else { bail!("There is no voice in there. {WHICH}") };
    }
    if all.iter().any(|f| is(f, "voices.bin")) || models.len() > 1 {
        bail!("{}", if models.len() > 1 { "There is more than one model in there. Pick the one .onnx file instead of the folder." } else { "That is another kind of voice. OpenShip can use Piper voices." });
    }
    let model = models[0].clone();
    let own = format!("{}.json", model.file_name().unwrap_or_default().to_string_lossy());
    let small = all.iter().filter(|f| f.file_name().is_some_and(|n| [own.as_str(), "tokens.txt", "lexicon.txt"].contains(&n.to_string_lossy().as_ref()))).cloned().collect();
    Ok(Kit { name: model.file_stem().unwrap_or_default().to_string_lossy().into_owned(), model, small })
}

/// Only the files that a voice needs come out of an archive, and never past its own folder.
fn unpack(from: &Path, to: &Path) -> Result<()> {
    let f = std::io::BufReader::new(std::fs::File::open(from).context("That file can't be opened.")?);
    let low = from.to_string_lossy().to_lowercase();
    let r: Box<dyn std::io::Read> = if low.ends_with("bz2") { Box::new(bzip2::read::BzDecoder::new(f)) } else if low.ends_with("gz") { Box::new(flate2::read::GzDecoder::new(f)) } else { Box::new(f) };
    let broken = "That archive is damaged, or it isn't one. Download it again.";
    let mut left = MOST;
    for e in tar::Archive::new(r).entries().context(broken)? {
        let mut e = e.context(broken)?;
        let name = e.path().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default();
        if !e.header().entry_type().is_file() || !(name.ends_with(".onnx") || name.ends_with(".onnx.json") || ["tokens.txt", "lexicon.txt", "voices.bin"].contains(&name.as_str())) {
            continue;
        }
        left = left.checked_sub(e.size()).context("That is too big for a voice.")?;
        std::io::copy(&mut e, &mut std::fs::File::create(to.join(name))?).context(broken)?;
    }
    Ok(())
}

/// "en_US-hfc_female-medium" is called "Hfc female".
fn nice(stem: &str) -> String {
    let s = stem.trim_start_matches("vits-").trim_start_matches("piper-");
    let part = s.split('-').find(|p| !p.is_empty() && !(p.len() == 5 && p.as_bytes()[2] == b'_') && !["low", "medium", "high", "x_low", "int8", "fp16", "model"].contains(p)).unwrap_or("My voice");
    let w = part.replace('_', " ");
    let mut c = w.chars();
    c.next().map_or_else(|| "My voice".into(), |f| f.to_uppercase().chain(c).take(40).collect())
}

/// Adds a voice from a folder, an archive or one .onnx file. `check` tries it out where a crash does no harm.
pub fn add(p: &Places, from: &Path, check: impl Fn(&Path) -> Result<()>) -> Result<One> {
    std::fs::create_dir_all(&p.own)?;
    let tmp = p.own.join(".new");
    let _ = std::fs::remove_dir_all(&tmp);
    let r = (|| {
        let (raw, new) = (tmp.join("raw"), tmp.join("voice"));
        std::fs::create_dir_all(&raw)?;
        std::fs::create_dir_all(&new)?;
        let k = if from.is_dir() {
            kit(from, None)?
        } else if from.extension().is_some_and(|e| e.eq_ignore_ascii_case("onnx")) {
            kit(from.parent().context("That file can't be opened.")?, Some(from))?
        } else {
            unpack(from, &raw)?;
            kit(&raw, None)?
        };
        if std::fs::metadata(&k.model)?.len() > MOST {
            bail!("That is too big for a voice.");
        }
        let mut model = std::fs::read(&k.model).context("That file can't be opened.")?;
        let notes = notes(&model).context("The .onnx file is damaged. Download it again.")?;
        let has = |n: &str| notes.iter().find(|x| x.0 == n).map(|x| x.1.clone());
        let read = |n: &str| k.small.iter().find(|f| f.to_string_lossy().ends_with(n)).and_then(|f| std::fs::read_to_string(f).ok());
        let about: Value = read(".onnx.json").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let (mut tokens, mut speakers) = (read("tokens.txt"), has("n_speakers").and_then(|n| n.parse::<u64>().ok()).unwrap_or(1));
        let lang = about["language"]["code"].as_str().or(about["espeak"]["voice"].as_str()).map(String::from).or_else(|| has("voice")).or_else(|| has("language")).unwrap_or("en".into());
        if !lang.to_lowercase().starts_with("en") {
            bail!("That voice speaks another language. What OpenShip reads out is in English.");
        }
        if let Some(ids) = about["phoneme_id_map"].as_object() {
            if tokens.is_none() {
                tokens = Some(ids.iter().filter_map(|(k, v)| Some(format!("{k} {}\n", v[0].as_i64()?))).collect());
            }
        }
        if has("sample_rate").is_none() || has("n_speakers").is_none() {
            // Straight from Piper: what the engine wants to know is in the other file.
            let rate = about["audio"]["sample_rate"].as_u64().with_context(|| format!("The file with the voice's settings is missing. {WHICH}"))?;
            speakers = about["num_speakers"].as_u64().unwrap_or(1).max(1);
            for (k, v) in [("model_type", "vits".to_string()), ("comment", "piper".into()), ("language", "English".into()), ("voice", "en-us".into()), ("has_espeak", "1".into()), ("n_speakers", speakers.to_string()), ("sample_rate", rate.to_string())] {
                model.extend(note(k, &v));
            }
        }
        let tokens = tokens.with_context(|| format!("The file with the voice's settings is missing. {WHICH}"))?;
        // Part of its name, so that another voice never plays what this one said.
        let mark: String = Sha256::digest(&model).iter().take(3).map(|b| format!("{b:02x}")).collect();
        std::fs::write(new.join("model.onnx"), model).context("There isn't enough room on this drive.")?;
        std::fs::write(new.join("tokens.txt"), tokens)?;
        if let Some(l) = read("lexicon.txt") {
            std::fs::write(new.join("lexicon.txt"), l)?;
        }
        check(&new)?;
        let name = nice(&k.name);
        std::fs::write(new.join("voice.json"), json!({ "name": name, "speakers": speakers }).to_string())?;
        let base: String = k.name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).take(40).collect();
        let slug = format!("{base}-{mark}");
        if !p.own.join(&slug).exists() {
            std::fs::rename(&new, p.own.join(&slug))?;
        }
        Ok(One { id: if speakers > 1 { format!("file:{slug}/0") } else { format!("file:{slug}") }, name, about: String::new(), who: String::new() })
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    r
}

/// Loads a voice and lets it say something. Fine when that has sound in it, of about the right length.
pub fn try_out(d: &Path) -> Result<()> {
    let e = Filed::new(d).map_err(|_| anyhow::anyhow!("This voice doesn't load. It may be damaged, or made for another program."))?;
    let (a, r) = e.speak(&spoken(SAMPLE), "", 1.0);
    let s = finish(&a, r);
    let secs = s.len() as f32 / r.max(1) as f32;
    if !(1.5..30.0).contains(&secs) || s.iter().any(|x| !x.is_finite()) {
        bail!("This voice loads, but it doesn't say English sentences. OpenShip can use Piper voices in English.");
    }
    Ok(())
}
/// The same, in a second copy of the app, because a file that isn't right can end the one that opens it.
pub fn try_apart(d: &Path) -> Result<()> {
    let o = std::process::Command::new(std::env::current_exe()?).arg("--try-voice").arg(d).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).output()?;
    if o.status.success() {
        return Ok(());
    }
    let why = String::from_utf8_lossy(&o.stdout).lines().find_map(|l| l.strip_prefix("why: ").map(String::from));
    bail!("{}", why.unwrap_or("This voice doesn't load. It may be damaged, or made for another program.".into()))
}

/// For tests: says things with one voice, evened out like in the app.
#[cfg(test)]
pub fn reader(files: &Path, voice: &str) -> impl Fn(&str) -> (Vec<f32>, i32) {
    let e = load(&Places { files: files.into(), own: PathBuf::new(), said: PathBuf::new() }, &engine_of(voice)).unwrap();
    let id = halves(voice).1.to_string();
    move |s| { let (a, r) = e.speak(&spoken(s), &id, 1.0); (finish(&a, r), r) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::Receiver;

    /// A tone as long as asked, which stands for speech. The pitch tells who made it.
    fn hum(note: f32, secs: f32) -> Vec<f32> {
        (0..(24000.0 * secs) as usize).map(|k| (k as f32 / 24000.0 * note * std::f32::consts::TAU).sin() * 0.05).collect()
    }
    struct Fake;
    impl Engine for Fake {
        fn speak(&self, _: &str, _: &str, _: f32) -> (Vec<f32>, i32) {
            (hum(200.0, 0.5), 24000)
        }
    }
    /// How many times it crosses the middle in a second, which is twice the pitch.
    fn pitch(s: &[f32]) -> f32 {
        s.windows(2).filter(|w| (w[0] < 0.0) != (w[1] < 0.0)).count() as f32 / s.len() as f32 * 12000.0
    }
    static SENT: Mutex<Vec<String>> = Mutex::new(vec![]);
    /// Behaves the way that the name of the voice says.
    fn pretend(_: &str, voice: &str, _: &str, text: &str, _: f32, on: &mut dyn FnMut(Vec<f32>)) -> Result<()> {
        SENT.lock().unwrap().push(text.into());
        match voice {
            "late" => std::thread::sleep(Duration::from_millis(1500)),
            "wrong-key" => bail!(Final("The key is wrong.".into())),
            "broken" => bail!("It said no."),
            "late-no" => { std::thread::sleep(Duration::from_millis(1400)); bail!("It said no, late.") }
            _ => {}
        }
        for p in hum(400.0, 0.6).chunks(1200) {
            on(p.to_vec());
            std::thread::sleep(Duration::from_millis(5));
        }
        if voice == "cut-off" { bail!("gone") } else { Ok(()) }
    }
    fn booth(dir: &Path) -> (Booth, Receiver<Ev>) {
        let (tell, news) = channel();
        let shelf = Shelf { dir: dir.join("said"), room: ROOM, used: Mutex::default() };
        let fake: (String, Arc<dyn Engine>) = ("supertonic".into(), Arc::new(Fake));
        (Booth { places: Places::of(dir), local: Mutex::new([fake].into()), shelf: shelf.into(), fresh: Default::default(), making: Default::default(), secrets: Mutex::default(), trust: Trust { now: Mutex::default(), tell }.into(), gains: Default::default(), rate: 24000.into(), ask: pretend, patience: Arc::new(1200.into()) }, news)
    }
    fn heard(b: &Booth, s: &str, t: &Tone) -> (Vec<f32>, Duration) {
        let (mut all, mut first, at) = (vec![], None, Instant::now());
        b.make(s, t, false, &mut |p| { if !p.is_empty() { first.get_or_insert(at.elapsed()); } all.extend_from_slice(p); true });
        (all, first.unwrap_or_default())
    }
    fn online_tone(v: &str) -> Tone {
        Tone::new(&format!("fish:{v}"), 1.0, "3", "")
    }

    #[test]
    fn old_and_odd_settings_still_name_a_voice() {
        for (a, b) in [("", USUAL), ("3", "supertonic:3"), ("12", USUAL), ("-1", USUAL), ("kokoro:3", "kokoro:3"), ("file:my-voice/2", "file:my-voice/2"), ("fish:abc", "fish:abc"), ("nobody:3", USUAL), ("kokoro:", USUAL)] {
            assert_eq!(known(a), b, "{a}");
        }
        assert!(local("supertonic:1") && local("file:x") && !local("fish:x") && !local("eleven:x"));
        // What steps in has to be on this computer.
        assert_eq!(Tone::new("fish:abc", 1.0, "eleven:abc", "").spare, USUAL);
        assert_eq!(Tone::new("fish:abc", 1.0, "kokoro:2", "").spare, "kokoro:2");
    }

    #[test]
    fn an_online_voice_starts_at_once_and_is_kept() {
        let d = tempfile::tempdir().unwrap();
        let (b, _news) = booth(d.path());
        let (a, first) = heard(&b, "In each box, one belt.", &online_tone("good-1"));
        assert!(pitch(&a) > 350.0 && a.len() > 13000 && first < Duration::from_millis(400), "{} {} {first:?}", pitch(&a), a.len());
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(std::fs::read_dir(d.path().join("said")).unwrap().count(), 1);
        // The next time it comes from the disk, in one piece, even when nobody answers.
        let (mut b, _news) = booth(d.path());
        b.ask = |_, _, _, _, _, _| panic!("asked again");
        assert!(pitch(&heard(&b, "In each box, one belt.", &online_tone("good-1")).0) > 350.0);
    }

    #[test]
    fn the_local_voice_steps_in() {
        let d = tempfile::tempdir().unwrap();
        let (b, news) = booth(d.path());
        let (a, first) = heard(&b, "One belt.", &online_tone("late"));
        assert!(pitch(&a) < 250.0 && (1100..1450).contains(&(first.as_millis() as i32)), "{first:?}");
        // What came too late is there the next time.
        std::thread::sleep(Duration::from_millis(900));
        assert!(pitch(&heard(&b, "One belt.", &online_tone("late")).0) > 350.0);
        // Breaking off in the middle means that it's said again.
        let (a, _) = heard(&b, "Two belts.", &online_tone("cut-off"));
        assert!(a.len() > 24000 && pitch(&a[a.len() - 6000..]) < 250.0);
        assert!(news.try_recv().is_err());
    }

    #[test]
    fn trying_a_voice_waits_for_it_or_says_why_not() {
        let d = tempfile::tempdir().unwrap();
        let (b, news) = booth(d.path());
        let b = Arc::new(b);
        let two = || vec!["Try one.".to_string(), "Try two.".to_string()];
        // Slower than it may be while packing, and still it is this voice that is heard.
        let took = b.fetch(two(), &online_tone("late")).unwrap().unwrap();
        assert!(took >= Duration::from_millis(1500));
        let (a, first) = heard(&b, "Try two.", &online_tone("late"));
        assert!(pitch(&a) > 350.0 && first < Duration::from_millis(200));
        // From now on it gets the time that it needs.
        assert!(pitch(&heard(&b, "Another one.", &online_tone("late")).0) > 350.0);
        assert_eq!(b.fetch(two(), &online_tone("wrong-key")).unwrap_err().to_string(), "The key is wrong.");
        assert_eq!(b.fetch(two(), &Tone::new("3", 1.0, "3", "")).unwrap(), None);
        assert!(news.try_recv().is_err());
    }

    #[test]
    fn three_misses_in_a_row_and_it_rests() {
        let d = tempfile::tempdir().unwrap();
        let (b, news) = booth(d.path());
        for s in ["One.", "Two."] {
            assert!(pitch(&heard(&b, s, &online_tone("broken")).0) < 250.0);
        }
        assert!(news.try_recv().is_err() && !b.trust.resting(false));
        heard(&b, "Three.", &online_tone("broken"));
        assert!(matches!(news.try_recv(), Ok(Ev::Notice(t)) if t.starts_with("It said no.") && t.contains("Test Fish Audio") && t.contains("five minutes")) && b.trust.resting(true));
        // Now it isn't even asked, and says nothing more about it.
        let n = SENT.lock().unwrap().iter().filter(|s| *s == "Never sent.").count();
        assert!(pitch(&heard(&b, "Never sent.", &online_tone("good-2")).0) < 250.0);
        assert_eq!(SENT.lock().unwrap().iter().filter(|s| *s == "Never sent.").count(), n);
        assert!(news.try_recv().is_err());
        b.forgive();
        assert!(pitch(&heard(&b, "Now it is.", &online_tone("good-2")).0) > 350.0);
        // A wrong key won't get better by trying three times.
        heard(&b, "Four.", &online_tone("wrong-key"));
        assert!(matches!(news.try_recv(), Ok(Ev::Notice(t)) if t.starts_with("The key is wrong.")));
    }

    #[test]
    fn a_slow_one_still_makes_what_comes_next() {
        let d = tempfile::tempdir().unwrap();
        let (b, news) = booth(d.path());
        for s in ["One.", "Two.", "Three."] {
            b.patience.store(200, SeqCst);
            assert!(pitch(&heard(&b, s, &online_tone("late")).0) < 250.0);
        }
        assert!(matches!(news.try_recv(), Ok(Ev::Notice(t)) if t.starts_with("Fish Audio takes longer than") && t.contains("isn't ready yet")));
        assert!(b.trust.resting(false) && !b.trust.resting(true));
        // Made ahead, it is this voice again, and that it came soon enough ends the rest.
        b.make("Four.", &online_tone("late"), true, &mut |_| false);
        assert!(matches!(news.try_recv(), Ok(Ev::Notice(t)) if t.is_empty()) && !b.trust.resting(false));
        assert!(pitch(&heard(&b, "Four.", &online_tone("late")).0) > 350.0);
    }

    #[test]
    fn the_real_reason_counts_also_when_it_comes_late() {
        let d = tempfile::tempdir().unwrap();
        let (b, news) = booth(d.path());
        for s in ["One.", "Two.", "Three."] {
            b.patience.store(100, SeqCst);
            heard(&b, s, &online_tone("late-no"));
        }
        // All three were only late so far.
        assert!(matches!(news.recv_timeout(Duration::from_millis(100)), Ok(Ev::Notice(t)) if t.contains("takes longer")));
        assert!(matches!(news.recv_timeout(Duration::from_secs(4)), Ok(Ev::Notice(t)) if t.starts_with("It said no, late.")));
        assert!(b.trust.resting(true));
    }

    #[test]
    fn starting_over_leaves_nothing_of_it() {
        let d = tempfile::tempdir().unwrap();
        let (b, _news) = booth(d.path());
        heard(&b, "In each box, one belt.", &online_tone("good-4"));
        std::thread::sleep(Duration::from_millis(100));
        let said = d.path().join("said");
        for n in ["eleven-00.pcm", "00ff.pcm"] {
            std::fs::write(said.join(n), "x").unwrap();
        }
        clear_said(&b.places, "fish");
        b.forget("fish");
        assert_eq!(std::fs::read_dir(&said).unwrap().flatten().map(|f| f.file_name().into_string().unwrap()).collect::<Vec<_>>(), ["eleven-00.pcm"]);
        assert!(b.fresh.lock().unwrap().is_empty() && b.gains.lock().unwrap().is_empty());
        // The sound of a test is what is heard next, without asking again.
        let mut b = b;
        b.ask = |_, _, _, _, _, _| panic!("asked again");
        assert!(b.take(online::TEST, &online_tone("good-4"), &hum(400.0, 1.0)) && !b.take("x", &online_tone("good-4"), &[0.0; 9000]));
        assert!(pitch(&heard(&b, online::TEST, &online_tone("good-4")).0) > 350.0);
    }

    /// Needs scripts/standins.py running, OPENSHIP_WEB=http://127.0.0.1:9911 and OPENSHIP_KEYS=<empty folder>.
    #[test]
    #[ignore]
    fn talks_to_the_stand_ins() {
        let d = tempfile::tempdir().unwrap();
        let (mut b, news) = booth(d.path());
        b.ask = online::speak;
        for s in &online::ALL {
            assert!(online::link(s.id, "wrong").unwrap_err().to_string().contains("key"));
            assert!(online::search(s.id, "calm", "", 1).is_err() && s.ending().is_none());
            online::link(s.id, "good").unwrap();
            let all = online::search(s.id, "", "", 1).unwrap();
            let one = online::search(s.id, "calm", "", 1).unwrap();
            assert!(all.len() == 4 && one.len() == 1 && s.ending().is_some(), "{all:?}");
            assert_eq!(online::name_of(s.id, &one[0].id).unwrap().0, "Calm reader");
            assert!(online::name_of(s.id, "0123456789abcdef0123").unwrap_err().to_string().contains("doesn't know"));
            // The free Fish voice has one speed, so the rest is made up for here.
            let t = Tone::new(&format!("{}:{}", s.id, one[0].id), 1.3, "3", "");
            for l in ["In each box, one dryer drum belt.", "It's all in Aisle 1, bin A-01.", "Two mugs."] {
                let (a, first) = heard(&b, l, &t);
                println!("{} {l} first sound after {first:?}, {:.2} s of it", s.name, a.len() as f32 / 24000.0);
                assert!(first < Duration::from_millis(700) && loudness(&a, 24000) > 0.05);
                assert!(pitch(&a) > 250.0, "{}", pitch(&a));
            }
            let slow = Tone { voice: format!("{}:{}", s.id, all[1].id), ..t.clone() };
            b.patience.store(1000, SeqCst);
            assert!(pitch(&heard(&b, "Late one.", &slow).0) < 250.0);
            online::unlink(s.id).unwrap();
        }
        assert!(news.try_recv().is_err());
        let ports: Vec<u64> = serde_json::from_str(&crate::web::ask("it", "GET", &format!("{}/fish/ports", std::env::var("OPENSHIP_WEB").unwrap()), &[], None).unwrap().text).unwrap();
        println!("connections {ports:?}");
        assert!(ports[0] == ports[1] && ports[1] == ports[2]);
    }

    fn list() -> Secrets {
        let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        Secrets::new(&v(&["Paige O'Neil", "John White", "Bo Li", "12 Alder St", "Twin Falls", "St. Louis", "José Ruiz"]), &v(&["#1042", "112-0000001-0000001", "83301", "S-7"]), &v(&["White Enamel Mug", "Aisle 1, bin A-01", "Dryer Drum Belt"]))
    }

    #[test]
    fn buyers_are_never_named_online() {
        let s = list();
        for t in ["Paige O'Neil in Twin Falls, ID.", "I don't see paige on this list.", "John White in Reno.", "Bo Li in Boise.", "It goes to Alder street.", "Order 10 42.", "Order 1042 isn't waiting to ship any more.", "I don't see an order ending in 1 0 0 4 on this list.", "The label for order S-1042 is bought.", "Order number seven.", "Write to someone@example.com.", "The number is 83301.", "José is next.", "Louis, MO."] {
            assert!(s.has(t), "{t}");
        }
        for t in ["Group 2 of 14.", "Three orders, all the same.", "In each box, one White Enamel Mug.", "It's all in Aisle 1, bin A-01.", "You have 71 orders to pack, in 14 groups.", "The part number is W P W, one zero three two.", "That's this one.", SAMPLE, "Four labels, 21 dollars and 60 cents in all, with USPS Ground Advantage."] {
            assert!(!s.has(t), "{t}");
        }
        let d = tempfile::tempdir().unwrap();
        let (b, _news) = booth(d.path());
        b.secrets(s);
        assert!(pitch(&heard(&b, "Paige in Twin Falls.", &online_tone("good-3")).0) < 250.0);
        b.make("Bo Li in Boise.", &online_tone("good-3"), true, &mut |_| true);
        assert!(!SENT.lock().unwrap().iter().any(|s| s.contains("Paige") || s.contains("Bo Li")));
        // Nor is it kept on disk.
        assert!(!d.path().join("said").exists());
    }

    /// With the sample shop: whatever the packing list can say about a buyer stays here, and the rest may go.
    #[test]
    fn the_packing_list_keeps_buyers_to_itself() {
        use crate::{db::Db, orders, pack::{Do, Run}, words::{Ask, Cmd}};
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        d.take_orders("sample", &orders::sample()).unwrap();
        let all = d.orders(None).unwrap();
        let s = crate::station::hidden(&all);
        let mut r = Run::new(&all);
        let (mut free, mut kept) = (0, 0);
        let mut look = |v: Vec<Do>, who: bool| for d in v {
            let Do::Say(t) = d else { continue };
            for one in crate::voice::sentences(&t) {
                if s.has(&one) { kept += 1 } else {
                    free += 1;
                    assert!(!who, "{one}");
                    for o in &all {
                        assert!(!plain(&one).contains(&plain(&o.to.name)) && !one.contains(&o.no), "{one}");
                    }
                }
            }
        };
        look(r.start(), false);
        for _ in 0..r.stops.len() {
            look(r.ask(&Ask::Who), true);
            look(r.command(Cmd::Skip), false);
        }
        println!("{free} may go online, {kept} stay here");
        assert!(free > 10 && kept > 0, "{free} {kept}");
    }

    #[test]
    fn the_oldest_sentences_make_room() {
        let d = tempfile::tempdir().unwrap();
        let s = Shelf { dir: d.path().join("said"), room: 100_000, used: Mutex::default() };
        for n in 0..6 {
            s.put(&format!("s{n}"), &[0.1; 10_000], 24000);
            // The first one is used all the time.
            assert!(s.get("s0").is_some());
            std::thread::sleep(Duration::from_millis(15));
        }
        let used: u64 = s.all().iter().map(|f| f.1).sum();
        assert!(used <= 100_000 && s.get("s0").is_some() && s.get("s1").is_none() && s.get("s5").is_some(), "{used}");
        let (a, r) = s.get("s5").unwrap();
        assert!(a.len() == 10_000 && r == 24000 && (a[0] - 0.1).abs() < 0.001);
        assert_ne!(name_for("kokoro:1", 1.0, "", "a"), name_for("kokoro:1", 1.05, "", "a"));
    }

    #[test]
    fn everyone_is_equally_loud_and_starts_right_away() {
        let quiet = [vec![0.0; 9600], hum(200.0, 1.0), vec![0.0; 9600]].concat();
        let loud: Vec<f32> = quiet.iter().map(|x| x * 15.0).collect();
        for s in [&quiet, &loud] {
            let a = finish(s, 24000);
            assert!((loudness(&a, 24000) - LEVEL).abs() < 0.012 && a.len() < 24000 + 3000, "{} {}", loudness(&a, 24000), a.len());
            assert!(a.iter().all(|x| x.abs() < 1.0));
            let mut l = Live::new(None);
            let b: Vec<f32> = s.chunks(700).flat_map(|c| l.add(c.to_vec(), 24000)).collect();
            assert!((loudness(&b, 24000) - LEVEL).abs() < 0.012 && b[..2400].iter().any(|x| x.abs() > 0.05));
        }
        assert!(finish(&[0.0; 5000], 24000).is_empty() && finish(&[], 24000).is_empty());
    }

    #[test]
    fn quicker_speech_keeps_its_pitch() {
        let s = hum(200.0, 2.0);
        for speed in [0.8, 1.05, 1.4] {
            let mut t = Stretch::new(speed, 24000);
            let mut a: Vec<f32> = s.chunks(1000).flat_map(|c| t.add(c)).collect();
            a.extend(t.end());
            let secs = a.len() as f32 / 24000.0;
            assert!((secs - 2.0 / speed).abs() < 0.12, "{speed} {secs}");
            assert!((pitch(&a[2400..a.len() - 4800]) - 200.0).abs() < 6.0, "{speed} {}", pitch(&a[2400..a.len() - 4800]));
        }
        assert_eq!(Stretch::new(1.0, 24000).add(&s), s);
    }

    /// FROM=<a Piper .onnx file, folder or archive> OPENSHIP_VOICE=<folder> cargo test adds_a_real_voice -- --ignored --nocapture
    #[test]
    #[ignore]
    fn adds_a_real_voice() {
        let d = tempfile::tempdir().unwrap();
        let p = Places::of(d.path());
        let one = add(&p, Path::new(&std::env::var("FROM").unwrap()), try_out).unwrap();
        let (a, r) = load(&p, &engine_of(&one.id)).unwrap().speak(&spoken("In each box, one dryer drum belt."), halves(&one.id).1, 1.0);
        println!("{one:?} says {}", crate::voice::Scribe::new(&p.files).unwrap().write(&resample(&finish(&a, r), r, 16000), ""));
    }

    /// The smallest file that carries notes.
    fn model(meta: bool) -> Vec<u8> {
        let mut m = note("something", "else");
        if meta {
            m.extend([("sample_rate", "22050"), ("n_speakers", "1"), ("voice", "en-us")].iter().flat_map(|(k, v)| note(k, v)));
        }
        m
    }

    #[test]
    fn a_voice_from_a_file_has_what_it_needs_or_a_plain_reason() {
        let d = tempfile::tempdir().unwrap();
        let p = Places::of(d.path());
        let from = d.path().join("downloads");
        std::fs::create_dir_all(from.join("empty")).unwrap();
        let why = |f: &Path| add(&p, f, |_| Ok(())).unwrap_err().to_string();
        assert!(why(&from.join("empty")).contains("no voice in there"));
        std::fs::write(from.join("x.tar.bz2"), "nonsense").unwrap();
        assert!(why(&from.join("x.tar.bz2")).contains("damaged"));
        std::fs::write(from.join("a.onnx"), "<html>").unwrap();
        assert!(why(&from.join("a.onnx")).contains("damaged"));
        std::fs::write(from.join("en_US-some_one-medium.onnx"), model(false)).unwrap();
        assert!(why(&from).contains("more than one model"));
        assert!(why(&from.join("en_US-some_one-medium.onnx")).contains("settings is missing"));
        let set = |code: &str| std::fs::write(from.join("en_US-some_one-medium.onnx.json"), json!({ "audio": { "sample_rate": 22050 }, "num_speakers": 1, "language": { "code": code }, "phoneme_id_map": { "_": [0], "a": [14] } }).to_string()).unwrap();
        set("de_DE");
        assert!(why(&from.join("en_US-some_one-medium.onnx")).contains("another language"));
        set("en_US");
        // Straight from Piper, so the engine's notes and list of sounds have to be put in.
        let one = add(&p, &from.join("en_US-some_one-medium.onnx"), |d| {
            let n = notes(&std::fs::read(d.join("model.onnx")).unwrap()).unwrap();
            assert!(n.contains(&("sample_rate".into(), "22050".into())) && n.contains(&("has_espeak".into(), "1".into())));
            assert_eq!(std::fs::read_to_string(d.join("tokens.txt")).unwrap(), "_ 0\na 14\n");
            Ok(())
        }).unwrap();
        assert!(one.id.starts_with("file:en-US-some-one-medium-") && one.name == "Some one", "{one:?}");
        assert_eq!(filed(&p), [one.clone()]);
        // One that doesn't speak leaves nothing behind.
        assert!(add(&p, &from.join("en_US-some_one-medium.onnx"), |_| bail!("It is mute.")).unwrap_err().to_string().contains("mute"));
        assert_eq!(std::fs::read_dir(&p.own).unwrap().count(), 1);
        // An archive with one folder in it, and a name that tries to climb out.
        let mut t = tar::Builder::new(bzip2::write::BzEncoder::new(std::fs::File::create(from.join("v.tar.bz2")).unwrap(), bzip2::Compression::fast()));
        for (n, b) in [("vits-piper-en_US-amy-low/en_US-amy-low.onnx", model(true)), ("vits-piper-en_US-amy-low/tokens.txt", b"_ 0\n".to_vec()), ("vits-piper-en_US-amy-low/espeak-ng-data/junk", vec![1])] {
            let mut h = tar::Header::new_gnu();
            h.set_size(b.len() as u64);
            t.append_data(&mut h, n, &b[..]).unwrap();
        }
        t.into_inner().unwrap().finish().unwrap();
        assert_eq!(add(&p, &from.join("v.tar.bz2"), |_| Ok(())).unwrap().name, "Amy");
        drop_file(&p, &one.id).unwrap();
        assert_eq!(filed(&p).len(), 1);
        for bad in ["file:..", "file:", "file:../downloads"] {
            assert!(drop_file(&p, bad).is_err(), "{bad}");
        }
    }

    const LINES: [&str; 12] = [
        "Group 2 of 14. Three orders, all the same.", "In each box, one Dryer Drum Belt.", "It's all in Aisle 1, bin A-01.", "Refrigerator Door Shelf Bin in Shelf A2.", "In each box, two 12 oz enamel mugs, Navy.", "The part number is W P W, one zero three two, one three zero four.",
        "You have 71 orders to pack, in 14 groups.", "Four labels, twenty one dollars and sixty cents in all, with USPS Ground Advantage.", "To buy, say pay for the labels.", "Got it, 14 ounces.", "A Whirlpool Dishwasher Drain Pump, and one Frigidaire water filter.", "That was the last one. Everything is packed.",
    ];

    /// How many words are wrong, missing or too many.
    fn misses(a: &str, b: &str) -> usize {
        let (a, b): (Vec<&str>, Vec<&str>) = (a.split_whitespace().collect(), b.split_whitespace().collect());
        let mut row: Vec<usize> = (0..=b.len()).collect();
        for (i, x) in a.iter().enumerate() {
            let mut last = std::mem::replace(&mut row[0], i + 1);
            for (j, y) in b.iter().enumerate() {
                let up = row[j + 1];
                row[j + 1] = (last + usize::from(x != y)).min(up + 1).min(row[j] + 1);
                last = up;
            }
        }
        row[b.len()]
    }

    /// Says the usual sentences with each voice, writes them down again and looks at how they sound.
    /// OPENSHIP_VOICE=<folder> [TRY="kokoro:3 supertonic:1"] [OWN=<folder>] [WAVS=<folder>] cargo test --release says_it_right -- --ignored --nocapture
    #[test]
    #[ignore]
    fn says_it_right() {
        let mut p = Places::of(Path::new("/nowhere"));
        if let Ok(o) = std::env::var("OWN") {
            p.own = o.into();
        }
        let scribe = crate::voice::Scribe::new(&p.files).unwrap();
        let usual = "supertonic:1 supertonic:6 kokoro:3 kokoro:2 kokoro:9 kokoro:5 kokoro:1 kokoro:16 kokoro:14 kokoro:18".to_string();
        let speed: f32 = std::env::var("SPEED").ok().and_then(|s| s.parse().ok()).unwrap_or(1.0);
        // TEXT can name a file with other sentences, one to a line.
        let lines: Vec<String> = std::env::var("TEXT").map_or_else(|_| LINES.map(String::from).to_vec(), |t| std::fs::read_to_string(t).unwrap().lines().map(String::from).collect());
        let mut worst = 1f32;
        for v in std::env::var("TRY").unwrap_or(usual).split(' ') {
            let e = load(&p, &engine_of(v)).unwrap();
            let (mut off, mut right, mut all, mut secs, mut took, mut loud, mut gaps) = (0, 0, 0, 0.0, 0.0, vec![], 0f32);
            for (k, l) in lines.iter().enumerate() {
                let t = Instant::now();
                let (a, r) = e.speak(&spoken(l), halves(v).1, speed);
                took += t.elapsed().as_secs_f32();
                let a = finish(&a, r);
                secs += a.len() as f32 / r as f32;
                loud.push(loudness(&a, r));
                let top = loud[loud.len() - 1];
                let (mut now, mut most) = (0, 0);
                for c in a.chunks(r as usize / 100) {
                    now = if power(c) < top * 0.05 { now + 1 } else { 0 };
                    most = most.max(now);
                }
                gaps = gaps.max(most as f32 / 100.0);
                if let Ok(w) = std::env::var("WAVS") {
                    assert!(sherpa_onnx::write(&format!("{w}/{}-{k:02}.wav", v.replace([':', '/'], "-")), &a, r));
                }
                let got = scribe.write(&resample(&a, r, 16000), "");
                // Numbers may come back as digits or as words.
                let same = |s: &str| plain(&spoken(&s.replace('$', ""))).replace(" oh ", " zero ").replace([' ', '.'], "");
                // Some words sound the same, and the listener has never seen some of the brands.
                let ear = |s: &str| format!(" {} ", plain(&spoken(&s.replace('$', "")))).replace(" oh ", " zero ").replace(" o ", " zero ").replace(" isle ", " aisle ").replace(" been ", " bin ").replace(" and shelf ", " in shelf ").replace("frigid air", "frigidaire");
                off += misses(&ear(l), &ear(&got));
                all += 1;
                if std::env::var("TEXT").is_ok() || same(&got) != same(l) { println!("   {v}  {l}\n     -> {got}") } else { right += 1 }
            }
            worst = worst.min(right as f32 / all as f32);
            let (lo, hi) = loud.iter().fold((9f32, 0f32), |m, x| (m.0.min(*x), m.1.max(*x)));
            println!("{v}: {right} of {all} word for word, {off} words off, {secs:.1} s of speech made in {took:.1} s, 3 s takes {:.2} s, loudness {:.1} to {:.1} dB, longest gap {gaps:.2} s", took / secs * 3.0, 20.0 * lo.log10(), 20.0 * hi.log10());
        }
        println!("worst {worst}");
    }
}
