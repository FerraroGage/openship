//! Voices that live on somebody else's computer, used with the person's own key.
//!
//! Every one of them gets a sentence and sends raw sound back while it is still being made. voices.rs decides
//! which sentences may go there, and what happens when they don't come back in time.

use crate::web::{ask_within, cut, host, keys};
use anyhow::{anyhow, bail, Context, Result};
use serde::Serialize;
use serde_json::{json, Value};
use std::io::Read;
use std::sync::OnceLock;
use std::time::Duration;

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
    pub fn linked(&self) -> bool {
        self.key().is_ok()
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
        may_speak(s, key)?;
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

/// Fish Audio lists its voices to anybody, even with a wrong key, so the key is asked about by itself.
fn may_speak(s: &Service, key: &str) -> Result<()> {
    let head = format!("Bearer {key}");
    let a = ask_within(s.name, "GET", &format!("{}/apikey/self", s.base()), &[("Authorization", &head)], None, 15)?;
    if matches!(a.status, 401 | 403) {
        return Err(refused(s, a.status, &a.text));
    }
    // What it may do is a list like tts:write, when the answer has one.
    fn lists(v: &Value) -> Vec<&str> {
        match v {
            Value::Array(l) => l.iter().flat_map(|x| x.as_str().map_or_else(|| lists(x), |t| vec![t])).collect(),
            Value::Object(o) => o.values().filter(|x| !x.is_string()).flat_map(lists).collect(),
            _ => vec![],
        }
    }
    let v: Value = serde_json::from_str(&a.text).unwrap_or_default();
    let may: Vec<&str> = lists(&v).into_iter().filter(|t| t.contains(':')).collect();
    if a.ok() && !may.is_empty() && !may.contains(&"tts:write") {
        return Err(anyhow!(Final(NO_SPEECH.into())));
    }
    Ok(())
}
const NO_SPEECH: &str = "This key isn't allowed to make speech. Make a new one on Fish Audio, with text to speech (tts:write) turned on.";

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
    let q = crate::web::encode(words);
    let base = s.base();
    let url = match (s.id, words.is_empty()) {
        // Without a name, only the ones that Fish Audio has the rights to.
        ("fish", true) => format!("{base}/model?page_size={most}&page_number={page}&language=en&licensed=true&sort_by=task_count{}", if tag.is_empty() { String::new() } else { format!("&tag={tag}") }),
        ("fish", _) => format!("{base}/model?page_size={most}&page_number={page}&language=en&title={q}"),
        ("eleven", true) => format!("{base}/v2/voices?page_size={most}&include_total_count=false"),
        ("eleven", _) => format!("{base}/v2/voices?page_size={most}&include_total_count=false&search={q}"),
        (_, true) => format!("{base}/voices?limit={most}&language=en"),
        _ => format!("{base}/voices?limit={most}&language=en&q={q}"),
    };
    let heads = s.heads(key);
    let heads: Vec<(&str, &str)> = heads.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let a = ask_within(s.name, "GET", &url, &heads, None, 15)?;
    if !a.ok() {
        return Err(refused(s, a.status, &a.text));
    }
    Ok(listed(s.id, &a.json()))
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
    let base = s.base();
    let url = match s.id {
        "fish" => format!("{base}/model/{voice}"),
        "eleven" => format!("{base}/v1/voices/{voice}"),
        _ => format!("{base}/voices/{voice}"),
    };
    let heads = s.heads(&s.key()?);
    let heads: Vec<(&str, &str)> = heads.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let a = ask_within(s.name, "GET", &url, &heads, None, 15)?;
    if matches!(a.status, 400 | 404 | 422) {
        bail!("{} doesn't know that voice. Check that it's public, or in your account.", s.name);
    }
    if !a.ok() {
        return Err(refused(s, a.status, &a.text));
    }
    let v = a.json();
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

fn refused(s: &Service, status: u16, text: &str) -> anyhow::Error {
    let n = s.name;
    let v: Value = serde_json::from_str(text).unwrap_or_default();
    let why = [&v["message"], &v["detail"]["message"], &v["error"]["message"], &v["error"], &v["title"]].into_iter().find_map(Value::as_str).unwrap_or("");
    match status {
        403 if s.id == "fish" && text.contains("scope") => anyhow!(Final(NO_SPEECH.into())),
        401 if s.id == "fish" => anyhow!(Final("Fish Audio doesn't know this key. It's incomplete, or it was deleted there. Make a new one and copy it right away, because the whole key shows only once. It starts with sk-fish-.".into())),
        401 | 403 => anyhow!(Final(format!("{n} doesn't accept the key. {}", cut(why)).trim().to_string())),
        402 => anyhow!(Final(format!("{n} says there is no credit for this on your account. Credit for the app on its website doesn't count here.{}", if s.id == "fish" { " Pick Free under the voices, or add API credit there." } else { "" }))),
        400 | 404 | 422 => anyhow!(Final(format!("{n} can't use this voice. {}", cut(why)).trim().to_string())),
        429 => anyhow!("{n} is getting too many requests from your account."),
        _ => anyhow!("{n} isn't working right now ({status})."),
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
            .http_status_as_error(false)
            .max_redirects(0)
            .max_idle_age(Duration::from_secs(240))
            .timeout_connect(Some(Duration::from_secs(4)))
            .timeout_recv_response(Some(Duration::from_secs(12)))
            .timeout_global(Some(Duration::from_secs(40)));
        if near { c.proxy(None).build().into() } else { c.build().into() }
    };
    if near { NEAR.get_or_init(|| make(true)) } else { FAR.get_or_init(|| make(false)) }
}

/// What is sent for one sentence: the address, one more header, and the rest.
fn letter(s: &Service, base: &str, voice: &str, model: &str, text: &str, pace: f32) -> (String, Option<(&'static str, String)>, Value) {
    match s.id {
        "fish" => {
            let mut b = json!({ "text": text, "reference_id": voice, "format": "pcm", "sample_rate": RATE, "latency": if model == FISH[1] { "low" } else { "balanced" }, "normalize": false });
            if pace != 1.0 {
                b["prosody"] = json!({ "speed": two(pace) });
            }
            // A name that Fish Audio doesn't know would be billed as the paid model.
            let m = FISH.iter().find(|m| **m == model).unwrap_or(&FISH[0]);
            (format!("{base}/v1/tts"), Some(("model", m.to_string())), b)
        }
        "eleven" => (format!("{base}/v1/text-to-speech/{voice}/stream?output_format=pcm_{RATE}"), None, json!({ "text": text, "model_id": "eleven_flash_v2_5", "voice_settings": { "speed": two(pace) } })),
        _ => (format!("{base}/tts/bytes"), None, json!({ "model_id": "sonic-3.6", "transcript": text, "voice": { "id": voice }, "language": "en", "output_format": { "container": "raw", "encoding": "pcm_s16le", "sample_rate": RATE }, "generation_config": { "speed": two(pace) } })),
    }
}
fn two(n: f32) -> f64 {
    (f64::from(n) * 100.0).round() / 100.0
}

/// Asks for a sentence, and hands on each bit of sound as it arrives.
pub fn speak(id: &str, voice: &str, model: &str, text: &str, pace: f32, on: &mut dyn FnMut(Vec<f32>)) -> Result<()> {
    let s = service(id).context("Pick a service first.")?;
    if !sound_id(voice) {
        bail!(Final("That voice has no ID.".into()));
    }
    let key = s.key().map_err(|e| anyhow!(Final(e.to_string())))?;
    let (url, more, body) = letter(s, &s.base(), voice, model, text, pace);
    let mut r = ureq::http::Request::builder().method("POST").uri(&url).header("Content-Type", "application/json").header("Accept", "*/*");
    for (k, v) in s.heads(&key).into_iter().chain(more) {
        r = r.header(k, v);
    }
    let lost = || format!("{} isn't answering.", s.name);
    let mut a = wire(url.starts_with("http://")).run(r.body(body.to_string())?).with_context(lost)?;
    let status = a.status().as_u16();
    if status != 200 {
        let why = a.body_mut().with_config().limit(20_000).read_to_string().unwrap_or_default();
        return Err(refused(s, status, &why));
    }
    if a.headers().get("content-type").and_then(|t| t.to_str().ok()).is_some_and(|t| t.contains("json") || t.contains("html")) {
        bail!("{} sent something other than sound.", s.name);
    }
    // A minute is far more than any sentence.
    let mut from = a.body_mut().as_reader().take(RATE as u64 * 2 * 60);
    let mut buf = [0; 8192];
    let mut odd: Option<u8> = None;
    loop {
        let n = from.read(&mut buf).with_context(lost)?;
        if n == 0 {
            return Ok(());
        }
        on(samples(&mut odd, &buf[..n]));
    }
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
        assert!(refused(fish, 401, r#"{"message":"Invalid Token"}"#).to_string().contains("copy it right away"));
        assert!(refused(fish, 403, r#"{"code":"insufficient_scope"}"#).to_string().contains("tts:write"));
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
        let (url, head, b) = letter(s("fish"), "https://x", "abc", "nonsense", "Two mugs.", 1.0);
        assert_eq!((url.as_str(), head), ("https://x/v1/tts", Some(("model", "s3-pro-free".to_string()))));
        assert!(b["format"] == "pcm" && b["latency"] == "balanced" && b["prosody"].is_null() && b["text"] == "Two mugs.");
        assert_eq!(letter(s("fish"), "", "abc", "s3-pro", "x", 1.1).2["prosody"]["speed"], 1.1);
        assert_eq!(letter(s("fish"), "", "abc", "s3-pro", "x", 1.0).2["latency"], "low");
        assert!(letter(s("eleven"), "https://x", "abc", "", "x", 1.05).0.ends_with("/abc/stream?output_format=pcm_24000"));
        assert_eq!(letter(s("cartesia"), "", "abc", "", "x", 1.05).2["generation_config"]["speed"], 1.05);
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
        assert!(refused(&ALL[0], 401, "{}").downcast_ref::<Final>().is_some() && refused(&ALL[0], 503, "").downcast_ref::<Final>().is_none());
    }
}
