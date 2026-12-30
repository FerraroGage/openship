//! Asking things of other people's servers, and keeping the keys to them.

use anyhow::{anyhow, bail, Context, Result};
use serde_json::Value;
use std::time::Duration;

pub fn agent(seconds: u64) -> ureq::Agent {
    ureq::Agent::new_with_config(set_up(seconds).build())
}

/// Straight to something on this computer or this network, past any proxy.
pub fn near(seconds: u64) -> ureq::Agent {
    ureq::Agent::new_with_config(set_up(seconds).proxy(None).build())
}

/// Who vouches for a website: whoever the system trusts. Android would need a Java class of its own for that, so there
/// it is the list that Firefox uses.
pub fn roots() -> ureq::tls::RootCerts {
    #[cfg(not(feature = "alone"))]
    return ureq::tls::RootCerts::PlatformVerifier;
    #[cfg(feature = "alone")]
    ureq::tls::RootCerts::WebPki
}

fn set_up(seconds: u64) -> ureq::config::ConfigBuilder<ureq::typestate::AgentScope> {
    let tls = ureq::tls::TlsConfig::builder().root_certs(crate::web::roots()).build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .user_agent("OpenShip")
        .http_status_as_error(false)
        // Keys go to the address they are meant for and nowhere else.
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(seconds)))
}

/// Test builds can talk to a stand-in. Released ones can't.
pub fn host(who: &str, real: &str) -> String {
    #[cfg(debug_assertions)]
    if let Ok(h) = std::env::var("OPENSHIP_WEB") {
        return format!("{h}/{who}");
    }
    let _ = who;
    real.to_string()
}

pub struct Answer {
    pub status: u16,
    pub text: String,
    /// How many seconds to wait before the next one, and how many more may come before that, where the server says so.
    pub wait: Option<u64>,
    pub left: Option<u64>,
}

impl Answer {
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.text).unwrap_or_default()
    }
}

/// One request. The error is only for not getting an answer at all.
pub fn ask(who: &str, how: &str, url: &str, headers: &[(&str, &str)], body: Option<&Body>) -> Result<Answer> {
    ask_within(who, how, url, headers, body, 60)
}

pub enum Body {
    Json(Value),
    Form(Vec<(&'static str, String)>),
    Xml(String),
    /// Something that isn't text, such as a photo, with its kind.
    Bytes(String, Vec<u8>),
}

pub fn ask_within(who: &str, how: &str, url: &str, headers: &[(&str, &str)], body: Option<&Body>, seconds: u64) -> Result<Answer> {
    let mut r = ureq::http::Request::builder().method(how).uri(url).header("Accept", "application/json");
    for (k, v) in headers {
        r = r.header(*k, *v);
    }
    let lost = |_| anyhow!("Couldn't reach {who}. Check your internet and try again.");
    let (kind, text) = match body {
        None => ("", vec![]),
        Some(Body::Json(v)) => ("application/json", v.to_string().into_bytes()),
        Some(Body::Xml(t)) => ("text/xml", t.clone().into_bytes()),
        Some(Body::Bytes(k, b)) => (k.as_str(), b.clone()),
        Some(Body::Form(f)) => ("application/x-www-form-urlencoded", f.iter().map(|(k, v)| format!("{k}={}", encode(v))).collect::<Vec<_>>().join("&").into_bytes()),
    };
    if !kind.is_empty() {
        r = r.header("Content-Type", kind);
    }
    let web = if url.starts_with("http://") { near(seconds) } else { agent(seconds) };
    let mut a = web.run(r.body(text).context("That isn't a web address.")?).map_err(lost)?;
    let head = |names: &[&str]| names.iter().find_map(|n| a.headers().get(*n)?.to_str().ok()?.trim().parse::<u64>().ok());
    let (wait, left) = (head(&["retry-after", "x-rate-limit-reset"]), head(&["x-rate-limit-remaining"]));
    Ok(Answer { status: a.status().as_u16(), wait, left, text: a.body_mut().with_config().limit(30_000_000).read_to_string().map_err(lost)? })
}

/// Whether an address on the internet could be anyone's. This computer and its network are not.
fn public(ip: std::net::IpAddr) -> bool {
    use std::net::IpAddr::{V4, V6};
    match ip {
        V4(a) => {
            let [b, c, ..] = a.octets();
            !(a.is_loopback() || a.is_private() || a.is_link_local() || a.is_multicast() || a.is_documentation() || b == 0 || b >= 240 || b == 100 && (64..128).contains(&c) || b == 198 && (18..20).contains(&c) || b == 192 && c == 0)
        }
        V6(a) => {
            let w = a.segments();
            // Some of these hold an address of the older kind inside.
            if let Some(old) = a.to_ipv4_mapped().or_else(|| (w[..6] == [0x64, 0xff9b, 0, 0, 0, 0]).then(|| std::net::Ipv4Addr::from((u32::from(w[6]) << 16) | u32::from(w[7])))) {
                return public(V4(old));
            }
            w[0] & 0xe000 == 0x2000 && w[0] != 0x2002 && w[..2] != [0x2001, 0xdb8]
        }
    }
}

/// Looks up names as usual, and gives nothing back for one that leads to this network.
#[derive(Debug, Default)]
struct Public(ureq::unversioned::resolver::DefaultResolver);

impl ureq::unversioned::resolver::Resolver for Public {
    fn resolve(&self, uri: &ureq::http::Uri, config: &ureq::config::Config, wait: ureq::unversioned::transport::NextTimeout) -> std::result::Result<ureq::unversioned::resolver::ResolvedSocketAddrs, ureq::Error> {
        let all = self.0.resolve(uri, config, wait)?;
        if all.iter().all(|a| public(a.ip())) { Ok(all) } else { Err(ureq::Error::HostNotFound) }
    }
}

/// The host of an https address, in small letters.
pub fn https(url: &str) -> Option<String> {
    let u: ureq::http::Uri = url.parse().ok()?;
    let host = u.host()?.to_lowercase();
    (u.scheme_str() == Some("https") && !u.authority()?.as_str().contains('@')).then_some(host)
}

fn known(url: &str) -> bool {
    let Some(host) = https(url) else { return false };
    let bare = host.trim_matches(['[', ']']).trim_end_matches('.');
    match bare.parse::<std::net::IpAddr>() {
        Ok(ip) => public(ip),
        Err(_) => bare.contains('.') && ![".localhost", ".local", ".internal", ".lan", ".home.arpa"].iter().any(|e| bare.ends_with(e)),
    }
}

/// Test builds may fetch from the stand-in.
pub fn stand_in(url: &str) -> bool {
    cfg!(debug_assertions) && std::env::var("OPENSHIP_WEB").is_ok_and(|w| url.strip_prefix(&w).is_some_and(|r| r.starts_with('/')))
}

/// What a link on a page means, given the address of the page.
pub fn join(page: &str, link: &str) -> Option<String> {
    let link = link.split('#').next()?.trim();
    let (scheme, rest) = page.split_once("://")?;
    let host = rest.split(['/', '?']).next()?;
    let path = rest[host.len()..].split('?').next()?;
    if link.is_empty() {
        return None;
    }
    if link.split_once(':').is_some_and(|(s, _)| s.bytes().all(|b| b.is_ascii_alphanumeric())) {
        return link.contains("://").then(|| link.into());
    }
    Some(match (link.strip_prefix("//"), link.starts_with('/')) {
        (Some(l), _) => format!("{scheme}://{l}"),
        (_, true) => format!("{scheme}://{host}{link}"),
        _ => format!("{scheme}://{host}{}/{link}", path.rsplit_once('/').map_or("", |p| p.0)),
    })
}

/// Gets a file from an address that somebody else named. It has to be https and out on the internet, and so does
/// every address that it is sent on to, which `may` has to agree with too. Nothing of the person's goes along.
pub fn fetch(url: &str, limit: u64, may: &dyn Fn(&str) -> bool) -> Result<(String, Vec<u8>)> {
    let mut url = url.to_string();
    for _ in 0..6 {
        let web = if stand_in(&url) {
            near(20)
        } else if known(&url) {
            ureq::Agent::with_parts(set_up(20).build(), ureq::unversioned::transport::DefaultConnector::new(), Public::default())
        } else {
            bail!("That address isn't one to fetch from.");
        };
        let mut r = web.get(&url).call().context("That address doesn't answer.")?;
        if r.status().is_redirection() {
            let next = r.headers().get("location").and_then(|l| join(&url, l.to_str().ok()?)).context("That address leads nowhere.")?;
            if !may(&next) {
                bail!("That address leads somewhere else.");
            }
            url = next;
            continue;
        }
        if !r.status().is_success() {
            bail!("That address says no ({}).", r.status().as_u16());
        }
        let bytes = r.body_mut().with_config().limit(limit).read_to_vec().context("That file is too big, or it was cut off.")?;
        return Ok((url, bytes));
    }
    bail!("That address leads in circles.")
}

pub fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

pub fn basic(id: &str, secret: &str) -> String {
    use base64::Engine;
    format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("{id}:{secret}")))
}

pub fn cut(s: &str) -> String {
    s.chars().take(200).collect()
}

/// Cents, from "12.50" or 12.5.
pub fn cents(v: &Value) -> i64 {
    let n = v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().trim_start_matches('$').replace(',', "").parse().ok())).unwrap_or(0.0);
    (n * 100.0).round() as i64
}

/// The system's own password store. Each key is one entry in it.
pub mod keys {
    use super::*;

    #[cfg(debug_assertions)]
    fn file(name: &str) -> Option<std::path::PathBuf> {
        std::env::var_os("OPENSHIP_KEYS").map(|d| std::path::PathBuf::from(d).join(name))
    }
    fn entry(name: &str) -> Result<keyring::Entry> {
        keyring::Entry::new("OpenShip", name).map_err(refused)
    }
    fn refused(_: keyring::Error) -> anyhow::Error {
        anyhow!("Your system's password store isn't available, so the app has nowhere safe to keep this.")
    }
    pub fn get(name: &str) -> Result<Option<Value>> {
        #[cfg(debug_assertions)]
        if let Some(f) = file(name) {
            return Ok(std::fs::read(f).ok().and_then(|b| serde_json::from_slice(&b).ok()));
        }
        match entry(name)?.get_password() {
            Ok(s) => Ok(serde_json::from_str(&s).ok()),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(refused(e)),
        }
    }
    pub fn put(name: &str, v: &Value) -> Result<()> {
        let s = v.to_string();
        // Windows keeps up to 1,280 letters.
        if s.len() > 1280 {
            bail!("That key is longer than your system's password store can keep.");
        }
        #[cfg(debug_assertions)]
        if let Some(f) = file(name) {
            return Ok(std::fs::write(f, s)?);
        }
        entry(name)?.set_password(&s).map_err(refused)
    }
    pub fn clear(name: &str) -> Result<()> {
        #[cfg(debug_assertions)]
        if let Some(f) = file(name) {
            let _ = std::fs::remove_file(f);
            return Ok(());
        }
        match entry(name)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(refused(e)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_goes_out_to_the_internet() {
        for u in ["http://example.com/a.jpg", "https://localhost/a", "https://127.0.0.1/a", "https://10.1.2.3/", "https://192.168.1.1/", "https://169.254.169.254/latest", "https://100.64.0.1/", "https://[::1]/", "https://[fd00::1]/", "https://[::ffff:10.0.0.1]/", "https://[64:ff9b::a00:1]/", "https://printer.local/", "https://printer/", "https://user@example.com/", "ftp://example.com/", "file:///etc/passwd", ""] {
            assert!(!known(u), "{u}");
            assert!(fetch(u, 10, &|_| true).is_err(), "{u}");
        }
        for u in ["https://example.com/a.jpg", "https://8.8.8.8/", "https://i.ebayimg.com:443/a", "https://[2606:4700::1111]/"] {
            assert!(known(u), "{u}");
        }
    }

    #[test]
    fn follows_links_on_a_page() {
        for (link, want) in [("/i.png", "https://a.com/i.png"), ("i.png#x", "https://a.com/shop/i.png"), ("//cdn.b.com/i.png", "https://cdn.b.com/i.png"), ("https://c.com/i.png?v=1", "https://c.com/i.png?v=1")] {
            assert_eq!(join("https://a.com/shop/page?x=/y/", link).as_deref(), Some(want));
        }
        assert_eq!(join("https://a.com", "i.png").as_deref(), Some("https://a.com/i.png"));
        for l in ["", "data:image/png;base64,AAAA", "javascript:x", "#top"] {
            assert_eq!(join("https://a.com/", l), None, "{l}");
        }
    }
}
