//! The linked phone as a microphone and speaker. The Android app sends what its microphone hears, a tenth of a second
//! at a time, and each answer brings back what has to come out of the phone. For the rest of the app the phone is one
//! more device (sound.rs), so the listening, the voices and the commands are the same as at the computer.
//!
//! One phone at a time, and the newest one wins. The sound stays inside the own network and is never kept.

use crate::sound::Dev;
use std::collections::VecDeque;
use std::sync::mpsc::Sender;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Its id as a device.
pub const PHONE: &str = "phone";
/// How many samples a second go to the phone. What comes from it has 16,000.
pub const RATE: i32 = 24000;
/// The phone keeps this much ahead, so that a hiccup in the Wi-Fi isn't heard.
pub const AHEAD: Duration = Duration::from_millis(300);
/// So long may the phone be silent before it counts as gone.
const GONE: Duration = Duration::from_secs(3);
/// Three seconds that nobody fetched are too old to be read out.
const MOST: usize = RATE as usize * 3;

struct Phone {
    who: String,
    name: String,
    came: Instant,
    ear: Option<Sender<Vec<f32>>>,
    mouth: VecDeque<i16>,
}

static NOW: Mutex<Option<Phone>> = Mutex::new(None);

fn now() -> std::sync::MutexGuard<'static, Option<Phone>> {
    NOW.lock().unwrap_or_else(|e| e.into_inner())
}

/// A phone starts to talk. Whichever did before is out.
pub fn begin(who: &str, name: &str) {
    let name: String = name.chars().filter(|c| !c.is_control()).take(40).collect();
    let name = if name.trim().is_empty() { "Phone".into() } else { name.trim().to_string() };
    *now() = Some(Phone { who: who.into(), name, came: Instant::now(), ear: None, mouth: VecDeque::new() });
}

/// It stopped by itself, or somebody turned the voice off.
pub fn end(who: Option<&str>) {
    let mut p = now();
    if who.is_none_or(|w| p.as_ref().is_some_and(|p| p.who == w)) {
        *p = None;
    }
}

pub fn is(who: &str) -> bool {
    now().as_ref().is_some_and(|p| p.who == who)
}

pub fn here() -> bool {
    now().as_ref().is_some_and(|p| p.came.elapsed() < GONE)
}

/// What a sentence came through isn't known for sure right after a change, so for a while everything counts as said
/// from afar.
pub fn lately() -> bool {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if now().is_some() {
        *last = Some(Instant::now());
    }
    last.is_some_and(|l| l.elapsed() < Duration::from_secs(12))
}

/// The phone as a device, while one is talking.
pub fn dev() -> Option<Dev> {
    now().as_ref().filter(|p| p.came.elapsed() < GONE).map(|p| Dev { id: PHONE.into(), name: p.name.clone(), ..Default::default() })
}

/// What the phone heard, as numbers of 16 bits. The answer is what it has to play, or None when it isn't the one.
pub fn swap(who: &str, heard: &[u8]) -> Option<Vec<u8>> {
    let mut held = now();
    let p = held.as_mut().filter(|p| p.who == who)?;
    p.came = Instant::now();
    let s: Vec<f32> = heard.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
    if p.ear.as_ref().is_some_and(|e| e.send(s).is_err()) {
        p.ear = None;
    }
    Some(p.mouth.drain(..).flat_map(i16::to_le_bytes).collect())
}

/// From now on the sound goes here.
pub fn hear(to: Sender<Vec<f32>>) -> bool {
    now().as_mut().map(|p| p.ear = Some(to)).is_some()
}

pub fn play(s: &[f32]) {
    if let Some(p) = &mut *now() {
        p.mouth.extend(s.iter().map(|x| (x.clamp(-1.0, 1.0) * 32767.0) as i16));
        let over = p.mouth.len().saturating_sub(MOST);
        p.mouth.drain(..over);
    }
}

/// How many samples are due after `gap`, with a head start when something begins after a silence.
pub struct Pace {
    owed: f64,
    quiet: Duration,
}

impl Pace {
    pub fn new() -> Pace {
        Pace { owed: 0.0, quiet: Duration::from_secs(1) }
    }
    /// `any` says whether there is something to read out. None while it is quiet, and then nothing has to be sent.
    pub fn due(&mut self, gap: Duration, any: bool) -> Option<usize> {
        let idle = self.quiet > Duration::from_millis(500);
        self.quiet = if any { Duration::ZERO } else { self.quiet + gap };
        self.owed += gap.as_secs_f64() * RATE as f64;
        if idle {
            self.owed = if any { AHEAD.as_secs_f64() * RATE as f64 } else { 0.0 };
        }
        let n = self.owed as usize;
        self.owed -= n as f64;
        (n > 0).then_some(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn one_phone_at_a_time_and_sound_both_ways() {
        assert!(swap("a", &[]).is_none() && dev().is_none() && !hear(channel().0));
        begin("a", " Pixel\n6 ");
        assert_eq!(dev().unwrap(), Dev { id: PHONE.into(), name: "Pixel6".into(), ..Default::default() });
        let (to, sound) = channel();
        assert!(hear(to) && here() && lately());
        play(&[0.5, -2.0]);
        assert_eq!(swap("a", &[0, 0x40, 0, 0x80, 7]).unwrap(), [0xff, 0x3f, 0x01, 0x80]);
        assert_eq!(sound.recv().unwrap(), [0.5, -1.0]);
        assert!(swap("a", &[]).unwrap().is_empty());
        // Nothing old is read out to a phone that was away.
        play(&vec![0.1; MOST * 2]);
        assert_eq!(swap("a", &[]).unwrap().len(), MOST * 2);
        begin("b", "");
        assert!(swap("a", &[]).is_none() && dev().unwrap().name == "Phone");
        end(Some("a"));
        assert!(here());
        end(Some("b"));
        assert!(!here() && lately());
    }

    #[test]
    fn it_starts_ahead_and_then_keeps_time() {
        let (mut p, ms) = (Pace::new(), Duration::from_millis);
        assert_eq!(p.due(ms(20), false), None);
        assert_eq!(p.due(ms(20), true), Some(7200));
        assert_eq!(p.due(ms(20), true), Some(480));
        // A short gap between two sentences is played as silence.
        assert_eq!(p.due(ms(400), false), Some(9600));
        assert_eq!(p.due(ms(20), true), Some(480));
        for _ in 0..40 {
            p.due(ms(20), false);
        }
        assert_eq!(p.due(ms(20), false), None);
        assert_eq!(p.due(ms(20), true), Some(7200));
    }
}
