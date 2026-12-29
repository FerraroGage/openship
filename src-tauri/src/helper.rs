//! The AI helper, for the odd sentence that the plain rules don't know. It is off until someone sets it up.
//!
//! Grok, ChatGPT, Gemini and programs on this computer such as Ollama and LM Studio all answer the same
//! kind of request. It is told what is being packed and never who for. All it can do is answer, find a
//! group, set a weight, skip or go back. It can't print, buy, or mark anything as packed.

use crate::pack::Run;
use crate::web::{ask_within, cut, host, keys, Body};
use crate::words::{Ask, Cmd};
use anyhow::{bail, Context, Result};
use serde::Serialize;
use serde_json::{json, Value};

pub const LOCAL: &str = "http://127.0.0.1:11434/v1";

fn base(kind: &str, typed: &str) -> Result<String> {
    Ok(match kind {
        "grok" => host("ai", "https://api.x.ai/v1"),
        "openai" => host("ai", "https://api.openai.com/v1"),
        "gemini" => host("ai", "https://generativelanguage.googleapis.com/v1beta/openai"),
        "local" => {
            let t = if typed.trim().is_empty() { LOCAL } else { typed.trim() }.trim_end_matches('/').to_string();
            let near = t.strip_prefix("http://").and_then(|r| r.split(['/', ':']).next()).is_some_and(|h| {
                h == "localhost" || h.parse::<std::net::Ipv4Addr>().is_ok_and(|ip| ip.is_loopback() || ip.is_private())
            });
            if !near {
                bail!("That address isn't on this computer or your own network. It looks like {LOCAL}.");
            }
            t
        }
        _ => bail!("Pick a helper first."),
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub kind: String,
    pub model: String,
    pub models: Vec<String>,
}

pub fn state() -> Option<State> {
    let k = keys::get("ai").ok()??;
    let t = |n: &str| k[n].as_str().unwrap_or("").to_string();
    Some(State { kind: t("kind"), model: t("model"), models: vec![] })
}

/// The quickest one first, going by the words that makers use for their small models.
fn best(models: &[String]) -> Option<String> {
    let score = |m: &str| {
        let m = m.to_lowercase();
        let bad = ["embed", "image", "audio", "tts", "whisper", "video", "realtime", "moderation", "vision", "code", "build", "search", "live", "transcri"].iter().any(|w| m.contains(w));
        let quick = ["non-reasoning", "fast", "flash-lite", "nano", "flash", "mini", "small", ":1b", ":3b", "lite"].iter().position(|w| m.contains(w)).unwrap_or(50);
        (bad, quick)
    };
    models.iter().min_by_key(|m| score(m)).cloned()
}

/// Checks that it answers, and keeps it. Gives back the models to pick from.
pub fn link(kind: &str, key: &str, typed: &str) -> Result<State> {
    let (base, key) = (base(kind, typed)?, key.trim());
    if key.is_empty() && kind != "local" {
        bail!("Paste the key first.");
    }
    let auth = format!("Bearer {key}");
    let head: Vec<(&str, &str)> = if key.is_empty() { vec![] } else { vec![("Authorization", &auth)] };
    let a = ask_within("the helper", "GET", &format!("{base}/models"), &head, None, 15).with_context(|| if kind == "local" { "Nothing answers there. Start Ollama or LM Studio on this computer first." } else { "Couldn't reach it. Check your internet and try again." })?;
    if matches!(a.status, 400 | 401 | 403) {
        bail!("It doesn't accept that key. Copy it again.");
    }
    let mut models: Vec<String> = a.json()["data"].as_array().into_iter().flatten().filter_map(|m| m["id"].as_str().map(|s| s.trim_start_matches("models/").to_string())).collect();
    models.sort();
    let model = best(&models).context(if kind == "local" { "It's running, but it has no model yet. Download a small one there first." } else { "It answered, but listed no models." })?;
    keys::put("ai", &json!({ "kind": kind, "key": key, "base": base, "model": model }))?;
    Ok(State { kind: kind.into(), model, models })
}

pub fn models() -> Result<Vec<String>> {
    let k = keys::get("ai")?.context("Set up a helper first.")?;
    let auth = format!("Bearer {}", k["key"].as_str().unwrap_or(""));
    let a = ask_within("the helper", "GET", &format!("{}/models", k["base"].as_str().unwrap_or("")), &[("Authorization", &auth)], None, 15)?;
    let mut m: Vec<String> = a.json()["data"].as_array().into_iter().flatten().filter_map(|m| m["id"].as_str().map(|s| s.trim_start_matches("models/").to_string())).collect();
    m.sort();
    Ok(m)
}

pub fn pick(model: &str) -> Result<()> {
    let mut k = keys::get("ai")?.context("Set up a helper first.")?;
    k["model"] = model.into();
    keys::put("ai", &k)
}

#[derive(Debug, PartialEq)]
pub enum Reply {
    Say(String),
    Ask(Ask),
    Do(Cmd),
    Nothing,
}

const RULES: &str = "You help someone who is packing orders at a table and talks to an app out loud. The app already handles its own commands. You get what they said, which a machine wrote down and may have misheard, and the list of groups being packed. Answer with one JSON object and nothing else: {\"do\":\"say|find|weigh|skip|back|ignore\",\"value\":\"\",\"say\":\"\"}. say: answer in \"say\" with one short spoken sentence, using only what is in the list. find: put the name of the item to go to in \"value\". weigh: put the weight of the current box in ounces in \"value\". skip and back: only if they clearly asked for that. ignore: they were not talking to the app, or you are not sure. You can't print, buy, or mark things as packed. If they ask for that, tell them to say print labels, pay for the labels, or next.";

/// What it is told: the things, counts and places. No names, addresses or order numbers.
fn about(r: &Run) -> Value {
    json!({ "current": r.at + 1, "groups": r.stops.iter().enumerate().map(|(n, s)| json!({ "group": n + 1, "orders": s.boxes.len(), "done": s.done, "ounces": s.parcel.as_ref().map(|p| p.ounces), "in each box": s.things.iter().map(|t| json!({ "item": t.name, "kind": t.options, "count": t.count, "place": t.place })).collect::<Vec<_>>() })).take(40).collect::<Vec<_>>() })
}

pub fn think(said: &str, about: &Value) -> Result<Reply> {
    let k = keys::get("ai")?.context("Set up a helper first.")?;
    let t = |n: &str| k[n].as_str().unwrap_or("").to_string();
    let auth = format!("Bearer {}", t("key"));
    let body = json!({ "model": t("model"), "temperature": 0, "stream": false, "messages": [
        { "role": "system", "content": RULES },
        { "role": "user", "content": format!("The list: {about}\n\nThey said: {}", json!(said)) }] });
    let secs = if t("kind") == "local" { 20 } else { 9 };
    let a = ask_within("the helper", "POST", &format!("{}/chat/completions", t("base")), &[("Authorization", &auth)], Some(&Body::Json(body)), secs)?;
    if !a.ok() {
        let v = a.json();
        bail!("The helper said no. {}", cut(v["error"]["message"].as_str().or(v["error"].as_str()).unwrap_or("")));
    }
    Ok(read(a.json()["choices"][0]["message"]["content"].as_str().unwrap_or("")))
}

fn read(s: &str) -> Reply {
    // Small models like to wrap their answer in other words.
    let v: Value = s.find('{').and_then(|a| s.rfind('}').filter(|b| *b > a).and_then(|b| serde_json::from_str(&s[a..=b]).ok())).unwrap_or_default();
    let text = |n: &str| v[n].as_str().map(|s| s.trim().to_string()).or_else(|| v[n].as_f64().map(|n| n.to_string())).unwrap_or_default();
    let (value, say) = (text("value"), text("say"));
    match text("do").as_str() {
        "say" if !say.is_empty() => Reply::Say(say.chars().take(300).collect()),
        "find" if !value.is_empty() => Reply::Ask(Ask::Find(value)),
        "weigh" => value.split_whitespace().next().and_then(|v| v.parse::<f64>().ok()).filter(|n| *n > 0.0 && *n <= 1120.0).map_or(Reply::Nothing, |n| Reply::Ask(Ask::Ounces(n))),
        "skip" => Reply::Do(Cmd::Skip),
        "back" => Reply::Do(Cmd::Back),
        _ => Reply::Nothing,
    }
}

pub fn context(r: &Run) -> Value {
    about(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{db::Db, orders};

    #[test]
    fn it_can_only_do_harmless_things() {
        assert_eq!(read("Sure! {\"do\":\"say\",\"value\":\"\",\"say\":\"Two mugs.\"} Hope that helps"), Reply::Say("Two mugs.".into()));
        assert_eq!(read("{\"do\":\"weigh\",\"value\":12.5}"), Reply::Ask(Ask::Ounces(12.5)));
        for s in ["{\"do\":\"print\"}", "{\"do\":\"buy\"}", "{\"do\":\"next\"}", "{\"do\":\"weigh\",\"value\":\"-4\"}", "nonsense", "", "}{"] {
            assert_eq!(read(s), Reply::Nothing, "{s}");
        }
    }

    #[test]
    fn it_is_not_told_who_anything_is_for() {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        d.take_orders("sample", &orders::sample()).unwrap();
        let s = about(&Run::new(&d.orders(None).unwrap())).to_string();
        assert!(s.contains("Enamel Mug"));
        for o in d.orders(None).unwrap() {
            for w in [&o.to.name, &o.to.city, &o.to.zip, &o.to.street1, &o.no] {
                assert!(!s.contains(w.as_str()), "{w}");
            }
        }
    }

    #[test]
    fn a_local_helper_has_to_be_near() {
        for t in ["", "http://localhost:1234/v1", "http://192.168.1.20:11434/v1/"] {
            assert!(base("local", t).is_ok(), "{t}");
        }
        for t in ["http://example.com/v1", "https://localhost", "http://8.8.8.8/v1", "http://localhost.evil.com", "file:///x"] {
            assert!(base("local", t).is_err(), "{t}");
        }
        let v: Vec<String> = ["grok-4.7", "grok-4-1-fast-non-reasoning", "grok-imagine-image", "grok-4-1-fast-reasoning"].map(String::from).into();
        assert_eq!(best(&v).unwrap(), "grok-4-1-fast-non-reasoning");
    }
}
