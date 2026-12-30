//! Videos that show how to put a part in, from YouTube.
//!
//! Without a key two things work: a button that opens YouTube's own search in the browser, and a pasted link, for which
//! YouTube's oEmbed address gives the title and the picture. With the seller's own free Google key the app finds some
//! by itself through the YouTube Data API. Nothing is ever read off YouTube's pages, and no video plays in the app.
//!
//! What YouTube's rules for that API ask for, and how it is kept here:
//! - What it says may be kept for 30 days at most. So it stands in a file of its own, `videos.db`, that no backup and no
//!   move to another computer takes along, and it is thrown away after 28 days and asked for again. The list itself
//!   only ever holds the ids of videos that a person picked or put away.
//! - 100 searches a day are free, and 10,000 of everything else (from its page about quota). By itself the app makes
//!   40 searches a day at most, and together with those that somebody asks for no more than 90.
//! - Titles and pictures are shown as they are, and it says that they are from YouTube.

use crate::db::{Db, Item};
use crate::orders::Order;
use crate::photos::{names, numbers};
use crate::web::{ask_within, encode, fetch, host, https, keys, stand_in, Answer};
use crate::{say, App, Out, St};
use anyhow::{bail, ensure, Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

/// `state` is "use" for the one that a person picked, and "no" for one that isn't wanted. Only ids, nothing else.
pub const TABLES: &str = "CREATE TABLE IF NOT EXISTS videos(item INTEGER NOT NULL, vid TEXT NOT NULL, state TEXT NOT NULL, PRIMARY KEY(item,vid));";

const KEY: &str = "youtube";
/// Days that something from YouTube is kept. It allows 30.
const KEEP: i64 = 28;
/// Searches in one day, of the 100 that are free: all of them, and those that the app makes by itself.
const MOST: u32 = 90;
const QUIET: u32 = 40;
/// How many are remembered for a part, so that there is another one when some are put away, and how many are shown.
const SPARE: usize = 6;
const SHOWN: usize = 3;

const FULL: &str = "Today’s free searches at YouTube are used up. It goes on tomorrow, and “Look on YouTube” still works.";
const BADKEY: &str = "Google doesn’t know this key. Copy it once more, all of it.";
const NOTON: &str = "The key is right, but YouTube isn’t switched on for it. Open the page of the YouTube Data API v3 at Google, press Enable, and try again in a few minutes.";
const TIED: &str = "Google only lets this key be used somewhere else. Open the key at Google, set “Application restrictions” to None, and allow the YouTube Data API v3.";
const AWAY: &str = "YouTube isn’t answering right now. Try again later.";

/// What went wrong the last time with the key. While it is about the key itself, nothing is asked by itself.
static WOE: Mutex<String> = Mutex::new(String::new());
/// One look at a time.
static ONE: Mutex<()> = Mutex::new(());

fn woe(set: Option<&str>) -> String {
    let mut w = WOE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(s) = set {
        *w = s.into();
    }
    w.clone()
}

/// The id of a video is always eleven letters, digits, dashes and underscores.
fn is_id(v: &str) -> bool {
    v.len() == 11 && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The short address, the one that goes to buyers.
pub fn link(vid: &str) -> String {
    format!("https://youtu.be/{vid}")
}

/// The id in a link that somebody pasted, in any of the ways that YouTube writes them.
fn id_in(link: &str) -> Option<String> {
    let t = link.trim();
    let t = if t.contains("://") { t.to_string() } else { format!("https://{t}") };
    let t = t.strip_prefix("http://").map_or(t.clone(), |r| format!("https://{r}"));
    let host = https(&t)?;
    let rest = t.split_once("://")?.1.split_once('/')?.1.split('#').next()?.to_string();
    let (path, asks) = rest.split_once('?').unwrap_or((&rest, ""));
    let first = |p: &str| p.split('/').next().unwrap_or("").to_string();
    let id = match host.as_str() {
        "youtu.be" => first(path),
        "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com" | "www.youtube-nocookie.com" => match path.split_once('/') {
            Some(("shorts" | "embed" | "live" | "v", id)) => first(id),
            _ if path.trim_end_matches('/') == "watch" => asks.split('&').find_map(|a| a.strip_prefix("v="))?.to_string(),
            _ => return None,
        },
        _ => return None,
    };
    is_id(&id).then_some(id)
}

/// The words of a name that say what it is. The brand, the numbers and words that say nothing are left out.
fn telling(s: &str, brand: &str) -> Vec<String> {
    const EMPTY: [&str; 22] = ["the", "and", "for", "with", "new", "genuine", "original", "oem", "part", "parts", "replacement", "replace", "kit", "set", "fits", "fit", "compatible", "assembly", "assy", "appliance", "pack", "used"];
    let brand = brand.to_lowercase();
    let mut out: Vec<String> = vec![];
    for w in s.to_lowercase().split(|c: char| !c.is_alphanumeric()) {
        if w.len() < 3 || w.bytes().any(|b| b.is_ascii_digit()) || EMPTY.contains(&w) || brand.split(' ').any(|b| b == w) {
            continue;
        }
        // Shelves and shelf are too much to ask for, but belts are a belt.
        let w = if w.len() > 3 && !w.ends_with("ss") { w.trim_end_matches('s') } else { w }.to_string();
        if !out.contains(&w) {
            out.push(w);
        }
    }
    out
}

/// A video as YouTube tells about it.
#[derive(Clone, Debug, Default, PartialEq)]
struct Video {
    vid: String,
    title: String,
    channel: String,
    about: String,
    secs: i64,
    /// Where its picture is.
    pic: String,
}

/// "PT1H2M3S" in seconds. A stream that isn't over has nothing there.
fn seconds(s: &str) -> i64 {
    let (mut all, mut n) = (0, 0i64);
    for c in s.chars() {
        match c {
            '0'..='9' => n = (n * 10 + i64::from(c as u8 - b'0')).min(1_000_000),
            'D' => (all, n) = (all + n * 86_400, 0),
            'H' => (all, n) = (all + n * 3600, 0),
            'M' => (all, n) = (all + n * 60, 0),
            'S' => (all, n) = (all + n, 0),
            _ => n = 0,
        }
    }
    all
}

/// How well a video fits, and the number of the part that it has, or nothing when it is only about the same kind of
/// part. None when it is neither, or isn't about putting something in.
fn fits(v: &Video, i: &Item) -> Option<(i64, String)> {
    let title = v.title.to_lowercase();
    let does = ["install", "replac", "how to", "repair", "fix", "chang", "remov"].iter().any(|w| title.contains(w));
    let (what, kind) = (telling(&i.name, &i.brand), telling(&i.kind, &i.brand));
    let heard = telling(&v.title, "");
    let has = |l: &[String]| l.iter().filter(|w| heard.contains(w)).count();
    // How much of the name it has, in tenths.
    let much = if what.is_empty() { 0 } else { has(&what) * 10 / what.len() };
    let mut score = much as i64 + i64::from(does) * 6;
    if !i.brand.is_empty() && names(&v.title, &i.brand) {
        score += 3;
    }
    for (n, no) in numbers(i).into_iter().enumerate() {
        let at = if names(&v.title, &no) { 200 } else if names(&v.about, &no) { 100 } else { continue };
        // The part's own number says more than one that it is also known by.
        return Some((score + at + if n == 0 { 50 } else { 0 }, no));
    }
    let same = !kind.is_empty() && has(&kind) == kind.len() || what.len() > 1 && much >= 7 || what.len() == 1 && kind.is_empty() && much == 10;
    (same && does).then_some((score, String::new()))
}

/// The ones that fit, the best first. What is just as good stays in YouTube's own order.
fn best(all: Vec<Video>, i: &Item) -> Vec<(Video, String)> {
    let mut good: Vec<(i64, Video, String)> = all.into_iter().filter(|v| v.secs > 0).filter_map(|v| fits(&v, i).map(|(s, no)| (s, v, no))).collect();
    good.sort_by_key(|g| -g.0);
    good.truncate(SPARE);
    good.into_iter().map(|(_, v, no)| (v, no)).collect()
}

/// What is typed into the search: by number first, and by name when no video has one of the numbers.
fn words(i: &Item) -> Vec<String> {
    let mut out = vec![];
    // A line between two words means either of them.
    let nos = numbers(i).into_iter().take(4).collect::<Vec<_>>().join("|");
    if !nos.is_empty() {
        out.push(format!("{} {nos} install|replace", i.brand));
    }
    let name = if i.name.split_whitespace().count() > 1 || i.kind.is_empty() { i.name.clone() } else { format!("{} {}", i.name, i.kind) };
    if !telling(&name, &i.brand).is_empty() {
        let brand = if name.to_lowercase().contains(&i.brand.to_lowercase()) { "" } else { i.brand.as_str() };
        out.push(format!("{brand} {name} install|replace"));
    }
    out.into_iter().map(|w| w.split_whitespace().collect::<Vec<_>>().join(" ")).collect()
}

/// The page that "Look on YouTube" opens in the browser.
fn page(i: &Item) -> String {
    let nos = numbers(i);
    let what = nos.first().map_or(i.name.as_str(), |n| n.as_str());
    let all = format!("{} {what} install", i.brand);
    format!("https://www.youtube.com/results?search_query={}", encode(&all.split_whitespace().collect::<Vec<_>>().join(" ")))
}

/// When this changes, what was found is about something else.
fn marked(i: &Item) -> String {
    [&i.brand, &i.name, &i.kind, &i.part_no, &i.alt, &i.replaces].map(|s| s.trim()).join("|")
}

fn clock() -> i64 {
    chrono::Utc::now().timestamp()
}

/// What YouTube told, for as long as it may be kept.
struct Kept(Connection);

impl Kept {
    fn open(dir: &Path) -> Result<Self> {
        let file = dir.join("videos.db");
        let make = || -> Result<Connection> {
            let c = Connection::open(&file)?;
            c.busy_timeout(Duration::from_secs(5))?;
            // What is thrown away is really gone from the file.
            c.execute_batch(
                "PRAGMA secure_delete=ON;
                 CREATE TABLE IF NOT EXISTS seen(vid TEXT PRIMARY KEY, at INTEGER NOT NULL, title TEXT NOT NULL, channel TEXT NOT NULL, secs INTEGER NOT NULL, pic BLOB NOT NULL);
                 CREATE TABLE IF NOT EXISTS looks(item INTEGER PRIMARY KEY, at INTEGER NOT NULL, mark TEXT NOT NULL);
                 CREATE TABLE IF NOT EXISTS found(item INTEGER NOT NULL, place INTEGER NOT NULL, vid TEXT NOT NULL, no TEXT NOT NULL, PRIMARY KEY(item,place));",
            )?;
            Ok(c)
        };
        // Nothing in it can't be asked for again.
        let c = make().or_else(|_| {
            let _ = std::fs::remove_file(&file);
            make()
        })?;
        let k = Kept(c);
        k.tidy(clock())?;
        Ok(k)
    }

    /// Throws away what is too old.
    fn tidy(&self, now: i64) -> Result<()> {
        let old = now - KEEP * 86_400;
        // A clock that was put right doesn't keep things for longer.
        self.0.execute("DELETE FROM seen WHERE at<?1 OR at>?2", params![old, now + 86_400])?;
        self.0.execute("DELETE FROM looks WHERE at<?1 OR at>?2", params![old, now + 86_400])?;
        self.0.execute("DELETE FROM found WHERE item NOT IN (SELECT item FROM looks)", [])?;
        Ok(())
    }

    fn keep(&self, v: &Video, pic: &[u8], at: i64) -> Result<()> {
        self.0.execute("INSERT OR REPLACE INTO seen(vid,at,title,channel,secs,pic) VALUES(?,?,?,?,?,?)", params![v.vid, at, v.title, v.channel, v.secs, pic])?;
        Ok(())
    }

    fn looked(&mut self, i: &Item, all: &[(Video, String)], at: i64) -> Result<()> {
        let t = self.0.transaction()?;
        t.execute("INSERT OR REPLACE INTO looks(item,at,mark) VALUES(?,?,?)", params![i.id, at, marked(i)])?;
        t.execute("DELETE FROM found WHERE item=?", [i.id])?;
        for (n, (v, no)) in all.iter().enumerate() {
            t.execute("INSERT INTO found(item,place,vid,no) VALUES(?,?,?,?)", params![i.id, n as i64, v.vid, no])?;
        }
        Ok(t.commit()?)
    }

    /// Whether this part was looked for already, as it is now.
    fn fresh(&self, i: &Item) -> Result<bool> {
        Ok(self.0.query_row("SELECT mark FROM looks WHERE item=?", [i.id], |r| r.get::<_, String>(0)).optional()?.is_some_and(|m| m == marked(i)))
    }

    fn found(&self, i: &Item) -> Result<Vec<(String, String)>> {
        if !self.fresh(i)? {
            return Ok(vec![]);
        }
        let mut q = self.0.prepare("SELECT vid,no FROM found WHERE item=? ORDER BY place")?;
        let v = q.query_map([i.id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    fn card(&self, vid: &str, no: &str, picked: bool) -> Result<Card> {
        use base64::Engine;
        let mut c = Card { vid: vid.into(), url: format!("https://www.youtube.com/watch?v={vid}"), no: no.into(), picked, ..Default::default() };
        if let Some((title, channel, secs, pic)) = self.0.query_row("SELECT title,channel,secs,pic FROM seen WHERE vid=?", [vid], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, Vec<u8>>(3)?))).optional()? {
            (c.title, c.channel, c.secs) = (title, channel, secs);
            if let Some(k) = kind_of(&pic) {
                c.pic = format!("data:image/{k};base64,{}", base64::engine::general_purpose::STANDARD.encode(&pic));
            }
        }
        Ok(c)
    }
}

/// Pictures stay exactly as YouTube gave them, so only what they are is looked at.
fn kind_of(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0xff, 0xd8, 0xff]) { Some("jpeg") } else if b.starts_with(b"\x89PNG") { Some("png") } else { None }
}

/// One video on the screen.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Card {
    vid: String,
    url: String,
    title: String,
    channel: String,
    secs: i64,
    pic: String,
    /// The number of this part that stands with the video, or nothing when it is about the same kind of part.
    no: String,
    picked: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Shown {
    list: Vec<Card>,
    /// Whether it was looked for already.
    looked: bool,
    /// Whether there is a key, so that it can be looked for.
    key: bool,
    /// YouTube's own search for this part, for the browser.
    search: String,
}

impl Db {
    /// The picked video of each part that has one.
    pub fn picked_videos(&self) -> Result<HashMap<i64, String>> {
        let mut q = self.conn.prepare("SELECT item,vid FROM videos WHERE state='use'")?;
        let v = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    pub fn fill_videos(&self, items: &mut [Item]) -> Result<()> {
        if items.is_empty() {
            return Ok(());
        }
        let mut all = self.picked_videos()?;
        for i in items {
            i.video = all.remove(&i.id).unwrap_or_default();
        }
        Ok(())
    }

    fn video_states(&self, item: i64) -> Result<HashMap<String, String>> {
        let mut q = self.conn.prepare("SELECT vid,state FROM videos WHERE item=?")?;
        let v = q.query_map([item], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    /// Picks a video, puts one away ("no"), or takes either back (""). A part has one picked video at most.
    fn video_is(&self, item: i64, vid: &str, state: &str) -> Result<()> {
        ensure!(is_id(vid) && matches!(state, "use" | "no" | ""), "That isn’t a video.");
        self.get(item)?.context("This item is gone.")?;
        if state == "use" {
            self.conn.execute("DELETE FROM videos WHERE item=? AND state='use'", [item])?;
        }
        self.conn.execute("DELETE FROM videos WHERE item=? AND vid=?", params![item, vid])?;
        if !state.is_empty() {
            self.conn.execute("INSERT INTO videos(item,vid,state) VALUES(?,?,?)", params![item, vid, state])?;
        }
        Ok(())
    }

    /// The picked videos for what is in an order, each once: what the part is called, and the link. Never one that was
    /// only found.
    pub fn how_to(&self, o: &Order) -> Result<Vec<(String, String)>> {
        let all = self.picked_videos()?;
        let mut out: Vec<(String, String)> = vec![];
        for (item, name) in o.lines.iter().flat_map(|l| std::iter::once((l.item, &l.name)).chain(l.inside.iter().map(|p| (p.item, &p.name)))) {
            if let Some(url) = all.get(&item).map(|v| link(v)).filter(|u| !out.iter().any(|x| x.1 == *u)) {
                out.push((name.clone(), url));
            }
        }
        Ok(out)
    }

    /// The lines for the shipping mail, when that is switched on. Words in braces mean something there.
    pub fn how_lines(&self, o: &Order) -> String {
        if self.number("videoMail", 0) != 1 {
            return String::new();
        }
        let all = self.how_to(o).unwrap_or_default();
        let one = all.len() == 1;
        all.into_iter().map(|(name, url)| if one { format!("How to install it: {url}") } else { format!("How to install it ({}): {url}", name.replace(['{', '}'], "")) }).collect::<Vec<_>>().join("\n")
    }

    /// The parts to look for next: by turns the one that sold most in 30 days and the newest one. Not those that have a
    /// picked video, no part number, or were looked for already.
    fn videos_wanted(&self, k: &Kept) -> Result<Vec<i64>> {
        let since = (chrono::Utc::now() - chrono::Duration::days(30)).format("%Y-%m-%d").to_string();
        let mut q = self.conn.prepare("SELECT l.item,SUM(l.count) FROM lines l JOIN orders o ON o.id=l.ord WHERE l.item<>0 AND o.store<>'sample' AND o.status<>'cancelled' AND o.placed>=? GROUP BY l.item")?;
        let sold: HashMap<i64, i64> = q.query_map([since], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        let mut new = vec![];
        for i in self.items()?.into_iter().filter(|i| i.deleted.is_none() && !i.sample && i.video.is_empty() && !numbers(i).is_empty()) {
            if !k.fresh(&i)? {
                new.push(i.id);
            }
        }
        new.sort_by_key(|id| -id);
        let mut most: Vec<i64> = new.iter().copied().filter(|id| sold.contains_key(id)).collect();
        most.sort_by_key(|id| -sold[id]);
        let (mut out, mut had) = (vec![], HashSet::new());
        for n in 0..new.len() {
            out.extend([most.get(n), new.get(n)].into_iter().flatten().filter(|id| had.insert(**id)));
        }
        Ok(out)
    }
}

/// The searches of today. YouTube's day ends at midnight in California, so that is the one that counts.
#[derive(Debug, Default, PartialEq)]
struct Spent {
    day: String,
    all: u32,
    alone: u32,
}

impl Spent {
    fn read(s: &str, today: &str) -> Self {
        let mut p = s.split(' ');
        let same = p.next() == Some(today);
        let mut n = || p.next().and_then(|n| n.parse().ok()).filter(|_| same).unwrap_or(0);
        Spent { day: today.into(), all: n(), alone: n() }
    }
    fn write(&self) -> String {
        format!("{} {} {}", self.day, self.all, self.alone)
    }
    fn full(&self, alone: bool) -> bool {
        self.all >= MOST || alone && self.alone >= QUIET
    }
}

fn today() -> String {
    (chrono::Utc::now() - chrono::Duration::hours(8)).format("%Y-%m-%d").to_string()
}

fn spent(s: &App) -> Result<Spent> {
    Ok(Spent::read(s.with(|d| d.settings())?.get("videoUsed").map_or("", |v| v), &today()))
}

fn key() -> Result<Option<String>> {
    Ok(keys::get(KEY)?.and_then(|k| k["key"].as_str().map(String::from)).filter(|k| !k.is_empty()))
}

/// What an answer that isn't a yes means, in words that help. Google gives its reasons in two places.
fn why(a: &Answer) -> &'static str {
    let v = a.json();
    let e = &v["error"];
    let reasons: Vec<&str> = ["errors", "details"].iter().flat_map(|k| e[*k].as_array().into_iter().flatten()).filter_map(|x| x["reason"].as_str()).collect();
    let is = |all: &[&str]| reasons.iter().any(|r| all.contains(r));
    if a.status == 429 || is(&["quotaExceeded", "dailyLimitExceeded", "rateLimitExceeded", "userRateLimitExceeded", "RATE_LIMIT_EXCEEDED"]) {
        FULL
    } else if is(&["accessNotConfigured", "SERVICE_DISABLED"]) {
        NOTON
    } else if is(&["ipRefererBlocked", "API_KEY_SERVICE_BLOCKED", "API_KEY_HTTP_REFERRER_BLOCKED", "API_KEY_IP_ADDRESS_BLOCKED", "API_KEY_ANDROID_APP_BLOCKED", "API_KEY_IOS_APP_BLOCKED"]) {
        TIED
    } else if is(&["keyInvalid", "keyExpired", "API_KEY_INVALID"]) || a.status == 400 && e["message"].as_str().is_some_and(|m| m.contains("API key")) || a.status == 401 {
        BADKEY
    } else {
        AWAY
    }
}

/// One question to the API. The key goes in a header, where no address that is written down anywhere can hold it.
fn api(base: &str, key: &str, what: &str) -> Result<Value> {
    let a = ask_within("YouTube", "GET", &format!("{base}/{what}"), &[("X-Goog-Api-Key", key)], None, 20)?;
    if !a.ok() {
        bail!(why(&a));
    }
    Ok(a.json())
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").trim().to_string()
}

/// Searches: one of the 100 that are free each day.
fn search(base: &str, key: &str, words: &str) -> Result<Vec<String>> {
    let v = api(base, key, &format!("search?part=snippet&type=video&maxResults=15&safeSearch=strict&relevanceLanguage=en&q={}", encode(words)))?;
    Ok(v["items"].as_array().into_iter().flatten().map(|i| text(&i["id"]["videoId"])).filter(|v| is_id(v)).collect())
}

/// All about up to 50 videos: one of the 10,000 that are free each day. A search cuts the words under a video short and
/// doesn't say how long it is. What nobody can watch any more isn't in the answer.
fn about(base: &str, key: &str, ids: &[String]) -> Result<Vec<Video>> {
    if ids.is_empty() {
        return Ok(vec![]);
    }
    let v = api(base, key, &format!("videos?part=snippet,contentDetails&id={}", ids[..ids.len().min(50)].join(",")))?;
    let mut all: Vec<Video> = v["items"].as_array().into_iter().flatten().map(|i| {
        let s = &i["snippet"];
        Video { vid: text(&i["id"]), title: text(&s["title"]), channel: text(&s["channelTitle"]), about: text(&s["description"]), secs: seconds(i["contentDetails"]["duration"].as_str().unwrap_or("")), pic: ["medium", "high", "default"].iter().map(|k| text(&s["thumbnails"][*k]["url"])).find(|u| !u.is_empty()).unwrap_or_default() }
    }).filter(|v| is_id(&v.vid) && !v.title.is_empty()).collect();
    // In the order of the search.
    all.sort_by_key(|v| ids.iter().position(|i| *i == v.vid));
    Ok(all)
}

/// The title and the picture of a video whose link is known, which YouTube gives without a key.
fn told(base: &str, vid: &str) -> Result<Video> {
    let a = ask_within("YouTube", "GET", &format!("{base}/oembed?format=json&url={}", encode(&format!("https://www.youtube.com/watch?v={vid}"))), &[], None, 20)?;
    match a.status {
        400 | 404 => bail!("YouTube has no video at that link."),
        // It is there, but its owner doesn't let others show anything of it.
        401 | 403 => return Ok(Video { vid: vid.into(), ..Default::default() }),
        _ if !a.ok() => bail!(AWAY),
        _ => {}
    }
    let v = a.json();
    Ok(Video { vid: vid.into(), title: text(&v["title"]), channel: text(&v["author_name"]), pic: text(&v["thumbnail_url"]), ..Default::default() })
}

/// The picture of a video, from YouTube's own address for them and nowhere else.
fn picture(url: &str) -> Vec<u8> {
    let theirs = |u: &str| stand_in(u) || https(u).is_some_and(|h| h.ends_with(".ytimg.com"));
    if !theirs(url) {
        return vec![];
    }
    fetch(url, 400_000, &theirs).map(|p| p.1).ok().filter(|b| kind_of(b).is_some()).unwrap_or_default()
}

fn api_at() -> String {
    host(KEY, "https://www.googleapis.com/youtube/v3")
}

fn site_at() -> String {
    host(KEY, "https://www.youtube.com")
}

/// Everything that is known about a part's videos, without asking anybody.
pub fn show(s: &App, id: i64) -> Result<Shown> {
    let (i, states) = s.with(|d| Ok((d.get(id)?.context("This item is gone.")?, d.video_states(id)?)))?;
    let k = Kept::open(&s.dir)?;
    let found = k.found(&i)?;
    let no = |vid: &str| found.iter().find(|f| f.0 == vid).map_or("", |f| f.1.as_str());
    let mut list = vec![];
    if !i.video.is_empty() {
        list.push(k.card(&i.video, no(&i.video), true)?);
    }
    for (vid, no) in found.iter().filter(|f| !states.contains_key(&f.0)) {
        if list.len() < SHOWN {
            list.push(k.card(vid, no, false)?);
        }
    }
    Ok(Shown { list, looked: k.fresh(&i)?, key: key().is_ok_and(|k| k.is_some()), search: page(&i) })
}

/// Looks for one part. By itself only while there is something left of the day.
fn find(s: &App, id: i64, alone: bool) -> Result<()> {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let key = key()?.context("Add your free Google key first, under Settings, Products.")?;
    let i = s.with(|d| d.get(id))?.context("This item is gone.")?;
    let asks = words(&i);
    ensure!(!asks.is_empty(), "Fill in the part number first, or a longer name.");
    let r = (|| -> Result<Vec<(Video, String)>> {
        let mut all: Vec<Video> = vec![];
        for w in &asks {
            let mut n = spent(s)?;
            if n.full(alone) {
                // What the first search brought still counts.
                if !all.is_empty() {
                    break;
                }
                bail!(FULL);
            }
            (n.all, n.alone) = (n.all + 1, n.alone + u32::from(alone));
            s.with(|d| d.set("videoUsed", &n.write()))?;
            let got = search(&api_at(), &key, w).inspect_err(|e| {
                // It never got there, so it doesn't count.
                if e.to_string().starts_with("Couldn't reach") {
                    let _ = s.with(|d| d.set("videoUsed", &Spent { day: n.day.clone(), all: n.all - 1, alone: n.alone - u32::from(alone) }.write()));
                }
            })?;
            let ids: Vec<String> = got.into_iter().filter(|v| !all.iter().any(|x| x.vid == *v)).collect();
            all.extend(about(&api_at(), &key, &ids)?);
            // One that has the number is all that is needed. The second search is for the others.
            if all.iter().any(|v| fits(v, &i).is_some_and(|f| !f.1.is_empty())) {
                break;
            }
        }
        Ok(best(all, &i))
    })();
    let good = match r {
        Ok(g) => g,
        Err(e) => {
            let why = e.to_string();
            if why == FULL {
                s.with(|d| d.set("videoUsed", &Spent { day: today(), all: MOST, alone: QUIET }.write()))?;
            }
            woe(Some(&why));
            return Err(e);
        }
    };
    woe(Some(""));
    let mut k = Kept::open(&s.dir)?;
    for (v, _) in &good {
        k.keep(v, &picture(&v.pic), clock())?;
    }
    k.looked(&i, &good, clock())
}

/// Gets the title and the picture of a picked video again once they are gone. With a key it hears how long it is, too.
fn again(s: &App, vid: &str) -> Result<()> {
    let by_key = key().ok().flatten().and_then(|k| about(&api_at(), &k, &[vid.to_string()]).ok()?.pop());
    let v = by_key.map_or_else(|| told(&site_at(), vid), Ok)?;
    Kept::open(&s.dir)?.keep(&v, &picture(&v.pic), clock())
}

#[tauri::command(async)]
pub fn videos_now(s: St, id: i64) -> Out<Shown> {
    say(show(&s, id))
}

/// Looks for some because somebody pressed the button.
#[tauri::command(async)]
pub fn video_find(s: St, id: i64) -> Out<Shown> {
    say(find(&s, id, false).and_then(|()| show(&s, id)))
}

/// The picked one has no title at the moment, so that is asked for.
#[tauri::command(async)]
pub fn video_again(s: St, id: i64) -> Out<Shown> {
    say((|| {
        let vid = s.with(|d| Ok(d.get(id)?.context("This item is gone.")?.video))?;
        ensure!(is_id(&vid), "This part has no video.");
        again(&s, &vid)?;
        show(&s, id)
    })())
}

/// "use" picks it, "no" puts it away, and "" takes that back.
#[tauri::command(async)]
pub fn video_set(app: AppHandle, s: St, id: i64, vid: String, state: String) -> Out<Shown> {
    say(s.with(|d| d.video_is(id, &vid, &state)))?;
    let _ = app.emit("items", ());
    say(show(&s, id))
}

/// A link that somebody pasted. It has to lead to a video, and then it is the picked one.
#[tauri::command(async)]
pub fn video_add(app: AppHandle, s: St, id: i64, link: String) -> Out<Shown> {
    say((|| {
        let vid = id_in(&link).context("That isn’t a link to a video on YouTube. Press Share under the video there, and copy the link.")?;
        let v = told(&site_at(), &vid)?;
        s.with(|d| d.video_is(id, &vid, "use"))?;
        Kept::open(&s.dir)?.keep(&v, &picture(&v.pic), clock())?;
        let _ = app.emit("items", ());
        show(&s, id)
    })())
}

/// Opens a video in the browser, or YouTube's search for the part when no video is named.
#[tauri::command(async)]
pub fn video_open(s: St, id: i64, vid: String) -> Out<()> {
    if vid.is_empty() {
        let i = say(s.with(|d| d.get(id)?.context("This item is gone.")))?;
        return crate::browse(&page(&i));
    }
    say(is_id(&vid).then_some(()).context("That isn’t a video."))?;
    crate::browse(&format!("https://www.youtube.com/watch?v={vid}"))
}

#[derive(Serialize)]
pub struct State {
    linked: bool,
    used: u32,
    most: u32,
    woe: String,
}

/// How it stands with the key, for the settings. The key itself stays in the password store.
#[tauri::command(async)]
pub fn video_state(s: St) -> Out<State> {
    say((|| Ok(State { linked: key()?.is_some(), used: spent(&s)?.all, most: MOST, woe: woe(None) }))())
}

/// Tries the key with the smallest question there is, and keeps it when Google takes it. Nothing takes it away again.
#[tauri::command(async)]
pub fn video_link(s: St, key: String) -> Out<State> {
    let key = key.trim().to_string();
    say((|| {
        ensure!(key.len() >= 20 && key.len() < 300 && key.bytes().all(|b| b.is_ascii_graphic()), BADKEY);
        api(&api_at(), &key, "videos?part=id&id=aaaaaaaaaaa")?;
        // Another key may have its own free searches.
        s.with(|d| d.set("videoUsed", ""))?;
        keys::put(KEY, &json!({ "key": key }))
    })())?;
    woe(Some(""));
    video_state(s)
}

#[tauri::command(async)]
pub fn video_unlink(s: St) -> Out<State> {
    say(keys::clear(KEY))?;
    woe(Some(""));
    video_state(s)
}

/// Finds videos quietly for as long as the app runs, one part a minute.
pub fn work(app: &AppHandle) {
    let s = app.state::<App>();
    let real = host("", "").is_empty();
    let minute = Duration::from_secs(if real { 60 } else { 3 });
    let mut todo = VecDeque::new();
    let mut rest = 0;
    loop {
        // Once an hour is enough to throw old things away, and to see whether there is a key by now.
        let old = rest == 0 && s.dir.join("videos.db").exists();
        if old {
            let _ = Kept::open(&s.dir);
        }
        std::thread::sleep(minute);
        rest = (rest + 1) % 60;
        let set = s.with(|d| d.settings()).unwrap_or_default();
        let off = |k: &str| set.get(k).is_some_and(|v| v == "0");
        let stuck = woe(None);
        if crate::resting() || off("videos") || set.get("mockup").is_some_and(|m| m == "1") || [BADKEY, NOTON, TIED].contains(&stuck.as_str()) || !spent(&s).is_ok_and(|n| !n.full(true)) || !key().is_ok_and(|k| k.is_some()) {
            todo.clear();
            continue;
        }
        if todo.is_empty() {
            // Going through thousands of parts takes a moment, so a list without anything in it isn't made each minute.
            if real && rest % 10 != 1 {
                continue;
            }
            todo = Kept::open(&s.dir).and_then(|k| s.with(|d| d.videos_wanted(&k))).unwrap_or_default().into_iter().take(QUIET as usize).collect();
        }
        let Some(id) = todo.pop_front() else { continue };
        let still = Kept::open(&s.dir).and_then(|k| Ok(s.with(|d| d.get(id))?.map(|i| Ok::<bool, anyhow::Error>(i.deleted.is_none() && i.video.is_empty() && !k.fresh(&i)?)))).ok().flatten().is_some_and(|r| r.unwrap_or(false));
        if still && find(&s, id, true).is_ok() {
            let _ = app.emit("videos", id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orders::Line;
    use crate::shelf::Inside;
    use std::io::{Read, Write};
    use std::sync::Arc;

    fn part() -> Item {
        Item { id: 7, name: "Refrigerator Door Shelf Bin".into(), brand: "Whirlpool".into(), kind: "Door bin".into(), part_no: "WPW10321304".into(), alt: "AP6019471, PS11752778".into(), replaces: "2171046".into(), ..Default::default() }
    }

    fn video(vid: &str, title: &str, about: &str) -> Video {
        Video { vid: format!("{vid:_<11}"), title: title.into(), about: about.into(), channel: "Example Channel".into(), secs: 95, pic: String::new() }
    }

    type Asked = Arc<Mutex<Vec<(String, String)>>>;
    /// A pretend YouTube. It writes down what it was asked, with the key that came along.
    fn youtube(say: impl Fn(&str, &str) -> (u16, Value) + Send + 'static) -> (String, Asked) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let (at, asked) = (format!("http://{}", l.local_addr().unwrap()), Asked::default());
        let kept = asked.clone();
        std::thread::spawn(move || {
            for c in l.incoming() {
                let mut c = c.unwrap();
                let (mut b, mut one) = (vec![], [0u8; 1]);
                while !b.ends_with(b"\r\n\r\n") && c.read(&mut one).unwrap_or(0) == 1 {
                    b.push(one[0]);
                }
                let head = String::from_utf8_lossy(&b).to_string();
                let path = head.split(' ').nth(1).unwrap_or("").to_string();
                let key = head.lines().find_map(|l| l.to_lowercase().starts_with("x-goog-api-key:").then(|| l.split_once(':').unwrap().1.trim().to_string())).unwrap_or_default();
                kept.lock().unwrap().push((path.clone(), key.clone()));
                let (code, v) = say(&path, &key);
                let v = v.to_string();
                let _ = write!(c, "HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{v}", v.len());
            }
        });
        (at, asked)
    }

    fn no(code: u16, reason: &str, detail: &str, message: &str) -> (u16, Value) {
        (code, json!({ "error": { "code": code, "message": message, "errors": [{ "message": message, "domain": "x", "reason": reason }], "details": [{ "@type": "type.googleapis.com/google.rpc.ErrorInfo", "reason": detail }] } }))
    }

    #[test]
    fn links_in_every_shape() {
        for l in ["https://www.youtube.com/watch?v=aB3_-x9ZkQ1", "youtu.be/aB3_-x9ZkQ1?si=abc", "http://m.youtube.com/watch?app=desktop&v=aB3_-x9ZkQ1&t=12s", " https://youtube.com/shorts/aB3_-x9ZkQ1 ", "https://www.youtube.com/embed/aB3_-x9ZkQ1?rel=0", "https://www.youtube.com/live/aB3_-x9ZkQ1#a"] {
            assert_eq!(id_in(l).as_deref(), Some("aB3_-x9ZkQ1"), "{l}");
        }
        for l in ["", "aB3_-x9ZkQ1", "https://www.youtube.com/", "https://www.youtube.com/watch?v=short", "https://www.youtube.com/@somebody", "https://youtube.com.evil.com/watch?v=aB3_-x9ZkQ1", "https://evil.com/youtu.be/aB3_-x9ZkQ1", "https://user@youtu.be/aB3_-x9ZkQ1", "https://www.youtube.com/watch?v=aB3_-x9Zk<>", "javascript:alert(1)"] {
            assert_eq!(id_in(l), None, "{l}");
        }
        assert_eq!((seconds("PT4M12S"), seconds("PT1H0M5S"), seconds("P1DT1S"), seconds("P0D"), seconds("")), (252, 3605, 86_401, 0, 0));
    }

    #[test]
    fn the_exact_number_comes_first_and_nothing_else_is_called_sure() {
        let all = vec![
            video("other", "How to replace a Samsung ice maker", "Part DA97-07603B"),
            video("kind", "How to install a door shelf bin in your refrigerator", "Works for many models."),
            video("near", "Whirlpool door shelf bin WPW10321305 install", "Not W10321305A either"),
            video("under", "Fixing a loose bin", "You need part W10321304 for this."),
            video("older", "Door bin 2171046 replacement", ""),
            video("title", "Whirlpool Refrigerator Door Bin Replacement #WPW10321304", ""),
            video("review", "My fridge door bin", "nice"),
            Video { secs: 0, ..video("live", "WPW10321304 live now", "") },
        ];
        let got: Vec<(String, String)> = best(all, &part()).into_iter().map(|(v, no)| (v.vid.trim_end_matches('_').into(), no)).collect();
        // The one with a number that is off by one is only about the same kind of part.
        assert_eq!(got.iter().map(|g| (g.0.as_str(), g.1.as_str())).collect::<Vec<_>>(), [("title", "WPW10321304"), ("older", "2171046"), ("under", "W10321304"), ("kind", ""), ("near", "")]);
        // A bare number without a name only takes what has it.
        let bare = Item { part_no: "279838".into(), ..Default::default() };
        assert_eq!(best(vec![video("a", "How to install anything", "2798381"), video("b", "Dryer element", "279838")], &bare).len(), 1);
    }

    #[test]
    fn searches_by_number_then_by_name() {
        assert_eq!(words(&part()), ["Whirlpool WPW10321304|W10321304|AP6019471|PS11752778 install|replace", "Whirlpool Refrigerator Door Shelf Bin install|replace"]);
        assert_eq!(words(&Item { name: "Pump".into(), kind: "Drain pump".into(), part_no: "x".into(), ..Default::default() }), ["Pump Drain pump install|replace"]);
        assert!(words(&Item { name: "New kit".into(), ..Default::default() }).is_empty());
        assert_eq!(page(&part()), "https://www.youtube.com/results?search_query=Whirlpool%20WPW10321304%20install");
        assert_eq!(page(&Item { name: "Knob & dial".into(), ..Default::default() }), "https://www.youtube.com/results?search_query=Knob%20%26%20dial%20install");
    }

    #[test]
    fn asks_as_youtube_wants_it() {
        let (at, asked) = youtube(|path, _| {
            if path.starts_with("/search") {
                (200, json!({ "items": [{ "id": { "kind": "youtube#video", "videoId": "bbbbbbbbbbb" } }, { "id": { "videoId": "aaaaaaaaaaa" } }, { "id": { "channelId": "x" } }] }))
            } else {
                let one = |id: &str, t: &str| json!({ "id": id, "snippet": { "title": t, "channelTitle": "C", "description": "D", "thumbnails": { "medium": { "url": "https://i.ytimg.com/vi/x/mqdefault.jpg" } } }, "contentDetails": { "duration": "PT2M" } });
                (200, json!({ "items": [one("aaaaaaaaaaa", "A"), one("bbbbbbbbbbb", "B")] }))
            }
        });
        let ids = search(&at, "secret-key", "a|b c").unwrap();
        assert_eq!(ids, ["bbbbbbbbbbb", "aaaaaaaaaaa"]);
        let all = about(&at, "secret-key", &ids).unwrap();
        // In the order of the search, whatever order they came back in.
        assert_eq!(all.iter().map(|v| (v.title.as_str(), v.secs)).collect::<Vec<_>>(), [("B", 120), ("A", 120)]);
        let log = asked.lock().unwrap().clone();
        assert!(log[0].0.contains("type=video") && log[0].0.contains("q=a%7Cb%20c") && log[1].0.contains("id=bbbbbbbbbbb,aaaaaaaaaaa"));
        assert!(log.iter().all(|l| l.1 == "secret-key" && !l.0.contains("secret-key")));
        assert!(about(&at, "k", &[]).unwrap().is_empty());
        assert_eq!(asked.lock().unwrap().len(), 2);
        // Pictures come from YouTube's own address only.
        assert!(picture("https://example.com/a.jpg").is_empty() && picture("https://ytimg.com.example.com/a.jpg").is_empty());
    }

    #[test]
    fn says_what_is_wrong_with_the_key() {
        let (at, _) = youtube(|_, key| match key {
            "used" => no(403, "quotaExceeded", "", "The request cannot be completed because you have exceeded your quota."),
            "fast" => no(429, "rateLimitExceeded", "RATE_LIMIT_EXCEEDED", "Too fast"),
            "wrong" => no(400, "badRequest", "API_KEY_INVALID", "API key not valid. Please pass a valid API key."),
            "off" => no(403, "accessNotConfigured", "SERVICE_DISABLED", "YouTube Data API v3 has not been used in project 1 before or it is disabled."),
            "tied" => no(403, "ipRefererBlocked", "API_KEY_HTTP_REFERRER_BLOCKED", "Requests from referer <empty> are blocked."),
            "odd" => no(400, "invalidParameter", "", "No"),
            "down" => (503, json!("<html>")),
            _ => (200, json!({ "items": [] })),
        });
        for (key, want) in [("used", FULL), ("fast", FULL), ("wrong", BADKEY), ("off", NOTON), ("tied", TIED), ("odd", AWAY), ("down", AWAY)] {
            let e = search(&at, key, "x").unwrap_err().to_string();
            assert_eq!(e, want, "{key}");
        }
        // Nothing found is no trouble.
        assert!(search(&at, "good", "x").unwrap().is_empty());
        assert!(best(vec![], &part()).is_empty());
    }

    #[test]
    fn a_link_needs_no_key() {
        let (at, asked) = youtube(|path, _| {
            assert!(path.starts_with("/oembed?format=json&url=https%3A%2F%2Fwww.youtube.com%2Fwatch%3Fv%3D"));
            match path {
                p if p.ends_with("gone_______") => (404, json!("Not Found")),
                p if p.ends_with("shut_______") => (401, json!("Unauthorized")),
                p if p.ends_with("down_______") => (500, json!("")),
                _ => (200, json!({ "title": "Door bin", "author_name": "C", "thumbnail_url": "https://i.ytimg.com/vi/x/hqdefault.jpg" })),
            }
        });
        let v = told(&at, "aaaaaaaaaaa").unwrap();
        assert_eq!((v.title.as_str(), v.channel.as_str(), v.secs), ("Door bin", "C", 0));
        assert!(told(&at, "gone_______").unwrap_err().to_string().contains("no video"));
        assert_eq!(told(&at, "shut_______").unwrap().title, "");
        assert_eq!(told(&at, "down_______").unwrap_err().to_string(), AWAY);
        assert!(asked.lock().unwrap().iter().all(|a| a.1.is_empty()));
    }

    #[test]
    fn nothing_from_youtube_is_kept_for_longer_than_it_may_be() {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        let i = d.add(Item { id: 0, ..part() }, "Added").unwrap();
        let mut k = Kept::open(t.path()).unwrap();
        let v = video("title", "Door Bin WPW10321304", "");
        k.keep(&v, b"\x89PNG....", clock()).unwrap();
        k.looked(&i, &[(v.clone(), "WPW10321304".into())], clock()).unwrap();
        assert!(k.fresh(&i).unwrap());
        let c = k.card(&v.vid, "", false).unwrap();
        assert_eq!((c.title.as_str(), c.secs, c.pic.starts_with("data:image/png;base64,")), ("Door Bin WPW10321304", 95, true));
        // Another number means another look.
        assert!(!k.fresh(&Item { part_no: "279838".into(), ..i.clone() }).unwrap());
        d.video_is(i.id, &v.vid, "use").unwrap();
        k.tidy(clock() + 27 * 86_400).unwrap();
        assert!(k.fresh(&i).unwrap());
        k.tidy(clock() + 29 * 86_400).unwrap();
        let left: i64 = k.0.query_row("SELECT (SELECT COUNT(*) FROM seen)+(SELECT COUNT(*) FROM looks)+(SELECT COUNT(*) FROM found)", [], |r| r.get(0)).unwrap();
        assert_eq!(left, 0);
        // Of the picked one the id is left, and the list itself never had more than that.
        assert_eq!(k.card(&v.vid, "", true).unwrap(), Card { vid: v.vid.clone(), url: format!("https://www.youtube.com/watch?v={}", v.vid), picked: true, ..Default::default() });
        let all: Vec<String> = d.conn.prepare("SELECT vid||'|'||state FROM videos").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        assert_eq!(all, [format!("{}|use", v.vid)]);
        assert_eq!(d.get(i.id).unwrap().unwrap().video, v.vid);
        // A broken file starts over.
        drop(k);
        std::fs::write(t.path().join("videos.db"), "not a list at all, but long enough to look like something").unwrap();
        assert!(!Kept::open(t.path()).unwrap().fresh(&i).unwrap());
    }

    #[test]
    fn one_is_picked_and_the_rest_can_be_put_away() {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        let i = d.add(part(), "Added").unwrap().id;
        d.video_is(i, "aaaaaaaaaaa", "use").unwrap();
        d.video_is(i, "bbbbbbbbbbb", "use").unwrap();
        d.video_is(i, "ccccccccccc", "no").unwrap();
        assert_eq!(d.items().unwrap()[0].video, "bbbbbbbbbbb");
        assert_eq!(d.video_states(i).unwrap().len(), 2);
        d.video_is(i, "bbbbbbbbbbb", "").unwrap();
        assert!(d.picked_videos().unwrap().is_empty());
        assert!(d.video_is(i, "short", "use").is_err() && d.video_is(99, "aaaaaaaaaaa", "use").is_err());
        // Saving the part from a screen never changes it.
        d.video_is(i, "aaaaaaaaaaa", "use").unwrap();
        let sent: Item = serde_json::from_value(json!({ "id": i, "name": "Bin", "video": "evilevilevi" })).unwrap();
        d.save(sent).unwrap();
        assert_eq!(d.get(i).unwrap().unwrap().video, "aaaaaaaaaaa");
    }

    #[test]
    fn buyers_only_get_picked_ones_and_only_when_it_is_switched_on() {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        let ids: Vec<i64> = (0..3).map(|n| d.add(Item { name: format!("Part {n}"), part_no: format!("AB100{n}"), ..Default::default() }, "Added").unwrap().id).collect();
        d.video_is(ids[0], "aaaaaaaaaaa", "use").unwrap();
        d.video_is(ids[1], "bbbbbbbbbbb", "no").unwrap();
        let mut k = Kept::open(t.path()).unwrap();
        k.looked(&d.get(ids[2]).unwrap().unwrap(), &[(video("found", "AB1002", ""), "AB1002".into())], clock()).unwrap();
        let line = |k: usize| Line { item: ids[k], name: format!("Part {k}"), count: 1, ..Default::default() };
        let mut o = Order { lines: vec![line(0), line(1), line(2), line(0)], ..Default::default() };
        assert_eq!(d.how_lines(&o), "");
        d.set("videoMail", "1").unwrap();
        assert_eq!(d.how_lines(&o), "How to install it: https://youtu.be/aaaaaaaaaaa");
        // The parts of a kit count as well, and with two it says which is which.
        d.video_is(ids[2], "ccccccccccc", "use").unwrap();
        o.lines = vec![Line { name: "Kit".into(), count: 1, inside: vec![Inside { item: ids[0], count: 1, name: "Pump {shop}".into(), ..Default::default() }, Inside { item: ids[2], count: 1, name: "Belt".into(), ..Default::default() }], ..Default::default() }];
        assert_eq!(d.how_lines(&o), "How to install it (Pump shop): https://youtu.be/aaaaaaaaaaa\nHow to install it (Belt): https://youtu.be/ccccccccccc");
        assert_eq!(d.how_lines(&Order::default()), "");
    }

    #[test]
    fn stays_well_inside_the_free_searches() {
        let s = Spent::read("2026-12-30 41 40", "2026-12-30");
        assert!(s.full(true) && !s.full(false));
        assert!(Spent::read("2026-12-30 90 3", "2026-12-30").full(false));
        assert_eq!(Spent::read("2026-12-29 90 40", "2026-12-30"), Spent { day: "2026-12-30".into(), ..Default::default() });
        assert_eq!(Spent::read("junk", "2026-12-30").write(), "2026-12-30 0 0");
        const { assert!(QUIET < MOST && MOST < 100 && KEEP < 30) };
    }

    #[test]
    fn what_sells_and_what_is_new_goes_first() {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        let ids: Vec<i64> = (0..6).map(|n| d.add(Item { name: format!("Part {n}"), part_no: if n == 5 { "knob".into() } else { format!("AB100{n}") }, ..Default::default() }, "Added").unwrap().id).collect();
        let line = |k: usize, count| Line { ext: format!("{k}"), sku: format!("AB100{k}"), name: format!("Part {k}"), count, ..Default::default() };
        let placed = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
        d.take_orders("shopify", &[crate::orders::FromStore { ext: "1".into(), no: "1".into(), placed, lines: vec![line(0, 1), line(1, 5)], ..Default::default() }]).unwrap();
        d.video_is(ids[3], "aaaaaaaaaaa", "use").unwrap();
        let mut k = Kept::open(t.path()).unwrap();
        // Most sold, newest, most sold, newest. The picked one and the one without a number are left out.
        assert_eq!(d.videos_wanted(&k).unwrap(), [ids[1], ids[4], ids[0], ids[2]]);
        k.looked(&d.get(ids[1]).unwrap().unwrap(), &[], clock()).unwrap();
        assert_eq!(d.videos_wanted(&k).unwrap(), [ids[0], ids[4], ids[2]]);
    }
}
