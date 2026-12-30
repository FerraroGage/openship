//! Emails to buyers, from the seller's own address: one when a parcel leaves, one when it has arrived, and whatever the
//! seller writes. eBay, Walmart and Amazon write to their buyers themselves and don't want others to, so nothing goes to
//! those. The first two are off until somebody switches them on, and then only count for what ships from there on.

use crate::carriers::{Carrier, Place};
use crate::db::{now, Db, MOCKUP};
use crate::orders::Order;
use crate::web::{encode, host, keys};
use crate::{say, App, Out, St};
use anyhow::{anyhow, bail, ensure, Context, Result};
use lettre::message::header::ContentType;
use lettre::message::{Attachment, Mailbox, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::{Message, SmtpTransport, Transport};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

pub const TABLES: &str = "CREATE TABLE IF NOT EXISTS mails(ord INTEGER NOT NULL, kind TEXT NOT NULL, at TEXT NOT NULL, tries INTEGER NOT NULL DEFAULT 0, sent INTEGER NOT NULL DEFAULT 0, woe TEXT NOT NULL DEFAULT '', PRIMARY KEY(ord,kind));";

/// Stores that write to their buyers themselves.
const THEIRS: &str = "'sample','ebay','walmart','amazon','etsy'";
/// Minutes between the label and the email, so that a label that is cancelled right away never announces itself.
const LATER: i64 = 10;
/// Where the tracking page is.
const SITE: &str = "https://ferrarogage.github.io/openship/";

/// Addresses that a store made up so that messages go through it. Those are for the store's own messages.
pub fn relay(address: &str) -> bool {
    let end = address.rsplit('@').next().unwrap_or_default().trim().to_lowercase();
    ["marketplace.amazon.com", "members.ebay.com", "relay.walmart.com"].iter().any(|r| end == *r || end.ends_with(&format!(".{r}")))
}

/// How often one email is tried.
const TRIES: i64 = 5;
/// Emails in one go. More than this at once and a mail provider may take it for spam.
const AT_ONCE: usize = 20;

/// Where the mail goes out.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Post {
    pub address: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub pass: String,
    /// Where the inbox is read, when that isn't the usual place.
    pub read_host: String,
    pub read_port: u16,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Words {
    pub subject: String,
    pub body: String,
}

/// An email that went to a buyer, or didn't.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Sent {
    pub kind: String,
    pub at: String,
    pub sent: bool,
    pub woe: String,
}

/// What was wrong the last time, for the settings.
static WOE: Mutex<String> = Mutex::new(String::new());

/// The servers of the usual providers, by the end of the address. Anything else has to be typed in.
pub fn known(address: &str) -> Option<(&'static str, u16)> {
    Some(match address.rsplit('@').next()?.to_lowercase().as_str() {
        "gmail.com" | "googlemail.com" => ("smtp.gmail.com", 465),
        "yahoo.com" | "ymail.com" | "rocketmail.com" => ("smtp.mail.yahoo.com", 465),
        "icloud.com" | "me.com" | "mac.com" => ("smtp.mail.me.com", 587),
        "aol.com" => ("smtp.aol.com", 465),
        "fastmail.com" | "fastmail.fm" => ("smtp.fastmail.com", 465),
        "zoho.com" | "zohomail.com" => ("smtp.zoho.com", 465),
        _ => return None,
    })
}

pub fn standard(kind: &str) -> Words {
    let (subject, body) = match kind {
        "shipped" => ("Your order {order} is on its way", "Hi {first},\n\nYour order {order} has shipped with {carrier}.\n\n{items}\n\nTracking number: {tracking}\n{link}\n\nIf anything isn't right, just reply to this email.\n\n{shop}"),
        "arrived" => ("Your order {order} has arrived", "Hi {first},\n\n{carrier} says that your order {order} was delivered.\n\n{items}\n\nIf something is missing or doesn't fit, just reply to this email.\n\n{shop}"),
        "back" => ("Return label for order {order}", "Hi {first},\n\nHere is the label to send your order {order} back. Print it, tape it on the box, and hand it to {carrier}.\n\n{shop}"),
        _ => ("About your order {order}", "Hi {first},\n\n\n\n{shop}"),
    };
    Words { subject: subject.into(), body: body.into() }
}

/// The seller's own tracking page. The order stands behind the #, which a browser keeps to itself, and there is no name
/// or address in it.
fn page(o: &Order, shop: &str, mail: &str) -> Option<String> {
    let l = &o.label;
    let c = Carrier::of(&l.carrier).or_else(|| Carrier::of_number(&l.tracking))?;
    let items = o.lines.iter().map(|l| format!("{} x {}", l.count, l.name.chars().take(80).collect::<String>())).take(12).collect::<Vec<_>>().join("\n");
    let e = |s: &str| encode(s);
    Some(format!("{SITE}track.html#o={}&c={}&n={}&s={}&m={}&i={}", e(&called(o)), c.name().to_lowercase(), e(&l.tracking), e(shop), e(mail), e(&items)))
}

/// Puts what stands in `parts` in the place of its name in braces. In one go, so that braces in somebody's name are left
/// as they are.
pub fn fill(s: &str, parts: &[(&str, &str)]) -> String {
    let (mut out, mut rest) = (String::new(), s);
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        match parts.iter().find(|(k, _)| rest[1..].strip_prefix(k).is_some_and(|r| r.starts_with('}'))) {
            Some((k, v)) => {
                out.push_str(v);
                rest = &rest[k.len() + 2..];
            }
            None => {
                out.push('{');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

/// The number that the buyer knows, also for a replacement.
fn called(o: &Order) -> String {
    o.resend.as_ref().map_or_else(|| o.no.clone(), |r| format!("{} (replacement)", r.no))
}

/// Fills the words in for an order. Whatever a buyer or a store wrote is only ever text in here.
pub fn filled(w: &Words, o: &Order, shop: &str, own: Option<String>) -> Words {
    let l = &o.label;
    let carrier = Carrier::of(&l.carrier).or_else(|| Carrier::of_number(&l.tracking));
    let items = o.lines.iter().map(|l| format!("{} x {}{}", l.count, l.name, if l.picked().is_empty() { String::new() } else { format!(", {}", l.picked()) })).collect::<Vec<_>>().join("\n");
    let first = o.to.name.split_whitespace().next().unwrap_or("there").to_string();
    let link = own.or_else(|| carrier.and_then(|c| c.page(&l.tracking))).unwrap_or_default();
    let parts = [("first", first), ("name", o.to.name.clone()), ("order", called(o)), ("items", items), ("carrier", carrier.map_or(l.carrier.clone(), |c| c.name().into())), ("tracking", l.tracking.clone()), ("link", link), ("shop", shop.into())];
    let parts: Vec<(&str, &str)> = parts.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let fill = |s: &str| fill(s, &parts);
    Words { subject: fill(&w.subject).split_whitespace().collect::<Vec<_>>().join(" "), body: fill(&w.body) }
}

/// Where somebody writes who wants no more of these.
#[derive(Clone)]
struct WayOut(String);
impl lettre::message::header::Header for WayOut {
    fn name() -> lettre::message::header::HeaderName {
        lettre::message::header::HeaderName::new_from_ascii_str("List-Unsubscribe")
    }
    fn parse(s: &str) -> std::result::Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        Ok(WayOut(s.into()))
    }
    fn display(&self) -> lettre::message::header::HeaderValue {
        lettre::message::header::HeaderValue::new(Self::name(), self.0.clone())
    }
}

impl Post {
    fn transport(&self) -> Result<SmtpTransport> {
        // The pretend server for tests stands on this computer. Everything else is encrypted, or it isn't sent.
        let b = if self.host == "127.0.0.1" {
            SmtpTransport::builder_dangerous(&self.host).tls(Tls::None)
        } else {
            let t = TlsParameters::new(self.host.clone()).map_err(|_| anyhow!("That mail server's name doesn't look right."))?;
            SmtpTransport::builder_dangerous(&self.host).tls(if self.port == 465 { Tls::Wrapper(t) } else { Tls::Required(t) })
        };
        Ok(b.port(self.port).timeout(Some(Duration::from_secs(25))).credentials(Credentials::new(self.user.clone(), self.pass.clone())).build())
    }

    fn message(&self, to: &str, w: &Words, file: Option<(&str, Vec<u8>)>, before: Option<(String, String)>, many: bool) -> Result<Message> {
        let from = Mailbox::new((!self.name.is_empty()).then(|| self.name.clone()), self.address.parse().map_err(|_| anyhow!("Your own email address doesn't look right."))?);
        // A name of its own, so that answers to it can be put beside it.
        let mid = format!("<{}@{}>", crate::stores::once(), self.address.rsplit('@').next().unwrap_or("openship"));
        let mut m = Message::builder().message_id(Some(mid)).from(from).to(Mailbox::new(None, to.trim().parse().map_err(|_| anyhow!("The buyer's email address doesn't look right."))?)).subject(w.subject.trim());
        if let Some((mid, refs)) = before {
            let own = |s: &str| s.split_whitespace().map(|x| format!("<{}>", x.trim_matches(['<', '>']))).collect::<Vec<_>>().join(" ");
            m = m.in_reply_to(own(&mid)).references(own(&refs));
        }
        if many {
            // Mail programs show a button of their own for this.
            m = m.header(WayOut(format!("<mailto:{}?subject=unsubscribe>", self.address)));
        }
        let text = SinglePart::builder().header(ContentType::TEXT_PLAIN).body(w.body.replace("\r\n", "\n"));
        Ok(match file {
            Some((name, bytes)) => m.multipart(MultiPart::mixed().singlepart(text).singlepart(Attachment::new(name.into()).body(bytes, ContentType::parse("application/pdf")?)))?,
            None => m.singlepart(text)?,
        })
    }

    /// Sends it, and gives back the letter as it went out.
    pub fn send(&self, to: &str, w: &Words, file: Option<(&str, Vec<u8>)>, before: Option<(String, String)>, many: bool) -> Result<Vec<u8>> {
        ensure!(!w.subject.trim().is_empty() && !w.body.trim().is_empty(), "An email needs a subject and some words.");
        let m = self.message(to, w, file, before, many)?;
        self.transport()?.send(&m).map_err(why)?;
        Ok(m.formatted())
    }
}

/// What a mail server says, in words that help.
fn why(e: lettre::transport::smtp::Error) -> anyhow::Error {
    let said = e.to_string();
    let code = e.status().map_or(0, |c| u16::from(c));
    if matches!(code, 530 | 534 | 535 | 538) {
        anyhow!("Your mail provider didn't take the password. Most of them want an app password here, not your usual one.")
    } else if matches!(code, 550..=553) {
        anyhow!("The mail server didn't take that address.")
    } else if code == 421 || code == 450 || code == 452 || code == 454 {
        anyhow!("The mail server is busy, or this was too many emails for now.")
    } else if e.is_timeout() || code == 0 {
        anyhow!("The mail server doesn't answer. Check its name, and your internet.")
    } else {
        anyhow!("The mail server said no: {}", crate::web::cut(&said))
    }
}

pub fn post() -> Result<Option<Post>> {
    Ok(keys::get("mail")?.and_then(|v| serde_json::from_value(v).ok()))
}

impl Db {
    pub fn mail_words(&self, kind: &str) -> Words {
        let all: HashMap<String, Words> = self.settings().ok().and_then(|s| serde_json::from_str(s.get("mailWords")?).ok()).unwrap_or_default();
        all.get(kind).filter(|w| !w.subject.trim().is_empty() && !w.body.trim().is_empty()).cloned().unwrap_or_else(|| standard(kind))
    }

    pub fn shop(&self) -> String {
        let s = self.settings().unwrap_or_default();
        let from: serde_json::Value = s.get("from").and_then(|f| serde_json::from_str(f).ok()).unwrap_or_default();
        s.get("mailShop").filter(|n| !n.trim().is_empty()).cloned().unwrap_or_else(|| from["name"].as_str().unwrap_or_default().into())
    }

    pub fn mails(&self) -> Result<HashMap<i64, Vec<Sent>>> {
        let mut q = self.conn.prepare("SELECT ord,kind,at,sent,woe FROM mails ORDER BY at")?;
        let mut all: HashMap<i64, Vec<Sent>> = HashMap::new();
        for r in q.query_map([], |r| Ok((r.get::<_, i64>(0)?, Sent { kind: r.get(1)?, at: r.get(2)?, sent: r.get(3)?, woe: r.get(4)? })))? {
            let (id, m) = r?;
            all.entry(id).or_default().push(m);
        }
        Ok(all)
    }

    /// The words for one order, the way they go out.
    fn letter(&self, kind: &str, o: &Order, from: &str) -> Words {
        let shop = self.shop();
        let own = (self.number("mailPage", 0) == 1 && !from.is_empty()).then(|| page(o, &shop, from)).flatten();
        let mut w = self.mail_words(kind);
        let how = if kind == "shipped" { self.how_lines(o) } else { String::new() };
        if !how.is_empty() {
            // Under what is in the box, or at the end when somebody's own words don't say that.
            w.body = if w.body.contains("{items}") { w.body.replacen("{items}", &format!("{{items}}\n\n{how}"), 1) } else { format!("{}\n\n{how}", w.body.trim_end()) };
        }
        filled(&w, o, &shop, own)
    }

    /// Whether this kind goes out by itself, and since when.
    fn mail_since(&self, kind: &str) -> Option<String> {
        self.settings().ok()?.get(&format!("mailSince_{kind}")).filter(|s| !s.is_empty()).cloned()
    }

    /// What has to go out now. Nothing goes out twice, and nothing for what left before it was switched on.
    fn mail_due(&self) -> Result<Vec<(i64, &'static str)>> {
        if self.mockup() {
            return Ok(vec![]);
        }
        let mut out = vec![];
        let hidden: Vec<i64> = {
            let mut q = self.conn.prepare("SELECT id,mail FROM orders WHERE mail<>'' AND status='shipped'")?;
            let v = q.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
            v.into_iter().filter(|x| relay(&x.1)).map(|x| x.0).collect()
        };
        let later = (chrono::Local::now() - chrono::Duration::minutes(LATER)).format("%Y-%m-%d %H:%M:%S").to_string();
        for (kind, extra) in [("shipped", "o.l_tracking<>'' AND o.shipped<=?3"), ("arrived", "o.shipped<=?3 AND EXISTS(SELECT 1 FROM tracks t WHERE t.ord=o.id AND t.state=?4)")] {
            let Some(since) = self.mail_since(kind) else { continue };
            let mut q = self.conn.prepare(&format!("SELECT o.id FROM orders o LEFT JOIN mails m ON m.ord=o.id AND m.kind=?1 WHERE o.status='shipped' AND o.joined=0 AND o.mail<>'' AND o.store NOT IN ({THEIRS}) AND o.l_state NOT IN ('practice','moved') AND o.shipped>=?2 AND {extra} AND COALESCE(m.sent,0)=0 AND COALESCE(m.tries,0)<{TRIES} AND (?4<>'') ORDER BY o.shipped"))?;
            let ids = q.query_map(params![kind, since, later, Place::Delivered.word()], |r| r.get(0))?.collect::<rusqlite::Result<Vec<i64>>>()?;
            out.extend(ids.into_iter().filter(|id| !hidden.contains(id)).map(|id| (id, kind)));
        }
        Ok(out)
    }

    fn mailed(&self, id: i64, kind: &str, r: &Result<(), String>) -> Result<()> {
        self.conn.execute(
            "INSERT INTO mails(ord,kind,at,tries,sent,woe) VALUES(?1,?2,?3,1,?4,?5) ON CONFLICT(ord,kind) DO UPDATE SET at=?3, tries=tries+1, sent=MAX(sent,?4), woe=?5",
            params![id, kind, now(), r.is_ok(), r.as_ref().err().cloned().unwrap_or_default()],
        )?;
        Ok(())
    }
}

/// Whether the seller's own email says that an order has shipped, so that Shopify doesn't have to.
pub fn ours(s: &App, o: &Order) -> bool {
    !o.mail.is_empty() && matches!(post(), Ok(Some(_))) && s.with(|d| Ok(d.mail_since("shipped").is_some())).unwrap_or(false)
}

fn round(s: &App) -> bool {
    let due = s.with(|d| d.mail_due()).unwrap_or_default();
    if due.is_empty() {
        return false;
    }
    let Ok(Some(p)) = post() else { return false };
    let mut any = false;
    for (id, kind) in due.into_iter().take(AT_ONCE) {
        let Ok((to, w)) = s.with(|d| { let o = d.order(id)?; Ok((o.mail.clone(), d.letter(kind, &o, &p.address))) }) else { continue };
        let r = p.send(&to, &w, None, None, false).map(|_| ()).map_err(|e| e.to_string());
        *WOE.lock().unwrap_or_else(|e| e.into_inner()) = r.as_ref().err().cloned().unwrap_or_default();
        // A server that doesn't answer isn't the order's fault, so that doesn't use up its tries.
        let lost = r.as_ref().is_err_and(|e| e.contains("doesn't answer") || e.contains("password") || e.contains("busy"));
        if !lost {
            let _ = s.with(|d| d.mailed(id, kind, &r));
        }
        any = true;
        if lost {
            break;
        }
    }
    any
}

/// Looks every minute for what has to go out.
pub fn work(app: &AppHandle) {
    let every = std::env::var("OPENSHIP_MAIL_EVERY").ok().filter(|_| cfg!(debug_assertions)).and_then(|v| v.parse().ok()).unwrap_or(60);
    loop {
        std::thread::sleep(Duration::from_secs(every));
        if !crate::resting() && round(&app.state::<App>()) {
            let _ = app.emit("orders", ());
        }
    }
}

#[derive(Serialize)]
pub struct Shown {
    address: String,
    name: String,
    host: String,
    port: u16,
    shipped: bool,
    arrived: bool,
    page: bool,
    woe: String,
    words: HashMap<String, Words>,
}

/// What the settings show. The password never leaves the password store.
#[tauri::command(async)]
pub fn mail_now(s: St) -> Out<Shown> {
    let p = say(post())?.unwrap_or_default();
    say(s.with(|d| Ok(Shown { address: p.address, name: p.name, host: p.host, port: p.port, shipped: d.mail_since("shipped").is_some(), arrived: d.mail_since("arrived").is_some(), page: d.number("mailPage", 0) == 1, woe: WOE.lock().unwrap_or_else(|e| e.into_inner()).clone(), words: ["shipped", "arrived", "back"].into_iter().map(|k| (k.into(), d.mail_words(k))).collect() })))
}

/// Signs in once to see whether it works, and keeps it if it does.
#[tauri::command(async)]
pub fn mail_link(mut post: Post) -> Out<()> {
    say((|| {
        post.address = post.address.trim().into();
        ensure!(post.address.parse::<lettre::Address>().is_ok(), "That doesn't look like an email address.");
        // Google shows app passwords in groups of four.
        post.pass = if post.pass.split_whitespace().all(|p| p.len() == 4) { post.pass.split_whitespace().collect() } else { post.pass.trim().into() };
        ensure!(!post.pass.is_empty(), "Paste the app password too.");
        if post.host.trim().is_empty() {
            (post.host, post.port) = known(&post.address).map(|(h, p)| (h.to_string(), p)).context("Type the name of your mail server too. Your provider calls it the outgoing or SMTP server.")?;
        }
        post.host = post.host.trim().into();
        if post.port == 0 {
            post.port = 465;
        }
        if post.user.trim().is_empty() {
            post.user = post.address.clone();
        }
        ensure!(post.transport()?.test_connection().map_err(why)?, "The mail server didn't let the app in.");
        WOE.lock().unwrap_or_else(|e| e.into_inner()).clear();
        keys::put("mail", &json!(post))
    })())
}

#[tauri::command(async)]
pub fn mail_unlink(s: St) -> Out<()> {
    say(keys::clear("mail"))?;
    say(crate::inbox::inbox_off(s.clone()).map_err(anyhow::Error::msg))?;
    say(s.with(|d| { d.set("mailSince_shipped", "")?; d.set("mailSince_arrived", "") }))
}

/// Switches one of the two on or off. From now on means from now on: what already left stays quiet.
#[tauri::command(async)]
pub fn mail_auto(s: St, kind: String, on: bool) -> Out<()> {
    say((|| {
        ensure!(matches!(kind.as_str(), "shipped" | "arrived"), "There is no such email.");
        ensure!(!on || post()?.is_some(), "Link your email first.");
        s.with(|d| d.set(&format!("mailSince_{kind}"), &if on { now() } else { String::new() }))
    })())
}

/// Puts the seller's own tracking page into the emails, as long as that page is there.
#[tauri::command(async)]
pub fn mail_page(s: St, on: bool) -> Out<()> {
    say((|| {
        if on {
            let there = crate::web::ask("the website", "GET", &format!("{}track.html", host("site/", SITE)), &[], None).is_ok_and(|a| a.ok());
            ensure!(there, "The website with that page isn't on yet. Until it is, the link goes to the shipping company.");
        }
        s.with(|d| d.set("mailPage", if on { "1" } else { "0" }))
    })())
}

/// The words for one order, to look at or change before they go.
#[tauri::command(async)]
pub fn mail_words(s: St, id: i64, kind: String) -> Out<Words> {
    let from = say(post())?.unwrap_or_default().address;
    say(s.with(|d| Ok(d.letter(&kind, &d.order(id)?, &from))))
}

/// One email, sent because somebody pressed Send on exactly these words.
#[tauri::command(async)]
pub fn mail_send(app: AppHandle, s: St, id: i64, kind: String, subject: String, body: String) -> Out<()> {
    say((|| {
        let o = s.with(|d| { if d.mockup() { bail!(MOCKUP); } d.order(id) })?;
        ensure!(!o.mail.is_empty(), "There is no email address on this order.");
        ensure!(o.label.state != crate::switch::MOVED, "That order went out at ShipStation, so its emails came from there.");
        ensure!(!relay(&o.mail) && !THEIRS.contains(&format!("'{}'", o.store)), "{} writes to its buyers itself. Use the messages there.", crate::stores::name(&o.store));
        let p = post()?.context("Link your email first, under Settings, Emails.")?;
        let file = if kind == "back" {
            Some(crate::labels::pdf_of(crate::labels::SHIP, &[crate::extras::back_page(&s, id)?])?)
        } else {
            None
        };
        let r = p.send(&o.mail, &Words { subject, body }, file.map(|f| ("return-label.pdf", f)), None, false).map(|_| ());
        s.with(|d| d.mailed(id, if matches!(kind.as_str(), "shipped" | "arrived" | "back") { &kind } else { "note" }, &r.as_ref().map(|_| ()).map_err(|e| e.to_string())))?;
        r
    })())?;
    let _ = app.emit("orders", ());
    Ok(())
}

/// One to the seller's own address, to see what buyers get.
#[tauri::command(async)]
pub fn mail_try(s: St, kind: String) -> Out<String> {
    say((|| {
        let p = post()?.context("Link your email first.")?;
        let w = s.with(|d| {
            let o = Order {
                no: "1001".into(),
                to: crate::orders::Address { name: "Ann Example".into(), ..Default::default() },
                lines: vec![crate::orders::Line { name: "Dryer drum belt".into(), count: 1, ..Default::default() }],
                label: crate::orders::Label { carrier: "USPS".into(), tracking: "9400100000000000000000".into(), ..Default::default() },
                ..Default::default()
            };
            Ok(d.letter(&kind, &o, &p.address))
        })?;
        p.send(&p.address, &Words { subject: format!("Test: {}", w.subject), ..w }, None, None, false)?;
        Ok(p.address)
    })())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::carriers::Track;
    use crate::orders::{Address, FromStore, Label, Line};

    fn order(ext: &str, mail: &str) -> FromStore {
        FromStore { ext: ext.into(), no: format!("#{ext}"), mail: mail.into(), to: Address { name: "Ann {shop} Doe".into(), street1: "1 Example St".into(), zip: "83702".into(), ..Default::default() }, lines: vec![Line { ext: "x".into(), sku: "a".into(), name: "Pump".into(), count: 2, options: "White".into(), ..Default::default() }], ..Default::default() }
    }

    fn ship(d: &mut Db, id: i64) {
        d.buying(id, "r").unwrap();
        d.labelled(id, &Label { state: "bought".into(), carrier: "USPS".into(), tracking: "9400111899223856928499".into(), ..Default::default() }).unwrap();
    }

    #[test]
    fn words_are_filled_in_once() {
        let o = Order { no: "#7".into(), to: Address { name: "Ann {shop} Doe".into(), ..Default::default() }, lines: vec![Line { name: "Pump".into(), count: 2, options: "White".into(), ..Default::default() }], label: Label { carrier: "USPS".into(), tracking: "9400111899223856928499".into(), ..Default::default() }, ..Default::default() };
        let w = filled(&Words { subject: "{order}\nfor {name}".into(), body: "{items} {link} {odd} {first".into() }, &o, "My shop", None);
        let own = page(&Order { no: "#7&m=x".into(), ..o.clone() }, "Ann's shop", "shop@example.com").unwrap();
        assert_eq!(own, "https://ferrarogage.github.io/openship/track.html#o=%237%26m%3Dx&c=usps&n=9400111899223856928499&s=Ann%27s%20shop&m=shop%40example.com&i=2%20x%20Pump");
        assert_eq!(w.subject, "#7 for Ann {shop} Doe");
        assert_eq!(w.body, "2 x Pump, White https://tools.usps.com/go/TrackConfirmAction?tLabels=9400111899223856928499 {odd} {first");
        for k in ["shipped", "arrived", "back", "note"] {
            assert!(!filled(&standard(k), &Order { to: Address { name: "Ann".into(), ..Default::default() }, ..o.clone() }, "My shop", None).body.contains('{'), "{k}");
        }
    }

    #[test]
    fn each_goes_out_once_and_only_from_now_on() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Db::open(dir.path()).unwrap();
        d.take_orders("shopify", &[order("1", "ann@example.com"), order("2", ""), order("3", "bob@example.com")]).unwrap();
        d.take_orders("ebay", &[order("9", "relay@example.com")]).unwrap();
        for id in 1..=4 {
            ship(&mut d, id);
        }
        // Switched off, nothing goes out.
        assert!(d.mail_due().unwrap().is_empty());
        d.set("mailSince_shipped", "2020-01-01 00:00:00").unwrap();
        // The label is only seconds old.
        assert!(d.mail_due().unwrap().is_empty());
        d.conn.execute("UPDATE orders SET shipped='2026-01-02 00:00:00'", []).unwrap();
        // Neither without an address nor to an eBay buyer.
        assert_eq!(d.mail_due().unwrap(), [(1, "shipped"), (3, "shipped")]);
        d.mailed(1, "shipped", &Ok(())).unwrap();
        for _ in 0..TRIES {
            d.mailed(3, "shipped", &Err("no".into())).unwrap();
        }
        assert!(d.mail_due().unwrap().is_empty());
        assert_eq!((d.mails().unwrap()[&1][0].sent, d.mails().unwrap()[&3][0].woe.as_str()), (true, "no"));
        // Arrived is its own switch.
        d.set("mailSince_arrived", "2020-01-01 00:00:00").unwrap();
        assert!(d.mail_due().unwrap().is_empty());
        d.tracked(1, &Track { state: Place::Delivered, ..Default::default() }).unwrap();
        assert_eq!(d.mail_due().unwrap(), [(1, "arrived")]);
        d.set("mailSince_arrived", "2026-06-01 00:00:00").unwrap();
        assert!(d.mail_due().unwrap().is_empty());
        // A cancelled label takes its emails with it, so that the new number is told.
        d.unship(1).unwrap();
        assert!(!d.mails().unwrap().contains_key(&1));
        // The address goes when the others do.
        d.conn.execute("UPDATE orders SET shipped='2020-01-02 00:00:00' WHERE id=3", []).unwrap();
        d.forget_addresses().unwrap();
        assert_eq!(d.order(3).unwrap().mail, "");
    }

    #[test]
    fn the_picked_video_goes_along_with_the_shipping_mail() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Db::open(dir.path()).unwrap();
        let id = d.add(crate::db::Item { name: "Pump".into(), part_no: "AB1000".into(), ..Default::default() }, "Added").unwrap().id;
        d.conn.execute("INSERT INTO videos(item,vid,state) VALUES(?,'aaaaaaaaaaa','use')", [id]).unwrap();
        let o = Order { no: "#7".into(), lines: vec![Line { item: id, name: "Pump".into(), count: 1, ..Default::default() }], ..Default::default() };
        let words = |d: &Db, kind: &str| d.letter(kind, &o, "").body;
        assert!(!words(&d, "shipped").contains("youtu"));
        d.set("videoMail", "1").unwrap();
        assert!(words(&d, "shipped").contains("1 x Pump\n\nHow to install it: https://youtu.be/aaaaaaaaaaa\n\nTracking"));
        assert!(!words(&d, "arrived").contains("youtu") && !words(&d, "back").contains("youtu"));
        d.set("mailWords", &json!({ "shipped": { "subject": "Hi", "body": "It left.\n" } }).to_string()).unwrap();
        assert_eq!(words(&d, "shipped"), "It left.\n\nHow to install it: https://youtu.be/aaaaaaaaaaa");
    }

    #[test]
    fn store_addresses_are_left_alone() {
        assert!(relay("x1@marketplace.amazon.com") && relay("A@Members.eBay.com ") && !relay("ann@example.com") && !relay("ann@notmembers.ebay.community"));
    }

    #[test]
    fn only_a_proper_message_is_made() {
        let p = Post { address: "shop@example.com".into(), name: "Shop, \"and\" more".into(), host: "127.0.0.1".into(), port: 1, ..Default::default() };
        let w = Words { subject: "Hi\r\nBcc: other@example.com".into(), body: "Grüße".into() };
        let m = String::from_utf8(p.message("ann@example.com", &filled(&w, &Order::default(), "", None), None, None, false).unwrap().formatted()).unwrap();
        assert!(!m.contains("\nBcc:") && m.contains("To: ann@example.com"), "{m}");
        assert!(p.message("ann@example.com, bob@example.com", &w, None, None, false).is_err() && p.message("nobody", &w, None, None, false).is_err());
        assert_eq!((known("Me@Gmail.com").unwrap().0, known("a@my.shop")), ("smtp.gmail.com", None));
    }
}
