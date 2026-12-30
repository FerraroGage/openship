//! Who is linked, and who would like to be. A phone that scanned the code has the key and walks in. One that only knows
//! the short address, or that heard this computer call out, asks: both screens show the same four digits, and somebody
//! has to press yes on this one. phone.rs passes the questions on, and remote.rs shows them.

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::net::{IpAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Where phones listen for computers with OpenShip on them.
const CALL: u16 = 8718;
/// A question that nobody answers is gone after this.
const WAIT: Duration = Duration::from_secs(180);
/// The page that asked was closed.
const GONE: Duration = Duration::from_secs(12);
/// Who was told no isn't heard again for a while.
const NO: Duration = Duration::from_secs(120);
/// Screens ask for news all the time, so one that was quiet for longer isn't there.
const HERE: Duration = Duration::from_secs(45);

struct Seen {
    who: String,
    ip: IpAddr,
    app: bool,
    last: Instant,
}
struct Ask {
    id: String,
    who: String,
    ip: IpAddr,
    /// What both screens show.
    digits: String,
    at: Instant,
    /// When the phone last looked for the answer.
    looked: Instant,
    said: Option<bool>,
}

#[derive(Default)]
struct Book {
    seen: Vec<Seen>,
    asks: Vec<Ask>,
    nos: Vec<(IpAddr, Instant)>,
}
#[derive(Default)]
pub struct Doors(Mutex<Book>);

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

/// HMAC-SHA256. Shows that somebody has the key without telling it.
pub fn proof(key: &str, what: &str) -> String {
    let mut k = [0u8; 64];
    let kept = if key.len() > 64 { Sha256::digest(key).to_vec() } else { key.as_bytes().to_vec() };
    k[..kept.len()].copy_from_slice(&kept);
    let pad = |x: u8| k.map(|b| b ^ x);
    let inner = Sha256::new().chain_update(pad(0x36)).chain_update(what).finalize();
    hex(&Sha256::new().chain_update(pad(0x5c)).chain_update(inner).finalize())
}

/// A name that somebody else gave, short and without anything odd in it.
fn plain(name: &str) -> String {
    let n: String = name.chars().filter(|c| c.is_alphanumeric() || " -_.()+'’".contains(*c)).take(40).collect();
    n.trim().to_string()
}

/// What to call a device, from what its browser says about itself.
pub fn called(agent: &str) -> String {
    let model = || {
        let inside = agent.split_once('(')?.1.split_once(')')?.0;
        let m = inside.split(';').map(str::trim).skip_while(|p| !p.starts_with("Android")).nth(1)?;
        Some(plain(m.split(" Build/").next()?)).filter(|m| m.len() > 1 && m != "wv")
    };
    for (word, name) in [("iPhone", "iPhone"), ("iPad", "iPad"), ("CrOS", "Chromebook"), ("Windows", "Windows computer"), ("Macintosh", "Mac or iPad")] {
        if agent.contains(word) {
            return name.into();
        }
    }
    match agent.contains("Android") {
        true => model().unwrap_or_else(|| if agent.contains("Mobile") { "Android phone".into() } else { "Android tablet".into() }),
        false if agent.contains("Linux") => "Linux computer".into(),
        false => "Another device".into(),
    }
}

impl Doors {
    fn book(&self) -> MutexGuard<'_, Book> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Somebody with the key is here. True when that one wasn't known yet.
    pub fn came(&self, ip: IpAddr, agent: &str) -> bool {
        let (who, app, mut b) = (called(agent), agent.contains("OpenShipApp/"), self.book());
        if let Some(s) = b.seen.iter_mut().find(|s| s.ip == ip && s.who == who) {
            s.last = Instant::now();
            s.app = app;
            return false;
        }
        b.seen.push(Seen { who, ip, app, last: Instant::now() });
        if b.seen.len() > 20 {
            let old = (0..b.seen.len()).min_by_key(|n| b.seen[*n].last).unwrap_or(0);
            b.seen.remove(old);
        }
        true
    }

    /// Somebody without the key would like to come in. None when there are too many, or that one was just told no.
    pub fn knock(&self, ip: IpAddr, who: &str) -> Option<(String, String)> {
        let mut b = self.book();
        b.nos.retain(|(_, t)| t.elapsed() < NO);
        b.asks.retain(|a| a.ip != ip);
        if b.nos.iter().any(|(i, _)| *i == ip) || b.asks.iter().filter(|a| a.said.is_none()).count() >= 3 {
            return None;
        }
        let mut n = [0u8; 20];
        getrandom::fill(&mut n).ok()?;
        let (id, digits) = (hex(&n[..16]), format!("{:04}", u32::from_le_bytes([n[16], n[17], n[18], n[19]]) % 10_000));
        let who = Some(plain(who)).filter(|w| !w.is_empty()).unwrap_or_else(|| "Another device".into());
        b.asks.push(Ask { id: id.clone(), who, ip, digits: digits.clone(), at: Instant::now(), looked: Instant::now(), said: None });
        Some((id, digits))
    }

    /// What was said about that question: nothing yet, yes or no. None when there is no such question from there.
    pub fn answer(&self, ip: IpAddr, id: &str) -> Option<Option<bool>> {
        let mut b = self.book();
        let a = b.asks.iter_mut().find(|a| a.ip == ip && a.id == id)?;
        a.looked = Instant::now();
        Some(a.said)
    }

    /// The answer of whoever sits here.
    pub fn say(&self, id: &str, yes: bool) -> bool {
        let mut b = self.book();
        let Some(a) = b.asks.iter_mut().find(|a| a.id == id && a.said.is_none()) else { return false };
        a.said = Some(yes);
        let ip = a.ip;
        if !yes {
            b.nos.push((ip, Instant::now()));
        }
        true
    }

    /// Forgets questions that are over. True when one that still waited is gone.
    pub fn tidy(&self) -> bool {
        let mut b = self.book();
        let waits = |b: &Book| b.asks.iter().filter(|a| a.said.is_none()).count();
        let had = waits(&b);
        b.asks.retain(|a| a.at.elapsed() < WAIT && a.looked.elapsed() < GONE);
        waits(&b) != had
    }

    pub fn asks(&self) -> Value {
        self.book().asks.iter().filter(|a| a.said.is_none()).map(|a| json!({ "id": a.id, "who": a.who, "digits": a.digits })).collect()
    }
    /// The devices, the newest first.
    pub fn seen(&self) -> Value {
        let b = self.book();
        let mut l: Vec<&Seen> = b.seen.iter().collect();
        l.sort_by_key(|s| s.last.elapsed());
        l.iter().map(|s| json!({ "who": s.who, "ip": s.ip.to_string(), "app": s.app, "here": s.last.elapsed() < HERE, "ago": s.last.elapsed().as_secs() })).collect()
    }
}

/// What this computer is called on its network.
pub fn my_name() -> String {
    let n = std::env::var("COMPUTERNAME").ok().or_else(|| std::fs::read_to_string("/etc/hostname").ok()).unwrap_or_default();
    Some(plain(&n)).filter(|n| !n.is_empty()).unwrap_or_else(|| "PC".into())
}

/// Tells phones on the same network where this computer is, every other second. It never says the key. `mark` is
/// something that only a phone with the key can recognise, so that it finds this one again at a new address.
pub fn call_out(ip: IpAddr, host: String, key: String, off: Arc<AtomicBool>, wanted: impl Fn() -> bool + Send + 'static) {
    std::thread::spawn(move || {
        let what = json!({ "openship": 1, "at": host, "name": my_name(), "mark": &proof(&key, "mark")[..16] }).to_string();
        let mut s = None;
        while !off.load(SeqCst) {
            if wanted() {
                s = s.or_else(|| UdpSocket::bind((ip, 0)).ok().filter(|s| s.set_broadcast(true).is_ok()));
                if s.as_ref().is_some_and(|s| s.send_to(what.as_bytes(), ("255.255.255.255", CALL)).is_err()) {
                    s = None;
                }
            }
            for _ in 0..4 {
                if off.load(SeqCst) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(500));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_a_device_by_what_it_says() {
        for (a, b) in [
            ("Mozilla/5.0 (Linux; Android 14; Pixel 8 Build/UQ1A.240205; wv) AppleWebKit/537.36 Chrome/120 Mobile Safari/537.36 OpenShipApp/0.19.0", "Pixel 8"),
            ("Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Mobile Safari/537.36", "Android phone"),
            ("Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36", "Android tablet"),
            ("Mozilla/5.0 (iPhone; CPU iPhone OS 17_2 like Mac OS X) AppleWebKit/605.1.15 Mobile/15E148 Safari/604.1", "iPhone"),
            ("Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/120", "Windows computer"),
            ("curl/8", "Another device"),
        ] {
            assert_eq!(called(a), b, "{a}");
        }
        assert_eq!(plain(" <b>Gun\u{202e}</b> shop's phone "), "bGunb shop's phone");
    }

    #[test]
    fn nobody_comes_in_without_a_yes() {
        let (d, a, b): (_, IpAddr, IpAddr) = (Doors::default(), [10, 0, 0, 5].into(), [10, 0, 0, 6].into());
        let (id, digits) = d.knock(a, "Pixel 8").unwrap();
        assert!(digits.len() == 4 && id.len() == 32);
        assert_eq!(d.answer(a, &id), Some(None));
        // Another device can't look at the answer, and a wrong question has none.
        assert_eq!(d.answer(b, &id), None);
        assert_eq!(d.answer(a, "x"), None);
        assert_eq!(d.asks()[0]["digits"], json!(digits));
        assert!(d.say(&id, true) && !d.say(&id, false));
        assert_eq!(d.answer(a, &id), Some(Some(true)));
        assert_eq!(d.asks(), json!([]));
        // After a no there is a pause, and only for that one.
        let (id, _) = d.knock(b, "").unwrap();
        assert_eq!(d.asks()[0]["who"], "Another device");
        assert!(d.say(&id, false));
        assert_eq!(d.answer(b, &id), Some(Some(false)));
        assert!(d.knock(b, "again").is_none() && d.knock(a, "again").is_some());
        // Three at once is the most, and asking again only replaces the question.
        for n in 7..9 {
            assert!(d.knock([10, 0, 0, n].into(), "x").is_some());
        }
        assert!(d.knock([10, 0, 0, 9].into(), "x").is_none() && d.knock(a, "x").is_some());
        assert!(!d.tidy());
    }

    #[test]
    fn remembers_who_was_here() {
        let d = Doors::default();
        let ip: IpAddr = [10, 0, 0, 5].into();
        assert!(d.came(ip, "iPhone") && !d.came(ip, "iPhone") && d.came(ip, "Windows"));
        assert_eq!(d.seen().as_array().unwrap().len(), 2);
        assert_eq!(d.seen()[0]["here"], true);
        for n in 0..40 {
            d.came([10, 0, 1, n].into(), "iPhone");
        }
        assert_eq!(d.seen().as_array().unwrap().len(), 20);
    }

    #[test]
    fn proves_the_key() {
        // From RFC 4231, test 2.
        assert_eq!(proof("Jefe", "what do ya want for nothing?"), "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
    }
}
