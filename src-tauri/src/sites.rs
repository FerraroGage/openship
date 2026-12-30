//! A company's own website as a store: Wix, GoDaddy, WordPress with WooCommerce, Squarespace, and any other one that can
//! talk to ShipStation. Many carts have a plugin for that, and it only takes an address, a name and a password.
//!
//! Each kind of site is a store like the others: orders come in, tracking numbers go back, and where the site lets an app
//! do it, the counts are kept the same.

use crate::carts;
use crate::orders::{Address, FromStore, Is, Line, Order};
use crate::stock::Listing;
use crate::stores::{asked_for, list, now_utc, once, page, s, wrote, MANY};
use crate::web::{ask, basic, cents, cut, encode, fetch, host, https, Answer, Body};
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::collections::HashMap;

pub const ALL: [(&str, &str); 7] = [("wix", "Wix"), ("godaddy", "GoDaddy"), ("woo", "WooCommerce"), ("squarespace", "Squarespace"), ("bigcommerce", "BigCommerce"), ("magento", "Magento"), ("site", "Your website")];

pub fn is(store: &str) -> bool {
    ALL.iter().any(|x| x.0 == store)
}

/// Whether the site lets an app see and change how many are left.
pub fn counts(store: &str) -> bool {
    !matches!(store, "godaddy" | "site")
}

fn name(store: &str) -> &'static str {
    ALL.iter().find(|x| x.0 == store).map_or("The site", |x| x.1)
}

/// Tries what was typed, and gives back what has to be kept.
pub fn link(store: &str, typed: &HashMap<String, String>) -> Result<Value> {
    let get = |k: &str| typed.get(k).map(|v| v.trim().to_string()).unwrap_or_default();
    let full = |k: Value| -> Result<Value> {
        ensure!(!k.as_object().unwrap().values().any(|v| v == ""), "Fill in every box.");
        Ok(k)
    };
    let k = match store {
        "wix" => full(json!({ "key": get("key"), "site": wix_site(&get("site")) }))?,
        "godaddy" => full(json!({ "key": get("key"), "site": get("site") }))?,
        "squarespace" => full(json!({ "key": get("key") }))?,
        "woo" => return woo_link(full(json!({ "url": get("url"), "id": get("id"), "secret": get("secret") }))?),
        "bigcommerce" => full(json!({ "key": get("key"), "site": carts::big_code(&get("site")) }))?,
        "magento" => return carts::mage_link(full(json!({ "url": get("url"), "key": get("key") }))?),
        "site" => {
            let mut k = full(json!({ "url": get("url"), "id": get("id"), "secret": get("secret") }))?;
            k["url"] = address(&s(&k["url"]))?.into();
            k
        }
        _ => bail!("No such store."),
    };
    orders(store, &k, &crate::stores::ago(1), true)?;
    Ok(k)
}

pub fn orders(store: &str, k: &Value, since: &str, one: bool) -> Result<Vec<FromStore>> {
    match store {
        "wix" => wix_orders(k, since, one),
        "godaddy" => godaddy_orders(k, since, one),
        "woo" => woo_orders(k, since, one),
        "squarespace" => squarespace_orders(k, since, one),
        "bigcommerce" => carts::big_orders(k, since, one),
        "magento" => carts::mage_orders(k, since),
        _ => site_orders(k, since, one),
    }
}

pub fn listings(store: &str, k: &Value) -> Result<Vec<Listing>> {
    match store {
        "wix" => wix_listings(k),
        "woo" => woo_listings(k),
        "squarespace" => squarespace_listings(k),
        "bigcommerce" => carts::big_listings(k),
        "magento" => carts::mage_listings(k),
        _ => bail!("{} doesn't let an app see the counts.", name(store)),
    }
}

pub fn put(store: &str, k: &Value, l: &Listing) -> Result<()> {
    match store {
        "wix" => wix_put(k, l),
        "woo" => woo_put(k, l),
        "squarespace" => squarespace_put(k, l),
        "bigcommerce" => carts::big_put(k, l),
        "magento" => carts::mage_put(k, l),
        _ => bail!("{} doesn't let an app change the counts.", name(store)),
    }
}

pub fn tell(store: &str, k: &Value, o: &Order, quiet: bool) -> Result<()> {
    match store {
        "wix" => wix_tell(k, o),
        "godaddy" => godaddy_tell(k, o, quiet),
        "woo" => woo_tell(k, o, quiet),
        "squarespace" => squarespace_tell(k, o, quiet),
        "bigcommerce" => carts::big_tell(k, o),
        "magento" => carts::mage_tell(k, o, quiet),
        _ => site_tell(k, o, quiet),
    }
}

/// Whether this is only one of several boxes of an order.
pub fn part(o: &Order) -> bool {
    o.piece_of != 0 || o.pieces
}

/// The web address of a site, however it was typed. Keys only ever go over https.
pub fn address(typed: &str) -> Result<String> {
    let t = typed.trim();
    let t = t.strip_prefix("http://").or_else(|| t.strip_prefix("https://")).unwrap_or(t);
    let url = format!("https://{}", t.trim_end_matches('/'));
    ensure!(!t.contains(char::is_whitespace) && https(&url).is_some_and(|h| h.contains('.')), "Type the address of the website, like myshop.com.");
    Ok(url)
}

/// What a website is made with, from what its front page loads. Gives back the store to link and the address as it is.
#[tauri::command(async)]
pub fn site_kind(typed: String) -> crate::Out<(String, String)> {
    crate::say((|| {
        let url = address(&typed)?;
        let (at, page) = fetch(&host("page", &url), 5_000_000, &|_| true).context("That website didn't answer. Check the address.")?;
        let at = at.split(['?', '#']).next().unwrap_or("").trim_end_matches('/').to_string();
        Ok((made_with(&String::from_utf8_lossy(&page)).to_string(), if at.starts_with("https://") { at } else { url }))
    })())
}

fn made_with(page: &str) -> &'static str {
    let has = |l: &[&str]| l.iter().any(|x| page.contains(x));
    match () {
        _ if has(&["static.parastorage.com", "static.wixstatic.com", "X-Wix-"]) => "wix",
        _ if has(&["cdn.shopify.com", "Shopify.theme"]) => "shopify",
        _ if has(&["static1.squarespace.com", "assets.squarespace.com", "Static.SQUARESPACE_CONTEXT"]) => "squarespace",
        _ if has(&["img1.wsimg.com/blobby", "img1.wsimg.com/isteam", "Go Daddy Website Builder"]) => "godaddy",
        _ if has(&["cdn11.bigcommerce.com", "cdn.bcapp.dev", "/stencil/"]) => "bigcommerce",
        _ if has(&["Magento_", "/static/version", "mage/cookies"]) => "magento",
        _ if has(&["/wp-content/", "/wp-includes/", "/wp-json"]) => "woo",
        _ => "site",
    }
}

fn full_name(a: &Value) -> String {
    format!("{} {}", s(&a["firstName"]), s(&a["lastName"])).trim().to_string()
}

pub fn says(v: &Value) -> String {
    [&v["message"], &v["error"]["message"], &v["error"], &v["errors"][0]["message"]].into_iter().map(|m| cut(&s(m))).find(|m| !m.is_empty()).unwrap_or_default()
}

// Wix

/// The site ID stands in the address of the site's dashboard, so the whole address will do.
fn wix_site(typed: &str) -> String {
    let t = typed.split("/dashboard/").last().unwrap_or(typed);
    t.split(['/', '?', '#']).next().unwrap_or("").trim().to_string()
}

pub fn wix(k: &Value, how: &str, path: &str, body: Option<Value>) -> Result<Answer> {
    let a = ask("Wix", how, &format!("{}{path}", host("wix", "https://www.wixapis.com")), &[("Authorization", &s(&k["key"])), ("wix-site-id", &s(&k["site"]))], body.map(Body::Json).as_ref())?;
    match a.status {
        401 | 403 => bail!("Wix didn't let the app in. Check the key and the site ID, and that the key has the permissions for Wix Stores and Wix eCommerce."),
        429 => bail!("Wix wants a moment. It will be tried again."),
        _ => Ok(a),
    }
}

fn wix_orders(k: &Value, since: &str, one: bool) -> Result<Vec<FromStore>> {
    let mut out = vec![];
    let mut paging = json!({ "limit": if one { 1 } else { 100 } });
    for _ in 0..100 {
        let mut search = json!({ "cursorPaging": paging });
        if search["cursorPaging"]["cursor"].is_null() {
            search["filter"] = json!({ "updatedDate": { "$gte": since } });
            search["sort"] = json!([{ "fieldName": "updatedDate", "order": "ASC" }]);
        }
        let a = wix(k, "POST", "/ecom/v1/orders/search", Some(json!({ "search": search })))?;
        ensure!(a.ok(), "Wix didn't list your orders. {}", says(&a.json()));
        let v = a.json();
        out.extend(list(&v["orders"]).filter_map(from_wix));
        let next = s(&v["metadata"]["cursors"]["next"]);
        if one || next.is_empty() || v["metadata"]["hasNext"] == false {
            break;
        }
        paging["cursor"] = next.into();
    }
    Ok(out)
}

fn from_wix(o: &Value) -> Option<FromStore> {
    let ship = &o["shippingInfo"]["logistics"];
    let to = if ship["shippingDestination"]["address"].is_object() { &ship["shippingDestination"] } else { &o["recipientInfo"] };
    let (a, who) = (&to["address"], &to["contactDetails"]);
    let (paid, sent) = (s(&o["paymentStatus"]), s(&o["fulfillmentStatus"]));
    let is = match (s(&o["status"]).as_str(), paid.as_str(), sent.as_str()) {
        ("CANCELED" | "REJECTED", ..) => Is::Cancelled,
        (_, "FULLY_REFUNDED", _) => Is::Refunded,
        (_, _, "FULFILLED") => Is::Shipped,
        ("APPROVED", "PAID" | "PARTIALLY_REFUNDED", _) => Is::Ready,
        _ => Is::Unpaid,
    };
    let lines: Vec<Line> = list(&o["lineItems"])
        .filter(|l| !matches!(l["itemType"]["preset"].as_str(), Some("DIGITAL" | "GIFT_CARD" | "SERVICE")) && l["physicalProperties"]["shippable"] != false)
        .filter_map(|l| {
            // What was paid back and put on the shelf again isn't sent any more.
            let count = l["quantity"].as_i64().unwrap_or(1) - if paid == "PARTIALLY_REFUNDED" { l["restockQuantity"].as_i64().unwrap_or(0) } else { 0 };
            // What the buyer typed in stands among the descriptions too.
            let typed: Vec<(String, String)> = l["catalogReference"]["options"]["customTextFields"].as_object().into_iter().flatten().map(|(k, v)| (k.clone(), s(v))).collect();
            let options = list(&l["descriptionLines"]).filter(|d| !typed.iter().any(|(k, v)| *k == s(&d["name"]["original"]) && *v == s(&d["plainText"]["original"]))).map(|d| s(&d["plainText"]["original"]) + &s(&d["colorInfo"]["original"])).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ");
            (count > 0).then(|| Line { ext: s(&l["id"]), sku: s(&l["physicalProperties"]["sku"]), name: s(&l["productName"]["original"]), options, count, price: cents(&l["price"]["amount"]), image: s(&l["image"]["url"]), said: asked_for(typed.into_iter()), ..Default::default() })
        })
        .collect();
    if ship["pickupDetails"].is_object() || lines.is_empty() && is == Is::Ready {
        return None;
    }
    let street = &a["streetAddress"];
    let line = [s(&a["addressLine"]), s(&a["addressLine1"]), format!("{} {}", s(&street["number"]), s(&street["name"])).trim().to_string()].into_iter().find(|x| !x.is_empty()).unwrap_or_default();
    Some(FromStore {
        ext: o["id"].as_str()?.into(),
        no: format!("#{}", o["number"].as_str().map(String::from).unwrap_or_else(|| o["number"].to_string())),
        mail: s(&o["buyerInfo"]["email"]),
        // The state comes as US-ID.
        to: Address { name: full_name(who), company: s(&who["company"]), street1: line, street2: s(&a["addressLine2"]), city: s(&a["city"]), state: s(&a["subdivision"]).rsplit('-').next().unwrap_or("").into(), zip: s(&a["postalCode"]), country: s(&a["country"]), phone: s(&who["phone"]) },
        total: cents(&o["priceSummary"]["total"]["amount"]),
        // The first one is what is left after discounts.
        ship_paid: [&o["shippingInfo"]["cost"]["totalPriceBeforeTax"]["amount"], &o["priceSummary"]["shipping"]["amount"]].into_iter().find(|x| !x.is_null()).map_or(0, cents),
        placed: time(&[&o["purchasedDate"], &o["createdDate"]]),
        service: s(&o["shippingInfo"]["title"]),
        said: wrote([&o["buyerNote"]]),
        is,
        lines,
        ..Default::default()
    })
}

fn wix_tell(k: &Value, o: &Order) -> Result<()> {
    let l = &o.label;
    let way = match l.carrier.as_str() {
        "USPS" => json!({ "shippingProvider": "usps", "trackingNumber": l.tracking }),
        "UPS" => json!({ "shippingProvider": "ups", "trackingNumber": l.tracking }),
        "FedEx" => json!({ "shippingProvider": "fedex", "trackingNumber": l.tracking }),
        c if c.starts_with("DHL") => json!({ "shippingProvider": "dhl", "trackingNumber": l.tracking }),
        c => json!({ "shippingProvider": if c.is_empty() { "Carrier" } else { c }, "trackingNumber": l.tracking, "trackingLink": page(l) }),
    };
    // Without a count, Wix takes all that is left of a line.
    let items: Vec<Value> = o.lines.iter().map(|l| if part(o) { json!({ "id": l.ext, "quantity": l.count }) } else { json!({ "id": l.ext }) }).collect();
    let a = wix(k, "POST", &format!("/ecom/v1/fulfillments/orders/{}/create-fulfillment", encode(&o.ext)), Some(json!({ "fulfillment": { "lineItems": items, "trackingInfo": way } })))?;
    // It already has this number, from an earlier try.
    ensure!(a.ok() || a.status == 409, "Wix didn't take the tracking number. {}", says(&a.json()));
    Ok(())
}

fn wix_listings(k: &Value) -> Result<Vec<Listing>> {
    let v = wix(k, "GET", "/stores/v3/provision/version", None)?.json();
    let mut out: Vec<Listing> = vec![];
    if v["catalogVersion"] == "V3_CATALOG" {
        let mut paging = json!({ "limit": 1000 });
        let mut at: HashMap<String, usize> = HashMap::new();
        for _ in 0..100 {
            let a = wix(k, "POST", "/stores/v3/inventory-items/query", Some(json!({ "query": { "cursorPaging": paging } })))?;
            ensure!(a.ok(), "Wix didn't list your products. {}", says(&a.json()));
            let v = a.json();
            for i in list(&v["inventoryItems"]) {
                let p = &i["product"];
                let (kind, there) = (s(&p["variantName"]), if i["trackQuantity"] == true { i["quantity"].as_i64() } else { None });
                // The same thing at a second place. One number isn't enough for both.
                if let Some(n) = at.get(&s(&i["variantId"])) {
                    let first = &mut out[*n];
                    (first.more, first.there) = (MANY.into(), first.there.zip(there).map(|(a, b)| a + b));
                    continue;
                }
                at.insert(s(&i["variantId"]), out.len());
                out.push(Listing { ext: s(&i["id"]), sku: s(&p["variantSku"]), title: titled(&s(&p["name"]), &kind), there, more: "v3".into(), ..Default::default() });
            }
            let next = s(&v["pagingMetadata"]["cursors"]["next"]);
            if next.is_empty() {
                break;
            }
            paging["cursor"] = next.into();
        }
        return Ok(out);
    }
    for n in 0..200 {
        let a = wix(k, "POST", "/stores-reader/v1/variants/query", Some(json!({ "query": { "paging": { "limit": 100, "offset": n * 100 } } })))?;
        ensure!(a.ok(), "Wix didn't list your products. {}", says(&a.json()));
        let v = a.json();
        let all: Vec<&Value> = list(&v["variants"]).collect();
        out.extend(all.iter().map(|i| Listing {
            ext: format!("{}/{}", s(&i["productId"]), s(&i["variantId"])),
            sku: s(&i["sku"]),
            title: titled(&s(&i["productName"]), if i["managedVariant"] == true { i["variantName"].as_str().unwrap_or("") } else { "" }),
            there: if i["stock"]["trackQuantity"] == true { i["stock"]["quantity"].as_i64() } else { None },
            ..Default::default()
        }));
        if all.len() < 100 {
            break;
        }
    }
    Ok(out)
}

pub fn titled(name: &str, kind: &str) -> String {
    if kind.is_empty() || kind == name { name.into() } else { format!("{name}, {kind}") }
}

fn wix_put(k: &Value, l: &Listing) -> Result<()> {
    let a = if l.more == "v3" {
        // A change has to name the version of the count that it changes.
        let i = wix(k, "GET", &format!("/stores/v3/inventory-items/{}", encode(&l.ext)), None)?.json()["inventoryItem"].clone();
        ensure!(i["quantity"].as_i64() == l.there, "The count changed in Wix meanwhile. It will be tried again.");
        wix(k, "PATCH", &format!("/stores/v3/inventory-items/{}", encode(&l.ext)), Some(json!({ "inventoryItem": { "id": l.ext, "revision": i["revision"], "quantity": l.want }, "reason": "MANUAL" })))?
    } else {
        let (product, variant) = l.ext.split_once('/').context("Look at the store again first.")?;
        wix(k, "PATCH", &format!("/stores/v2/inventoryItems/product/{}", encode(product)), Some(json!({ "inventoryItem": { "productId": product, "trackQuantity": true, "variants": [{ "variantId": variant, "quantity": l.want }] } })))?
    };
    ensure!(a.ok(), "Wix didn't take the count. {}", says(&a.json()));
    Ok(())
}

// GoDaddy

fn godaddy(k: &Value, query: &str, with: Value) -> Result<Value> {
    let a = ask("GoDaddy", "POST", &format!("{}/v1/commerce/order-subgraph", host("godaddy", "https://api.godaddy.com")), &[("Authorization", &format!("Bearer {}", s(&k["key"]))), ("x-store-id", &s(&k["site"]))], Some(&Body::Json(json!({ "query": query, "variables": with }))))?;
    let v = a.json();
    let wrong = s(&v["errors"][0]["extensions"]["code"]);
    match (a.status, wrong.as_str()) {
        (401, _) => bail!("GoDaddy didn't take the token. Make a new one, and copy it whole."),
        (403, _) | (_, "FORBIDDEN") => bail!("The token may not do this. Make a new one with the scopes commerce.order:read and commerce.order:update."),
        (429, _) => bail!("GoDaddy wants a moment. It will be tried again."),
        (_, "UNAUTHENTICATED" | "INTERNAL_SERVER_ERROR") => bail!("GoDaddy doesn't know this store. Check the store ID."),
        _ if !a.ok() || !wrong.is_empty() || v["errors"].is_array() => bail!("GoDaddy didn't answer as expected. {}", says(&v)),
        _ => Ok(v["data"].clone()),
    }
}

/// What is asked about an order. GoDaddy's guide doesn't name every field, so only those that it has are asked for.
const ASKS: &str = "id number numberDisplay processedAt createdAt paidAt context{channelId storeId} statuses{status paymentStatus fulfillmentStatus} shipping{firstName lastName companyName email phone address{addressLine1 addressLine2 adminArea1 adminArea2 postalCode countryCode}} billing{firstName lastName companyName email phone address{addressLine1 addressLine2 adminArea1 adminArea2 postalCode countryCode}} shippingLines{name} lineItems{id name quantity type fulfillmentMode unitAmount{value} details{sku productAssetUrl selectedOptions{attribute values name value}}} totals{total{value} shippingTotal{value}}";

/// The fields of each kind of thing, and what kind each one is.
type Kinds = HashMap<String, HashMap<String, String>>;

fn kinds(k: &Value) -> Kinds {
    let ask = "{__schema{types{name fields{name type{name ofType{name ofType{name ofType{name}}}}}}}}";
    let Ok(v) = godaddy(k, ask, json!({})) else { return Kinds::new() };
    let mut out = Kinds::new();
    for t in list(&v["__schema"]["types"]) {
        let of = |f: &Value| {
            let mut t = &f["type"];
            while t["name"].is_null() && t["ofType"].is_object() {
                t = &t["ofType"];
            }
            s(&t["name"])
        };
        let fields: HashMap<String, String> = list(&t["fields"]).map(|f| (s(&f["name"]), of(f))).collect();
        if !fields.is_empty() {
            out.insert(s(&t["name"]), fields);
        }
    }
    out
}

/// Leaves out of `asks` what the kind doesn't have. With nothing known, everything but the odd ones is asked for.
fn only(asks: &str, kinds: &Kinds, kind: &str) -> String {
    let has = kinds.get(kind);
    let (mut out, mut at) = (vec![], 0);
    while at < asks.len() {
        let rest = &asks[at..];
        let end = rest.find([' ', '{']).unwrap_or(rest.len());
        let field = &rest[..end];
        let mut inside = "";
        at += end;
        if rest[end..].starts_with('{') {
            let mut deep = 0;
            let shut = rest[end..].char_indices().find(|(_, c)| { deep += (*c == '{') as i32 - (*c == '}') as i32; deep == 0 }).map_or(rest.len() - end, |x| x.0);
            inside = &rest[end + 1..end + shut];
            at += shut + 1;
        }
        at += asks[at..].starts_with(' ') as usize;
        let next = has.and_then(|h| h.get(field)).map(String::as_str);
        if field.is_empty() || has.is_some() && next.is_none() || has.is_none() && ["selectedOptions", "shippingTotal"].contains(&field) {
            continue;
        }
        // Something that turned out to be a plain word has nothing inside.
        let plain = has.is_some() && next.is_some_and(|n| !kinds.contains_key(n));
        let within = if inside.is_empty() || plain { String::new() } else { only(inside, kinds, next.unwrap_or("")) };
        match (inside.is_empty() || plain, within.is_empty()) {
            (true, _) => out.push(field.to_string()),
            (false, false) => out.push(format!("{field}{{{within}}}")),
            _ => {}
        }
    }
    out.join(" ")
}

fn godaddy_orders(k: &Value, since: &str, one: bool) -> Result<Vec<FromStore>> {
    let q = format!("query($since:DateTime,$n:Int,$after:ID){{filterOrders(updatedAtStart:$since,first:$n,after:$after){{edges{{node{{{}}}}} pageInfo{{hasNextPage endCursor}}}}}}", only(ASKS, &kinds(k), "Order"));
    let (mut out, mut after) = (vec![], Value::Null);
    for _ in 0..200 {
        let v = godaddy(k, &q, json!({ "since": since, "n": if one { 1 } else { 50 }, "after": after }))?;
        let v = &v["filterOrders"];
        out.extend(list(&v["edges"]).filter_map(|e| from_godaddy(&e["node"])));
        after = v["pageInfo"]["endCursor"].clone();
        if one || v["pageInfo"]["hasNextPage"] != true || after.is_null() {
            break;
        }
    }
    Ok(out)
}

fn from_godaddy(o: &Value) -> Option<FromStore> {
    let st = |f: &str| s(&o["statuses"][f]).to_uppercase();
    let (state, paid, sent) = (st("status"), st("paymentStatus"), st("fulfillmentStatus"));
    // Not an order yet.
    if state == "DRAFT" {
        return None;
    }
    let to = if s(&o["shipping"]["address"]["addressLine1"]).is_empty() { &o["billing"] } else { &o["shipping"] };
    let a = &to["address"];
    let is = match () {
        _ if state.starts_with("CANCEL") => Is::Cancelled,
        _ if paid == "REFUNDED" => Is::Refunded,
        _ if sent == "FULFILLED" || state == "COMPLETED" => Is::Shipped,
        _ if s(&o["paidAt"]).is_empty() && !matches!(paid.as_str(), "PAID" | "PARTIALLY_REFUNDED") => Is::Unpaid,
        _ => Is::Ready,
    };
    let lines: Vec<Line> = list(&o["lineItems"])
        .filter(|l| {
            let (mode, kind) = (s(&l["fulfillmentMode"]).to_uppercase(), s(&l["type"]).to_uppercase());
            !["PICKUP", "DIGITAL", "CURBSIDE", "DINE", "TO_GO", "DRIVE", "IN_STORE"].iter().any(|x| mode.contains(x)) && !["DIGITAL", "SERVICE", "GIFT"].iter().any(|x| kind.contains(x))
        })
        .map(|l| {
            let d = &l["details"];
            let options = list(&d["selectedOptions"]).flat_map(|x| list(&x["values"]).map(s).chain([s(&x["value"])]).collect::<Vec<_>>()).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ");
            Line { ext: s(&l["id"]), sku: s(&d["sku"]), name: s(&l["name"]), options, count: l["quantity"].as_f64().unwrap_or(1.0).round() as i64, price: l["unitAmount"]["value"].as_i64().unwrap_or(0), image: s(&d["productAssetUrl"]), ..Default::default() }
        })
        .filter(|l| l.count > 0)
        .collect();
    if lines.is_empty() && is == Is::Ready {
        return None;
    }
    let no = [s(&o["numberDisplay"]), s(&o["number"])].into_iter().find(|n| !n.is_empty()).unwrap_or_default();
    Some(FromStore {
        ext: o["id"].as_str()?.into(),
        no: if no.starts_with('#') || no.is_empty() { no } else { format!("#{no}") },
        mail: [s(&o["shipping"]["email"]), s(&o["billing"]["email"])].into_iter().find(|m| !m.is_empty()).unwrap_or_default(),
        to: Address { name: full_name(to), company: s(&to["companyName"]), street1: s(&a["addressLine1"]), street2: s(&a["addressLine2"]), city: s(&a["adminArea2"]), state: s(&a["adminArea1"]).rsplit('-').next().unwrap_or("").into(), zip: s(&a["postalCode"]), country: s(&a["countryCode"]), phone: s(&to["phone"]) },
        // Money comes in cents.
        total: o["totals"]["total"]["value"].as_i64().unwrap_or(0),
        ship_paid: o["totals"]["shippingTotal"]["value"].as_i64().unwrap_or(0),
        placed: time(&[&o["processedAt"], &o["createdAt"]]),
        service: s(&o["shippingLines"][0]["name"]),
        is,
        lines,
        ..Default::default()
    })
}

/// GoDaddy has no place of its own for a tracking number, so it goes into the notes of the order.
fn godaddy_tell(k: &Value, o: &Order, quiet: bool) -> Result<()> {
    let v = godaddy(k, "query($id:ID!){orderById(id:$id){context{channelId storeId} notes{id content}}}", json!({ "id": o.ext }))?;
    let was = &v["orderById"];
    ensure!(was.is_object(), "GoDaddy doesn't have this order any more.");
    let mut notes: Vec<Value> = list(&was["notes"]).cloned().collect();
    let new = !notes.iter().any(|n| s(&n["content"]).contains(&o.label.tracking));
    if new {
        notes.push(json!({ "content": sent(o), "shouldNotifyCustomer": !quiet }));
    }
    let mut input = json!({ "id": o.ext, "context": { "channelId": was["context"]["channelId"], "storeId": s(&k["site"]) }, "notes": notes });
    if !part(o) {
        input["statuses"] = json!({ "fulfillmentStatus": "FULFILLED" });
        input["fulfilledAt"] = now_utc().into();
    }
    godaddy(k, "mutation($i:UpdateOrderInput!){updateOrder(input:$i){id}}", json!({ "i": input }))?;
    Ok(())
}

fn sent(o: &Order) -> String {
    let l = &o.label;
    [format!("Shipped with {}. Tracking number {}", if l.carrier.is_empty() { "a carrier" } else { &l.carrier }, l.tracking), page(l)].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ")
}

// WooCommerce

fn woo_url(k: &Value, path: &str, with: &[(&str, &str)]) -> String {
    let base = host("woo", &s(&k["url"]));
    let mut q: Vec<String> = with.iter().map(|(a, b)| format!("{a}={}", encode(b))).collect();
    // Some hosts cut off the header with the key. Then WooCommerce takes it in the address, which stays inside https.
    if k["loose"] == true {
        q.extend([("consumer_key", "id"), ("consumer_secret", "secret")].map(|(a, b)| format!("{a}={}", encode(&s(&k[b])))));
    }
    let (start, first) = if k["plain"] == true { (format!("{base}/?rest_route=/wc/v3/{path}"), "&") } else { (format!("{base}/wp-json/wc/v3/{path}"), "?") };
    if q.is_empty() { start } else { format!("{start}{first}{}", q.join("&")) }
}

pub fn woo_ask(k: &Value, how: &str, path: &str, with: &[(&str, &str)], body: Option<Value>) -> Result<Answer> {
    let pass = basic(&s(&k["id"]), &s(&k["secret"]));
    let head: Vec<(&str, &str)> = if k["loose"] == true { vec![] } else { vec![("Authorization", &pass)] };
    ask("your website", how, &woo_url(k, path, with), &head, body.map(Body::Json).as_ref())
}

/// The same address with www, or without it.
fn other(url: &str) -> String {
    let rest = url.trim_start_matches("https://");
    rest.strip_prefix("www.").map_or_else(|| format!("https://www.{rest}"), |r| format!("https://{r}"))
}

/// Sites are set up in many ways: with or without www, with or without readable addresses, and with a host that hides the
/// key from WordPress. The first way that works is kept.
fn woo_link(k: Value) -> Result<Value> {
    let typed = address(s(&k["url"]).split("/wp-").next().unwrap_or(""))?;
    let mut last = "That website didn't answer like a WordPress site with WooCommerce. Check the address.".to_string();
    for url in [typed.clone(), other(&typed)] {
        for plain in [false, true] {
            for loose in [false, true] {
                // Only a key may stand in the address. What a log-in gave never does.
                if loose && k["app"] == true {
                    break;
                }
                let mut k = k.clone();
                (k["url"], k["plain"], k["loose"]) = (url.clone().into(), plain.into(), loose.into());
                let a = match woo_ask(&k, "GET", "orders", &[("per_page", "1")], None) {
                    Ok(a) => a,
                    Err(e) => {
                        last = e.to_string();
                        break;
                    }
                };
                let v = a.json();
                if a.ok() && v.is_array() {
                    return Ok(k);
                }
                if matches!(a.status, 401 | 403) {
                    last = if k["app"] == true { "WordPress let you in, but not to the orders. Log in as an administrator or a shop manager, or use a key instead." } else { "The website didn't take the key. Make a new one for an administrator, with Read/Write, and copy both parts." }.into();
                    continue;
                }
                break;
            }
        }
    }
    bail!(last)
}

/// Tells WordPress which app it is. Any number will do, as long as it stays the same.
const APP: &str = "d32c620f-03b4-41b0-bc49-aa055877c330";

/// The page on which WordPress asks whether an app may come in, found the way WordPress tells apps to: its list of what
/// it can do names that page. It sends the browser to `back` with a password made for this app alone.
/// WordPress has taken an address on this computer for `back` since 7.0.
pub fn woo_page(typed: &str, back: &str) -> Result<(String, String)> {
    let typed = address(typed.split("/wp-").next().unwrap_or(""))?;
    for url in [typed.clone(), other(&typed)] {
        for at in ["/wp-json/", "/?rest_route=/"] {
            let Ok(a) = ask("your website", "GET", &format!("{}{at}", host("woo", &url)), &[], None) else { break };
            let v = a.json();
            if !a.ok() || !v["namespaces"].is_array() {
                continue;
            }
            ensure!(list(&v["namespaces"]).any(|n| n == "wc/v3"), "That's a WordPress site, but WooCommerce isn't switched on there.");
            let page = s(&v["authentication"]["application-passwords"]["endpoints"]["authorization"]);
            ensure!(!page.is_empty(), "This website doesn't let apps log in. A plugin for security may have switched that off. Use a key instead.");
            // Whoever logs in types their password there, so it has to be the same website.
            let bare = |u: &str| https(u).map(|h| h.trim_start_matches("www.").to_string());
            ensure!(crate::web::stand_in(&page) || bare(&page).is_some() && bare(&page) == bare(&url), "This website has its log-in page somewhere else. Use a key instead.");
            let page = format!("{page}{}app_name=OpenShip&app_id={APP}&success_url={}", if page.contains('?') { "&" } else { "?" }, encode(back));
            return Ok((url, page));
        }
    }
    bail!("That website didn't answer like a WordPress site with WooCommerce. Check the address.")
}

/// What came back from that page. It is tried before it is kept, like a key.
pub fn woo_enter(url: &str, came: &str) -> Result<()> {
    let get = |k: &str| crate::logins::get(came, k).unwrap_or_default();
    let (id, secret) = (get("user_login"), get("password"));
    ensure!(!id.is_empty() && !secret.is_empty(), "WordPress says that you didn't allow it. Try again, or use a key instead.");
    crate::web::keys::put("woo", &woo_link(json!({ "url": url, "id": id, "secret": secret, "app": true }))?)
}

pub fn woo_wrong(a: &Answer, what: &str) -> Result<()> {
    if matches!(a.status, 401 | 403) {
        bail!("Your website didn't let the app {what}. The key needs Read/Write, from someone who is an administrator there.");
    }
    ensure!(a.ok(), "Your website didn't let the app {what}. {}", says(&a.json()));
    Ok(())
}

fn woo_orders(k: &Value, since: &str, one: bool) -> Result<Vec<FromStore>> {
    let mut out = vec![];
    for n in 1..=200 {
        // From the oldest on, so that one that comes in meanwhile doesn't push another onto a page that was already read.
        let a = woo_ask(k, "GET", "orders", &[("modified_after", since), ("dates_are_gmt", "true"), ("per_page", if one { "1" } else { "100" }), ("page", &n.to_string()), ("orderby", "id"), ("order", "asc")], None)?;
        woo_wrong(&a, "see the orders")?;
        let v = a.json();
        let all: Vec<&Value> = list(&v).collect();
        for o in &all {
            let back = if o["refunds"].as_array().is_some_and(|r| !r.is_empty()) && s(&o["status"]) == "processing" {
                woo_ask(k, "GET", &format!("orders/{}/refunds", o["id"]), &[], None)?.json()
            } else {
                Value::Null
            };
            out.extend(from_woo(o, &back));
        }
        if one || all.len() < 100 {
            break;
        }
    }
    Ok(out)
}

/// `back` is what was paid back. WooCommerce keeps that apart, and the order itself still shows all of it.
fn from_woo(o: &Value, back: &Value) -> Option<FromStore> {
    let (state, paid) = (s(&o["status"]), !s(&o["date_paid_gmt"]).is_empty());
    let is = match state.as_str() {
        "checkout-draft" | "auto-draft" => return None,
        "processing" => Is::Ready,
        "completed" => Is::Shipped,
        "cancelled" | "trash" | "failed" => Is::Cancelled,
        "refunded" => Is::Refunded,
        "pending" | "on-hold" => Is::Unpaid,
        // Plugins add steps of their own.
        x if ["shipped", "delivered", "sent"].contains(&x) => Is::Shipped,
        _ if paid => Is::Ready,
        _ => Is::Unpaid,
    };
    let gone = |id: &Value| -> i64 { list(back).flat_map(|r| list(&r["line_items"])).filter(|l| list(&l["meta_data"]).any(|m| m["key"] == "_refunded_item_id" && s(&m["value"]) == id.to_string())).map(|l| l["quantity"].as_i64().unwrap_or(0).abs()).sum() };
    let lines: Vec<Line> = list(&o["line_items"])
        .filter_map(|l| {
            let count = l["quantity"].as_i64().unwrap_or(1) - gone(&l["id"]);
            // Notes that plugins keep for themselves start with a line below.
            let options = list(&l["meta_data"]).filter(|m| !s(&m["key"]).starts_with('_') && m["display_value"].is_string()).map(|m| s(&m["display_value"])).filter(|t| !t.is_empty() && !t.contains('<')).collect::<Vec<_>>().join(", ");
            (count > 0).then(|| Line { ext: l["id"].to_string(), sku: s(&l["sku"]), name: [s(&l["parent_name"]), s(&l["name"])].into_iter().find(|n| !n.is_empty()).unwrap_or_default(), options, count, price: cents(&l["price"]), image: s(&l["image"]["src"]), ..Default::default() })
        })
        .collect();
    let way = &o["shipping_lines"][0];
    if is == Is::Ready && (lines.is_empty() || s(&way["method_id"]).contains("pickup")) {
        return None;
    }
    let (b, to) = (&o["billing"], if s(&o["shipping"]["address_1"]).is_empty() { &o["billing"] } else { &o["shipping"] });
    Some(FromStore {
        ext: o["id"].to_string(),
        no: format!("#{}", o["number"].as_str().map(String::from).unwrap_or_else(|| o["id"].to_string())),
        mail: s(&b["email"]),
        to: Address { name: format!("{} {}", s(&to["first_name"]), s(&to["last_name"])).trim().into(), company: s(&to["company"]), street1: s(&to["address_1"]), street2: s(&to["address_2"]), city: s(&to["city"]), state: s(&to["state"]), zip: s(&to["postcode"]), country: s(&to["country"]), phone: [s(&to["phone"]), s(&b["phone"])].into_iter().find(|p| !p.is_empty()).unwrap_or_default() },
        total: cents(&o["total"]),
        ship_paid: cents(&o["shipping_total"]),
        placed: time(&[&o["date_created_gmt"]]),
        service: s(&way["method_title"]),
        said: wrote([&o["customer_note"]]),
        is,
        lines,
        ..Default::default()
    })
}

fn woo_tell(k: &Value, o: &Order, quiet: bool) -> Result<()> {
    let (l, at) = (&o.label, format!("orders/{}", encode(&o.ext)));
    // Newer shops have a place for parcels. Where it is off, the number goes into a note, which the buyer gets by email.
    let was = woo_ask(k, "GET", &format!("{at}/fulfillments"), &[], None)?;
    if was.ok() {
        if !was.text.contains(&l.tracking) {
            let items: Vec<Value> = o.lines.iter().filter_map(|x| Some(json!({ "item_id": x.ext.parse::<i64>().ok()?, "qty": x.count }))).collect();
            let mut meta = vec![json!({ "key": "_items", "value": items }), json!({ "key": "_tracking_number", "value": l.tracking }), json!({ "key": "_shipment_provider", "value": code(&l.carrier) })];
            meta.extend(Some(page(l)).filter(|p| !p.is_empty()).map(|p| json!({ "key": "_tracking_url", "value": p })));
            let a = woo_ask(k, "POST", &format!("{at}/fulfillments"), &[("notify_customer", if quiet { "false" } else { "true" })], Some(json!({ "status": "fulfilled", "is_fulfilled": true, "meta_data": meta })))?;
            woo_wrong(&a, "add the tracking number")?;
        }
    } else {
        let notes = woo_ask(k, "GET", &format!("{at}/notes"), &[], None)?;
        if !notes.text.contains(&l.tracking) {
            let a = woo_ask(k, "POST", &format!("{at}/notes"), &[], Some(json!({ "note": sent(o), "customer_note": !quiet })))?;
            woo_wrong(&a, "add the tracking number")?;
        }
    }
    if !part(o) {
        let a = woo_ask(k, "PUT", &at, &[], Some(json!({ "status": "completed" })))?;
        woo_wrong(&a, "mark the order as completed")?;
    }
    Ok(())
}

fn woo_listings(k: &Value) -> Result<Vec<Listing>> {
    const FEW: &str = "id,name,sku,type,manage_stock,stock_quantity,attributes";
    let count = |p: &Value| if p["manage_stock"] == true { Some(p["stock_quantity"].as_i64().unwrap_or(0)) } else { None };
    let pages = |path: &str| -> Result<Vec<Value>> {
        let mut out = vec![];
        for n in 1..=200 {
            let a = woo_ask(k, "GET", path, &[("per_page", "100"), ("page", &n.to_string()), ("status", "publish"), ("orderby", "id"), ("order", "asc"), ("_fields", FEW)], None)?;
            woo_wrong(&a, "see the products")?;
            let Value::Array(v) = a.json() else { break };
            let more = v.len() == 100;
            out.extend(v);
            if !more {
                break;
            }
        }
        Ok(out)
    };
    let mut out = vec![];
    for p in pages("products")? {
        let one = |v: &Value, ext: String, title: String| Listing { ext, sku: s(&v["sku"]), title, there: count(v), ..Default::default() };
        match p["type"].as_str() {
            Some("grouped" | "external") => {}
            // The count of a product with several kinds is kept for each kind, or once for all of them.
            Some("variable") if p["manage_stock"] != true => {
                for v in pages(&format!("products/{}/variations", p["id"]))? {
                    let kind = list(&v["attributes"]).map(|a| s(&a["option"])).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ");
                    out.push(one(&v, format!("{}/{}", p["id"], v["id"]), titled(&s(&p["name"]), &kind)));
                }
            }
            _ => out.push(one(&p, p["id"].to_string(), s(&p["name"]))),
        }
    }
    Ok(out)
}

fn woo_put(k: &Value, l: &Listing) -> Result<()> {
    let path = l.ext.split_once('/').map_or_else(|| format!("products/{}", l.ext), |(p, v)| format!("products/{p}/variations/{v}"));
    let a = woo_ask(k, "PUT", &path, &[], Some(json!({ "stock_quantity": l.want })))?;
    woo_wrong(&a, "change the count")
}

// Squarespace

pub fn squarespace(k: &Value, how: &str, path: &str, once: Option<&str>, body: Option<Value>) -> Result<Answer> {
    let pass = format!("Bearer {}", s(&k["key"]));
    let mut head = vec![("Authorization", pass.as_str())];
    head.extend(once.map(|x| ("Idempotency-Key", x)));
    let a = ask("Squarespace", how, &format!("{}/1.0/commerce/{path}", host("squarespace", "https://api.squarespace.com")), &head, body.map(Body::Json).as_ref())?;
    match a.status {
        401 | 403 => bail!("Squarespace didn't let the app in. The key needs Read and Write for Orders and Inventory, and Squarespace gives keys only with its Commerce Advanced plan."),
        429 => bail!("Squarespace wants a moment. It will be tried again."),
        _ => Ok(a),
    }
}

/// One page of the people a Squarespace site knows.
pub fn profiles(k: &Value, cursor: Option<&str>) -> Result<Answer> {
    let more = cursor.map_or(String::new(), |c| format!("?cursor={}", encode(c)));
    ask("Squarespace", "GET", &format!("{}/1.0/profiles{more}", host("squarespace", "https://api.squarespace.com")), &[("Authorization", &format!("Bearer {}", s(&k["key"])))], None)
}

fn squarespace_orders(k: &Value, since: &str, one: bool) -> Result<Vec<FromStore>> {
    let mut out = vec![];
    let mut path = format!("orders?modifiedAfter={}&modifiedBefore={}", encode(since), encode(&now_utc()));
    for _ in 0..200 {
        let a = squarespace(k, "GET", &path, None, None)?;
        ensure!(a.ok(), "Squarespace didn't list your orders. {}", says(&a.json()));
        let v = a.json();
        out.extend(list(&v["result"]).filter_map(from_squarespace));
        let next = s(&v["pagination"]["nextPageCursor"]);
        if one || v["pagination"]["hasNextPage"] != true || next.is_empty() {
            break;
        }
        path = format!("orders?cursor={}", encode(&next));
    }
    Ok(out)
}

fn from_squarespace(o: &Value) -> Option<FromStore> {
    if o["testmode"] == true {
        return None;
    }
    let is = match (s(&o["fulfillmentStatus"]).as_str(), s(&o["paymentState"]).as_str()) {
        ("CANCELED", _) => Is::Cancelled,
        (_, "REFUNDED") => Is::Refunded,
        ("FULFILLED", _) => Is::Shipped,
        (_, "" | "PAID") => Is::Ready,
        _ => Is::Unpaid,
    };
    let a = &o["shippingAddress"];
    let lines: Vec<Line> = list(&o["lineItems"])
        .filter(|l| matches!(l["lineItemType"].as_str(), None | Some("PHYSICAL_PRODUCT" | "CUSTOM")))
        .map(|l| {
            let options = list(&l["variantOptions"]).map(|x| s(&x["value"])).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ");
            Line { ext: s(&l["id"]), sku: s(&l["sku"]), name: s(&l["productName"]), options, count: l["quantity"].as_i64().unwrap_or(1), price: cents(&l["unitPricePaid"]["value"]), image: s(&l["imageUrl"]), said: asked_for(list(&l["customizations"]).map(|x| (s(&x["label"]), s(&x["value"])))), ..Default::default() }
        })
        .collect();
    // No address means that the buyer picks it up.
    if is == Is::Ready && (lines.is_empty() || !a.is_object()) {
        return None;
    }
    Some(FromStore {
        ext: o["id"].as_str()?.into(),
        no: format!("#{}", o["orderNumber"].as_str().map(String::from).unwrap_or_else(|| o["orderNumber"].to_string())),
        mail: s(&o["customerEmail"]),
        to: Address { name: full_name(a), company: String::new(), street1: s(&a["address1"]), street2: s(&a["address2"]), city: s(&a["city"]), state: s(&a["state"]), zip: s(&a["postalCode"]), country: s(&a["countryCode"]), phone: s(&a["phone"]) },
        total: cents(&o["grandTotal"]["value"]),
        ship_paid: cents(&o["shippingTotal"]["value"]),
        placed: time(&[&o["createdOn"]]),
        service: s(&o["shippingLines"][0]["method"]),
        // Whatever the shop asks at the checkout.
        said: list(&o["formSubmission"]).filter(|f| !s(&f["value"]).is_empty()).map(|f| format!("{}: {}", s(&f["label"]), s(&f["value"]))).collect::<Vec<_>>().join("\n"),
        is,
        lines,
        ..Default::default()
    })
}

fn squarespace_tell(k: &Value, o: &Order, quiet: bool) -> Result<()> {
    let l = &o.label;
    let mut ship = json!({ "shipDate": now_utc(), "carrierName": l.carrier, "service": if l.service.is_empty() { "Standard" } else { &l.service }, "trackingNumber": l.tracking });
    if !page(l).is_empty() {
        ship["trackingUrl"] = page(l).into();
    }
    let a = squarespace(k, "POST", &format!("orders/{}/fulfillments", encode(&o.ext)), None, Some(json!({ "shouldSendNotification": !quiet, "shipments": [ship] })))?;
    // The first box of an order already marks all of it as sent.
    ensure!(a.ok() || part(o) && a.status == 409, "Squarespace didn't take the tracking number. {}", says(&a.json()));
    Ok(())
}

fn squarespace_listings(k: &Value) -> Result<Vec<Listing>> {
    let mut out = vec![];
    let mut path = "inventory".to_string();
    for _ in 0..400 {
        let a = squarespace(k, "GET", &path, None, None)?;
        ensure!(a.ok(), "Squarespace didn't list your products. {}", says(&a.json()));
        let v = a.json();
        out.extend(list(&v["inventory"]).map(|i| Listing { ext: s(&i["variantId"]), sku: s(&i["sku"]), title: s(&i["descriptor"]), there: if i["isUnlimited"] == true { None } else { i["quantity"].as_i64() }, ..Default::default() }));
        let next = s(&v["pagination"]["nextPageCursor"]);
        if v["pagination"]["hasNextPage"] != true || next.is_empty() {
            break;
        }
        path = format!("inventory?cursor={}", encode(&next));
    }
    Ok(out)
}

fn squarespace_put(k: &Value, l: &Listing) -> Result<()> {
    let a = squarespace(k, "POST", "inventory/adjustments", Some(&once()), Some(json!({ "setFiniteOperations": [{ "variantId": l.ext, "quantity": l.want }] })))?;
    ensure!(a.ok(), "Squarespace didn't take the count. {}", says(&a.json()));
    Ok(())
}

// Any other site, over the link that carts have for ShipStation

fn site_url(k: &Value, with: &[(&str, &str)]) -> String {
    let base = host("site", &s(&k["url"]));
    let q = with.iter().map(|(a, b)| format!("{a}={}", encode(b))).collect::<Vec<_>>().join("&");
    format!("{base}{}{q}", if base.contains('?') { "&" } else { "?" })
}

fn site_orders(k: &Value, since: &str, one: bool) -> Result<Vec<FromStore>> {
    let day = |t: &str| chrono::DateTime::parse_from_rfc3339(t).map(|t| t.to_utc().format("%m/%d/%Y %H:%M").to_string());
    let (from, to, pass) = (day(since)?, day(&now_utc())?, basic(&s(&k["id"]), &s(&k["secret"])));
    let mut out = vec![];
    for n in 1..=200 {
        let a = ask("your website", "GET", &site_url(k, &[("action", "export"), ("start_date", &from), ("end_date", &to), ("page", &n.to_string())]), &[("Authorization", &pass)], None)?;
        match a.status {
            401 | 403 => bail!("The website didn't take the name and password."),
            _ => ensure!(a.ok(), "The website didn't list the orders. It answered with {}.", a.status),
        }
        let text = a.text.trim_start_matches('\u{feff}').trim_start();
        let doc = roxmltree::Document::parse(text).ok().filter(|d| d.root_element().has_tag_name("Orders")).context("That page doesn't list orders the way ShipStation reads them. Check the address in the plugin of your cart.")?;
        out.extend(doc.root_element().children().filter(|x| x.has_tag_name("Order")).filter_map(from_site));
        let pages: i64 = doc.root_element().attribute("pages").and_then(|p| p.trim().parse().ok()).unwrap_or(1);
        if one || n >= pages {
            break;
        }
    }
    Ok(out)
}

fn from_site(o: roxmltree::Node) -> Option<FromStore> {
    let at = |n: roxmltree::Node, f: &str| n.children().find(|x| x.has_tag_name(f)).and_then(|x| x.text()).unwrap_or("").trim().to_string();
    let node = |n: roxmltree::Node<'_, '_>, f: &str| n.children().find(|x| x.has_tag_name(f)).map(|x| x.id());
    let doc = o.document();
    let go = |n: Option<roxmltree::NodeId>| n.and_then(|n| doc.get_node(n));
    let buyer = go(node(o, "Customer"));
    let to = buyer.and_then(|b| go(node(b, "ShipTo")));
    let bill = buyer.and_then(|b| go(node(b, "BillTo")));
    let get = |f: &str| to.map(|t| at(t, f)).unwrap_or_default();
    let cash = |t: String| cents(&t.into());
    let lines: Vec<Line> = go(node(o, "Items"))
        .into_iter()
        .flat_map(|i| i.children().filter(|x| x.has_tag_name("Item")).collect::<Vec<_>>())
        // Discounts come as items too.
        .filter(|i| !at(*i, "Adjustment").eq_ignore_ascii_case("true"))
        .map(|i| {
            let options = go(node(i, "Options")).map(|x| x.children().filter(|y| y.has_tag_name("Option")).map(|y| at(y, "Value")).filter(|v| !v.is_empty()).collect::<Vec<_>>().join(", ")).unwrap_or_default();
            Line { ext: at(i, "LineItemID"), sku: at(i, "SKU"), name: at(i, "Name"), options, count: at(i, "Quantity").parse::<f64>().unwrap_or(1.0).round() as i64, price: cash(at(i, "UnitPrice")), image: at(i, "ImageUrl"), ..Default::default() }
        })
        .filter(|l| l.count > 0)
        .collect();
    let (id, no) = (at(o, "OrderID"), at(o, "OrderNumber"));
    let ext = if no.is_empty() { id } else { no.clone() };
    if ext.is_empty() {
        return None;
    }
    let is = state(&at(o, "OrderStatus"));
    if lines.is_empty() && is == Is::Ready {
        return None;
    }
    Some(FromStore {
        ext,
        no: if no.starts_with('#') || !no.starts_with(|c: char| c.is_ascii_digit()) { no } else { format!("#{no}") },
        mail: bill.map(|b| at(b, "Email")).unwrap_or_default(),
        to: Address { name: get("Name"), company: get("Company"), street1: get("Address1"), street2: get("Address2"), city: get("City"), state: get("State"), zip: get("PostalCode"), country: get("Country"), phone: get("Phone") },
        total: cash(at(o, "OrderTotal")),
        ship_paid: cash(at(o, "ShippingAmount")),
        placed: day(&at(o, "OrderDate")),
        service: at(o, "ShippingMethod"),
        said: at(o, "CustomerNotes"),
        gift: at(o, "GiftMessage"),
        is,
        lines,
        ..Default::default()
    })
}

/// Every cart has its own words for how far an order is.
fn state(word: &str) -> Is {
    let w = word.to_lowercase().replace(['-', '_', ' '], "");
    let has = |l: &[&str]| l.iter().any(|x| w.contains(x));
    match () {
        _ if has(&["cancel", "void", "declined", "fraud"]) => Is::Cancelled,
        _ if has(&["refund"]) && !has(&["partial"]) => Is::Refunded,
        _ if has(&["unpaid", "awaitingpayment", "pendingpayment", "hold", "failed"]) || w == "pending" => Is::Unpaid,
        _ if has(&["unshipped", "unfulfilled", "awaiting", "partial", "toship", "readyto"]) => Is::Ready,
        _ if has(&["shipped", "complete", "delivered", "fulfilled", "closed"]) => Is::Shipped,
        _ => Is::Ready,
    }
}

/// "12/29/2026 5:07 PM" and "12/29/2026 17:07" are both allowed, in UTC.
fn day(t: &str) -> String {
    ["%m/%d/%Y %H:%M", "%m/%d/%Y %I:%M %p", "%m/%d/%Y %H:%M:%S", "%m/%d/%Y %I:%M:%S %p", "%Y-%m-%dT%H:%M:%S", "%Y-%m-%d %H:%M:%S"]
        .iter()
        .find_map(|f| chrono::NaiveDateTime::parse_from_str(t.trim().trim_end_matches('Z'), f).ok())
        .map_or_else(now_utc, |t| t.format("%Y-%m-%dT%H:%M:%SZ").to_string())
}

fn site_tell(k: &Value, o: &Order, quiet: bool) -> Result<()> {
    let l = &o.label;
    let x = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let now = chrono::Utc::now();
    let items: String = o.lines.iter().map(|i| format!("<Item><SKU>{}</SKU><Name>{}</Name><Quantity>{}</Quantity><LineItemID>{}</LineItemID></Item>", x(&i.sku), x(&i.name), i.count, x(&i.ext))).collect();
    let body = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?><ShipNotice><OrderNumber>{}</OrderNumber><NotifyCustomer>{}</NotifyCustomer><LabelCreateDate>{}</LabelCreateDate><ShipDate>{}</ShipDate><Carrier>{}</Carrier><Service>{}</Service><TrackingNumber>{}</TrackingNumber><Items>{items}</Items></ShipNotice>",
        x(&o.ext), !quiet, now.format("%m/%d/%Y %H:%M"), now.format("%m/%d/%Y"), x(&l.carrier), x(&l.service), x(&l.tracking)
    );
    let url = site_url(k, &[("action", "shipnotify"), ("order_number", &o.ext), ("carrier", &code(&l.carrier)), ("service", &l.service), ("tracking_number", &l.tracking)]);
    let a = ask("your website", "POST", &url, &[("Authorization", &basic(&s(&k["id"]), &s(&k["secret"])))], Some(&Body::Xml(body)))?;
    ensure!(a.ok(), "The website didn't take the tracking number. It answered with {}.", a.status);
    Ok(())
}

/// The short names that carts know carriers by.
fn code(carrier: &str) -> String {
    match carrier {
        "FedEx" => "fedex".into(),
        c if c.starts_with("DHL") => "dhl".into(),
        c => c.to_lowercase().replace(' ', "_"),
    }
}

/// The first of these that is a time, in UTC and to the second.
pub fn time(all: &[&Value]) -> String {
    all.iter()
        .map(|v| s(v))
        .find_map(|t| {
            let t = if t.ends_with('Z') || t.len() > 19 { t } else { format!("{t}Z") };
            chrono::DateTime::parse_from_rfc3339(&t).or_else(|_| chrono::DateTime::parse_from_rfc2822(&t)).ok()
        })
        .map_or_else(now_utc, |t| t.to_utc().format("%Y-%m-%dT%H:%M:%SZ").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_cleaned() {
        for (typed, want) in [("myshop.com", "https://myshop.com"), (" http://www.myshop.com/ ", "https://www.myshop.com"), ("https://a.com/shop/", "https://a.com/shop")] {
            assert_eq!(address(typed).unwrap(), want);
        }
        for bad in ["", "my shop.com", "localhost", "https://me:pw@a.com"] {
            assert!(address(bad).is_err(), "{bad}");
        }
        assert_eq!(wix_site("https://manage.wix.com/dashboard/ab-12/home?x=1"), "ab-12");
        assert_eq!(wix_site("ab-12"), "ab-12");
    }

    #[test]
    fn every_way_to_ask_wordpress() {
        let mut k = json!({ "url": "https://a.com", "id": "ck_1", "secret": "cs_1" });
        assert_eq!(woo_url(&k, "orders", &[("page", "1")]), "https://a.com/wp-json/wc/v3/orders?page=1");
        assert_eq!(woo_url(&k, "orders/5", &[]), "https://a.com/wp-json/wc/v3/orders/5");
        (k["plain"], k["loose"]) = (true.into(), true.into());
        assert_eq!(woo_url(&k, "orders", &[]), "https://a.com/?rest_route=/wc/v3/orders&consumer_key=ck_1&consumer_secret=cs_1");
        assert_eq!(site_url(&json!({ "url": "https://a.com/x.php?shop=2" }), &[("action", "export")]), "https://a.com/x.php?shop=2&action=export");
    }

    #[test]
    fn only_asks_for_what_is_there() {
        let f = |l: &[(&str, &str)]| l.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<HashMap<_, _>>();
        let k: Kinds = [("Order", f(&[("id", "ID"), ("totals", "Totals"), ("odd", "String"), ("empty", "Empty")])), ("Totals", f(&[("total", "Money")])), ("Money", f(&[("value", "Int")])), ("Empty", f(&[("other", "Int")]))].map(|(a, b)| (a.to_string(), b)).into();
        assert_eq!(only("id number totals{total{value code}} odd{x} empty{y} gone{z}", &k, "Order"), "id totals{total{value}} odd");
        // Without a list of what is there, all of it is asked for, except what the guide leaves open.
        let all = only(ASKS, &Kinds::new(), "Order");
        assert!(!all.contains("selectedOptions") && !all.contains("shippingTotal") && all.contains("totals{total{value}}") && all.contains("details{sku productAssetUrl}") && all.matches('{').count() == all.matches('}').count(), "{all}");
    }

    #[test]
    fn words_and_times_of_any_cart() {
        for (w, is) in [("Paid", Is::Ready), ("awaiting_shipment", Is::Ready), ("Unshipped", Is::Ready), ("Partially Shipped", Is::Ready), ("processing", Is::Ready), ("Shipped", Is::Shipped), ("complete", Is::Shipped), ("Pending", Is::Unpaid), ("awaiting payment", Is::Unpaid), ("On-Hold", Is::Unpaid), ("cancelled", Is::Cancelled), ("Refunded", Is::Refunded)] {
            assert_eq!(state(w), is, "{w}");
        }
        assert_eq!(day("12/29/2026 5:07 PM"), "2026-12-29T17:07:00Z");
        assert_eq!(day("12/29/2026 17:07"), "2026-12-29T17:07:00Z");
        assert_eq!(time(&[&Value::Null, &json!("2026-12-29T17:07:09")]), "2026-12-29T17:07:09Z");
        assert_eq!(time(&[&json!("2026-12-29T17:07:09.123-05:00")]), "2026-12-29T22:07:09Z");
    }

    #[test]
    fn knows_what_a_site_is_made_with() {
        for (page, want) in [("<script src=https://static.parastorage.com/a.js>", "wix"), ("<img src=//img1.wsimg.com/isteam/ip/1.jpg>", "godaddy"), ("<link href=/wp-content/themes/a.css>", "woo"), ("static1.squarespace.com", "squarespace"), ("cdn.shopify.com/s", "shopify"), ("<h1>Hi</h1>", "site")] {
            assert_eq!(made_with(page), want);
        }
    }

    #[test]
    fn what_was_typed_in_for_one_part() {
        let wix = json!({ "id": "a", "number": "1", "status": "APPROVED", "paymentStatus": "PAID", "lineItems": [{ "id": "1", "quantity": 1, "catalogReference": { "options": { "customTextFields": { "Name on it": "Kim" } } },
            "descriptionLines": [{ "name": { "original": "Size" }, "plainText": { "original": "Small" } }, { "name": { "original": "Name on it" }, "plainText": { "original": "Kim" } }] }] });
        let l = from_wix(&wix).unwrap().lines.remove(0);
        assert_eq!((l.options.as_str(), l.said.as_str()), ("Small", "Name on it: Kim"));
        let square = json!({ "id": "b", "orderNumber": "2", "paymentState": "PAID", "shippingAddress": { "address1": "1 Example St" }, "lineItems": [{ "id": "1", "quantity": 1, "variantOptions": [{ "optionName": "Size", "value": "Large" }], "customizations": [{ "label": "Name on it:", "value": "Kim" }] }] });
        let l = from_squarespace(&square).unwrap().lines.remove(0);
        assert_eq!((l.options.as_str(), l.said.as_str()), ("Large", "Name on it: Kim"));
    }

    #[test]
    fn what_was_paid_for_shipping() {
        let thing = json!([{ "id": "1", "quantity": 1 }]);
        let mut wix = json!({ "id": "a", "number": "1", "status": "APPROVED", "paymentStatus": "PAID", "lineItems": thing, "priceSummary": { "total": { "amount": "29.88" }, "shipping": { "amount": "9.88" } } });
        assert_eq!(from_wix(&wix).unwrap().ship_paid, 988);
        // A coupon took it off.
        wix["shippingInfo"] = json!({ "cost": { "totalPriceBeforeTax": { "amount": "0" } } });
        assert_eq!(from_wix(&wix).unwrap().ship_paid, 0);
        let godaddy = json!({ "id": "a", "number": "1", "paidAt": "2026-12-29T10:00:00Z", "lineItems": thing, "totals": { "total": { "value": 2988 }, "shippingTotal": { "value": 988 } } });
        let woo = json!({ "id": 7, "status": "processing", "total": "29.88", "shipping_total": "9.88", "line_items": [{ "id": 1, "quantity": 1 }] });
        let square = json!({ "id": "a", "orderNumber": "1", "fulfillmentStatus": "PENDING", "shippingAddress": {}, "lineItems": thing, "grandTotal": { "value": "29.88" }, "shippingTotal": { "value": "9.88" } });
        let site = roxmltree::Document::parse("<Order><OrderNumber>1</OrderNumber><OrderStatus>paid</OrderStatus><OrderTotal>29.88</OrderTotal><ShippingAmount>9.88</ShippingAmount><Items><Item><SKU>A</SKU><Quantity>1</Quantity></Item></Items></Order>").unwrap();
        for (what, o) in [("godaddy", from_godaddy(&godaddy)), ("woo", from_woo(&woo, &Value::Null)), ("squarespace", from_squarespace(&square)), ("site", from_site(site.root_element()))] {
            let o = o.expect(what);
            assert_eq!((o.total, o.ship_paid), (2988, 988), "{what}");
        }
    }

    #[test]
    fn what_was_paid_back_is_not_packed() {
        let o = json!({ "id": 7, "number": "7", "status": "processing", "date_created_gmt": "2026-12-29T10:00:00", "total": "20", "billing": { "first_name": "A", "address_1": "1 A St" }, "shipping": { "address_1": "" },
            "line_items": [{ "id": 1, "name": "Pump", "quantity": 1, "price": 10 }, { "id": 2, "name": "Hose", "quantity": 3, "price": 5 }], "shipping_lines": [] });
        let back = json!([{ "line_items": [{ "quantity": -1, "meta_data": [{ "key": "_refunded_item_id", "value": "1" }] }, { "quantity": -1, "meta_data": [{ "key": "_refunded_item_id", "value": "2" }] }] }]);
        let got = from_woo(&o, &back).unwrap();
        assert_eq!((got.lines.len(), got.lines[0].count, got.to.street1.as_str()), (1, 2, "1 A St"));
        // Picked up at the shop
        let mut p = o.clone();
        p["shipping_lines"] = json!([{ "method_id": "local_pickup" }]);
        assert!(from_woo(&p, &Value::Null).is_none());
    }
}
