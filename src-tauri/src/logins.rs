//! Logging in to a store in the person's own browser. The store sends the browser back with its answer, and that answer
//! is caught here: a little door at 127.0.0.1 that is open for one log-in, for five minutes at most, and closes for good
//! once the right answer has come. Nothing about it is written down anywhere.
//!
//! Stores that only send people back to https get `PAGE`, which passes the answer on to the door. Which store can do
//! what, and what the maker of the app would have to register for the rest, stands in docs/logins.md.

use crate::{say, sites, App, Out, St};
use anyhow::{anyhow, bail, Result};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

/// A page of the project's own website, docs/signed-in.html.
pub const PAGE: &str = "https://ferrarogage.github.io/openship/signed-in.html";
const LASTS: Duration = Duration::from_secs(300);
/// More than any store sends.
const ROOM: usize = 32_000;

/// One log-in at a time. Whoever waits stops once this has moved on.
static TURN: AtomicU64 = AtomicU64::new(0);

/// Nobody waits any more: the window was closed, or the answer came another way.
pub fn stop() {
    TURN.fetch_add(1, SeqCst);
}

/// What the app may use of its own at eBay, put in when it is built. All three or nothing: eBay wants a secret for every
/// pass, and a secret has no place in here, so somebody's server has to add it. docs/logins.md says what that one does.
pub struct Own {
    pub id: &'static str,
    pub ru: &'static str,
    pub trade: &'static str,
}
pub fn ebay() -> Option<Own> {
    own(option_env!("OPENSHIP_EBAY_ID"), option_env!("OPENSHIP_EBAY_RU"), option_env!("OPENSHIP_EBAY_TRADE"))
}
fn own(id: Option<&'static str>, ru: Option<&'static str>, trade: Option<&'static str>) -> Option<Own> {
    let has = |v: Option<&'static str>| v.map(str::trim).filter(|v| !v.is_empty());
    Some(Own { id: has(id)?, ru: has(ru)?, trade: has(trade).filter(|t| crate::web::https(t).is_some())?.trim_end_matches('/') })
}

/// Whether there is a log-in for this store that needs no keys.
pub fn can(store: &str) -> bool {
    match store {
        "woo" => true,
        "ebay" => ebay().is_some(),
        _ => false,
    }
}

/// The door, and the word that has to come back with the answer. The number in front of the word is the door's, for `PAGE`.
/// Without a door the number is 0, and the answer has to be pasted.
pub struct Door {
    pub state: String,
    at: Option<TcpListener>,
    turn: u64,
}

enum Came {
    Right(String),
    Late,
    Stopped,
}

impl Door {
    pub fn open() -> Door {
        Self::on(0)
    }

    /// With 0 the system picks a free one.
    fn on(port: u16) -> Door {
        let at = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).and_then(|l| l.set_nonblocking(true).map(|()| l)).ok();
        let port = at.as_ref().and_then(|l| l.local_addr().ok()).map_or(0, |a| a.port());
        let mut b = [0u8; 16];
        // Without chance there is nothing to tell the right answer by, so then there is no door either.
        let fine = getrandom::fill(&mut b).is_ok();
        let word: String = b.iter().map(|b| format!("{b:02x}")).collect();
        Door { state: format!("{}-{word}", if fine { port } else { 0 }), at: at.filter(|_| fine), turn: TURN.fetch_add(1, SeqCst) + 1 }
    }

    fn port(&self) -> u16 {
        self.at.as_ref().and_then(|l| l.local_addr().ok()).map_or(0, |a| a.port())
    }

    /// The address of the door itself, for stores that take one like this.
    pub fn address(&self) -> Result<String> {
        match self.port() {
            0 => bail!("This computer doesn't let OpenShip wait for the answer. Use a key instead."),
            p => Ok(format!("http://127.0.0.1:{p}/signed-in?state={}", self.state)),
        }
    }

    /// Waits for the right answer and gives back the address that it came with. The door is gone after that.
    fn wait(self, lasts: Duration) -> Came {
        let (until, port) = (Instant::now() + lasts, self.port());
        let Some(at) = self.at else { return Came::Stopped };
        while Instant::now() < until {
            if TURN.load(SeqCst) != self.turn {
                return Came::Stopped;
            }
            match at.accept() {
                Ok((c, _)) => {
                    if let Some(a) = hear(c, port, &self.state) {
                        return Came::Right(a);
                    }
                }
                Err(_) => std::thread::sleep(Duration::from_millis(80)),
            }
        }
        Came::Late
    }

    /// Goes on with `then` as soon as the browser is back, and tells the screens how it went.
    pub fn follow(self, app: AppHandle, store: &'static str, then: impl FnOnce(&App, &str) -> Result<()> + Send + 'static) {
        if self.at.is_none() {
            return;
        }
        std::thread::spawn(move || {
            let done = match self.wait(LASTS) {
                Came::Right(a) => then(&app.state::<App>(), &a),
                Came::Late => Err(anyhow!("Nobody logged in within five minutes. Press Back and try again.")),
                Came::Stopped => return,
            };
            let _ = app.emit("login", json!({ "store": store, "bad": done.err().map(|e| e.to_string()).unwrap_or_default() }));
        });
    }
}

/// One visitor. Gives back what was asked for when it is the answer, and turns everybody else away.
fn hear(mut c: TcpStream, port: u16, state: &str) -> Option<String> {
    let until = Instant::now() + Duration::from_secs(2);
    c.set_nonblocking(false).ok()?;
    c.set_write_timeout(Some(Duration::from_secs(2))).ok()?;
    let mut got = vec![];
    while !got.windows(4).any(|w| w == b"\r\n\r\n") {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() || got.len() > ROOM {
            return None;
        }
        c.set_read_timeout(Some(left)).ok()?;
        let mut b = [0u8; 4096];
        match c.read(&mut b) {
            Ok(n) if n > 0 => got.extend(&b[..n]),
            _ => return None,
        }
    }
    let text = String::from_utf8_lossy(&got);
    let right = answers(&text, port, state);
    let (code, title, words) = match right {
        Some(_) => ("200 OK", "You can close this page", "OpenShip has the answer and goes on by itself."),
        None => ("400 Bad Request", "That’s not the answer", "OpenShip is waiting for another log-in. Go back to it and try again."),
    };
    // The address holds the answer, so it goes from the top of the browser.
    let script = "history.replaceState(null,'','/')";
    let sum = base64::Engine::encode(&base64::prelude::BASE64_STANDARD, Sha256::digest(script));
    let page = format!("<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><link rel=\"icon\" href=\"data:,\"><title>{title}</title><style>:root{{color-scheme:light dark}}body{{font:17px/1.5 system-ui,sans-serif;max-width:480px;margin:12vh auto;padding:0 20px}}h1{{font-size:26px;line-height:1.2}}</style><h1>{title}</h1><p>{words}</p><script>{script}</script></html>");
    let _ = write!(c, "HTTP/1.1 {code}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'; img-src data:; style-src 'unsafe-inline'; script-src 'sha256-{sum}'\r\nConnection: close\r\n\r\n{page}", page.len());
    let _ = c.flush();
    right
}

/// What was asked for, if it is the answer that is waited for: at the right address, and with the right word.
fn answers(head: &str, port: u16, state: &str) -> Option<String> {
    let mut lines = head.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let (how, what) = (first.next()?, first.next()?);
    let host = lines.find_map(|l| l.split_once(':').filter(|h| h.0.eq_ignore_ascii_case("host")))?.1.trim();
    let same = |k: &str, v: &str| get(what, k).as_deref() == Some(v);
    (how == "GET" && host == format!("127.0.0.1:{port}") && what.split('?').next() == Some("/signed-in") && same("state", state)).then(|| what.to_string())
}

/// One part of what stands behind the question mark of an address.
pub fn get(address: &str, k: &str) -> Option<String> {
    address.split_once('?')?.1.split(['&', '#']).find_map(|p| p.split_once('=').filter(|p| p.0 == k)).map(|p| crate::ebay::decode(p.1))
}

/// Opens the store's own page to log in on. How it went comes as the news "login".
#[tauri::command(async)]
pub fn login_begin(app: AppHandle, s: St, store: String, typed: HashMap<String, String>) -> Out<()> {
    let door = Door::open();
    match store.as_str() {
        "woo" => {
            let (url, page) = say(sites::woo_page(typed.get("url").map_or("", |u| u), &say(door.address())?))?;
            crate::browse(&page)?;
            door.follow(app, "woo", move |_, a| sites::woo_enter(&url, a));
        }
        "ebay" => {
            let Some(own) = ebay() else { return Err("Use keys of your own for eBay.".into()) };
            crate::browse(&say(s.ebay.begin(own.id, "", own.ru, &door.state))?)?;
            door.follow(app, "ebay", crate::ebay_in);
        }
        _ => return Err("This store needs a key.".into()),
    }
    Ok(())
}

/// The window was closed before the answer came.
#[tauri::command(async)]
pub fn login_stop() {
    stop();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// One log-in at a time counts for the tests too.
    static ONE: Mutex<()> = Mutex::new(());

    /// What a browser does with an address. Nothing back when nobody answers.
    fn visit(port: u16, what: &str, host: &str) -> Option<String> {
        let mut c = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).ok()?;
        c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        write!(c, "GET {what} HTTP/1.1\r\nHost: {host}\r\n\r\n").ok()?;
        let mut all = String::new();
        c.read_to_string(&mut all).ok()?;
        Some(all)
    }

    /// A store's log-in page, as far as it matters here: it looks at what it was asked and sends the browser back.
    fn store(asked: &str, code: &str) -> String {
        let back = get(asked, "success_url").unwrap();
        format!("{back}&code={code}").split_once("127.0.0.1:").unwrap().1.split_once('/').map(|p| format!("/{}", p.1)).unwrap()
    }

    #[test]
    fn only_the_right_answer_and_only_once() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let door = Door::open();
        let (port, state) = (door.port(), door.state.clone());
        assert!(port > 1023 && state.starts_with(&format!("{port}-")) && state.len() == port.to_string().len() + 33);
        let page = format!("https://store.example/login?success_url={}", crate::web::encode(&door.address().unwrap()));
        let here = format!("127.0.0.1:{port}");
        let t = std::thread::spawn(move || door.wait(Duration::from_secs(20)));
        // Somebody who only holds the line, as browsers do, and answers that aren't it
        let idle = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        for (what, host) in [(format!("/signed-in?code=x&state={port}-{}", "0".repeat(32)), here.as_str()), ("/signed-in?code=x".into(), &here), ("/".into(), &here), (format!("/other?code=x&state={state}"), &here), (format!("/signed-in?code=x&state={state}"), "evil.example")] {
            let a = visit(port, &what, host).unwrap();
            assert!(a.starts_with("HTTP/1.1 400") && !a.contains(&state), "{what}");
        }
        drop(idle);
        let right = store(&page, "C0DE%2F1");
        let a = visit(port, &right, &here).unwrap();
        assert!(a.starts_with("HTTP/1.1 200") && a.contains("You can close this page") && a.contains("no-store") && !a.contains("C0DE") && !a.contains(&state));
        let Came::Right(got) = t.join().unwrap() else { panic!("no answer") };
        assert_eq!((got.as_str(), get(&got, "code").unwrap().as_str()), (right.as_str(), "C0DE/1"));
        // The same answer again finds nobody.
        assert!(visit(port, &right, &here).is_none());
    }

    #[test]
    fn it_ends_by_itself_and_when_told() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let door = Door::open();
        let port = door.port();
        assert!(matches!(door.wait(Duration::from_millis(200)), Came::Late));
        assert!(TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_err());

        let first = Door::open();
        let port = first.port();
        let t = std::thread::spawn(move || first.wait(Duration::from_secs(20)));
        // A second one ends the first, and closing the window ends the second.
        let second = Door::open();
        assert!(matches!(t.join().unwrap(), Came::Stopped) && second.port() != port);
        let t = std::thread::spawn(move || second.wait(Duration::from_secs(20)));
        stop();
        assert!(matches!(t.join().unwrap(), Came::Stopped));
    }

    #[test]
    fn a_port_that_is_taken() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let other = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let door = Door::on(other.local_addr().unwrap().port());
        // Pasting still works with it, and the page on the web sees that there is nobody to pass it on to.
        assert!(door.state.starts_with("0-") && door.address().is_err());
        assert!(matches!(door.wait(Duration::from_secs(20)), Came::Stopped));
    }

    /// Against scripts/standins.py: `python3 scripts/standins.py 9977`, and this with OPENSHIP_WEB=http://127.0.0.1:9977 and
    /// OPENSHIP_KEYS=<an empty folder>. Goes the whole way, with this test in place of the browser.
    #[test]
    #[ignore]
    fn logs_in_at_the_stand_ins() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        assert!(std::env::var("OPENSHIP_WEB").is_ok_and(|w| w.starts_with("http://127.0.0.1:")) && std::env::var_os("OPENSHIP_KEYS").is_some());
        let door = Door::open();
        let port = door.port();
        let (url, page) = sites::woo_page("shop.example/wp-admin/", &door.address().unwrap()).unwrap();
        let t = std::thread::spawn(move || door.wait(Duration::from_secs(20)));
        let sent = crate::web::near(10).get(&page).call().unwrap();
        let to = sent.headers()["location"].to_str().unwrap().split_once("/signed-in").map(|p| format!("/signed-in{}", p.1)).unwrap();
        assert!(visit(port, &to, &format!("127.0.0.1:{port}")).unwrap().starts_with("HTTP/1.1 200"));
        let Came::Right(a) = t.join().unwrap() else { panic!("no answer") };
        assert!(sites::woo_enter(&url, &a.replace("AppPass123", "wrong")).unwrap_err().to_string().contains("not to the orders"));
        sites::woo_enter(&url, &a).unwrap();
        let k = crate::web::keys::get("woo").unwrap().unwrap();
        assert_eq!((k["id"].as_str(), k["loose"].as_bool(), k["app"].as_bool()), (Some("woody"), Some(false), Some(true)));

        let door = Door::open();
        let port = door.port();
        let asked = crate::etsy::begin("keystring1", "shared1", &door.state, PAGE).unwrap();
        assert_eq!(get(&asked, "redirect_uri").as_deref(), Some(PAGE));
        let to = format!("/signed-in?code=C0DE&state={}", get(&asked, "state").unwrap());
        let t = std::thread::spawn(move || door.wait(Duration::from_secs(20)));
        visit(port, &to, &format!("127.0.0.1:{port}")).unwrap();
        let Came::Right(a) = t.join().unwrap() else { panic!("no answer") };
        crate::etsy::finish(&a).unwrap();
        assert!(crate::etsy::finish(&a).is_err());
        assert_eq!(crate::web::keys::get("etsy").unwrap().unwrap()["shop"], 88);
    }

    #[test]
    fn no_button_that_cannot_work() {
        assert!(own(None, None, None).is_none() && own(Some("a"), Some("b"), Some("")).is_none() && own(Some(""), Some("b"), Some("https://t.example")).is_none());
        assert!(own(Some("a"), Some("b"), Some("http://t.example")).is_none());
        assert_eq!(own(Some("a"), Some(" b "), Some("https://t.example/")).map(|o| (o.id, o.ru, o.trade)), Some(("a", "b", "https://t.example")));
        assert!(can("woo") && !can("etsy") && !can("shopify"));
    }

    #[test]
    fn wordpress_says_no() {
        for a in ["/signed-in?state=1-a&success=false", "/signed-in?state=1-a&user_login=ann&password=", "/signed-in"] {
            assert!(sites::woo_enter("https://shop.example", a).unwrap_err().to_string().contains("didn't allow"));
        }
    }
}
