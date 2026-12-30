//! Etsy, with an app of the seller's own. Signing in works like eBay's: the browser comes back by itself (logins.rs), or
//! ends on an address that the person pastes here. Etsy hands out a new pass for signing in each time one is used, so the newest is always kept.
//!
//! Etsy won't have a listing with none left. A sold out one is taken off instead, and only those that were taken off
//! from here come back by themselves.

use crate::orders::{Address, FromStore, Is, Line, Order};
use crate::stock::Listing;
use crate::stores::{asked_for, list, s, wrote, MANY};
use crate::web::{ask, cut, encode, host, keys, Answer, Body};
use anyhow::{anyhow, bail, ensure, Context, Result};
use base64::prelude::{Engine, BASE64_URL_SAFE_NO_PAD};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Etsy only sends people back to an address that starts with https, and only to one that their app has there. This is
/// what apps were told until 0.22. Nothing answers at it, so the answer has to be pasted.
pub const OLDER: &str = "https://localhost/openship";
const SCOPES: &str = "transactions_r transactions_w listings_r listings_w shops_r";

struct Start {
    id: String,
    secret: String,
    state: String,
    proof: String,
    /// Where Etsy sends the browser. The same has to be said again afterwards.
    back: String,
}
static START: Mutex<Option<Start>> = Mutex::new(None);
static PASS: Mutex<Option<(String, Instant)>> = Mutex::new(None);

fn api() -> String {
    host("etsy", "https://api.etsy.com")
}

fn random() -> Result<String> {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).map_err(|_| anyhow!("Couldn't start. Try again."))?;
    Ok(BASE64_URL_SAFE_NO_PAD.encode(b))
}

/// The page to sign in on. `state` is the word that has to come back.
pub fn begin(id: &str, secret: &str, state: &str, back: &str) -> Result<String> {
    let (id, secret) = (id.trim(), secret.trim());
    ensure!(!id.is_empty() && !secret.is_empty(), "Fill in both.");
    ensure!([id, secret].iter().all(|t| t.bytes().all(|b| b.is_ascii_alphanumeric())), "Etsy's keys are only letters and digits. Copy them again.");
    let proof = random()?;
    let url = format!(
        "{}/oauth/connect?response_type=code&client_id={id}&redirect_uri={}&scope={}&state={state}&code_challenge={}&code_challenge_method=S256",
        host("etsysign", "https://www.etsy.com"), encode(back), encode(SCOPES), BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(&proof))
    );
    *START.lock().unwrap() = Some(Start { id: id.into(), secret: secret.into(), state: state.into(), proof, back: back.into() });
    Ok(url)
}

/// The code in the address that Etsy sent the browser to.
fn answer(address: &str, state: &str) -> Result<String> {
    let query = address.trim().split_once('?').map_or("", |a| a.1);
    let get = |k: &str| query.split(['&', '#']).find_map(|p| p.split_once('=').filter(|p| p.0 == k)).map(|p| p.1.to_string());
    if get("error").is_some() {
        bail!("Etsy says that you didn't allow it. Press Back and sign in again.");
    }
    let code = get("code").filter(|c| !c.is_empty()).context("That address doesn't have Etsy's answer in it. Copy the whole address of the page that couldn't load.")?;
    ensure!(get("state").as_deref() == Some(state), "That address is from an older try. Press Back and sign in again.");
    Ok(code)
}

fn grant(id: &str, more: Vec<(&'static str, String)>) -> Result<(String, String, u64)> {
    let mut all = vec![("client_id", id.to_string())];
    all.extend(more);
    let a = ask("Etsy", "POST", &format!("{}/v3/public/oauth/token", api()), &[], Some(&Body::Form(all)))?;
    let v = a.json();
    let (pass, next) = (s(&v["access_token"]), s(&v["refresh_token"]));
    if !a.ok() || pass.is_empty() || next.is_empty() {
        bail!("{}", if (400..500).contains(&a.status) { "Etsy wants you to sign in again. Disconnect Etsy and connect it." } else { "Etsy isn't answering right now. Try again in a few minutes." });
    }
    Ok((pass, next, v["expires_in"].as_u64().unwrap_or(3600)))
}

pub fn finish(address: &str) -> Result<()> {
    let mut start = START.lock().unwrap();
    let t = start.as_ref().context("Start again from the keys.")?;
    let code = answer(address, &t.state)?;
    let (pass, next, lasts) = grant(&t.id, vec![("grant_type", "authorization_code".into()), ("redirect_uri", t.back.clone()), ("code", crate::ebay::decode(&code)), ("code_verifier", t.proof.clone())])?;
    let mut k = json!({ "id": t.id, "secret": t.secret, "refresh": next });
    let me = send(&k, &pass, "GET", "/users/me", None)?;
    if me.status == 401 || me.status == 403 {
        bail!("Etsy doesn't accept those keys together. Copy the keystring and the shared secret again.");
    }
    let shop = me.json()["shop_id"].as_i64().filter(|n| *n > 0).context("That Etsy account has no shop. Sign in as the owner of the shop.")?;
    k["shop"] = shop.into();
    keys::put("etsy", &k)?;
    *PASS.lock().unwrap() = Some((pass, Instant::now() + Duration::from_secs(lasts.saturating_sub(120))));
    *start = None;
    Ok(())
}

pub fn forget() {
    *PASS.lock().unwrap() = None;
    let _ = keys::clear("etsy-off");
}

/// A pass for the next hour. Two at once would each spoil the other's, so they wait for one another.
fn pass() -> Result<(Value, String)> {
    let mut p = PASS.lock().unwrap_or_else(|e| e.into_inner());
    let mut k = keys::get("etsy")?.context("Connect Etsy first.")?;
    if let Some((t, _)) = p.as_ref().filter(|p| p.1 > Instant::now()) {
        return Ok((k, t.clone()));
    }
    let (t, next, lasts) = grant(&s(&k["id"]), vec![("grant_type", "refresh_token".into()), ("refresh_token", s(&k["refresh"]))])?;
    k["refresh"] = next.into();
    keys::put("etsy", &k)?;
    *p = Some((t.clone(), Instant::now() + Duration::from_secs(lasts.saturating_sub(120))));
    Ok((k, t))
}

fn send(k: &Value, pass: &str, how: &str, path: &str, body: Option<&Body>) -> Result<Answer> {
    let (key, bearer) = (format!("{}:{}", s(&k["id"]), s(&k["secret"])), format!("Bearer {pass}"));
    for wait in [1, 3, 0] {
        let a = ask("Etsy", how, &format!("{}/v3/application{path}", api()), &[("x-api-key", &key), ("Authorization", &bearer)], body)?;
        if a.status != 429 || wait == 0 {
            return Ok(a);
        }
        std::thread::sleep(Duration::from_secs(wait));
    }
    unreachable!()
}

/// Asks the shop for something. `{shop}` in the path is its number.
fn call(how: &str, path: &str, body: Option<&Body>) -> Result<Answer> {
    let (k, t) = pass()?;
    let a = send(&k, &t, how, &path.replace("{shop}", &k["shop"].to_string()), body)?;
    if a.status == 401 {
        *PASS.lock().unwrap() = None;
    }
    Ok(a)
}

fn reason(a: &Answer) -> String {
    let v = a.json();
    if a.status == 429 { "It has had enough questions for now. Try again later.".into() } else { cut(&[s(&v["error_description"]), s(&v["error"])].into_iter().find(|t| !t.is_empty()).unwrap_or_default()) }
}

/// Etsy writes quotes and the like the way web pages do.
fn plain(t: &str) -> String {
    t.replace("&quot;", "\"").replace("&#39;", "'").replace("&#039;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

fn cents(m: &Value) -> i64 {
    let by = m["divisor"].as_i64().filter(|d| *d > 0).unwrap_or(100);
    (m["amount"].as_i64().unwrap_or(0) as f64 * 100.0 / by as f64).round() as i64
}

fn time(v: &Value) -> String {
    v.as_i64().filter(|t| *t > 0).and_then(|t| chrono::DateTime::from_timestamp(t, 0)).map(|t| t.format("%Y-%m-%dT%H:%M:%SZ").to_string()).unwrap_or_default()
}

/// What the buyer typed in for this one, by Etsy's own number for that. Its name can be the seller's.
fn typed(v: &Value) -> bool {
    v["property_id"] == 54
}
fn wrote_on(t: &Value) -> String {
    let name = |v: &Value| Some(plain(&s(&v["formatted_name"]))).filter(|n| n != "Personalization").unwrap_or_default();
    asked_for(list(&t["variations"]).filter(|v| typed(v)).map(|v| (name(v), plain(&s(&v["formatted_value"])))).filter(|(_, v)| !v.starts_with("Not requested on this item")))
}

/// One receipt, or nothing when all of it is files to download.
fn order(r: &Value) -> Option<FromStore> {
    let things: Vec<&Value> = list(&r["transactions"]).filter(|t| t["is_digital"] != true).collect();
    let no = r["receipt_id"].as_i64()?.to_string();
    if things.is_empty() {
        return None;
    }
    let is = match s(&r["status"]).to_lowercase().as_str() {
        "canceled" | "cancelled" => Is::Cancelled,
        "fully refunded" => Is::Refunded,
        _ if r["is_shipped"] == true => Is::Shipped,
        _ if r["is_paid"] != true => Is::Unpaid,
        _ => Is::Ready,
    };
    Some(FromStore {
        ext: no.clone(),
        no,
        to: Address { name: plain(&s(&r["name"])), street1: s(&r["first_line"]), street2: s(&r["second_line"]), city: s(&r["city"]), state: s(&r["state"]), zip: s(&r["zip"]), country: s(&r["country_iso"]), ..Default::default() },
        mail: s(&r["buyer_email"]),
        total: cents(&r["grandtotal"]),
        ship_paid: cents(&r["total_shipping_cost"]),
        placed: time(if r["created_timestamp"].is_null() { &r["create_timestamp"] } else { &r["created_timestamp"] }),
        due: things.iter().map(|t| time(&t["expected_ship_date"])).filter(|t| !t.is_empty()).min().unwrap_or_default(),
        service: things.iter().map(|t| s(&t["shipping_upgrade"])).find(|t| !t.is_empty()).unwrap_or_default(),
        said: plain(&wrote([&r["message_from_buyer"]])),
        gift: plain(&wrote([&r["gift_message"]])),
        is,
        lines: things
            .iter()
            .map(|t| Line {
                said: wrote_on(t),
                ext: t["transaction_id"].to_string(),
                sku: s(&t["sku"]),
                name: plain(&s(&t["title"])),
                options: list(&t["variations"]).filter(|v| !typed(v)).map(|v| format!("{}: {}", plain(&s(&v["formatted_name"])), plain(&s(&v["formatted_value"])))).collect::<Vec<_>>().join(", "),
                count: t["quantity"].as_i64().unwrap_or(1),
                price: cents(&t["price"]),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    })
}

pub fn orders(since: &str) -> Result<Vec<FromStore>> {
    let from = chrono::DateTime::parse_from_rfc3339(since)?.timestamp();
    let mut out = vec![];
    for page in 0..50 {
        let a = call("GET", &format!("/shops/{{shop}}/receipts?min_last_modified={from}&sort_on=updated&sort_order=asc&limit=100&offset={}", page * 100), None)?;
        if a.status == 403 {
            bail!("Etsy didn't let the app read orders. Disconnect Etsy, and connect it again as the owner of the shop.");
        }
        if !a.ok() {
            bail!("Etsy didn't answer as expected. {}", reason(&a));
        }
        let v = a.json();
        out.extend(list(&v["results"]).filter_map(order));
        if list(&v["results"]).count() < 100 {
            break;
        }
    }
    Ok(out)
}

/// The ones that were taken off from here because there were none left.
fn off() -> Vec<i64> {
    keys::get("etsy-off").ok().flatten().map(|v| list(&v).filter_map(Value::as_i64).collect()).unwrap_or_default()
}
fn keep_off(mut all: Vec<i64>) -> Result<()> {
    // There is only so much room for it. The oldest give way.
    let from = all.len().saturating_sub(90);
    keys::put("etsy-off", &json!(all.split_off(from)))
}

/// One listing as the counts need it: one row, or one for each kind that has a number of its own.
fn rows(l: &Value, off: bool) -> Vec<Listing> {
    let Some(id) = l["listing_id"].as_i64() else { return vec![] };
    if l["listing_type"] == "download" {
        return vec![];
    }
    let title = plain(&s(&l["title"]));
    let own: Vec<&Value> = list(&l["inventory"]["products"]).filter(|p| p["is_deleted"] != true).collect();
    let count = |p: &Value| p["offerings"][0]["quantity"].as_i64().unwrap_or(0);
    let one = |ext: String, sku: String, there: i64| Listing { ext, sku, title: title.clone(), there: Some(if off { 0 } else { there }), ..Default::default() };
    match own[..] {
        [] => vec![one(id.to_string(), l["skus"][0].as_str().unwrap_or("").into(), l["quantity"].as_i64().unwrap_or(0))],
        [p] => vec![one(id.to_string(), s(&p["sku"]), count(p))],
        _ => {
            let mut skus: Vec<String> = own.iter().map(|p| s(&p["sku"])).filter(|k| !k.is_empty()).collect();
            skus.sort();
            skus.dedup();
            // One number for all of them together.
            let shared = l["inventory"]["quantity_on_property"].as_array().is_none_or(|a| a.is_empty());
            skus.iter()
                .map(|k| {
                    let ext = if skus.len() == 1 { id.to_string() } else { format!("{id}/{k}") };
                    let there = own.iter().find(|p| s(&p["sku"]) == *k).map_or(0, |p| count(p));
                    Listing { more: if shared && skus.len() > 1 { MANY.into() } else { String::new() }, ..one(ext, k.clone(), there) }
                })
                .collect()
        }
    }
}

pub fn listings() -> Result<Vec<Listing>> {
    let mut out = vec![];
    for page in 0..100 {
        let a = call("GET", &format!("/shops/{{shop}}/listings?state=active&includes=Inventory&legacy=false&limit=100&offset={}", page * 100), None)?;
        if !a.ok() {
            bail!("Etsy didn't list what you sell. {}", reason(&a));
        }
        let v = a.json();
        out.extend(list(&v["results"]).flat_map(|l| rows(l, false)));
        if list(&v["results"]).count() < 100 {
            break;
        }
    }
    let (mine, mut still) = (off(), vec![]);
    for id in &mine {
        let a = call("GET", &format!("/listings/{id}?includes=Inventory&legacy=false"), None)?;
        let v = a.json();
        // One that somebody put back or threw away on Etsy is no longer ours to bring back.
        if a.ok() && v["state"] == "inactive" {
            out.extend(rows(&v, true));
            still.push(*id);
        } else if !a.ok() && a.status != 404 {
            still.push(*id);
        }
    }
    if still != mine {
        keep_off(still)?;
    }
    Ok(out)
}

/// Etsy wants all kinds of a listing back when one changes, without what it adds by itself. Gives back how many there
/// would be in all, too.
fn changed(inv: &Value, sku: Option<&str>, want: i64) -> (Value, i64) {
    let mut sum = 0;
    let products: Vec<Value> = list(&inv["products"])
        .filter(|p| p["is_deleted"] != true)
        .map(|p| {
            let mine = sku.is_none_or(|k| s(&p["sku"]) == k);
            let offers: Vec<Value> = list(&p["offerings"])
                .filter(|o| o["is_deleted"] != true)
                .map(|o| {
                    let n = if mine { want } else { o["quantity"].as_i64().unwrap_or(0) };
                    sum += n;
                    let mut v = json!({ "quantity": n, "is_enabled": o["is_enabled"], "price": cents(&o["price"]) as f64 / 100.0 });
                    if !o["readiness_state_id"].is_null() {
                        v["readiness_state_id"] = o["readiness_state_id"].clone();
                    }
                    v
                })
                .collect();
            let props: Vec<Value> = list(&p["property_values"]).map(|x| json!({ "property_id": x["property_id"], "property_name": x["property_name"], "scale_id": x["scale_id"], "value_ids": x["value_ids"], "values": x["values"] })).collect();
            json!({ "sku": p["sku"], "offerings": offers, "property_values": props })
        })
        .collect();
    let mut v = json!({ "products": products });
    for k in ["price_on_property", "quantity_on_property", "sku_on_property", "readiness_state_on_property"] {
        if !inv[k].is_null() {
            v[k] = inv[k].clone();
        }
    }
    (v, sum)
}

fn state(id: i64, to: &str) -> Result<()> {
    let a = call("PATCH", &format!("/shops/{{shop}}/listings/{id}"), Some(&Body::Form(vec![("state", to.into())])))?;
    if !a.ok() {
        bail!("Etsy didn't {} it. {}", if to == "active" { "bring back" } else { "take off" }, reason(&a));
    }
    Ok(())
}

pub fn put(l: &Listing) -> Result<()> {
    let (id, sku) = l.ext.split_once('/').map_or((l.ext.as_str(), None), |(a, b)| (a, Some(b)));
    let id: i64 = id.parse().context("Look at the store again first.")?;
    let path = format!("/listings/{id}/inventory?legacy=false");
    let a = call("GET", &path, None)?;
    if !a.ok() {
        bail!("Etsy didn't show that listing. {}", reason(&a));
    }
    let (body, sum) = changed(&a.json(), sku, l.want);
    let mut gone = off();
    if sum == 0 {
        state(id, "inactive")?;
        if !gone.contains(&id) {
            gone.push(id);
            keep_off(gone)?;
        }
        return Ok(());
    }
    let a = call("PUT", &path, Some(&Body::Json(body)))?;
    if !a.ok() {
        bail!("Etsy didn't take the count. {}", reason(&a));
    }
    if gone.contains(&id) {
        state(id, "active")?;
        gone.retain(|x| *x != id);
        keep_off(gone)?;
    }
    Ok(())
}

/// Etsy marks the order as shipped, and writes to the buyer by itself.
pub fn tell(o: &Order) -> Result<()> {
    let carrier = match o.label.carrier.to_lowercase().replace(' ', "").as_str() {
        "usps" => "usps",
        "ups" => "ups",
        "fedex" => "fedex",
        "dhl" | "dhlexpress" => "dhl",
        _ => "other",
    };
    let body = Body::Form(vec![("tracking_code", o.label.tracking.clone()), ("carrier_name", carrier.into())]);
    let a = call("POST", &format!("/shops/{{shop}}/receipts/{}/tracking", encode(&o.ext)), Some(&body))?;
    if a.status == 403 {
        bail!("Etsy doesn't let your app send tracking numbers yet. Write to developers@etsy.com and ask for it. Until then, fill in the number on Etsy yourself.");
    }
    if !a.ok() {
        bail!("Etsy didn't take the tracking number. {}", reason(&a));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signing_in() {
        assert!(begin("", "x", "s", OLDER).is_err() && begin("a b", "x", "s", OLDER).is_err());
        let url = begin(" abc123 ", "s3cret", "50123-ab", OLDER).unwrap();
        let get = |k: &str| url.split(['?', '&']).find_map(|p| p.strip_prefix(&format!("{k}="))).unwrap().to_string();
        assert_eq!((get("client_id").as_str(), get("redirect_uri").as_str(), get("code_challenge").len(), url.contains("s3cret")), ("abc123", "https%3A%2F%2Flocalhost%2Fopenship", 43, false));
        let state = get("state");
        assert_eq!(state, "50123-ab");
        assert!(begin("a", "b", "s", crate::logins::PAGE).unwrap().contains("redirect_uri=https%3A%2F%2Fferrarogage.github.io%2Fopenship%2Fsigned-in.html&"));
        assert_eq!(answer(&format!("{OLDER}?code=C0-de_&state={state}"), &state).unwrap(), "C0-de_");
        assert!(answer(OLDER, &state).unwrap_err().to_string().contains("whole address"));
        assert!(answer(&format!("{OLDER}?code=x&state=old"), &state).unwrap_err().to_string().contains("older try"));
        assert!(answer(&format!("{OLDER}?error=access_denied&state={state}"), &state).unwrap_err().to_string().contains("didn't allow"));
    }

    #[test]
    fn a_receipt_is_an_order() {
        let mut r = json!({ "receipt_id": 3000000001i64, "status": "Paid", "is_paid": true, "is_shipped": false, "name": "Ann O&#39;Doe", "first_line": "1 Example St", "second_line": null, "city": "Boise", "state": "ID", "zip": "83702", "country_iso": "US",
            "buyer_email": null, "grandtotal": { "amount": 2550, "divisor": 100, "currency_code": "USD" }, "total_shipping_cost": { "amount": 550, "divisor": 100, "currency_code": "USD" }, "created_timestamp": 1798500000,
            "transactions": [{ "transaction_id": 9, "title": "Oven &quot;Knob&quot;", "sku": "K-1", "quantity": 2, "price": { "amount": 1000, "divisor": 100 }, "expected_ship_date": 1798700000, "variations": [{ "formatted_name": "Color", "formatted_value": "Black" }, { "formatted_name": "Personalization", "formatted_value": "For Kim &amp; Tim", "property_id": 54 }, { "formatted_name": "Date", "formatted_value": "May 3", "property_id": 54 }] },
                { "transaction_id": 10, "title": "A file", "is_digital": true, "quantity": 1 }] });
        let o = order(&r).unwrap();
        assert_eq!((o.ship_paid, o.lines[0].said.as_str()), (550, "For Kim & Tim\nDate: May 3"));
        assert_eq!((o.ext.as_str(), o.to.name.as_str(), o.total, o.is, o.lines.len(), o.placed.as_str()), ("3000000001", "Ann O'Doe", 2550, Is::Ready, 1, "2026-12-28T23:20:00Z"));
        assert_eq!((o.lines[0].name.as_str(), o.lines[0].options.as_str(), o.lines[0].count, o.lines[0].price, o.due.is_empty()), ("Oven \"Knob\"", "Color: Black", 2, 1000, false));
        for (k, v, is) in [("is_shipped", json!(true), Is::Shipped), ("status", json!("Canceled"), Is::Cancelled), ("status", json!("Fully Refunded"), Is::Refunded)] {
            r[k] = v;
            assert_eq!(order(&r).unwrap().is, is);
        }
        assert!(order(&json!({ "receipt_id": 1, "transactions": [{ "is_digital": true }] })).is_none());
    }

    #[test]
    fn counts_of_one_kind_and_of_several() {
        let p = |sku: &str, n: i64| json!({ "product_id": 5, "sku": sku, "is_deleted": false, "offerings": [{ "offering_id": 7, "quantity": n, "is_enabled": true, "is_deleted": false, "readiness_state_id": 44, "price": { "amount": 1999, "divisor": 100 } }], "property_values": [{ "property_id": 513, "property_name": "Size", "scale_id": null, "scale_name": null, "value_ids": [1], "values": ["S"] }] });
        let l = |on: Value, all: Vec<Value>| json!({ "listing_id": 12, "title": "Knob", "inventory": { "products": all, "price_on_property": [], "quantity_on_property": on, "sku_on_property": [513] } });
        let short = |v: Vec<Listing>| v.into_iter().map(|l| (l.ext, l.sku, l.there, l.more)).collect::<Vec<_>>();
        assert_eq!(short(rows(&l(json!([]), vec![p("K1", 4)]), false)), [("12".into(), "K1".into(), Some(4), String::new())]);
        assert_eq!(short(rows(&l(json!([]), vec![p("K1", 4)]), true))[0].2, Some(0));
        assert_eq!(short(rows(&l(json!([513]), vec![p("K1", 4), p("K2", 1)]), false)), [("12/K1".into(), "K1".into(), Some(4), String::new()), ("12/K2".into(), "K2".into(), Some(1), String::new())]);
        assert_eq!(short(rows(&l(json!([]), vec![p("K1", 4), p("K2", 4)]), false))[1].3, MANY);

        let inv = l(json!([513]), vec![p("K1", 4), p("K2", 1)])["inventory"].clone();
        let (v, sum) = changed(&inv, Some("K1"), 0);
        assert_eq!((sum, &v["products"][0]["offerings"][0], v["products"][0].get("product_id"), &v["quantity_on_property"]), (1, &json!({ "quantity": 0, "is_enabled": true, "price": 19.99, "readiness_state_id": 44 }), None, &json!([513])));
        assert!(v["products"][0]["property_values"][0].get("scale_name").is_none());
        assert_eq!(changed(&inv, None, 0).1, 0);
    }
}
