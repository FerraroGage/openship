//! Reads what a shop has at ShipStation, so that it can move here: over ShipStation's API, or from the files that
//! ShipStation exports. Nothing is ever written there, and every request is a GET. switch.rs takes over what was found.
//!
//! What this goes by, looked up in December 2026: the API's version 1 at ssapi.shipstation.com, with a key and a secret,
//! 40 requests a minute, pages of up to 500, and times in Pacific time. It comes with the Standard plan and higher. The
//! newer version 2 has no list of tags and no orders, so it isn't used.

use crate::db::{squash, Item};
use crate::files;
use crate::hand::Known;
use crate::orders::{Address, FromStore, Line, Parcel};
use crate::web::{self, cents};
use anyhow::{bail, ensure, Result};
use chrono::{Datelike, Duration as Days, Local, NaiveDate, NaiveDateTime, TimeZone, Weekday};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::{Duration, Instant};

pub const REAL: &str = "https://ssapi.shipstation.com";
/// Set when somebody doesn't want to wait for the rest.
pub static STOP: AtomicBool = AtomicBool::new(false);
pub const STOPPED: &str = "Stopped. Nothing was changed.";
/// More orders than this only make the app slow. The newest ones come first.
pub const MOST_PAST: usize = 30_000;
/// How many buyers are offered for the address book.
pub const BUYERS: usize = 500;

/// Hears what is being read, how far that is, and of how many.
pub type Tell<'a> = &'a dyn Fn(&str, usize, usize);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Product {
    pub item: Item,
    /// The box that one of it ships in.
    pub parcel: Option<Parcel>,
    /// For customs: what it is, where it was made, and its tariff code.
    pub goods: [String; 3],
}

/// An order that waits at ShipStation.
#[derive(Clone, Debug, Default)]
pub struct Waiting {
    /// The store that it comes from, as this app calls it, or nothing when it isn't one of those.
    pub shop: String,
    /// What the store is called there.
    pub shop_name: String,
    /// ShipStation's other name for the order. Some stores put their own number there.
    pub key: String,
    pub held: bool,
    pub until: Option<NaiveDate>,
    pub tags: Vec<String>,
    pub note: String,
    pub whose: String,
    pub parcel: Option<Parcel>,
    pub order: FromStore,
}

/// Something that went out already.
#[derive(Clone, Debug, Default)]
pub struct Past {
    /// The number of the shipment, or something that is always the same for it.
    pub ext: String,
    pub no: String,
    pub shop: String,
    pub to: Address,
    pub mail: String,
    /// UTC, and this computer's time.
    pub placed: String,
    pub shipped: String,
    pub carrier: String,
    pub service: String,
    pub tracking: String,
    pub cost: i64,
    pub total: i64,
    pub ship_paid: i64,
    /// ShipStation says that nothing of this order is left to send.
    pub whole: bool,
    pub lines: Vec<Line>,
}

#[derive(Clone, Debug, Default)]
pub struct Place {
    pub title: String,
    pub at: Address,
    pub main: bool,
}

/// All that was found, whichever way it was read.
#[derive(Clone, Debug, Default)]
pub struct Found {
    /// True over the API, false from files.
    pub api: bool,
    /// The names of the files that were read, with what is in each.
    pub files: Vec<(String, &'static str)>,
    /// Names and colors, like #800080. Files have no colors.
    pub tags: Vec<(String, String)>,
    pub places: Vec<Place>,
    pub products: Vec<Product>,
    pub without_sku: usize,
    pub waiting: Vec<Waiting>,
    pub buyers: Vec<Known>,
    pub buyers_all: usize,
    /// The sides of boxes that were used a lot, with how often.
    pub sizes: Vec<([f64; 3], usize)>,
    /// How many went out in the last 3 months, the last 12, and ever.
    pub past_count: [usize; 3],
    /// From files. Over the API they are only read once somebody wants them.
    pub past: Vec<Past>,
    /// Cancelled labels and labels for returns, which don't come over.
    pub void: usize,
    pub stores: Vec<(String, String)>,
    pub ids: HashMap<String, (String, String)>,
    pub people: HashMap<String, String>,
}

/// Which of our stores a marketplace is.
pub fn shop_of(market: &str) -> &'static str {
    let m = squash(market);
    for (word, id) in [
        ("ebay", "ebay"), ("bigcommerce", "bigcommerce"), ("shopify", "shopify"), ("amazon", "amazon"), ("walmart", "walmart"), ("etsy", "etsy"), ("woocommerce", "woo"),
        ("squarespace", "squarespace"), ("magento", "magento"), ("adobecommerce", "magento"), ("godaddy", "godaddy"), ("wix", "wix"), ("customstore", "site"),
    ] {
        if m.contains(word) {
            return id;
        }
    }
    ""
}

fn s(v: &Value) -> String {
    match v {
        Value::String(t) => t.trim().into(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}
fn f(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str()?.trim().parse().ok()).unwrap_or(0.0)
}
fn cut(t: &str, n: usize) -> String {
    t.trim().chars().take(n).collect()
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

/// Pacific time in UTC. The clocks change at 2 in the morning, on the second Sunday of March and the first of November.
pub fn from_pacific(t: NaiveDateTime) -> NaiveDateTime {
    let change = |month, nth| NaiveDate::from_weekday_of_month_opt(t.year(), month, Weekday::Sun, nth).and_then(|d| d.and_hms_opt(2, 0, 0));
    let summer = change(3, 2).is_some_and(|c| t >= c) && change(11, 1).is_some_and(|c| t < c);
    t + Days::hours(if summer { 7 } else { 8 })
}
fn moment(t: &str) -> Option<NaiveDateTime> {
    let t = t.trim().replace(' ', "T");
    NaiveDateTime::parse_from_str(t.get(..19)?, "%Y-%m-%dT%H:%M:%S").ok()
}
fn utc(t: &str) -> String {
    let at = moment(t).or_else(|| day(t)?.and_hms_opt(12, 0, 0)).map(from_pacific);
    at.map_or(String::new(), |t| t.format("%Y-%m-%dT%H:%M:%SZ").to_string())
}
/// The day of a label, with the time that it was made when that was the same day.
fn shipped(ship: &str, made: &str) -> String {
    match (day(ship), moment(made)) {
        (d, Some(m)) if d.is_none_or(|d| d == m.date()) => Local.from_utc_datetime(&from_pacific(m)).format("%Y-%m-%d %H:%M:%S").to_string(),
        (Some(d), _) => format!("{d} 12:00:00"),
        _ => String::new(),
    }
}
/// A day, whichever way a file writes it.
pub fn day(t: &str) -> Option<NaiveDate> {
    let t = t.trim();
    let first = t.split([' ', 'T']).next()?;
    ["%Y-%m-%d", "%m/%d/%Y", "%m/%d/%y", "%m-%d-%Y"].iter().find_map(|f| NaiveDate::parse_from_str(first, f).ok().filter(|d| d.year() > 2000 && d.year() < 2100))
}

fn address(a: &Value) -> Address {
    let two = [s(&a["street2"]), s(&a["street3"])].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ");
    let zip = [s(&a["postalCode"]), s(&a["zip"])].into_iter().find(|z| !z.is_empty()).unwrap_or_default();
    let country = [s(&a["country"]), s(&a["countryCode"])].into_iter().find(|z| !z.is_empty()).unwrap_or_default();
    Address { name: s(&a["name"]), company: s(&a["company"]), street1: s(&a["street1"]), street2: two, city: s(&a["city"]), state: s(&a["state"]), zip, country: crate::customs::code(&country), phone: s(&a["phone"]) }
}

/// Only when everything about the box is known.
fn parcel(ounces: f64, sides: [f64; 3]) -> Option<Parcel> {
    let n = |x: f64| (x * 100.0).round() / 100.0;
    (ounces > 0.0 && ounces <= 1120.0 && sides.iter().all(|x| *x > 0.0 && *x <= 108.0)).then(|| Parcel { ounces: n(ounces), long: n(sides[0]), wide: n(sides[1]), high: n(sides[2]) })
}
fn weight(w: &Value) -> f64 {
    let each = match s(&w["units"]).to_lowercase().as_str() {
        "pounds" | "pound" | "lbs" | "lb" => 16.0,
        "grams" | "gram" | "g" => 0.035274,
        _ => 1.0,
    };
    f(&w["value"]) * each
}
fn sides(d: &Value) -> [f64; 3] {
    let each = if s(&d["units"]).to_lowercase().starts_with('c') { 1.0 / 2.54 } else { 1.0 };
    ["length", "width", "height"].map(|k| f(&d[k]) * each)
}

fn lines(all: &Value) -> Vec<Line> {
    list(all).iter().filter(|l| l["adjustment"] != true && f(&l["quantity"]) > 0.0).enumerate().map(|(k, l)| Line {
        ext: [s(&l["lineItemKey"]), s(&l["orderItemId"]), k.to_string()].into_iter().find(|x| !x.is_empty()).unwrap_or_default(),
        sku: s(&l["sku"]),
        name: [s(&l["name"]), s(&l["sku"]), "Something".into()].into_iter().find(|x| !x.is_empty()).unwrap_or_default(),
        options: list(&l["options"]).iter().map(|o| format!("{}: {}", s(&o["name"]), s(&o["value"]))).collect::<Vec<_>>().join(", "),
        count: f(&l["quantity"]) as i64,
        price: cents(&l["unitPrice"]).max(0),
        image: Some(s(&l["imageUrl"])).filter(|u| u.starts_with("https://")).unwrap_or_default(),
        ..Default::default()
    }).collect()
}

/// "stamps_com" and "usps_ground_advantage" in the words that this app has.
fn carrier(code: &str, service: &str, number: &str) -> (String, String) {
    let by = crate::carriers::Carrier::of(service).or_else(|| crate::carriers::Carrier::of(code)).or_else(|| crate::carriers::Carrier::of_number(number));
    let word = |w: &str| match w.to_lowercase().as_str() {
        "usps" => "USPS".to_string(),
        "ups" => "UPS".into(),
        "fedex" => "FedEx".into(),
        "dhl" => "DHL".into(),
        w => w.chars().next().map_or(String::new(), |c| c.to_uppercase().chain(w.chars().skip(1)).collect()),
    };
    let nice = |t: &str| if t.contains('_') || !t.contains(' ') { t.split('_').map(word).collect::<Vec<_>>().join(" ").replace("Stamps Com", "USPS") } else { t.to_string() };
    (by.map_or_else(|| nice(code), |c| c.name().to_string()), cut(&nice(service), 60))
}

pub struct Api {
    base: String,
    auth: String,
}

impl Api {
    pub fn new(key: &str, secret: &str) -> Self {
        Self::at(&web::host("shipstation", REAL), key, secret)
    }
    fn at(base: &str, key: &str, secret: &str) -> Self {
        Self { base: base.into(), auth: web::basic(key.trim(), secret.trim()) }
    }

    /// Waits as long as ShipStation asks for, and hears when somebody has had enough.
    fn rest(seconds: u64, tell: Tell) -> Result<()> {
        let until = Instant::now() + Duration::from_secs(seconds.clamp(1, 90));
        while Instant::now() < until {
            ensure!(!STOP.load(SeqCst), STOPPED);
            tell("wait", until.saturating_duration_since(Instant::now()).as_secs() as usize + 1, 0);
            std::thread::sleep(Duration::from_millis(250));
        }
        Ok(())
    }

    /// The only way that this app talks to ShipStation: it reads.
    fn get(&self, path: &str, tell: Tell) -> Result<Value> {
        let mut tries = 0;
        loop {
            ensure!(!STOP.load(SeqCst), STOPPED);
            let a = web::ask("ShipStation", "GET", &format!("{}{path}", self.base), &[("Authorization", &self.auth)], None)?;
            tries += 1;
            match a.status {
                200..=299 => {
                    let v: Value = match serde_json::from_str(&a.text) {
                        Ok(v) => v,
                        Err(_) => bail!("ShipStation sent something that can't be read. Try again in a minute."),
                    };
                    if a.left == Some(0) {
                        Self::rest(a.wait.unwrap_or(5), tell)?;
                    }
                    return Ok(v);
                }
                401 | 403 => bail!("ShipStation doesn’t take that key and secret. Copy both once more. A key also ends after the 3, 6 or 12 months that were picked for it, and it only works with the Standard plan or higher. Without it, use the files."),
                429 if tries < 8 => Self::rest(a.wait.unwrap_or(30), tell)?,
                500..=599 if tries < 4 => Self::rest(2 * tries, tell)?,
                429 => bail!("ShipStation has had too many questions, maybe from another program too. Try again in a few minutes."),
                n => bail!("ShipStation can’t answer right now ({n}). Try again later."),
            }
        }
    }

    /// Goes through all pages of a list, or up to `most` of it. Gives back how many there are in all.
    fn pages(&self, path: &str, name: &str, what: &str, most: usize, tell: Tell, each: &mut dyn FnMut(&Value)) -> Result<usize> {
        let (mut had, mut all) = (0, 0);
        for page in 1..=most.div_ceil(500) {
            let v = self.get(&format!("{path}{}page={page}&pageSize=500", if path.contains('?') { '&' } else { '?' }), tell)?;
            let rows = list(&v[name]);
            rows.iter().for_each(&mut *each);
            had += rows.len();
            all = all.max(f(&v["total"]) as usize).max(had);
            tell(what, had, all);
            if rows.is_empty() || page as f64 >= f(&v["pages"]) {
                break;
            }
        }
        Ok(all)
    }

    fn how_many(&self, path: &str, tell: Tell) -> Result<usize> {
        Ok(f(&self.get(&format!("{path}{}page=1&pageSize=1", if path.contains('?') { '&' } else { '?' }), tell)?["total"]) as usize)
    }

    /// Everything but the past shipments, of which it only asks how many there are.
    pub fn look(&self, tell: Tell) -> Result<Found> {
        let mut x = Found { api: true, ..Default::default() };
        tell("shop", 0, 0);
        let tags = self.get("/accounts/listtags", tell)?;
        let ids: HashMap<String, String> = list(&tags).iter().map(|t| (s(&t["tagId"]), cut(&s(&t["name"]), 30))).collect();
        x.tags = list(&tags).iter().map(|t| (cut(&s(&t["name"]), 30), s(&t["color"]))).filter(|t| !t.0.is_empty()).collect();
        for st in list(&self.get("/stores", tell)?) {
            let (market, name) = (s(&st["marketplaceName"]), s(&st["storeName"]));
            x.ids.insert(s(&st["storeId"]), (shop_of(&market).into(), name.clone()));
            x.stores.push((shop_of(&market).into(), name));
        }
        for u in list(&self.get("/users", tell)?) {
            x.people.insert(s(&u["userId"]), [s(&u["name"]), s(&u["userName"])].into_iter().find(|n| !n.is_empty()).unwrap_or_default());
        }
        x.places = list(&self.get("/warehouses", tell)?).iter().map(|w| Place { title: cut(&s(&w["warehouseName"]), 30), at: address(&w["originAddress"]), main: w["isDefault"] == true }).filter(|p| p.at.whole()).collect();
        let (mut products, mut bare) = (vec![], 0);
        self.pages("/products", "products", "products", 100_000, tell, &mut |p| match product(p) {
            Some(p) => products.push(p),
            None => bare += 1,
        })?;
        (x.products, x.without_sku) = (products, bare);
        let mut waiting = vec![];
        for status in ["awaiting_shipment", "on_hold"] {
            self.pages(&format!("/orders?orderStatus={status}&sortBy=OrderDate&sortDir=DESC"), "orders", "orders", 5000, tell, &mut |o| waiting.push(order(o, &x, &ids)))?;
        }
        x.waiting = waiting;
        let mut buyers = vec![];
        x.buyers_all = self.pages("/customers?sortBy=ModifyDate&sortDir=DESC", "customers", "buyers", BUYERS, tell, &mut |c| buyers.push(Known { to: address(c), mail: s(&c["email"]) }))?;
        x.buyers = buyers.into_iter().filter(|k| k.to.whole() && !k.to.name.is_empty()).collect();
        // The newest shipments show which boxes are used.
        let mut boxes: Vec<[f64; 3]> = vec![];
        let all = self.pages("/shipments?sortBy=ShipDate&sortDir=DESC", "shipments", "past", 500, tell, &mut |p| if p["voided"] != true { boxes.push(sides(&p["dimensions"])) })?;
        x.sizes = usual_sizes(&boxes);
        x.past_count = [self.how_many(&since(3), tell)?, self.how_many(&since(12), tell)?, all];
        Ok(x)
    }

    /// What went out in the last so many months, or ever. The orders are asked for too, because only they say which store
    /// it was, when it was bought, and what was paid.
    pub fn past(&self, months: u32, x: &mut Found, tell: Tell) -> Result<Vec<Past>> {
        let from = start(months);
        let mut orders: HashMap<String, (String, String, String, i64, i64)> = HashMap::new();
        let back = from.map_or(String::new(), |d| format!("&orderDateStart={}", d - Days::days(45)));
        let ids = x.ids.clone();
        self.pages(&format!("/orders?orderStatus=shipped&sortBy=OrderDate&sortDir=DESC{back}"), "orders", "sold", MOST_PAST * 2, tell, &mut |o| {
            let shop = ids.get(&s(&o["advancedOptions"]["storeId"])).map_or(String::new(), |i| i.0.clone());
            orders.insert(s(&o["orderId"]), (shop, s(&o["customerEmail"]), utc(&s(&o["orderDate"])), cents(&o["orderTotal"]), cents(&o["shippingAmount"])));
        })?;
        let (mut out, mut void): (BTreeMap<String, Past>, usize) = (BTreeMap::new(), 0);
        self.pages(&format!("{}&includeShipmentItems=true&sortBy=ShipDate&sortDir=DESC", since(months)), "shipments", "past", MOST_PAST, tell, &mut |p| {
            if p["voided"] == true || p["isReturnLabel"] == true {
                void += 1;
                return;
            }
            let (carrier, service) = carrier(&s(&p["carrierCode"]), &s(&p["serviceCode"]), &s(&p["trackingNumber"]));
            let (id, lines, gone) = (s(&p["orderId"]), lines(&p["shipmentItems"]), shipped(&s(&p["shipDate"]), &s(&p["createDate"])));
            let o = orders.get(&id);
            let sum = lines.iter().map(|l| l.price * l.count).sum();
            out.insert(s(&p["shipmentId"]), Past {
                ext: s(&p["shipmentId"]), no: s(&p["orderNumber"]), shop: o.map_or(String::new(), |o| o.0.clone()), to: address(&p["shipTo"]),
                mail: [o.map_or(String::new(), |o| o.1.clone()), s(&p["customerEmail"])].into_iter().find(|m| m.contains('@')).unwrap_or_default(),
                placed: o.map(|o| o.2.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| utc(&s(&p["createDate"]))),
                shipped: gone, carrier, service, tracking: s(&p["trackingNumber"]), cost: cents(&p["shipmentCost"]) + cents(&p["insuranceCost"]),
                total: o.map_or(sum, |o| o.3), ship_paid: o.map_or(0, |o| o.4), whole: o.is_some(), lines,
            });
        })?;
        x.void = void;
        Ok(in_order(out.into_values().collect()))
    }
}

/// The first box of an order comes before its others.
fn in_order(mut all: Vec<Past>) -> Vec<Past> {
    all.sort_by(|a, b| (&a.shipped, &a.ext).cmp(&(&b.shipped, &b.ext)));
    all
}

fn start(months: u32) -> Option<NaiveDate> {
    (months < 100).then(|| Local::now().date_naive()).and_then(|d| d.checked_sub_months(chrono::Months::new(months)))
}
fn since(months: u32) -> String {
    format!("/shipments?shipDateStart={}", start(months).map_or("2000-01-01".into(), |d| d.to_string()))
}
/// Whether something went out in the last so many months.
pub fn lately(shipped: &str, months: u32) -> bool {
    start(months).is_none_or(|d| shipped.get(..10).is_some_and(|s| *s >= *d.to_string()))
}

/// The boxes that were used three times or more, the most used ones first.
fn usual_sizes(all: &[[f64; 3]]) -> Vec<([f64; 3], usize)> {
    let mut n: BTreeMap<[i64; 3], usize> = BTreeMap::new();
    for b in all.iter().filter(|b| b.iter().all(|x| *x > 0.0 && *x <= 108.0)) {
        let mut k = b.map(|x| (x * 100.0).round() as i64);
        k.sort_by(|a, b| b.cmp(a));
        *n.entry(k).or_default() += 1;
    }
    let mut v: Vec<_> = n.into_iter().filter(|x| x.1 >= 3).map(|(k, n)| (k.map(|x| x as f64 / 100.0), n)).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1));
    v.truncate(8);
    v
}

/// A product, or nothing when it has no SKU to know it by.
fn product(p: &Value) -> Option<Product> {
    let sku = cut(&s(&p["sku"]), 200);
    if squash(&sku).is_empty() {
        return None;
    }
    let oz = f(&p["weightOz"]);
    let money = |v: &Value| if f(v) > 0.0 { s(v) } else { String::new() };
    let alias = list(&p["aliases"]).iter().map(|a| [s(a), s(&a["name"]), s(&a["sku"])].into_iter().find(|x| !x.is_empty()).unwrap_or_default()).filter(|a| !a.is_empty() && *a != sku).collect::<Vec<_>>().join(", ");
    Some(Product {
        parcel: parcel(oz, ["length", "width", "height"].map(|k| f(&p[k]))),
        goods: [cut(&s(&p["customsDescription"]), 100), country(&s(&p["customsCountryCode"])), s(&p["customsTariffNo"]).chars().filter(char::is_ascii_digit).collect()],
        item: Item {
            name: [s(&p["name"]), sku.clone()].into_iter().find(|n| !n.is_empty()).unwrap_or_default(),
            part_no: sku.clone(), place: s(&p["warehouseLocation"]), notes: s(&p["internalNotes"]), upc: s(&p["upc"]), alt: alias, price: money(&p["price"]), cost: money(&p["defaultCost"]),
            weight: if oz > 0.0 { ((oz * 100.0).round() / 100.0).to_string() } else { String::new() }, sku, ..Default::default()
        },
    })
}
/// Two letters, or nothing.
fn country(t: &str) -> String {
    if t.trim().is_empty() { String::new() } else { Some(crate::customs::code(t)).filter(|c| c.len() == 2).unwrap_or_default() }
}

fn order(o: &Value, x: &Found, tags: &HashMap<String, String>) -> Waiting {
    let (shop, shop_name) = x.ids.get(&s(&o["advancedOptions"]["storeId"])).cloned().unwrap_or_default();
    let no = s(&o["orderNumber"]);
    Waiting {
        key: s(&o["orderKey"]),
        held: o["orderStatus"] == "on_hold",
        until: day(&s(&o["holdUntilDate"])),
        tags: list(&o["tagIds"]).iter().filter_map(|t| tags.get(&s(t)).filter(|t| !t.is_empty()).cloned()).collect(),
        note: cut(&s(&o["internalNotes"]), 2000),
        whose: x.people.get(&s(&o["userId"])).cloned().unwrap_or_default(),
        parcel: parcel(weight(&o["weight"]), sides(&o["dimensions"])),
        order: FromStore {
            ext: no.clone(), no, to: address(&o["shipTo"]), mail: s(&o["customerEmail"]), total: cents(&o["orderTotal"]), ship_paid: cents(&o["shippingAmount"]).max(0),
            placed: utc(&s(&o["orderDate"])), due: utc(&s(&o["shipByDate"])), service: cut(&s(&o["requestedShippingService"]), 80), lines: lines(&o["items"]),
            said: s(&o["customerNotes"]), gift: s(&o["giftMessage"]), via: shop.clone(), ..Default::default()
        },
        shop, shop_name,
    }
}

// The files

/// A heading without its spaces, dashes and capitals, so that "Order - Number" and "OrderNumber" are the same.
fn bare(h: &str) -> String {
    h.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

struct Sheet {
    heads: Vec<String>,
    rows: Vec<Vec<String>>,
}
impl Sheet {
    fn has(&self, names: &[&str]) -> bool {
        names.iter().any(|n| self.heads.iter().any(|h| h == n))
    }
    /// What stands in the first of these columns that has something in it.
    fn cell(&self, r: &[String], names: &[&str]) -> String {
        names.iter().filter_map(|n| r.get(self.heads.iter().position(|h| h == n)?)).map(|t| t.trim().trim_start_matches('\'').to_string()).find(|t| !t.is_empty()).unwrap_or_default()
    }
}
const NO: &[&str] = &["ordernumber", "orderno", "order"];
const TRACK: &[&str] = &["shipmenttrackingnumber", "trackingnumber", "tracking"];
const STREET: &[&str] = &["shiptoaddress1", "street1", "address1", "shipstreet1", "addressline1"];
const MAIL: &[&str] = &["customeremail", "buyeremail", "email", "emailaddress"];

/// What a file holds, going by its headings.
fn kind(t: &Sheet) -> Option<&'static str> {
    if t.has(NO) {
        return Some(if t.has(TRACK) { "past" } else { "orders" });
    }
    if t.has(&["sku"]) && t.has(&["name", "productname"]) {
        return Some("products");
    }
    (t.has(STREET) && (t.has(MAIL) || t.has(&["username", "customername"]))).then_some("buyers")
}

/// Reads one file and adds what is in it. More than one can hold parts of the same orders.
pub fn file(path: &Path, x: &mut Found) -> Result<&'static str> {
    let name = path.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let mut rows = files::load(path)?;
    let t = Sheet { heads: rows.remove(0).iter().map(|h| bare(h)).collect(), rows };
    let Some(what) = kind(&t) else {
        bail!("“{name}” isn’t one of ShipStation’s lists of products, orders, shipments or customers. It goes by the headings in the first row.");
    };
    // The same file once more doesn't count twice.
    if x.files.iter().any(|f| f.0 == name && f.1 == what) {
        return Ok(what);
    }
    match what {
        "products" => read_products(&t, x),
        "orders" => read_orders(&t, x),
        "past" => read_past(&t, x),
        _ => {
            let known: Vec<Known> = t.rows.iter().map(|r| Known { to: file_address(&t, r), mail: t.cell(r, MAIL) }).filter(|k| k.to.whole() && !k.to.name.is_empty()).collect();
            x.buyers_all += t.rows.len();
            x.buyers.extend(known.into_iter().take(BUYERS.saturating_sub(x.buyers.len())));
        }
    }
    x.files.push((name, what));
    Ok(what)
}

fn file_address(t: &Sheet, r: &[String]) -> Address {
    let c = |n: &[&str]| t.cell(r, n);
    let country = crate::customs::code(&c(&["shiptocountry", "country", "countrycode", "shipcountry"]));
    let state = c(&["shiptostate", "state", "shipstate"]);
    Address {
        name: c(&["shiptoname", "recipientname", "recipient", "name", "customername", "fullname"]), company: c(&["shiptocompany", "company"]), street1: c(STREET),
        street2: [c(&["shiptoaddress2", "street2", "address2", "addressline2"]), c(&["shiptoaddress3", "street3", "address3"])].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", "),
        city: c(&["shiptocity", "city", "shipcity"]), state: if country == "US" { files::state(state) } else { state }, zip: c(&["shiptopostalcode", "postalcode", "zip", "zipcode", "shiptozip"]), country, phone: c(&["shiptophone", "phone", "phonenumber"]),
    }
}

fn read_products(t: &Sheet, x: &mut Found) {
    for r in &t.rows {
        let c = |n: &[&str]| t.cell(r, n);
        let sku = cut(&c(&["sku"]), 200);
        if squash(&sku).is_empty() {
            x.without_sku += 1;
            continue;
        }
        // The weight is there twice, and the first of these is always in ounces.
        let oz = c(&["weightoz"]).parse::<f64>().ok().filter(|n| *n > 0.0).or_else(|| files::ounces(&c(&["weight", "itemweight"]))).unwrap_or(0.0);
        let side = |n: &str| c(&[n]).parse::<f64>().unwrap_or(0.0);
        x.products.push(Product {
            parcel: parcel(oz, [side("length"), side("width"), side("height")]),
            goods: [cut(&c(&["customsdescription"]), 100), country(&c(&["customscountry", "customscountrycode"])), c(&["customstariffno"]).chars().filter(char::is_ascii_digit).collect()],
            item: Item {
                name: [c(&["name", "productname"]), sku.clone()].into_iter().find(|n| !n.is_empty()).unwrap_or_default(),
                part_no: sku.clone(), place: c(&["warehouselocation"]), notes: c(&["internalnotes"]), upc: c(&["upc"]), alt: files::numbers(&c(&["skualias"])), price: files::money(&c(&["price"])), cost: files::money(&c(&["cost"])),
                weight: if oz > 0.0 { ((oz * 100.0).round() / 100.0).to_string() } else { String::new() }, sku, ..Default::default()
            },
        });
    }
}

fn file_line(t: &Sheet, r: &[String], n: usize) -> Option<Line> {
    let c = |n: &[&str]| t.cell(r, n);
    let (sku, name) = (c(&["itemsku", "sku"]), c(&["itemname", "description", "productname"]));
    if sku.is_empty() && name.is_empty() {
        return None;
    }
    Some(Line {
        ext: n.to_string(), name: if name.is_empty() { sku.clone() } else { name }, sku, options: c(&["itemoptions", "options"]), count: c(&["itemqty", "quantity", "qty", "itemquantity"]).parse::<f64>().map_or(1, |n| (n as i64).max(1)),
        price: cents(&Value::String(c(&["itemprice", "itemunitprice", "unitprice"]))).max(0), ..Default::default()
    })
}
fn file_shop(t: &Sheet, r: &[String]) -> (String, String) {
    let (market, store) = (t.cell(r, &["marketmarketplacename", "marketplace", "marketplacename"]), t.cell(r, &["marketstorename", "storename", "store"]));
    let id = [shop_of(&market), shop_of(&store)].into_iter().find(|s| !s.is_empty()).unwrap_or("");
    (id.into(), if store.is_empty() { market } else { store })
}

fn read_orders(t: &Sheet, x: &mut Found) {
    let ounces = |r: &[String]| t.cell(r, &["weighttotaloz"]).parse::<f64>().ok().or_else(|| files::ounces(&t.cell(r, &["weight"]))).unwrap_or(0.0);
    let colors: Vec<String> = x.tags.iter().map(|t| t.0.clone()).collect();
    let mut names = colors;
    let mut at: HashMap<String, usize> = x.waiting.iter().enumerate().map(|(n, w)| (w.order.no.clone(), n)).collect();
    for r in &t.rows {
        let c = |n: &[&str]| t.cell(r, n);
        let (no, status) = (c(NO), squash(&c(&["orderstatus", "status"])));
        // The file can hold everything that was ever sold. Only what still waits counts here.
        if no.is_empty() || ["shipped", "cancel", "payment", "reject", "fulfillment"].iter().any(|w| status.contains(w)) && !status.contains("awaitingshipment") {
            continue;
        }
        let n = *at.entry(no.clone()).or_insert_with(|| {
            x.waiting.push(Waiting { order: FromStore { ext: no.clone(), no: no.clone(), ..Default::default() }, ..Default::default() });
            x.waiting.len() - 1
        });
        let w = &mut x.waiting[n];
        let (shop, shop_name) = file_shop(t, r);
        for (is, new) in [(&mut w.shop, shop.clone()), (&mut w.shop_name, shop_name), (&mut w.note, cut(&c(&["notesinternal", "internalnotes"]), 2000)), (&mut w.whose, c(&["assignedto", "assignee"])), (&mut w.order.via, shop), (&mut w.order.mail, c(MAIL)), (&mut w.order.said, c(&["notesfrombuyer", "customernotes"])), (&mut w.order.gift, c(&["giftmessage"])), (&mut w.order.service, cut(&c(&["carrierservicerequested", "requestedservice"]), 80)), (&mut w.order.placed, utc(&c(&["dateorderdate", "orderdate"]))), (&mut w.order.due, utc(&c(&["dateshipbydate", "shipbydate"])))] {
            if is.is_empty() {
                *is = new;
            }
        }
        w.held |= status.contains("hold");
        w.until = w.until.or_else(|| day(&c(&["dateholduntil", "holduntil", "holduntildate"])));
        let side = |n: &[&str]| c(n).parse::<f64>().unwrap_or(0.0);
        w.parcel = w.parcel.take().or_else(|| parcel(ounces(r), [side(&["dimensionslength", "length"]), side(&["dimensionswidth", "width"]), side(&["dimensionsheight", "height"])]));
        if !w.order.to.whole() {
            w.order.to = file_address(t, r);
        }
        w.order.total = w.order.total.max(cents(&Value::String(c(&["amountordertotal", "ordertotal"]))));
        w.order.ship_paid = w.order.ship_paid.max(cents(&Value::String(c(&["amountordershipping"]))));
        for tag in c(&["tags"]).split([',', ';', '|']).map(|t| cut(t, 30)).filter(|t| !t.is_empty()) {
            if !w.tags.contains(&tag) {
                w.tags.push(tag.clone());
            }
            if !names.contains(&tag) {
                names.push(tag.clone());
                x.tags.push((tag, String::new()));
            }
        }
        if let Some(l) = file_line(t, r, w.order.lines.len()) {
            w.order.lines.push(l);
        }
    }
}

fn read_past(t: &Sheet, x: &mut Found) {
    let yes = |t: String| matches!(t.to_lowercase().as_str(), "true" | "yes" | "1" | "y");
    let id = |p: &Past| (p.no.clone(), p.tracking.clone());
    let mut at: HashMap<(String, String), usize> = x.past.iter().enumerate().map(|(n, p)| (id(p), n)).collect();
    // The file with a line for each part and the one with a line for each box go together, but the parts count once.
    let had: Vec<bool> = x.past.iter().map(|p| !p.lines.is_empty()).collect();
    let mut void: Vec<(String, String)> = vec![];
    for r in &t.rows {
        let c = |n: &[&str]| t.cell(r, n);
        let (no, tracking) = (c(NO), crate::carriers::tidy(&c(TRACK)));
        if no.is_empty() {
            continue;
        }
        if yes(c(&["shipmentvoidflag", "voided"])) || yes(c(&["returnreturnlabelflag", "isreturnlabel"])) {
            if !void.contains(&(no.clone(), tracking.clone())) {
                void.push((no, tracking));
            }
            continue;
        }
        let n = *at.entry((no.clone(), tracking.clone())).or_insert_with(|| {
            x.past.push(Past { ext: if tracking.is_empty() { format!("{no}|{}", c(&["dateshippeddate", "shipdate"])) } else { format!("{no}|{tracking}") }, no: no.clone(), tracking: tracking.clone(), ..Default::default() });
            x.past.len() - 1
        });
        let p = &mut x.past[n];
        let (by, service) = carrier(&c(&["shipmentcarrier", "carriername", "carrier", "providername"]), &c(&["carrierserviceselected", "shippingservicecode", "servicecode"]), &tracking);
        let when = |names: &[&str]| { let t = c(names); day(&t).map_or(String::new(), |d| d.to_string()) };
        for (is, new) in [(&mut p.shop, file_shop(t, r).0), (&mut p.mail, c(MAIL)), (&mut p.carrier, by), (&mut p.service, service), (&mut p.placed, utc(&when(&["dateorderdate", "orderdate"]))), (&mut p.shipped, shipped(&when(&["dateshippeddate", "shipdate"]), ""))] {
            if is.is_empty() {
                *is = new;
            }
        }
        if p.to.name.is_empty() {
            p.to = file_address(t, r);
        }
        let cash = |names: &[&str]| cents(&Value::String(c(names)));
        p.cost = p.cost.max(cash(&["amountshippingcost", "carrierfee"]));
        p.total = p.total.max(cash(&["amountordertotal", "ordertotal"]));
        p.ship_paid = p.ship_paid.max(cash(&["amountordershipping", "shippingpaid"]));
        if !had.get(n).copied().unwrap_or(false) {
            if let Some(l) = file_line(t, r, p.lines.len()) {
                p.lines.push(l);
            }
        }
    }
    x.void += void.len();
    x.past.retain(|p| !p.shipped.is_empty());
    for p in x.past.iter_mut().filter(|p| p.placed.is_empty()) {
        p.placed = format!("{}T12:00:00Z", &p.shipped[..10]);
    }
    x.past = in_order(std::mem::take(&mut x.past));
    let n = |m| x.past.iter().filter(|p| lately(&p.shipped, m)).count();
    x.past_count = [n(3), n(12), x.past.len()];
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use serde_json::json;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    pub fn quiet(_: &str, _: usize, _: usize) {}

    /// The past is always as old as it is in the test, whenever that runs.
    pub fn ago(days: i64) -> String {
        (Local::now().date_naive() - Days::days(days)).to_string()
    }

    /// A pretend ShipStation with three products on two pages. It keeps what it was asked, and it is busy once.
    pub fn pretend() -> (Api, Arc<Mutex<Vec<String>>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(vec![]));
        let seen = asked.clone();
        std::thread::spawn(move || {
            let mut busy = false;
            for c in l.incoming() {
                let mut c = c.unwrap();
                let mut r = BufReader::new(c.try_clone().unwrap());
                let (mut first, mut good) = (String::new(), false);
                r.read_line(&mut first).unwrap();
                loop {
                    let mut h = String::new();
                    if r.read_line(&mut h).unwrap_or(0) < 3 {
                        break;
                    }
                    good |= h.trim_end() == format!("authorization: {}", web::basic("key", "secret")) || h.trim_end() == format!("Authorization: {}", web::basic("key", "secret"));
                }
                let url = first.split(' ').nth(1).unwrap_or("").to_string();
                seen.lock().unwrap().push(first.trim_end().rsplit_once(' ').map_or("", |x| x.0).to_string());
                let (code, more, body) = if !good {
                    ("401 Unauthorized", "", json!({ "message": "Unauthorized" }))
                } else if url.starts_with("/products") && !busy {
                    busy = true;
                    ("429 Too Many Requests", "Retry-After: 1\r\n", json!({ "message": "Too Many Requests" }))
                } else {
                    ("200 OK", "X-Rate-Limit-Remaining: 30\r\n", answer(&url))
                };
                let body = body.to_string();
                let _ = write!(c, "HTTP/1.1 {code}\r\nContent-Type: application/json\r\n{more}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                let _ = c.flush();
                let _ = c.shutdown(std::net::Shutdown::Write);
                let _ = r.read(&mut [0; 8]);
            }
        });
        (Api::at(&base, "key", "secret"), asked)
    }

    fn answer(url: &str) -> Value {
        let to = |name: &str, zip: &str| json!({ "name": name, "company": null, "street1": "12 Example St", "street2": "", "street3": null, "city": "Boise", "state": "ID", "postalCode": zip, "country": "US", "phone": "555-0100" });
        let discount = json!({ "sku": "", "name": "Discount", "quantity": 1, "unitPrice": -2, "adjustment": true });
        let page = |k: &str, all: Vec<Value>| json!({ k: all, "total": all.len(), "page": 1, "pages": 1 });
        let item = |sku: &str, n: i64| json!({ "orderItemId": 1, "lineItemKey": null, "sku": sku, "name": format!("Part {sku}"), "quantity": n, "unitPrice": 10.5, "options": [{ "name": "Color", "value": "White" }], "imageUrl": "https://example.com/a.jpg" });
        if url.starts_with("/products") {
            let p = |sku: Value, name: &str, oz: f64| json!({ "sku": sku, "name": name, "price": 18.88, "defaultCost": 0, "length": 7, "width": 5, "height": 5, "weightOz": oz, "internalNotes": "Count twice", "warehouseLocation": "A-04", "upc": "012345678905", "customsDescription": "Rubber belt", "customsTariffNo": "4010.39", "customsCountryCode": "MX", "aliases": null });
            return if url.contains("page=2") { json!({ "products": [p(json!("P-3"), "Third", 0.0)], "total": 4, "page": 2, "pages": 2 }) } else { json!({ "products": [p(json!("P-1"), "First", 8.0), p(json!("P-2"), "Second", 20.0), p(json!(null), "Nameless", 3.0)], "total": 4, "page": 1, "pages": 2 }) };
        }
        if url.starts_with("/orders?orderStatus=awaiting_shipment") {
            return page("orders", vec![
                json!({ "orderId": 1, "orderNumber": "03-1", "orderKey": "k1", "orderStatus": "awaiting_shipment", "orderDate": "2026-12-20T08:46:27.0000000", "shipTo": to("Ann Doe", "83702"), "items": [item("P-1", 1)], "orderTotal": 15.5, "shippingAmount": 5, "internalNotes": "Call first", "tagIds": [8, 9], "userId": "U1", "weight": { "value": 1, "units": "pounds" }, "dimensions": { "units": "inches", "length": 9, "width": 6, "height": 4 }, "advancedOptions": { "storeId": 5 } }),
                json!({ "orderId": 2, "orderNumber": "M-7", "orderKey": "k2", "orderStatus": "awaiting_shipment", "orderDate": "2026-12-21T08:00:00.0000000", "shipTo": to("Bob Roe", "83703"), "items": [item("P-2", 2), discount], "orderTotal": 21, "shippingAmount": 0, "internalNotes": null, "tagIds": null, "userId": null, "weight": null, "dimensions": null, "advancedOptions": { "storeId": 6 } }),
            ]);
        }
        if url.starts_with("/orders?orderStatus=on_hold") {
            return page("orders", vec![json!({ "orderId": 3, "orderNumber": "#1003", "orderStatus": "on_hold", "holdUntilDate": ago(-9), "orderDate": "2026-12-22T08:00:00.0000000", "shipTo": to("Cy Poe", "83704"), "items": [item("P-1", 1)], "orderTotal": 10.5, "advancedOptions": { "storeId": 7 } })]);
        }
        if url.starts_with("/orders?orderStatus=shipped") {
            let o = |id: i64, no: &str, total: f64, store: i64| json!({ "orderId": id, "orderNumber": no, "orderDate": format!("{}T09:00:00.0000000", ago(12)), "orderTotal": total, "shippingAmount": 4, "customerEmail": "ann@example.com", "advancedOptions": { "storeId": store } });
            return page("orders", vec![o(11, "03-9", 30.0, 5), o(12, "2001", 40.0, 7)]);
        }
        if url.starts_with("/shipments") {
            let p = |id: i64, ord: i64, no: &str, days: i64, track: &str, sku: &str| json!({ "shipmentId": id, "orderId": ord, "orderNumber": no, "shipDate": ago(days), "createDate": format!("{}T10:00:00.0000000", ago(days)), "shipmentCost": 6.4, "insuranceCost": 0.6, "trackingNumber": track, "isReturnLabel": false, "carrierCode": "stamps_com", "serviceCode": "usps_ground_advantage", "voided": false, "shipTo": to("Ann Doe", "83702"), "dimensions": { "units": "inches", "length": 6, "width": 9, "height": 4 }, "shipmentItems": [item(sku, 1)] });
            let mut gone = p(24, 11, "03-9", 10, "9400100000000000000004", "P-1");
            gone["voided"] = json!(true);
            return page("shipments", vec![p(21, 11, "03-9", 10, "9400100000000000000001", "P-1"), p(22, 12, "2001", 11, "9400100000000000000002", "P-1"), p(23, 12, "2001", 11, "9400100000000000000003", "P-2"), gone]);
        }
        if url.starts_with("/customers") {
            return page("customers", vec![json!({ "name": "Ann Doe", "street1": "12 Example St", "city": "Boise", "state": "ID", "postalCode": "83702", "countryCode": "US", "email": "ann@example.com" })]);
        }
        match url.split('?').next().unwrap() {
            "/accounts/listtags" => json!([{ "tagId": 8, "name": "Fragile", "color": "#FF0000" }, { "tagId": 9, "name": "Ask first", "color": "#800080" }]),
            "/stores" => json!([{ "storeId": 5, "storeName": "Belts on eBay", "marketplaceName": "eBay" }, { "storeId": 6, "storeName": "Manual Orders", "marketplaceName": "ShipStation" }, { "storeId": 7, "storeName": "Own shop", "marketplaceName": "BigCommerce" }]),
            "/users" => json!([{ "userId": "U1", "userName": "kim1", "name": "Kim" }]),
            "/warehouses" => json!([{ "warehouseId": 1, "warehouseName": "Garage", "originAddress": to("Belts Inc", "83705"), "isDefault": false }, { "warehouseId": 2, "warehouseName": "Main", "originAddress": to("Belts Inc", "83702"), "isDefault": true }]),
            _ => json!({}),
        }
    }

    #[test]
    fn reads_page_by_page_and_only_reads() {
        let (api, asked) = pretend();
        let x = api.look(&quiet).unwrap();
        assert_eq!((x.products.len(), x.without_sku), (3, 1));
        let p = &x.products[0];
        assert_eq!((p.item.sku.as_str(), p.item.name.as_str(), p.item.place.as_str(), p.item.weight.as_str(), p.item.notes.as_str(), p.item.price.as_str(), p.item.cost.as_str()), ("P-1", "First", "A-04", "8", "Count twice", "18.88", ""));
        assert_eq!((p.parcel.clone().unwrap().long, p.goods.clone()), (7.0, ["Rubber belt".into(), "MX".into(), "401039".into()]));
        // Without a weight there is no box to remember.
        assert!(x.products[2].parcel.is_none());
        assert_eq!(x.tags, [("Fragile".to_string(), "#FF0000".to_string()), ("Ask first".into(), "#800080".into())]);
        let w = &x.waiting[0];
        assert_eq!((w.shop.as_str(), w.tags.join(","), w.note.as_str(), w.whose.as_str(), w.parcel.clone().unwrap().ounces, w.order.placed.as_str()), ("ebay", "Fragile,Ask first".to_string(), "Call first", "Kim", 16.0, "2026-12-20T16:46:27Z"));
        assert_eq!((x.waiting[1].shop.as_str(), x.waiting[1].order.lines.len(), x.waiting[2].held, x.waiting[2].until.is_some()), ("", 1, true, true));
        assert_eq!(x.sizes, [([9.0, 6.0, 4.0], 3)]);
        assert_eq!((x.past_count, x.buyers_all, x.places.len()), ([4, 4, 4], 1, 2));
        let mut x = x;
        let past = api.past(3, &mut x, &quiet).unwrap();
        assert_eq!((past.len(), x.void), (3, 1));
        let p = past.iter().find(|p| p.no == "03-9").unwrap();
        assert_eq!((p.shop.as_str(), p.carrier.as_str(), p.service.as_str(), p.cost, p.total, p.ship_paid, p.mail.as_str(), p.whole), ("ebay", "USPS", "USPS Ground Advantage", 700, 3000, 400, "ann@example.com", true));
        let asked = asked.lock().unwrap();
        assert!(asked.iter().all(|a| a.starts_with("GET /")), "{asked:?}");
        // The one that was told to wait came again.
        assert_eq!(asked.iter().filter(|a| a.contains("/products?page=1&")).count(), 2);
        assert_eq!(asked.iter().filter(|a| a.contains("/products?page=2&")).count(), 1);
    }

    #[test]
    fn a_wrong_key_says_so() {
        let (api, _) = pretend();
        let e = Api::at(&api.base, "key", "hunter2").look(&quiet).unwrap_err().to_string();
        assert!(e.contains("doesn’t take that key") && e.contains("Standard") && !e.contains("hunter2"), "{e}");
        assert!(Api::at("http://127.0.0.1:9", "a", "b").look(&quiet).unwrap_err().to_string().contains("Couldn't reach ShipStation"));
    }

    #[test]
    fn knows_the_clock_on_the_west_coast() {
        for (t, want) in [("2026-01-05T10:00:00", "2026-01-05T18:00:00Z"), ("2026-07-05T10:00:00.1230000", "2026-07-05T17:00:00Z"), ("2026-03-08T01:59:00", "2026-03-08T09:59:00Z"), ("2026-03-08T03:00:00", "2026-03-08T10:00:00Z"), ("2026-11-01 02:00:00", "2026-11-01T10:00:00Z"), ("2026-12-01", "2026-12-01T20:00:00Z"), ("", ""), ("soon", "")] {
            assert_eq!(utc(t), want, "{t}");
        }
        assert_eq!(shipped("2026-12-03", "2026-12-01T10:00:00"), "2026-12-03 12:00:00");
        for (t, d) in [("12/31/2026 5:00:00 PM", Some("2026-12-31")), ("2026-12-31T00:00:00", Some("2026-12-31")), ("1/2/26", Some("2026-01-02")), ("", None), ("later", None)] {
            assert_eq!(day(t).map(|d| d.to_string()).as_deref(), d, "{t}");
        }
        for (m, id) in [("eBay", "ebay"), ("Amazon US", "amazon"), ("BigCommerce", "bigcommerce"), ("ShipStation", ""), ("WooCommerce", "woo")] {
            assert_eq!(shop_of(m), id);
        }
        assert_eq!(carrier("ups_walleted", "ups_2nd_day_air", ""), ("UPS".into(), "UPS 2nd Day Air".into()));
        assert_eq!(carrier("", "USPS Priority Mail", "9400100000000000000001"), ("USPS".into(), "USPS Priority Mail".into()));
        assert_eq!(carrier("globegistics", "", ""), ("Globegistics".into(), String::new()));
    }

    pub fn write(dir: &Path, name: &str, text: &str) -> std::path::PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, text).unwrap();
        p
    }

    #[test]
    fn knows_each_file_by_its_headings() {
        let t = tempfile::tempdir().unwrap();
        let mut x = Found::default();
        let mut take = |name: &str, text: String| file(&write(t.path(), name, &text), &mut x).map_err(|e| e.to_string());
        assert_eq!(take("products.csv", "SKU,Name,WarehouseLocation,WeightOz,Weight,Category,Tag1,CustomsDescription,CustomsValue,CustomsTariffNo,CustomsCountry,ThumbnailUrl,UPC,FillSKU,Length,Width,Height,UseProductName,Active,ParentSKU,SKUAlias\nP-1,First,A-04,8,8 oz,Belts,,Rubber belt,5,4010.39,MX,,012345678905,,7,5,5,FALSE,TRUE,,P1-OLD\n,Nameless,,,,,,,,,,,,,,,,,,,\n".into()), Ok("products"));
        assert_eq!(take("orders.csv", "Order - Number,Order - Status,Tags,Notes - Internal,Date - Hold Until,Market - Store Name,Market - Marketplace Name,Dimensions - Length,Dimensions - Width,Dimensions - Height,Weight - TotalOz,Ship To - Name,Amount - Order Total\n03-1,Awaiting Shipment,\"Fragile, Ask first\",Call first,,Belts,eBay,9,6,4,16,Ann Doe,$15.50\n1003,On Hold,,,12/31/2026,Own shop,BigCommerce,,,,,Cy Poe,10.50\n9,Shipped,,,,Belts,eBay,,,,,Old One,1\n".into()), Ok("orders"));
        assert_eq!(take("lines.csv", "Order - Number,Item - SKU,Item - Name,Item - Qty,Item - Options,Ship To - Address 1,Ship To - City,Ship To - State,Ship To - Postal Code,Ship To - Country\n03-1,P-1,First,1,,12 Example St,Boise,Idaho,83702,US\n03-1,P-2,Second,2,,12 Example St,Boise,Idaho,83702,US\n".into()), Ok("orders"));
        let gone = ago(20);
        assert_eq!(take("shipments.csv", format!("Order - Number,Shipment - Tracking Number,Shipment - Carrier,Carrier - Service Selected,Date - Shipped Date,Date - Order Date,Amount - Shipping Cost,Amount - Order Total,Market - Marketplace Name,Ship To - Name,Ship To - City,Ship To - State,Shipment - Void Flag\n03-9,9400100000000000000001,USPS,USPS Ground Advantage,{gone},{gone},$7.00,$30.00,eBay,Ann Doe,Boise,ID,false\n03-8,9400100000000000000009,USPS,,{gone},{gone},7,30,eBay,Ann Doe,Boise,ID,true\n")), Ok("past"));
        assert_eq!(take("shipment lines.csv", format!("OrderNumber,TrackingNumber,SKU,Description,Quantity,UnitPrice,ShipDate\n03-9,9400100000000000000001,P-1,First,2,15,{gone}\n")), Ok("past"));
        assert_eq!(take("customers.csv", "Name,Company,Address1,City,State,PostalCode,Country,Email\nAnn Doe,,12 Example St,Boise,ID,83702,US,ann@example.com\n".into()), Ok("buyers"));
        assert!(take("else.csv", "a,b\n1,2\n".into()).unwrap_err().contains("else.csv"));
        // The same file once more changes nothing.
        assert_eq!(take("products.csv", std::fs::read_to_string(t.path().join("products.csv")).unwrap()), Ok("products"));
        assert_eq!((x.products.len(), x.without_sku, x.waiting.len(), x.past.len(), x.void, x.buyers.len(), x.files.len()), (1, 1, 2, 1, 1, 1, 6));
        assert_eq!((x.products[0].item.alt.as_str(), x.products[0].goods[1].as_str(), x.products[0].parcel.is_some()), ("P1-OLD", "MX", true));
        let w = &x.waiting[0];
        assert_eq!((w.shop.as_str(), w.tags.len(), w.order.lines.len(), w.order.lines[1].count, w.order.to.state.as_str(), w.order.total, w.parcel.is_some()), ("ebay", 2, 2, 2, "ID", 1550, true));
        assert!(x.waiting[1].held && x.waiting[1].until.is_some());
        let p = &x.past[0];
        assert_eq!((p.tracking.as_str(), p.cost, p.total, p.lines.len(), p.lines[0].count, p.shop.as_str(), x.past_count), ("9400100000000000000001", 700, 3000, 1, 2, "ebay", [1, 1, 1]));
    }
}
