//! A shop that began on a phone (alone.rs) moves to a PC. The PC shows its usual code, and in it stands a secret that
//! only a camera sees: it comes after the #, and that part never goes over the network. The phone encrypts everything
//! with it: the list, the photos and the keys of the stores. So nobody else on the same Wi-Fi can read it, and the PC
//! knows that it comes from whoever saw its screen. An empty PC takes the shop right away. One with a shop asks first,
//! and what it had goes into a backup.
use crate::web::keys;
use crate::{db, say, App, Out};
use anyhow::{bail, ensure, Context, Result};
use base64::Engine;
use chrono::Local;
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};

/// How much goes at once, and how much more it is once it is encrypted.
const PIECE: usize = 2 * 1024 * 1024;
pub const MOST: usize = PIECE + 64;
/// More than this is no shop.
const PIECES: u32 = 4000;
const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::URL_SAFE_NO_PAD;

/// What is this device's own. It isn't taken over from another one.
const HERE: [&str; 26] = [
    "shipPrinter", "printer", "scale", "bigScreen", "secondShows", "screens", "mic", "micName", "micLock", "micRank", "speaker", "speakerName", "boost", "volume", "voice", "voiceSpare", "voicesKept",
    "voiceWho", "fishModel", "auto", "phoneStay", "phoneAddresses", "phonePays", "phoneFind", "devicesTab", "startPage",
];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct About {
    /// Of the database.
    schema: i64,
    version: String,
    name: String,
    orders: usize,
    parts: usize,
}

/// One key for each direction and each try, so that no number is ever used twice with the same one.
fn lock(secret: &[u8; 32], way: &str, salt: &str) -> LessSafeKey {
    let mut h = Sha256::new();
    for part in [b"OpenShip moves".as_slice(), way.as_bytes(), salt.as_bytes(), secret] {
        h.update((part.len() as u32).to_be_bytes());
        h.update(part);
    }
    LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &h.finalize()).expect("32 bytes"))
}
fn number(n: u32) -> Nonce {
    let mut b = [0; 12];
    b[8..].copy_from_slice(&n.to_be_bytes());
    Nonce::assume_unique_for_key(b)
}
fn seal(k: &LessSafeKey, n: u32, of: u32, mut b: Vec<u8>) -> Vec<u8> {
    k.seal_in_place_append_tag(number(n), Aad::from(of.to_be_bytes()), &mut b).expect("small enough");
    b
}
fn unseal(k: &LessSafeKey, n: u32, of: u32, mut b: Vec<u8>) -> Option<Vec<u8>> {
    let long = k.open_in_place(number(n), Aad::from(of.to_be_bytes()), &mut b).ok()?.len();
    b.truncate(long);
    Some(b)
}

/// What goes along, one after the other: how long its name is, the name, how long it is, and itself.
struct Bundle(Vec<(String, Load)>);
#[cfg_attr(not(feature = "alone"), allow(dead_code))]
enum Load {
    Bytes(Vec<u8>),
    File(PathBuf, u64),
}
#[cfg_attr(not(feature = "alone"), allow(dead_code))]
impl Bundle {
    fn long(&self) -> u64 {
        self.0.iter().map(|(n, l)| 12 + n.len() as u64 + match l { Load::Bytes(b) => b.len() as u64, Load::File(_, n) => *n }).sum()
    }
    fn pieces(&self) -> u32 {
        self.long().div_ceil(PIECE as u64).max(1) as u32
    }
    /// Hands it on piece by piece.
    fn each(&self, mut f: impl FnMut(u32, Vec<u8>) -> Result<()>) -> Result<()> {
        let (mut now, mut n) = (Vec::with_capacity(PIECE + 64), 0);
        let mut put = |b: &[u8], f: &mut dyn FnMut(u32, Vec<u8>) -> Result<()>| -> Result<()> {
            let mut b = b;
            while !b.is_empty() {
                let k = b.len().min(PIECE - now.len());
                now.extend_from_slice(&b[..k]);
                b = &b[k..];
                if now.len() == PIECE {
                    f(n, std::mem::replace(&mut now, Vec::with_capacity(PIECE + 64)))?;
                    n += 1;
                }
            }
            Ok(())
        };
        for (name, load) in &self.0 {
            put(&(name.len() as u32).to_be_bytes(), &mut f)?;
            put(name.as_bytes(), &mut f)?;
            match load {
                Load::Bytes(b) => {
                    put(&(b.len() as u64).to_be_bytes(), &mut f)?;
                    put(b, &mut f)?;
                }
                Load::File(p, long) => {
                    put(&long.to_be_bytes(), &mut f)?;
                    let (mut r, mut left, mut b) = (std::fs::File::open(p)?.take(*long), *long, vec![0; 64 * 1024]);
                    while left > 0 {
                        let k = r.read(&mut b)?;
                        ensure!(k > 0, "A photo changed on the way. Try again.");
                        put(&b[..k], &mut f)?;
                        left -= k as u64;
                    }
                }
            }
        }
        if !now.is_empty() || n == 0 {
            f(n, now)?;
        }
        Ok(())
    }
}

/// The other way around: reads what came, piece by piece, out of the file that they were kept in.
struct Pieces {
    from: std::io::BufReader<std::fs::File>,
    key: LessSafeKey,
    n: u32,
    of: u32,
    now: std::io::Cursor<Vec<u8>>,
}
impl Read for Pieces {
    fn read(&mut self, to: &mut [u8]) -> std::io::Result<usize> {
        loop {
            let k = self.now.read(to)?;
            if k > 0 || self.n == self.of || to.is_empty() {
                return Ok(k);
            }
            let mut long = [0; 4];
            self.from.read_exact(&mut long)?;
            let mut b = vec![0; (u32::from_be_bytes(long) as usize).min(MOST)];
            self.from.read_exact(&mut b)?;
            self.now = std::io::Cursor::new(unseal(&self.key, self.n, self.of, b).ok_or(std::io::ErrorKind::InvalidData)?);
            self.n += 1;
        }
    }
}
impl Pieces {
    /// The next thing: its name and how long it is.
    fn next(&mut self) -> Result<Option<(String, u64)>> {
        let mut long = [0; 4];
        if self.read(&mut long[..1])? == 0 {
            return Ok(None);
        }
        self.read_exact(&mut long[1..])?;
        let long = u32::from_be_bytes(long) as usize;
        ensure!(long < 200, "damaged");
        let mut name = vec![0; long];
        self.read_exact(&mut name)?;
        let mut size = [0; 8];
        self.read_exact(&mut size)?;
        Ok(Some((String::from_utf8(name)?, u64::from_be_bytes(size))))
    }
    fn small(&mut self, long: u64) -> Result<Vec<u8>> {
        ensure!(long < 4_000_000, "damaged");
        let mut b = vec![0; long as usize];
        self.read_exact(&mut b)?;
        Ok(b)
    }
}

/// The name of a photo, and of nothing else.
fn is_photo(n: &str) -> bool {
    n.len() < 120 && !n.starts_with('.') && n.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)) && (n.ends_with(".jpg") || n.ends_with(".none"))
}

// On the PC

#[derive(Default)]
struct Coming {
    secret: Option<[u8; 32]>,
    salt: String,
    next: u32,
    of: u32,
    /// "" while it comes, then ask, taking, taken, no or bad.
    how: &'static str,
    why: String,
    about: About,
}
static COMING: Mutex<Option<Coming>> = Mutex::new(None);
fn coming() -> std::sync::MutexGuard<'static, Option<Coming>> {
    COMING.lock().unwrap_or_else(|e| e.into_inner())
}
fn kept(s: &App) -> PathBuf {
    s.dir.join("coming.part")
}

/// What stands after the # in the code on the PC's screen. There is a new one each time it is shown.
pub fn secret() -> Result<String> {
    let mut b = [0; 32];
    getrandom::fill(&mut b).ok().context("Your system gives no random numbers.")?;
    let mut c = coming();
    // One that is on its way isn't disturbed.
    if c.as_ref().is_none_or(|c| !matches!(c.how, "ask" | "taking") && (c.next == 0 || !c.how.is_empty())) {
        *c = Some(Coming { secret: Some(b), ..Default::default() });
    }
    Ok(format!("#m={}", B64.encode(c.as_ref().and_then(|c| c.secret).unwrap_or(b))))
}

/// A piece from the phone. What goes back is encrypted as well, and says how it stands.
pub fn takes(app: &AppHandle, salt: &str, n: u32, of: u32, b: Vec<u8>) -> Option<Vec<u8>> {
    let s = app.state::<App>();
    let mut held = coming();
    let c = held.as_mut()?;
    let secret = c.secret?;
    if salt.len() != 32 || !salt.bytes().all(|b| b.is_ascii_hexdigit()) || of == 0 || of > PIECES || n >= of {
        return None;
    }
    // It has to open, or else it isn't from whoever saw the code.
    unseal(&lock(&secret, "there", salt), n, of, b.clone())?;
    if c.salt != salt && !matches!(c.how, "ask" | "taking" | "taken") {
        *c = Coming { secret: Some(secret), salt: salt.into(), of, ..Default::default() };
        let _ = std::fs::remove_file(kept(&s));
    }
    if c.salt == salt && c.how.is_empty() && c.of == of && c.next == n {
        let put = std::fs::OpenOptions::new().create(true).append(true).open(kept(&s)).and_then(|mut f| f.write_all(&(b.len() as u32).to_be_bytes()).and_then(|_| f.write_all(&b)));
        if put.is_err() {
            (c.how, c.why) = ("bad", "The PC has no room for it.".into());
        } else {
            c.next += 1;
        }
        if c.next == of && c.how.is_empty() {
            drop(held);
            here(app);
            held = coming();
        }
    }
    let c = held.as_ref()?;
    Some(says(c, salt))
}
/// How it stands, for the phone that asks again and again.
pub fn stands(salt: &str) -> Option<Vec<u8>> {
    let c = coming();
    let c = c.as_ref().filter(|c| c.salt == salt && !salt.is_empty())?;
    Some(says(c, salt))
}
fn says(c: &Coming, salt: &str) -> Vec<u8> {
    let mut once = [0; 4];
    let _ = getrandom::fill(&mut once);
    let k = lock(&c.secret.unwrap_or_default(), &format!("back {}", hex(&once)), salt);
    [&once[..], &seal(&k, 0, 1, json!({ "how": c.how, "why": c.why, "next": c.next }).to_string().into())].concat()
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

fn pieces(s: &App) -> Result<Pieces> {
    let c = coming();
    let c = c.as_ref().context("It is gone.")?;
    let key = lock(&c.secret.context("It is gone.")?, "there", &c.salt);
    Ok(Pieces { from: std::io::BufReader::new(std::fs::File::open(kept(s))?), key, n: 0, of: c.of, now: Default::default() })
}
fn now_is(app: &AppHandle, how: &'static str, why: String) {
    if let Some(c) = coming().as_mut() {
        (c.how, c.why) = (how, why);
    }
    if matches!(how, "taken" | "no" | "bad") {
        let _ = std::fs::remove_file(kept(&app.state::<App>()));
    }
}

/// All of it is here.
fn here(app: &AppHandle) {
    let s = app.state::<App>();
    let look = || -> Result<About> {
        let mut p = pieces(&s)?;
        let (name, long) = p.next()?.context("damaged")?;
        ensure!(name == "about.json", "damaged");
        Ok(serde_json::from_slice(&p.small(long)?)?)
    };
    let about = match look() {
        Ok(a) => a,
        Err(_) => return now_is(app, "bad", "It was damaged on the way. Try again.".into()),
    };
    if about.schema > db::SCHEMA {
        return now_is(app, "bad", "OpenShip on the PC is older than the one on this phone. Update the PC first.".into());
    }
    let mine = s.with(|d| Ok((d.items()?.iter().filter(|i| !i.sample).count(), d.conn.query_row("SELECT count(*) FROM orders WHERE store<>'sample'", [], |r| r.get::<_, usize>(0))?))).unwrap_or((1, 1));
    if let Some(c) = coming().as_mut() {
        c.about = about.clone();
        c.how = if mine == (0, 0) { "taking" } else { "ask" };
    }
    if mine == (0, 0) {
        // The phone has its answer before the work begins.
        let app = app.clone();
        std::thread::spawn(move || _ = take(&app));
    } else {
        let _ = app.emit("coming", json!({ "about": about, "parts": mine.0, "orders": mine.1 }));
    }
}

fn take(app: &AppHandle) -> Result<()> {
    let done = bring_in(app);
    match &done {
        Ok(()) => {
            now_is(app, "taken", String::new());
            let _ = app.emit("came", ());
        }
        Err(e) => {
            now_is(app, "bad", format!("{e}"));
            let _ = app.emit("came", json!(format!("{e}")));
        }
    }
    done
}

fn bring_in(app: &AppHandle) -> Result<()> {
    let s = app.state::<App>();
    let at = Local::now().format("%Y-%m-%d %H%M%S").to_string();
    let to = s.dir.join("coming");
    let _ = std::fs::remove_dir_all(&to);
    std::fs::create_dir_all(to.join("photos"))?;
    let mut p = pieces(&s)?;
    let mut keyring = Map::new();
    while let Some((name, long)) = p.next().context("It was damaged on the way. Try again.")? {
        match name.as_str() {
            "about.json" => _ = p.small(long)?,
            "keys.json" => keyring = serde_json::from_slice(&p.small(long)?)?,
            n => {
                let f = match n.strip_prefix("photos/") {
                    Some(n) if is_photo(n) => to.join("photos").join(n),
                    None if n == "shop.db" => to.join("shop.db"),
                    _ => bail!("It was damaged on the way. Try again."),
                };
                let k = std::io::copy(&mut (&mut p).take(long), &mut std::fs::File::create(f)?)?;
                ensure!(k == long, "It was damaged on the way. Try again.");
            }
        }
    }
    let name = format!("{at} from the phone");
    std::fs::rename(to.join("shop.db"), s.dir.join("backups").join(format!("{name}.db"))).context("It was damaged on the way. Try again.")?;
    s.with(|d| {
        let mine = d.settings()?;
        d.restore(&name)?;
        let theirs = d.settings()?;
        for k in HERE.iter().filter(|k| mine.contains_key(**k) || theirs.contains_key(**k)) {
            d.set(k, mine.get(*k).map_or("", String::as_str))?;
        }
        d.conn.execute(&format!("DELETE FROM settings WHERE v='' AND k IN ({})", vec!["?"; HERE.len()].join(",")), rusqlite::params_from_iter(HERE))?;
        d.conn.execute("DELETE FROM settings WHERE k='movedTo'", [])?;
        d.set("setup", "done")
    })?;
    // Photos go by the number of their part, so those from before belong to the backup, and stay beside it.
    let photos = s.dir.join("photos");
    if std::fs::read_dir(&photos).is_ok_and(|mut d| d.next().is_some()) {
        std::fs::rename(&photos, s.dir.join(format!("photos {at}")))?;
    }
    let _ = std::fs::remove_dir(&photos);
    std::fs::rename(to.join("photos"), &photos)?;
    let _ = std::fs::remove_dir_all(&to);
    let mut lost = vec![];
    for (k, v) in keyring.iter().filter(|(k, _)| k.as_str() != "phone" && k.len() < 40 && k.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))) {
        let Some(v) = v.as_str().and_then(|v| serde_json::from_str::<Value>(v).ok()) else { continue };
        let done = if k == "ebay" { crate::ebay::keep(v) } else { keys::put(k, &v) };
        if done.is_err() {
            lost.push(k.clone());
        }
    }
    s.ebay.forget();
    for (store, _) in crate::stores::ALL {
        s.passes.forget(store);
    }
    crate::station::learn(&s);
    ensure!(lost.is_empty(), "Everything is here, but this PC couldn't keep the keys of {}. Connect them again under Stores.", lost.join(", "));
    Ok(())
}

/// The answer to "take over the shop from the phone?"
#[tauri::command(async)]
pub fn move_take(app: AppHandle, yes: bool) -> Out<()> {
    {
        let mut c = coming();
        let Some(c) = c.as_mut().filter(|c| c.how == "ask") else { return Err("The phone isn't waiting any more. Scan the code again.".into()) };
        c.how = if yes { "taking" } else { "no" };
    }
    if yes {
        return say(take(&app));
    }
    now_is(&app, "no", String::new());
    Ok(())
}

// On the phone

/// Brings this phone's shop to the PC whose code was scanned. It answers once the PC has it.
#[cfg(feature = "alone")]
#[tauri::command(async)]
pub fn move_out(app: AppHandle, to: String) -> Out<String> {
    let rested = crate::resting();
    crate::rest(true);
    let done = go(&app, &to);
    match &done {
        Ok(_) => say(app.state::<App>().with(|d| d.set("movedTo", &Local::now().format("%Y-%m-%d").to_string())))?,
        Err(_) => crate::rest(rested),
    }
    say(done)
}
#[cfg(not(feature = "alone"))]
#[tauri::command(async)]
pub fn move_out(_app: AppHandle, _to: String) -> Out<String> {
    Err("Only a phone can do that.".into())
}
/// The shop was moved away, and is wanted here again after all.
#[tauri::command(async)]
pub fn move_back(s: tauri::State<App>) -> Out<()> {
    say(s.with(|d| Ok(d.conn.execute("DELETE FROM settings WHERE k='movedTo'", []).map(|_| ())?)))?;
    crate::rest(false);
    Ok(())
}

/// The address without its end, and the secret. Only a computer on the same network counts.
#[cfg_attr(not(feature = "alone"), allow(dead_code))]
fn read(code: &str) -> Result<(String, [u8; 32])> {
    const WRONG: &str = "That is another code. On the PC, open OpenShip, press Pack, then Link a phone.";
    let (url, secret) = code.trim().split_once("#m=").context(WRONG)?;
    let rest = url.strip_prefix("http://").context(WRONG)?;
    let (host, way) = rest.split_once('/').context(WRONG)?;
    let ip: std::net::SocketAddrV4 = host.parse().ok().context(WRONG)?;
    let near = ip.ip().is_private() || ip.ip().is_link_local();
    let key = way.trim_end_matches("app/").trim_end_matches('/');
    // The computers that run the tests have addresses of all kinds.
    let near = near || cfg!(debug_assertions) && std::env::var_os("OPENSHIP_WEB").is_some();
    ensure!(near && key.len() == 32 && key.bytes().all(|b| b.is_ascii_hexdigit()), WRONG);
    let secret = B64.decode(secret).ok().and_then(|b| b.try_into().ok()).context(WRONG)?;
    Ok((format!("http://{host}/{key}/app/"), secret))
}

#[cfg(feature = "alone")]
fn go(app: &AppHandle, to: &str) -> Result<String> {
    use std::time::Duration;
    let s = app.state::<App>();
    let (url, secret) = read(to)?;
    ensure!(!s.with(|d| Ok(d.mockup()))?, "This is the made-up shop. Turn Mockup mode off first, under Settings, Advanced.");
    let copy = s.dir.join("moving.db");
    let _ = std::fs::remove_file(&copy);
    let about = s.with(|d| {
        d.conn.execute("VACUUM INTO ?", [copy.to_string_lossy()])?;
        Ok(About {
            schema: db::SCHEMA,
            version: app.package_info().version.to_string(),
            name: crate::station::from_of(d).name,
            orders: d.conn.query_row("SELECT count(*) FROM orders", [], |r| r.get(0))?,
            parts: d.items()?.iter().filter(|i| i.deleted.is_none()).count(),
        })
    })?;
    let keyring = keyring::all().ok().context("The keys of your stores couldn't be read.")?;
    let mut all = vec![("about.json".into(), Load::Bytes(serde_json::to_vec(&about)?)), ("keys.json".into(), Load::Bytes(serde_json::to_vec(&keyring)?)), ("shop.db".into(), Load::File(copy.clone(), std::fs::metadata(&copy)?.len()))];
    for f in std::fs::read_dir(s.dir.join("photos")).into_iter().flatten().flatten() {
        let n = f.file_name().to_string_lossy().into_owned();
        if let (true, Ok(m)) = (is_photo(&n), f.metadata()) {
            all.push((format!("photos/{n}"), Load::File(f.path(), m.len())));
        }
    }
    let (all, mut salt) = (Bundle(all), [0; 16]);
    getrandom::fill(&mut salt).ok().context("Your phone gives no random numbers.")?;
    let (salt, of) = (hex(&salt), all.pieces());
    ensure!(of <= PIECES, "That is more than can go at once.");
    let web = ureq::Agent::config_builder().proxy(None).http_status_as_error(false).timeout_global(Some(Duration::from_secs(60))).build().new_agent();
    let answer = |r: std::result::Result<ureq::http::Response<ureq::Body>, ureq::Error>| -> Result<Value> {
        let mut r = r.ok().context("The PC can't be reached. Check that both are on the same Wi-Fi.")?;
        ensure!(r.status() == 200, "The PC doesn't know this code any more. On the PC, press Link a phone again and scan the new one.");
        let mut b = r.body_mut().read_to_vec().ok().context("The PC stopped in the middle. Try again.")?;
        ensure!(b.len() > 4, "The PC gave a strange answer. Try again.");
        let rest = b.split_off(4);
        let b = unseal(&lock(&secret, &format!("back {}", hex(&b)), &salt), 0, 1, rest).context("The PC gave a strange answer. Try again.")?;
        Ok(serde_json::from_slice(&b)?)
    };
    let key = lock(&secret, "there", &salt);
    let mut last = Value::Null;
    let sent = all.each(|n, b| {
        let b = seal(&key, n, of, b);
        // A Wi-Fi that stumbles gets another chance.
        for again in 0..4 {
            match answer(web.post(format!("{url}bring?s={salt}&n={n}&of={of}")).header("Content-Type", "application/octet-stream").send(&b[..])) {
                Ok(v) => {
                    last = v;
                    break;
                }
                Err(e) if again == 3 => return Err(e),
                Err(_) => std::thread::sleep(Duration::from_secs(1 << again)),
            }
        }
        if last["how"] == "bad" {
            bail!("{}", last["why"].as_str().unwrap_or("The PC couldn't take it."));
        }
        let _ = app.emit("moving", json!({ "at": n + 1, "of": of }));
        Ok(())
    });
    let _ = std::fs::remove_file(&copy);
    sent?;
    // Now it is up to whoever sits at the PC.
    let mut told = false;
    for _ in 0..600 {
        match last["how"].as_str().unwrap_or("") {
            "taken" => return Ok(url),
            "no" => bail!("The PC said no. Your shop stays on this phone."),
            "bad" => bail!("{}", last["why"].as_str().unwrap_or("The PC couldn't take it.")),
            "ask" if !told => {
                told = true;
                let _ = app.emit("moving", json!({ "ask": true }));
            }
            _ => {}
        }
        std::thread::sleep(Duration::from_secs(1));
        if let Ok(v) = answer(web.get(format!("{url}bring?s={salt}")).call()) {
            last = v;
        }
    }
    bail!("Nobody answered on the PC. Your shop stays on this phone.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bundle_comes_out_as_it_went_in() {
        let t = tempfile::tempdir().unwrap();
        let big: Vec<u8> = (0..PIECE * 2 + 77).map(|n| (n * 7 % 251) as u8).collect();
        std::fs::write(t.path().join("big"), &big).unwrap();
        let b = Bundle(vec![("about.json".into(), Load::Bytes(b"{}".to_vec())), ("empty".into(), Load::Bytes(vec![])), ("photos/1.jpg".into(), Load::File(t.path().join("big"), big.len() as u64))]);
        let (secret, of) = ([5; 32], b.pieces());
        assert_eq!(of, 3);
        let mut kept = vec![];
        let mut count = 0;
        b.each(|n, p| {
            assert_eq!(n, count);
            count += 1;
            let p = seal(&lock(&secret, "there", "salt"), n, of, p);
            assert!(p.len() <= MOST);
            kept.extend((p.len() as u32).to_be_bytes());
            kept.extend(p);
            Ok(())
        })
        .unwrap();
        assert_eq!(count, of);
        std::fs::write(t.path().join("kept"), &kept).unwrap();
        let open = |secret| Pieces { from: std::io::BufReader::new(std::fs::File::open(t.path().join("kept")).unwrap()), key: lock(&secret, "there", "salt"), n: 0, of, now: Default::default() };
        let mut p = open(secret);
        assert_eq!(p.next().unwrap(), Some(("about.json".into(), 2)));
        assert_eq!(p.small(2).unwrap(), b"{}");
        assert_eq!(p.next().unwrap(), Some(("empty".into(), 0)));
        assert_eq!(p.next().unwrap(), Some(("photos/1.jpg".into(), big.len() as u64)));
        let mut out = vec![];
        (&mut p).take(big.len() as u64).read_to_end(&mut out).unwrap();
        assert!(out == big && p.next().unwrap().is_none());
        assert!(open([6; 32]).next().is_err());
    }

    #[test]
    fn only_a_code_from_the_same_network_counts() {
        let (key, s) = ("ab".repeat(16), B64.encode([9; 32]));
        assert_eq!(read(&format!("http://192.168.1.5:8717/{key}/app/#m={s}")).unwrap(), (format!("http://192.168.1.5:8717/{key}/app/"), [9; 32]));
        for bad in [format!("http://8.8.8.8:8717/{key}/app/#m={s}"), format!("http://192.168.1.5:8717/{key}/app/"), format!("http://192.168.1.5:8717/{key}/app/#m=abc"), format!("http://192.168.1.5:8717/ab/app/#m={s}"), "https://example.com/#m=1".into()] {
            assert!(read(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn only_photos_are_photos() {
        assert!(is_photo("12.jpg") && is_photo("line-ab_c.none"));
        for n in ["../12.jpg", "a/b.jpg", ".jpg", "12.exe", "12.jpg/", "c:12.jpg"] {
            assert!(!is_photo(n), "{n}");
        }
    }
}
