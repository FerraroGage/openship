//! The shop's own inbox: what came in the last month, beside the order it is about, and the answers. Off until somebody
//! switches it on. It reads with the password that the emails go out with, every two minutes, and keeps only the words.
//! Files that came along stay on the mail server until somebody asks for them, and nothing in a letter is ever opened,
//! followed or run by itself.

use crate::db::{now, Db, MOCKUP};
use crate::imap::Imap;
use crate::mail::{post, Post, Words};
use crate::web::keys;
use crate::{say, App, Out, St};
use anyhow::{anyhow, ensure, Context, Result};
use mail_parser::MessageParser;
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use serde_json::json;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

pub const TABLES: &str = "CREATE TABLE IF NOT EXISTS letters(
   id INTEGER PRIMARY KEY, valid INTEGER NOT NULL, uid INTEGER NOT NULL, mid TEXT NOT NULL, refs TEXT NOT NULL, who TEXT NOT NULL, name TEXT NOT NULL,
   subject TEXT NOT NULL, at TEXT NOT NULL, text TEXT NOT NULL, files TEXT NOT NULL DEFAULT '[]', seen INTEGER NOT NULL, answered INTEGER NOT NULL, out INTEGER NOT NULL DEFAULT 0, ord INTEGER);
 CREATE INDEX IF NOT EXISTS letters_uid ON letters(valid,uid);";

/// How far back it looks, in days, and how many letters it keeps at most.
const DAYS: i64 = 30;
const MANY: usize = 500;
/// Of each letter it fetches this much at first. The words come before the files, so they are in it.
const START: usize = 150_000;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Letter {
    pub id: i64,
    pub who: String,
    pub name: String,
    pub subject: String,
    pub at: String,
    pub text: String,
    /// The names of the files that came along.
    pub files: Vec<String>,
    pub seen: bool,
    pub answered: bool,
    /// One that the shop sent.
    pub out: bool,
    /// The order it is about, or 0.
    pub order: i64,
    #[serde(skip)]
    pub uid: u32,
    #[serde(skip)]
    pub mid: String,
    #[serde(skip)]
    pub refs: String,
}

static WOE: Mutex<String> = Mutex::new(String::new());
/// One round, or one change on the server, at a time.
static ONE: Mutex<()> = Mutex::new(());

/// Where a provider lets one read, by where it lets one send.
fn reads(smtp: &str) -> String {
    match smtp.split_once('.') {
        Some((a, rest)) if a.starts_with("smtp") => format!("imap.{rest}"),
        _ => smtp.into(),
    }
}

fn open(p: &Post) -> Result<Imap> {
    let host = if p.read_host.is_empty() { reads(&p.host) } else { p.read_host.clone() };
    Imap::open(&host, if p.read_port == 0 { 993 } else { p.read_port }, &p.user, &p.pass)
}

/// What came along with a letter. Phones put photos between the words, and those count too. What has neither a name nor
/// says that it is a file is part of how a page looks.
fn files_of<'a>(m: &'a mail_parser::Message<'_>) -> impl Iterator<Item = mail_parser::MessagePart<'a>> + use<'a> {
    m.parts().filter(|p| !p.is_multipart() && (p.is_attachment() || !p.is_text() && p.attachment_name().is_some()))
}

/// Turns the bytes of a letter into what is shown of it.
fn read(raw: &[u8]) -> Option<Letter> {
    let m = MessageParser::default().parse(raw)?;
    let from = m.from().and_then(|f| f.first())?;
    let to = m.reply_to().and_then(|f| f.first()).and_then(|f| f.address()).filter(|a| a.contains('@'));
    let who = to.or(from.address())?.trim().to_lowercase();
    let line = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(300).collect::<String>();
    let text = m.body_text(0).unwrap_or_default();
    // Mail made of a page often comes with dozens of empty lines.
    let mut words = String::new();
    let mut empty = 0;
    for l in text.lines().map(str::trim_end) {
        empty = if l.trim().is_empty() { empty + 1 } else { 0 };
        if empty < 2 {
            words += l;
            words.push('\n');
        }
    }
    let at = m.date().and_then(|d| chrono::DateTime::from_timestamp(d.to_timestamp(), 0)).unwrap_or_else(chrono::Utc::now);
    // Nobody writes from tomorrow.
    let at = at.min(chrono::Utc::now()).with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M:%S").to_string();
    let mid = m.message_id().unwrap_or("").to_string();
    let refs = m.references().map(|r| r.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" ")).unwrap_or_default();
    Some(Letter {
        who,
        name: line(from.name().unwrap_or("")),
        subject: line(m.subject().unwrap_or("")),
        at,
        text: words.trim().chars().take(20_000).collect(),
        files: files_of(&m).map(|f| line(f.attachment_name().unwrap_or("A file"))).take(30).collect(),
        mid: mid.chars().take(500).collect(),
        refs: refs.chars().rev().take(2000).collect::<String>().chars().rev().collect(),
        ..Default::default()
    })
}

/// A number stands in a text by itself, and not inside a longer one.
fn holds(text: &str, no: &str) -> bool {
    let no = no.trim_start_matches('#');
    if no.chars().filter(char::is_ascii_digit).count() < 3 {
        return false;
    }
    let free = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    text.match_indices(no).any(|(a, _)| free(text[..a].chars().next_back()) && free(text[a + no.len()..].chars().next()))
}

impl Db {
    /// The order a letter is about: one of that buyer's, or the one whose number stands in it.
    fn order_of(&self, l: &Letter) -> Result<Option<i64>> {
        let mut q = self.conn.prepare("SELECT id,no,lower(mail) FROM orders WHERE joined=0 ORDER BY placed DESC, id DESC LIMIT 5000")?;
        let all: Vec<(i64, String, String)> = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
        let theirs: Vec<_> = all.iter().filter(|o| !o.2.is_empty() && o.2 == l.who).collect();
        let named = |o: &&(i64, String, String)| holds(&l.subject, &o.1) || holds(&l.text, &o.1);
        Ok(theirs.iter().copied().find(named).or(theirs.first().copied()).or_else(|| {
            // From another address only the subject counts, and only when it can't be two.
            let mut by = all.iter().filter(|o| holds(&l.subject, &o.1));
            by.next().filter(|_| by.next().is_none())
        }).map(|o| o.0))
    }

    fn letter_in(&self, valid: u32, l: &Letter) -> Result<i64> {
        let ord = if l.order > 0 { Some(l.order) } else { self.order_of(l)? };
        self.conn.execute("INSERT INTO letters(valid,uid,mid,refs,who,name,subject,at,text,files,seen,answered,out,ord) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)",
            params![valid, l.uid, l.mid, l.refs, l.who, l.name, l.subject, l.at, l.text, serde_json::to_string(&l.files)?, l.seen, l.answered, l.out, ord])?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Every letter there is, the newest first, with only the start of its words.
    pub fn letters(&self, whole: bool) -> Result<Vec<Letter>> {
        let mut q = self.conn.prepare(&format!("SELECT id,uid,mid,refs,who,name,subject,at,{},files,seen,answered,out,ord FROM letters ORDER BY at DESC,id DESC", if whole { "text" } else { "substr(text,1,200)" }))?;
        let v = q.query_map([], |r| Ok(Letter { id: r.get(0)?, uid: r.get(1)?, mid: r.get(2)?, refs: r.get(3)?, who: r.get(4)?, name: r.get(5)?, subject: r.get(6)?, at: r.get(7)?, text: r.get(8)?, files: serde_json::from_str(&r.get::<_, String>(9)?).unwrap_or_default(), seen: r.get(10)?, answered: r.get(11)?, out: r.get(12)?, order: r.get::<_, Option<i64>>(13)?.unwrap_or(0) }))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    fn some_letters(&self, ids: &[i64]) -> Result<Vec<Letter>> {
        Ok(self.letters(true)?.into_iter().filter(|l| ids.contains(&l.id)).collect())
    }

    /// Lets go of what is older than it looks back.
    fn old_letters(&self) -> Result<()> {
        let day = (chrono::Local::now() - chrono::Duration::days(DAYS + 1)).format("%Y-%m-%d").to_string();
        self.conn.execute("DELETE FROM letters WHERE at<?", [day])?;
        Ok(())
    }
}

/// Makes the list here the same as the inbox there. Gives back whether anything changed.
fn round(s: &App, p: &Post) -> Result<bool> {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut m = open(p)?;
    let valid = m.select("INBOX")?;
    let from = (chrono::Local::now() - chrono::Duration::days(DAYS)).format("%-d-%b-%Y").to_string();
    let mut there = m.since(&from)?;
    there.drain(..there.len().saturating_sub(MANY));
    let was: Vec<Letter> = s.with(|d| {
        // The numbers mean other letters now, so it starts over.
        let other: Option<i64> = d.conn.query_row("SELECT valid FROM letters WHERE out=0 AND valid<>? LIMIT 1", [valid], |r| r.get(0)).optional()?;
        if other.is_some() {
            d.conn.execute("DELETE FROM letters WHERE out=0", [])?;
        }
        d.old_letters()?;
        Ok(d.letters(false)?.into_iter().filter(|l| !l.out).collect())
    })?;
    let mut any = false;
    // What was read, answered or taken away somewhere else.
    let marks: std::collections::HashMap<u32, crate::imap::Got> = m.fetch(&was.iter().map(|l| l.uid).filter(|u| there.contains(u)).collect::<Vec<_>>(), 0)?.into_iter().map(|g| (g.uid, g)).collect();
    s.with(|d| {
        for l in &was {
            match marks.get(&l.uid).filter(|g| !g.gone) {
                None => _ = d.conn.execute("DELETE FROM letters WHERE id=?", [l.id])?,
                Some(g) if g.seen != l.seen || g.answered != l.answered => _ = d.conn.execute("UPDATE letters SET seen=?1, answered=?2 WHERE id=?3", params![g.seen, g.answered, l.id])?,
                _ => continue,
            }
            any = true;
        }
        Ok(())
    })?;
    let new: Vec<u32> = there.into_iter().filter(|u| !was.iter().any(|l| l.uid == *u)).collect();
    // The newest first, so that the page fills from the top.
    for some in new.rchunks(20) {
        for g in m.fetch(some, START)? {
            let Some(mut l) = g.bytes.as_deref().and_then(read).filter(|_| !g.gone) else { continue };
            (l.uid, l.seen, l.answered) = (g.uid, g.seen, g.answered);
            // What the shop wrote to itself, like a test, isn't mail from anybody.
            if l.who == p.address.to_lowercase() && l.subject.starts_with("Test: ") {
                continue;
            }
            s.with(|d| { d.heard(&l)?; d.letter_in(valid, &l) })?;
            any = true;
        }
    }
    Ok(any)
}

fn on(s: &App) -> bool {
    s.with(|d| Ok(!d.mockup() && d.number("inbox", 0) == 1)).unwrap_or(false)
}

fn look(app: &AppHandle) -> Result<()> {
    let s = app.state::<App>();
    let Some(p) = post()? else { return Ok(()) };
    let r = round(&s, &p);
    let woe = r.as_ref().err().map(ToString::to_string).unwrap_or_default();
    let mut w = WOE.lock().unwrap_or_else(|e| e.into_inner());
    if *w != woe || matches!(r, Ok(true)) {
        *w = woe;
        drop(w);
        let _ = app.emit("inbox", ());
    }
    r.map(|_| ())
}

pub fn work(app: &AppHandle) {
    let every = if cfg!(debug_assertions) && std::env::var_os("OPENSHIP_QUICK").is_some() { 2 } else { 120 };
    loop {
        std::thread::sleep(Duration::from_secs(every));
        if !crate::resting() && on(&app.state::<App>()) {
            let _ = look(app);
        }
    }
}

#[derive(Serialize)]
pub struct Shown {
    on: bool,
    woe: String,
    list: Vec<Letter>,
}

#[tauri::command(async)]
pub fn inbox_now(s: St) -> Out<Shown> {
    let on = on(&s);
    Ok(Shown { on, woe: WOE.lock().unwrap_or_else(|e| e.into_inner()).clone(), list: if on { say(s.with(|d| d.letters(false)))? } else { vec![] } })
}

/// Switches it on, once it has read the inbox. `host` is where to read, for providers that aren't known.
#[tauri::command(async)]
pub fn inbox_on(app: AppHandle, s: St, host: String, port: u16) -> Out<()> {
    say((|| {
        ensure!(!s.with(|d| Ok(d.mockup()))?, MOCKUP);
        let mut p = post()?.context("Link your email first.")?;
        (p.read_host, p.read_port) = (host.trim().into(), port);
        open(&p)?;
        keys::put("mail", &json!(p))?;
        s.with(|d| d.set("inbox", "1"))?;
        WOE.lock().unwrap_or_else(|e| e.into_inner()).clear();
        look(&app)
    })())
}

/// Switches it off, and forgets what was read. The letters themselves stay where they are.
#[tauri::command(async)]
pub fn inbox_off(s: St) -> Out<()> {
    say(s.with(|d| { d.set("inbox", "0")?; d.conn.execute("DELETE FROM letters", [])?; Ok(()) }))
}

#[tauri::command(async)]
pub fn inbox_look(app: AppHandle) -> Out<()> {
    say(look(&app))
}

/// The whole words of a few letters.
#[tauri::command(async)]
pub fn letters_read(s: St, ids: Vec<i64>) -> Out<Vec<Letter>> {
    say(s.with(|d| d.some_letters(&ids)))
}

fn on_server(s: &App, ids: &[i64], f: impl FnOnce(&mut Imap, &Post, &[u32]) -> Result<()>) -> Result<Vec<Letter>> {
    let all = s.with(|d| d.some_letters(ids))?;
    let uids: Vec<u32> = all.iter().filter(|l| !l.out).map(|l| l.uid).collect();
    if !uids.is_empty() {
        let p = post()?.context("Link your email first.")?;
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let mut m = open(&p)?;
        let valid = m.select("INBOX")?;
        let same = s.with(|d| Ok(d.conn.query_row("SELECT COUNT(*) FROM letters WHERE out=0 AND valid<>?", [valid], |r| r.get::<_, i64>(0))? == 0))?;
        ensure!(same, "The inbox has changed. Try again in a moment.");
        f(&mut m, &p, &uids)?;
    }
    Ok(all)
}

/// Read or not read, here and on the server.
#[tauri::command(async)]
pub fn letters_seen(s: St, ids: Vec<i64>, on: bool) -> Out<()> {
    say((|| {
        s.with(|d| { for id in &ids { d.conn.execute("UPDATE letters SET seen=? WHERE id=?", params![on, id])?; } Ok(()) })?;
        on_server(&s, &ids, |m, _, uids| m.mark(uids, "\\Seen", on)).map(|_| ())
    })())
}

/// Out of the inbox: into the archive, or into the trash. Both are the mail provider's own, so it can be undone there.
#[tauri::command(async)]
pub fn letters_away(app: AppHandle, s: St, ids: Vec<i64>, trash: bool) -> Out<()> {
    say((|| {
        on_server(&s, &ids, |m, _, uids| {
            let to = if trash { m.place("\\Trash", &["Trash", "Deleted Items", "Deleted Messages", "Bin"])? } else { match m.place("\\Archive", &["Archive", "Archives"])? { None => m.place("\\All", &["All Mail"])?, x => x } };
            let to = to.with_context(|| format!("Your mail provider has no {} that the app can see.", if trash { "trash" } else { "archive" }))?;
            m.move_to(uids, &to)
        })?;
        s.with(|d| { for id in &ids { d.conn.execute("DELETE FROM letters WHERE id=?", [id])?; } Ok(()) })
    })())?;
    let _ = app.emit("inbox", ());
    Ok(())
}

/// A letter of the shop's own: an answer to `to_letter`, or a new one to `to`. Only ever because somebody pressed Send.
#[tauri::command(async)]
pub fn letter_send(app: AppHandle, s: St, letter: i64, to: String, subject: String, body: String) -> Out<()> {
    say((|| {
        ensure!(!s.with(|d| Ok(d.mockup()))?, MOCKUP);
        let p = post()?.context("Link your email first.")?;
        let was = s.with(|d| d.some_letters(&[letter]))?.pop();
        ensure!(letter == 0 || was.is_some(), "That email is gone.");
        let to = was.as_ref().map_or(to.trim().to_string(), |w| w.who.clone());
        let before = was.as_ref().filter(|w| !w.mid.is_empty()).map(|w| (w.mid.clone(), format!("{} {}", w.refs, w.mid).trim().to_string()));
        let w = Words { subject, body };
        let sent = p.send(&to, &w, None, before, false)?;
        let mut l = read(&sent).context("It went out, but the app couldn't read its own copy.")?;
        (l.who, l.out, l.seen, l.order, l.at) = (to.to_lowercase(), true, true, was.as_ref().map_or(0, |w| w.order), now());
        s.with(|d| {
            d.letter_in(0, &l)?;
            if let Some(w) = &was {
                d.conn.execute("UPDATE letters SET answered=1, seen=1 WHERE id=?", [w.id])?;
            }
            Ok(())
        })?;
        // The rest is only for the mail program: it went out already, so a hitch here isn't told as if it hadn't.
        let _ = (|| -> Result<()> {
            let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
            let mut m = open(&p)?;
            if let Some(w) = was.filter(|w| !w.out) {
                m.select("INBOX")?;
                m.mark(&[w.uid], "\\Seen \\Answered", true)?;
            }
            // Google keeps what it sends by itself.
            if !p.host.ends_with(".gmail.com") {
                if let Some(to) = m.place("\\Sent", &["Sent", "Sent Items", "Sent Messages", "Sent Mail"])? {
                    m.keep(&to, &sent)?;
                }
            }
            Ok(())
        })();
        Ok(())
    })())?;
    let _ = app.emit("inbox", ());
    Ok(())
}

/// The whole letter from the server, with everything that came along.
fn whole(s: &App, id: i64) -> Result<Vec<u8>> {
    let mut got = None;
    on_server(s, &[id], |m, _, uids| {
        got = m.fetch(uids, 35_000_000)?.into_iter().next().and_then(|g| g.bytes);
        Ok(())
    })?;
    got.ok_or_else(|| anyhow!("That email isn't in the inbox any more."))
}

/// The pictures that came with a letter, small enough for the screen, in the order of its files. None for other files.
#[tauri::command(async)]
pub fn letter_pictures(s: St, id: i64) -> Out<Vec<Option<String>>> {
    use base64::Engine;
    say((|| {
        let raw = whole(&s, id)?;
        let m = MessageParser::default().parse(&raw).context("That email can't be read.")?;
        let v = files_of(&m).take(30).map(|f| {
            // What it says about itself doesn't matter: it either reads as a picture or it doesn't.
            crate::photos::shrink(&f.decoded()).ok().map(|j| format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(j)))
        }).collect();
        Ok(v)
    })())
}

/// A name for a file that is only a name.
fn plain(name: &str) -> String {
    let n: String = name.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { ' ' } else { c }).collect();
    let n = n.split_whitespace().collect::<Vec<_>>().join(" ");
    let n = n.trim_matches(['.', ' ']);
    let (stem, end) = n.rsplit_once('.').map_or((n, String::new()), |(a, b)| (a, format!(".{}", b.chars().take(10).collect::<String>())));
    let stem: String = stem.chars().take(80).collect();
    // Windows keeps a few names for itself.
    let own = ["con", "prn", "aux", "nul"].contains(&stem.to_lowercase().as_str()) || stem.len() == 4 && (stem.to_lowercase().starts_with("com") || stem.to_lowercase().starts_with("lpt"));
    format!("{}{end}", if stem.is_empty() || own { "File from an email" } else { &stem })
}

/// Saves one of a letter's files into Downloads, and gives back its name there. It isn't opened.
#[tauri::command(async)]
pub fn letter_file(app: AppHandle, s: St, id: i64, n: usize) -> Out<String> {
    say((|| {
        let raw = whole(&s, id)?;
        let m = MessageParser::default().parse(&raw).context("That email can't be read.")?;
        let f = files_of(&m).nth(n).context("That file isn't there any more.")?;
        let name = plain(f.attachment_name().unwrap_or("File from an email"));
        let dir = app.path().download_dir().unwrap_or_else(|_| s.dir.clone());
        let (stem, end) = name.rsplit_once('.').map_or((name.as_str(), String::new()), |(a, b)| (a, format!(".{b}")));
        let to = (1..1000).map(|k| dir.join(if k == 1 { name.clone() } else { format!("{stem} ({k}){end}") })).find(|p| !p.exists()).context("Too many files with that name.")?;
        std::fs::write(&to, f.decoded())?;
        Ok(to.file_name().unwrap_or_default().to_string_lossy().into_owned())
    })())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orders::{Address, FromStore, Line};

    const ONE_LETTER: &str = "From: \"Ann Doe\" <Ann@Example.com>\r\nTo: shop@example.com\r\nSubject: =?utf-8?q?Order_=231001=3A_wrong_p=C3=A4rt?=\r\nDate: Tue, 29 Dec 2026 10:00:00 -0800\r\nMessage-ID: <m1@example.com>\r\nReferences: <a@example.com> <b@example.com>\r\nMIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=x\r\n\r\n--x\r\nContent-Type: text/html; charset=utf-8\r\n\r\n<p>Hi,</p><script>alert(1)</script><p>it doesn't <b>fit</b>.</p>\r\n--x\r\nContent-Type: image/png; name=\"../../photo.png\"\r\nContent-Transfer-Encoding: base64\r\n\r\niVBORw0K\r\n--x--\r\n";

    #[test]
    fn reads_a_letter() {
        let l = read(ONE_LETTER.as_bytes()).unwrap();
        assert_eq!((l.who.as_str(), l.name.as_str(), l.subject.as_str(), l.mid.as_str(), l.refs.as_str()), ("ann@example.com", "Ann Doe", "Order #1001: wrong pärt", "m1@example.com", "a@example.com b@example.com"));
        assert!(l.text.starts_with("Hi,") && l.text.contains("fit") && !l.text.contains('<') && !l.text.contains("alert"), "{:?}", l.text);
        assert_eq!(l.files.len(), 1);
        // One that was cut off in the middle of its picture still has its words.
        assert!(read(&ONE_LETTER.as_bytes()[..ONE_LETTER.len() - 12]).unwrap().text.contains("fit"));
        assert!(read(b"\x00\xff junk").is_none());
    }

    #[test]
    fn a_file_name_is_only_a_name() {
        for (a, b) in [("../../x.png", "x.png"), ("C:\\Windows\\a.exe", "C Windows a.exe"), ("..", "File from an email"), ("nul.txt", "File from an email.txt"), ("a\nb.pdf", "a b.pdf")] {
            let p = plain(a);
            assert!(p == b && !p.contains(['/', '\\']), "{a}: {p}");
        }
    }

    #[test]
    fn finds_the_order_it_is_about() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Db::open(dir.path()).unwrap();
        let o = |no: &str, mail: &str| FromStore { ext: no.into(), no: no.into(), mail: mail.into(), placed: "2026-12-20T00:00:00Z".into(), to: Address { name: "Ann".into(), ..Default::default() }, lines: vec![Line { ext: "x".into(), count: 1, ..Default::default() }], ..Default::default() };
        d.take_orders("shopify", &[o("#1001", "ann@example.com"), o("#1002", "Ann@example.com"), o("#77", ""), o("#10011", "bob@example.com")]).unwrap();
        let id = |d: &Db, who: &str, subject: &str, text: &str| d.order_of(&Letter { who: who.into(), subject: subject.into(), text: text.into(), ..Default::default() }).unwrap().map(|i| d.order(i).unwrap().no);
        assert_eq!(id(&d, "ann@example.com", "Hello", "about 1001 please"), Some("#1001".into()));
        assert_eq!(id(&d, "ann@example.com", "Hello", ""), Some("#1002".into()));
        assert_eq!(id(&d, "other@example.com", "Re: order #10011", ""), Some("#10011".into()));
        assert_eq!(id(&d, "other@example.com", "Hello", "1001"), None);
        assert_eq!(id(&d, "other@example.com", "77 things", ""), None);
        assert_eq!((reads("smtp.gmail.com"), reads("mail.my.shop")), ("imap.gmail.com".into(), "mail.my.shop".into()));
    }
}
