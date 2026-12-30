//! The little server for phones, tablets and other computers on the same network. The address holds a long random
//! key, and it is worthless once the link is turned off. /<key>/ is the simple packing page, and /<key>/app/ is the
//! whole app: the same screens as in the window, with ui/remote.js in the place of Tauri.
//! What those screens may ask for is in remote.rs. This file only knows who is asking.

use crate::doors::{self, Doors};
use anyhow::{Context, Result};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::net::{IpAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};
use tiny_http::{Header, Method, Request, Response, Server};

const PAGE: &str = include_str!("../../ui/phone.html");
const KNOCK: &str = include_str!("../../ui/knock.html");
const FONT: &[u8] = include_bytes!("../../ui/fonts/schibsted-grotesk.woff2");
const HTML: &str = "text/html; charset=utf-8";
const JSON: &str = "application/json";

macro_rules! ui {
    ($($name:literal $kind:literal),* $(,)?) => { &[$(($name, $kind, include_bytes!(concat!("../../ui/", $name)))),*] };
}
/// The files of the app. A new file in ui/index.html needs a line here, and a test says so.
const UI: &[(&str, &str, &[u8])] = ui![
    "app.css" "text/css; charset=utf-8", "products.css" "text/css; charset=utf-8", "orders.css" "text/css; charset=utf-8", "board.css" "text/css; charset=utf-8", "parcels.css" "text/css; charset=utf-8", "reports.css" "text/css; charset=utf-8", "small.css" "text/css; charset=utf-8", "eye.css" "text/css; charset=utf-8",
    "remote.js" "text/javascript; charset=utf-8", "colors.js" "text/javascript; charset=utf-8", "logo.js" "text/javascript; charset=utf-8",
    "products.js" "text/javascript; charset=utf-8", "parts.js" "text/javascript; charset=utf-8", "parts-art.js" "text/javascript; charset=utf-8",
    "orders.js" "text/javascript; charset=utf-8", "shows.js" "text/javascript; charset=utf-8", "returns.js" "text/javascript; charset=utf-8", "rooms.js" "text/javascript; charset=utf-8", "programs.js" "text/javascript; charset=utf-8", "said.js" "text/javascript; charset=utf-8", "blocked.js" "text/javascript; charset=utf-8", "hand.js" "text/javascript; charset=utf-8", "slips.js" "text/javascript; charset=utf-8", "videos.js" "text/javascript; charset=utf-8", "presets.js" "text/javascript; charset=utf-8", "buyers.js" "text/javascript; charset=utf-8", "keys.js" "text/javascript; charset=utf-8", "boxes.js" "text/javascript; charset=utf-8", "resends.js" "text/javascript; charset=utf-8", "labels.js" "text/javascript; charset=utf-8", "customs.js" "text/javascript; charset=utf-8", "rules.js" "text/javascript; charset=utf-8", "shelf.js" "text/javascript; charset=utf-8", "bars.js" "text/javascript; charset=utf-8", "mail.js" "text/javascript; charset=utf-8", "front.js" "text/javascript; charset=utf-8", "inbox.js" "text/javascript; charset=utf-8", "news.js" "text/javascript; charset=utf-8", "stock.js" "text/javascript; charset=utf-8", "link.js" "text/javascript; charset=utf-8", "screens.js" "text/javascript; charset=utf-8", "guide.js" "text/javascript; charset=utf-8", "home.js" "text/javascript; charset=utf-8", "reports.js" "text/javascript; charset=utf-8", "practice.js" "text/javascript; charset=utf-8", "board.js" "text/javascript; charset=utf-8", "pack.js" "text/javascript; charset=utf-8",
    "talk.js" "text/javascript; charset=utf-8", "stores.js" "text/javascript; charset=utf-8", "settings.js" "text/javascript; charset=utf-8", "voices.js" "text/javascript; charset=utf-8", "parcels.js" "text/javascript; charset=utf-8", "morph.js" "text/javascript; charset=utf-8", "devices.js" "text/javascript; charset=utf-8", "small.js" "text/javascript; charset=utf-8", "eye.js" "text/javascript; charset=utf-8",
    "cartons.js" "text/javascript; charset=utf-8", "looks.js" "text/javascript; charset=utf-8", "sizes.js" "text/javascript; charset=utf-8", "motion.js" "text/javascript; charset=utf-8", "looks.css" "text/css; charset=utf-8", "sizes.css" "text/css; charset=utf-8",
    "sound.js" "text/javascript; charset=utf-8", "crew.js" "text/javascript; charset=utf-8", "scale.js" "text/javascript; charset=utf-8", "books.js" "text/javascript; charset=utf-8", "origins.js" "text/javascript; charset=utf-8", "lexicon.js" "text/javascript; charset=utf-8", "serials.js" "text/javascript; charset=utf-8", "pickup.js" "text/javascript; charset=utf-8", "setup.js" "text/javascript; charset=utf-8", "alone.js" "text/javascript; charset=utf-8", "moving.js" "text/javascript; charset=utf-8", "switch.js" "text/javascript; charset=utf-8", "setup.css" "text/css; charset=utf-8", "switch.css" "text/css; charset=utf-8",
    "drag.js" "text/javascript; charset=utf-8", "columns.js" "text/javascript; charset=utf-8", "shipments.js" "text/javascript; charset=utf-8", "homes.js" "text/javascript; charset=utf-8", "homes.css" "text/css; charset=utf-8", "partno.js" "text/javascript; charset=utf-8", "areas.js" "text/javascript; charset=utf-8", "widgets.js" "text/javascript; charset=utf-8", "widgets.css" "text/css; charset=utf-8",
    "boot.js" "text/javascript; charset=utf-8", "manifest.webmanifest" "application/manifest+json", "fonts/schibsted-grotesk.woff2" "font/woff2",
    "icons/180.png" "image/png", "icons/192.png" "image/png", "icons/512.png" "image/png", "icons/mask.png" "image/png",
];
const INDEX: &str = include_str!("../../ui/index.html");

const PAGE_RULES: &str = "default-src 'none'; connect-src 'self'; font-src 'self'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";
const APP_RULES: &str = "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self'; connect-src 'self'; manifest-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

/// A command with everything it needs, such as an item with a few thousand model numbers.
const MOST: usize = 512 * 1024;
/// About eight seconds of sound, from a phone that couldn't send for a while.
const SOUND: usize = 256 * 1024;
/// A picture or a spreadsheet, picked on a phone that runs the shop itself.
const FILE: usize = 40 * 1024 * 1024;
/// How many answers are worked on side by side. Each open screen waits for news in one of them.
const CROWD: usize = 48;

/// What the server passes on to the app.
pub trait Desk: Send + Sync + 'static {
    /// What the simple page shows.
    fn see(&self) -> Value;
    /// A button on the simple page.
    fn act(&self, what: &str);
    /// A command from the full app. The answer, or the reason why not.
    fn call(&self, name: &str, args: Value) -> std::result::Result<Value, String>;
    /// Sound from the phone's microphone. The answer is sound for the phone, or None when it has to stop.
    fn voice(&self, who: &str, heard: &[u8]) -> Option<Vec<u8>>;
    /// Another device has found its way here for the first time.
    fn met(&self) {}
    /// Whether devices without the key may ask to be let in.
    fn finds(&self) -> bool {
        false
    }
    /// Somebody asks to be let in, or doesn't any more.
    fn knocks(&self, _asks: Value) {}
    /// A number that is different after every change to the list.
    fn mark(&self) -> u64;
    /// The page and the program are on the same phone (alone.rs), so everything is let out.
    fn alone(&self) -> bool {
        false
    }
    /// A piece of a shop that moves here from a phone, or the question how that stands. moving.rs knows.
    fn bring(&self, _salt: &str, _piece: Option<(u32, u32, Vec<u8>)>) -> Option<Vec<u8>> {
        None
    }
    /// A program on this network that asks with a key of its own (programs.rs).
    fn program(&self, _key: &str, _how: &str, _path: &str, _asked: &str, _body: &[u8]) -> Option<(u16, Value)> {
        None
    }
    /// A file that was picked on the page.
    fn upload(&self, _name: &str, _b: Vec<u8>) -> bool {
        false
    }
    /// A file that the app has made for its owner.
    fn take(&self, _name: &str) -> Option<Vec<u8>> {
        None
    }
}

/// What has happened lately, for screens that ask again and again. The numbers go on from the clock, so a screen
/// that was open before a restart notices that it has missed something.
pub struct News {
    list: Mutex<Recent>,
    bell: Condvar,
}
struct Recent {
    at: u64,
    first: u64,
    mark: u64,
    all: VecDeque<(u64, String, Value)>,
}

impl News {
    fn new(mark: u64) -> Self {
        let at = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_millis() as u64 * 1000;
        News { list: Recent { at, first: at, mark, all: VecDeque::new() }.into(), bell: Condvar::new() }
    }
    fn list(&self) -> MutexGuard<'_, Recent> {
        self.list.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn tell(&self, name: &str, what: Value) {
        self.list().add(name, what);
        self.bell.notify_all();
    }
    /// Everything after that number, as soon as there is something.
    fn after(&self, at: u64, off: &AtomicBool, mark: impl Fn() -> u64, most: Duration) -> Value {
        let end = Instant::now() + most;
        loop {
            // Changes from the app's own window show up here, whichever command made them.
            let now = mark();
            let mut l = self.list();
            if l.mark != now {
                l.mark = now;
                l.add("changed", Value::Null);
                self.bell.notify_all();
            }
            if at < l.first || at > l.at {
                return json!({ "at": l.at, "lost": true, "news": [] });
            }
            if l.at > at || off.load(SeqCst) || Instant::now() >= end {
                let mut out: Vec<(&String, &Value)> = vec![];
                for (_, n, v) in l.all.iter().rev().filter(|x| x.0 > at) {
                    // Of most things only the newest counts.
                    // What is only a part of the packing list needs the ones before it.
                    if n == "pack" && v.get("some").is_some() || !out.iter().any(|(o, w)| *o == n && (n != "photo" && n != "saved" || *w == v)) {
                        out.push((n, v));
                    }
                }
                out.reverse();
                return json!({ "at": l.at, "news": out });
            }
            drop(self.bell.wait_timeout(l, Duration::from_millis(700)));
        }
    }
}
impl Recent {
    fn add(&mut self, name: &str, what: Value) {
        self.at += 1;
        self.all.push_back((self.at, name.into(), what));
        if self.all.len() > 60 {
            self.first = self.all.pop_front().map_or(self.first, |x| x.0);
        }
    }
}

pub struct Link {
    pub url: String,
    pub ip: IpAddr,
    pub news: Arc<News>,
    pub doors: Arc<Doors>,
    off: Arc<AtomicBool>,
}

impl Link {
    /// The address without the key, short enough to type.
    pub fn short(&self) -> String {
        self.url.trim_start_matches("http://").split('/').next().unwrap_or_default().into()
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.off.store(true, SeqCst);
        self.news.bell.notify_all();
    }
}

/// This computer's address on its own network. Nothing is sent to find out.
pub fn here() -> Option<IpAddr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    Some(s.local_addr().ok()?.ip()).filter(|a| !a.is_loopback() && !a.is_unspecified())
}

pub fn new_key() -> Result<String> {
    let mut k = [0u8; 16];
    getrandom::fill(&mut k).ok().context("The link couldn't be started.")?;
    Ok(k.iter().map(|b| format!("{b:02x}")).collect())
}

/// Takes as long for a wrong key as for a right one.
pub fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && std::hint::black_box(a.bytes().zip(b.bytes()).fold(0u8, |x, (a, b)| x | (a ^ b))) == 0
}

struct Place {
    key: String,
    /// The address that was given out, such as 192.168.1.20:8717. Another name for this computer isn't answered to,
    /// so no website can reach it through a name of its own.
    host: String,
    desk: Arc<dyn Desk>,
    news: Arc<News>,
    off: Arc<AtomicBool>,
    busy: AtomicUsize,
    doors: Arc<Doors>,
}

pub fn start(desk: Arc<dyn Desk>, key: &str) -> Result<Link> {
    let ip = here().context("This computer isn't on a network. Join the same Wi-Fi as your phone first.")?;
    // The usual number may still be held by a link that was just turned off.
    let web = (0..8).find_map(|n| Server::http(("0.0.0.0", 8717)).map_err(|_| (n < 7).then(|| std::thread::sleep(Duration::from_millis(150)))).ok()).or_else(|| Server::http(("0.0.0.0", 0)).ok());
    let web = web.context("The link couldn't be started. Restart the app and try again.")?;
    let l = serve(desk.clone(), key, ip, web)?;
    doors::call_out(ip, l.short(), key.into(), l.off.clone(), move || desk.finds());
    Ok(l)
}

/// The same, but only for this very device.
#[cfg_attr(not(feature = "alone"), allow(dead_code))]
pub fn start_here(desk: Arc<dyn Desk>, key: &str) -> Result<Link> {
    // The same number each time when it is free, because a browser keeps what a page remembers under its address.
    let web = Server::http(("127.0.0.1", 8716)).or_else(|_| Server::http(("127.0.0.1", 0))).ok().context("The shop on this phone couldn't be opened. Restart the app and try again.")?;
    serve(desk, key, IpAddr::from([127, 0, 0, 1]), web)
}

fn serve(desk: Arc<dyn Desk>, key: &str, ip: IpAddr, web: Server) -> Result<Link> {
    let host = format!("{ip}:{}", web.server_addr().to_ip().context("no address")?.port());
    let (off, news, doors) = (Arc::new(AtomicBool::new(false)), Arc::new(News::new(desk.mark())), Arc::new(Doors::default()));
    let link = Link { url: format!("http://{host}/{key}/"), ip, news: news.clone(), doors: doors.clone(), off: off.clone() };
    let place = Arc::new(Place { key: key.into(), host, desk, news, off, busy: AtomicUsize::new(0), doors });
    std::thread::spawn(move || {
        while !place.off.load(SeqCst) {
            if place.doors.tidy() {
                place.desk.knocks(place.doors.asks());
            }
            let Ok(Some(r)) = web.recv_timeout(Duration::from_millis(400)) else { continue };
            // Waiting for news and looking for photos take a while, so nobody stands in line for them.
            if place.busy.fetch_add(1, SeqCst) >= CROWD {
                place.busy.fetch_sub(1, SeqCst);
                let _ = r.respond(Response::empty(503));
                continue;
            }
            let p = place.clone();
            std::thread::spawn(move || {
                struct Done(Arc<Place>);
                impl Drop for Done {
                    fn drop(&mut self) {
                        self.0.busy.fetch_sub(1, SeqCst);
                    }
                }
                let p = Done(p);
                p.0.answer(r);
            });
        }
    });
    Ok(link)
}

fn head(r: &Request, name: &'static str) -> Option<String> {
    r.headers().iter().find(|h| h.field.equiv(name)).map(|h| h.value.as_str().to_string())
}

fn give(r: Request, code: u16, body: Vec<u8>, kind: &str, rules: &str) {
    let mut out = Response::from_data(body).with_status_code(code);
    for (k, v) in [("Content-Type", kind), ("Cache-Control", "no-store"), ("Referrer-Policy", "no-referrer"), ("X-Content-Type-Options", "nosniff"), ("Cross-Origin-Resource-Policy", "same-origin"), ("Content-Security-Policy", rules)] {
        out.add_header(Header::from_bytes(k, v).unwrap());
    }
    let _ = r.respond(out);
}

impl Place {
    /// Did this come by the address that was given out, and not from another website?
    fn straight(&self, r: &Request) -> bool {
        // Another website can make a browser ask, but it can't hide that it did.
        head(r, "Host").as_deref() == Some(&self.host)
            && head(r, "Origin").is_none_or(|o| o == format!("http://{}", self.host))
            && !head(r, "Sec-Fetch-Site").is_some_and(|s| s == "cross-site" && head(r, "Sec-Fetch-Mode").as_deref() != Some("navigate"))
    }

    /// Someone without the key. They can only ask to be let in, and find out whether this is the computer they know.
    fn outside(&self, mut r: Request, url: &str) {
        let no = |r| give(r, 404, vec![], "text/plain", APP_RULES);
        if let Some(path) = url.strip_prefix("/api/").filter(|_| self.straight(&r) && !self.desk.alone()) {
            let (path, asked) = path.split_once('?').unwrap_or((path, ""));
            let key = head(&r, "Authorization").and_then(|k| Some(k.strip_prefix("Bearer ")?.trim().to_string())).unwrap_or_default();
            let how = r.method().to_string();
            let Some(b) = body(&mut r, 200_000) else { return give(r, 413, vec![], JSON, APP_RULES) };
            return match self.desk.program(&key, &how, path, asked, &b) {
                Some((code, v)) => give(r, code, v.to_string().into(), JSON, APP_RULES),
                None => no(r),
            };
        }
        let Some(ip) = r.remote_addr().map(|a| a.ip()).filter(|_| self.straight(&r) && !self.desk.alone() && self.desk.finds()) else { return no(r) };
        match (r.method().clone(), url) {
            (Method::Get, "/") => give(r, 200, KNOCK.into(), HTML, PAGE_RULES),
            (Method::Get, "/font.woff2") => give(r, 200, FONT.into(), "font/woff2", PAGE_RULES),
            (Method::Post, "/knock") if head(&r, "Content-Type").is_some_and(|k| k.starts_with(JSON)) => {
                let said = body(&mut r, 300).and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|v| Some(v["who"].as_str()?.to_string()));
                let who = said.unwrap_or_else(|| doors::called(&head(&r, "User-Agent").unwrap_or_default()));
                let Some((id, digits)) = self.doors.knock(ip, &who) else { return give(r, 429, vec![], JSON, PAGE_RULES) };
                self.desk.knocks(self.doors.asks());
                give(r, 200, json!({ "id": id, "digits": digits }).to_string().into(), JSON, PAGE_RULES)
            }
            (Method::Get, u) if u.starts_with("/knock/") => match self.doors.answer(ip, &u[7..]) {
                None => no(r),
                Some(None) => give(r, 200, b"{}".to_vec(), JSON, PAGE_RULES),
                Some(Some(false)) => give(r, 200, json!({ "no": true }).to_string().into(), JSON, PAGE_RULES),
                Some(Some(true)) => give(r, 200, json!({ "go": format!("/{}/app/", self.key) }).to_string().into(), JSON, PAGE_RULES),
            },
            // The address is part of it, so that another computer can't pass this answer off as its own.
            (Method::Get, u) if u.strip_prefix("/hello/").is_some_and(|n| n.len() == 32 && n.bytes().all(|b| b.is_ascii_hexdigit())) => give(r, 200, json!({ "proof": doors::proof(&self.key, &format!("{} {}", &u[7..], self.host)) }).to_string().into(), JSON, PAGE_RULES),
            _ => no(r),
        }
    }

    /// What comes after the key, for someone who has it and came by the address that was given out.
    fn way<'a>(&self, r: &Request, url: &'a str) -> Option<&'a str> {
        if !self.straight(r) {
            return None;
        }
        let (key, rest) = url.strip_prefix('/')?.split_once('/')?;
        same(key, &self.key).then_some(rest)
    }

    fn answer(&self, mut r: Request) {
        let url = r.url().to_string();
        let Some(way) = self.way(&r, &url) else { return self.outside(r, &url) };
        if r.remote_addr().is_some_and(|a| self.doors.came(a.ip(), &head(&r, "User-Agent").unwrap_or_default())) {
            self.desk.met();
        }
        let (way, asked) = way.split_once('?').unwrap_or((way, ""));
        match (r.method().clone(), way) {
            (Method::Get, "") => give(r, 200, PAGE.into(), HTML, PAGE_RULES),
            (Method::Get, "font.woff2") => give(r, 200, FONT.into(), "font/woff2", PAGE_RULES),
            (Method::Get, "state") => give(r, 200, self.desk.see().to_string().into(), JSON, PAGE_RULES),
            (Method::Post, "do") => {
                let Some(b) = body(&mut r, 200) else { return give(r, 413, vec![], JSON, PAGE_RULES) };
                self.desk.act(&String::from_utf8_lossy(&b));
                give(r, 200, b"{}".to_vec(), JSON, PAGE_RULES)
            }
            (Method::Get, "app") => {
                let to = Header::from_bytes("Location", format!("/{}/app/", self.key)).unwrap();
                let _ = r.respond(Response::empty(302).with_header(to).with_header(Header::from_bytes("Cache-Control", "no-store").unwrap()));
            }
            (Method::Get, "app/") if self.desk.alone() => give(r, 200, INDEX.replacen("<html", "<html data-alone", 1).into(), HTML, APP_RULES),
            (Method::Get, "app/") => give(r, 200, INDEX.into(), HTML, APP_RULES),
            (Method::Get, w) if w.starts_with("app/file/") => match self.desk.take(&crate::ebay::decode(&w[9..])) {
                Some(b) => give(r, 200, b, "application/octet-stream", APP_RULES),
                None => give(r, 404, vec![], "text/plain", APP_RULES),
            },
            (Method::Post, "app/file") if self.desk.alone() => {
                let name = asked.strip_prefix("name=").map(crate::ebay::decode).unwrap_or_default();
                let Some(b) = body(&mut r, FILE) else { return give(r, 413, json!("That file is too large.").to_string().into(), JSON, APP_RULES) };
                let ok = self.desk.upload(&name, b);
                give(r, if ok { 200 } else { 400 }, b"{}".to_vec(), JSON, APP_RULES)
            }
            (m @ (Method::Get | Method::Post), "app/bring") => {
                let of = |k: &str| asked.split('&').find_map(|p| p.strip_prefix(k)?.strip_prefix('=')).unwrap_or("").to_string();
                let piece = if m == Method::Post {
                    let (Ok(n), Ok(all)) = (of("n").parse(), of("of").parse()) else { return give(r, 400, vec![], "text/plain", APP_RULES) };
                    let Some(b) = body(&mut r, crate::moving::MOST) else { return give(r, 413, vec![], "text/plain", APP_RULES) };
                    Some((n, all, b))
                } else {
                    None
                };
                match self.desk.bring(&of("s"), piece) {
                    Some(b) => give(r, 200, b, "application/octet-stream", APP_RULES),
                    None => give(r, 404, vec![], "text/plain", APP_RULES),
                }
            }
            (Method::Get, "app/news") => {
                let at = asked.strip_prefix("after=").and_then(|n| n.parse().ok()).unwrap_or(0);
                let v = self.news.after(at, &self.off, || self.desk.mark(), Duration::from_secs(25));
                give(r, 200, v.to_string().into(), JSON, APP_RULES)
            }
            (Method::Get, w) => match w.strip_prefix("app/").and_then(|n| UI.iter().find(|f| f.0 == n)) {
                Some((_, kind, b)) => give(r, 200, b.to_vec(), kind, APP_RULES),
                None => give(r, 404, vec![], "text/plain", APP_RULES),
            },
            (Method::Post, "app/voice") => {
                let who = head(&r, "X-Phone").unwrap_or_default();
                let Some(b) = body(&mut r, SOUND) else { return give(r, 413, vec![], "text/plain", APP_RULES) };
                match self.desk.voice(&who, &b) {
                    Some(s) => give(r, 200, s, "application/octet-stream", APP_RULES),
                    None => give(r, 410, vec![], "text/plain", APP_RULES),
                }
            }
            (Method::Post, w) => {
                let Some(name) = w.strip_prefix("app/call/").map(String::from) else { return give(r, 404, vec![], "text/plain", APP_RULES) };
                // A form on another site can't send this kind.
                if !head(&r, "Content-Type").is_some_and(|k| k.starts_with(JSON)) {
                    return give(r, 415, vec![], JSON, APP_RULES);
                }
                let Some(b) = body(&mut r, MOST) else { return give(r, 413, json!("That is too much at once.").to_string().into(), JSON, APP_RULES) };
                let Ok(args) = serde_json::from_slice(&b) else { return give(r, 400, json!("The PC didn't understand that.").to_string().into(), JSON, APP_RULES) };
                match self.desk.call(&name, args) {
                    Ok(v) => give(r, 200, v.to_string().into(), JSON, APP_RULES),
                    Err(e) => give(r, if e == crate::remote::NO { 403 } else { 400 }, json!(e).to_string().into(), JSON, APP_RULES),
                }
            }
            _ => give(r, 405, vec![], "text/plain", APP_RULES),
        }
    }
}

/// What was sent along, or nothing when it is more than it should be.
fn body(r: &mut Request, most: usize) -> Option<Vec<u8>> {
    if r.body_length().is_some_and(|n| n > most) {
        return None;
    }
    let mut b = vec![];
    std::io::Read::read_to_end(&mut std::io::Read::take(r.as_reader(), most as u64 + 1), &mut b).ok()?;
    (b.len() <= most).then_some(b)
}

/// Opens the Windows firewall for this program, and only for devices on the same network. An older rule that shuts it
/// out goes, because Windows makes one when somebody presses Cancel in its own question.
#[cfg(windows)]
pub fn allow() -> Result<()> {
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    let me = std::env::current_exe()?.to_string_lossy().into_owned();
    anyhow::ensure!(!me.contains(['"', '%']), "The folder of this program has a name that the firewall can't take.");
    let words = HSTRING::from(format!("/d /c \"netsh advfirewall firewall delete rule name=all program=\"{me}\" >nul & netsh advfirewall firewall add rule name=\"OpenShip\" dir=in action=allow protocol=TCP program=\"{me}\" remoteip=localsubnet profile=any\""));
    let mut i = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS, lpVerb: w!("runas"), lpFile: w!("cmd.exe"), lpParameters: PCWSTR(words.as_ptr()), nShow: 0, ..Default::default() };
    // SAFETY: the words live until the call is over, and the handle that comes back is closed once.
    unsafe {
        ShellExecuteExW(&mut i).ok().context("Windows needs your yes for this. Try again, and press Yes.")?;
        let mut code = 1;
        WaitForSingleObject(i.hProcess, 20000);
        let r = GetExitCodeProcess(i.hProcess, &mut code);
        let _ = CloseHandle(i.hProcess);
        r?;
        anyhow::ensure!(code == 0, "Windows didn't change its firewall.");
    }
    Ok(())
}
#[cfg(not(windows))]
pub fn allow() -> Result<()> {
    anyhow::bail!("This is only needed on Windows.")
}

/// The address as a code to point a phone's camera at.
pub fn code(url: &str) -> String {
    use qrcode::{Color, EcLevel, QrCode};
    let Ok(c) = QrCode::with_error_correction_level(url, EcLevel::M) else { return String::new() };
    let n = c.width();
    let d: String = c.to_colors().iter().enumerate().filter(|(_, c)| **c == Color::Dark).map(|(i, _)| format!("M{} {}h1v1h-1z", i % n + 3, i / n + 3)).collect();
    format!("<svg viewBox=\"0 0 {0} {0}\" role=\"img\" aria-label=\"Code to scan with your phone\"><path fill=\"#fff\" d=\"M0 0h{0}v{0}H0z\"/><path d=\"{d}\" shape-rendering=\"crispEdges\"/></svg>", n + 6)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU64;

    #[derive(Default)]
    struct Pretend {
        got: Mutex<Vec<String>>,
        mark: AtomicU64,
    }
    impl Desk for Pretend {
        fn see(&self) -> Value {
            json!({"at": 1})
        }
        fn act(&self, what: &str) {
            self.got.lock().unwrap().push(what.into());
        }
        fn call(&self, name: &str, args: Value) -> std::result::Result<Value, String> {
            if name == "buy" { Err(crate::remote::NO.into()) } else { Ok(json!([name, args])) }
        }
        fn voice(&self, who: &str, heard: &[u8]) -> Option<Vec<u8>> {
            (who == "me").then(|| heard.iter().rev().copied().collect())
        }
        fn mark(&self) -> u64 {
            self.mark.load(SeqCst)
        }
    }
    /// The link listens on one number, so these take turns.
    static ONE: Mutex<()> = Mutex::new(());

    #[test]
    fn only_answers_to_its_key() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let desk = Arc::new(Pretend::default());
        let key = new_key().unwrap();
        let l = start(desk.clone(), &key).unwrap();
        let web = crate::web::near(5);
        let root = l.url.strip_suffix(&format!("/{key}/")).unwrap().to_string();
        let app = format!("{}app/", l.url);
        for (u, want) in [
            (format!("{}state", l.url), 200), (l.url.clone(), 200), (app.clone(), 200), (format!("{app}boot.js"), 200), (format!("{app}icons/192.png"), 200),
            (format!("{root}/"), 404), (format!("{root}/state"), 404), (format!("{root}/{key}"), 404), (format!("{root}/{}/state", "0".repeat(32)), 404), (format!("{root}/{}/app/", &key[..31]), 404), (format!("{root}/{key}0/app/"), 404),
            (format!("{app}../state"), 404), (format!("{app}phone.html"), 404), (format!("{app}call/items"), 404),
        ] {
            let a = web.get(&u).call().unwrap();
            assert_eq!(a.status().as_u16(), want, "{u}");
            assert_eq!(a.headers()["cache-control"], "no-store", "{u}");
            assert!(a.headers().get("access-control-allow-origin").is_none());
            assert!(a.headers()["content-security-policy"].to_str().unwrap().starts_with("default-src 'none'"), "{u}");
        }
        assert_eq!(web.post(format!("{}do", l.url)).send("skip").unwrap().status().as_u16(), 200);
        assert_eq!(*desk.got.lock().unwrap(), ["skip"]);
        assert_eq!(web.post(format!("{}do", l.url)).send("x".repeat(300)).unwrap().status().as_u16(), 413);
        assert!(code(&l.url).contains("<path d=\"M3 3"));
        let u = format!("{}state", l.url);
        drop(l);
        std::thread::sleep(Duration::from_millis(900));
        assert!(web.get(&u).call().is_err());
    }

    #[test]
    fn only_answers_by_the_address_it_gave_out() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let l = start(Arc::new(Pretend::default()), &new_key().unwrap()).unwrap();
        let web = crate::web::near(5);
        let state = format!("{}state", l.url);
        let host = l.url.split('/').nth(2).unwrap().to_string();
        for (name, value, want) in [
            ("Host", host.as_str(), 200), ("Host", "shop.example.com", 404), ("Host", "127.0.0.1:8717", 404), ("Host", "localhost:8717", 404), ("Host", &format!("{host}.example.com"), 404),
            ("Origin", &format!("http://{host}"), 200), ("Origin", "http://shop.example.com", 404), ("Origin", "null", 404), ("Sec-Fetch-Site", "cross-site", 404), ("Sec-Fetch-Site", "same-origin", 200),
        ] {
            assert_eq!(web.get(&state).header(name, value).call().unwrap().status().as_u16(), want, "{name}: {value}");
        }
        assert!(same("abc", "abc") && !same("abc", "abd") && !same("abc", "ab") && !same("", "a"));
    }

    #[test]
    fn passes_commands_on_and_tells_what_is_new() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let desk = Arc::new(Pretend::default());
        let l = start(desk.clone(), &new_key().unwrap()).unwrap();
        let web = crate::web::near(8);
        let call = |n: &str, kind: &str, b: String| {
            let mut a = web.post(format!("{}app/call/{n}", l.url)).header("Content-Type", kind).send(b).unwrap();
            (a.status().as_u16(), a.body_mut().read_to_string().unwrap())
        };
        assert_eq!(call("items", JSON, "{\"a\":1}".into()), (200, "[\"items\",{\"a\":1}]".into()));
        assert_eq!(call("buy", JSON, "{}".into()), (403, "\"Do this on the PC.\"".into()));
        assert_eq!(call("items", "text/plain", "{}".into()).0, 415);
        assert_eq!(call("items", JSON, "nonsense".into()).0, 400);
        assert_eq!(call("items", JSON, format!("\"{}\"", "x".repeat(MOST))).0, 413);

        let news = |at: u64| -> Value { serde_json::from_str(&web.get(format!("{}app/news?after={at}", l.url)).call().unwrap().body_mut().read_to_string().unwrap()).unwrap() };
        // Someone who was away too long, or comes from before a restart, is told so.
        let first = news(0);
        assert_eq!(first["lost"], true);
        let at = first["at"].as_u64().unwrap();
        l.news.tell("pack", json!(1));
        l.news.tell("photo", json!(7));
        l.news.tell("pack", json!(2));
        let next = news(at);
        assert_eq!(next["news"], json!([["photo", 7], ["pack", 2]]));
        // It waits until there is something, and sees a change to the list by itself.
        let at = next["at"].as_u64().unwrap();
        desk.mark.store(5, SeqCst);
        assert_eq!(news(at)["news"], json!([["changed", null]]));
        for n in 0..80 {
            l.news.tell("photo", json!(n));
        }
        assert_eq!(news(at)["lost"], true);
    }

    #[test]
    fn every_file_of_the_app_is_in() {
        let named: Vec<&str> = INDEX.split(['"']).filter(|s| [".js", ".css", ".png", ".webmanifest"].iter().any(|e| s.ends_with(e))).collect();
        assert!(named.len() > 15);
        for f in named {
            assert!(UI.iter().any(|u| u.0 == f), "{f} is in ui/index.html and not in UI above");
        }
    }
}
