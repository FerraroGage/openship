//! Postage, through the person's own Shippo account. A test key gives labels that cost nothing and
//! can't be used. With no key at all, the app draws its own practice labels.

use crate::customs;
use crate::carriers::{self, Batch, Offer, Place, Rate, Sent, Service, Track, Want, NOBODY_SAYS};
use crate::cartons::{Boxes, Carton};
use crate::orders::{Address, Label, Order, Parcel};
use crate::origins::Places;
use crate::pack::Quote;
use crate::web::{ask, ask_within, cents, cut, host, keys, Body};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{mpsc::channel, Arc, Mutex};
use std::time::{Duration, Instant};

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

/// How many orders are asked about side by side, and how many questions about other boxes one price may lead to.
const BESIDE: usize = 6;
const EXTRA: usize = 30;
/// How long the other boxes may take after the usual ones have their prices.
const PATIENCE: Duration = Duration::from_secs(4);

type Asks = Arc<dyn Fn(&Order) -> Result<Vec<Rate>> + Send + Sync>;

/// Prices for these orders, asked for side by side. With `boxes`, other boxes that the parts fit in are asked about too,
/// and the cheapest one is taken. All orders with the same things in them go in the same box.
pub fn quote(orders: &[Order], places: Places, want: &Want, boxes: Option<&Boxes>) -> Result<Quote> {
    let ask = move |o: &Order| { let p = places.of(o); rates_kept(o, &p.at, &p.email) };
    quote_by(orders, want, &|o| boxes.map_or(vec![], |b| b.others(o)), Arc::new(ask), PATIENCE)
}

/// Orders with the same things in them, while their prices come in.
struct Same<'a> {
    orders: Vec<&'a Order>,
    /// The first is the one that they go in anyway, with the parcel as it is.
    boxes: Vec<(Carton, Option<Parcel>)>,
    /// What each box has so far. One without an answer for every order is out.
    got: Vec<Option<HashMap<i64, Vec<Rate>>>>,
}

impl Same<'_> {
    /// The orders that have all of their prices, in the boxes that are still in it.
    fn batch(&self) -> (Batch, Vec<usize>) {
        let first = self.got[0].as_ref();
        let ids: Vec<i64> = self.orders.iter().map(|o| o.id).filter(|i| first.is_some_and(|g| g.contains_key(i))).collect();
        let in_: Vec<usize> = (0..self.boxes.len()).filter(|b| self.got[*b].as_ref().is_some_and(|g| ids.iter().all(|i| g.contains_key(i)))).collect();
        let offers = in_.iter().map(|b| Offer { carton: self.boxes[*b].0.clone(), found: ids.iter().filter_map(|i| Some((*i, self.got[*b].as_ref()?.get(i)?.clone()))).collect() }).collect();
        (Batch { offers }, in_)
    }
}

fn quote_by(orders: &[Order], want: &Want, others: &dyn Fn(&Order) -> Vec<(Carton, Parcel)>, ask: Asks, patience: Duration) -> Result<Quote> {
    let by = orders.iter().filter_map(|o| Some((o.id, o.extra.as_ref()?.by.clone()))).collect();
    let mut all: Vec<Same> = vec![];
    let mut jobs = vec![];
    for o in orders {
        let k = all.iter().position(|s| s.orders[0].key == o.key).unwrap_or_else(|| {
            all.push(Same { orders: vec![], boxes: vec![(o.carton.clone(), None)], got: vec![] });
            all.len() - 1
        });
        all[k].orders.push(o);
        jobs.push((k, o));
    }
    // With many kinds of orders at once, the first ones get the other boxes, so that Shippo doesn't turn anything away.
    let mut left = EXTRA;
    for s in &mut all {
        let each = s.orders.len().min(BESIDE);
        s.boxes.extend(others(s.orders[0]).into_iter().take(left / each).map(|(c, p)| (c, Some(p))));
        left -= each * (s.boxes.len() - 1);
        s.got = vec![Some(HashMap::new()); s.boxes.len()];
    }
    for some in jobs.chunks(BESIDE) {
        let (tell, hear) = channel();
        let (mut first, mut more) = (some.len(), 0);
        for (k, o) in some {
            for (n, (_, parcel)) in all[*k].boxes.iter().enumerate().filter(|(n, _)| all[*k].got[*n].is_some()) {
                more += usize::from(n > 0);
                let mut o = (*o).clone();
                if let Some(p) = parcel {
                    o.parcel = Some(p.clone());
                }
                let (k, ask, tell) = (*k, ask.clone(), tell.clone());
                std::thread::spawn(move || _ = tell.send((k, n, o.id, ask(&o))));
            }
        }
        drop(tell);
        let mut until = Instant::now() + patience;
        while first + more > 0 {
            let next = if first > 0 { hear.recv().ok() } else { hear.recv_timeout(until.saturating_duration_since(Instant::now())).ok() };
            let Some((k, n, id, r)) = next else { break };
            let got = &mut all[k].got[n];
            if n > 0 {
                more -= 1;
                // It was only a try. Without this one, the box is out for all of them.
                match (r, &mut *got) {
                    (Ok(r), Some(g)) => _ = g.insert(id, r),
                    _ => *got = None,
                }
                continue;
            }
            got.get_or_insert_default().insert(id, r?);
            first -= 1;
            if first == 0 {
                until = Instant::now() + patience;
            }
        }
        if first > 0 {
            bail!("Couldn't get a price. Try again.");
        }
        for s in &mut all {
            let (batch, in_) = s.batch();
            let had = batch.offers.first().map_or(0, |o| o.found.len());
            let ahead = if had >= BESIDE && had < s.orders.len() { in_.get(batch.ahead(want, &by)).copied() } else { None };
            for n in 1..s.boxes.len() {
                // In a big group, only the box that is ahead after the first few is asked about for the rest.
                if !in_.contains(&n) || ahead.is_some_and(|a| a != n) {
                    s.got[n] = None;
                }
            }
        }
    }
    let ids: Vec<i64> = orders.iter().map(|o| o.id).collect();
    carriers::quote(&all.iter().map(|s| s.batch().0).collect::<Vec<_>>(), &ids, want, &by)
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

/// Prices from a moment ago: what was asked, when, and the answer. Shippo keeps them much longer than this.
static KEPT: Mutex<Vec<(u64, Instant, Vec<Rate>)>> = Mutex::new(vec![]);
const FRESH: Duration = Duration::from_secs(180);

/// The same as `rates`, without asking twice for the same order in the same box within a few minutes. Each order has
/// answers of its own, because a rate only buys one label.
fn rates_kept(o: &Order, from: &Address, email: &str) -> Result<Vec<Rate>> {
    let mut h = DefaultHasher::new();
    // Everything that ends up in the question, and whose account it is.
    (token()?, o.id, &o.no, &o.mail, address(from, email).to_string(), address(&o.to, "").to_string(), o.parcel.as_ref().map(size).map(|s| s.to_string()), extra(o).to_string(), format!("{:?}", o.form)).hash(&mut h);
    let what = h.finish();
    let all = || KEPT.lock().unwrap_or_else(|e| e.into_inner());
    {
        let mut all = all();
        all.retain(|k| k.1.elapsed() < FRESH);
        if let Some(k) = all.iter().find(|k| k.0 == what) {
            return Ok(k.2.clone());
        }
    }
    let got = rates(o, from, email)?;
    all().push((what, Instant::now(), got.clone()));
    Ok(got)
}

/// A rate that was used, or that didn't work, is no answer any more.
fn forget(rate: &str) {
    KEPT.lock().unwrap_or_else(|e| e.into_inner()).retain(|k| !k.2.iter().any(|r| r.id == rate));
}

/// Pays for one label. One for abroad can have several pages, so it comes as a PDF.
pub fn buy(rate: &str, note: &str, abroad: bool) -> Bought {
    forget(rate);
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

    /// Asks about boxes with a made-up carrier, and says which boxes it was asked about.
    fn tried(orders: &[Order], others: &[f64], want: &Want, price: impl Fn(&Order, f64) -> Result<Vec<(&'static str, i64)>> + Send + Sync + 'static) -> (Result<Quote>, Vec<(i64, f64)>) {
        let seen = Arc::new(Mutex::new(vec![]));
        let log = seen.clone();
        let ask = move |o: &Order| {
            let long = o.parcel.as_ref().map_or(0.0, |p| p.long);
            log.lock().unwrap().push((o.id, long));
            Ok(price(o, long)?.into_iter().map(|(n, cents)| { let (carrier, service) = n.split_once(' ').unwrap(); Rate { id: format!("{}-{long}-{n}", o.id), carrier: carrier.into(), service: service.into(), cents, days: if n.contains("Air") { 2 } else { 4 } } }).collect())
        };
        let more: Vec<(Carton, Parcel)> = others.iter().map(|l| { let c = Carton { long: *l, wide: 10.0, high: 3.0, why: "cheap".into(), ..Default::default() }; let p = c.weighing(20.0); (c, p) }).collect();
        let q = quote_by(orders, want, &|_| more.clone(), Arc::new(ask), Duration::from_millis(300));
        let mut seen = seen.lock().unwrap().clone();
        seen.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        (q, seen)
    }
    fn some(n: i64) -> Vec<Order> {
        let carton = Carton { long: 12.0, wide: 9.0, high: 4.0, why: "usual".into(), ..Default::default() };
        (1..=n).map(|id| Order { id, no: id.to_string(), key: "belt".into(), parcel: Some(carton.weighing(20.0)), carton: carton.clone(), ..Default::default() }).collect()
    }
    /// The box that it is for, what it saves, the total and the service.
    fn got(q: Result<Quote>) -> (Option<f64>, i64, i64, String) {
        let q = q.unwrap();
        (q.box_of(1).map(|c| c.long), q.swaps.first().map_or(0, |s| s.saves), q.total, q.service.clone())
    }

    #[test]
    fn a_bigger_box_that_costs_less_wins() {
        let w = Want::default();
        let (q, seen) = tried(&some(1), &[14.0, 20.0], &w, |_, l| Ok(if l == 14.0 { vec![("UPS Ground", 812), ("USPS Priority Mail", 1010)] } else { vec![("UPS Ground", 1100), ("USPS Priority Mail", 1002)] }));
        assert_eq!(seen, [(1, 12.0), (1, 14.0), (1, 20.0)]);
        let q = q.unwrap();
        assert_eq!((q.rates[0].1.as_str(), q.swaps[0].was.long, q.swaps[0].ids.clone()), ("1-14-UPS Ground", 12.0, vec![1]));
        // The other service costs less in the usual box, so it stays in that one.
        let p = q.with("USPS Priority Mail").unwrap();
        assert_eq!((p.rates[0].1.as_str(), p.total, p.swaps.len()), ("1-12-USPS Priority Mail", 1002, 0));
        assert_eq!(got(Ok(q)), (Some(14.0), 190, 812, "UPS Ground".into()));
    }

    #[test]
    fn at_the_same_price_it_stays_the_usual_box() {
        let (q, _) = tried(&some(1), &[14.0, 20.0], &Want::default(), |_, l| Ok(vec![("UPS Ground", if l == 20.0 { 900 } else { 800 })]));
        assert_eq!(got(q), (None, 0, 800, "UPS Ground".into()));
    }

    #[test]
    fn a_box_without_an_answer_changes_nothing() {
        let alone = got(tried(&some(2), &[], &Want::default(), |_, _| Ok(vec![("UPS Ground", 800)])).0);
        // One fails, one is far too slow, and one only has a price for the first order.
        let began = Instant::now();
        let (q, _) = tried(&some(2), &[14.0, 15.0, 16.0], &Want::default(), |o, l| match l as i64 {
            14 => bail!("No."),
            15 => { std::thread::sleep(Duration::from_secs(3)); Ok(vec![("UPS Ground", 100)]) }
            16 if o.id == 2 => bail!("No."),
            16 => Ok(vec![("UPS Ground", 100)]),
            _ => Ok(vec![("UPS Ground", 800)]),
        });
        assert_eq!(got(q), alone);
        assert!(began.elapsed() < Duration::from_secs(2));
        // Without the usual box there is no price, as before.
        let (q, _) = tried(&some(1), &[14.0], &Want::default(), |_, l| if l == 12.0 { bail!("Shippo said no.") } else { Ok(vec![("UPS Ground", 100)]) });
        assert_eq!(q.unwrap_err().to_string(), "Shippo said no.");
    }

    #[test]
    fn a_group_goes_in_one_box() {
        // The first one would be cheaper in the usual box, and both together aren't.
        let (q, _) = tried(&some(2), &[14.0], &Want::default(), |o, l| Ok(vec![("UPS Ground", match (o.id, l as i64) { (1, 12) => 700, (1, _) => 750, (_, 12) => 900, _ => 600 })]));
        let q = q.unwrap();
        assert_eq!((q.total, q.swaps[0].saves, q.swaps[0].ids.clone(), q.rates.iter().map(|r| r.1.as_str()).collect::<Vec<_>>()), (1350, 250, vec![1, 2], vec!["1-14-UPS Ground", "2-14-UPS Ground"]));
        // In a big group only the box that is ahead is asked about to the end, and it has to win over all of them.
        let (q, seen) = tried(&some(9), &[14.0, 20.0], &Want::default(), |_, l| Ok(vec![("UPS Ground", match l as i64 { 12 => 800, 14 => 700, _ => 750 })]));
        assert_eq!((got(q), seen.len()), ((Some(14.0), 900, 6300, "UPS Ground".into()), 9 + 9 + 6));
        // Another kind of order has a box of its own, and there is an end to the questions.
        let mut all = some(2);
        all[1].key = "bin".into();
        let (q, _) = tried(&all, &[14.0], &Want::default(), |o, l| Ok(vec![("UPS Ground", if o.id == 2 && l == 14.0 { 500 } else { 700 })]));
        assert_eq!(q.unwrap().swaps.iter().map(|s| (s.ids.clone(), s.saves)).collect::<Vec<_>>(), [(vec![2], 200)]);
        let mut many = some(40);
        many.iter_mut().for_each(|o| o.key = o.no.clone());
        assert_eq!(tried(&many, &[14.0, 20.0, 22.0], &Want::default(), |_, _| Ok(vec![("UPS Ground", 700)])).1.len(), 40 + EXTRA);
    }

    #[test]
    fn what_was_asked_for_counts_in_every_box() {
        let price = |_: &Order, l: f64| Ok(if l == 12.0 { vec![("USPS Ground Advantage", 540), ("UPS Ground", 700), ("UPS Next Day Air", 2000)] } else { vec![("USPS Ground Advantage", 600), ("UPS Ground", 500), ("UPS Next Day Air", 1800)] });
        let usps = Want { prefer: Some(carriers::Carrier::Usps), up_to: 50, ..Default::default() };
        // USPS costs 40 cents more than the other box, which is little enough.
        assert_eq!(got(tried(&some(1), &[14.0], &usps, price).0), (None, 0, 540, "USPS Ground Advantage".into()));
        assert_eq!(got(tried(&some(1), &[14.0], &Want { up_to: 39, ..usps }, price).0), (Some(14.0), 40, 500, "UPS Ground".into()));
        // The fastest stays the fastest, in the box where that costs less.
        assert_eq!(got(tried(&some(1), &[14.0], &Want { fast: true, ..usps }, price).0), (Some(14.0), 200, 1800, "UPS Next Day Air".into()));
        // A rule's service stays, and so does a company that was asked for by name.
        let mut o = some(1);
        o[0].extra = Some(crate::extras::Extra { by: "usps ground".into(), ..Default::default() });
        assert_eq!(got(tried(&o, &[14.0], &Want::default(), price).0), (None, 0, 540, "USPS Ground Advantage".into()));
        assert_eq!(got(tried(&some(1), &[14.0], &Want { only: Some(carriers::Carrier::Ups), said: true, ..usps }, price).0), (Some(14.0), 200, 500, "UPS Ground".into()));
    }

    #[test]
    fn a_half_filled_address_is_not_sent() {
        let o = Order { no: "1".into(), ..Default::default() };
        assert!(rates(&o, &Address::default(), "a@b.c").unwrap_err().to_string().contains("ship from"));
    }
}
