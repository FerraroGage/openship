//! USPS itself, with the person's own developer key: its published prices, where a parcel is, and its address check.
//! It sells no labels here, because that needs a business payment account. See docs/shipping.md.
//!
//! A new key may ask 60 questions an hour, all kinds together, so everything counts against `HOUR`.

use crate::carriers::{day, tidy, town, Carrier, Checked, Place, Rate, Sent, Service, Track, NOBODY_SAYS};
use crate::orders::{Address, Order};
use crate::web::{ask_within, cents, cut, encode, host, keys, Answer, Body};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// A little under what USPS allows.
const HOUR: usize = 55;
/// What only makes things nicer leaves room for the rest.
const SPARE: usize = 20;
/// How many parcels go into one question.
const AT_ONCE: usize = 35;

static ASKED: Mutex<VecDeque<Instant>> = Mutex::new(VecDeque::new());
static PASS: Mutex<Option<(String, Instant)>> = Mutex::new(None);
/// USPS said that this key has no licence for addresses. It isn't asked again until the app starts again or the key changes.
static NO_LICENCE: Mutex<bool> = Mutex::new(false);

fn base() -> String {
    host("usps", "https://apis.usps.com")
}

fn count(leave: usize) -> Result<()> {
    let mut all = ASKED.lock().unwrap_or_else(|e| e.into_inner());
    let hour = Duration::from_secs(3600);
    while all.front().is_some_and(|t| t.elapsed() > hour) {
        all.pop_front();
    }
    if all.len() + leave >= HOUR {
        bail!("USPS only takes about 60 questions an hour. Try again later.");
    }
    all.push_back(Instant::now());
    Ok(())
}

/// Why it said no, in its own words when there are any.
fn reason(v: &Value) -> String {
    let e = &v["error"];
    [&e["errors"][0]["detail"], &e["errors"][0]["title"], &e["message"], &v["error_description"]].into_iter().filter_map(|t| t.as_str()).map(cut).find(|t| !t.is_empty()).unwrap_or_default()
}

fn new_pass(id: &str, secret: &str) -> Result<(String, Instant)> {
    count(0)?;
    let body = Body::Json(json!({ "client_id": id, "client_secret": secret, "grant_type": "client_credentials" }));
    let a = ask_within("USPS", "POST", &format!("{}/oauth2/v3/token", base()), &[], Some(&body), 20)?;
    let v = a.json();
    if matches!(a.status, 400 | 401 | 403) {
        bail!("USPS doesn't take that key and secret. Copy both again from your app in the USPS Business Portal. {}", reason(&v));
    }
    let pass = v["access_token"].as_str().filter(|p| a.ok() && !p.is_empty()).context("USPS didn't answer as expected. Try again in a minute.")?;
    // They come as numbers or as text. A new one is fetched a little early.
    let secs = v["expires_in"].as_u64().or_else(|| v["expires_in"].as_str()?.parse().ok()).unwrap_or(3600);
    Ok((pass.into(), Instant::now() + Duration::from_secs(secs.saturating_sub(300).max(30))))
}

fn pass() -> Result<String> {
    let mut held = PASS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((p, until)) = &*held {
        if *until > Instant::now() {
            return Ok(p.clone());
        }
    }
    let k = keys::get("usps")?.context("Connect USPS under Stores first.")?;
    let new = new_pass(k["id"].as_str().unwrap_or(""), k["secret"].as_str().unwrap_or(""))?;
    let p = new.0.clone();
    *held = Some(new);
    Ok(p)
}

fn forget() {
    *PASS.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *NO_LICENCE.lock().unwrap_or_else(|e| e.into_inner()) = false;
}

fn ask(how: &str, path: &str, body: Option<Value>, leave: usize) -> Result<Answer> {
    let body = body.map(Body::Json);
    for again in [true, false] {
        let auth = format!("Bearer {}", pass()?);
        count(leave)?;
        let a = ask_within("USPS", how, &format!("{}{path}", base()), &[("Authorization", &auth)], body.as_ref(), 20)?;
        match a.status {
            401 if again => *PASS.lock().unwrap_or_else(|e| e.into_inner()) = None,
            401 => bail!("USPS doesn't take your key any more. Connect it again under Stores."),
            429 => bail!("USPS only takes about 60 questions an hour. Try again later."),
            _ => return Ok(a),
        }
    }
    unreachable!()
}

/// Keeps the key once USPS has given a pass for it.
pub fn link(id: &str, secret: &str) -> Result<()> {
    let (id, secret) = (id.trim(), secret.trim());
    if id.is_empty() || secret.is_empty() {
        bail!("Fill in every box.");
    }
    let new = new_pass(id, secret)?;
    keys::put("usps", &json!({ "id": id, "secret": secret }))?;
    forget();
    *PASS.lock().unwrap_or_else(|e| e.into_inner()) = Some(new);
    Ok(())
}

pub fn unlink() -> Result<()> {
    forget();
    keys::clear("usps")
}

fn zip(s: &str) -> Option<String> {
    s.trim().get(..5).filter(|z| z.bytes().all(|b| b.is_ascii_digit())).map(String::from)
}

fn at_home(a: &Address) -> bool {
    matches!(a.country.trim(), "" | "US" | "USA")
}

const CLASSES: [(&str, &str); 3] = [("USPS_GROUND_ADVANTAGE", "Ground Advantage"), ("PRIORITY_MAIL", "Priority Mail"), ("PRIORITY_MAIL_EXPRESS", "Priority Mail Express")];

/// One price for each service, for a plain box handed in at a post office. The kind of price is only named when USPS says it.
fn read_rates(v: &Value) -> Vec<Rate> {
    let mut out: Vec<Rate> = vec![];
    for o in v["rateOptions"].as_array().into_iter().flatten() {
        let r = &o["rates"][0];
        let Some((_, name)) = CLASSES.iter().find(|c| r["mailClass"] == c.0) else { continue };
        let what = r["description"].as_str().unwrap_or("").to_lowercase();
        // Flat rate boxes are their own boxes, and the others are for whole pallets.
        let other = ["flat rate", "cubic", "soft pack", "open and distribute", "dndc", "dscf", "ddu", "dhub"].iter().any(|w| what.contains(w)) || r["destinationEntryFacilityType"].as_str().is_some_and(|d| !d.is_empty() && d != "NONE");
        let cost = cents(&o["totalBasePrice"]);
        if other || cost <= 0 {
            continue;
        }
        let kind = match r["priceType"].as_str().unwrap_or("") {
            "RETAIL" => ", counter price",
            k if k.starts_with("COMMERCIAL") => ", commercial price",
            _ => "",
        };
        let rate = Rate { id: String::new(), carrier: "USPS".into(), service: format!("{name}{kind}"), cents: cost, days: NOBODY_SAYS };
        match out.iter_mut().find(|x| x.service == rate.service) {
            Some(x) if x.cents > rate.cents => *x = rate,
            Some(_) => {}
            None => out.push(rate),
        }
    }
    out.sort_by_key(|r| r.cents);
    out
}

/// USPS has a word for each stage, and a sentence for the last scan.
fn read_track(v: &Value) -> Track {
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    let stage = format!("{} {}", text(&v["statusCategory"]), text(&v["status"])).to_lowercase();
    let has = |all: &[&str]| all.iter().any(|w| stage.contains(w));
    let e = &v["trackingEvents"][0];
    let state = if has(&["alert", "attempt", "undeliverable", "return", "not delivered", "refused", "available for pickup", "held", "insufficient address", "no such number"]) {
        Place::Problem
    } else if has(&["out for delivery"]) {
        Place::Out
    } else if has(&["delivered"]) {
        Place::Delivered
    } else if has(&["pre-shipment", "label created", "label prepared", "awaiting item"]) || e.is_null() {
        Place::Label
    } else {
        Place::Moving
    };
    // The plain time is the clock where it was scanned, whatever letter stands behind it.
    let at = e["GMTTimestamp"].as_str().map(|t| format!("{}Z", t.trim_end_matches('Z'))).unwrap_or_else(|| text(&e["eventTimestamp"]).trim_end_matches('Z').into());
    // The day has had more than one name.
    let when = &v["deliveryDateExpectation"];
    let due = ["guaranteedDeliveryDate", "guaranteedDeliveryTimeStamp", "expectedDeliveryDate", "expectedDeliveryTimeStamp", "predictedDeliveryDate", "predictedDeliveryTimeStamp"].iter().flat_map(|k| [&when[*k], &v[*k]]).filter_map(|d| d.as_str()).map(day).find(|d| !d.is_empty()).unwrap_or_default();
    let what = [&e["eventType"], &v["status"], &v["statusSummary"]].into_iter().map(text).find(|t| !t.is_empty()).unwrap_or_default();
    Track { state, what: cut(&what), place: town(&text(&e["eventCity"]), &text(&e["eventState"])), at, due, looked: String::new() }
}

/// Street words that people write out and USPS writes short.
const SHORT: [(&str, &str); 28] = [
    ("STREET", "ST"), ("AVENUE", "AVE"), ("ROAD", "RD"), ("DRIVE", "DR"), ("LANE", "LN"), ("BOULEVARD", "BLVD"), ("COURT", "CT"), ("PLACE", "PL"), ("CIRCLE", "CIR"), ("TERRACE", "TER"), ("PARKWAY", "PKWY"), ("HIGHWAY", "HWY"), ("TRAIL", "TRL"), ("SQUARE", "SQ"),
    ("NORTH", "N"), ("SOUTH", "S"), ("EAST", "E"), ("WEST", "W"), ("NORTHEAST", "NE"), ("NORTHWEST", "NW"), ("SOUTHEAST", "SE"), ("SOUTHWEST", "SW"), ("APARTMENT", "APT"), ("SUITE", "STE"), ("UNIT", "UNIT"), ("BUILDING", "BLDG"), ("SAINT", "ST"), ("MOUNT", "MT"),
];

fn squeezed(a: &Address) -> String {
    let words = |s: &str| s.to_uppercase().replace(['.', '\''], "").split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| SHORT.iter().find(|s| s.0 == w).map_or(w, |s| s.1).to_string()).collect::<Vec<_>>().join(" ");
    [words(&format!("{} {}", a.street1, a.street2)), words(&a.city), words(&a.state), a.zip.trim().chars().take(5).collect()].join("|")
}

/// What the check says about an address. Only a real difference counts, and capitals or "St" for "Street" aren't one.
fn read_check(a: &Address, v: &Value) -> Checked {
    let codes: Vec<&str> = v["corrections"].as_array().into_iter().flatten().filter_map(|c| c["code"].as_str()).collect();
    match v["additionalInfo"]["DPVConfirmation"].as_str().unwrap_or("Y") {
        "D" => return Checked::Unsure("USPS says that an apartment or suite number is missing.".into()),
        "S" => return Checked::Unsure("USPS doesn't know that apartment or suite number.".into()),
        "N" => return Checked::Unsure("USPS doesn't deliver to that address.".into()),
        _ if codes.contains(&"32") => return Checked::Unsure("USPS says that an apartment or suite number is missing.".into()),
        _ if codes.contains(&"22") => return Checked::Unsure("USPS knows more than one address like that.".into()),
        _ => {}
    }
    let n = &v["address"];
    let get = |k: &str| n[k].as_str().unwrap_or("").trim().to_string();
    let (street, zip5, plus) = (get("streetAddress"), get("ZIPCode"), get("ZIPPlus4"));
    if street.is_empty() || zip5.is_empty() {
        return Checked::Unsure("USPS can't find that address.".into());
    }
    let new = Address { street1: street, street2: get("secondaryAddress"), city: get("city"), state: get("state"), zip: if plus.is_empty() { zip5 } else { format!("{zip5}-{plus}") }, ..a.clone() };
    if squeezed(&new) == squeezed(a) { Checked::Fine } else { Checked::Other(new) }
}

pub struct Usps;

impl Service for Usps {
    fn id(&self) -> &'static str {
        "usps"
    }
    fn linked(&self) -> bool {
        keys::get("usps").is_ok_and(|k| k.is_some())
    }
    fn rates(&self, o: &Order, from: &Address, _email: &str) -> Result<Vec<Rate>> {
        let p = o.parcel.clone().filter(|p| p.ounces > 0.0 && p.long > 0.0 && p.wide > 0.0 && p.high > 0.0).context("The box needs a weight and a size.")?;
        let (a, b) = (zip(&from.zip).context("Fill in where you ship from.")?, zip(&o.to.zip).filter(|_| at_home(&o.to)).context("USPS only gives these prices inside the country.")?);
        let body = json!({ "originZIPCode": a, "destinationZIPCode": b, "weight": (p.ounces / 16.0 * 10000.0).round() / 10000.0, "length": p.long, "width": p.wide, "height": p.high,
            "mailClasses": CLASSES.map(|c| c.0), "priceType": "COMMERCIAL", "mailingDate": chrono::Local::now().format("%Y-%m-%d").to_string() });
        let a = ask("POST", "/prices/v3/total-rates/search", Some(body), SPARE)?;
        let v = a.json();
        if !a.ok() {
            bail!("USPS gave no price. {}", reason(&v));
        }
        Ok(read_rates(&v))
    }
    /// USPS only talks about parcels that were sent with this person's own mailer number, and finds that out by itself.
    fn knows(&self, p: &Sent) -> bool {
        Carrier::of(&p.carrier) == Some(Carrier::Usps)
    }
    fn track(&self, all: &[Sent]) -> Vec<Result<Track>> {
        let mut out = vec![];
        for some in all.chunks(AT_ONCE) {
            let body = Value::Array(some.iter().map(|p| json!({ "trackingNumber": tidy(&p.number) })).collect());
            match ask("POST", "/tracking/v3r2/tracking", Some(body), 0) {
                Err(e) => out.extend(some.iter().map(|_| Err(anyhow::anyhow!("{e}")))),
                Ok(a) => {
                    let v = a.json();
                    // One parcel can come back by itself.
                    let got: Vec<&Value> = v.as_array().map_or_else(|| vec![&v], |l| l.iter().collect());
                    out.extend(some.iter().map(|p| match got.iter().find(|t| t["trackingNumber"].as_str().is_some_and(|n| tidy(n) == tidy(&p.number))) {
                        Some(t) if t["statusCategory"].is_string() || t["status"].is_string() => Ok(read_track(t)),
                        Some(t) => bail!("USPS can't say where that one is. {}", reason(t)),
                        None if a.status == 403 => bail!("USPS doesn't let your key see that parcel. It only shows ones sent with your own USPS account."),
                        None => bail!("USPS can't say where that one is. {}", reason(&v)),
                    }));
                }
            }
        }
        out
    }
    fn check(&self, a: &Address) -> Result<Checked> {
        const NO: &str = "The address check needs USPS's paid licence for addresses, and your key doesn't have it. See the help page, or turn the check off under Settings.";
        if !at_home(a) || !a.whole() {
            return Ok(Checked::Fine);
        }
        if *NO_LICENCE.lock().unwrap_or_else(|e| e.into_inner()) {
            bail!(NO);
        }
        let q: Vec<String> = [("streetAddress", a.street1.clone()), ("secondaryAddress", a.street2.clone()), ("city", a.city.clone()), ("state", a.state.clone()), ("ZIPCode", zip(&a.zip).unwrap_or_default())].iter().filter(|x| !x.1.trim().is_empty()).map(|(k, v)| format!("{k}={}", encode(v.trim()))).collect();
        let r = ask("GET", &format!("/addresses/v3/address?{}", q.join("&")), None, 0)?;
        match r.status {
            200..=299 => Ok(read_check(a, &r.json())),
            400 | 404 => Ok(Checked::Unsure("USPS can't find that address.".into())),
            403 => {
                *NO_LICENCE.lock().unwrap_or_else(|e| e.into_inner()) = true;
                bail!(NO)
            }
            _ => bail!("USPS didn't check the address. {}", reason(&r.json())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_prices_for_a_plain_box() {
        let o = |class: &str, what: &str, price: f64, kind: &str| json!({ "totalBasePrice": price, "rates": [{ "mailClass": class, "description": what, "priceType": kind, "price": price }] });
        let v = json!({ "rateOptions": [o("PRIORITY_MAIL", "Priority Mail Machinable Single-piece", 9.45, "COMMERCIAL"), o("PRIORITY_MAIL", "Priority Mail Flat Rate Envelope", 8.10, "COMMERCIAL"), o("USPS_GROUND_ADVANTAGE", "USPS Ground Advantage Nonmachinable Single-piece", 9.90, "COMMERCIAL"), o("USPS_GROUND_ADVANTAGE", "USPS Ground Advantage Machinable Single-piece", 6.05, "COMMERCIAL"), o("PARCEL_SELECT", "Parcel Select", 3.0, "COMMERCIAL"), o("USPS_GROUND_ADVANTAGE", "USPS Ground Advantage Machinable Single-piece", 7.65, "RETAIL"), o("PRIORITY_MAIL_EXPRESS", "Priority Mail Express", 30.0, "") ] });
        assert_eq!(read_rates(&v).iter().map(|r| (r.service.as_str(), r.cents)).collect::<Vec<_>>(), [("Ground Advantage, commercial price", 605), ("Ground Advantage, counter price", 765), ("Priority Mail, commercial price", 945), ("Priority Mail Express", 3000)]);
        assert!(read_rates(&json!({ "error": {} })).is_empty());
    }

    #[test]
    fn knows_the_stages() {
        let t = |cat: &str, status: &str| read_track(&json!({ "statusCategory": cat, "status": status, "deliveryDateExpectation": { "expectedDeliveryDate": "2026-12-31" }, "trackingEvents": [{ "eventType": status, "eventTimestamp": "2026-12-28T07:31:00Z", "eventCity": "RICHMOND", "eventState": "VA" }] }));
        for (c, s, want) in [("Accepted", "USPS in possession of item", Place::Moving), ("In Transit", "Arrived at USPS Regional Facility", Place::Moving), ("Out for Delivery", "Out for Delivery", Place::Out), ("Delivered", "Delivered, In/At Mailbox", Place::Delivered), ("Pre-Shipment", "Shipping Label Created, USPS Awaiting Item", Place::Label), ("Alert", "Held at Post Office", Place::Problem), ("Delivery Attempt", "Notice Left (No Authorized Recipient Available)", Place::Problem), ("Delivered", "Undeliverable as Addressed", Place::Problem)] {
            assert_eq!(t(c, s).state, want, "{c} {s}");
        }
        let one = t("Accepted", "USPS in possession of item");
        // 7:31 there is 7:31 here, not a time in London.
        assert_eq!((one.at.as_str(), one.place.as_str(), one.due.as_str()), ("2026-12-28T07:31:00", "Richmond, VA", "2026-12-31"));
        assert_eq!(read_track(&json!({ "statusCategory": "", "status": "", "expectedDeliveryTimeStamp": "2026-12-30T21:00:00Z" })), Track { due: "2026-12-30".into(), ..Default::default() });
    }

    #[test]
    fn only_a_real_difference_is_a_suggestion() {
        let a = Address { name: "Dana".into(), street1: "3120 M Street Northwest".into(), city: "Washington".into(), state: "dc".into(), zip: "20007".into(), phone: "1".into(), ..Default::default() };
        let v = |zip: &str, dpv: &str| json!({ "address": { "streetAddress": "3120 M ST NW", "secondaryAddress": null, "city": "WASHINGTON", "state": "DC", "ZIPCode": zip, "ZIPPlus4": "3704" }, "additionalInfo": { "DPVConfirmation": dpv }, "corrections": [{ "code": "", "text": "" }] });
        assert_eq!(read_check(&a, &v("20007", "Y")), Checked::Fine);
        let Checked::Other(b) = read_check(&Address { zip: "20027".into(), ..a.clone() }, &v("20007", "Y")) else { panic!() };
        assert_eq!((b.name.as_str(), b.phone.as_str(), b.street1.as_str(), b.zip.as_str()), ("Dana", "1", "3120 M ST NW", "20007-3704"));
        assert!(matches!(read_check(&a, &v("20007", "D")), Checked::Unsure(w) if w.contains("apartment")));
        assert!(matches!(read_check(&a, &json!({})), Checked::Unsure(_)));
    }

    #[test]
    fn says_what_usps_said() {
        assert_eq!(reason(&json!({ "error": { "code": "400", "message": "Bad", "errors": [{ "title": "T", "detail": "The ZIP is wrong." }] } })), "The ZIP is wrong.");
        assert_eq!(reason(&json!({ "error": "invalid_client", "error_description": "No such client." })), "No such client.");
        assert_eq!(reason(&Value::Null), "");
    }
}
