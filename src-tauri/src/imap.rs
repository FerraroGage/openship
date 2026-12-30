//! As much of IMAP as reading a shop's inbox takes: sign in, see what is new, mark, move, and keep a copy of what was
//! sent. Always encrypted. Whatever comes back is only ever read as text.

use anyhow::{anyhow, bail, ensure, Context, Result};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

/// The most that one answer may be. A letter with photos stays well under it.
const MOST: usize = 40_000_000;

trait Both: Read + Write + Send {}
impl<T: Read + Write + Send> Both for T {}

pub struct Imap {
    s: BufReader<Box<dyn Both>>,
    n: u32,
    read: usize,
}

/// One line of an answer. What came as a block of bytes stands apart, in the order it came.
#[derive(Debug, Default)]
pub struct Line {
    pub text: String,
    pub blocks: Vec<Vec<u8>>,
}

/// What the server says about one letter.
#[derive(Debug, Default, PartialEq)]
pub struct Got {
    pub uid: u32,
    pub seen: bool,
    pub answered: bool,
    pub gone: bool,
    pub bytes: Option<Vec<u8>>,
}

fn quoted(s: &str) -> Result<String> {
    ensure!(!s.contains(['\r', '\n', '\0']), "That can't be sent to a mail server.");
    Ok(format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"")))
}

fn encrypted(host: &str, port: u16) -> Result<Box<dyn Both>> {
    #[cfg(not(feature = "alone"))]
    use rustls_platform_verifier::BuilderVerifierExt;
    let away = || anyhow!("The mail server for reading ({host}) doesn't answer. Check its name, and your internet.");
    let at = (host, port).to_socket_addrs().ok().and_then(|mut a| a.next()).with_context(away)?;
    let tcp = TcpStream::connect_timeout(&at, Duration::from_secs(20)).map_err(|_| away())?;
    tcp.set_read_timeout(Some(Duration::from_secs(40)))?;
    tcp.set_write_timeout(Some(Duration::from_secs(40)))?;
    // The pretend server for tests stands on this computer. Everything else is encrypted, or it isn't read.
    if host == "127.0.0.1" {
        return Ok(Box::new(tcp));
    }
    // The same one that sends the mail. A second one would only make the app bigger.
    #[allow(deprecated)]
    let c = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions()?;
    #[cfg(not(feature = "alone"))]
    let c = c.with_platform_verifier()?.with_no_client_auth();
    #[cfg(feature = "alone")]
    let c = c.with_root_certificates(rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned())).with_no_client_auth();
    let name = rustls::pki_types::ServerName::try_from(host.to_string()).map_err(|_| anyhow!("That mail server's name doesn't look right."))?;
    Ok(Box::new(rustls::StreamOwned::new(rustls::ClientConnection::new(Arc::new(c), name)?, tcp)))
}

impl Imap {
    pub fn open(host: &str, port: u16, user: &str, pass: &str) -> Result<Imap> {
        let mut me = Imap { s: BufReader::with_capacity(32_768, encrypted(host, port)?), n: 0, read: 0 };
        let hi = me.line().with_context(|| format!("The mail server for reading ({host}) doesn't answer. Check its name, and your internet."))?;
        ensure!(hi.text.starts_with("* OK") || hi.text.starts_with("* PREAUTH"), "The mail server didn't let the app in.");
        me.ask(&format!("LOGIN {} {}", quoted(user)?, quoted(pass)?)).map_err(|e| {
            if e.to_string().contains("doesn't answer") { e } else { anyhow!("Your mail provider didn't let the app read the inbox. Check that IMAP is switched on there.") }
        })?;
        Ok(me)
    }

    fn line(&mut self) -> Result<Line> {
        let mut l = Line::default();
        loop {
            let mut raw = vec![];
            let n = (&mut self.s).take(1_000_000).read_until(b'\n', &mut raw).map_err(|_| anyhow!("The mail server doesn't answer."))?;
            ensure!(n > 0, "The mail server doesn't answer.");
            self.read += n;
            while raw.last().is_some_and(|b| matches!(b, b'\r' | b'\n')) {
                raw.pop();
            }
            let text = String::from_utf8_lossy(&raw).into_owned();
            // A block follows a line that ends in its size, like {1234}.
            let size = text.strip_suffix('}').and_then(|t| t.rsplit_once('{')).and_then(|(_, n)| n.trim_end_matches('+').parse::<usize>().ok());
            l.text += &text;
            let Some(size) = size else { return Ok(l) };
            self.read += size;
            ensure!(self.read < MOST, "That is too much mail at once.");
            let mut b = vec![0; size];
            self.s.read_exact(&mut b).map_err(|_| anyhow!("The mail server doesn't answer."))?;
            l.blocks.push(b);
        }
    }

    fn done(&mut self, tag: &str) -> Result<Vec<Line>> {
        let mut out = vec![];
        self.read = 0;
        loop {
            let l = self.line()?;
            if let Some(r) = l.text.strip_prefix(tag) {
                let r = r.trim();
                if r.to_uppercase().starts_with("OK") {
                    return Ok(out);
                }
                bail!("The mail server said no: {}", crate::web::cut(r));
            }
            out.push(l);
        }
    }

    fn ask(&mut self, what: &str) -> Result<Vec<Line>> {
        self.n += 1;
        let tag = format!("a{} ", self.n);
        let s = self.s.get_mut();
        s.write_all(format!("{tag}{what}\r\n").as_bytes()).and_then(|()| s.flush()).map_err(|_| anyhow!("The mail server doesn't answer."))?;
        self.done(&tag)
    }

    /// Opens a mailbox. Gives back the number that says whether the letters' numbers still mean the same ones.
    pub fn select(&mut self, name: &str) -> Result<u32> {
        let all = self.ask(&format!("SELECT {}", quoted(name)?))?;
        Ok(all.iter().find_map(|l| l.text.split_once("UIDVALIDITY ")?.1.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()).unwrap_or(1))
    }

    /// The numbers of the letters since a day, like 1-Dec-2026.
    pub fn since(&mut self, day: &str) -> Result<Vec<u32>> {
        let all = self.ask(&format!("UID SEARCH SINCE {day}"))?;
        let mut v: Vec<u32> = all.iter().filter_map(|l| l.text.strip_prefix("* SEARCH")).flat_map(|t| t.split_whitespace().filter_map(|n| n.parse().ok())).collect();
        v.sort_unstable();
        Ok(v)
    }

    /// Letters by number, with up to `most` bytes of each, or only how they are marked. Reading them here marks nothing.
    pub fn fetch(&mut self, uids: &[u32], most: usize) -> Result<Vec<Got>> {
        if uids.is_empty() {
            return Ok(vec![]);
        }
        let set = uids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
        let all = self.ask(&if most == 0 { format!("UID FETCH {set} (UID FLAGS)") } else { format!("UID FETCH {set} (UID FLAGS BODY.PEEK[]<0.{most}>)") })?;
        Ok(all.into_iter().filter_map(got).collect())
    }

    pub fn mark(&mut self, uids: &[u32], flag: &str, on: bool) -> Result<()> {
        if uids.is_empty() {
            return Ok(());
        }
        let set = uids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
        self.ask(&format!("UID STORE {set} {}FLAGS.SILENT ({flag})", if on { "+" } else { "-" })).map(|_| ())
    }

    /// The mailbox for a purpose, like \Sent or \Trash, by what the server says it is for, or else by its usual names.
    pub fn place(&mut self, what: &str, names: &[&str]) -> Result<Option<String>> {
        let all: Vec<(String, String)> = self.ask("LIST \"\" \"*\"")?.into_iter().filter_map(listed).collect();
        let of = all.iter().find(|x| x.0.split_whitespace().any(|f| f.eq_ignore_ascii_case(what)));
        Ok(of.or_else(|| names.iter().find_map(|n| all.iter().find(|x| x.1.eq_ignore_ascii_case(n) || x.1.rsplit(['/', '.']).next().is_some_and(|e| e.eq_ignore_ascii_case(n))))).map(|x| x.1.clone()))
    }

    pub fn move_to(&mut self, uids: &[u32], to: &str) -> Result<()> {
        if uids.is_empty() {
            return Ok(());
        }
        let (set, to) = (uids.iter().map(u32::to_string).collect::<Vec<_>>().join(","), quoted(to)?);
        if self.ask(&format!("UID MOVE {set} {to}")).is_ok() {
            return Ok(());
        }
        // An older server copies, and then lets go of the first one.
        self.ask(&format!("UID COPY {set} {to}"))?;
        self.mark(uids, "\\Deleted", true)?;
        self.ask(&format!("UID EXPUNGE {set}")).map(|_| ())
    }

    /// Puts a letter into a mailbox, as one that has been read.
    pub fn keep(&mut self, to: &str, letter: &[u8]) -> Result<()> {
        self.n += 1;
        let tag = format!("a{} ", self.n);
        let away = |_| anyhow!("The mail server doesn't answer.");
        write!(self.s.get_mut(), "{tag}APPEND {} (\\Seen) {{{}}}\r\n", quoted(to)?, letter.len()).map_err(away)?;
        self.s.get_mut().flush().map_err(away)?;
        let go = self.line()?;
        ensure!(go.text.starts_with('+'), "The mail server didn't keep a copy.");
        let s = self.s.get_mut();
        s.write_all(letter).and_then(|()| s.write_all(b"\r\n")).and_then(|()| s.flush()).map_err(away)?;
        self.done(&tag).map(|_| ())
    }
}

impl Drop for Imap {
    fn drop(&mut self) {
        let s = self.s.get_mut();
        let _ = s.write_all(b"z LOGOUT\r\n").and_then(|()| s.flush());
    }
}

fn got(l: Line) -> Option<Got> {
    let t = l.text.strip_prefix("* ")?;
    let (_, t) = t.split_once(" FETCH ")?;
    let uid = t.split_once("UID ")?.1.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()?;
    let flags = t.split_once("FLAGS (").and_then(|x| x.1.split_once(')')).map_or("", |x| x.0).to_lowercase();
    let has = |f: &str| flags.split_whitespace().any(|x| x == f);
    // A short one may come in quotes in place of a block. Nothing that matters is that short.
    Some(Got { uid, seen: has("\\seen"), answered: has("\\answered"), gone: has("\\deleted"), bytes: l.blocks.into_iter().next() })
}

/// One line of the list of mailboxes: what it is for, and its name.
fn listed(l: Line) -> Option<(String, String)> {
    let t = l.text.strip_prefix("* LIST (")?;
    let (flags, rest) = t.split_once(") ")?;
    if let Some(b) = l.blocks.first() {
        return Some((flags.into(), String::from_utf8_lossy(b).into_owned()));
    }
    // What separates the levels, and then the name.
    let rest = rest.strip_prefix("NIL ").or_else(|| rest.strip_prefix('"').and_then(|r| r.split_once("\" ")).map(|x| x.1))?;
    let name = rest.strip_prefix('"').and_then(|r| r.strip_suffix('"')).map_or_else(|| rest.to_string(), |r| r.replace("\\\"", "\"").replace("\\\\", "\\"));
    Some((flags.into(), name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(t: &str) -> Line {
        Line { text: t.into(), blocks: vec![] }
    }

    #[test]
    fn reads_what_a_server_says() {
        let g = got(Line { text: "* 12 FETCH (UID 345 FLAGS (\\Seen $Forwarded) BODY[]<0> {3})".into(), blocks: vec![b"abc".to_vec()] }).unwrap();
        assert_eq!(g, Got { uid: 345, seen: true, bytes: Some(b"abc".to_vec()), ..Default::default() });
        assert_eq!(got(line("* 3 FETCH (FLAGS () UID 7)")).unwrap().uid, 7);
        assert!(got(line("* 3 EXISTS")).is_none() && got(line("* OK FETCH")).is_none());
        assert_eq!(listed(line("* LIST (\\HasNoChildren \\Sent) \"/\" \"[Gmail]/Sent Mail\"")).unwrap(), ("\\HasNoChildren \\Sent".into(), "[Gmail]/Sent Mail".into()));
        assert_eq!(listed(line("* LIST (\\HasNoChildren) \".\" INBOX.Trash")).unwrap().1, "INBOX.Trash");
        assert!(quoted("a\r\nb").is_err() && quoted("a\"b\\").unwrap() == "\"a\\\"b\\\\\"");
    }
}
