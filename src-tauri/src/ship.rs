//! Postage, through the person's own Shippo account. A test key gives labels that cost nothing and
//! can't be used. With no key at all, the app draws its own practice labels.

use crate::customs;
use crate::carriers::{self, Place, Rate, Sent, Service, Track, Want, NOBODY_SAYS};
use crate::orders::{Address, Label, Order, Parcel};
use crate::origins::Places;
use crate::pack::Quote;
use crate::web::{ask, ask_within, cents, cut, host, keys, Body};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::time::Duration;

fn base() -> String {
    host("shippo", "https://api.goshippo.com")
}

#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    None,
    Test,
    Live,
}

pub fn kind() -> Kind {
    match keys::get("shippo") {
        Ok(Some(k)) if k["key"].as_str().is_some_and(|k| k.starts_with("shippo_live_")) => Kind::Live,
        Ok(Some(_)) => Kind::Test,
        _ => Kind::None,
    }
}

fn token() -> Result<String> {
    let k = keys::get("shippo")?.context("Add your Shippo key under Stores first.")?;
    Ok(format!("ShippoToken {}", k["key"].as_str().unwrap_or("")))
}

/// Keeps the key once Shippo has said that it knows it.
pub fn link(key: &str) -> Result<Kind> {
    let key = key.trim();
    if !(key.starts_with("shippo_live_") || key.starts_with("shippo_test_")) {
        bail!("A Shippo key starts with shippo_live_ or shippo_test_.");
    }
    let a = ask("Shippo", "GET", &format!("{}/carrier_accounts/?results=1", base()), &[("Authorization", &format!("ShippoToken {key}"))], None)?;
    if a.status == 401 || a.status == 403 {
        bail!("Shippo doesn't know that key. Copy it again.");
    }
    if !a.ok() {
        bail!("Shippo didn't answer as expected. Try again in a minute.");
    }
    keys::put("shippo", &json!({ "key": key }))?;
    Ok(kind())
}

fn address(a: &Address, email: &str) -> Value {
    let country = customs::code(&a.country);
    json!({ "name": a.name, "company": a.company, "street1": a.street1, "street2": a.street2, "city": a.city, "state": a.state, "zip": a.zip, "country": country, "phone": a.phone, "email": email })
}

/// Shippo's own words for what is wrong.
fn reason(v: &Value) -> String {
    let texts: Vec<String> = v["messages"].as_array().into_iter().flatten().filter_map(|m| m["text"].as_str().or(m.as_str()).map(cut)).collect();
    if let Some(t) = texts.first() {
        return t.clone();
    }
    v["detail"].as_str().map(cut).unwrap_or_default()
}

fn size(p: &Parcel) -> Value {
    json!({ "length": p.long.to_string(), "width": p.wide.to_string(), "height": p.high.to_string(), "distance_unit": "in", "weight": p.ounces.to_string(), "mass_unit": "oz" })
}

/// Cover and a signature, in Shippo's words. The price of both is in the price of the label.
fn extra(o: &Order) -> Value {
    let mut v = json!({});
    if let Some(e) = &o.extra {
        if e.cover > 0 {
            let what = o.lines.first().map_or("Parts".into(), |l| cut(&l.name));
            v["insurance"] = json!({ "amount": format!("{}.{:02}", e.cover / 100, e.cover % 100), "currency": "USD", "content": what });
        }
        if !e.sign.is_empty() {
            v["signature_confirmation"] = json!(e.sign.to_uppercase());
        }
    }
    v
}

/// What each service would cost for one order, cheapest first.
pub fn rates(o: &Order, from: &Address, email: &str) -> Result<Vec<Rate>> {
    let p = ready(o, from, email)?;
    let mut to = address(&o.to, "");
    let mut body = json!({ "address_from": address(from, email), "parcels": [size(&p)], "extra": extra(o), "async": false });
    let abroad = customs::needs(&o.to);
    if abroad {
        let f = customs::form_of(o)?;
        body["customs_declaration"] = json!(declare(&f.shippo(o, p.ounces)?, &o.no)?);
        // Customs abroad wants to be able to reach the buyer.
        to["email"] = json!(o.mail);
        if o.to.phone.trim().is_empty() {
            to["phone"] = json!(f.phone);
        }
    }
    body["address_to"] = to;
    let mut all = price(body, &format!("order {}", o.no))?;
    // USPS leaves the duties to the buyer, whatever the form says.
    if abroad && o.form.as_ref().is_some_and(|f| f.pays == "DDP") {
        all.retain(|r| r.carrier != "USPS");
        if all.is_empty() {
            bail!("Only USPS has a price for order {}, and it can't take the duties from you. Change the customs form so that the buyer pays them.", o.no);
        }
    }
    Ok(all)
}

/// Files the form with Shippo, and gives back its number there.
fn declare(form: &Value, no: &str) -> Result<String> {
    let a = ask("Shippo", "POST", &format!("{}/customs/declarations/", base()), &[("Authorization", &token()?)], Some(&Body::Json(form.clone())))?;
    let v = a.json();
    if !a.ok() || v["object_state"] == "INVALID" {
        bail!("Shippo didn't take the customs form of order {no}. {}", reason(&v));
    }
    v["object_id"].as_str().map(String::from).with_context(|| format!("Shippo didn't take the customs form of order {no}."))
}

/// The same way back. Shippo turns the two addresses around by itself, and asks for the same company as on the way there.
pub fn rates_back(o: &Order, from: &Address, email: &str) -> Result<Vec<Rate>> {
    if customs::needs(&o.to) {
        bail!("Order {} went abroad. Return labels only work inside the country, so the buyer has to send it back by themselves.", o.no);
    }
    let p = ready(o, from, email)?;
    let mut all = price(json!({ "address_from": address(from, email), "address_to": address(&o.to, ""), "parcels": [size(&p)], "extra": { "is_return": true }, "async": false }), &format!("a return of order {}", o.no))?;
    let same = |r: &Rate| r.carrier.eq_ignore_ascii_case(&o.label.carrier);
    if !o.label.carrier.is_empty() {
        all.retain(same);
    }
    if all.is_empty() {
        bail!("{} has no return label for order {}.", o.label.carrier, o.no);
    }
    Ok(all)
}

/// What a box would cost to somewhere, before there is an order.
pub fn guess(from: &Address, zip: &str, p: &Parcel) -> Result<Vec<Rate>> {
    if from.zip.is_empty() {
        bail!("Fill in where you ship from, under Settings.");
    }
    let end = |a: &Address, zip: &str| json!({ "name": "", "street1": a.street1, "city": a.city, "state": a.state, "zip": zip, "country": "US" });
    price(json!({ "address_from": end(from, &from.zip), "address_to": end(&Address::default(), zip), "parcels": [size(p)], "async": false }), "that box")
}

fn ready(o: &Order, from: &Address, email: &str) -> Result<Parcel> {
    if !from.whole() || from.phone.is_empty() || email.is_empty() {
        bail!("Fill in where you ship from, under Settings. Carriers want a phone number and an email too.");
    }
    if !o.to.whole() {
        bail!("Order {} has no full address.", o.no);
    }
    let p = o.parcel.clone().with_context(|| format!("Order {} needs a weight.", o.no))?;
    if p.long <= 0.0 || p.wide <= 0.0 || p.high <= 0.0 {
        bail!("Order {} needs the size of its box.", o.no);
    }
    Ok(p)
}

fn price(body: Value, what: &str) -> Result<Vec<Rate>> {
    let a = ask("Shippo", "POST", &format!("{}/shipments/", base()), &[("Authorization", &token()?)], Some(&Body::Json(body)))?;
    let v = a.json();
    if !a.ok() {
        bail!("Shippo couldn't price {what}. {}", reason(&v));
    }
    let mut out: Vec<Rate> = v["rates"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["currency"].as_str() == Some("USD"))
        .filter_map(|r| {
            Some(Rate {
                id: r["object_id"].as_str()?.into(),
                carrier: r["provider"].as_str()?.into(),
                service: r["servicelevel"]["name"].as_str().unwrap_or("").into(),
                cents: cents(&r["amount"]),
                days: r["estimated_days"].as_i64().unwrap_or(NOBODY_SAYS),
            })
        })
        .filter(|r| r.cents > 0)
        .collect();
    out.sort_by_key(|r| (r.cents, r.days));
    if out.is_empty() {
        bail!("No carrier gave a price for {what}. {}", reason(&v));
    }
    Ok(out)
}

/// Prices for a whole group, asked for side by side.
pub fn quote(orders: &[Order], places: &Places, want: &Want) -> Result<Quote> {
    let mut found: Vec<(i64, Vec<Rate>)> = vec![];
    for some in orders.chunks(6) {
        let got: Vec<Result<(i64, Vec<Rate>)>> = std::thread::scope(|s| {
            let all: Vec<_> = some.iter().map(|o| { let p = places.of(o); s.spawn(move || Ok((o.id, rates(o, &p.at, &p.email)?))) }).collect();
            all.into_iter().map(|t| t.join().unwrap_or_else(|_| bail!("Couldn't get a price. Try again."))).collect()
        });
        for g in got {
            found.push(g?);
        }
    }
    let by = orders.iter().filter_map(|o| Some((o.id, o.extra.as_ref()?.by.clone()))).collect();
    carriers::quote(&found, want, &by)
}

pub struct Shippo;

impl Service for Shippo {
    fn id(&self) -> &'static str {
        "shippo"
    }
    fn linked(&self) -> bool {
        kind() != Kind::None
    }
    fn rates(&self, o: &Order, from: &Address, email: &str) -> Result<Vec<Rate>> {
        rates(o, from, email)
    }
    /// Only labels that were bought there. Any other number costs a little each time.
    fn knows(&self, p: &Sent) -> bool {
        p.ours && kind() == Kind::Live
    }
    fn track(&self, all: &[Sent]) -> Vec<Result<Track>> {
        all.iter().map(track).collect()
    }
    // There is an address check, but Shippo's price list for the API asks 2 cents for each, so it isn't used.
}

fn track(p: &Sent) -> Result<Track> {
    let who = p.carrier.trim().to_lowercase().replace(' ', "_");
    let a = ask_within("Shippo", "GET", &format!("{}/tracks/{}/{}", base(), crate::web::encode(&who), crate::web::encode(&carriers::tidy(&p.number))), &[("Authorization", &token()?)], None, 20)?;
    if !a.ok() {
        bail!("Shippo couldn't say where that one is. {}", reason(&a.json()));
    }
    Ok(read_track(&a.json()))
}

/// Shippo has the same words for every company.
fn read_track(v: &Value) -> Track {
    let t = &v["tracking_status"];
    let sub = &t["substatus"];
    let state = match t["status"].as_str().unwrap_or("") {
        "DELIVERED" => Place::Delivered,
        "RETURNED" | "FAILURE" => Place::Problem,
        _ if sub["action_required"].as_bool() == Some(true) => Place::Problem,
        "TRANSIT" if sub["code"] == "out_for_delivery" => Place::Out,
        "TRANSIT" => Place::Moving,
        _ => Place::Label,
    };
    let text = |v: &Value| v.as_str().map(cut).unwrap_or_default();
    let place = &t["location"];
    Track { state, what: text(&t["status_details"]), place: carriers::town(&text(&place["city"]), &text(&place["state"])), at: text(&t["status_date"]), due: carriers::day(&text(&v["eta"])), ..Default::default() }
}

pub enum Bought {
    Yes(Label, Vec<u8>),
    /// Shippo said no, so nothing was paid.
    No(String),
    /// No answer, and no way to tell. It must not be tried again until this is cleared up.
    Unsure,
}

fn finish(v: &Value) -> Result<Bought> {
    let carrier_of = |v: &Value| v["rate"]["provider"].as_str().map(String::from);
    match v["status"].as_str().unwrap_or("") {
        "SUCCESS" => {
            let url = v["label_url"].as_str().context("no label")?;
            let label = Label { state: "bought".into(), carrier: carrier_of(v).unwrap_or_default(), tracking: v["tracking_number"].as_str().unwrap_or("").into(), txn: v["object_id"].as_str().unwrap_or("").into(), ..Default::default() };
            // The papers for customs, from the companies that want them on paper.
            let papers = v["commercial_invoice_url"].as_str().filter(|u| !u.is_empty()).and_then(|u| download(u).ok()).unwrap_or_default();
            Ok(Bought::Yes(Label { papers, ..label }, download(url).unwrap_or_default()))
        }
        "ERROR" => Ok(Bought::No(reason(v))),
        _ => bail!("not ready"),
    }
}

fn download(url: &str) -> Result<Vec<u8>> {
    let site = url.strip_prefix("https://").and_then(|u| u.split('/').next()).unwrap_or("");
    let known = [".goshippo.com", ".amazonaws.com"].iter().any(|h| site.ends_with(h));
    if !known && !(cfg!(debug_assertions) && std::env::var("OPENSHIP_WEB").is_ok_and(|w| url.starts_with(&w))) {
        bail!("That label is somewhere unexpected.");
    }
    let web = if known { crate::web::agent(40) } else { crate::web::near(40) };
    let mut r = web.get(url).call()?;
    if !r.status().is_success() {
        bail!("The label didn't download.");
    }
    Ok(r.body_mut().with_config().limit(20_000_000).read_to_vec()?)
}

/// What became of a purchase that was started with this rate.
pub fn look_up(rate: &str) -> Bought {
    let look = || -> Result<Bought> {
        let me = token()?;
        for n in 0..8 {
            if n > 0 {
                std::thread::sleep(Duration::from_millis(1200));
            }
            let a = ask_within("Shippo", "GET", &format!("{}/transactions/?rate={}", base(), crate::web::encode(rate)), &[("Authorization", &me)], None, 20)?;
            let v = a.json();
            let Some(all) = v["results"].as_array().filter(|_| a.ok()) else { continue };
            // The filter is only trusted when what comes back is about this rate.
            let of = |t: &Value| t["rate"].as_str().or(t["rate"]["object_id"].as_str()) == Some(rate);
            match all.iter().find(|t| of(t) && t["status"] != "ERROR").or_else(|| all.iter().find(|t| of(t))) {
                Some(t) => {
                    if let Ok(b) = finish(t) {
                        return Ok(b);
                    }
                }
                // Shippo has had a moment to write it down, and has nothing.
                None if n >= 2 => return Ok(Bought::No("Shippo never got the order for that label.".into())),
                None => {}
            }
        }
        Ok(Bought::Unsure)
    };
    look().unwrap_or(Bought::Unsure)
}

/// Pays for one label. One for abroad can have several pages, so it comes as a PDF.
pub fn buy(rate: &str, note: &str, abroad: bool) -> Bought {
    let Ok(me) = token() else { return Bought::No("Add your Shippo key under Stores first.".into()) };
    let body = json!({ "rate": rate, "label_file_type": if abroad { "PDF_4x6" } else { "PNG" }, "async": false, "metadata": note });
    match ask_within("Shippo", "POST", &format!("{}/transactions/", base()), &[("Authorization", &me)], Some(&Body::Json(body)), 60) {
        Ok(a) if a.ok() => finish(&a.json()).unwrap_or_else(|_| look_up(rate)),
        // Refused outright. Anything else may have gone through all the same.
        Ok(a) if (400..500).contains(&a.status) && a.status != 408 && a.status != 429 => Bought::No(reason(&a.json())),
        _ => look_up(rate),
    }
}

/// What Shippo has written down about a label, by the rate it was bought with.
fn sale(rate: &str) -> Result<Value> {
    let a = ask_within("Shippo", "GET", &format!("{}/transactions/?rate={}", base(), crate::web::encode(rate)), &[("Authorization", &token()?)], None, 20)?;
    let of = |t: &Value| t["rate"].as_str().or(t["rate"]["object_id"].as_str()) == Some(rate);
    a.json()["results"].as_array().into_iter().flatten().find(|t| of(t) && t["status"] != "ERROR").cloned().context("Shippo doesn't know that label.")
}

/// Shippo's number for a label. Ones that were bought before this was kept are looked up.
pub fn number_of(txn: &str, rate: &str) -> Result<String> {
    if !txn.is_empty() {
        return Ok(txn.into());
    }
    sale(rate)?["object_id"].as_str().map(String::from).context("Shippo doesn't know that label.")
}

/// Asks for the money back for a label that wasn't used. Shippo looks whether anybody scanned it, which takes up to two weeks.
pub fn cancel(txn: &str, rate: &str) -> Result<()> {
    let txn = number_of(txn, rate)?;
    let a = ask_within("Shippo", "POST", &format!("{}/refunds/", base()), &[("Authorization", &token()?)], Some(&Body::Json(json!({ "transaction": txn, "async": false }))), 40);
    let no = match a {
        Ok(a) if a.ok() && a.json()["status"] != "ERROR" => return Ok(()),
        Ok(a) if a.ok() => "The label was used already, so there is no money back for it.".to_string(),
        Ok(a) => reason(&a.json()),
        Err(e) => e.to_string(),
    };
    // It may have gone through all the same, or was asked for before.
    if sale(rate).is_ok_and(|t| matches!(t["status"].as_str(), Some("REFUNDED" | "REFUNDPENDING"))) {
        return Ok(());
    }
    bail!("Shippo didn't cancel that label. {no}")
}

/// The account at the carrier that a label was bought through.
fn account_of(rate: &str) -> Result<String> {
    let a = ask("Shippo", "GET", &format!("{}/rates/{}", base(), crate::web::encode(rate)), &[("Authorization", &token()?)], None)?;
    a.json()["carrier_account"].as_str().map(String::from).context("Shippo doesn't say which USPS account these are from.")
}

/// One page that USPS scans in place of every box. Gives back the pages, and the labels that are on them.
pub fn day_form(all: &[(String, String)], from: &Address, email: &str, day: &str) -> Result<(Vec<Vec<u8>>, Vec<String>)> {
    let first = all.first().context("There are no USPS labels from today.")?;
    let account = account_of(&first.1)?;
    let mut txns = all.iter().map(|(t, r)| number_of(t, r)).collect::<Result<Vec<_>>>()?;
    let me = token()?;
    let mut v = Value::Null;
    for again in [true, false] {
        let body = json!({ "carrier_account": account, "shipment_date": format!("{day}T23:59:59Z"), "address_from": address(from, email), "transactions": txns, "async": false });
        let a = ask_within("Shippo", "POST", &format!("{}/manifests/", base()), &[("Authorization", &me)], Some(&Body::Json(body)), 60)?;
        v = a.json();
        if a.ok() {
            break;
        }
        // Shippo names the ones that can't be on it. The others get their page.
        let no: Vec<String> = v["transactions"].as_object().into_iter().flatten().map(|(k, _)| k.clone()).collect();
        let why = v["transactions"].as_object().into_iter().flatten().find_map(|(_, x)| x["reason"].as_str()).map(|r| cut(&r.replace('_', " "))).unwrap_or_else(|| reason(&v));
        txns.retain(|t| !no.contains(t));
        if !again || no.is_empty() || txns.is_empty() {
            bail!("Shippo didn't make the form. {why}");
        }
    }
    let id = v["object_id"].as_str().unwrap_or("").to_string();
    for secs in [2, 3, 5, 10, 15, 20] {
        match v["status"].as_str() {
            Some("SUCCESS") => {
                let pages = v["documents"].as_array().into_iter().flatten().filter_map(Value::as_str).map(download).collect::<Result<Vec<_>>>()?;
                return Ok((pages, txns));
            }
            Some("ERROR") => bail!("Shippo didn't make the form. {}", v["errors"].as_array().and_then(|e| e.first()).and_then(Value::as_str).map(cut).unwrap_or_default()),
            _ => {}
        }
        std::thread::sleep(Duration::from_secs(if cfg!(debug_assertions) && std::env::var_os("OPENSHIP_WEB").is_some() { 1 } else { secs }));
        v = ask("Shippo", "GET", &format!("{}/manifests/{}", base(), crate::web::encode(&id)), &[("Authorization", &me)], None)?.json();
    }
    bail!("Shippo is still working on the form. Try again in a few minutes.")
}

/// Asks USPS to come for these. Gives back the number that USPS knows it by.
pub fn pickup(all: &[(String, String)], from: &Address, email: &str, day: &str, place: &str, note: &str) -> Result<String> {
    let first = all.first().context("There is nothing to pick up.")?;
    if from.street1.is_empty() || from.phone.is_empty() || email.is_empty() {
        bail!("Fill in where you ship from, under Settings. USPS wants a phone number and an email too.");
    }
    let account = account_of(&first.1)?;
    let txns = all.iter().map(|(t, r)| number_of(t, r)).collect::<Result<Vec<_>>>()?;
    let mut to = address(from, email);
    // USPS turns away anything but plain letters here.
    for k in ["name", "company", "street1", "street2"] {
        if let Some(s) = to[k].as_str() {
            to[k] = s.replace(['/', '&', '*'], " ").into();
        }
    }
    // Only the day counts for USPS. These hours are on it in every US time zone.
    let mut body = json!({ "carrier_account": account, "transactions": txns, "requested_start_time": format!("{day}T12:00:00Z"), "requested_end_time": format!("{day}T23:00:00Z"),
        "location": { "building_location_type": place, "address": to } });
    if !note.is_empty() {
        body["location"]["instructions"] = note.into();
    }
    let a = ask_within("Shippo", "POST", &format!("{}/pickups/", base()), &[("Authorization", &token()?)], Some(&Body::Json(body)), 60)?;
    let v = a.json();
    let why = || v["messages"].as_array().into_iter().flatten().find_map(|m| m.as_str().or(m["text"].as_str())).map(cut).unwrap_or_else(|| reason(&v));
    if !a.ok() || !matches!(v["status"].as_str(), Some("CONFIRMED" | "PENDING")) {
        bail!("USPS didn't agree to come. {}", why());
    }
    Ok(cut(v["confirmation_code"].as_str().unwrap_or("")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_only_come_from_where_they_should() {
        for u in ["http://deliver.goshippo.com/a.png", "https://evil.com/.goshippo.com/a.png", "https://goshippo.com.evil.com/a.png", "file:///etc/passwd"] {
            assert!(download(u).unwrap_err().to_string().contains("unexpected"), "{u}");
        }
    }

    #[test]
    fn says_what_the_carrier_said() {
        assert_eq!(reason(&json!({"messages":[{"source":"USPS","text":"Invalid ZIP"}]})), "Invalid ZIP");
        assert_eq!(reason(&json!({"detail":"No."})), "No.");
        assert_eq!(reason(&json!({})), "");
    }

    #[test]
    fn knows_where_a_parcel_is() {
        let t = |status: &str, code: &str, act: bool| read_track(&json!({ "eta": "2026-12-31T00:00:00Z", "tracking_status": { "status": status, "status_details": "Seen.", "status_date": "2026-12-28T13:03:00Z", "substatus": { "code": code, "text": "", "action_required": act }, "location": { "city": "SPOKANE VALLEY", "state": "wa" } } }));
        for (s, c, act, want) in [("PRE_TRANSIT", "information_received", false, Place::Label), ("UNKNOWN", "other", false, Place::Label), ("TRANSIT", "package_departed", false, Place::Moving), ("TRANSIT", "out_for_delivery", false, Place::Out), ("TRANSIT", "delivery_attempted", true, Place::Problem), ("DELIVERED", "delivered", false, Place::Delivered), ("RETURNED", "return_to_sender", false, Place::Problem), ("FAILURE", "package_lost", true, Place::Problem)] {
            assert_eq!(t(s, c, act).state, want, "{s} {c}");
        }
        assert_eq!(t("TRANSIT", "", false), Track { state: Place::Moving, what: "Seen.".into(), place: "Spokane Valley, WA".into(), at: "2026-12-28T13:03:00Z".into(), due: "2026-12-31".into(), looked: String::new() });
        assert_eq!(read_track(&json!({ "tracking_status": null })), Track::default());
    }

    #[test]
    fn a_half_filled_address_is_not_sent() {
        let o = Order { no: "1".into(), ..Default::default() };
        assert!(rates(&o, &Address::default(), "a@b.c").unwrap_err().to_string().contains("ship from"));
    }
}
