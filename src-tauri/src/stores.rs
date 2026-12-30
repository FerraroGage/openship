//! Shopify, Walmart and Amazon: what is on order there, and telling them that it has shipped.
//! eBay has its own file, because it also takes listings.
//!
//! Every store lets an app in with keys that belong to the seller, so nothing is built in here.

use crate::{etsy, sites};
use crate::orders::{Address, FromStore, Is, Line, Order};
use crate::stock::Listing;
use crate::web::{ask, basic, cents, cut, encode, host, keys, Body};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const ALL: [(&str, &str); 12] = [("shopify", "Shopify"), ("ebay", "eBay"), ("walmart", "Walmart"), ("amazon", "Amazon"), ("etsy", "Etsy"), sites::ALL[0], sites::ALL[1], sites::ALL[2], sites::ALL[3], sites::ALL[4], sites::ALL[5], sites::ALL[6]];

pub fn name(store: &str) -> &str {
    ALL.iter().find(|s| s.0 == store).map_or(match store { "sample" => "Sample", "past" => "ShipStation", _ => "File" }, |s| s.1)
}

/// The passes that stores hand out, which last from 15 minutes to a day.
#[derive(Default)]
pub struct Passes(Mutex<HashMap<String, (String, Instant)>>);

/// What people wrote, from the places where a store keeps it. The same words twice are there once.
pub fn wrote<'a>(all: impl IntoIterator<Item = &'a Value>) -> String {
    let mut out: Vec<String> = vec![];
    for t in all.into_iter().map(|v| s(v).trim().chars().take(1000).collect::<String>()) {
        if !t.is_empty() && !out.contains(&t) {
            out.push(t);
        }
    }
    out.join("\n")
}

/// What a buyer filled in for one part, each with what it was for. The same length limit as for everything they write.
pub fn asked_for(all: impl Iterator<Item = (String, String)>) -> String {
    let all: Vec<Value> = all.filter(|(_, v)| !v.trim().is_empty()).map(|(k, v)| Value::String(if k.trim().is_empty() { v } else { format!("{}: {v}", k.trim().trim_end_matches(':')) })).collect();
    wrote(&all)
}

pub fn s(v: &Value) -> String {
    v.as_str().unwrap_or("").trim().to_string()
}
pub fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

/// "my-shop", "my-shop.myshopify.com" and the address of its admin page all mean the same shop.
fn shop(typed: &str) -> Result<String> {
    let t = typed.trim().to_lowercase();
    let t = t.trim_start_matches("https://").trim_start_matches("http://");
    let t = t.strip_prefix("admin.shopify.com/store/").unwrap_or(t);
    let t = t.split(['/', '?']).next().unwrap_or("").trim_end_matches(".myshopify.com");
    if t.is_empty() || !t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        bail!("Type the shop's myshopify.com name. It's in the address of your Shopify admin page.");
    }
    Ok(t.into())
}

fn shopify_base(k: &Value) -> String {
    host("shopify", &format!("https://{}.myshopify.com", s(&k["shop"])))
}

impl Passes {
    pub fn forget(&self, store: &str) {
        self.0.lock().unwrap().remove(store);
        if store == "etsy" {
            etsy::forget();
        }
    }

    fn get(&self, store: &str, k: &Value) -> Result<String> {
        if let Some((p, _)) = self.0.lock().unwrap().get(store).filter(|p| p.1 > Instant::now()) {
            return Ok(p.clone());
        }
        let (id, secret) = (s(&k["id"]), s(&k["secret"]));
        let grant = ("grant_type", "client_credentials".to_string());
        let a = match store {
            "shopify" => ask("Shopify", "POST", &format!("{}/admin/oauth/access_token", shopify_base(k)), &[], Some(&Body::Form(vec![grant, ("client_id", id), ("client_secret", secret)])))?,
            "walmart" => ask("Walmart", "POST", &format!("{}/v3/token", host("walmart", "https://marketplace.walmartapis.com")), &[("Authorization", &basic(&id, &secret)), ("WM_SVC.NAME", "Walmart Marketplace"), ("WM_QOS.CORRELATION_ID", &once())], Some(&Body::Form(vec![grant])))?,
            "amazon" => ask("Amazon", "POST", &format!("{}/auth/o2/token", host("amazon", "https://api.amazon.com")), &[], Some(&Body::Form(vec![("grant_type", "refresh_token".into()), ("refresh_token", s(&k["refresh"])), ("client_id", id), ("client_secret", secret)])))?,
            _ => bail!("No such store."),
        };
        let v = a.json();
        let pass = s(&v["access_token"]);
        if !a.ok() || pass.is_empty() {
            let why = a.text.clone();
            bail!("{}", match store {
                "shopify" if why.contains("app_not_installed") => "The app isn't installed on that shop yet. Open it in Shopify's Dev Dashboard and press Install app.".to_string(),
                "shopify" if why.contains("shop_not_permitted") => "Shopify says that this app and this shop belong to different accounts. Make the app while signed in as the shop's owner.".into(),
                "shopify" if a.status == 404 => "There is no shop with that name.".into(),
                "shopify" if (300..400).contains(&a.status) => "Use the shop's myshopify.com name, not its own web address.".into(),
                _ if (400..500).contains(&a.status) => format!("{} doesn't accept those keys. Copy them again.", name(store)),
                _ => format!("{} isn't answering right now. Try again in a few minutes.", name(store)),
            });
        }
        let lasts = v["expires_in"].as_u64().unwrap_or(900).saturating_sub(60);
        self.0.lock().unwrap().insert(store.into(), (pass.clone(), Instant::now() + Duration::from_secs(lasts)));
        Ok(pass)
    }

    /// Checks the keys by using them, and keeps them if they work.
    pub fn link(&self, store: &str, typed: &HashMap<String, String>) -> Result<()> {
        if sites::is(store) {
            return keys::put(store, &sites::link(store, typed)?);
        }
        let get = |k: &str| typed.get(k).map(|v| v.trim().to_string()).unwrap_or_default();
        let mut k = json!({ "id": get("id"), "secret": get("secret") });
        match store {
            "shopify" => k["shop"] = shop(&get("shop"))?.into(),
            "amazon" => k["refresh"] = get("refresh").into(),
            "walmart" => {}
            _ => bail!("No such store."),
        }
        if k.as_object().unwrap().values().any(|v| v == "") {
            bail!("Fill in every box.");
        }
        self.forget(store);
        self.get(store, &k)?;
        // A pass alone doesn't show that orders may be read.
        if let Err(e) = self.orders_with(store, &k, &ago(1), true) {
            self.forget(store);
            return Err(e);
        }
        // Only the counts need it, so it may stay empty.
        if store == "amazon" {
            k["seller"] = get("seller").into();
        }
        keys::put(store, &k)
    }

    pub fn orders(&self, store: &str, since: &str) -> Result<Vec<FromStore>> {
        let k = keys::get(store)?.with_context(|| format!("Connect {} first.", name(store)))?;
        self.orders_with(store, &k, since, false)
    }

    fn orders_with(&self, store: &str, k: &Value, since: &str, one: bool) -> Result<Vec<FromStore>> {
        match store {
            x if sites::is(x) => sites::orders(x, k, since, one),
            "etsy" => etsy::orders(since),
            "shopify" => self.shopify(k, since, one),
            "walmart" => self.walmart(k, since, one),
            "amazon" => self.amazon(k, since, one),
            _ => bail!("No such store."),
        }
    }

    pub fn graph(&self, k: &Value, query: &str, with: Value) -> Result<Value> {
        let pass = self.get("shopify", k)?;
        let url = format!("{}/admin/api/2026-10/graphql.json", shopify_base(k));
        for n in 0.. {
            let a = ask("Shopify", "POST", &url, &[("X-Shopify-Access-Token", &pass)], Some(&Body::Json(json!({ "query": query, "variables": with }))))?;
            let v = a.json();
            let says = list(&v["errors"]).map(|e| s(&e["message"])).next().unwrap_or_default();
            if says == "Throttled" && n < 4 {
                std::thread::sleep(Duration::from_secs(2));
                continue;
            }
            if says.contains("ccess denied") || a.status == 403 {
                bail!("Shopify didn't let the app read orders. Give it the permissions in the steps, release that version, and install it again.");
            }
            if a.status == 401 {
                self.forget("shopify");
            }
            if !a.ok() || !says.is_empty() {
                bail!("Shopify didn't answer as expected. {}", cut(&says));
            }
            return Ok(v["data"].clone());
        }
        unreachable!()
    }

    fn shopify(&self, k: &Value, since: &str, one: bool) -> Result<Vec<FromStore>> {
        const Q: &str = "query($n:Int!,$after:String,$q:String!){orders(first:$n,after:$after,query:$q,sortKey:UPDATED_AT){pageInfo{hasNextPage endCursor} nodes{id name createdAt cancelledAt displayFinancialStatus displayFulfillmentStatus totalPriceSet{shopMoney{amount}} EMAIL note shippingLine{title discountedPriceSet{shopMoney{amount}}} shippingAddress{name company address1 address2 city provinceCode zip countryCodeV2 phone} lineItems(first:20){nodes{id title variantTitle sku PICTURE customAttributes{key value} currentQuantity requiresShipping originalUnitPriceSet{shopMoney{amount}}}}}}}";
        let (mut out, mut after) = (vec![], Value::Null);
        // A shop that keeps its pictures or its buyers' emails from the app still gives its orders.
        let asks = [("image{url} ", "email "), ("image{url} ", ""), ("", "")].map(|(p, e)| Q.replace("PICTURE ", p).replace("EMAIL ", e));
        let mut asked = 0;
        for _ in 0..100 {
            let with = json!({ "n": if one { 1 } else { 20 }, "after": after, "q": format!("updated_at:>='{since}'") });
            let v = match self.graph(k, &asks[asked], with.clone()) {
                Err(e) if asked == 0 => {
                    let (n, v) = (1..asks.len()).find_map(|n| Some((n, self.graph(k, &asks[n], with.clone()).ok()?))).ok_or(e)?;
                    asked = n;
                    v
                }
                v => v?,
            };
            out.extend(list(&v["orders"]["nodes"]).filter_map(from_shopify));
            after = v["orders"]["pageInfo"]["endCursor"].clone();
            if one || v["orders"]["pageInfo"]["hasNextPage"] != true {
                break;
            }
        }
        Ok(out)
    }

    fn walmart_ask(&self, k: &Value, how: &str, path: &str, body: Option<Value>) -> Result<crate::web::Answer> {
        let pass = self.get("walmart", k)?;
        let url = format!("{}{path}", host("walmart", "https://marketplace.walmartapis.com"));
        ask("Walmart", how, &url, &[("WM_SEC.ACCESS_TOKEN", &pass), ("WM_SVC.NAME", "Walmart Marketplace"), ("WM_QOS.CORRELATION_ID", &once()), ("WM_GLOBAL_VERSION", "3.1"), ("WM_MARKET", "us")], body.map(Body::Json).as_ref())
    }

    fn walmart(&self, k: &Value, since: &str, one: bool) -> Result<Vec<FromStore>> {
        let mut out = vec![];
        let mut path = format!("/v3/orders?limit={}&createdStartDate={}&shipNodeType=SellerFulfilled", if one { 1 } else { 100 }, encode(since));
        for _ in 0..100 {
            let a = self.walmart_ask(k, "GET", &path, None)?;
            // Walmart answers "not found" when there are no orders at all.
            if a.status == 404 {
                break;
            }
            if !a.ok() {
                bail!("Walmart didn't list your orders. {}", walmart_reason(&a.json()));
            }
            let v = a.json();
            out.extend(list(&v["list"]["elements"]["order"]).filter_map(from_walmart));
            match v["list"]["meta"]["nextCursor"].as_str().filter(|c| c.starts_with('?') && !one) {
                Some(c) => path = format!("/v3/orders{c}"),
                None => break,
            }
        }
        Ok(out)
    }

    fn amazon_ask(&self, k: &Value, how: &str, path: &str, body: Option<Value>) -> Result<crate::web::Answer> {
        let pass = self.get("amazon", k)?;
        ask("Amazon", how, &format!("{}{path}", host("amazon", "https://sellingpartnerapi-na.amazon.com")), &[("x-amz-access-token", &pass)], body.map(Body::Json).as_ref())
    }

    /// The main picture in Amazon's catalog, by the product's Amazon number.
    pub fn amazon_picture(&self, k: &Value, asin: &str) -> Result<String> {
        let a = self.amazon_ask(k, "GET", &format!("/catalog/2022-04-01/items/{}?marketplaceIds={AMAZON_US}&includedData=images", encode(asin)), None)?;
        if !a.ok() {
            bail!("Amazon didn't give that picture.");
        }
        let v = a.json();
        let all: Vec<&Value> = list(&v["images"]).flat_map(|m| list(&m["images"])).collect();
        Ok(all.iter().find(|i| i["variant"] == "MAIN").or(all.first()).map(|i| s(&i["link"])).unwrap_or_default())
    }

    fn amazon(&self, k: &Value, since: &str, one: bool) -> Result<Vec<FromStore>> {
        let mut out = vec![];
        let mut next = String::new();
        for _ in 0..50 {
            let more = if next.is_empty() { String::new() } else { format!("&paginationToken={}", encode(&next)) };
            let a = self.amazon_ask(k, "GET", &format!("/orders/2026-01-01/orders?marketplaceIds={AMAZON_US}&lastUpdatedAfter={}&fulfilledBy=MERCHANT&includedData=RECIPIENT,FULFILLMENT,PROCEEDS&maxResultsPerPage={}{more}", encode(since), if one { 1 } else { 100 }), None)?;
            if a.status == 403 {
                bail!("Amazon didn't let the app read orders. The app needs the order and shipping roles, and Amazon has to approve them.");
            }
            if a.status == 429 {
                // Amazon allows about one of these every three minutes. What is here is kept, and the rest comes next time.
                if out.is_empty() {
                    bail!("Amazon wants a few minutes between checks. It will be tried again.");
                }
                break;
            }
            if !a.ok() {
                bail!("Amazon didn't list your orders. {}", list(&a.json()["errors"]).map(|e| cut(&s(&e["message"]))).next().unwrap_or_default());
            }
            let v = a.json();
            out.extend(list(&v["orders"]).filter_map(from_amazon));
            next = s(&v["pagination"]["nextToken"]);
            if one || next.is_empty() {
                break;
            }
        }
        Ok(out)
    }

    /// What the store has for sale, and how many of each it shows.
    pub fn listings(&self, store: &str) -> Result<Vec<Listing>> {
        let k = keys::get(store)?.with_context(|| format!("Connect {} first.", name(store)))?;
        let mut out = vec![];
        match store {
            "shopify" => {
                const Q: &str = "query($after:String){productVariants(first:50,after:$after){pageInfo{hasNextPage endCursor} nodes{id title sku product{title status} inventoryItem{id tracked inventoryLevels(first:5){nodes{location{id} quantities(names:[\"available\"]){quantity}}}}}}}";
                let mut after = Value::Null;
                for _ in 0..200 {
                    let v = self.graph(&k, Q, json!({ "after": after })).map_err(may_count)?;
                    let v = &v["productVariants"];
                    out.extend(list(&v["nodes"]).filter_map(listed_shopify));
                    after = v["pageInfo"]["endCursor"].clone();
                    if v["pageInfo"]["hasNextPage"] != true {
                        break;
                    }
                }
            }
            "walmart" => {
                let page = |path: String, what: &str| -> Result<Value> {
                    let a = self.walmart_ask(&k, "GET", &path, None)?;
                    match a.status {
                        404 => Ok(Value::Null),
                        _ if a.ok() => Ok(a.json()),
                        _ => bail!("Walmart didn't list {what}. {}", walmart_reason(&a.json())),
                    }
                };
                let mut names = HashMap::new();
                let mut at = "*".to_string();
                for _ in 0..200 {
                    let v = page(format!("/v3/items?limit=200&nextCursor={}", encode(&at)), "your items")?;
                    names.extend(list(&v["ItemResponse"]).map(|i| (s(&i["sku"]), s(&i["productName"]))));
                    at = s(&v["nextCursor"]);
                    if at.is_empty() {
                        break;
                    }
                }
                let mut at = String::new();
                for _ in 0..1000 {
                    let more = if at.is_empty() { String::new() } else { format!("&nextCursor={}", encode(&at)) };
                    let v = page(format!("/v3/inventories?limit=50{more}"), "your counts")?;
                    out.extend(list(&v["elements"]["inventories"]).filter_map(|i| listed_walmart(i, &names)));
                    at = s(&v["meta"]["nextCursor"]);
                    if at.is_empty() {
                        break;
                    }
                }
            }
            "amazon" => {
                let me = s(&k["seller"]);
                if me.is_empty() {
                    bail!("Amazon needs your Merchant Token for this. Disconnect Amazon and connect it again with the token.");
                }
                let mut at = String::new();
                for _ in 0..500 {
                    let more = if at.is_empty() { String::new() } else { format!("&pageToken={}", encode(&at)) };
                    let a = self.amazon_ask(&k, "GET", &format!("/listings/2021-08-01/items/{}?marketplaceIds={AMAZON_US}&includedData=summaries,fulfillmentAvailability&pageSize=20{more}", encode(&me)), None)?;
                    if a.status == 429 {
                        std::thread::sleep(Duration::from_secs(2));
                        continue;
                    }
                    if a.status == 403 {
                        bail!("Amazon didn't let the app see your listings. The app needs the Product Listing role, and Amazon has to approve it.");
                    }
                    if !a.ok() {
                        bail!("Amazon didn't list what you sell. {}", amazon_reason(&a.json()));
                    }
                    let v = a.json();
                    out.extend(list(&v["items"]).filter_map(listed_amazon));
                    at = s(&v["pagination"]["nextToken"]);
                    if at.is_empty() {
                        break;
                    }
                }
            }
            x if sites::is(x) => out = sites::listings(x, &k)?,
            "etsy" => out = etsy::listings()?,
            _ => bail!("No such store."),
        }
        out.iter_mut().for_each(|l| l.store = store.into());
        Ok(out)
    }

    /// Makes a listing show `want` as left.
    pub fn put(&self, store: &str, l: &Listing) -> Result<()> {
        let k = keys::get(store)?.with_context(|| format!("Connect {} first.", name(store)))?;
        if l.more == MANY {
            bail!("{} keeps this one in more than one place. Change it there.", name(store));
        }
        match store {
            x if sites::is(x) => sites::put(x, &k, l),
            "etsy" => etsy::put(l),
            "shopify" => {
                let (item, place) = l.more.split_once(' ').context("Look at the store again first.")?;
                let v = self.graph(
                    &k,
                    "mutation($i:InventorySetQuantitiesInput!,$k:String!){inventorySetQuantities(input:$i) @idempotent(key:$k){userErrors{code message}}}",
                    json!({ "k": once(), "i": { "name": "available", "reason": "correction", "quantities": [{ "inventoryItemId": item, "locationId": place, "quantity": l.want, "changeFromQuantity": l.there }] } }),
                ).map_err(may_count)?;
                let no = list(&v["inventorySetQuantities"]["userErrors"]).next().cloned();
                match no {
                    Some(e) if e["code"] == "CHANGE_FROM_QUANTITY_STALE" => bail!("The count changed in Shopify meanwhile. It will be tried again."),
                    Some(e) => bail!("Shopify said: {}", cut(&s(&e["message"]))),
                    None => Ok(()),
                }
            }
            "walmart" => {
                let a = self.walmart_ask(&k, "PUT", &format!("/v3/inventory?sku={}", encode(&l.sku)), Some(json!({ "sku": l.sku, "quantity": { "unit": "EACH", "amount": l.want } })))?;
                if !a.ok() {
                    bail!("Walmart didn't take the count. {}", walmart_reason(&a.json()));
                }
                Ok(())
            }
            "amazon" => {
                let body = json!({ "productType": "PRODUCT", "patches": [{ "op": "replace", "path": "/attributes/fulfillment_availability", "value": [{ "fulfillment_channel_code": "DEFAULT", "quantity": l.want }] }] });
                let a = self.amazon_ask(&k, "PATCH", &format!("/listings/2021-08-01/items/{}/{}?marketplaceIds={AMAZON_US}", encode(&s(&k["seller"])), encode(&l.sku)), Some(body))?;
                let v = a.json();
                if a.status == 429 {
                    bail!("Amazon wants a moment between changes. It will be tried again.");
                }
                if !a.ok() || v["status"] == "INVALID" {
                    bail!("Amazon didn't take the count. {}", amazon_reason(&v));
                }
                Ok(())
            }
            _ => bail!("No such store."),
        }
    }

    /// Gives the store the tracking number, which marks the order as shipped there.
    pub fn tell(&self, o: &Order, quiet: bool) -> Result<()> {
        let k = keys::get(&o.store)?.with_context(|| format!("Connect {} first.", name(&o.store)))?;
        let l = &o.label;
        match o.store.as_str() {
            x if sites::is(x) => sites::tell(x, &k, o, quiet),
            "etsy" => etsy::tell(o),
            "shopify" => {
                let v = self.graph(&k, "query($id:ID!){order(id:$id){fulfillmentOrders(first:20){nodes{id status lineItems(first:100){nodes{id remainingQuantity lineItem{id}}}}}}}", json!({ "id": o.ext }))?;
                let open: Vec<Value> = list(&v["order"]["fulfillmentOrders"]["nodes"]).filter(|f| matches!(f["status"].as_str(), Some("OPEN" | "IN_PROGRESS"))).filter_map(|f| in_this_box(o, f)).collect();
                if open.is_empty() {
                    return Ok(());
                }
                let v = self.graph(
                    &k,
                    "mutation($f:FulfillmentInput!){fulfillmentCreate(fulfillment:$f){fulfillment{id} userErrors{message}}}",
                    json!({ "f": { "lineItemsByFulfillmentOrder": open, "notifyCustomer": !quiet, "trackingInfo": { "company": l.carrier, "number": l.tracking } } }),
                )?;
                let says = list(&v["fulfillmentCreate"]["userErrors"]).map(|e| s(&e["message"])).next();
                if let Some(e) = says {
                    bail!("Shopify said: {}", cut(&e));
                }
                Ok(())
            }
            "walmart" => {
                let id = encode(&o.ext);
                // An order has to be acknowledged before it can ship. Doing it twice does no harm.
                let _ = self.walmart_ask(&k, "POST", &format!("/v3/orders/{id}/acknowledge"), Some(json!({})))?;
                let a = self.walmart_ask(&k, "POST", &format!("/v3/orders/{id}/shipping"), Some(walmart_shipped(o)))?;
                if !a.ok() {
                    bail!("Walmart didn't take the tracking number. {}", walmart_reason(&a.json()));
                }
                Ok(())
            }
            "amazon" => {
                let items: Vec<Value> = o.lines.iter().map(|l| json!({ "orderItemId": l.ext, "quantity": l.count })).collect();
                let body = json!({ "marketplaceId": AMAZON_US, "packageDetail": { "packageReferenceId": if o.piece_of == 0 { "1".into() } else { o.id.to_string() }, "carrierCode": l.carrier, "shippingMethod": l.service, "trackingNumber": l.tracking, "shipDate": now_utc(), "orderItems": items } });
                let a = self.amazon_ask(&k, "POST", &format!("/orders/v0/orders/{}/shipmentConfirmation", encode(&o.ext)), Some(body))?;
                if !a.ok() {
                    bail!("Amazon didn't take the tracking number. {}", list(&a.json()["errors"]).map(|e| cut(&s(&e["message"]))).next().unwrap_or_default());
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

/// What Shopify is told of one of its open jobs: all of it, or for an order in several boxes only what is in this one.
fn in_this_box(o: &Order, job: &Value) -> Option<Value> {
    if o.piece_of == 0 && !o.pieces {
        return Some(json!({ "fulfillmentOrderId": job["id"] }));
    }
    let lines: Vec<Value> = list(&job["lineItems"]["nodes"])
        .filter_map(|l| {
            let here = o.lines.iter().find(|x| l["lineItem"]["id"] == x.ext)?;
            let n = here.count.min(l["remainingQuantity"].as_i64().unwrap_or(0));
            (n > 0).then(|| json!({ "id": l["id"], "quantity": n }))
        })
        .collect();
    (!lines.is_empty()).then(|| json!({ "fulfillmentOrderId": job["id"], "fulfillmentOrderLineItems": lines }))
}

const AMAZON_US: &str = "ATVPDKIKX0DER";
/// Stands in `more` when a store keeps something in several places, where one number isn't enough.
pub const MANY: &str = "many";

fn amazon_reason(v: &Value) -> String {
    list(&v["errors"]).chain(list(&v["issues"])).map(|e| cut(&s(&e["message"]))).next().unwrap_or_default()
}

/// The words about orders don't help someone who wants to change counts.
fn may_count(e: anyhow::Error) -> anyhow::Error {
    if e.to_string().contains("read orders") {
        return anyhow::anyhow!("Shopify didn't let the app see or change counts. Give it these permissions too, release that version, and install it again: read_products, read_inventory, write_inventory, read_locations.");
    }
    e
}

fn listed_shopify(v: &Value) -> Option<Listing> {
    if v["product"]["status"].as_str().is_some_and(|x| x != "ACTIVE") {
        return None;
    }
    let (i, title) = (&v["inventoryItem"], s(&v["title"]));
    let levels: Vec<&Value> = list(&i["inventoryLevels"]["nodes"]).collect();
    let count = |l: &Value| l["quantities"][0]["quantity"].as_i64().unwrap_or(0);
    // A place that holds none and never did still counts as a place. Only one that holds some is in the way.
    let used: Vec<&&Value> = levels.iter().filter(|l| count(l) != 0).collect();
    let place = match used[..] { [] => levels.first().copied(), [one] => Some(*one), _ => None };
    Some(Listing {
        ext: s(&v["id"]),
        sku: s(&v["sku"]),
        title: if title.is_empty() || title == "Default Title" { s(&v["product"]["title"]) } else { format!("{}, {title}", s(&v["product"]["title"])) },
        there: (i["tracked"] == true && !levels.is_empty()).then(|| levels.iter().map(|l| count(l)).sum()),
        more: place.map_or(MANY.into(), |p| format!("{} {}", s(&i["id"]), s(&p["location"]["id"]))),
        ..Default::default()
    })
}

fn listed_walmart(v: &Value, names: &HashMap<String, String>) -> Option<Listing> {
    let sku = Some(s(&v["sku"])).filter(|x| !x.is_empty())?;
    let nodes: Vec<&Value> = list(&v["nodes"]).collect();
    // What was sent, and not what is left of it: Walmart takes its open orders off by itself.
    let there = nodes.iter().map(|n| n["inputQty"]["amount"].as_i64().unwrap_or(0)).sum();
    Some(Listing { ext: sku.clone(), title: names.get(&sku).filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| sku.clone()), sku, there: Some(there), more: if nodes.len() > 1 { MANY.into() } else { String::new() }, ..Default::default() })
}

fn listed_amazon(v: &Value) -> Option<Listing> {
    let sku = Some(s(&v["sku"])).filter(|x| !x.is_empty())?;
    // Those that Amazon ships itself are counted by Amazon.
    let mine = list(&v["fulfillmentAvailability"]).find(|f| f["fulfillmentChannelCode"] == "DEFAULT");
    let title = s(&v["summaries"][0]["itemName"]);
    Some(Listing { ext: sku.clone(), title: if title.is_empty() { sku.clone() } else { title }, sku, there: mine.map(|f| f["quantity"].as_i64().unwrap_or(0)), ..Default::default() })
}

pub fn ago(days: i64) -> String {
    (chrono::Utc::now() - chrono::Duration::days(days)).format("%Y-%m-%dT%H:%M:%SZ").to_string()
}
pub fn now_utc() -> String {
    ago(0)
}
pub fn once() -> String {
    let mut b = [0u8; 16];
    let _ = getrandom::fill(&mut b);
    b.iter().map(|b| format!("{b:02x}")).collect()
}
fn from_ms(v: &Value) -> String {
    let ms = v.as_i64().or_else(|| v.as_str()?.parse().ok());
    match ms.and_then(chrono::DateTime::from_timestamp_millis) {
        Some(t) => t.format("%Y-%m-%dT%H:%M:%SZ").to_string(),
        None => s(v),
    }
}

fn from_shopify(o: &Value) -> Option<FromStore> {
    let a = &o["shippingAddress"];
    let lines: Vec<Line> = list(&o["lineItems"]["nodes"])
        .filter(|l| l["requiresShipping"] != false && l["currentQuantity"].as_i64().unwrap_or(0) > 0)
        .map(|l| {
            let options = s(&l["variantTitle"]);
            Line { ext: s(&l["id"]), sku: s(&l["sku"]), name: s(&l["title"]), options: if options == "Default Title" { String::new() } else { options }, count: l["currentQuantity"].as_i64().unwrap_or(1), price: cents(&l["originalUnitPriceSet"]["shopMoney"]["amount"]), image: s(&l["image"]["url"]), said: asked_for(list(&l["customAttributes"]).filter(|a| !s(&a["key"]).starts_with('_')).map(|a| (s(&a["key"]), s(&a["value"])))), ..Default::default() }
        })
        .collect();
    let (paid, sent) = (s(&o["displayFinancialStatus"]), s(&o["displayFulfillmentStatus"]));
    // Nothing left to send, like a gift card or a pickup.
    if lines.is_empty() && o["cancelledAt"].is_null() && paid != "REFUNDED" {
        return None;
    }
    Some(FromStore {
        ext: o["id"].as_str()?.into(),
        no: s(&o["name"]),
        mail: s(&o["email"]),
        to: Address { name: s(&a["name"]), company: s(&a["company"]), street1: s(&a["address1"]), street2: s(&a["address2"]), city: s(&a["city"]), state: s(&a["provinceCode"]), zip: s(&a["zip"]), country: s(&a["countryCodeV2"]), phone: s(&a["phone"]) },
        total: cents(&o["totalPriceSet"]["shopMoney"]["amount"]),
        ship_paid: cents(&o["shippingLine"]["discountedPriceSet"]["shopMoney"]["amount"]),
        placed: s(&o["createdAt"]),
        due: String::new(),
        service: s(&o["shippingLine"]["title"]),
        is: match (paid.as_str(), sent.as_str()) {
            _ if !o["cancelledAt"].is_null() => Is::Cancelled,
            ("REFUNDED" | "VOIDED", _) => Is::Refunded,
            (_, "FULFILLED" | "RESTOCKED") => Is::Shipped,
            ("PAID" | "PARTIALLY_REFUNDED", _) => Is::Ready,
            _ => Is::Unpaid,
        },
        lines,
        said: wrote([&o["note"]]),
        ..Default::default()
    })
}

fn from_walmart(o: &Value) -> Option<FromStore> {
    let a = &o["shippingInfo"]["postalAddress"];
    let status = |l: &Value| s(&l["orderLineStatuses"]["orderLineStatus"][0]["status"]);
    let all: Vec<&Value> = list(&o["orderLines"]["orderLine"]).collect();
    let price = |l: &Value, k: &str| list(&l["charges"]["charge"]).filter(|c| c["chargeType"] == k).map(|c| cents(&c["chargeAmount"]["amount"])).sum::<i64>();
    let every = |k: &str| !all.is_empty() && all.iter().all(|l| status(l) == k);
    let gone = |l: &Value| matches!(status(l).as_str(), "Cancelled" | "Refund");
    let is = if every("Refund") { Is::Refunded } else if all.iter().all(|l| gone(l)) { Is::Cancelled } else if all.iter().all(|l| gone(l) || matches!(status(l).as_str(), "Shipped" | "Delivered")) { Is::Shipped } else { Is::Ready };
    // Walmart lists five of one thing as five lines. They become one, which remembers every number.
    let mut lines: Vec<Line> = vec![];
    for l in all.iter().filter(|l| is != Is::Ready || !gone(l)) {
        let count = s(&l["orderLineQuantity"]["amount"]).parse::<f64>().unwrap_or(1.0) as i64;
        let (sku, title) = (s(&l["item"]["sku"]), s(&l["item"]["productName"]));
        match lines.iter_mut().find(|x| x.sku == sku && x.name == title) {
            Some(x) => {
                x.count += count.max(1);
                x.ext += &format!(",{}", s(&l["lineNumber"]));
            }
            None => lines.push(Line { ext: s(&l["lineNumber"]), sku, name: title, count: count.max(1), price: price(l, "PRODUCT") / count.max(1), ..Default::default() }),
        }
    }
    Some(FromStore {
        ext: o["purchaseOrderId"].as_str()?.into(),
        no: s(&o["customerOrderId"]),
        mail: String::new(),
        to: Address { name: s(&a["name"]), street1: s(&a["address1"]), street2: s(&a["address2"]), city: s(&a["city"]), state: s(&a["state"]), zip: s(&a["postalCode"]), country: match s(&a["country"]).as_str() { "USA" | "" => "US".into(), c => c.into() }, phone: s(&o["shippingInfo"]["phone"]), ..Default::default() },
        total: all.iter().map(|l| price(l, "PRODUCT") + price(l, "SHIPPING")).sum(),
        ship_paid: all.iter().map(|l| price(l, "SHIPPING")).sum(),
        placed: from_ms(&o["orderDate"]),
        due: from_ms(&o["shippingInfo"]["estimatedShipDate"]),
        service: s(&o["shippingInfo"]["methodCode"]),
        is,
        lines,
        ..Default::default()
    })
}

fn walmart_reason(v: &Value) -> String {
    list(&v["errors"]["error"]).chain(list(&v["errors"])).chain(list(&v["error"])).map(|e| cut(&s(&e["description"]))).find(|d| !d.is_empty()).unwrap_or_default()
}

/// Where the carrier shows this parcel, or nothing.
pub fn page(l: &crate::orders::Label) -> String {
    match l.carrier.as_str() {
        "USPS" => format!("https://tools.usps.com/go/TrackConfirmAction?tLabels={}", l.tracking),
        "UPS" => format!("https://www.ups.com/track?tracknum={}", l.tracking),
        "FedEx" => format!("https://www.fedex.com/fedextrack/?trknbr={}", l.tracking),
        _ => String::new(),
    }
}

fn walmart_shipped(o: &Order) -> Value {
    let l = &o.label;
    let track = page(l);
    let mut lines = vec![];
    for line in &o.lines {
        let nums: Vec<&str> = line.ext.split(',').collect();
        for n in &nums {
            // One line in five parts has one in each part.
            let count = (line.count / nums.len() as i64).max(1);
            lines.push(json!({ "lineNumber": n, "intentToCancelOverride": false, "orderLineStatuses": { "orderLineStatus": [{ "status": "Shipped", "statusQuantity": { "unitOfMeasurement": "EACH", "amount": count.to_string() },
                "trackingInfo": { "shipDateTime": chrono::Utc::now().timestamp_millis(), "carrierName": { "carrier": l.carrier }, "methodCode": "Standard", "trackingNumber": l.tracking, "trackingURL": track } }] } }));
        }
    }
    json!({ "orderShipment": { "orderLines": { "orderLine": lines } } })
}

/// Orders from these stores name the listing and leave its picture out. The picture is asked for when it is needed.
fn known_as(store: &str, id: &Value) -> String {
    let id = s(id);
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric()) { String::new() } else { format!("{store}:{id}") }
}

/// What was paid for sending one line. Amazon writes free shipping as a price and a discount that takes it off again.
fn shipping_amazon(l: &Value) -> i64 {
    let of = |kind: &'static str| list(&l["proceeds"]["breakdowns"]).filter(move |b| b["type"] == kind);
    let price: i64 = of("SHIPPING").map(|b| cents(&b["subtotal"]["amount"])).sum();
    let off: i64 = of("DISCOUNT").flat_map(|b| list(&b["detailedBreakdowns"])).filter(|d| d["subtype"] == "SHIPPING").map(|d| cents(&d["value"]["amount"]).abs()).sum();
    (price - off).max(0)
}

fn from_amazon(o: &Value) -> Option<FromStore> {
    let a = &o["recipient"]["deliveryAddress"];
    let two = [s(&a["addressLine2"]), s(&a["addressLine3"])].into_iter().filter(|l| !l.is_empty()).collect::<Vec<_>>().join(", ");
    let status = s(&o["fulfillment"]["fulfillmentStatus"]);
    Some(FromStore {
        ext: o["orderId"].as_str()?.into(),
        no: s(&o["orderId"]),
        mail: String::new(),
        to: Address { name: s(&a["name"]), company: s(&a["companyName"]), street1: s(&a["addressLine1"]), street2: two, city: s(&a["city"]), state: s(&a["stateOrRegion"]), zip: s(&a["postalCode"]), country: s(&a["countryCode"]), phone: s(&a["phone"]) },
        total: cents(&o["proceeds"]["grandTotal"]["amount"]),
        ship_paid: list(&o["orderItems"]).map(shipping_amazon).sum(),
        placed: s(&o["createdTime"]),
        due: s(&o["fulfillment"]["shipByWindow"]["latestDateTime"]),
        service: s(&o["fulfillment"]["fulfillmentServiceLevel"]),
        is: match status.as_str() {
            "SHIPPED" => Is::Shipped,
            "CANCELLED" | "UNFULFILLABLE" => Is::Cancelled,
            "PENDING" | "PENDING_AVAILABILITY" => Is::Unpaid,
            _ => Is::Ready,
        },
        lines: list(&o["orderItems"])
            .map(|l| {
                let count = l["quantityOrdered"].as_i64().unwrap_or(1).max(1);
                Line { ext: s(&l["orderItemId"]), sku: s(&l["product"]["sellerSku"]), name: s(&l["product"]["title"]), count, price: cents(&l["proceeds"]["proceedsTotal"]["amount"]) / count, image: known_as("amazon", &l["product"]["asin"]), ..Default::default() }
            })
            .collect(),
        // Where the buyer asked for a card with it.
        gift: wrote(list(&o["orderItems"]).map(|l| &l["fulfillment"]["packing"]["giftOption"]["giftMessage"])),
        ..Default::default()
    })
}

/// eBay's orders look like this. The asking is in ebay.rs.
pub fn from_ebay(o: &Value) -> Option<FromStore> {
    let to = &o["fulfillmentStartInstructions"][0]["shippingStep"];
    let a = &to["shipTo"]["contactAddress"];
    let (paid, sent) = (s(&o["orderPaymentStatus"]), s(&o["orderFulfillmentStatus"]));
    Some(FromStore {
        ext: o["orderId"].as_str()?.into(),
        no: s(&o["orderId"]),
        mail: String::new(),
        to: Address { name: s(&to["shipTo"]["fullName"]), company: s(&to["shipTo"]["companyName"]), street1: s(&a["addressLine1"]), street2: s(&a["addressLine2"]), city: s(&a["city"]), state: s(&a["stateOrProvince"]), zip: s(&a["postalCode"]), country: s(&a["countryCode"]), phone: s(&to["shipTo"]["primaryPhone"]["phoneNumber"]) },
        total: cents(&o["pricingSummary"]["total"]["value"]),
        // The discount comes as a number below zero.
        ship_paid: cents(&o["pricingSummary"]["deliveryCost"]["value"]) - cents(&o["pricingSummary"]["deliveryDiscount"]["value"]).abs(),
        placed: s(&o["creationDate"]),
        due: s(&o["lineItems"][0]["lineItemFulfillmentInstructions"]["shipByDate"]),
        service: s(&to["shippingServiceCode"]),
        is: match (paid.as_str(), sent.as_str()) {
            _ if o["cancelStatus"]["cancelState"] == "CANCELED" => Is::Cancelled,
            ("FULLY_REFUNDED", _) => Is::Refunded,
            ("PENDING" | "FAILED", _) => Is::Unpaid,
            (_, "FULFILLED") => Is::Shipped,
            _ => Is::Ready,
        },
        lines: list(&o["lineItems"])
            .map(|l| {
                let count = l["quantity"].as_i64().unwrap_or(1).max(1);
                Line { ext: s(&l["lineItemId"]), sku: s(&l["sku"]), name: s(&l["title"]), options: list(&l["variationAspects"]).map(|v| s(&v["value"])).collect::<Vec<_>>().join(", "), count, price: cents(&l["lineItemCost"]["value"]) / count, image: known_as("ebay", &l["legacyItemId"]), ..Default::default() }
            })
            .collect(),
        said: wrote([&o["buyerCheckoutNotes"]]),
        gift: wrote(list(&o["lineItems"]).map(|l| &l["giftDetails"]["message"])),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orders::Label;

    #[test]
    fn reads_counts() {
        let level = |p: &str, n: i64| json!({ "location": { "id": p }, "quantities": [{ "quantity": n }] });
        let v = |levels: Vec<Value>, tracked: bool| json!({ "id": "v1", "title": "Default Title", "sku": "A1", "product": { "title": "Mug", "status": "ACTIVE" }, "inventoryItem": { "id": "i1", "tracked": tracked, "inventoryLevels": { "nodes": levels } } });
        let get = |v: Value| listed_shopify(&v).map(|l| (l.title, l.there, l.more)).unwrap();
        assert_eq!(get(v(vec![level("p1", 0), level("p2", 4)], true)), ("Mug".into(), Some(4), "i1 p2".into()));
        assert_eq!(get(v(vec![level("p1", 1), level("p2", 4)], true)), ("Mug".into(), Some(5), MANY.into()));
        assert_eq!(get(v(vec![level("p1", 1)], false)).1, None);
        let mut old = v(vec![], true);
        old["product"]["status"] = "DRAFT".into();
        assert!(listed_shopify(&old).is_none());
        let w = listed_walmart(&json!({ "sku": "W1", "nodes": [{ "shipNode": "1", "inputQty": { "amount": 6 }, "availToSellQty": { "amount": 5 } }] }), &HashMap::from([("W1".to_string(), "Bin".to_string())])).unwrap();
        assert_eq!((w.title.as_str(), w.there), ("Bin", Some(6)));
        let a = |code: &str| listed_amazon(&json!({ "sku": "Z", "summaries": [{ "itemName": "Belt" }], "fulfillmentAvailability": [{ "fulfillmentChannelCode": code, "quantity": 3 }] })).unwrap().there;
        assert_eq!((a("DEFAULT"), a("AMAZON_NA")), (Some(3), None));
    }

    #[test]
    fn finds_the_shop_in_what_was_typed() {
        for t in ["my-shop", "My-Shop.myshopify.com", "https://admin.shopify.com/store/my-shop/orders?x=1", "https://my-shop.myshopify.com/admin"] {
            assert_eq!(shop(t).unwrap(), "my-shop");
        }
        for t in ["", "www.shop.com", "a b", "evil.com/x", "shop@evil.com"] {
            assert!(shop(t).is_err(), "{t}");
        }
    }

    #[test]
    fn reads_shopify() {
        let v = json!({"id":"gid://shopify/Order/1","name":"#1001","createdAt":"2026-12-28T10:00:00Z","cancelledAt":null,"displayFinancialStatus":"PAID","displayFulfillmentStatus":"UNFULFILLED","totalPriceSet":{"shopMoney":{"amount":"33.50"}},"shippingLine":{"title":"Standard","discountedPriceSet":{"shopMoney":{"amount":"5.50"}}},
            "shippingAddress":{"name":"Dana Whitlock","address1":"1 Example St","city":"Boise","provinceCode":"ID","zip":"83702","countryCodeV2":"US"},
            "lineItems":{"nodes":[{"id":"l1","title":"Mug","variantTitle":"Blue","sku":"MUG","image":{"url":"https://cdn.shopify.com/a.jpg"},"currentQuantity":2,"requiresShipping":true,"originalUnitPriceSet":{"shopMoney":{"amount":"14.00"}}},{"id":"l2","title":"Gift card","variantTitle":null,"sku":null,"currentQuantity":1,"requiresShipping":false}]}});
        let o = from_shopify(&v).unwrap();
        assert_eq!((o.service.as_str(), o.ship_paid), ("Standard", 550));
        assert_eq!((o.is, o.total, o.lines.len(), o.lines[0].price, o.to.state.as_str()), (Is::Ready, 3350, 1, 1400, "ID"));
        assert_eq!(o.lines[0].image, "https://cdn.shopify.com/a.jpg");
    }

    #[test]
    fn reads_walmart_and_answers_it() {
        let line = |n: &str, st: &str| json!({"lineNumber":n,"item":{"productName":"Mug","sku":"MUG"},"charges":{"charge":[{"chargeType":"PRODUCT","chargeAmount":{"amount":14}},{"chargeType":"SHIPPING","chargeAmount":{"amount":5}}]},"orderLineQuantity":{"amount":"1"},"orderLineStatuses":{"orderLineStatus":[{"status":st}]}});
        let v = json!({"purchaseOrderId":"99","customerOrderId":"200","orderDate":1571903550000i64,"shippingInfo":{"phone":"555","estimatedShipDate":1572069600000i64,"methodCode":"Standard","postalAddress":{"name":"A B","address1":"1 Example St","city":"Boise","state":"ID","postalCode":"83702","country":"USA"}},"orderLines":{"orderLine":[line("1","Created"),line("2","Acknowledged"),line("3","Cancelled")]}});
        let o = from_walmart(&v).unwrap();
        assert_eq!((o.total, o.ship_paid), (5700, 1500));
        assert_eq!((o.is, o.lines.len(), o.lines[0].count, o.lines[0].ext.as_str(), o.to.country.as_str(), o.placed.as_str()), (Is::Ready, 1, 2, "1,2", "US", "2019-10-24T07:52:30Z"));
        let sent = walmart_shipped(&Order { lines: o.lines, label: Label { carrier: "USPS".into(), tracking: "9400".into(), ..Default::default() }, ..Default::default() });
        let l = &sent["orderShipment"]["orderLines"]["orderLine"];
        assert_eq!((l.as_array().unwrap().len(), &l[1]["lineNumber"], &l[1]["orderLineStatuses"]["orderLineStatus"][0]["statusQuantity"]["amount"]), (2, &json!("2"), &json!("1")));
    }

    #[test]
    fn what_was_typed_in_for_one_part() {
        let v = json!({ "id": "1", "name": "#1", "displayFinancialStatus": "PAID", "lineItems": { "nodes": [{ "id": "l", "title": "Sign", "currentQuantity": 1, "variantTitle": "Oak", "customAttributes": [{ "key": "Name on it", "value": "Kim" }, { "key": "_app", "value": "7" }, { "key": "Date", "value": "" }] }] } });
        let l = from_shopify(&v).unwrap().lines.remove(0);
        assert_eq!((l.options.as_str(), l.said.as_str(), l.picked().as_str()), ("Oak", "Name on it: Kim", "Oak, Name on it: Kim"));
    }

    #[test]
    fn reads_amazon_and_ebay() {
        let v = json!({"orderId":"112-1","createdTime":"2026-12-28T10:00:00Z","recipient":{"deliveryAddress":{"name":"A","addressLine1":"1 Example St","addressLine3":"Dock 2","city":"Boise","stateOrRegion":"ID","postalCode":"83702","countryCode":"US"}},"proceeds":{"grandTotal":{"amount":"28.00"}},"fulfillment":{"fulfillmentStatus":"UNSHIPPED"},"orderItems":[{"orderItemId":"7","quantityOrdered":2,"product":{"asin":"B0MUG","title":"Mug","sellerSku":"MUG"},"proceeds":{"proceedsTotal":{"amount":"28.00"},"breakdowns":[{"type":"SHIPPING","subtotal":{"amount":"9.88"}},{"type":"TAX","subtotal":{"amount":"1.00"},"detailedBreakdowns":[{"subtype":"SHIPPING","value":{"amount":"1.00"}}]}]}}]});
        let o = from_amazon(&v).unwrap();
        assert_eq!((o.is, o.lines[0].price, o.to.street2.as_str(), o.total), (Is::Ready, 1400, "Dock 2", 2800));
        assert_eq!((o.lines[0].image.as_str(), o.ship_paid), ("amazon:B0MUG", 988));
        // Free shipping, whichever sign the discount has.
        for off in ["9.88", "-9.88"] {
            let mut v = v.clone();
            v["orderItems"][0]["proceeds"]["breakdowns"].as_array_mut().unwrap().push(json!({"type":"DISCOUNT","subtotal":{"amount":off},"detailedBreakdowns":[{"subtype":"SHIPPING","value":{"amount":off}}]}));
            assert_eq!(from_amazon(&v).unwrap().ship_paid, 0);
        }
        let v = json!({"orderId":"03-1","creationDate":"2026-12-28T10:00:00.000Z","orderPaymentStatus":"PAID","orderFulfillmentStatus":"NOT_STARTED","cancelStatus":{"cancelState":"NONE_REQUESTED"},"pricingSummary":{"total":{"value":"17.0"},"deliveryCost":{"value":"5.0"},"deliveryDiscount":{"value":"-2.0"}},
            "fulfillmentStartInstructions":[{"shippingStep":{"shippingServiceCode":"USPSParcel","shipTo":{"fullName":"A B","contactAddress":{"addressLine1":"1 Example St","city":"Boise","stateOrProvince":"ID","postalCode":"83702","countryCode":"US"}}}}],
            "lineItems":[{"lineItemId":"5","legacyItemId":"11022","title":"Mug","sku":"WH-1001","quantity":1,"lineItemCost":{"value":"14.0"},"variationAspects":[{"name":"Color","value":"Blue"}]}]});
        let o = from_ebay(&v).unwrap();
        assert_eq!((o.is, o.lines[0].options.as_str(), o.to.zip.as_str()), (Is::Ready, "Blue", "83702"));
        assert_eq!((o.lines[0].image.as_str(), o.ship_paid), ("ebay:11022", 300));
        assert_eq!(known_as("ebay", &json!("1/../2")), "");
    }
}
