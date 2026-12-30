//! The seller's own emails: holidays, sales, reminders and new parts, to people who asked for them.
//!
//! Only to those. Nobody gets on the list by buying something: they signed up at Shopify, Wix or Squarespace, or the
//! seller added them and said that they agreed. Every email carries the shop's address and a way out, whoever wants out
//! is off the list as soon as their answer comes in, and nobody who left is ever put back by the app. That is why it
//! needs the inbox to be on. Nothing goes out before somebody has seen the words and switched that one email on.

use crate::db::{now, Db, MOCKUP};
use crate::inbox::Letter;
use crate::mail::{post, Post, Words};
use crate::sites::wix;
use crate::stores::{list, s as word, Passes};
use crate::web::keys;
use crate::{say, App, Out, St};
use anyhow::{bail, ensure, Context, Result};
use chrono::{Datelike, Duration as Days, Local, NaiveDate, NaiveDateTime, Weekday};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

pub const TABLES: &str = "CREATE TABLE IF NOT EXISTS people(mail TEXT PRIMARY KEY, name TEXT NOT NULL, src TEXT NOT NULL, at TEXT NOT NULL, gone TEXT NOT NULL DEFAULT '');
 CREATE TABLE IF NOT EXISTS news(id INTEGER PRIMARY KEY, kind TEXT NOT NULL, title TEXT NOT NULL, subject TEXT NOT NULL, body TEXT NOT NULL, day TEXT NOT NULL, clock TEXT NOT NULL,
   every TEXT NOT NULL, feast TEXT NOT NULL, before INTEGER NOT NULL, after INTEGER NOT NULL, word TEXT NOT NULL, live INTEGER NOT NULL DEFAULT 0, since TEXT NOT NULL DEFAULT '', last TEXT NOT NULL DEFAULT '', woe TEXT NOT NULL DEFAULT '');
 CREATE TABLE IF NOT EXISTS bought(ord INTEGER PRIMARY KEY, mail TEXT NOT NULL, items TEXT NOT NULL, at TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS newsed(news INTEGER NOT NULL, run TEXT NOT NULL, mail TEXT NOT NULL, at TEXT NOT NULL, woe TEXT NOT NULL, PRIMARY KEY(news,run,mail));";

/// Emails in one go, and in one day. Mail providers let an ordinary account send about 500 a day.
const AT_ONCE: usize = 15;
const A_DAY: i64 = 300;
/// How many days late one still goes out, when the PC was off on its day.
const LATE: i64 = 2;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct News {
    pub id: i64,
    /// holiday, sale, parts, reminder or note
    pub kind: String,
    pub title: String,
    pub subject: String,
    pub body: String,
    /// The day it goes out next, and the time.
    pub day: String,
    pub clock: String,
    /// Again every "year", "month" or "week", or only once.
    pub every: String,
    /// The holiday that the day goes by, and how many days before it.
    pub feast: String,
    pub before: i64,
    /// A reminder goes out this many days after an order has shipped, when one of its parts has this word in its name.
    pub after: i64,
    pub word: String,
    pub live: bool,
    #[serde(skip_deserializing)]
    pub since: String,
    #[serde(skip_deserializing)]
    pub last: String,
    #[serde(skip_deserializing)]
    pub woe: String,
    /// How many got it, in all.
    #[serde(skip_deserializing)]
    pub sent: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Person {
    pub mail: String,
    pub name: String,
    pub src: String,
    pub at: String,
    pub gone: String,
}

pub const FEASTS: [(&str, &str); 14] = [
    ("newyear", "New Year's Day"), ("valentine", "Valentine's Day"), ("presidents", "Presidents' Day"), ("easter", "Easter"), ("mothers", "Mother's Day"), ("memorial", "Memorial Day"), ("fathers", "Father's Day"),
    ("july4", "Independence Day"), ("labor", "Labor Day"), ("halloween", "Halloween"), ("thanksgiving", "Thanksgiving"), ("blackfriday", "Black Friday"), ("cybermonday", "Cyber Monday"), ("christmas", "Christmas"),
];

/// The day of a holiday in a year.
fn feast(name: &str, y: i32) -> Option<NaiveDate> {
    let on = |m, d| NaiveDate::from_ymd_opt(y, m, d);
    let nth = |m, day, n| NaiveDate::from_weekday_of_month_opt(y, m, day, n);
    match name {
        "newyear" => on(1, 1),
        "valentine" => on(2, 14),
        "presidents" => nth(2, Weekday::Mon, 3),
        "easter" => {
            let (a, b, c) = (y % 19, y / 100, y % 100);
            let h = (19 * a + b - b / 4 - (b - (b + 8) / 25 + 1) / 3 + 15) % 30;
            let l = (32 + 2 * (b % 4) + 2 * (c / 4) - h - c % 4) % 7;
            let m = (a + 11 * h + 22 * l) / 451;
            let n = h + l - 7 * m + 114;
            on((n / 31) as u32, (n % 31 + 1) as u32)
        }
        "mothers" => nth(5, Weekday::Sun, 2),
        "memorial" => (25..=31).rev().filter_map(|d| on(5, d)).find(|d| d.weekday() == Weekday::Mon),
        "fathers" => nth(6, Weekday::Sun, 3),
        "july4" => on(7, 4),
        "labor" => nth(9, Weekday::Mon, 1),
        "halloween" => on(10, 31),
        "thanksgiving" => nth(11, Weekday::Thu, 4),
        "blackfriday" => nth(11, Weekday::Thu, 4).map(|d| d + Days::days(1)),
        "cybermonday" => nth(11, Weekday::Thu, 4).map(|d| d + Days::days(4)),
        "christmas" => on(12, 25),
        _ => None,
    }
}

/// The next time a holiday comes, from a day on, less the days that the email goes out before it.
fn feast_after(name: &str, before: i64, from: NaiveDate) -> Option<NaiveDate> {
    (from.year()..=from.year() + 2).filter_map(|y| feast(name, y)).map(|d| d - Days::days(before)).find(|d| *d >= from)
}

fn date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}
fn time(n: &News) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(&format!("{} {}", n.day, n.clock), "%Y-%m-%d %H:%M").ok()
}
/// The day after this one that it goes out again. None when it was only for once.
fn next(n: &News, from: NaiveDate) -> Option<NaiveDate> {
    let d = date(&n.day)?;
    if !n.feast.is_empty() {
        return if n.every == "year" { feast_after(&n.feast, n.before, from.max(d) + Days::days(1)) } else { None };
    }
    let step = |k: u32| match n.every.as_str() {
        "week" => Some(d + Days::days(7 * i64::from(k))),
        "month" => d.checked_add_months(chrono::Months::new(k)),
        "year" => d.checked_add_months(chrono::Months::new(12 * k)),
        _ => None,
    };
    (1..600).map_while(step).find(|x| *x > from)
}

/// Whether somebody's answer says that they want no more. Only when that is all it says, or what it starts with.
fn wants_out(l: &Letter) -> bool {
    let bare = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphabetic() || *c == ' ').collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    let says = |s: &str| matches!(bare(s).trim_start_matches("please ").trim_end_matches(" please"), "unsubscribe" | "unsubscribe me" | "stop" | "stop emails" | "stop these emails" | "remove" | "remove me" | "remove me from this list" | "opt out" | "take me off the list" | "take me off this list" | "no more emails");
    let first = l.text.lines().map(str::trim).find(|x| !x.is_empty()).unwrap_or("");
    says(&l.subject) || says(first)
}

/// The address in a mail server's report that a letter couldn't be delivered, when it says that for good.
fn bounced(l: &Letter, people: &[String]) -> Option<String> {
    let from = l.who.split('@').next().unwrap_or("");
    if !matches!(from, "mailer-daemon" | "postmaster") {
        return None;
    }
    let t = l.text.to_lowercase();
    let gone = ["5.1.1", "5.1.10", "5.2.1", "550 ", "does not exist", "doesn't exist", "couldn't be found", "could not be found", "user unknown", "no such user"];
    if !gone.iter().any(|g| t.contains(g)) {
        return None;
    }
    let is = |a: &str| t.split(|c: char| c.is_whitespace() || "<>;:,()\"'".contains(c)).any(|x| x.trim_end_matches('.') == a);
    people.iter().find(|p| is(p)).cloned()
}

impl Db {
    fn news(&self) -> Result<Vec<News>> {
        let mut q = self.conn.prepare("SELECT id,kind,title,subject,body,day,clock,every,feast,before,after,word,live,since,last,woe,(SELECT COUNT(*) FROM newsed x WHERE x.news=n.id AND x.woe='') FROM news n ORDER BY live DESC, day, id")?;
        let v = q.query_map([], |r| Ok(News { id: r.get(0)?, kind: r.get(1)?, title: r.get(2)?, subject: r.get(3)?, body: r.get(4)?, day: r.get(5)?, clock: r.get(6)?, every: r.get(7)?, feast: r.get(8)?, before: r.get(9)?, after: r.get(10)?, word: r.get(11)?, live: r.get(12)?, since: r.get(13)?, last: r.get(14)?, woe: r.get(15)?, sent: r.get(16)? }))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }
    fn one_news(&self, id: i64) -> Result<News> {
        self.news()?.into_iter().find(|n| n.id == id).context("That email is gone.")
    }

    fn people(&self) -> Result<Vec<Person>> {
        let mut q = self.conn.prepare("SELECT mail,name,src,at,gone FROM people ORDER BY gone<>'', at DESC, mail")?;
        let v = q.query_map([], |r| Ok(Person { mail: r.get(0)?, name: r.get(1)?, src: r.get(2)?, at: r.get(3)?, gone: r.get(4)? }))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    /// Puts somebody on the list. Whoever left stays off it.
    fn person(&self, mail: &str, name: &str, src: &str) -> Result<bool> {
        let mail = mail.trim().trim_matches(['<', '>']).to_lowercase();
        if mail.parse::<lettre::Address>().is_err() || !mail.rsplit('@').next().is_some_and(|h| h.contains('.')) || crate::mail::relay(&mail) {
            return Ok(false);
        }
        let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect();
        Ok(self.conn.execute("INSERT OR IGNORE INTO people(mail,name,src,at) VALUES(?1,?2,?3,?4)", params![mail, name, src, now()])? == 1)
    }

    fn leaves(&self, mail: &str) -> Result<bool> {
        // What they bought was only kept for reminders.
        self.conn.execute("DELETE FROM bought WHERE mail=?", [mail.trim().to_lowercase()])?;
        Ok(self.conn.execute("UPDATE people SET gone=?1 WHERE mail=?2 AND gone=''", params![now(), mail.trim().to_lowercase()])? == 1)
    }

    /// Looks at a letter that came in for somebody who wants out, or an address that is no more.
    pub fn heard(&self, l: &Letter) -> Result<()> {
        if l.out {
            return Ok(());
        }
        if wants_out(l) {
            self.leaves(&l.who)?;
        } else if matches!(l.who.split('@').next(), Some("mailer-daemon" | "postmaster")) {
            let all: Vec<String> = self.people()?.into_iter().filter(|p| p.gone.is_empty()).map(|p| p.mail).collect();
            if let Some(m) = bounced(l, &all) {
                self.leaves(&m)?;
            }
        }
        Ok(())
    }

    /// The shop's address, the way it stands under every email. Without one nothing may go out.
    fn stands_at(&self) -> Result<String> {
        let v: serde_json::Value = self.settings()?.get("from").and_then(|f| serde_json::from_str(f).ok()).unwrap_or_default();
        let g = |k: &str| v[k].as_str().unwrap_or("").trim().to_string();
        ensure!(!g("street1").is_empty() && !g("zip").is_empty(), "The law wants your business address under these emails. Fill it in under Settings, Shipping.");
        Ok(format!("{}, {}, {} {}", [g("street1"), g("street2")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", "), g("city"), g("state"), g("zip")))
    }

    /// The parts that went on sale since a time, the way they stand in an email.
    fn fresh_parts(&self, since: &str) -> Result<Vec<String>> {
        let mut seen = vec![];
        let mut out = vec![];
        let mut q = self.conn.prepare("SELECT f.item,f.name,f.price,f.url FROM fronts f WHERE f.born>?1 AND f.live=1 AND f.away=0 ORDER BY f.store='ebay', f.born DESC LIMIT 200")?;
        for r in q.query_map([since], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, String>(3)?)))? {
            let (item, name, price, url) = r?;
            // The same part in two stores is told once, and the shop's own site comes first.
            if seen.contains(&item) || out.len() >= 15 {
                continue;
            }
            seen.push(item);
            out.push(format!("{name}, ${}.{:02}{}", price / 100, price % 100, if url.is_empty() { String::new() } else { format!("\n{url}") }));
        }
        Ok(out)
    }

    /// Everybody that an email still has to go to in this run, each with what is filled in for them.
    fn news_to(&self, n: &News, run: &str) -> Result<Vec<(String, String, String)>> {
        let mut q = self.conn.prepare("SELECT mail,name FROM people p WHERE gone='' AND NOT EXISTS(SELECT 1 FROM newsed x WHERE x.news=?1 AND x.run=?2 AND x.mail=p.mail) ORDER BY mail")?;
        let v = q.query_map(params![n.id, run], |r| Ok((r.get(0)?, r.get(1)?, String::new())))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    /// Remembers what people on the list bought, for reminders months later. The order itself forgets its address after a
    /// while. Of everybody else nothing is kept.
    fn remember(&self) -> Result<()> {
        let mut q = self.conn.prepare("SELECT o.id,p.mail,o.shipped FROM orders o JOIN people p ON p.mail=lower(o.mail) WHERE p.gone='' AND o.status='shipped' AND o.l_state<>'moved' AND o.shipped<>'' AND NOT EXISTS(SELECT 1 FROM bought b WHERE b.ord=o.id) AND NOT EXISTS(SELECT 1 FROM resends r WHERE r.ord=o.id)")?;
        let all: Vec<(i64, String, String)> = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
        for (id, mail, at) in all {
            let items = self.order(id)?.lines.iter().map(|l| l.name.clone()).collect::<Vec<_>>().join("\n");
            self.conn.execute("INSERT OR IGNORE INTO bought(ord,mail,items,at) VALUES(?1,?2,?3,?4)", params![id, mail, items, at])?;
        }
        Ok(())
    }

    /// The orders whose reminder is due: the run, the address, the name, and what was in it. One for each person a day.
    fn reminders(&self, n: &News, today: NaiveDate) -> Result<Vec<(String, String, String, String)>> {
        self.remember()?;
        let (from, to) = (today - Days::days(n.after + LATE), today - Days::days(n.after - 1));
        let mut q = self.conn.prepare("SELECT b.ord,p.mail,p.name,b.items FROM bought b JOIN people p ON p.mail=b.mail WHERE p.gone='' AND b.at>=?1 AND b.at<?2 AND NOT EXISTS(SELECT 1 FROM newsed x WHERE x.news=?3 AND x.run='o'||b.ord) ORDER BY b.ord")?;
        let all: Vec<(i64, String, String, String)> = q.query_map(params![from.to_string(), to.to_string(), n.id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?;
        let w = n.word.trim().to_lowercase();
        let mut out: Vec<(String, String, String, String)> = vec![];
        for (id, mail, name, items) in all {
            let items: Vec<&str> = items.lines().filter(|l| w.is_empty() || l.to_lowercase().contains(&w)).collect();
            if !items.is_empty() && !out.iter().any(|x| x.1 == mail) {
                out.push((format!("o{id}"), mail, name, items.join("\n")));
            }
        }
        Ok(out)
    }

    fn sent_today(&self) -> Result<i64> {
        Ok(self.conn.query_row("SELECT COUNT(*) FROM newsed WHERE at>=?", [Local::now().format("%Y-%m-%d").to_string()], |r| r.get(0))?)
    }
}

/// One email the way it goes out to one person: the words filled in, and under them who sends it and how to stop it.
fn written(n: &News, name: &str, shop: &str, stands: &str, parts: &str, items: &str) -> Words {
    let first = name.split_whitespace().next().unwrap_or("there");
    let fill = |t: &str| crate::mail::fill(t, &[("first", first), ("shop", shop), ("parts", parts), ("items", items)]);
    Words {
        subject: fill(&n.subject).split_whitespace().collect::<Vec<_>>().join(" "),
        body: format!("{}\n\n--\n{shop}\n{stands}\nYou get this because you signed up for emails from {shop}. To stop them, answer with the word unsubscribe.", fill(&n.body).trim_end()),
    }
}

/// Sends what is due. Gives back whether anything changed.
fn round(s: &App, p: &Post) -> Result<bool> {
    let at = Local::now().naive_local();
    let (all, stands, shop, mut left) = s.with(|d| Ok((d.news()?, d.stands_at(), d.shop(), A_DAY - d.sent_today()?)))?;
    let Ok(stands) = stands else { return Ok(false) };
    let (mut any, mut batch) = (false, AT_ONCE as i64);
    for n in all.into_iter().filter(|n| n.live) {
        let to: Vec<(String, String, String, String)>;
        let mut parts = String::new();
        if n.kind == "reminder" {
            to = s.with(|d| d.reminders(&n, at.date()))?;
        } else {
            let Some(due) = time(&n).filter(|t| *t <= at) else { continue };
            // What the new parts are is settled once for everybody.
            if n.kind == "parts" {
                let fresh = s.with(|d| d.fresh_parts(&n.since))?;
                parts = fresh.join("\n\n");
            }
            let missed = at.date() > due.date() + Days::days(LATE);
            to = if missed || (n.kind == "parts" && parts.is_empty()) { vec![] } else { s.with(|d| d.news_to(&n, &n.day))?.into_iter().map(|(m, name, i)| (n.day.clone(), m, name, i)).collect() };
            if to.is_empty() {
                // Everybody has it, or there was nothing to tell.
                let then = next(&n, at.date());
                s.with(|d| {
                    let got: i64 = d.conn.query_row("SELECT COUNT(*) FROM newsed WHERE news=?1 AND run=?2 AND woe=''", params![n.id, n.day], |r| r.get(0))?;
                    let woe = if missed && got == 0 { "The PC was off on its day, so it didn't go out." } else { "" };
                    let last = if got > 0 { n.day.clone() } else { n.last.clone() };
                    // From the start of this run on, so that a part that came up meanwhile is in the next one.
                    let since = if got > 0 { format!("{} {}", n.day, n.clock) } else { n.since.clone() };
                    d.conn.execute("UPDATE news SET live=?1, day=?2, last=?3, since=?4, woe=?5 WHERE id=?6", params![then.is_some(), then.map_or(n.day.clone(), |x| x.to_string()), last, since, woe, n.id])?;
                    Ok(())
                })?;
                any = true;
                continue;
            }
        }
        for (run, mail, name, items) in to {
            if left <= 0 || batch <= 0 {
                return Ok(any);
            }
            let w = written(&n, &name, &shop, &stands, &parts, &items);
            // Written down first: if the PC goes off in the middle, nobody gets it twice.
            s.with(|d| Ok(d.conn.execute("INSERT OR IGNORE INTO newsed(news,run,mail,at,woe) VALUES(?1,?2,?3,?4,'cut off')", params![n.id, run, mail, now()])?))?;
            let r = p.send(&mail, &w, None, None, true);
            any = true;
            let e = r.as_ref().err().map(ToString::to_string).unwrap_or_default();
            let lost = e.contains("doesn't answer") || e.contains("password") || e.contains("busy");
            s.with(|d| {
                if lost {
                    d.conn.execute("DELETE FROM newsed WHERE news=?1 AND run=?2 AND mail=?3", params![n.id, run, mail])?;
                } else {
                    d.conn.execute("UPDATE newsed SET woe=?4, at=?5 WHERE news=?1 AND run=?2 AND mail=?3", params![n.id, run, mail, e, now()])?;
                }
                d.conn.execute("UPDATE news SET woe=?1 WHERE id=?2", params![if lost { e.as_str() } else { "" }, n.id])?;
                Ok(())
            })?;
            if lost {
                return Ok(true);
            }
            left -= 1;
            batch -= 1;
        }
        if n.kind == "reminder" && any {
            s.with(|d| Ok(d.conn.execute("UPDATE news SET last=?1 WHERE id=?2", params![at.date().to_string(), n.id])?))?;
        }
    }
    Ok(any)
}

pub fn work(app: &AppHandle) {
    let every = if cfg!(debug_assertions) && std::env::var_os("OPENSHIP_QUICK").is_some() { 1 } else { 60 };
    loop {
        std::thread::sleep(Duration::from_secs(every));
        if crate::resting() {
            continue;
        }
        let s = app.state::<App>();
        let _ = s.with(|d| if d.mockup() { Ok(()) } else { d.remember() });
        // Without the inbox nobody could get off the list, so nothing goes out then.
        let on = s.with(|d| Ok(!d.mockup() && d.number("inbox", 0) == 1 && d.conn.query_row("SELECT 1 FROM news WHERE live=1 LIMIT 1", [], |_| Ok(())).optional()?.is_some())).unwrap_or(false);
        if !on {
            continue;
        }
        if let Ok(Some(p)) = post() {
            if matches!(round(&s, &p), Ok(true)) {
                let _ = app.emit("news", ());
            }
        }
    }
}

#[derive(Serialize)]
pub struct Shown {
    list: Vec<News>,
    people: i64,
    /// What is still missing before anything may go out: "mail", "inbox" or "address".
    lacks: &'static str,
    stands: String,
    /// Each holiday, what it is called, and when it comes next.
    feasts: Vec<(&'static str, &'static str, String)>,
    a_day: i64,
    /// The linked stores that know who signed up.
    from: Vec<&'static str>,
}

#[tauri::command(async)]
pub fn news_now(s: St) -> Out<Shown> {
    let linked = say(post())?.is_some();
    let today = Local::now().date_naive();
    say(s.with(|d| {
        let stands = d.stands_at();
        Ok(Shown {
            list: if d.mockup() { vec![] } else { d.news()? },
            people: d.conn.query_row("SELECT COUNT(*) FROM people WHERE gone=''", [], |r| r.get(0))?,
            lacks: if !linked { "mail" } else if d.number("inbox", 0) != 1 { "inbox" } else if stands.is_err() { "address" } else { "" },
            stands: stands.unwrap_or_default(),
            feasts: { let mut v: Vec<_> = FEASTS.iter().filter_map(|(k, n)| Some((*k, *n, feast_after(k, 0, today)?.to_string()))).collect(); v.sort_by(|a, b| a.2.cmp(&b.2)); v },
            a_day: A_DAY,
            from: ["shopify", "wix", "squarespace"].into_iter().filter(|x| crate::linked(&s, x)).collect(),
        })
    }))
}

fn fits(n: &News) -> Result<()> {
    ensure!(["holiday", "sale", "parts", "reminder", "note"].contains(&n.kind.as_str()), "There is no such email.");
    ensure!(!n.subject.trim().is_empty() && !n.body.trim().is_empty(), "It needs a subject and some words.");
    ensure!(["", "week", "month", "year"].contains(&n.every.as_str()) && (0..=60).contains(&n.before) && (0..=1500).contains(&n.after), "That time doesn't work.");
    ensure!(n.kind == "reminder" || time(n).is_some(), "Pick a day and a time.");
    ensure!(n.kind != "parts" || n.body.contains("{parts}"), "The new parts go where it says {{parts}}. Put that back into the words.");
    Ok(())
}

/// Keeps an email the way it was typed. One that is on goes off again when its words change, so that nothing goes out
/// that nobody has said yes to.
#[tauri::command(async)]
pub fn news_save(s: St, mut news: News) -> Out<i64> {
    say((|| {
        if !news.feast.is_empty() {
            let d = feast_after(&news.feast, news.before, Local::now().date_naive()).context("There is no such holiday.")?;
            news.day = d.to_string();
        }
        fits(&news)?;
        s.with(|d| {
            if d.mockup() {
                bail!(MOCKUP);
            }
            let n = &news;
            if n.id == 0 {
                d.conn.execute("INSERT INTO news(kind,title,subject,body,day,clock,every,feast,before,after,word) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)", params![n.kind, n.title, n.subject, n.body, n.day, n.clock, n.every, n.feast, n.before, n.after, n.word])?;
                return Ok(d.conn.last_insert_rowid());
            }
            d.conn.execute("UPDATE news SET title=?1,subject=?2,body=?3,day=?4,clock=?5,every=?6,feast=?7,before=?8,after=?9,word=?10,live=0 WHERE id=?11", params![n.title, n.subject, n.body, n.day, n.clock, n.every, n.feast, n.before, n.after, n.word, n.id])?;
            Ok(n.id)
        })
    })())
}

#[tauri::command(async)]
pub fn news_live(s: St, id: i64, on: bool) -> Out<()> {
    say((|| {
        ensure!(!on || post()?.is_some(), "Link your email first.");
        s.with(|d| {
            if d.mockup() {
                bail!(MOCKUP);
            }
            let n = d.one_news(id)?;
            if on {
                d.stands_at()?;
                ensure!(d.number("inbox", 0) == 1, "Turn the inbox on first. That's how somebody who wants no more emails gets off the list.");
                fits(&n)?;
                ensure!(n.kind == "reminder" || date(&n.day).is_some_and(|x| x >= Local::now().date_naive()), "That day is over. Pick another one.");
            }
            // New parts count from now on, and not from the beginning.
            let since = if n.since.is_empty() { (Local::now() - Days::days(7)).format("%Y-%m-%d %H:%M:%S").to_string() } else { n.since };
            d.conn.execute("UPDATE news SET live=?1, since=?2, woe='' WHERE id=?3", params![on, since, id])?;
            Ok(())
        })
    })())
}

#[tauri::command(async)]
pub fn news_drop(s: St, id: i64) -> Out<()> {
    say(s.with(|d| { d.conn.execute("DELETE FROM news WHERE id=?", [id])?; d.conn.execute("DELETE FROM newsed WHERE news=?", [id])?; Ok(()) }))
}

/// One to the seller, exactly the way the others would get it.
#[tauri::command(async)]
pub fn news_try(s: St, news: News) -> Out<String> {
    say((|| {
        let p = post()?.context("Link your email first.")?;
        let w = s.with(|d| {
            let parts = d.fresh_parts("")?.into_iter().take(3).collect::<Vec<_>>().join("\n\n");
            Ok(written(&news, "Ann Example", &d.shop(), &d.stands_at()?, if parts.is_empty() { "Dryer drum belt, $14.00\nhttps://example.com/dryer-drum-belt" } else { &parts }, "Refrigerator water filter"))
        })?;
        p.send(&p.address, &Words { subject: format!("Test: {}", w.subject), ..w }, None, None, true)?;
        Ok(p.address)
    })())
}

#[tauri::command(async)]
pub fn people_now(s: St) -> Out<Vec<Person>> {
    say(s.with(|d| d.people()))
}

/// Adds the addresses in a text, one to a line, each with a name or without. The seller has said that they agreed.
#[tauri::command(async)]
pub fn people_add(s: St, text: String, agreed: bool) -> Out<usize> {
    say((|| {
        ensure!(agreed, "Tick that these people said yes to emails from you.");
        let mut n = 0;
        s.with(|d| {
            if d.mockup() {
                bail!(MOCKUP);
            }
            for l in text.lines().take(50_000) {
                if let Some((m, name)) = one_of(l) {
                    n += usize::from(d.person(&m, &name, "you")?);
                }
            }
            Ok(())
        })?;
        Ok(n)
    })())
}

/// The address and the name in a line, whichever way round, with commas, tabs or brackets between them.
fn one_of(l: &str) -> Option<(String, String)> {
    let cut = |c: char| ",;\t<>\"".contains(c);
    let bits: Vec<&str> = l.split(cut).map(str::trim).filter(|b| !b.is_empty()).collect();
    // A list from a shop says in a column of its own who didn't agree.
    let mail = bits.iter().flat_map(|b| b.split_whitespace()).find(|w| w.contains('@') && !w.starts_with('@') && !w.ends_with('@'))?;
    let name: Vec<&str> = bits.iter().copied().filter(|b| !b.contains('@') && b.chars().any(char::is_alphabetic) && b.chars().all(|c| c.is_alphabetic() || " .'-".contains(c)) && !matches!(b.to_lowercase().as_str(), "yes" | "no" | "true" | "false" | "subscribed")).take(2).collect();
    let name = if name.is_empty() { l.split('@').next().unwrap_or("").rsplit_once(' ').map_or("", |x| x.0).trim_matches(cut).trim() } else { "" }.to_string() + &name.join(" ");
    Some((mail.trim_matches(['.', '(', ')']).into(), name))
}

/// Everybody who signed up at a store. Who didn't is left out, and who left stays off.
#[tauri::command(async)]
pub fn people_from(s: St, store: String) -> Out<usize> {
    say((|| {
        let k = keys::get(&store)?.context("Connect that store first.")?;
        let got = signed_up(&s.passes, &store, &k)?;
        let mut n = 0;
        s.with(|d| {
            if d.mockup() {
                bail!(MOCKUP);
            }
            for (m, name) in &got {
                n += usize::from(d.person(m, name, &store)?);
            }
            Ok(())
        })?;
        Ok(n)
    })())
}

fn signed_up(p: &Passes, store: &str, k: &serde_json::Value) -> Result<Vec<(String, String)>> {
    let mut out = vec![];
    match store {
        "shopify" => {
            let mut after = serde_json::Value::Null;
            for _ in 0..200 {
                let v = p.graph(k, "query($a:String){customers(first:250,after:$a,query:\"accepts_marketing:true\"){pageInfo{hasNextPage endCursor} nodes{firstName lastName defaultEmailAddress{emailAddress marketingState}}}}", json!({ "a": after }))
                    .map_err(|e| if e.to_string().contains("didn't let the app") { anyhow::anyhow!("Shopify didn't let the app see who signed up. Add the scope read_customers to your app, release it, and accept the change in your shop.") } else { e })?;
                let v = &v["customers"];
                out.extend(list(&v["nodes"]).filter(|c| c["defaultEmailAddress"]["marketingState"] == "SUBSCRIBED").map(|c| (word(&c["defaultEmailAddress"]["emailAddress"]), format!("{} {}", word(&c["firstName"]), word(&c["lastName"])))));
                if v["pageInfo"]["hasNextPage"] != true {
                    break;
                }
                after = v["pageInfo"]["endCursor"].clone();
            }
        }
        "squarespace" => {
            let mut cursor: Option<String> = None;
            for _ in 0..1000 {
                let a = crate::sites::profiles(k, cursor.as_deref())?;
                ensure!(a.ok(), "Squarespace didn't let the app see who signed up. The key needs Profiles too.");
                let v = a.json();
                out.extend(list(&v["profiles"]).filter(|c| c["acceptsMarketing"] == true).map(|c| (word(&c["email"]), format!("{} {}", word(&c["firstName"]), word(&c["lastName"])))));
                cursor = Some(word(&v["pagination"]["nextPageCursor"])).filter(|c| !c.is_empty() && v["pagination"]["hasNextPage"] == true);
                if cursor.is_none() {
                    break;
                }
            }
        }
        "wix" => {
            const STATE: &str = "emailSubscriptions.subscriptionStatus";
            for page in 0..500 {
                let a = wix(k, "POST", "/contacts/v4/contacts/query", Some(json!({ "query": { "filter": { format!("info.extendedFields.{STATE}"): { "$eq": "SUBSCRIBED" } }, "paging": { "limit": 100, "offset": page * 100 } } })))?;
                ensure!(a.ok(), "Wix didn't let the app see who signed up. The key needs the permission for Contacts too.");
                let v = a.json();
                let all: Vec<_> = list(&v["contacts"]).collect();
                // Only those that Wix itself calls subscribed, whatever the question was.
                out.extend(all.iter().filter(|c| c["primaryEmail"]["subscriptionStatus"] == "SUBSCRIBED" || c["info"]["extendedFields"]["items"][STATE] == "SUBSCRIBED").map(|c| {
                    let m = [word(&c["primaryEmail"]["email"]), word(&c["primaryInfo"]["email"])].into_iter().find(|m| !m.is_empty()).unwrap_or_default();
                    (m, format!("{} {}", word(&c["info"]["name"]["first"]), word(&c["info"]["name"]["last"])))
                }));
                if all.len() < 100 {
                    break;
                }
            }
        }
        _ => bail!("That store doesn't say who signed up. Get the list there as a file, and paste it here."),
    }
    Ok(out)
}

/// Takes somebody off the list, because they or the seller want that. They stay known as off, so that no store's list
/// brings them back.
#[tauri::command(async)]
pub fn people_off(s: St, mail: String) -> Out<bool> {
    say(s.with(|d| d.leaves(&mail)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn news(day: &str, every: &str, feast: &str, before: i64) -> News {
        News { day: day.into(), clock: "10:00".into(), every: every.into(), feast: feast.into(), before, ..Default::default() }
    }
    fn on(s: &str) -> NaiveDate {
        date(s).unwrap()
    }

    #[test]
    fn holidays_fall_on_their_days() {
        for (n, y, d) in [("easter", 2027, "2027-03-28"), ("easter", 2024, "2024-03-31"), ("thanksgiving", 2027, "2027-11-25"), ("blackfriday", 2026, "2026-11-27"), ("cybermonday", 2026, "2026-11-30"), ("memorial", 2027, "2027-05-31"), ("labor", 2027, "2027-09-06"), ("mothers", 2027, "2027-05-09"), ("fathers", 2027, "2027-06-20"), ("presidents", 2027, "2027-02-15")] {
            assert_eq!(feast(n, y).unwrap(), on(d), "{n}");
        }
        assert!(FEASTS.iter().all(|f| feast(f.0, 2027).is_some()));
        assert_eq!(feast_after("christmas", 3, on("2026-12-23")).unwrap(), on("2027-12-22"));
        assert_eq!(feast_after("newyear", 2, on("2026-12-29")).unwrap(), on("2026-12-30"));
    }

    #[test]
    fn knows_when_it_goes_out_again() {
        assert_eq!(next(&news("2027-01-31", "month", "", 0), on("2027-01-31")), Some(on("2027-02-28")));
        assert_eq!(next(&news("2027-01-31", "month", "", 0), on("2027-03-01")), Some(on("2027-03-31")));
        assert_eq!(next(&news("2027-01-04", "week", "", 0), on("2027-01-20")), Some(on("2027-01-25")));
        assert_eq!(next(&news("2027-01-04", "", "", 0), on("2027-01-04")), None);
        assert_eq!(next(&news("2026-11-26", "year", "thanksgiving", 0), on("2026-11-26")), Some(on("2027-11-25")));
    }

    #[test]
    fn hears_who_wants_out() {
        let l = |subject: &str, text: &str| Letter { subject: subject.into(), text: text.into(), ..Default::default() };
        for (s, t) in [("unsubscribe", ""), ("Re: Big sale", "Unsubscribe\n\n> On Tue ..."), ("Re: x", "\nPlease stop.\n"), ("Re: x", "STOP!"), ("x", "please unsubscribe me")] {
            assert!(wants_out(&l(s, t)), "{s} {t}");
        }
        for (s, t) in [("Re: Big sale", "Can you stop by?"), ("Order", "Please don't stop selling these"), ("How do I unsubscribe my friend", "hi"), ("", "")] {
            assert!(!wants_out(&l(s, t)), "{s} {t}");
        }
        let people = ["ann@example.com".to_string(), "n@example.com".to_string()];
        let b = |who: &str, t: &str| bounced(&Letter { who: who.into(), text: t.into(), ..Default::default() }, &people);
        assert_eq!(b("mailer-daemon@example.com", "<ann@example.com>: 550 5.1.1 user unknown"), Some("ann@example.com".into()));
        assert_eq!(b("mailer-daemon@example.com", "<ann@example.com>: mailbox full, will try again"), None);
        assert_eq!(b("bob@example.com", "ann@example.com does not exist"), None);
    }

    #[test]
    fn reads_lists_of_any_shape() {
        for (l, m, n) in [("Ann Doe <ann@example.com>", "ann@example.com", "Ann Doe"), ("ann@example.com", "ann@example.com", ""), ("Ann,Doe,ann@example.com,yes", "ann@example.com", "Ann Doe"), ("ann@example.com\tAnn", "ann@example.com", "Ann"), ("Ann Doe ann@example.com", "ann@example.com", "Ann Doe")] {
            assert_eq!(one_of(l).unwrap(), (m.into(), n.into()), "{l}");
        }
        assert!(one_of("Email,Name").is_none() && one_of("").is_none());
    }

    #[test]
    fn who_left_stays_off() {
        let dir = tempfile::tempdir().unwrap();
        let d = Db::open(dir.path()).unwrap();
        assert!(d.person("Ann@Example.com", "Ann  Doe", "you").unwrap() && !d.person("ann@example.com", "", "shopify").unwrap());
        assert!(!d.person("nobody", "", "you").unwrap() && !d.person("x@marketplace.amazon.com", "", "you").unwrap());
        d.heard(&Letter { who: "ann@example.com".into(), text: "unsubscribe".into(), ..Default::default() }).unwrap();
        assert!(!d.people().unwrap()[0].gone.is_empty());
        d.person("ann@example.com", "Ann", "shopify").unwrap();
        assert!(!d.people().unwrap()[0].gone.is_empty() && d.news_to(&News::default(), "").unwrap().is_empty());
    }

    #[test]
    fn reminds_of_what_was_bought_long_ago() {
        use crate::orders::{Address, FromStore, Line};
        let dir = tempfile::tempdir().unwrap();
        let mut d = Db::open(dir.path()).unwrap();
        let o = |no: &str, mail: &str, thing: &str| FromStore { ext: no.into(), no: no.into(), mail: mail.into(), to: Address { name: "Ann".into(), ..Default::default() }, lines: vec![Line { ext: "x".into(), name: thing.into(), count: 1, ..Default::default() }], ..Default::default() };
        d.take_orders("shopify", &[o("1", "Ann@example.com", "Water filter"), o("2", "bob@example.com", "Water filter"), o("3", "ann@example.com", "Belt")]).unwrap();
        d.conn.execute("UPDATE orders SET status='shipped', shipped='2026-06-30 12:00:00'", []).unwrap();
        d.person("ann@example.com", "Ann", "you").unwrap();
        d.remember().unwrap();
        // By then the orders have no address any more.
        d.conn.execute("UPDATE orders SET mail=''", []).unwrap();
        let n = News { id: 7, after: 180, word: "filter".into(), ..Default::default() };
        let due = |d: &Db, day: &str| d.reminders(&n, on(day)).unwrap();
        assert!(due(&d, "2026-12-26").is_empty());
        assert_eq!(due(&d, "2026-12-27"), [("o1".to_string(), "ann@example.com".to_string(), "Ann".to_string(), "Water filter".to_string())]);
        assert!(due(&d, "2026-12-30").is_empty());
        d.conn.execute("INSERT INTO newsed VALUES(7,'o1','ann@example.com','','')", []).unwrap();
        assert!(due(&d, "2026-12-27").is_empty());
        d.leaves("ann@example.com").unwrap();
        assert_eq!(d.conn.query_row("SELECT COUNT(*) FROM bought", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    }

    #[test]
    fn every_email_says_who_sends_it_and_how_to_stop() {
        let n = News { subject: "Hello {first}\n".into(), body: "Hi {first}, {parts} {odd}".into(), ..Default::default() };
        let w = written(&n, "Ann {shop} Doe", "Parts & Co", "1 A St, Boise, ID 83702", "Belt", "");
        assert_eq!(w.subject, "Hello Ann");
        assert!(w.body.starts_with("Hi Ann, Belt {odd}\n\n--\nParts & Co\n1 A St, Boise, ID 83702\n") && w.body.ends_with("answer with the word unsubscribe."));
    }
}
