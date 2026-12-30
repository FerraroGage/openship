//! Ears and a voice, both on this computer.
//!
//! Two listeners hear everything at the same time. A tiny one only knows the command words and answers
//! within a moment, which is how "pause" works while the app is still talking. A bigger one writes down
//! whole sentences once the person stops. words.rs decides what they mean, and no AI service is involved.

use crate::aloud::spoken;
use crate::sound::{self, Air, Listener, Shown, Want, RATE};
use crate::update::sum;
use crate::voices::{Booth, Places, Secrets, Tone};
use crate::words::plain;
use anyhow::{bail, Context, Result};
use sherpa_onnx::*;
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Part {
    file: &'static str,
    size: u64,
    sum: &'static str,
    at: &'static str,
}

const BASE: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download";
const PARTS: [Part; 4] = [
    Part { file: "silero_vad.onnx", size: 643_854, sum: "9e2449e1087496d8d4caba907f23e0bd3f78d91fa552479bb9c23ac09cbb1fd6", at: "asr-models" },
    Part { file: "sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01.tar.bz2", size: 17_626_723, sum: "f170013b4716e41b62b9bfd809687c207cef798ef9bc6534d524e17af9b6561a", at: "kws-models" },
    Part { file: "sherpa-onnx-supertonic-3-tts-int8-2026-05-11.tar.bz2", size: 128_774_318, sum: "82fa96f91c4ef8abaae3a14a3f4153facf88bed821d1f7331cec2700f432c427", at: "tts-models" },
    Part { file: "sherpa-onnx-nemo-parakeet_tdt_transducer_110m-en-36000-int8.tar.bz2", size: 108_035_095, sum: "f628312e9fdf8686374cb01a69425c41732529d540860311f16f37cbc32cfe9b", at: "asr-models" },
];
/// The listener that came with OpenShip up to 0.7. It takes 700 MB of memory, so it goes once the small one is here.
const HEAVY: &str = "sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8";
/// More voices, for those who want them.
const EXTRA: [Part; 1] = [Part { file: "kokoro-multi-lang-v1_0.tar.bz2", size: 349_894_751, sum: "554078e536e7f426be00f3bda601307dbc26b3baa3607af962abe61fe167c25c", at: "tts-models" }];

/// Where the voice files are. Test builds can point at a copy.
pub fn home(dir: &Path) -> PathBuf {
    #[cfg(debug_assertions)]
    if let Some(d) = std::env::var_os("OPENSHIP_VOICE") {
        return d.into();
    }
    dir.join("voice")
}

fn stem(file: &str) -> &str {
    file.trim_end_matches(".tar.bz2")
}
fn have(home: &Path, p: &Part) -> bool {
    if p.file.ends_with(".onnx") { home.join(p.file).is_file() } else { home.join(stem(p.file)).join("tokens.txt").is_file() || home.join(stem(p.file)).join("voice.bin").is_file() }
}
pub fn ready(home: &Path) -> bool {
    PARTS[..3].iter().all(|p| have(home, p)) && (have(home, &PARTS[3]) || home.join(HEAVY).join("tokens.txt").is_file())
}
/// Swaps the old listener for the small one, without anyone having to ask for it.
pub fn lighter(home: &Path) -> Result<()> {
    let old = home.join(HEAVY);
    if !old.is_dir() {
        return Ok(());
    }
    if !have(home, &PARTS[3]) {
        fetch_parts(&PARTS[3..], home, &AtomicBool::new(false), |_, _| {})?;
    }
    Ok(std::fs::remove_dir_all(old)?)
}
pub fn megabytes(home: &Path) -> u64 {
    PARTS.iter().filter(|p| !have(home, p)).map(|p| p.size).sum::<u64>() / 1_000_000
}

/// Whether the extra voices are here, and how much there is to get when they aren't.
pub fn extra(home: &Path) -> (bool, u64) {
    (EXTRA.iter().all(|p| have(home, p)), EXTRA.iter().map(|p| p.size).sum::<u64>() / 1_000_000)
}
pub fn fetch(home: &Path, stop: &AtomicBool, on: impl FnMut(u64, u64)) -> Result<()> {
    fetch_parts(&PARTS, home, stop, on)
}
pub fn fetch_extra(home: &Path, stop: &AtomicBool, on: impl FnMut(u64, u64)) -> Result<()> {
    fetch_parts(&EXTRA, home, stop, on)
}

/// Fetches what is missing. Each file has to match the checksum above, or it is thrown away.
fn fetch_parts(parts: &[Part], home: &Path, stop: &AtomicBool, mut on: impl FnMut(u64, u64)) -> Result<()> {
    std::fs::create_dir_all(home)?;
    let todo: Vec<&Part> = parts.iter().filter(|p| !have(home, p)).collect();
    let all: u64 = todo.iter().map(|p| p.size).sum();
    let mut done = 0;
    for p in todo {
        let file = home.join(p.file);
        let part = home.join("part");
        if !sum(&file).is_ok_and(|s| s == p.sum) {
            let web: ureq::Agent = ureq::Agent::config_builder()
                .tls_config(ureq::tls::TlsConfig::builder().root_certs(crate::web::roots()).build())
                .user_agent("OpenShip")
                .timeout_connect(Some(Duration::from_secs(20)))
                .timeout_global(Some(Duration::from_secs(4 * 3600)))
                .build()
                .into();
            let mut from = web.get(&format!("{BASE}/{}/{}", p.at, p.file)).call().context("Couldn't reach the download. Check your internet and try again.")?.into_body().into_reader().take(p.size + 1);
            let mut to = std::fs::File::create(&part)?;
            let mut buf = vec![0; 1 << 16];
            let (mut got, mut said) = (0, Instant::now());
            loop {
                if stop.load(SeqCst) {
                    bail!("The download was stopped.");
                }
                let n = from.read(&mut buf).context("The download was cut off. Press Download to try again.")?;
                if n == 0 {
                    break;
                }
                to.write_all(&buf[..n]).context("There isn't enough room on this drive.")?;
                got += n as u64;
                if said.elapsed() > Duration::from_millis(300) {
                    said = Instant::now();
                    on(done + got, all);
                }
            }
            drop(to);
            if sum(&part)? != p.sum {
                let _ = std::fs::remove_file(&part);
                bail!("The download was damaged on the way. Press Download to try again.");
            }
            std::fs::rename(&part, &file)?;
        }
        if p.file.ends_with(".bz2") {
            // Unpacked beside its place and then moved, so that half a copy never looks like a whole one.
            let tmp = home.join("unpacking");
            let _ = std::fs::remove_dir_all(&tmp);
            tar::Archive::new(bzip2::read::BzDecoder::new(std::io::BufReader::new(std::fs::File::open(&file)?))).unpack(&tmp).context("There isn't enough room on this drive.")?;
            let to = home.join(stem(p.file));
            let _ = std::fs::remove_dir_all(&to);
            std::fs::rename(tmp.join(stem(p.file)), &to)?;
            let _ = std::fs::remove_dir_all(&tmp);
            let _ = std::fs::remove_file(&file);
        }
        done += p.size;
        on(done, all);
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ev {
    /// A whole sentence, with the command words that the small listener caught in it.
    Heard { text: String, keys: Vec<String>, secs: f32, over: String, ended: Instant },
    /// A command word on its own while the app was talking.
    Key(String),
    Level(f32),
    Speaking(bool),
    Trouble(String),
    /// Something to show while everything goes on. An empty one takes the last one away.
    Notice(String),
    /// Which microphone and which speakers are in use, and what is wrong with them.
    Mic(Shown),
    Speaker(Shown),
}

/// Each command word in the pieces that the small listener knows, and what it stands for.
/// A higher number after # makes it harder to set off.
const KEYS: &str = "▁S K I P :1.5 #0.15 @skip
▁S K I P ▁THIS ▁ONE :1.5 #0.15 @skip_this_one
▁PA U SE :1.5 #0.15 @pause
▁HO L D ▁ON :1.5 #0.2 @hold_on
▁HA NG ▁ON :1.5 #0.2 @hang_on
▁CON T IN U E :1.5 #0.15 @continue
▁UN ▁PA U SE :1.5 #0.2 @unpause
▁UN P A U SE :1.5 #0.2 @unpause
▁RE S U ME :1.5 #0.2 @resume
▁I ' M ▁BACK :1.5 #0.2 @im_back
▁KEEP ▁GOING :1.5 #0.2 @keep_going
▁GO ▁BACK :1.5 #0.15 @go_back
▁NEXT :1.5 #0.2 @next
▁SAY ▁THAT ▁AGAIN :1.5 #0.2 @say_that_again
▁RE PE AT :1.5 #0.2 @repeat
";

fn at(p: PathBuf) -> Option<String> {
    Some(p.to_string_lossy().into_owned())
}
pub fn threads(most: usize) -> i32 {
    std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, most) as i32
}

/// A sentence, the command words in it, and how many seconds ago it ended.
type Said = (Vec<f32>, Vec<String>, f32);

/// Takes in sound at 16,000 samples a second.
pub struct Ears {
    vad: VoiceActivityDetector,
    kws: KeywordSpotter,
    stream: OnlineStream,
    keys: Vec<(String, Instant)>,
    left: Vec<f32>,
    /// The last while, and which sample it starts at.
    past: VecDeque<f32>,
    from: i64,
    /// Nobody has talked for a while, and how many samples ago somebody did.
    rest: bool,
    still: usize,
}

impl Ears {
    pub fn new(home: &Path) -> Result<Ears> {
        let d = home.join(stem(PARTS[1].file));
        crate::slim::folder(&d);
        let one = |n: &str| at(d.join(format!("{n}-epoch-12-avg-2-chunk-16-left-64.onnx")));
        let mut k = KeywordSpotterConfig { keywords_buf: Some(KEYS.into()), ..Default::default() };
        k.model_config.transducer = OnlineTransducerModelConfig { encoder: one("encoder"), decoder: one("decoder"), joiner: one("joiner") };
        k.model_config.tokens = at(d.join("tokens.txt"));
        k.model_config.provider = crate::slim::way(home);
        let kws = KeywordSpotter::create(&k).context("The listener couldn't start. Download the voice files again.")?;
        let mut v = VadModelConfig { sample_rate: 16000, num_threads: 1, ..Default::default() };
        v.silero_vad = SileroVadModelConfig { model: at(home.join(PARTS[0].file)), threshold: 0.5, min_silence_duration: 0.4, min_speech_duration: 0.12, window_size: 512, max_speech_duration: 12.0 };
        v.provider = crate::slim::way(home);
        let vad = VoiceActivityDetector::create(&v, 30.0).context("The listener couldn't start. Download the voice files again.")?;
        let stream = kws.create_stream();
        Ok(Ears { vad, kws, stream, keys: vec![], left: vec![], past: VecDeque::new(), from: 0, rest: true, still: 0 })
    }

    /// Calls `key` for each command word at once, and gives back whole sentences as they end.
    pub fn hear(&mut self, sound: &[f32], mut key: impl FnMut(&str)) -> Vec<Said> {
        self.left.extend_from_slice(sound);
        let whole = self.left.len() / 512 * 512;
        let mut now: Vec<f32> = self.left.drain(..whole).collect();
        self.past.extend(&now);
        let drop = self.past.len().saturating_sub(16000 * 20);
        self.past.drain(..drop);
        self.from += drop as i64;
        for w in now.chunks(512) {
            self.vad.accept_waveform(w);
        }
        // The quick listener only works while somebody talks, and begins a little before that. In a quiet room it rests.
        if self.vad.detected() {
            if self.rest {
                self.rest = false;
                self.stream = self.kws.create_stream();
                let from = self.past.len().saturating_sub(now.len() + 9600);
                now = self.past.range(from..).copied().collect();
            }
            self.still = 0;
        } else {
            self.still += now.len();
            self.rest |= self.still > 14400;
        }
        if !self.rest {
            self.stream.accept_waveform(16000, &now);
            while self.kws.is_ready(&self.stream) {
                self.kws.decode(&self.stream);
                if let Some(r) = self.kws.get_result(&self.stream).filter(|r| !r.keyword.is_empty()) {
                    self.kws.reset(&self.stream);
                    let word = r.keyword.replace('_', " ");
                    key(&word);
                    self.keys.push((word, Instant::now()));
                }
            }
        }
        let mut out = vec![];
        while let Some(s) = self.vad.front() {
            // The detector starts late on soft sounds like the k in "keep", so a little of what came before goes along.
            let at = |n: i64| (n - self.from).clamp(0, self.past.len() as i64) as usize;
            let sound: Vec<f32> = self.past.range(at(i64::from(s.start()) - 4800)..at(i64::from(s.start()) + i64::from(s.n()) + 1600)).copied().collect();
            let ago = (self.from + self.past.len() as i64 - i64::from(s.start()) - i64::from(s.n())).max(0) as f32 / 16000.0;
            out.push((sound, std::mem::take(&mut self.keys).into_iter().map(|k| k.0).collect(), ago));
            self.vad.pop();
        }
        // A word from a while ago belongs to nothing that is still being said.
        if !self.vad.detected() {
            self.keys.retain(|k| k.1.elapsed() < Duration::from_millis(1500));
        }
        out
    }
}

/// The list that cuts words to expect into the pieces that the listener knows. The small one comes without it, but its
/// pieces stand in the order in which they were learned, and that is all the list says.
fn pieces(d: &Path) -> Result<PathBuf> {
    let f = d.join("bpe.vocab");
    if !f.is_file() {
        let all = std::fs::read_to_string(d.join("tokens.txt"))?;
        let list: String = all.lines().filter_map(|l| l.rsplit_once(' ')).filter(|(_, n)| n.parse::<u32>().is_ok()).map(|(w, n)| format!("{w}\t-{n}\n")).collect();
        std::fs::write(&f, list)?;
    }
    Ok(f)
}

/// Writes down what was said.
pub struct Scribe(OfflineRecognizer);

impl Scribe {
    pub fn new(home: &Path) -> Result<Scribe> {
        let mut d = home.join(stem(PARTS[3].file));
        if !have(home, &PARTS[3]) {
            d = home.join(HEAVY);
        }
        crate::slim::folder(&d);
        let mut c = OfflineRecognizerConfig { decoding_method: Some("modified_beam_search".into()), hotwords_score: 2.0, ..Default::default() };
        let hot = home.join("words.txt");
        std::fs::write(&hot, "Skip\nPause\nUnpause\nUnpause it\nHold on\nContinue\nKeep going\nGo back\nNext\nPacked\nPrint labels\nSay that again\nRepeat\nPay for the labels\nBuy the labels\nCancel\n")?;
        c.hotwords_file = at(hot);
        c.model_config.transducer = OfflineTransducerModelConfig { encoder: at(d.join("encoder.int8.onnx")), decoder: at(d.join("decoder.int8.onnx")), joiner: at(d.join("joiner.int8.onnx")) };
        c.model_config.tokens = at(d.join("tokens.txt"));
        c.model_config.model_type = Some("nemo_transducer".into());
        c.model_config.modeling_unit = Some("bpe".into());
        c.model_config.bpe_vocab = at(pieces(&d)?);
        c.model_config.provider = crate::slim::way(home);
        // Half of it does the work of two, only a sixth of a second later.
        c.model_config.num_threads = 1;
        Ok(Scribe(OfflineRecognizer::create(&c).context("The listener couldn't start. Download the voice files again.")?))
    }
    /// `names` are words to expect, like the products on the list, with a slash between them.
    pub fn write(&self, sound: &[f32], names: &str) -> String {
        // It needs a little quiet on both sides to get a single word right.
        let mut s = vec![0.0; 1600];
        s.extend_from_slice(sound);
        s.extend([0.0; 4800]);
        let st = if names.is_empty() { self.0.create_stream() } else { self.0.create_stream_with_hotwords(names) };
        st.accept_waveform(16000, &s);
        self.0.decode(&st);
        st.get_result().map(|r| r.text.trim().to_string()).unwrap_or_default()
    }
}

/// Reads things out.
pub struct Reader(OfflineTts);

impl Reader {
    pub fn new(home: &Path) -> Result<Reader> {
        let d = home.join(stem(PARTS[2].file));
        let f = |n: &str| at(d.join(n));
        let mut c = OfflineTtsConfig::default();
        c.model.supertonic = OfflineTtsSupertonicModelConfig { duration_predictor: f("duration_predictor.int8.onnx"), text_encoder: f("text_encoder.int8.onnx"), vector_estimator: f("vector_estimator.int8.onnx"), vocoder: f("vocoder.int8.onnx"), tts_json: f("tts.json"), unicode_indexer: f("unicode_indexer.bin"), voice_style: f("voice.bin") };
        crate::slim::folder(&d);
        c.model.provider = crate::slim::keeps(home);
        c.model.num_threads = 1;
        Ok(Reader(OfflineTts::create(&c).context("The voice couldn't start. Download the voice files again.")?))
    }
    pub fn read(&self, text: &str, voice: i32, speed: f32) -> (Vec<f32>, i32) {
        let text: String = text.chars().filter(|c| *c != '\0').collect();
        let g = GenerationConfig { sid: voice.clamp(0, 9), speed: speed.clamp(0.7, 1.6), num_steps: 5, extra: Some(HashMap::from([("lang".to_string(), serde_json::json!("en"))])), ..Default::default() };
        self.0.generate_with_config(&text, &g, None::<fn(&[f32], f32) -> bool>).map(|a| (a.samples().to_vec(), a.sample_rate())).unwrap_or((vec![], 44100))
    }
}

pub fn resample(s: &[f32], from: i32, to: i32) -> Vec<f32> {
    if from == to { s.to_vec() } else { LinearResampler::create(from, to).map(|r| r.resample(s, true)).unwrap_or_default() }
}

/// Whole sentences, so that the first one plays while the next is still being made.
pub fn sentences(s: &str) -> Vec<String> {
    let all: Vec<&str> = s.split_whitespace().collect();
    let mut out = vec![String::new()];
    for (k, w) in all.iter().enumerate() {
        let l = out.last_mut().unwrap();
        if !l.is_empty() {
            l.push(' ');
        }
        l.push_str(w);
        // The dot of "12 oz. mug", "St. Louis" and "J. Smith" ends nothing.
        let word = w.trim_start_matches('(').trim_end_matches('.').to_lowercase();
        let short = w.ends_with('.') && (word.len() == 1 && word.chars().all(char::is_alphabetic) || ["st", "mt", "ft", "dr", "mr", "mrs", "ms", "jr", "sr", "no", "vs", "approx", "qty"].contains(&word.as_str()) || ["oz", "lb", "lbs", "in", "pk", "pc", "pcs", "ct", "gal", "qt"].contains(&word.trim_start_matches(|c: char| c.is_ascii_digit())) && all.get(k + 1).is_some_and(|n| n.starts_with(char::is_lowercase)));
        if w.ends_with(['.', '!', '?']) && (l.len() > 12 || l.starts_with("Group ")) && !short {
            out.push(String::new());
        }
    }
    out.retain(|s| s.chars().any(char::is_alphanumeric));
    out
}

enum Job {
    Say(u64, String, Tone),
}

/// Two soft notes, a tenth of a second in all.
pub fn tone(rate: u64) -> Vec<f32> {
    let n = rate / 10;
    (0..n).map(|k| {
        let (t, part) = (k as f32 / rate as f32, k as f32 / n as f32);
        let note = if part < 0.45 { 660.0 } else { 880.0 };
        (t * note * std::f32::consts::TAU).sin() * 0.09 * (part * std::f32::consts::PI).sin()
    }).collect()
}

pub struct Voice {
    jobs: Sender<Job>,
    /// Made ahead of time, so that it can start at once when it is needed.
    later: Sender<(String, Tone)>,
    booth: Arc<Booth>,
    turn: Arc<AtomicU64>,
    air: Arc<Air>,
    off: Arc<AtomicBool>,
    hot: Arc<Mutex<String>>,
    want: Arc<Mutex<Want>>,
    /// A voice or a speed that was picked while something is being read out.
    newer: Arc<Mutex<Option<Tone>>>,
}

impl Drop for Voice {
    fn drop(&mut self) {
        self.off.store(true, SeqCst);
        self.turn.fetch_add(1, SeqCst);
        self.air.sound.lock().unwrap().clear();
    }
}

impl Voice {
    /// Everything runs on threads of its own. What happens comes back on `out`.
    pub fn start(places: Places, tone: &Tone, want: Want, listen: bool, out: Sender<Ev>) -> Result<Voice> {
        let home = &places.files.clone();
        let booth = Arc::new(Booth::new(places, tone, out.clone())?);
        let (jobs, todo) = channel();
        let (later, ahead) = channel();
        let v = Voice { jobs, later, booth: booth.clone(), turn: Default::default(), air: Default::default(), off: Default::default(), hot: Default::default(), want: Arc::new(Mutex::new(want)), newer: Default::default() };
        sound::watch(v.off.clone());
        let (turn, air, off, tell, newer) = (v.turn.clone(), v.air.clone(), v.off.clone(), out.clone(), v.newer.clone());
        std::thread::Builder::new().name("mouth".into()).spawn(move || {
            if let Err(e) = mouth(&booth, &todo, ahead, &turn, &air, &off, &tell, &newer) {
                let _ = tell.send(Ev::Trouble(e.to_string()));
            }
        })?;
        let (want, air, off, tell) = (v.want.clone(), v.air.clone(), v.off.clone(), out.clone());
        std::thread::Builder::new().name("speakers".into()).spawn(move || sound::speakers(&want, &air, &off, |s| _ = tell.send(Ev::Speaker(s))))?;
        if listen {
            let (ears, scribe) = (Ears::new(home)?, Scribe::new(home)?);
            let (parts, said) = channel::<(Said, String, Instant)>();
            let (tell, hot) = (out.clone(), v.hot.clone());
            std::thread::Builder::new().name("scribe".into()).spawn(move || {
                for ((sound, keys, ago), over, at) in said {
                    let names = hot.lock().unwrap().clone();
                    let text = scribe.write(&sound, &names);
                    if tell.send(Ev::Heard { text, keys, secs: sound.len() as f32 / 16000.0 - 0.4, over, ended: at.checked_sub(Duration::from_secs_f32(ago)).unwrap_or(at) }).is_err() {
                        break;
                    }
                }
            })?;
            let (air, off, want) = (v.air.clone(), v.off.clone(), v.want.clone());
            std::thread::Builder::new().name("ears".into()).spawn(move || listen_to(ears, &parts, &air, &off, &out, want))?;
        }
        Ok(v)
    }

    /// Whatever is being said now stops, and this starts.
    pub fn say(&self, text: &str, tone: Tone) {
        let n = self.hush();
        *self.newer.lock().unwrap() = None;
        let _ = self.jobs.send(Job::Say(n, text.into(), tone));
    }
    /// Says "understood" without words. While something is being read out it stays quiet.
    pub fn chime(&self) {
        let talking = !self.air.sound.lock().unwrap().is_empty();
        if !talking {
            *self.air.chime.lock().unwrap() = tone(RATE as u64).into();
        }
    }
    pub fn warm(&self, text: &str, tone: Tone) {
        let _ = self.later.send((text.into(), tone));
    }
    pub fn hush(&self) -> u64 {
        let n = self.turn.fetch_add(1, SeqCst) + 1;
        self.air.sound.lock().unwrap().clear();
        n
    }
    /// Another microphone, other speakers, or how loud they are. Counts within a moment.
    pub fn wish(&self, w: Want) {
        let mut now = self.want.lock().unwrap();
        if (&now.speaker, &now.speaker_name) != (&w.speaker, &w.speaker_name) {
            self.air.hold();
        }
        *now = w;
    }
    /// Another voice or speed, from the next sentence on.
    pub fn retone(&self, t: Tone) {
        *self.newer.lock().unwrap() = Some(t);
    }
    /// Whose orders these are, which no online voice may hear.
    pub fn secrets(&self, s: Secrets) {
        self.booth.secrets(s);
    }
    pub fn booth(&self) -> Arc<Booth> {
        self.booth.clone()
    }
    pub fn forgive(&self) {
        self.booth.forgive();
    }
    /// The names of what is being packed, so that they are written down right.
    pub fn names(&self, all: &[String]) {
        *self.hot.lock().unwrap() = all.join("/");
    }
}

/// Makes what comes next while there is nothing to say. Only the newest wish counts.
fn prepare(booth: &Booth, wishes: &Receiver<(String, Tone)>, busy: &AtomicBool, off: &AtomicBool) {
    let mut next = wishes.recv().ok();
    while let Some((text, tone)) = next.take() {
        for s in sentences(&text) {
            // What is being read out right now comes first.
            while busy.load(SeqCst) && !off.load(SeqCst) {
                std::thread::sleep(Duration::from_millis(10));
            }
            next = wishes.try_iter().last();
            if next.is_some() || off.load(SeqCst) {
                break;
            }
            booth.make(&s, &tone, true, &mut |_| false);
        }
        if off.load(SeqCst) {
            return;
        }
        if next.is_none() {
            next = wishes.recv().ok();
        }
    }
}

fn mouth(booth: &Arc<Booth>, todo: &Receiver<Job>, wishes: Receiver<(String, Tone)>, turn: &AtomicU64, air: &Arc<Air>, off: &Arc<AtomicBool>, tell: &Sender<Ev>, newer: &Mutex<Option<Tone>>) -> Result<()> {
    let rate = RATE;
    booth.rate.store(rate, SeqCst);
    let busy = Arc::new(AtomicBool::new(false));
    let (b, w, o) = (booth.clone(), busy.clone(), off.clone());
    std::thread::Builder::new().name("ahead".into()).spawn(move || prepare(&b, &wishes, &w, &o))?;
    while !off.load(SeqCst) {
        let Job::Say(n, text, t) = match todo.recv_timeout(Duration::from_millis(300)) {
            Ok(j) => j,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        let mine = || turn.load(SeqCst) == n && !off.load(SeqCst);
        if !mine() {
            continue;
        }
        // Heard back through the microphone it may be written down either way: "A-01" or "A oh one".
        *air.talk.lock().unwrap() = (format!("{text} {}", spoken(&text)), Some(Instant::now() + Duration::from_secs(120)));
        let _ = tell.send(Ev::Speaking(true));
        busy.store(true, SeqCst);
        for s in sentences(&text) {
            if !mine() {
                break;
            }
            let add = |a: &[f32]| {
                let mut q = air.sound.lock().unwrap();
                if mine() {
                    q.extend(a);
                }
                mine()
            };
            let t = newer.lock().unwrap().clone().unwrap_or_else(|| t.clone());
            booth.make(&s, &t, false, &mut |a| add(a));
            add(&vec![0.0; (rate as f32 * 0.2) as usize]);
        }
        busy.store(false, SeqCst);
        while mine() && !air.sound.lock().unwrap().is_empty() {
            std::thread::sleep(Duration::from_millis(15));
        }
        // Rooms ring for a moment, and the sentence that holds the echo ends later still.
        air.talk.lock().unwrap().1 = Some(Instant::now() + Duration::from_millis(700 + air.late.load(SeqCst) as u64));
        let _ = tell.send(Ev::Speaking(false));
    }
    Ok(())
}

fn listen_to(mut ears: Ears, parts: &Sender<(Said, String, Instant)>, air: &Air, off: &AtomicBool, tell: &Sender<Ev>, want: Arc<Mutex<Want>>) {
    let mut from = Listener::new(want);
    // The bar on the screen moves only when there is something to see, so that a quiet room costs nothing.
    let (mut loud, mut said, mut shown, mut bar) = (0f32, Instant::now(), Shown::default(), 0f32);
    while !off.load(SeqCst) {
        let s = from.next();
        let now = from.shown();
        if now != shown {
            shown = now;
            let _ = tell.send(Ev::Mic(shown.clone()));
        }
        let Some(s) = s else {
            if said.elapsed() > Duration::from_millis(400) {
                said = Instant::now();
                if bar > 0.0 {
                    bar = 0.0;
                    let _ = tell.send(Ev::Level(0.0));
                }
            }
            continue;
        };
        let came = Instant::now();
        loud = s.iter().fold(loud, |m, x| m.max(x.abs()));
        if said.elapsed() > Duration::from_millis(150) {
            if (loud - bar).abs() > 0.02 || loud < 0.01 && bar > 0.0 {
                bar = if loud < 0.01 { 0.0 } else { loud };
                let _ = tell.send(Ev::Level(bar));
            }
            (loud, said) = (0.0, Instant::now());
        }
        let talk = {
            let t = air.talk.lock().unwrap();
            t.1.filter(|u| *u > Instant::now()).map(|_| t.0.clone()).unwrap_or_default()
        };
        let own = format!(" {} ", plain(&talk));
        let done = ears.hear(&s, |k| {
            // While it talks, a word that it is saying itself counts for nothing.
            if !talk.is_empty() && !own.contains(&format!(" {k} ")) {
                let _ = tell.send(Ev::Key(k.into()));
            }
        });
        for one in done {
            let _ = parts.send((one, talk.clone(), came));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_sentence_by_sentence() {
        assert_eq!(sentences("Group 1 of 4. Four orders, all the same. OK. In each box, one mug."), ["Group 1 of 4.", "Four orders, all the same.", "OK. In each box, one mug."]);
        assert_eq!(sentences("In each box, one 12 oz. enamel mug. Mary J. Smith in St. Louis, MO. It weighs 2 lbs. Next"), ["In each box, one 12 oz. enamel mug.", "Mary J. Smith in St. Louis, MO.", "It weighs 2 lbs.", "Next"]);
    }

    #[test]
    fn the_tone_is_short_and_soft_and_comes_first() {
        let a = Air::default();
        a.sound.lock().unwrap().extend([1.0; 10]);
        *a.chime.lock().unwrap() = [0.5; 3].into();
        assert_eq!(a.next(5), [0.5, 0.5, 0.5, 1.0, 1.0]);
        assert_eq!(a.next(10)[7..], [1.0, 0.0, 0.0]);
        let t = tone(24000);
        assert!(t.len() == 2400 && t.iter().all(|s| s.abs() < 0.1) && t[0] == 0.0 && t[2399].abs() < 0.01);
        assert!(tone(0).is_empty());
    }

    /// Needs the voice files: OPENSHIP_VOICE=<folder> cargo test --release -- --ignored
    #[test]
    #[ignore]
    fn hears_what_it_says() {
        hears(&["supertonic:0", "supertonic:3", "supertonic:6", "supertonic:9"], &LINES);
    }

    /// What reading out and writing down cost. ENGINE is what slim.rs tells the engine, with ; between the lines, and THREADS how
    /// many each may use.
    #[test]
    #[ignore]
    fn costs() {
        let home = home(Path::new("/nowhere"));
        let used = || std::fs::read_to_string("/proc/self/stat").unwrap().rsplit(") ").next().unwrap().split(' ').skip(11).take(2).map(|n| n.parse::<f64>().unwrap()).sum::<f64>() / 100.0;
        let held = || std::fs::read_to_string("/proc/self/smaps_rollup").unwrap().lines().find(|l| l.starts_with("Pss_Anon")).unwrap().split_whitespace().nth(1).unwrap().parse::<f64>().unwrap() / 1024.0;
        let lines = ["Group 2 of 6.", "Four orders, all the same.", "In each box, one door shelf bin.", "It's all in Aisle 1, bin A-01.", "Next one please, and then print the labels."];
        // The best of three, because this computer has other things to do too.
        let best = |f: &mut dyn FnMut()| (0..3).map(|_| { let (c, t) = (used(), Instant::now()); f(); (used() - c, t.elapsed().as_secs_f64()) }).fold((99.0, 99.0), |a: (f64, f64), b| (a.0.min(b.0), a.1.min(b.1)));
        let was = held();
        let reader = Reader::new(&home).unwrap();
        let mut made = vec![];
        let (work, took) = best(&mut || made = lines.iter().map(|l| reader.read(l, 3, 1.05)).collect::<Vec<_>>());
        let secs: f64 = made.iter().map(|(a, r)| a.len() as f64 / *r as f64).sum();
        println!("COST reading {secs:.1} s: {work:.2} s of work, {took:.2} s, {:.0} MB", held() - was);
        drop(reader);
        let said: Vec<Vec<f32>> = made.iter().map(|(a, r)| resample(a, *r, 16000)).collect();
        let was = held();
        let scribe = Scribe::new(&home).unwrap();
        let mut text = vec![];
        let (work, took) = best(&mut || text = said.iter().map(|s| scribe.write(s, "door shelf bin")).collect::<Vec<_>>());
        println!("COST writing: {work:.2} s of work, {took:.2} s, {:.0} MB. {text:?}", held() - was);
        let was = held();
        let mut ears = Ears::new(&home).unwrap();
        let sound: Vec<f32> = said.concat();
        let (work, _) = best(&mut || sound.chunks(1600).for_each(|c| _ = ears.hear(c, |_| {})));
        let (rest, _) = best(&mut || vec![0.0001; sound.len()].chunks(1600).for_each(|c| _ = ears.hear(c, |_| {})));
        println!("COST listening to {:.1} s: {work:.2} s of work, or {rest:.2} s when nobody talks, {:.0} MB", sound.len() as f64 / 16000.0, held() - was);
    }

    /// The many ways to stop for a moment and to go on.
    #[test]
    #[ignore]
    fn hears_every_pause() {
        let stop = ["Pause.", "Hold on.", "Hold on a second.", "Hold up.", "Hang on.", "Wait.", "Wait a second.", "One second.", "One moment.", "Give me a minute.", "Stop.", "Take a break.", "I'll be right back."];
        let go = ["Unpause.", "Continue.", "Resume.", "Keep going.", "Go on.", "Go ahead.", "Carry on.", "Let's go.", "I'm back.", "Okay, I'm ready.", "Start again.", "Back to work.", "Where were we?"];
        let all: Vec<_> = stop.iter().map(|s| (*s, "Pause")).chain(go.iter().map(|s| (*s, "Continue"))).collect();
        hears(&["supertonic:0", "supertonic:3", "supertonic:6"], &all);
    }

    /// Every way to say every command, as ui/guide.js has them, with one voice each. Prints what was written down for the
    /// ones that weren't understood. VOICE picks the voice, and PART which of four quarters.
    #[test]
    #[ignore]
    fn hears_the_guide() {
        let js = include_str!("../../ui/guide.js");
        let from = js.find("const GUIDE = ").unwrap() + 14;
        let all: Vec<(String, Vec<(String, String, Vec<String>, String)>)> = serde_json::from_str(&js[from..from + js[from..].find("\n];").unwrap() + 2]).unwrap();
        let lines: Vec<(String, String)> = all.into_iter().flat_map(|g| g.1).filter_map(|(a, _, more, means)| Some((means.strip_prefix("Do(")?.strip_suffix(')')?.to_string(), [vec![a], more].concat()))).flat_map(|(m, says)| says.into_iter().map(move |s| (format!("{s}."), m.clone()))).collect();
        let part: usize = std::env::var("PART").ok().and_then(|p| p.parse().ok()).unwrap_or(0);
        let some: Vec<(&str, &str)> = lines.iter().enumerate().filter(|(n, _)| n % 4 == part).map(|(_, (a, b))| (a.as_str(), b.as_str())).collect();
        hears(&[&std::env::var("VOICE").unwrap_or("supertonic:3".into())], &some);
    }

    /// Other weights and boxes, and questions, the way they are really written down. Prints the ones that went wrong. What
    /// must never happen: another number than the one that was said.
    #[test]
    #[ignore]
    fn hears_changes() {
        use crate::words::{understand, Ask, Heard};
        crate::words::know_boxes(vec!["Medium box".into(), "Small box".into()]);
        let lines: Vec<(&str, Ask)> = vec![
            ("That's wrong, change weight to 22 pounds.", Ask::Ounces(352.0)), ("Change the weight to 2 pounds.", Ask::Ounces(32.0)), ("Make it 4 pounds.", Ask::Ounces(64.0)), ("No, it's 1 pound 4 ounces.", Ask::Ounces(20.0)),
            ("Set weight 12 ounces.", Ask::Ounces(12.0)), ("I mean 3 pounds.", Ask::Ounces(48.0)), ("It weighs 2 pounds and 8 ounces.", Ask::Ounces(40.0)), ("Change the weight to 2 kilograms.", Ask::Grams(2000.0)), ("Change the weight to 8 ounces.", Ask::Ounces(8.0)),
            ("Change the box to 14 by 10 by 6.", Ask::Size([14.0, 10.0, 6.0], None)), ("Make the box 12 by 9 by 4 inches.", Ask::Size([12.0, 9.0, 4.0], Some(false))), ("Make it 8 by 8 by 2.", Ask::Size([8.0, 8.0, 2.0], None)),
            ("Use the medium box.", Ask::Carton("Medium box".into())), ("Use a bigger box.", Ask::Bigger), ("Use a smaller box.", Ask::Smaller), ("Back to the usual box.", Ask::Usual), ("No, put it back.", Ask::PutBack),
            ("What's the rate for this?", Ask::Price), ("How much is shipping?", Ask::Price), ("What's the cheapest?", Ask::Least), ("What's the fastest?", Ask::Soonest), ("What does it weigh?", Ask::Weight), ("What box is it?", Ask::Box), ("Where does it go?", Ask::Who),
            ("When is it due?", Ask::Due), ("What did they pay for shipping?", Ask::Paid), ("How many do we have?", Ask::Stock), ("What's the SKU?", Ask::Sku), ("What's the part number?", Ask::PartNo), ("Is there a note?", Ask::Note), ("Print it again.", Ask::Again),
        ];
        let not = ["My dog weighs 20 pounds.", "The room is 14 by 10 by 8 feet.", "Did you use a bigger box for that?", "I lost 22 pounds last year."];
        let home = home(Path::new("/nowhere"));
        let (scribe, mut ears) = (Scribe::new(&home).unwrap(), Ears::new(&home).unwrap());
        let (mut n, mut bad, mut worse) = (0, vec![], vec![]);
        for voice in std::env::var("VOICE").unwrap_or("supertonic:3,supertonic:0,supertonic:6".into()).split(',') {
            let reader = crate::voices::reader(&home, voice);
            for (say, want) in lines.iter().map(|(s, a)| (*s, Some(a))).chain(not.iter().map(|s| (*s, None))) {
                let (a, r) = reader(say);
                let mut s = vec![0.0; 6000];
                s.extend(resample(&a, r, 16000));
                s.extend([0.0; 12000]);
                let got: Vec<Said> = s.chunks(1600).flat_map(|c| ears.hear(c, |_| {})).collect();
                let text: Vec<String> = got.iter().map(|g| scribe.write(&g.0, "")).collect();
                let means: Vec<Ask> = text.iter().filter_map(|t| if let Heard::Ask(a) = understand(t, &[]) { Some(a) } else { None }).collect();
                n += 1;
                if means.first() != want {
                    bad.push(format!("{voice} {say} -> {text:?} {means:?}"));
                    if means.iter().any(|a| matches!(a, Ask::Ounces(_) | Ask::Grams(_) | Ask::Size(..) | Ask::Carton(_))) {
                        worse.push(format!("{say} -> {text:?}"));
                    }
                }
            }
        }
        println!("{} of {n} right\n{}", n - bad.len(), bad.join("\n"));
        assert!(worse.is_empty(), "{worse:?}");
        assert!(bad.len() * 10 <= n);
    }

    /// The same with the extra voices. They have to be there: gets_more_voices puts them into OPENSHIP_VOICE.
    #[test]
    #[ignore]
    fn hears_what_the_others_say() {
        hears(&["kokoro:3", "kokoro:2", "kokoro:16", "kokoro:14"], &LINES);
    }

    const LINES: [(&str, &str); 21] = [("Skip this one.", "Skip"), ("Skip.", "Skip"), ("Pause.", "Pause"), ("Keep going.", "Continue"), ("Go back.", "Back"), ("Add them.", "Add"), ("Add it.", "Add"), ("Not now.", "Later"), ("Print labels.", "Print"), ("Pay for the labels.", "Buy"), ("Buy the labels.", "Buy"), ("Buy the label.", "Buy"), ("Next.", "Next"), ("Next one.", "Next"), ("Say that again.", "Repeat"), ("All packed.", "Next"), ("Did you skip lunch today?", ""), ("My back hurts.", ""), ("We should print labels tomorrow after school.", ""), ("Paws off that box, please.", ""), ("Where did I put the tape?", "")];
    /// While it waits, everything like "unpause" wakes it up, and "pause" said again doesn't. VOICE is a list with commas.
    #[test]
    #[ignore]
    fn unpauses() {
        let go = ["Unpause.", "Unpause it.", "Unpause that.", "Unpause packing.", "Okay, unpause.", "Unpause please.", "End pause.", "End the pause.", "Stop pausing.", "Resume.", "Continue.", "Keep going.", "I'm back.", "Go.", "Start."];
        let not = ["Pause.", "Pause it.", "Okay, pause.", "Hold on.", "Next one.", "Where did I put the tape?", "I will be there in a minute.", "Can you pass me the scissors?"];
        let home = home(Path::new("/nowhere"));
        let (scribe, mut ears) = (Scribe::new(&home).unwrap(), Ears::new(&home).unwrap());
        let (mut n, mut bad) = (0, vec![]);
        for voice in std::env::var("VOICE").unwrap_or("supertonic:3".into()).split(',') {
            let reader = crate::voices::reader(&home, voice);
            for (say, want) in go.iter().map(|s| (*s, true)).chain(not.iter().map(|s| (*s, false))) {
                let (a, r) = reader(say);
                let mut s = vec![0.0; 6000];
                s.extend(resample(&a, r, 16000));
                s.extend([0.0; 12000]);
                let got: Vec<Said> = s.chunks(1600).flat_map(|c| ears.hear(c, |_| {})).collect();
                let mut text = String::new();
                let mut woke = false;
                for (sound, keys, _) in &got {
                    text = scribe.write(sound, "");
                    woke |= crate::words::wakes(&text, keys) || crate::words::decide(&text, keys, sound.len() as f32 / 16000.0 - 0.4, &[]) == crate::words::Heard::Do(crate::words::Cmd::Continue);
                }
                n += 1;
                if woke != want {
                    bad.push(format!("{voice} {say} -> {text:?} {:?}", got.iter().map(|g| &g.1).collect::<Vec<_>>()));
                }
            }
        }
        println!("{} of {n} right\n{}", n - bad.len(), bad.join("\n"));
        assert!(bad.len() * 20 <= n);
    }

    fn hears(voices: &[&str], lines: &[(&str, &str)]) {
        let home = home(Path::new("/nowhere"));
        let (scribe, mut ears) = (Scribe::new(&home).unwrap(), Ears::new(&home).unwrap());
        let mut bad = vec![];
        let (mut n, mut slow) = (0, Duration::ZERO);
        for voice in voices {
            let reader = crate::voices::reader(&home, voice);
            for &(say, want) in lines {
                let (a, r) = reader(say);
                let mut s = vec![0.0; 6000];
                s.extend(resample(&a, r, 16000));
                s.extend([0.0; 12000]);
                let mut got = vec![];
                for c in s.chunks(1600) {
                    got.extend(ears.hear(c, |_| {}));
                }
                let t = Instant::now();
                let mut means = String::new();
                let mut text = String::new();
                for (sound, keys, _) in &got {
                    text = scribe.write(sound, "");
                    if let crate::words::Heard::Do(c) = crate::words::decide(&text, keys, sound.len() as f32 / 16000.0 - 0.4, &[]) {
                        means = format!("{c:?}");
                    }
                }
                slow = slow.max(t.elapsed());
                n += 1;
                if means != want {
                    bad.push(format!("{voice} {say} -> {text:?} {means:?} {:?}", got.iter().map(|g| &g.1).collect::<Vec<_>>()));
                }
            }
        }
        println!("{} of {n} right, slowest {slow:?}\n{}", n - bad.len(), bad.join("\n"));
        assert!(bad.len() * 10 <= n);
        // What must never happen: a sentence about something else that prints or pays.
        assert!(!bad.iter().any(|b| b.contains("\"Print\"") || b.contains("\"Buy\"")));
    }

    /// Recordings named like pause.wav in the folder CLIPS, through quiet and noisy microphones, brought up as in the app.
    #[test]
    #[ignore]
    fn hears_quiet_microphones() {
        let home = home(Path::new("/nowhere"));
        let scribe = Scribe::new(&home).unwrap();
        let clips = PathBuf::from(std::env::var("CLIPS").unwrap());
        let (mut n, mut bad) = (0, vec![]);
        for (level, noise) in [(1.0, 0.0005), (0.3, 0.0003), (0.3, 0.003), (0.05, 0.00002), (0.01, 0.00001), (0.01, 0.0002)] {
            for (name, want) in [("pause", "Pause"), ("next", "Next"), ("print", "Print"), ("continue", "Continue"), ("buy", "Buy"), ("stray", "")] {
                let w = Wave::read(&clips.join(format!("{name}.wav")).to_string_lossy()).unwrap();
                let clip = resample(w.samples(), w.sample_rate(), 16000);
                for known in [None, Some(0.08 * level)] {
                    let (mut ears, mut boost, mut seed) = (Ears::new(&home).unwrap(), sound::Boost::new(None, known), 5u32);
                    let mut s = vec![0.0; 9000 + n * 97 % 1600];
                    s.extend(&clip);
                    s.extend([0.0; 12000]);
                    let mut means = String::new();
                    let mut text = String::new();
                    for c in s.chunks(1600) {
                        let mut c: Vec<f32> = c.iter().map(|x| { seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); x * level + ((seed >> 16) as f32 / 32768.0 - 1.0) * noise }).collect();
                        boost.lift(&mut c);
                        for (sound, keys, _) in ears.hear(&c, |_| {}) {
                            text = scribe.write(&sound, "");
                            if let crate::words::Heard::Do(c) = crate::words::decide(&text, &keys, sound.len() as f32 / 16000.0 - 0.4, &[]) {
                                means = format!("{c:?}");
                            }
                        }
                    }
                    n += 1;
                    if means != want {
                        bad.push(format!("{name} at {level} with noise {noise}, known {known:?} -> {text:?} {means:?}"));
                    }
                }
            }
        }
        println!("{} of {n} right\n{}", n - bad.len(), bad.join("\n"));
        assert!(bad.len() * 10 <= n);
    }

    /// Downloads the real files into OPENSHIP_VOICE, the way the app does.
    #[test]
    #[ignore]
    fn gets_the_voice() {
        let home = home(Path::new("/nowhere"));
        std::fs::create_dir_all(&home).unwrap();
        let mut last = (0, 0);
        fetch(&home, &AtomicBool::new(false), |got, all| last = (got, all)).unwrap();
        assert!(ready(&home));
        println!("{} of {} bytes", last.0, last.1);
    }

    /// The same for the extra voices, 350 MB.
    #[test]
    #[ignore]
    fn gets_more_voices() {
        let home = home(Path::new("/nowhere"));
        std::fs::create_dir_all(&home).unwrap();
        let (mut last, at) = ((0, 0), Instant::now());
        fetch_extra(&home, &AtomicBool::new(false), |got, all| last = (got, all)).unwrap();
        assert!(extra(&home).0);
        println!("{} of {} bytes in {:?}", last.0, last.1, at.elapsed());
    }

    /// A folder of recordings named like Skip-3.wav, where the front says what each should do and "neg" is nothing.
    #[test]
    #[ignore]
    fn hears_a_folder() {
        let home = home(Path::new("/nowhere"));
        let scribe = Scribe::new(&home).unwrap();
        let mut all: Vec<_> = std::fs::read_dir(std::env::var("OPENSHIP_FOLDER").unwrap()).unwrap().flatten().map(|f| f.path()).collect();
        all.sort();
        let mut tally: std::collections::BTreeMap<String, (usize, usize)> = Default::default();
        let mut slow = vec![];
        for f in all {
            let want = f.file_stem().unwrap().to_string_lossy().split('-').next().unwrap().to_string();
            let mut ears = Ears::new(&home).unwrap();
            let w = Wave::read(&f.to_string_lossy()).unwrap();
            let mut s = w.samples().to_vec();
            s.extend([0.0; 9600]);
            let mut got = vec![];
            for c in s.chunks(1600) {
                got.extend(ears.hear(c, |_| {}));
            }
            let (mut means, mut text) = ("neg".to_string(), String::new());
            for (sound, keys, _) in &got {
                let t = Instant::now();
                text = scribe.write(sound, "");
                slow.push(t.elapsed().as_millis());
                if let crate::words::Heard::Do(c) = crate::words::decide(&text, keys, sound.len() as f32 / 16000.0 - 0.4, &[]) {
                    means = format!("{c:?}");
                }
            }
            let t = tally.entry(want.clone()).or_default();
            t.1 += 1;
            if means == want { t.0 += 1 } else { println!("{} -> {text:?} {means} {:?}", f.file_name().unwrap().to_string_lossy(), got.iter().map(|g| &g.1).collect::<Vec<_>>()); }
        }
        slow.sort();
        println!("{tally:?} middle {} ms, slowest {} ms", slow[slow.len() / 2], slow.last().unwrap());
    }
}
