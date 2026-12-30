//! Two more kinds of websites that are stores of their own: BigCommerce, and Magento, which Adobe Commerce is as well.
//! sites.rs hands over to these.

use crate::files::state;
use crate::orders::{Address, FromStore, Is, Line, Order};
use crate::sites::{address, part, says, time, titled};
use crate::stock::Listing;
use crate::stores::{asked_for, list, page, s, wrote, MANY};
use crate::web::{ask, cents, encode, host, Answer, Body};
use anyhow::{bail, ensure, Result};
use serde_json::{json, Value};
use std::collections::HashMap;

fn number(v: &Value) -> i64 {
    v.as_f64().or_else(|| v.as_str().and_then(|x| x.parse().ok())).unwrap_or(0.0).round() as i64
}
fn first(all: &[&Value]) -> String {
    all.iter().map(|v| s(v)).find(|x| !x.is_empty()).unwrap_or_default()
}

// BigCommerce

/// The code of the store stands in the API path that comes with a token, in the address of the store's own pages, and in
/// that of its dashboard, so any of them will do.
pub fn big_code(typed: &str) -> String {
    let t = typed.trim();
    let after = |m: &str| t.split_once(m).map(|x| x.1);
    let t = after("/stores/").or_else(|| after("store-")).unwrap_or(t);
    t.split(['/', '.', '?', '#', '-']).next().unwrap_or("").to_lowercase()
}

fn big(k: &Value, how: &str, path: &str, body: Option<Value>) -> Result<Answer> {
    let a = ask("BigCommerce", how, &format!("{}/stores/{}/{path}", host("bigcommerce", "https://api.bigcommerce.com"), encode(&s(&k["site"]))), &[("X-Auth-Token", &s(&k["key"]))], body.map(Body::Json).as_ref())?;
    match a.status {
        401 | 403 => bail!("BigCommerce didn't let the app in. The token needs Orders and Products, both set to modify."),
        404 if path.starts_with("v2/orders?") => bail!("BigCommerce doesn't know this store. Copy the whole API path that came with the token."),
        429 => bail!("BigCommerce wants a moment. It will be tried again."),
        _ => Ok(a),
    }
}

pub fn big_orders(k: &Value, since: &str, one: bool) -> Result<Vec<FromStore>> {
    let mut out = vec![];
    for n in 1..=200 {
        // An empty page comes with no text at all.
        let a = big(k, "GET", &format!("v2/orders?min_date_modified={}&sort=id:asc&limit={}&page={n}", encode(since), if one { 1 } else { 100 }), None)?;
        ensure!(a.ok(), "BigCommerce didn't list your orders. {}", says(&a.json()));
        let v = a.json();
        let all: Vec<&Value> = list(&v).collect();
        for o in &all {
            // What is in an order and where it goes are asked for one by one, so only for those that still go out.
            let more = |what: &str| -> Result<Value> { Ok(big(k, "GET", &format!("v2/orders/{}/{what}?limit=250", o["id"]), None)?.json()) };
            let (lines, to) = if one || matches!(number(&o["status_id"]), 0) { (Value::Null, Value::Null) } else { (more("products")?, more("shipping_addresses")?) };
            out.extend(from_big(o, &lines, &to));
        }
        if one || all.len() < 100 {
            break;
        }
    }
    Ok(out)
}

fn from_big(o: &Value, lines: &Value, to: &Value) -> Option<FromStore> {
    let is = match number(&o["status_id"]) {
        // Never finished at the checkout.
        0 => return None,
        2 | 10 => Is::Shipped,
        4 => Is::Refunded,
        5 | 6 => Is::Cancelled,
        // Not paid, picked up by the buyer, or somebody has to look at it first.
        1 | 7 | 8 | 12 | 13 => Is::Unpaid,
        _ => Is::Ready,
    };
    let lines: Vec<Line> = list(lines)
        .filter(|l| l["type"] != "digital" && l["type"] != "giftcertificate")
        .map(|l| {
            // What the buyer typed in, and not what was picked from a list.
            let typed = |x: &&Value| matches!(x["type"].as_str(), Some("Text field" | "Multi-line text field"));
            let options = list(&l["product_options"]).filter(|x| !typed(x)).map(|x| s(&x["display_value"])).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ");
            // What went out before from the store itself doesn't go out again.
            let gone = number(&l["quantity_refunded"]) + if is == Is::Ready { number(&l["quantity_shipped"]) } else { 0 };
            Line { ext: l["id"].to_string(), sku: s(&l["sku"]), name: s(&l["name"]), options, count: number(&l["quantity"]) - gone, price: cents(&l["price_inc_tax"]), said: asked_for(list(&l["product_options"]).filter(typed).map(|x| (s(&x["display_name"]), s(&x["display_value"])))), ..Default::default() }
        })
        .filter(|l| l.count > 0)
        .collect();
    if lines.is_empty() && is == Is::Ready {
        return None;
    }
    let (b, a) = (&o["billing_address"], if to[0].is_object() { &to[0] } else { &o["billing_address"] });
    Some(FromStore {
        ext: o["id"].to_string(),
        no: format!("#{}", o["id"]),
        mail: first(&[&b["email"], &a["email"]]),
        to: Address { name: format!("{} {}", s(&a["first_name"]), s(&a["last_name"])).trim().into(), company: s(&a["company"]), street1: s(&a["street_1"]), street2: s(&a["street_2"]), city: s(&a["city"]), state: state(s(&a["state"])), zip: s(&a["zip"]), country: s(&a["country_iso2"]), phone: first(&[&a["phone"], &b["phone"]]) },
        total: cents(&o["total_inc_tax"]) - cents(&o["refunded_amount"]),
        ship_paid: cents(&o["shipping_cost_inc_tax"]),
        placed: time(&[&o["date_created"]]),
        service: s(&a["shipping_method"]),
        said: wrote([&o["customer_message"]]),
        is,
        lines,
        ..Default::default()
    })
}

pub fn big_tell(k: &Value, o: &Order) -> Result<()> {
    let (l, at) = (&o.label, format!("v2/orders/{}", encode(&o.ext)));
    if big(k, "GET", &format!("{at}/shipments?limit=250"), None)?.text.contains(&l.tracking) {
        return Ok(());
    }
    // An order can go to several addresses. Each parcel belongs to one of them.
    let all = big(k, "GET", &format!("{at}/products?limit=250"), None)?.json();
    let place: HashMap<String, i64> = list(&all).map(|p| (p["id"].to_string(), number(&p["order_address_id"]))).collect();
    let mut each: Vec<(i64, Vec<Value>)> = vec![];
    for x in &o.lines {
        let Some(to) = place.get(&x.ext) else { continue };
        let item = json!({ "order_product_id": x.ext.parse::<i64>()?, "quantity": x.count });
        match each.iter_mut().find(|e| e.0 == *to) {
            Some(e) => e.1.push(item),
            None => each.push((*to, vec![item])),
        }
    }
    ensure!(!each.is_empty(), "BigCommerce doesn't have what is in this order any more.");
    let who = match l.carrier.as_str() { "USPS" => "usps", "UPS" => "ups", "FedEx" => "fedex", _ => "" };
    for (to, items) in each {
        let mut b = json!({ "order_address_id": to, "tracking_number": l.tracking, "shipping_provider": who, "items": items });
        if who.is_empty() && !page(l).is_empty() {
            b["tracking_link"] = page(l).into();
        }
        let a = big(k, "POST", &format!("{at}/shipments"), Some(b))?;
        ensure!(a.ok(), "BigCommerce didn't take the tracking number. {}", big_says(&a.json()));
    }
    Ok(())
}

/// Its older pages answer with a list of what went wrong.
fn big_says(v: &Value) -> String {
    [says(v), says(&v[0]), s(&v["title"])].into_iter().find(|x| !x.is_empty()).unwrap_or_default()
}

pub fn big_listings(k: &Value) -> Result<Vec<Listing>> {
    // With several places to keep things, one number isn't enough. A token that may not see them says nothing about it.
    let places = big(k, "GET", "v3/inventory/locations", None).map(|a| list(&a.json()["data"]).filter(|p| p["enabled"] == true).count()).unwrap_or(1);
    let more = if places > 1 { MANY } else { "" };
    let mut out = vec![];
    for n in 1..=400 {
        let a = big(k, "GET", &format!("v3/catalog/products?include=variants&include_fields=name,sku,inventory_tracking,inventory_level&limit=250&page={n}"), None)?;
        ensure!(a.ok(), "BigCommerce didn't list your products. {}", big_says(&a.json()));
        let v = a.json();
        let all: Vec<&Value> = list(&v["data"]).collect();
        for p in &all {
            let (name, how) = (s(&p["name"]), s(&p["inventory_tracking"]));
            let kinds: Vec<&Value> = list(&p["variants"]).filter(|x| list(&x["option_values"]).next().is_some()).collect();
            if how == "variant" || how == "none" && !kinds.is_empty() {
                out.extend(kinds.iter().map(|x| {
                    let kind = list(&x["option_values"]).map(|o| s(&o["label"])).collect::<Vec<_>>().join(", ");
                    Listing { ext: format!("{}/{}", p["id"], x["id"]), sku: s(&x["sku"]), title: titled(&name, &kind), there: (how == "variant").then(|| number(&x["inventory_level"])), more: more.into(), ..Default::default() }
                }));
            } else {
                let sku = first(&[&p["sku"], &p["variants"][0]["sku"]]);
                out.push(Listing { ext: p["id"].to_string(), sku, title: name, there: (how == "product").then(|| number(&p["inventory_level"])), more: more.into(), ..Default::default() });
            }
        }
        if number(&v["meta"]["pagination"]["total_pages"]) <= n {
            break;
        }
    }
    Ok(out)
}

pub fn big_put(k: &Value, l: &Listing) -> Result<()> {
    let path = l.ext.split_once('/').map_or_else(|| format!("v3/catalog/products/{}", l.ext), |(p, x)| format!("v3/catalog/products/{p}/variants/{x}"));
    let a = big(k, "PUT", &path, Some(json!({ "inventory_level": l.want })))?;
    ensure!(a.ok(), "BigCommerce didn't take the count. {}", big_says(&a.json()));
    Ok(())
}

// Magento

fn mage(k: &Value, how: &str, path: &str, body: Option<Value>) -> Result<Answer> {
    ask("your website", how, &format!("{}/rest/V1/{path}", host("magento", &s(&k["url"]))), &[("Authorization", &format!("Bearer {}", s(&k["key"])))], body.map(Body::Json).as_ref())
}

/// Its answers name what is wrong apart from the sentence: "No %1", with the words for it beside.
fn mage_says(v: &Value) -> String {
    let mut m = says(v);
    if let Value::Array(all) = &v["parameters"] {
        for (n, x) in all.iter().enumerate() {
            m = m.replace(&format!("%{}", n + 1), &s(x));
        }
    } else if let Value::Object(all) = &v["parameters"] {
        for (n, x) in all {
            m = m.replace(&format!("%{n}"), &s(x));
        }
    }
    m
}
fn mage_ok(a: &Answer, what: &str) -> Result<()> {
    ensure!(!matches!(a.status, 401 | 403), "Your website didn't let the app {what}. The integration needs Sales, Catalog and Stores, Inventory. Since Magento 2.4.4, access tokens also have to be allowed on their own, under Stores, Configuration, Services, OAuth.");
    ensure!(a.ok(), "Your website didn't let the app {what}. {}", mage_says(&a.json()));
    Ok(())
}

/// What to look for. Each part is a field, how it compares, and with what.
fn mage_find(all: &[(&str, &str, &str)], by: &str, size: usize, n: usize) -> String {
    let mut q: Vec<String> = all.iter().enumerate().flat_map(|(g, (f, how, v))| {
        let at = format!("searchCriteria[filter_groups][{g}][filters][0]");
        [("field", *f), ("condition_type", *how), ("value", *v)].map(|(a, b)| format!("{}={}", encode(&format!("{at}[{a}]")), encode(b)))
    }).collect();
    q.extend([("sortOrders][0][field", by), ("sortOrders][0][direction", "ASC"), ("pageSize", &size.to_string()), ("currentPage", &n.to_string())].map(|(a, b)| format!("{}={}", encode(&format!("searchCriteria[{a}]")), encode(b))));
    q.join("&")
}

/// All pages of something. Past the last one, Magento sends the last one again, so the count is what ends it.
fn mage_all(k: &Value, what: &str, path: &str, find: &[(&str, &str, &str)], by: &str, fields: &str) -> Result<Vec<Value>> {
    const SIZE: usize = 100;
    let mut out: Vec<Value> = vec![];
    for n in 1..=2000 {
        let a = mage(k, "GET", &format!("{path}?{}{}", mage_find(find, by, SIZE, n), if fields.is_empty() { String::new() } else { format!("&fields={}", encode(&format!("total_count,items[{fields}]"))) }), None)?;
        mage_ok(&a, what)?;
        let mut v = a.json();
        let Value::Array(some) = v["items"].take() else { break };
        out.extend(some);
        if n * SIZE >= number(&v["total_count"]) as usize {
            break;
        }
    }
    Ok(out)
}

/// With or without www, whichever answers.
pub fn mage_link(k: Value) -> Result<Value> {
    let typed = address(s(&k["url"]).split("/rest").next().unwrap_or("").split("/admin").next().unwrap_or(""))?;
    let rest = typed.trim_start_matches("https://");
    let other = rest.strip_prefix("www.").map_or_else(|| format!("https://www.{rest}"), |r| format!("https://{r}"));
    let mut wrong = None;
    for url in [typed.clone(), other] {
        let mut k = k.clone();
        k["url"] = url.into();
        match mage(&k, "GET", &format!("orders?{}", mage_find(&[], "entity_id", 1, 1)), None) {
            Ok(a) if a.ok() && a.json()["total_count"].is_number() => return Ok(k),
            Ok(a) if matches!(a.status, 401 | 403) => { mage_ok(&a, "see the orders")?; }
            Ok(_) => {}
            Err(e) => wrong = Some(e),
        }
    }
    Err(wrong.unwrap_or_else(|| anyhow::anyhow!("That website didn't answer like a Magento store. Check the address.")))
}

pub fn mage_orders(k: &Value, since: &str) -> Result<Vec<FromStore>> {
    // Its times have a space in the middle, and are in UTC.
    let at = since.get(..19).unwrap_or(since).replace('T', " ");
    Ok(mage_all(k, "see the orders", "orders", &[("updated_at", "gteq", &at)], "entity_id", "")?.iter().filter_map(from_mage).collect())
}

fn from_mage(o: &Value) -> Option<FromStore> {
    let is = match s(&o["state"]).as_str() {
        "processing" => Is::Ready,
        "complete" => Is::Shipped,
        "closed" => Is::Refunded,
        "canceled" => Is::Cancelled,
        // New, waiting for the money, under review, or on hold there.
        _ => Is::Unpaid,
    };
    // One kind of something comes as two lines: what was picked, and under it the thing itself.
    let lines: Vec<Line> = list(&o["items"])
        .filter(|l| l["parent_item_id"].is_null() && number(&l["is_virtual"]) == 0)
        .map(|l| {
            let count = number(&l["qty_ordered"]) - number(&l["qty_canceled"]) - number(&l["qty_refunded"]) - if is == Is::Ready { number(&l["qty_shipped"]) } else { 0 };
            let options = list(&l["product_option"]["extension_attributes"]["custom_options"]).map(|x| s(&x["option_value"])).filter(|x| !x.is_empty() && x.parse::<i64>().is_err()).collect::<Vec<_>>().join(", ");
            Line { ext: l["item_id"].to_string(), sku: s(&l["sku"]), name: s(&l["name"]), options, count, price: cents(&l["price"]), ..Default::default() }
        })
        .filter(|l| l.count > 0)
        .collect();
    let ship = &o["extension_attributes"]["shipping_assignments"][0]["shipping"];
    if is == Is::Ready && (lines.is_empty() || s(&ship["method"]).contains("pickup")) {
        return None;
    }
    let (b, a) = (&o["billing_address"], if ship["address"].is_object() { &ship["address"] } else { &o["billing_address"] });
    let mut street = list(&a["street"]).map(s);
    let street1 = street.next().unwrap_or_default();
    Some(FromStore {
        ext: o["entity_id"].to_string(),
        no: format!("#{}", s(&o["increment_id"])),
        mail: first(&[&o["customer_email"], &b["email"]]),
        to: Address { name: format!("{} {}", s(&a["firstname"]), s(&a["lastname"])).trim().into(), company: s(&a["company"]), street1, street2: street.filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", "), city: s(&a["city"]), state: { let r = s(&a["region_code"]); if r.is_empty() { state(s(&a["region"])) } else { r } }, zip: s(&a["postcode"]), country: s(&a["country_id"]), phone: first(&[&a["telephone"], &b["telephone"]]) },
        total: cents(&o["grand_total"]) - cents(&o["total_refunded"]),
        ship_paid: cents(&o["shipping_amount"]) - cents(&o["shipping_discount_amount"]).abs(),
        placed: time(&[&s(&o["created_at"]).replace(' ', "T").into()]),
        service: s(&o["shipping_description"]),
        said: wrote([&o["customer_note"]]),
        gift: wrote([&o["extension_attributes"]["gift_message"]["message"]]),
        is,
        lines,
        ..Default::default()
    })
}

pub fn mage_tell(k: &Value, o: &Order, quiet: bool) -> Result<()> {
    let l = &o.label;
    let was = mage(k, "GET", &format!("shipments?{}", mage_find(&[("order_id", "eq", &o.ext)], "entity_id", 100, 1)), None)?;
    mage_ok(&was, "see what was shipped")?;
    if was.text.contains(&l.tracking) {
        return Ok(());
    }
    let way = match l.carrier.as_str() { "USPS" => "usps", "UPS" => "ups", "FedEx" => "fedex", c if c.starts_with("DHL") => "dhl", _ => "custom" };
    let mut b = json!({ "notify": !quiet, "tracks": [{ "track_number": l.tracking, "title": if l.carrier.is_empty() { "Carrier" } else { &l.carrier }, "carrier_code": way }] });
    // Without a list, it takes everything that is left.
    if part(o) {
        b["items"] = o.lines.iter().filter_map(|x| Some(json!({ "order_item_id": x.ext.parse::<i64>().ok()?, "qty": x.count }))).collect::<Vec<_>>().into();
    }
    mage_ok(&mage(k, "POST", &format!("order/{}/ship", encode(&o.ext)), Some(b))?, "add the tracking number")
}

pub fn mage_listings(k: &Value) -> Result<Vec<Listing>> {
    let all = mage_all(k, "see the products", "products", &[("status", "eq", "1"), ("type_id", "eq", "simple")], "entity_id", "sku,name")?;
    // Since 2.3 the counts are kept for each place that something is at. A shop without that part has one count each.
    let at = mage(k, "GET", &format!("inventory/source-items?{}", mage_find(&[], "source_item_id", 1, 1)), None)?;
    if at.status != 404 {
        let mut there: HashMap<String, Vec<(String, i64)>> = HashMap::new();
        for i in mage_all(k, "see the counts", "inventory/source-items", &[], "source_item_id", "sku,source_code,quantity")? {
            there.entry(s(&i["sku"])).or_default().push((s(&i["source_code"]), number(&i["quantity"])));
        }
        return Ok(all.iter().map(|p| {
            let sku = s(&p["sku"]);
            let own = there.get(&sku).map(Vec::as_slice).unwrap_or(&[]);
            Listing { ext: sku.clone(), title: s(&p["name"]), there: (!own.is_empty()).then(|| own.iter().map(|x| x.1).sum()), more: match own { [] => String::new(), [one] => format!("at {}", one.0), _ => MANY.into() }, sku, ..Default::default() }
        }).collect());
    }
    all.iter().map(|p| {
        let sku = s(&p["sku"]);
        let a = mage(k, "GET", &format!("stockItems/{}", encode(&sku)), None)?;
        mage_ok(&a, "see the counts")?;
        let v = a.json();
        Ok(Listing { ext: sku.clone(), sku, title: s(&p["name"]), there: (v["manage_stock"] == true).then(|| number(&v["qty"])), more: format!("item {}", v["item_id"]), ..Default::default() })
    }).collect()
}

pub fn mage_put(k: &Value, l: &Listing) -> Result<()> {
    let a = match l.more.split_once(' ') {
        Some(("at", place)) => mage(k, "POST", "inventory/source-items", Some(json!({ "sourceItems": [{ "sku": l.ext, "source_code": place, "quantity": l.want, "status": i64::from(l.want > 0) }] })))?,
        Some(("item", id)) => mage(k, "PUT", &format!("products/{}/stockItems/{}", encode(&l.ext), encode(id)), Some(json!({ "stockItem": { "qty": l.want, "is_in_stock": l.want > 0 } })))?,
        _ => bail!("Look at the store again first."),
    };
    mage_ok(&a, "change the count")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_code_of_a_store_is_found_in_any_address() {
        for t in ["https://api.bigcommerce.com/stores/AB12cd/v3/", "https://store-ab12cd.mybigcommerce.com/manage/orders", "store-ab12cd-1.mybigcommerce.com", " ab12cd "] {
            assert_eq!(big_code(t), "ab12cd", "{t}");
        }
    }

    #[test]
    fn orders_are_read() {
        let o = json!({ "id": 118, "status_id": 11, "date_created": "Wed, 30 Dec 2026 10:15:00 +0000", "total_inc_tax": "49.9000", "shipping_cost_inc_tax": "7.2500", "refunded_amount": "10.0000", "billing_address": { "email": "bea@example.com" } });
        let to = json!([{ "first_name": "Bea", "last_name": "Commerce", "street_1": "5 Cart Way", "street_2": "", "city": "Boise", "state": "Idaho", "zip": "83702", "country_iso2": "US", "shipping_method": "Ground" }]);
        let lines = json!([{ "id": 9, "sku": "WP1", "name": "Pump", "quantity": 3, "quantity_shipped": 1, "quantity_refunded": 0, "price_inc_tax": "24.9500", "type": "physical", "product_options": [{ "display_value": "White", "type": "Multiple choice" }, { "display_name": "Name on it", "display_value": "Kim", "type": "Text field" }] }, { "id": 10, "name": "Manual", "quantity": 1, "type": "digital" }]);
        let f = from_big(&o, &lines, &to).unwrap();
        assert_eq!((f.ship_paid, f.lines[0].said.as_str()), (725, "Name on it: Kim"));
        assert_eq!((f.no.as_str(), f.total, f.placed.as_str(), f.to.state.as_str(), f.lines.len(), f.lines[0].count, f.lines[0].options.as_str()), ("#118", 3990, "2026-12-30T10:15:00Z", "ID", 1, 2, "White"));
        assert!(from_big(&json!({ "id": 1, "status_id": 0 }), &Value::Null, &Value::Null).is_none());
        let m = json!({ "entity_id": 7, "increment_id": "000000007", "state": "processing", "created_at": "2026-12-30 09:00:00", "grand_total": 30.5, "shipping_amount": 6, "shipping_discount_amount": 1.5, "customer_email": "mag@example.com", "shipping_description": "Flat Rate", "items": [
            { "item_id": 1, "sku": "WP2-L", "name": "Hose", "qty_ordered": 2, "qty_refunded": 1, "price": 12.25, "is_virtual": 0 }, { "item_id": 2, "parent_item_id": 1, "sku": "WP2-L", "name": "Hose L", "qty_ordered": 2, "is_virtual": 0 }],
            "extension_attributes": { "shipping_assignments": [{ "shipping": { "method": "flatrate_flatrate", "address": { "firstname": "Mag", "lastname": "Ento", "street": ["6 Store St", "Apt 3"], "city": "Reno", "region_code": "NV", "postcode": "89501", "country_id": "US", "telephone": "5550106" } } }] } });
        let f = from_mage(&m).unwrap();
        assert_eq!(f.ship_paid, 450);
        assert_eq!((f.no.as_str(), f.total, f.to.street2.as_str(), f.to.state.as_str(), f.lines.len(), f.lines[0].count, f.placed.as_str()), ("#000000007", 3050, "Apt 3", "NV", 1, 1, "2026-12-30T09:00:00Z"));
        assert_eq!(mage_says(&json!({ "message": "No %1 with %fieldName", "parameters": { "1": "order", "fieldName": "id" } })), "No order with id");
        assert!(mage_find(&[("a", "eq", "b")], "x", 5, 2).starts_with("searchCriteria%5Bfilter_groups%5D%5B0%5D%5Bfilters%5D%5B0%5D%5Bfield%5D=a&"));
    }
}
