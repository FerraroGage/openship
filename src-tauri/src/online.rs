//! Voices that live on somebody else's computer, used with the person's own key.
//!
//! Every one of them gets a sentence and sends raw sound back while it is still being made. voices.rs decides
//! which sentences may go there, and what happens when they don't come back in time.

use crate::web::{cut, host, keys};
use anyhow::{anyhow, bail, Context, Result};
use serde::Serialize;
use serde_json::{json, Value};
use std::io::Read;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use ureq::unversioned::{resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver}, transport::{DefaultConnector, NextTimeout}};

/// All of them are asked for this many samples a second, 16 bits each, one channel.
pub const RATE: i32 = 24000;

pub struct Service {
    pub id: &'static str,
    pub name: &'static str,
    /// How much faster or slower it can talk by itself.
    speeds: (f32, f32),
}
pub const ALL: [Service; 3] = [
    Service { id: "fish", name: "Fish Audio", speeds: (0.5, 2.0) },
    Service { id: "eleven", name: "ElevenLabs", speeds: (0.7, 1.2) },
    Service { id: "cartesia", name: "Cartesia", speeds: (0.6, 1.5) },
];
/// Fish Audio's own names for its models. The free one is the same voice, with limits on fair use.
pub const FISH: [&str; 2] = ["s3-pro-free", "s3-pro"];

pub fn service(id: &str) -> Option<&'static Service> {
    ALL.iter().find(|s| s.id == id)
}

impl Service {
    fn base(&self) -> String {
        match self.id {
            "fish" => host("fish", "https://api.fish.audio"),
            "eleven" => host("eleven", "https://api.elevenlabs.io"),
            _ => host("cartesia", "https://api.cartesia.ai"),
        }
    }
    fn entry(&self) -> String {
        format!("voice-{}", self.id)
    }
    fn heads(&self, key: &str) -> Vec<(&'static str, String)> {
        match self.id {
            "eleven" => vec![("xi-api-key", key.into())],
            "cartesia" => vec![("Authorization", format!("Bearer {key}")), ("Cartesia-Version", "2026-08-14".into())],
            _ => vec![("Authorization", format!("Bearer {key}"))],
        }
    }
    fn key(&self) -> Result<String> {
        keys::get(&self.entry())?.and_then(|k| k["key"].as_str().map(String::from)).with_context(|| format!("Put in your key for {} first.", self.name))
    }
    /// The end of the key that is kept, so that someone can tell which one it is. Nothing when there is none, and only
    /// dots for one that is so short that its end would give much of it away.
    pub fn ending(&self) -> Option<String> {
        self.key().ok().map(|k| if k.len() < 16 { "…".into() } else { k.chars().skip(k.chars().count() - 4).collect() })
    }
    /// The speed that it is asked for. What is left over is made up for here.
    pub fn pace(&self, speed: f32, model: &str) -> f32 {
        // The free model takes no other speed.
        if self.id == "fish" && model == FISH[0] { 1.0 } else { speed.clamp(self.speeds.0, self.speeds.1) }
    }
}

/// Checks that the key works, and keeps it.
pub fn link(id: &str, key: &str) -> Result<()> {
    let s = service(id).context("Pick a service first.")?;
    let key = &bare_key(id, key);
    if key.is_empty() {
        bail!("Paste the key first.");
    }
    if key.contains('*') || key.contains("..") || key.contains('…') {
        bail!("That's only part of the key. {} shows the whole key once, right after you make it. Make a new one and copy it there.", s.name);
    }
    if key.starts_with("ek-fish-") {
        bail!("That one works only once. Make an API key instead. It starts with sk-fish-.");
    }
    if !key.chars().all(|c| c.is_ascii_graphic()) {
        bail!("That key has a space or an odd letter in it. Copy it again.");
    }
    if id == "fish" {
        may_speak(s, &s.base(), key)?;
    }
    find(s, key, "", "", 1, 1)?;
    keys::put(&s.entry(), &json!({ "key": key }))
}
/// The key by itself, when quotes, a name or the words of an example came along with it.
fn bare_key(id: &str, t: &str) -> String {
    if id == "fish" {
        if let Some(n) = t.find("sk-fish-") {
            return t[n..].chars().take_while(|c| !c.is_whitespace() && !matches!(c, '"' | '\'' | '`' | ',' | ';' | '<' | '>')).collect();
        }
    }
    let t = t.trim().trim_matches(['"', '\'', '`']);
    t.strip_prefix("Bearer ").unwrap_or(t).trim().into()
}

/// What a service answered when it was asked something, other than for speech.
struct Reply {
    status: u16,
    /// Fish Audio's own short word for what is wrong.
    code: String,
    /// The number that Fish Audio wants to hear when something has to be looked into there.
    trace: String,
    text: String,
    took: Duration,
}
impl Reply {
    fn json(&self) -> Value {
        serde_json::from_str(&self.text).unwrap_or_default()
    }
    /// The answer, or in plain words why there is none.
    fn good(self, s: &Service) -> Result<Reply> {
        if (300..400).contains(&self.status) || self.text.trim_start().starts_with('<') {
            bail!("{}", between(s));
        }
        if self.status == 200 { Ok(self) } else { Err(refused(s, self.status, &self.code, &self.text, "")) }
    }
}
fn head(r: &ureq::http::Response<ureq::Body>, name: &str) -> String {
    r.headers().get(name).and_then(|v| v.to_str().ok()).unwrap_or("").chars().filter(char::is_ascii_graphic).take(80).collect()
}

/// Goes the same way as the sentences do, so that what is wrong with that way shows up here too.
fn get(s: &Service, url: &str, key: &str) -> Result<Reply> {
    let asked = Instant::now();
    let mut r = ureq::http::Request::builder().uri(url).header("Accept", "application/json");
    for (k, v) in s.heads(key) {
        r = r.header(k, v);
    }
    let lost = |e: ureq::Error| anyhow!("{}", lost(s, &e, Duration::from_secs(15), false).0);
    let web = wire(url.starts_with("http://"));
    let mut a = web.run(web.configure_request(r.body(())?).timeout_global(Some(Duration::from_secs(15))).build()).map_err(lost)?;
    let (code, trace) = (head(&a, "x-fish-error-code"), head(&a, "x-fish-trace-id"));
    let text = a.body_mut().with_config().limit(10_000_000).read_to_string().map_err(lost)?;
    Ok(Reply { status: a.status().as_u16(), code, trace, text, took: asked.elapsed() })
}

/// Fish Audio lists its voices to anybody, even with a wrong key, so the key is asked about by itself.
fn may_speak(s: &Service, base: &str, key: &str) -> Result<()> {
    let a = get(s, &format!("{base}/apikey/self"), key)?;
    let known = known(s, &a);
    allowed(&a).and(known)
}
/// Whether the key is known there. Trouble at their end says nothing about it.
fn known(s: &Service, a: &Reply) -> Result<()> {
    if matches!(a.status, 401 | 403) { Err(refused(s, a.status, &a.code, &a.text, "")) } else { Ok(()) }
}
/// What the key may do is a list like tts:write, when the answer has one. It may have a limit on spending too.
fn allowed(a: &Reply) -> Result<()> {
    fn lists(v: &Value) -> Vec<&str> {
        match v {
            Value::Array(l) => l.iter().flat_map(|x| x.as_str().map_or_else(|| lists(x), |t| vec![t])).collect(),
            Value::Object(o) => o.values().filter(|x| !x.is_string()).flat_map(lists).collect(),
            _ => vec![],
        }
    }
    let v = a.json();
    let may: Vec<&str> = lists(&v).into_iter().filter(|t| t.contains(':')).collect();
    if a.status == 200 && !may.is_empty() && !may.contains(&"tts:write") {
        return Err(anyhow!(Final(NO_SPEECH.into())));
    }
    if v["spend_limit_exceeded"] == true {
        return Err(anyhow!(Final(LIMIT.into())));
    }
    Ok(())
}
const NO_SPEECH: &str = "This key isn't allowed to make speech. Make a new one on Fish Audio, with text to speech (tts:write) turned on.";
const LIMIT: &str = "This key has reached the limit on spending that was set for it. Raise it on Fish Audio, where the keys are, or make a new key.";
/// When a web page comes back instead of an answer.
fn between(s: &Service) -> String {
    format!("Something between this computer and {} answers with a web page of its own. That can be the sign-in page of a Wi-Fi, a web filter or an antivirus program.", s.name)
}

pub fn unlink(id: &str) -> Result<()> {
    keys::clear(&service(id).context("Pick a service first.")?.entry())
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Found {
    pub id: String,
    pub name: String,
    pub about: String,
    pub who: String,
}

/// Whether a voice is a woman's or a man's, as each service says it. Nothing when it doesn't.
fn who(id: &str, v: &Value) -> String {
    let said: Vec<String> = match id {
        "fish" => v["tags"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_lowercase).collect(),
        "eleven" => v["labels"]["gender"].as_str().map(str::to_lowercase).into_iter().collect(),
        _ => v["gender"].as_str().map(str::to_lowercase).into_iter().collect(),
    };
    let has = |l: &[&str]| said.iter().any(|s| l.contains(&s.as_str()));
    match (has(&["female", "woman", "feminine"]), has(&["male", "man", "masculine"])) {
        (true, false) => "woman",
        (false, true) => "man",
        _ => "",
    }
    .into()
}

/// Voices by name. Without a name, the ones that the service puts first. Fish Audio sorts them by tags too, and has pages.
pub fn search(id: &str, words: &str, tag: &str, page: u32) -> Result<Vec<Found>> {
    let s = service(id).context("Pick a service first.")?;
    let (key, tag) = (s.key()?, if tag.bytes().all(|b| b.is_ascii_lowercase()) { tag } else { "" });
    let all = find(s, &key, words.trim(), tag, page, 30)?;
    // Not every tag has voices that Fish Audio has the rights to. Then the public ones have to do.
    if all.is_empty() && !tag.is_empty() && page < 2 {
        return find(s, &key, tag, "", page, 30);
    }
    Ok(all)
}

fn find(s: &Service, key: &str, words: &str, tag: &str, page: u32, most: usize) -> Result<Vec<Found>> {
    find_at(s, &s.base(), key, words, tag, page, most)
}
fn find_at(s: &Service, base: &str, key: &str, words: &str, tag: &str, page: u32, most: usize) -> Result<Vec<Found>> {
    let q = crate::web::encode(words);
    let url = match (s.id, words.is_empty()) {
        // Without a name, only the ones that Fish Audio has the rights to.
        ("fish", true) => format!("{base}/model?page_size={most}&page_number={page}&language=en&licensed=true&sort_by=task_count{}", if tag.is_empty() { String::new() } else { format!("&tag={tag}") }),
        ("fish", _) => format!("{base}/model?page_size={most}&page_number={page}&language=en&title={q}"),
        ("eleven", true) => format!("{base}/v2/voices?page_size={most}&include_total_count=false"),
        ("eleven", _) => format!("{base}/v2/voices?page_size={most}&include_total_count=false&search={q}"),
        (_, true) => format!("{base}/voices?limit={most}&language=en"),
        _ => format!("{base}/voices?limit={most}&language=en&q={q}"),
    };
    Ok(listed(s.id, &get(s, &url, key)?.good(s)?.json()))
}

/// Takes the answer of each service apart.
fn listed(id: &str, v: &Value) -> Vec<Found> {
    let all = v[match id { "fish" => "items", "eleven" => "voices", _ => "data" }].as_array().cloned().unwrap_or_default();
    all.iter()
        .filter_map(|x| {
            let t = |k: &str| x[k].as_str().unwrap_or("").trim().to_string();
            let (code, name, about) = match id {
                "fish" => {
                    if x["type"].as_str().is_some_and(|k| k != "tts") || x["state"].as_str().is_some_and(|k| k != "trained") {
                        return None;
                    }
                    let by = x["author"]["nickname"].as_str().unwrap_or("");
                    let tags: Vec<&str> = x["tags"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|s| !matches!(s.to_lowercase().as_str(), "male" | "female")).take(3).collect();
                    (t("_id"), t("title"), if tags.is_empty() && !by.is_empty() { format!("by {by}") } else { tags.join(", ") })
                }
                "eleven" => {
                    let l = |k: &str| x["labels"][k].as_str().unwrap_or("").replace('_', " ");
                    (t("voice_id"), t("name"), [l("accent"), l("descriptive")].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "))
                }
                _ => (t("id"), t("name"), if t("tagline").is_empty() { t("description") } else { t("tagline") }),
            };
            (sound_id(&code) && !name.is_empty()).then(|| Found { id: code, name: name.chars().take(60).collect(), about: about.chars().take(80).collect(), who: who(id, x) })
        })
        .collect()
}

/// An ID becomes part of an address, so it holds letters, digits and dashes and nothing else.
pub fn sound_id(s: &str) -> bool {
    (8..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The voice in what was pasted: its ID, or a link that has the ID in it.
pub fn id_in(service: &str, pasted: &str) -> Option<String> {
    let p = pasted.trim();
    let like = |w: &str| match service {
        "fish" => w.len() == 32 && w.bytes().all(|b| b.is_ascii_hexdigit()),
        "eleven" => w.len() == 20 && w.bytes().all(|b| b.is_ascii_alphanumeric()),
        _ => w.len() == 36 && w.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-'),
    };
    if like(p) {
        return Some(p.into());
    }
    let own = match service { "fish" => "fish.audio", "eleven" => "elevenlabs.io", _ => "cartesia.ai" };
    let link = if p.contains("://") { p.to_string() } else { format!("https://{p}") };
    let h = crate::web::https(&link)?;
    if h != own && !h.ends_with(&format!(".{own}")) {
        return None;
    }
    link.split(['/', '?', '&', '=', '#']).find(|w| like(w)).map(String::from)
}

/// A name for a voice that came as a bare ID.
pub fn name_of(id: &str, voice: &str) -> Result<(String, String)> {
    let s = service(id).context("Pick a service first.")?;
    name_at(s, &s.base(), &s.key()?, voice)
}
fn name_at(s: &Service, base: &str, key: &str, voice: &str) -> Result<(String, String)> {
    let url = match s.id {
        "fish" => format!("{base}/model/{voice}"),
        "eleven" => format!("{base}/v1/voices/{voice}"),
        _ => format!("{base}/voices/{voice}"),
    };
    let a = get(s, &url, key)?;
    if matches!(a.status, 400 | 404 | 422) {
        bail!(Final(format!("{} doesn't know that voice. Check that it's public, or in your account.", s.name)));
    }
    let v = a.good(s)?.json();
    Ok((v[if s.id == "fish" { "title" } else { "name" }].as_str().unwrap_or("Voice").chars().take(60).collect(), who(s.id, &v)))
}

/// Something that trying again won't fix, like a wrong key.
#[derive(Debug)]
pub struct Final(pub String);
impl std::fmt::Display for Final {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Final {}

/// Their own words, without anything in it that could be a key.
fn clean(why: &str) -> String {
    cut(&why.split_whitespace().filter(|w| w.len() < 24 && !w.contains("sk-") && !w.contains("ek-")).collect::<Vec<_>>().join(" "))
}

/// In plain words why a service said no, and what to do. `model` is empty when it wasn't about speech.
fn refused(s: &Service, status: u16, code: &str, text: &str, model: &str) -> anyhow::Error {
    let n = s.name;
    let fish = s.id == "fish";
    let v: Value = serde_json::from_str(text).unwrap_or_default();
    let why = clean([&v["message"], &v["detail"]["message"], &v["error"]["message"], &v["error"], &v["title"]].into_iter().find_map(Value::as_str).unwrap_or(""));
    let code = if code.is_empty() { v["code"].as_str().or(v["reason"].as_str()).unwrap_or("") } else { code };
    let last = |t: String| anyhow!(Final(t.trim().to_string()));
    match status {
        403 if fish && (code.contains("scope") || text.contains("scope")) => last(if model.is_empty() { "This key isn't allowed to look up voices. Make a new one on Fish Audio, with text to speech (tts:write) and reading voices (models:read) turned on.".into() } else { NO_SPEECH.into() }),
        401 if fish => last("Fish Audio doesn't know this key. It's incomplete, or it was deleted there. Make a new one and copy it right away, because the whole key shows only once. It starts with sk-fish-.".into()),
        401 | 403 => last(format!("{n} doesn't accept the key. {why}")),
        402 if fish && code.contains("limit") => last(LIMIT.into()),
        402 if fish && model == FISH[0] => last("Fish Audio asks for credit, although Free is picked. Look at your account there, whether something is still open.".into()),
        402 => last(format!("{n} says there is no credit for this on your account. Credit for the app on its website doesn't count here.{}", if fish { " Pick Free under the voices, or add API credit there." } else { "" })),
        400 | 404 | 422 => last(format!("{n} can't use this voice. {why}")),
        429 => anyhow!("{n} is getting too many requests from your account. Wait a minute, and close other programs that use the same account."),
        _ => anyhow!("{n} isn't working right now ({status}). That's on their side, so try again later."),
    }
}

/// Looks up names as usual, with the older kind of address first. Where the newer kind leads nowhere, it would use up
/// nearly all of the time that there is to connect.
#[derive(Debug, Default)]
struct OldFirst(DefaultResolver);
impl Resolver for OldFirst {
    fn resolve(&self, uri: &ureq::http::Uri, config: &ureq::config::Config, wait: NextTimeout) -> std::result::Result<ResolvedSocketAddrs, ureq::Error> {
        let mut all = self.0.resolve(uri, config, wait)?;
        all.sort_by_key(|a| a.is_ipv6());
        Ok(all)
    }
}

/// One set of open connections for as long as the app runs, so that only the first sentence waits for one.
fn wire(near: bool) -> &'static ureq::Agent {
    static FAR: OnceLock<ureq::Agent> = OnceLock::new();
    static NEAR: OnceLock<ureq::Agent> = OnceLock::new();
    let make = |near: bool| {
        let tls = ureq::tls::TlsConfig::builder().root_certs(crate::web::roots()).build();
        let c = ureq::Agent::config_builder()
            .tls_config(tls)
            .user_agent("OpenShip")
            // Packed up, the first sound would wait for more of the sentence.
            .accept_encoding("identity")
            .http_status_as_error(false)
            // The key goes to nobody else.
            .max_redirects(0)
            // A router or firewall forgets a quiet connection after a while and tells nobody. The next sentence would
            // go into nothing.
            .max_idle_age(Duration::from_secs(45))
            .timeout_connect(Some(Duration::from_secs(8)))
            .timeout_global(Some(Duration::from_secs(60)));
        let c = if near { c.proxy(None).build() } else { c.build() };
        ureq::Agent::with_parts(c, DefaultConnector::new(), OldFirst::default())
    };
    if near { NEAR.get_or_init(|| make(true)) } else { FAR.get_or_init(|| make(false)) }
}

/// Whether a sentence may be asked for a second time.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Again {
    /// It would end the same way.
    No,
    /// It may have been made already, so a second time could cost a second time.
    IfFree,
    /// It was never made.
    Yes,
}

/// Why nothing came, in plain words.
fn lost(s: &Service, e: &ureq::Error, waited: Duration, free: bool) -> (String, Again) {
    use std::io::ErrorKind::*;
    use ureq::{Error as E, Timeout as T};
    let n = s.name;
    let away = format!("{n} can't be reached. A firewall, an antivirus program or a VPN may be in the way.");
    let unsafe_ = format!("There is no safe connection to {n}. Check that the date and time of this computer are right. An antivirus program or a web filter can be the reason too.");
    match e {
        E::HostNotFound | E::Timeout(T::Resolve) => (format!("This computer doesn't find {n} on the internet. Check your internet."), Again::Yes),
        E::Timeout(T::Connect) | E::ConnectionFailed => (away, Again::Yes),
        E::Tls(_) | E::Rustls(_) => (unsafe_, Again::Yes),
        E::InvalidProxyUrl | E::ConnectProxyFailed(_) => (format!("The proxy that is set on this computer doesn't let {n} through."), Again::No),
        E::Timeout(_) => (format!("{n} is there, but nothing came back within {} seconds.{}", waited.as_secs(), if free { " Its free model can be busy. Try again in a few minutes." } else { "" }), Again::IfFree),
        E::Io(e) if matches!(e.kind(), ConnectionRefused | HostUnreachable | NetworkUnreachable | NetworkDown | AddrNotAvailable) => (away, Again::Yes),
        E::Io(e) if e.kind() == InvalidData => (unsafe_, Again::Yes),
        _ => (format!("The connection to {n} was cut off."), Again::IfFree),
    }
}

/// What is sent for one sentence: the address, one more header, and the rest. `calm` is for the second try. It asks
/// the same model, which costs the same, to take a little more time.
fn letter(s: &Service, base: &str, voice: &str, model: &str, text: &str, pace: f32, calm: bool) -> (String, Option<(&'static str, String)>, Value) {
    match s.id {
        "fish" => {
            // A name that Fish Audio doesn't know would be billed as the paid model.
            let m = FISH.iter().find(|m| **m == model).unwrap_or(&FISH[0]);
            let latency = match (*m == FISH[1], calm) { (true, false) => "low", (false, true) => "normal", _ => "balanced" };
            let mut b = json!({ "text": text, "reference_id": voice, "format": "pcm", "sample_rate": RATE, "latency": latency, "normalize": false });
            if pace != 1.0 {
                b["prosody"] = json!({ "speed": two(pace) });
            }
            (format!("{base}/v1/tts"), Some(("model", m.to_string())), b)
        }
        "eleven" => (format!("{base}/v1/text-to-speech/{voice}/stream?output_format=pcm_{RATE}"), None, json!({ "text": text, "model_id": "eleven_flash_v2_5", "voice_settings": { "speed": two(pace) } })),
        _ => (format!("{base}/tts/bytes"), None, json!({ "model_id": "sonic-3.6", "transcript": text, "voice": { "id": voice }, "language": "en", "output_format": { "container": "raw", "encoding": "pcm_s16le", "sample_rate": RATE }, "generation_config": { "speed": two(pace) } })),
    }
}
fn two(n: f32) -> f64 {
    (f64::from(n) * 100.0).round() / 100.0
}

/// How long the first sound may take: once, and the second time where there is one.
const WAITS: [Duration; 2] = [Duration::from_secs(15), Duration::from_secs(20)];

/// Asks for a sentence, and hands on each bit of sound as it arrives. What goes wrong comes back in words for a person.
pub fn speak(id: &str, voice: &str, model: &str, text: &str, pace: f32, on: &mut dyn FnMut(Vec<f32>)) -> Result<()> {
    let s = service(id).context("Pick a service first.")?;
    if !sound_id(voice) {
        bail!(Final("That voice has no ID.".into()));
    }
    let key = s.key().map_err(|e| anyhow!(Final(e.to_string())))?;
    speak_at(s, &s.base(), &key, WAITS, (voice, model, text, pace), on)
}

/// A second try is only for what may pass, and never where the same words could cost twice.
fn speak_at(s: &Service, base: &str, key: &str, waits: [Duration; 2], what: (&str, &str, &str, f32), on: &mut dyn FnMut(Vec<f32>)) -> Result<()> {
    let free = s.id == "fish" && what.1 != FISH[1];
    let mut begun = false;
    // Where there is no second try after a long wait, the first one gets its time too.
    let first = if free { waits[0] } else { waits[0] + waits[1] };
    let (why, again) = match once(s, base, key, first, what, false, &mut |p| { begun = true; on(p) }) {
        Ok(()) => return Ok(()),
        Err(e) => e,
    };
    if begun || !(again == Again::Yes || again == Again::IfFree && free) {
        return Err(why);
    }
    std::thread::sleep(Duration::from_millis(700));
    once(s, base, key, waits[1], what, true, on).map_err(|e| e.0)
}

fn once(s: &Service, base: &str, key: &str, wait: Duration, (voice, model, text, pace): (&str, &str, &str, f32), calm: bool, on: &mut dyn FnMut(Vec<f32>)) -> std::result::Result<(), (anyhow::Error, Again)> {
    let (url, more, body) = letter(s, base, voice, model, text, pace, calm);
    let mut r = ureq::http::Request::builder().method("POST").uri(&url).header("Content-Type", "application/json").header("Accept", "*/*");
    for (k, v) in s.heads(key).into_iter().chain(more) {
        r = r.header(k, v);
    }
    let gone = |e: ureq::Error| { let (t, a) = lost(s, &e, wait, s.id == "fish" && model != FISH[1]); (anyhow!(t), a) };
    let r = r.body(body.to_string()).map_err(|_| (anyhow!(Final("That key has an odd letter in it. Put it in again.".into())), Again::No))?;
    let web = wire(url.starts_with("http://"));
    let mut a = web.run(web.configure_request(r).timeout_recv_response(Some(wait)).build()).map_err(gone)?;
    let status = a.status().as_u16();
    let page = (300..400).contains(&status) || head(&a, "content-type").contains("html");
    if page {
        return Err((anyhow!(between(s)), Again::No));
    }
    if status != 200 {
        let code = head(&a, "x-fish-error-code");
        let why = a.body_mut().with_config().limit(20_000).read_to_string().unwrap_or_default();
        let again = match status { 429 | 503 => Again::Yes, 408 | 500.. => Again::IfFree, _ => Again::No };
        return Err((refused(s, status, &code, &why, model), again));
    }
    if head(&a, "content-type").contains("json") {
        let t = a.body_mut().with_config().limit(20_000).read_to_string().unwrap_or_default();
        let v: Value = serde_json::from_str(&t).unwrap_or_default();
        let why = clean(v["message"].as_str().unwrap_or(""));
        return Err((anyhow!("{}", format!("{} sent a message instead of sound. {why}", s.name).trim()), Again::No));
    }
    // A minute is far more than any sentence.
    let mut from = a.body_mut().as_reader().take(RATE as u64 * 2 * 60);
    let mut buf = [0; 8192];
    let (mut odd, mut any): (Option<u8>, bool) = (None, false);
    loop {
        let n = from.read(&mut buf).map_err(|_| (anyhow!("{} broke off in the middle of a sentence.", s.name), Again::IfFree))?;
        if n == 0 {
            return if any { Ok(()) } else { Err((anyhow!("{} answered, but there was no sound in it.", s.name), Again::IfFree)) };
        }
        if !any && [&b"<!"[..], b"<ht", b"<HT", b"<?x"].iter().any(|k| buf[..n].starts_with(k)) {
            return Err((anyhow!(between(s)), Again::No));
        }
        if !any && [&b"RIFF"[..], b"ID3", b"OggS"].iter().any(|k| buf[..n].starts_with(k)) {
            return Err((anyhow!("{} sent sound of a kind that wasn't asked for.", s.name), Again::No));
        }
        any = true;
        on(samples(&mut odd, &buf[..n]));
    }
}

/// One line of "Test Fish Audio".
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Step {
    pub what: &'static str,
    /// "yes", "no", or "maybe" for something that couldn't be found out and doesn't stop the test.
    pub how: &'static str,
    pub text: String,
    /// The numbers behind it, for the text to copy. There is never a key in it.
    pub more: String,
}
impl Step {
    pub fn new(what: &'static str, how: &'static str, text: impl Into<String>) -> Step {
        Step { what, how, text: text.into(), more: String::new() }
    }
}
/// What the test says.
pub const TEST: &str = "This is the voice that reads to you.";

/// Goes through everything that has to be right for Fish Audio, one after the other, and stops at what is wrong. Gives
/// back the voice and its test sentence. Without a voice it takes the first one there.
pub fn check(voice: &str, model: &str, on: &mut dyn FnMut(Step)) -> Option<(String, Vec<f32>)> {
    let s = service("fish")?;
    let key = match s.key() {
        Ok(k) => k,
        Err(e) => {
            on(Step::new("Your key", "no", e.to_string()));
            return None;
        }
    };
    check_at(s, &s.base(), &key, WAITS, voice, model, on)
}
fn check_at(s: &Service, base: &str, key: &str, waits: [Duration; 2], voice: &str, model: &str, on: &mut dyn FnMut(Step)) -> Option<(String, Vec<f32>)> {
    let secs = |d: Duration| format!("{:.1} seconds", d.as_secs_f32());
    let free = model != FISH[1];
    let mut step = |what, how, text: String, more: String| on(Step { more, ..Step::new(what, how, text) });
    let here = "The internet address";
    let a = match get(s, &format!("{base}/apikey/self"), key) {
        Ok(a) => a,
        Err(e) => { step(here, "no", e.to_string(), String::new()); return None }
    };
    let more = [format!("{}", a.status), a.code.clone(), a.trace.clone()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
    if (300..400).contains(&a.status) || a.text.trim_start().starts_with('<') {
        step(here, "no", between(s), more);
        return None;
    }
    step(here, "yes", format!("api.fish.audio answered in {}.", secs(a.took)), String::new());
    match (known(s, &a), a.status) {
        (Err(e), _) => { step("Your key", "no", e.to_string(), more); return None }
        (_, 200) => step("Your key", "yes", "Fish Audio knows it.".into(), more),
        _ => step("Your key", "maybe", "Fish Audio couldn't say right now. The test goes on.".into(), more),
    }
    if let Err(e) = allowed(&a) {
        step("Making speech", "no", e.to_string(), String::new());
        return None;
    }
    if a.status == 200 {
        step("Making speech", "yes", "The key may do it.".into(), String::new());
    }
    if free {
        step("Cost", "yes", "Free is picked, so no credit is needed.".into(), String::new());
    } else {
        // How much is left is only a hint, because a plan there pays too. The sentence below shows it for sure.
        let left = get(s, &format!("{base}/wallet/self/api-credit"), key).and_then(|a| a.good(s)).ok().and_then(|a| { let c = &a.json()["credit"]; c.as_f64().or_else(|| c.as_str()?.parse::<f64>().ok()) });
        match left {
            Some(c) if c > 0.0 => step("Cost", "yes", format!("Paid is picked, and there are {c:.2} dollars of API credit."), String::new()),
            Some(_) => step("Cost", "maybe", "Paid is picked, and there is no API credit. It works only if a plan there pays for it.".into(), String::new()),
            None => step("Cost", "maybe", "Paid is picked. How much credit is left couldn't be found out.".into(), String::new()),
        }
    }
    let mut voice = voice.to_string();
    if voice.is_empty() {
        match find_at(s, base, key, "", "", 1, 1).map(|l| l.into_iter().next()) {
            Ok(Some(v)) => { step("The voice", "yes", format!("You haven't picked one yet, so this tries {}.", v.name), v.id.clone()); voice = v.id; }
            Ok(None) => { step("The voice", "no", "Fish Audio showed no voices. Pick one below first.".into(), String::new()); return None }
            Err(e) => { step("The voice", "no", e.to_string(), String::new()); return None }
        }
    } else {
        match name_at(s, base, key, &voice) {
            Ok((name, _)) => step("The voice", "yes", format!("{name} is there."), voice.clone()),
            Err(e) if e.to_string().contains("doesn't know that voice") => { step("The voice", "no", format!("{e} Pick another one below."), voice); return None }
            Err(e) => step("The voice", "maybe", e.to_string(), voice.clone()),
        }
    }
    let (asked, mut first, mut sound) = (Instant::now(), None, vec![]);
    let r = speak_at(s, base, key, waits, (&voice, model, TEST, 1.0), &mut |p| { first.get_or_insert_with(|| asked.elapsed()); sound.extend(p); });
    let what = "A test sentence";
    if let Err(e) = r {
        step(what, "no", e.to_string(), format!("after {}", secs(asked.elapsed())));
        return None;
    }
    if sound.iter().all(|x| x.abs() < 0.002) {
        step(what, "no", "It came back, but it's only silence. Pick another voice.".into(), String::new());
        return None;
    }
    let (first, all) = (first.unwrap_or_default(), sound.len() as f32 / RATE as f32);
    step(what, "yes", format!("The first sound came after {}{}", secs(first), if first > Duration::from_secs(5) { ". That's slow, so while you pack, a voice on this computer often says it instead." } else { "." }), format!("{all:.1} seconds of sound, all of it after {}", secs(asked.elapsed())));
    Some((voice, sound))
}

/// Bytes come in pieces of any length, so half a sample may have to wait for its other half.
fn samples(odd: &mut Option<u8>, b: &[u8]) -> Vec<f32> {
    let all: Vec<u8> = odd.take().into_iter().chain(b.iter().copied()).collect();
    if all.len() % 2 == 1 {
        *odd = all.last().copied();
    }
    all.chunks_exact(2).map(|c| f32::from(i16::from_le_bytes([c[0], c[1]])) / 32768.0).collect()
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_the_key_out_of_what_was_copied() {
        for t in ["sk-fish-aB3_x-9", " sk-fish-aB3_x-9\n", "Authorization: Bearer sk-fish-aB3_x-9", "FISH_API_KEY=\"sk-fish-aB3_x-9\"", "`sk-fish-aB3_x-9`"] {
            assert_eq!(bare_key("fish", t), "sk-fish-aB3_x-9", "{t}");
        }
        assert_eq!(bare_key("fish", " 0123456789abcdef "), "0123456789abcdef");
        assert_eq!(bare_key("eleven", "'sk_1'"), "sk_1");
        assert!(link("fish", "sk-fish-ab****cd").unwrap_err().to_string().contains("only part of the key"));
        assert!(link("fish", "ek-fish-abc").unwrap_err().to_string().contains("only once"));
        let fish = service("fish").unwrap();
        assert!(refused(fish, 401, "", r#"{"message":"Invalid Token"}"#, "").to_string().contains("copy it right away"));
        assert!(refused(fish, 403, "", r#"{"code":"insufficient_scope"}"#, FISH[0]).to_string().contains("tts:write"));
    }

    #[test]
    fn reads_ids_and_links() {
        let id = "9a9cf47702da476aa4629e2506d4a857";
        for t in [id.to_string(), format!(" {id}\n"), format!("https://fish.audio/m/{id}"), format!("https://fish.audio/m/{id}/?x=1"), format!("fish.audio/app/text-to-speech/?modelId={id}&version=1")] {
            assert_eq!(id_in("fish", &t).as_deref(), Some(id), "{t}");
        }
        for t in ["", "hello", "https://example.com/m/9a9cf47702da476aa4629e2506d4a857", "https://fish.audio.example.com/m/9a9cf47702da476aa4629e2506d4a857", "https://fish.audio/", "../../../wallet"] {
            assert_eq!(id_in("fish", t), None, "{t}");
        }
        assert_eq!(id_in("eleven", "21m00Tcm4TlvDq8ikWAM").as_deref(), Some("21m00Tcm4TlvDq8ikWAM"));
        assert_eq!(id_in("cartesia", "694f9389-aac1-45b6-b726-9d9369183238").as_deref(), Some("694f9389-aac1-45b6-b726-9d9369183238"));
    }

    #[test]
    fn asks_each_service_in_its_own_way() {
        let s = |id: &str| service(id).unwrap();
        let (url, head, b) = letter(s("fish"), "https://x", "abc", "nonsense", "Two mugs.", 1.0, false);
        assert_eq!((url.as_str(), head), ("https://x/v1/tts", Some(("model", "s3-pro-free".to_string()))));
        assert!(b["format"] == "pcm" && b["latency"] == "balanced" && b["prosody"].is_null() && b["text"] == "Two mugs.");
        assert_eq!(letter(s("fish"), "", "abc", "s3-pro", "x", 1.1, false).2["prosody"]["speed"], 1.1);
        assert_eq!(letter(s("fish"), "", "abc", "s3-pro", "x", 1.0, false).2["latency"], "low");
        assert!(letter(s("eleven"), "https://x", "abc", "", "x", 1.05, false).0.ends_with("/abc/stream?output_format=pcm_24000"));
        assert_eq!(letter(s("cartesia"), "", "abc", "", "x", 1.05, false).2["generation_config"]["speed"], 1.05);
        // The free model only knows one speed, and the others have their limits.
        assert_eq!((s("fish").pace(1.3, FISH[0]), s("fish").pace(1.3, FISH[1]), s("eleven").pace(1.5, "")), (1.0, 1.3, 1.2));
    }

    #[test]
    fn takes_lists_apart() {
        let v = json!({ "items": [{ "_id": "9a9cf47702da476aa4629e2506d4a857", "type": "tts", "state": "trained", "title": "Calm reader", "tags": ["calm", "male"] }, { "_id": "../x", "title": "Bad" }, { "_id": "9a9cf47702da476aa4629e2506d4a858", "state": "training", "title": "Not yet" }] });
        assert_eq!(listed("fish", &v), [Found { id: "9a9cf47702da476aa4629e2506d4a857".into(), name: "Calm reader".into(), about: "calm".into(), who: "man".into() }]);
        assert_eq!(listed("eleven", &json!({ "voices": [{ "voice_id": "21m00Tcm4TlvDq8ikWAM", "name": "Someone", "labels": { "accent": "american" } }] }))[0].about, "american");
        assert!(listed("cartesia", &Value::Null).is_empty());
    }

    #[test]
    fn half_a_sample_waits_for_the_rest() {
        let mut odd = None;
        assert_eq!(samples(&mut odd, &[0, 0x40, 0]), [0.5]);
        assert_eq!(samples(&mut odd, &[0xc0]), [-0.5]);
        assert!(odd.is_none());
        assert!(refused(&ALL[0], 401, "", "{}", "").downcast_ref::<Final>().is_some() && refused(&ALL[0], 503, "", "", "").downcast_ref::<Final>().is_none());
    }

    // A pretend Fish Audio, for everything that can go wrong there. Nothing in here goes out to the internet.

    use std::io::Write;
    use std::sync::{Arc, Mutex};
    const KEY: &str = "sk-fish-pretend-0123456789";
    const VOICE: &str = "9a9cf47702da476aa4629e2506d4a857";
    type Asked = Arc<Mutex<Vec<String>>>;

    /// Answers the n-th request for speech with what `say` writes, and everything else as the real one would.
    fn fish(say: impl Fn(usize, &mut std::net::TcpStream) + Send + Sync + 'static) -> (String, Asked) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let (asked, say): (Asked, _) = (Asked::default(), Arc::new(say));
        let all = asked.clone();
        std::thread::spawn(move || for c in l.incoming() {
            let (mut c, all, say) = (c.unwrap(), all.clone(), say.clone());
            std::thread::spawn(move || {
                let (mut b, mut one) = (vec![], [0; 1]);
                while !b.ends_with(b"\r\n\r\n") && c.read(&mut one).unwrap_or(0) == 1 { b.push(one[0]); }
                let top = String::from_utf8_lossy(&b).to_string();
                let size = top.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
                let mut body = vec![0; size];
                let _ = c.read_exact(&mut body);
                let speech = top.starts_with("POST /v1/tts");
                let n = { let mut a = all.lock().unwrap(); a.push(format!("{top}{}", String::from_utf8_lossy(&body))); a.iter().filter(|a| a.starts_with("POST")).count() };
                if speech { return say(n, &mut c) }
                let path = top.split(' ').nth(1).unwrap_or("");
                let known = top.contains(KEY);
                match path.split('?').next().unwrap() {
                    "/apikey/self" if !known => reply(&mut c, 401, "application/json", r#"{"status":401,"message":"Invalid Token"}"#),
                    "/apikey/self" => reply(&mut c, 200, "application/json", r#"{"key_type":"classic","scopes":[],"effective_scopes":["tts:write","models:read"]}"#),
                    "/wallet/self/api-credit" => reply(&mut c, 200, "application/json", r#"{"credit":"4.2"}"#),
                    "/model" => reply(&mut c, 200, "application/json", &format!(r#"{{"items":[{{"_id":"{VOICE}","type":"tts","state":"trained","title":"Calm reader"}}]}}"#)),
                    p if p.ends_with(VOICE) => reply(&mut c, 200, "application/json", r#"{"title":"Calm reader"}"#),
                    _ => reply(&mut c, 404, "application/json", r#"{"message":"Model not found"}"#),
                }
            });
        });
        (base, asked)
    }
    fn reply(c: &mut std::net::TcpStream, status: u16, kind: &str, text: &str) {
        let _ = c.write_all(format!("HTTP/1.1 {status} X\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len()).as_bytes());
    }
    /// Sound in pieces, with a wait between them.
    fn sound(c: &mut std::net::TcpStream, pieces: usize, gap: u64) {
        let _ = c.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: audio/pcm\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n");
        for _ in 0..pieces {
            let _ = c.write_all(b"960\r\n").and_then(|()| c.write_all(&[0x10; 2400])).and_then(|()| c.write_all(b"\r\n"));
            std::thread::sleep(Duration::from_millis(gap));
        }
        let _ = c.write_all(b"0\r\n\r\n");
    }
    /// What came of it: how many samples, when the first one came, and what was wrong.
    fn ask(base: &str, model: &str) -> (usize, Duration, String) {
        let (mut n, mut first, at) = (0, None, Instant::now());
        let waits = [Duration::from_millis(400), Duration::from_millis(900)];
        let r = speak_at(service("fish").unwrap(), base, KEY, waits, (VOICE, model, "Two mugs.", 1.0), &mut |p| { first.get_or_insert(at.elapsed()); n += p.len(); });
        (n, first.unwrap_or_default(), r.map_or_else(|e| e.to_string(), |()| String::new()))
    }
    fn posts(a: &Asked) -> usize {
        a.lock().unwrap().iter().filter(|a| a.starts_with("POST")).count()
    }

    #[test]
    fn sound_is_handed_on_while_it_is_made() {
        let (base, asked) = fish(|_, c| sound(c, 10, 60));
        let (n, first, why) = ask(&base, FISH[0]);
        assert!(n == 12000 && first < Duration::from_millis(300) && why.is_empty(), "{n} {first:?} {why}");
        let a = asked.lock().unwrap()[0].to_lowercase();
        assert!(a.contains("\r\nmodel: s3-pro-free\r\n") && a.contains("accept-encoding: identity") && !a.contains("gzip") && a.contains("\"latency\":\"balanced\""), "{a}");
    }

    #[test]
    fn a_slow_start_gets_a_second_try_only_where_it_costs_nothing() {
        let slow = |n: usize, c: &mut std::net::TcpStream| { if n == 1 { std::thread::sleep(Duration::from_millis(800)); } sound(c, 2, 1) };
        let (base, asked) = fish(slow);
        let (n, _, why) = ask(&base, FISH[0]);
        assert!(n == 2400 && why.is_empty() && posts(&asked) == 2, "{n} {why}");
        let a = asked.lock().unwrap();
        // Still the free model, with more time to think.
        assert!(a.iter().all(|a| a.contains("model: s3-pro-free\r\n")) && a[1].contains("\"latency\":\"normal\""));
        // The paid one waits as long, and asks once.
        let (base, asked) = fish(slow);
        assert!(ask(&base, FISH[1]).0 == 2400 && posts(&asked) == 1);
        let (base, asked) = fish(|_, _| std::thread::sleep(Duration::from_secs(3)));
        let (n, _, why) = ask(&base, FISH[0]);
        assert!(n == 0 && why.contains("nothing came back within") && why.contains("busy") && posts(&asked) == 2, "{why}");
    }

    #[test]
    fn every_no_has_its_own_reason() {
        for (status, code, kind, text, tries, want) in [
            (401, "", "application/json", r#"{"status":401,"message":"Invalid Token"}"#, 1, "doesn't know this key"),
            (402, "insufficient_balance", "application/json", r#"{"message":"no"}"#, 1, "although Free is picked"),
            (402, "api_key_spend_limit_exceeded", "application/json", "{}", 1, "limit on spending"),
            (403, "insufficient_scope", "application/json", "{}", 1, "tts:write"),
            (404, "", "application/json", r#"{"message":"Model not found sk-fish-abc"}"#, 1, "can't use this voice. Model not found"),
            (429, "concurrency_exceeded", "application/json", "{}", 2, "too many requests"),
            (503, "", "text/plain", "busy", 2, "isn't working right now (503)"),
            (200, "", "audio/pcm", "", 2, "no sound in it"),
            (200, "", "text/html; charset=utf-8", "<!doctype html>Sign in", 1, "web page of its own"),
            (200, "", "application/octet-stream", "<!doctype html>Sign in", 1, "web page of its own"),
            (302, "", "text/plain", "", 1, "web page of its own"),
            (200, "", "application/json", r#"{"message":"Try later"}"#, 1, "instead of sound. Try later"),
        ] {
            let (base, asked) = fish(move |_, c| reply(c, status, &format!("{kind}\r\nx-fish-error-code: {code}"), text));
            let (n, _, why) = ask(&base, FISH[0]);
            assert!(n == 0 && why.contains(want) && !why.contains("sk-fish-a") && posts(&asked) == tries, "{status} {code}: {why} after {}", posts(&asked));
        }
        // Paid, without credit.
        let (base, _) = fish(|_, c| reply(c, 402, "application/json", "{}"));
        assert!(ask(&base, FISH[1]).2.contains("Pick Free"));
        // One that broke off isn't started again, because the beginning was already heard.
        let (base, asked) = fish(|_, c| { let _ = c.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: audio/pcm\r\nContent-Length: 90000\r\n\r\n"); let _ = c.write_all(&[0x10; 4000]); });
        let (n, _, why) = ask(&base, FISH[0]);
        assert!(n == 2000 && why.contains("in the middle") && posts(&asked) == 1, "{n} {why}");
        // Nobody there at all.
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        assert!(ask(&format!("http://{l}"), FISH[0]).2.contains("can't be reached"));
    }

    #[test]
    fn the_test_names_the_step_that_fails() {
        let go = |base: &str, key: &str, voice: &str, model: &str| {
            let mut all = vec![];
            let r = check_at(service("fish").unwrap(), base, key, [Duration::from_millis(400); 2], voice, model, &mut |s| all.push(s));
            assert!(!format!("{all:?}").contains(key));
            (all, r)
        };
        let how = |a: &[Step]| a.iter().map(|s| s.how).collect::<Vec<_>>().join(" ");
        let (base, _) = fish(|_, c| sound(c, 4, 1));
        let (a, r) = go(&base, KEY, VOICE, FISH[0]);
        assert_eq!(how(&a), "yes yes yes yes yes yes", "{a:?}");
        assert!(a[3].text.contains("Free") && a[4].text.contains("Calm reader") && r.unwrap().1.len() == 4800);
        // Without a voice, the first one there. Paid shows what is left.
        let (a, r) = go(&base, KEY, "", FISH[1]);
        assert!(a[3].text.contains("4.20 dollars") && a[4].text.contains("tries Calm reader") && r.unwrap().0 == VOICE, "{a:?}");
        let (a, r) = go(&base, "sk-fish-wrong-key-000000", VOICE, FISH[0]);
        assert!(how(&a) == "yes no" && a[1].text.contains("doesn't know this key") && a[1].more == "401" && r.is_none(), "{a:?}");
        let (a, _) = go(&base, KEY, "9a9cf47702da476aa4629e2506d4a000", FISH[0]);
        assert!(how(&a) == "yes yes yes yes no" && a[4].text.contains("doesn't know that voice"), "{a:?}");
        let (base, _) = fish(|_, c| reply(c, 402, "application/json", "{}"));
        let (a, _) = go(&base, KEY, VOICE, FISH[1]);
        assert!(how(&a) == "yes yes yes yes yes no" && a[5].text.contains("no credit"), "{a:?}");
    }

    #[test]
    fn a_key_without_reading_voices_says_so() {
        let fish = service("fish").unwrap();
        assert!(refused(fish, 403, "api_key_scope_forbidden", "{}", "").to_string().contains("models:read"));
        let r = |t: &str| Reply { status: 200, code: String::new(), trace: String::new(), text: t.into(), took: Duration::ZERO };
        assert!(allowed(&r(r#"{"scopes":[],"effective_scopes":["models:read"]}"#)).unwrap_err().to_string().contains("tts:write"));
        assert!(allowed(&r(r#"{"effective_scopes":["tts:write"],"spend_limit_exceeded":true}"#)).unwrap_err().to_string().contains("limit on spending"));
        assert!(allowed(&r(r#"{"scopes":[]}"#)).is_ok() && allowed(&r("")).is_ok());
    }
}
