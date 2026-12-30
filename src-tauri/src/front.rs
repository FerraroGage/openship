//! Puts parts up for sale, and changes them there: on eBay, Shopify, Wix, WordPress and Squarespace.
//!
//! Somebody looks at the words, the price and the photo first and presses the button. Or they switch it on for a store:
//! then whatever has a count, a price and a photo of their own goes up by itself, is hidden when it is sold out, and
//! comes back when there is more. That never costs money: when eBay wants a fee, it waits for a press.
//! What is where stands in `fronts`. The counts are stock.rs's business once a part is there.
//!
//! eBay's calls for this are the older ones, which it plans to switch off on June 30, 2027. The Listing API follows them.

use crate::db::{Db, Item, MOCKUP};
use crate::ebay::{Ebay, New};
use crate::orders::Address;
use crate::sites::{squarespace, wix, woo_ask, woo_wrong};
use crate::stores::{list, name, s, Passes};
use crate::web::{ask_within, encode, host, keys, https, Body};
use crate::{say, App, Out, St};
use anyhow::{bail, ensure, Context, Result};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use tauri::{AppHandle, Emitter, Manager};

pub const TABLES: &str = "CREATE TABLE IF NOT EXISTS fronts(
   item INTEGER NOT NULL, store TEXT NOT NULL, ext TEXT NOT NULL, url TEXT NOT NULL DEFAULT '', name TEXT NOT NULL, words TEXT NOT NULL,
   price INTEGER NOT NULL, live INTEGER NOT NULL, photo TEXT NOT NULL DEFAULT '', note TEXT NOT NULL DEFAULT '', at TEXT NOT NULL,
   born TEXT NOT NULL, away INTEGER NOT NULL DEFAULT 0, more TEXT NOT NULL DEFAULT '', PRIMARY KEY(item,store));
 CREATE TABLE IF NOT EXISTS front_woes(item INTEGER NOT NULL, store TEXT NOT NULL, was TEXT NOT NULL, woe TEXT NOT NULL, at TEXT NOT NULL, PRIMARY KEY(item,store));";

/// The places that let an app put something up for sale.
pub const ABLE: [&str; 5] = ["ebay", "shopify", "wix", "woo", "squarespace"];

/// A part the way it stands on a site.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Front {
    pub item: i64,
    pub store: String,
    #[serde(skip_deserializing)]
    pub ext: String,
    #[serde(skip_deserializing)]
    pub url: String,
    pub name: String,
    pub words: String,
    /// In cents.
    pub price: i64,
    /// Whether buyers see it.
    pub live: bool,
    /// Whether the photo goes along.
    #[serde(skip_serializing)]
    pub photo: bool,
    /// What somebody still has to do on the site itself.
    #[serde(skip_deserializing)]
    pub note: String,
    #[serde(skip_deserializing)]
    pub at: String,
    /// Hidden or taken down only because there is none left.
    #[serde(skip_deserializing)]
    pub away: bool,
    /// What eBay asks besides: its number for the kind of thing, how worn it is, and answers of its own.
    pub more: Extra,
    /// What putting it up costs, in cents. Coming in, it is what somebody said yes to. Going out without a number for
    /// the listing, it is what the store wants.
    pub fee: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Extra {
    pub category: String,
    pub condition: String,
    pub answers: BTreeMap<String, String>,
}

/// What the site needs besides.
/// What came of it: the store's number for it, its address, and what is left to do there.
#[derive(Default)]
struct Done {
    ext: String,
    url: String,
    note: String,
    fee: i64,
}
fn done(ext: String, url: String, note: impl Into<String>) -> Result<Done> {
    Ok(Done { ext, url, note: note.into(), fee: 0 })
}

struct More {
    sku: String,
    count: i64,
    picture: Option<Vec<u8>>,
}

fn money(c: i64) -> String {
    format!("{}.{:02}", c / 100, c % 100)
}
/// The words as a page wants them, with nothing in them that a browser would run.
fn html(t: &str) -> String {
    let safe = t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    safe.replace("\r\n", "\n").split("\n\n").map(str::trim).filter(|p| !p.is_empty()).map(|p| format!("<p>{}</p>", p.replace('\n', "<br>"))).collect()
}
/// A file for a form, with what else the form asks for in front of it.
fn form(field: &str, with: &[(String, String)], file: &[u8]) -> Body {
    let line = format!("openship{}", crate::stores::once().replace('-', ""));
    let mut b = vec![];
    for (k, v) in with {
        b.extend(format!("--{line}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n").bytes());
    }
    b.extend(format!("--{line}\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"part.jpg\"\r\nContent-Type: image/jpeg\r\n\r\n").bytes());
    b.extend_from_slice(file);
    b.extend(format!("\r\n--{line}--\r\n").bytes());
    Body::Bytes(format!("multipart/form-data; boundary={line}"), b)
}
/// Where a site wants a photo to go. It is a long address of its own making, so it has to be a proper one.
fn there(url: &str) -> Result<&str> {
    ensure!(https(url).is_some() || cfg!(debug_assertions) && url.starts_with("http://127.0.0.1"), "The site didn't say where the photo goes.");
    Ok(url)
}

/// Puts it up, or changes the one that `f.ext` names. Gives back its number, its address, and what is left to do there.
fn put(p: &Passes, k: &Value, f: &Front, m: &More) -> Result<Done> {
    match f.store.as_str() {
        "woo" => woo(k, f, m),
        "squarespace" => square(k, f, m),
        "wix" => wixes(k, f, m),
        "shopify" => shopify(p, k, f, m),
        _ => bail!("{} doesn't let an app put parts up.", name(&f.store)),
    }
}

fn woo(k: &Value, f: &Front, m: &More) -> Result<Done> {
    let mut v = json!({ "name": f.name, "description": html(&f.words), "regular_price": money(f.price), "status": if f.live { "publish" } else { "draft" }, "sku": m.sku });
    let new = f.ext.is_empty();
    if new {
        (v["type"], v["manage_stock"], v["stock_quantity"]) = ("simple".into(), true.into(), m.count.into());
    }
    let a = if new { woo_ask(k, "POST", "products", &[], Some(v))? } else { woo_ask(k, "PUT", &format!("products/{}", encode(&f.ext)), &[], Some(v))? };
    ensure!(a.status != 404, "It isn't on the website any more. Put it up again.");
    woo_wrong(&a, "put the part up")?;
    let v = a.json();
    // WordPress keeps its pictures apart, and a shop key doesn't open that.
    let bare = m.picture.is_some() && !v["images"].as_array().is_some_and(|i| !i.is_empty());
    let note = if bare { "WordPress takes photos only in its own editor. Open the product there and add one." } else { "" };
    done(v["id"].to_string(), s(&v["permalink"]), note)
}

fn square(k: &Value, f: &Front, m: &More) -> Result<Done> {
    let price = json!({ "basePrice": { "currency": "USD", "value": money(f.price) } });
    let wrong = |a: &crate::web::Answer| anyhow::anyhow!("Squarespace didn't take the part. The key needs Read and Write for Products too. {}", crate::sites::says(&a.json()));
    if !f.ext.is_empty() {
        let at = format!("products/{}", encode(&f.ext));
        let was = squarespace(k, "GET", &at, None, None)?;
        ensure!(was.status != 404, "It isn't on the website any more. Put it up again.");
        let was = was.json();
        let v = if was["products"].is_array() { was["products"][0].clone() } else { was };
        let a = squarespace(k, "POST", &at, None, Some(json!({ "name": f.name, "description": html(&f.words), "isVisible": f.live })))?;
        ensure!(a.ok(), wrong(&a));
        if let Some(id) = v["variants"][0]["id"].as_str() {
            let a = squarespace(k, "POST", &format!("{at}/variants/{}", encode(id)), None, Some(json!({ "sku": m.sku, "pricing": price })))?;
            ensure!(a.ok(), wrong(&a));
        }
        let note = m.picture.as_ref().map_or(Ok(String::new()), |p| square_photo(k, &f.ext, p))?;
        return done(f.ext.clone(), if s(&v["url"]).is_empty() { f.url.clone() } else { s(&v["url"]) }, note);
    }
    let pages = squarespace(k, "GET", "store_pages", None, None)?;
    let pages = pages.json();
    let page = list(&pages["storePages"]).find(|p| p["isEnabled"] != false).map(|p| s(&p["id"])).filter(|p| !p.is_empty()).context("Your Squarespace site has no store page yet. Add one there first.")?;
    let a = squarespace(k, "POST", "products", None, Some(json!({ "type": "PHYSICAL", "storePageId": page, "name": f.name, "description": html(&f.words), "isVisible": f.live, "variants": [{ "sku": m.sku, "pricing": price, "stock": { "quantity": m.count, "unlimited": false } }] })))?;
    ensure!(a.ok(), wrong(&a));
    let v = a.json();
    let id = s(&v["id"]);
    // The part is up now, so a photo that doesn't go through is only a note.
    let note = m.picture.as_ref().map_or(String::new(), |p| square_photo(k, &id, p).unwrap_or_else(|_| NO_PHOTO.into()));
    done(id, s(&v["url"]), note)
}
const NO_PHOTO: &str = "The photo didn't go through. Press Change and Save to try it again, or add it on the site.";

fn square_photo(k: &Value, id: &str, jpeg: &[u8]) -> Result<String> {
    let url = format!("{}/1.0/commerce/products/{}/images", host("squarespace", "https://api.squarespace.com"), encode(id));
    let a = ask_within("Squarespace", "POST", &url, &[("Authorization", &format!("Bearer {}", s(&k["key"])))], Some(&form("file", &[], jpeg)), 90)?;
    ensure!(a.ok(), "{NO_PHOTO}");
    Ok(String::new())
}

fn wixes(k: &Value, f: &Front, m: &More) -> Result<Done> {
    let v3 = wix(k, "GET", "/stores/v3/provision/version", None)?.json()["catalogVersion"] == "V3_CATALOG";
    let wrong = |a: &crate::web::Answer| anyhow::anyhow!("Wix didn't take the part. {}", crate::sites::says(&a.json()));
    let gone = "It isn't on the website any more. Put it up again.";
    let photo = m.picture.as_ref().map(|p| wix_photo(k, p));
    let note = if matches!(photo, Some(Err(_))) { NO_PHOTO } else { "" }.to_string();
    let photo = photo.and_then(Result::ok);
    let link = |v: &Value| [s(&v["url"]["url"]), format!("{}{}", s(&v["productPageUrl"]["base"]).trim_end_matches('/'), s(&v["productPageUrl"]["path"])), s(&v["url"])].into_iter().find(|u| u.starts_with("https://")).unwrap_or_else(|| f.url.clone());
    let v = if v3 {
        let one = json!({ "sku": m.sku, "price": { "actualPrice": { "amount": money(f.price) } }, "physicalProperties": {}, "visible": true });
        let mut p = json!({ "name": f.name, "plainDescription": html(&f.words), "visible": f.live, "productType": "PHYSICAL", "physicalProperties": {}, "variantsInfo": { "variants": [one] } });
        if let Some(u) = photo {
            p["media"] = json!({ "itemsInfo": { "items": [{ "url": u, "altText": f.name }] } });
        }
        let a = if f.ext.is_empty() {
            p["variantsInfo"]["variants"][0]["inventoryItem"] = json!({ "quantity": m.count });
            wix(k, "POST", "/stores/v3/products-with-inventory", Some(json!({ "product": p, "fields": ["URL"] })))?
        } else {
            let at = format!("/stores/v3/products/{}", encode(&f.ext));
            let was = wix(k, "GET", &at, None)?;
            ensure!(was.status != 404, gone);
            let was = was.json()["product"].clone();
            (p["id"], p["revision"], p["variantsInfo"]["variants"][0]["id"]) = (f.ext.clone().into(), was["revision"].clone(), was["variantsInfo"]["variants"][0]["id"].clone());
            wix(k, "PATCH", &at, Some(json!({ "product": p, "fields": ["URL"] })))?
        };
        ensure!(a.ok(), wrong(&a));
        a.json()["product"].clone()
    } else {
        let mut p = json!({ "name": f.name, "description": html(&f.words), "visible": f.live, "priceData": { "price": f.price as f64 / 100.0 }, "sku": m.sku });
        let a = if f.ext.is_empty() {
            p["productType"] = "physical".into();
            wix(k, "POST", "/stores/v1/products", Some(json!({ "product": p })))?
        } else {
            wix(k, "PATCH", &format!("/stores/v1/products/{}", encode(&f.ext)), Some(json!({ "product": p })))?
        };
        ensure!(a.status != 404, gone);
        ensure!(a.ok(), wrong(&a));
        let v = a.json()["product"].clone();
        let id = s(&v["id"]);
        if f.ext.is_empty() {
            let one = [s(&v["variants"][0]["id"]), "00000000-0000-0000-0000-000000000000".into()].into_iter().find(|x| !x.is_empty()).unwrap_or_default();
            wix(k, "PATCH", &format!("/stores/v2/inventoryItems/product/{}", encode(&id)), Some(json!({ "inventoryItem": { "productId": id, "trackQuantity": true, "variants": [{ "variantId": one, "quantity": m.count }] } })))?;
        }
        if let Some(u) = photo {
            wix(k, "POST", &format!("/stores/v1/products/{}/media", encode(&id)), Some(json!({ "media": [{ "url": u }] })))?;
        }
        v
    };
    let id = s(&v["id"]);
    ensure!(!id.is_empty(), "Wix didn't say what it did. Look at your products there.");
    done(id, link(&v), note)
}

fn wix_photo(k: &Value, jpeg: &[u8]) -> Result<String> {
    let a = wix(k, "POST", "/site-media/v1/files/generate-upload-url", Some(json!({ "mimeType": "image/jpeg", "fileName": "part.jpg", "sizeInBytes": jpeg.len().to_string() })))?;
    let url = s(&a.json()["uploadUrl"]);
    let url = format!("{}{}filename=part.jpg", there(&url)?, if url.contains('?') { "&" } else { "?" });
    let a = ask_within("Wix", "PUT", &url, &[], Some(&Body::Bytes("image/jpeg".into(), jpeg.to_vec())), 90)?;
    let u = s(&a.json()["file"]["url"]);
    ensure!(a.ok() && !u.is_empty(), "{NO_PHOTO}");
    Ok(u)
}

fn shopify(p: &Passes, k: &Value, f: &Front, m: &More) -> Result<Done> {
    const OPEN: &str = "Shopify didn't let the app do that. In the Dev Dashboard, add the scopes write_products, read_publications and write_publications to your app, release it, and accept the change in your shop.";
    let ask = |q: &str, with: Value| p.graph(k, q, with).map_err(|e| if e.to_string().contains("didn't let the app") { anyhow::anyhow!(OPEN) } else { e });
    let woe = |v: &Value| { let w = s(&v["userErrors"][0]["message"]); if w.is_empty() { Ok(()) } else { Err(anyhow::anyhow!("Shopify didn't take the part. {}", crate::web::cut(&w))) } };
    let new = f.ext.is_empty();
    let photo = m.picture.as_ref().map(|j| shopify_photo(p, k, j));
    let mut note = if matches!(photo, Some(Err(_))) { NO_PHOTO } else { "" };
    let mut one = json!({ "optionValues": [{ "optionName": "Title", "name": "Default Title" }], "price": money(f.price), "sku": m.sku });
    if new {
        let at = ask("{locations(first:1){nodes{id}}}", json!({}))?["locations"]["nodes"][0]["id"].clone();
        ensure!(at.is_string(), OPEN);
        one["inventoryItem"] = json!({ "tracked": true });
        one["inventoryQuantities"] = json!([{ "locationId": at, "name": "available", "quantity": m.count }]);
    }
    let mut set = json!({ "title": f.name, "descriptionHtml": html(&f.words), "status": if f.live { "ACTIVE" } else { "DRAFT" }, "productOptions": [{ "name": "Title", "position": 1, "values": [{ "name": "Default Title" }] }], "variants": [one] });
    if let Some(Ok(u)) = photo {
        set["files"] = json!([{ "originalSource": u, "alt": f.name, "contentType": "IMAGE" }]);
    }
    let which = if new { Value::Null } else { json!({ "id": f.ext }) };
    let v = ask("mutation($s:ProductSetInput!,$i:ProductSetIdentifiers){productSet(synchronous:true,input:$s,identifier:$i){product{id handle onlineStoreUrl} userErrors{message}}}", json!({ "s": set, "i": which }))?;
    woe(&v["productSet"])?;
    let v = &v["productSet"]["product"];
    let id = s(&v["id"]);
    ensure!(!id.is_empty(), "Shopify didn't say what it did. Look at your products there.");
    let mut url = s(&v["onlineStoreUrl"]);
    if f.live && url.is_empty() {
        // New products aren't in any sales channel yet.
        let on = (|| -> Result<()> {
            let c = ask("{publications(first:20){nodes{id name}}}", json!({}))?;
            let c = list(&c["publications"]["nodes"]).find(|c| s(&c["name"]) == "Online Store").map(|c| s(&c["id"])).context("no website")?;
            let v = ask("mutation($id:ID!,$p:[PublicationInput!]!){publishablePublish(id:$id,input:$p){userErrors{message}}}", json!({ "id": id, "p": [{ "publicationId": c }] }))?;
            woe(&v["publishablePublish"])
        })();
        if on.is_ok() {
            url = format!("https://{}.myshopify.com/products/{}", s(&k["shop"]), s(&v["handle"]));
        } else {
            note = "It's in Shopify, but not on the website yet. Open it there and add it to the Online Store.";
        }
    }
    done(id, url, note)
}

fn shopify_photo(p: &Passes, k: &Value, jpeg: &[u8]) -> Result<String> {
    let v = p.graph(k, "mutation($i:[StagedUploadInput!]!){stagedUploadsCreate(input:$i){stagedTargets{url resourceUrl parameters{name value}} userErrors{message}}}", json!({ "i": [{ "resource": "IMAGE", "filename": "part.jpg", "mimeType": "image/jpeg", "httpMethod": "POST", "fileSize": jpeg.len().to_string() }] }))?;
    let t = &v["stagedUploadsCreate"]["stagedTargets"][0];
    let with: Vec<(String, String)> = list(&t["parameters"]).map(|x| (s(&x["name"]), s(&x["value"]))).collect();
    let a = ask_within("Shopify", "POST", there(&s(&t["url"]))?, &[], Some(&form("file", &with, jpeg)), 90)?;
    ensure!(a.ok(), "{NO_PHOTO}");
    Ok(s(&t["resourceUrl"]))
}

/// The words of a part, the way they stand in the dialog at first. ui/front.js makes the same ones.
fn plain(i: &Item) -> (String, String) {
    let all = [&i.brand, &i.name, &i.part_no];
    // A word that another one has in it already isn't said twice.
    let name = (0..3).filter(|&n| !all[n].is_empty() && !(0..3).any(|m| m != n && all[m].to_lowercase().contains(&all[n].to_lowercase()) && (all[m].len() > all[n].len() || m < n))).map(|n| all[n].as_str()).collect::<Vec<_>>().join(" ");
    let of = |label: &str, v: &str| if v.is_empty() { None } else { Some(format!("{label}: {v}")) };
    let many = |s: &str| s.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(", ");
    let worn = match i.condition.as_str() { "1000" => "New", "1500" => "Open box", "3000" => "Used", "7000" => "For parts", _ => "" };
    let parts = [vec![of("Part number", &i.part_no), of("Brand", &i.brand), of("Condition", worn)], vec![of("Also known as", &many(&i.alt)), of("Takes the place of", &many(&i.replaces))], vec![of("Fits these models", &many(&i.fits))]];
    (name, parts.into_iter().map(|p| p.into_iter().flatten().collect::<Vec<_>>().join("\n")).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n\n"))
}

/// eBay's title holds 80 letters. A word isn't cut in two.
fn title(name: &str) -> String {
    if name.chars().count() <= 80 {
        return name.into();
    }
    let short: String = name.chars().take(81).collect();
    short.rsplit_once(' ').map_or_else(|| name.chars().take(80).collect(), |x| x.0.into())
}

/// What the part itself answers of eBay's questions.
fn known(i: &Item, q: &str) -> String {
    match q.to_lowercase().as_str() {
        "brand" => if i.brand.is_empty() { "Unbranded".into() } else { i.brand.clone() },
        "compatible brand" | "for brand" => i.brand.clone(),
        "mpn" | "manufacturer part number" => if i.part_no.is_empty() { "Does Not Apply".into() } else { i.part_no.clone() },
        "type" | "part type" => i.kind.clone(),
        "upc" => i.upc.clone(),
        _ => String::new(),
    }
}

/// Puts it on eBay, or changes the listing there. When eBay wants more for it than was said yes to, it only says so.
fn ebay(e: &Ebay, i: &Item, was: Option<&Front>, f: &mut Front, m: More, from: &Address) -> Result<Done> {
    if f.more.category.is_empty() {
        f.more.category = e.categories(&f.name)?.into_iter().next().context("eBay doesn't know what kind of thing this is. Put it up from its own page once, and pick it there.")?.0;
    }
    let f = &*f;
    let x = &f.more;
    ensure!(x.category.bytes().all(|b| b.is_ascii_digit()), "Pick what kind of thing it is.");
    ensure!(!x.condition.is_empty(), "Say whether it's new or used.");
    let same = was.is_some_and(|w| w.more == f.more);
    let mut more: Vec<(String, String)> = vec![];
    if !same {
        let wants = e.wants(&x.category)?;
        for q in ["Brand", "MPN"].map(String::from).into_iter().chain(wants.iter().map(|w| w.0.clone())).chain(x.answers.keys().cloned()) {
            if more.iter().any(|m| m.0.eq_ignore_ascii_case(&q)) {
                continue;
            }
            let v = x.answers.get(&q).filter(|v| !v.trim().is_empty()).cloned().unwrap_or_else(|| known(i, &q));
            ensure!(!v.trim().is_empty() || !wants.iter().any(|w| w.0 == q), "eBay wants to know this: {q}.");
            if !v.trim().is_empty() {
                more.push((q, v.trim().chars().take(65).collect()));
            }
        }
    }
    let photo = m.picture.as_ref().map(|p| match form("image", &[], p) { Body::Bytes(kind, b) => e.photo((&kind, &b)), _ => bail!(NO_PHOTO) });
    ensure!(!f.ext.is_empty() || matches!(photo, Some(Ok(_))), "eBay wants a photo with every listing. Add one of your own to the part first.");
    let note = if matches!(photo, Some(Err(_))) { NO_PHOTO } else { "" };
    let mut n = New { title: title(&f.name), words: html(&f.words), price: money(f.price), sku: m.sku, count: m.count, more, picture: photo.and_then(Result::ok), city: from.city.clone(), zip: from.zip.clone(), ..Default::default() };
    if n.words.is_empty() {
        n.words = html(&f.name);
    }
    if !same {
        (n.category, n.condition) = (x.category.clone(), x.condition.clone());
    }
    if f.ext.is_empty() {
        ensure!(!n.zip.is_empty(), "eBay wants to know where it ships from. Fill in your address first, under Settings, Shipping.");
        ensure!(n.count > 0, "There is none left to sell.");
        let fee = e.sell("", &n, true)?.1;
        if fee > f.fee {
            return Ok(Done { fee, ..Default::default() });
        }
    }
    let ext = e.sell(&f.ext, &n, false)?.0;
    ensure!(!ext.is_empty(), "eBay didn't say what it did. Look at your listings there.");
    Ok(Done { url: format!("https://www.ebay.com/itm/{ext}"), ext, note: note.into(), fee: 0 })
}

/// Shows it to buyers or hides it, and leaves everything else about it as it is.
fn show(s: &App, k: &Value, f: &Front, on: bool, count: i64) -> Result<String> {
    let fine = |a: &crate::web::Answer| { ensure!(a.ok(), "{} didn't change that. {}", name(&f.store), crate::sites::says(&a.json())); Ok(f.ext.clone()) };
    let id = encode(&f.ext);
    match f.store.as_str() {
        "ebay" if on => s.ebay.again(&f.ext, count),
        "ebay" => s.ebay.end(&f.ext).map(|()| f.ext.clone()),
        "woo" => fine(&woo_ask(k, "PUT", &format!("products/{id}"), &[], Some(json!({ "status": if on { "publish" } else { "draft" } })))?),
        "squarespace" => fine(&squarespace(k, "POST", &format!("products/{id}"), None, Some(json!({ "isVisible": on })))?),
        "wix" if wix(k, "GET", "/stores/v3/provision/version", None)?.json()["catalogVersion"] == "V3_CATALOG" => {
            let was = wix(k, "GET", &format!("/stores/v3/products/{id}"), None)?.json()["product"]["revision"].clone();
            fine(&wix(k, "PATCH", &format!("/stores/v3/products/{id}"), Some(json!({ "product": { "id": f.ext, "revision": was, "visible": on } })))?)
        }
        "wix" => fine(&wix(k, "PATCH", &format!("/stores/v1/products/{id}"), Some(json!({ "product": { "visible": on } })))?),
        "shopify" => {
            let v = s.passes.graph(k, "mutation($p:ProductUpdateInput!){productUpdate(product:$p){product{id} userErrors{message}}}", json!({ "p": { "id": f.ext, "status": if on { "ACTIVE" } else { "DRAFT" } } }))?;
            let w = crate::stores::s(&v["productUpdate"]["userErrors"][0]["message"]);
            ensure!(w.is_empty(), "Shopify didn't change that. {}", crate::web::cut(&w));
            Ok(f.ext.clone())
        }
        _ => bail!("{} doesn't let an app do that.", name(&f.store)),
    }
}

impl Db {
    pub fn fronts(&self) -> Result<Vec<Front>> {
        let mut q = self.conn.prepare("SELECT item,store,ext,url,name,words,price,live,note,at,away,more FROM fronts ORDER BY item,store")?;
        let v = q.query_map([], |r| Ok(Front { item: r.get(0)?, store: r.get(1)?, ext: r.get(2)?, url: r.get(3)?, name: r.get(4)?, words: r.get(5)?, price: r.get(6)?, live: r.get(7)?, note: r.get(8)?, at: r.get(9)?, away: r.get(10)?, more: serde_json::from_str(&r.get::<_, String>(11)?).unwrap_or_default(), photo: false, fee: 0 }))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    /// Why a part didn't go up by itself: what it was like then, and what was wrong.
    fn front_woes(&self) -> Result<Vec<(i64, String, String, String)>> {
        let mut q = self.conn.prepare("SELECT item,store,was,woe FROM front_woes")?;
        let v = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    /// The parts that may go up in a store by themselves: something to sell, at a price, with a photo of the seller's own.
    fn front_due(&self, store: &str) -> Result<Vec<Item>> {
        let there: HashSet<i64> = self.fronts()?.iter().filter(|f| f.store == store).map(|f| f.item).chain(self.listings(store)?.iter().map(|l| l.item)).collect();
        let woes = self.front_woes()?;
        let kits: HashSet<i64> = self.kits()?.keys().copied().collect();
        let mut out = vec![];
        for i in self.items()?.into_iter().filter(|i| i.deleted.is_none() && !i.sample && !there.contains(&i.id) && cents(&i.price) > 0 && i.photo.starts_with('m')) {
            if woes.iter().any(|w| w.0 == i.id && w.1 == store && w.2 == looks(&i)) || (i.count < 1 && !kits.contains(&i.id)) || self.left_of(i.id)? < 1 {
                continue;
            }
            out.push(i);
        }
        Ok(out)
    }
}

/// What matters about a part for its place in a store. As long as it is the same, a try that failed isn't made again.
fn looks(i: &Item) -> String {
    [&i.name, &i.brand, &i.part_no, &i.price, &i.photo, &i.condition, &i.category, &i.kind].map(|s| s.as_str()).join("|")
}
fn cents(price: &str) -> i64 {
    price.trim().parse::<f64>().ok().filter(|p| *p > 0.0 && *p < 1e7).map_or(0, |p| (p * 100.0).round() as i64)
}

#[derive(Serialize)]
pub struct Shown {
    list: Vec<Front>,
    /// The stores where parts go up by themselves.
    auto: Vec<&'static str>,
    woes: Vec<(i64, String, String)>,
}

#[tauri::command(async)]
pub fn fronts(s: St) -> Out<Shown> {
    say(s.with(|d| {
        if d.mockup() {
            return Ok(Shown { list: vec![], auto: vec![], woes: vec![] });
        }
        Ok(Shown { list: d.fronts()?, auto: ABLE.into_iter().filter(|x| d.number(&format!("front_{x}"), 0) == 1).collect(), woes: d.front_woes()?.into_iter().map(|w| (w.0, w.1, w.3)).collect() })
    }))
}

/// Puts a part up, or changes it there, because somebody pressed the button on exactly this.
#[tauri::command(async)]
pub fn front_put(app: AppHandle, s: St, mut front: Front) -> Out<Front> {
    let r = say(go(&s, &mut front, false))?;
    let _ = app.emit("fronts", ());
    Ok(r)
}

fn go(s: &App, f: &mut Front, fresh: bool) -> Result<Front> {
    ensure!(ABLE.contains(&f.store.as_str()), "{} doesn't let an app put parts up.", name(&f.store));
    f.name = f.name.split_whitespace().collect::<Vec<_>>().join(" ");
    ensure!(!f.name.is_empty(), "It needs a name.");
    ensure!(f.price > 0, "It needs a price.");
    ensure!(crate::linked(s, &f.store), "Connect {} first.", name(&f.store));
    let k = if f.store == "ebay" { Value::Null } else { keys::get(&f.store)?.with_context(|| format!("Connect {} first.", name(&f.store)))? };
    // One at a time, so that two presses don't make two of them.
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (i, left, was) = s.with(|d| {
        if d.mockup() {
            bail!(MOCKUP);
        }
        let i = d.get(f.item)?.context("This part is gone.")?;
        let left = d.left_of(f.item)?;
        Ok((i, left, d.fronts()?.into_iter().find(|w| w.item == f.item && w.store == f.store)))
    })?;
    ensure!(!i.sample, "This part is made up.");
    let sku = [&i.sku, &i.part_no, &i.no].into_iter().find(|x| !x.trim().is_empty()).cloned().unwrap_or_default();
    if let Some(w) = &was {
        ensure!(!w.away || f.store != "ebay", "It's off eBay because there is none left. Add some to the count first, and it goes back.");
        (f.ext, f.url) = (w.ext.clone(), w.url.clone());
    } else {
        if !fresh {
            // Whatever is there by now has to be known, or it would be there twice.
            crate::stock::look(s, &f.store)?;
        }
        if s.with(|d| d.sold_there(&f.store, f.item))? {
            bail!("{} has this part already. Its listing has the same number.", name(&f.store));
        }
    }
    let old: String = s.with(|d| Ok(d.conn.query_row("SELECT photo FROM fronts WHERE item=?1 AND store=?2", params![f.item, f.store], |r| r.get(0)).unwrap_or_default()))?;
    // A photo that is there already doesn't go twice.
    let picture = if f.photo && old != i.photo { crate::photos::bytes(s, f.item)? } else { None };
    let sent = picture.is_some();
    let m = More { sku, count: left, picture };
    let done = if f.store == "ebay" { ebay(&s.ebay, &i, was.as_ref(), f, m, &crate::station::from(s).0)? } else { put(&s.passes, &k, f, &m)? };
    if done.ext.is_empty() {
        // Only a price so far.
        f.fee = done.fee;
        return Ok(f.clone());
    }
    let kept = if sent && done.note.is_empty() { i.photo.clone() } else { old };
    (f.ext, f.url, f.note, f.at, f.fee, f.away) = (done.ext, if https(&done.url).is_some() { done.url } else { String::new() }, done.note, crate::db::now(), 0, false);
    s.with(|d| {
        d.conn.execute("INSERT INTO fronts(item,store,ext,url,name,words,price,live,photo,note,at,born,more) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?11,?12) ON CONFLICT(item,store) DO UPDATE SET ext=?3,url=?4,name=?5,words=?6,price=?7,live=?8,photo=?9,note=?10,at=?11,more=?12,away=0",
            params![f.item, f.store, f.ext, f.url, f.name, f.words, f.price, f.live, kept, f.note, f.at, serde_json::to_string(&f.more)?])?;
        d.conn.execute("DELETE FROM front_woes WHERE item=?1 AND store=?2", params![f.item, f.store])?;
        // eBay's number for the kind of thing is worth keeping with the part.
        if !f.more.category.is_empty() {
            d.conn.execute("UPDATE items SET category=?1, condition=?2 WHERE id=?3", params![f.more.category, f.more.condition, f.item])?;
        }
        Ok(())
    })?;
    if was.is_none() {
        crate::stock::AGAIN.store(true, std::sync::atomic::Ordering::SeqCst);
    }
    Ok(f.clone())
}

#[derive(Serialize)]
pub struct Asked {
    /// eBay's kinds of things that fit, the likeliest first.
    kinds: Vec<(String, String)>,
    /// What eBay has to know: the question, what the part says to it, and the answers eBay has in its list.
    wants: Vec<(String, String, Vec<String>)>,
}

/// What eBay calls such a thing, and what it wants to know about it. Without a number it looks for one.
#[tauri::command(async)]
pub fn front_ask(s: St, item: i64, name: String, category: String) -> Out<Asked> {
    say((|| {
        let i = s.with(|d| { if d.mockup() { bail!(MOCKUP); } d.get(item) })?.context("This part is gone.")?;
        let kinds = s.ebay.categories(if name.trim().is_empty() { &i.name } else { name.trim() })?;
        let category = if category.is_empty() { kinds.first().map(|k| k.0.clone()).unwrap_or_default() } else { category };
        let wants = if category.is_empty() { vec![] } else { s.ebay.wants(&category)? };
        Ok(Asked { kinds, wants: wants.into_iter().map(|(q, a)| { let k = known(&i, &q); (q, k, a) }).collect() })
    })())
}

/// Switches it on or off for a store that parts go up by themselves. It needs the stock counts, because those keep it
/// right from there on.
#[tauri::command(async)]
pub fn front_auto(s: St, store: String, on: bool) -> Out<()> {
    say((|| {
        ensure!(ABLE.contains(&store.as_str()) && crate::linked(&s, &store), "Connect that store first.");
        s.with(|d| {
            if d.mockup() {
                bail!(MOCKUP);
            }
            ensure!(!on || d.number(&format!("stock_{store}"), 0) == 1, "Switch the stock counts on for {} first.", name(&store));
            d.conn.execute("DELETE FROM front_woes WHERE store=?", [&store])?;
            d.set(&format!("front_{store}"), if on { "1" } else { "0" })
        })
    })())
}

/// How many would go up by themselves right now.
#[tauri::command(async)]
pub fn front_ready(s: St, store: String) -> Out<usize> {
    say(s.with(|d| if d.mockup() { Ok(0) } else { Ok(d.front_due(&store)?.len()) }))
}

/// Parts in one go. The rest follows in the next one, so that orders and counts aren't kept waiting.
const AT_ONCE: usize = 10;

/// Puts up what is new, hides what is sold out, and brings back what there is more of. stock.rs calls it after it has
/// put the counts right.
pub fn keep(app: &AppHandle) {
    let s = app.state::<App>();
    let mut any = false;
    for store in ABLE {
        let on = |k: &str| s.with(|d| Ok(!d.mockup() && d.number(&format!("{k}_{store}"), 0) == 1)).unwrap_or(false);
        if !on("front") || !on("stock") || !crate::linked(&s, store) || s.stock_woes.lock().unwrap().contains_key(store) {
            continue;
        }
        any |= turn(&s, store).unwrap_or(false);
        for i in s.with(|d| d.front_due(store)).unwrap_or_default().into_iter().take(AT_ONCE) {
            let r = by_itself(&s, store, &i);
            any = true;
            if let Err(e) = r {
                let e = e.to_string();
                // The internet being away isn't the part's fault.
                if e.contains("reach") || e.contains("answer") {
                    break;
                }
                let _ = s.with(|d| Ok(d.conn.execute("INSERT OR REPLACE INTO front_woes(item,store,was,woe,at) VALUES(?1,?2,?3,?4,?5)", params![i.id, store, looks(&i), e, crate::db::now()])?));
            }
        }
    }
    if any {
        let _ = app.emit("fronts", ());
    }
}

fn by_itself(s: &App, store: &str, i: &Item) -> Result<()> {
    let (name, words) = plain(i);
    let mut f = Front { item: i.id, store: store.into(), name, words, price: cents(&i.price), live: true, photo: true, ..Default::default() };
    if store == "ebay" {
        f.more = Extra { category: i.category.clone(), condition: i.condition.clone(), answers: BTreeMap::new() };
    }
    let f = go(s, &mut f, true)?;
    if f.fee > 0 {
        bail!("eBay wants ${} for this one, so it waits for you.", money(f.fee));
    }
    Ok(())
}

/// Hides what is sold out and shows what is back. Gives back whether anything changed.
fn turn(s: &App, store: &str) -> Result<bool> {
    let (mut hide, mut back) = (vec![], vec![]);
    s.with(|d| {
        let stuck: HashSet<String> = d.listings(store)?.into_iter().filter(|l| l.want == 0 && !l.woe.is_empty()).map(|l| l.ext).collect();
        for f in d.fronts()?.into_iter().filter(|f| f.store == store) {
            let left = if d.get(f.item)?.is_some_and(|i| i.deleted.is_none()) { d.left_of(f.item)? } else { 0 };
            if left < 1 && f.live && !f.away && (store != "ebay" || stuck.contains(&f.ext)) {
                // eBay shows 0 by itself when the seller has that switched on there. Only otherwise it comes down.
                hide.push(f);
            } else if left > 0 && f.away {
                back.push((f, left));
            }
        }
        // The same care as with the counts: a shelf that is suddenly empty everywhere is more likely a mistake.
        let all = d.fronts()?.iter().filter(|f| f.store == store && !f.away).count();
        if hide.len() > 5 && hide.len() * 2 > all {
            hide.clear();
        }
        Ok(())
    })?;
    let any = !hide.is_empty() || !back.is_empty();
    if any {
        crate::stock::AGAIN.store(true, std::sync::atomic::Ordering::SeqCst);
    }
    let k = keys::get(store)?.unwrap_or_default();
    for (f, on, left) in hide.into_iter().map(|f| (f, false, 0)).chain(back.into_iter().map(|(f, n)| (f, true, n))) {
        let r = show(s, &k, &f, on, left);
        s.with(|d| {
            match &r {
                Ok(ext) => d.conn.execute("UPDATE fronts SET away=?1, ext=?2, url=CASE WHEN store='ebay' THEN 'https://www.ebay.com/itm/'||?2 ELSE url END, note='' WHERE item=?3 AND store=?4", params![!on, ext, f.item, f.store])?,
                Err(e) => d.conn.execute("UPDATE fronts SET note=?1 WHERE item=?2 AND store=?3", params![e.to_string(), f.item, f.store])?,
            };
            Ok(())
        })?;
    }
    Ok(any)
}

/// Forgets that a part is up in a store. The store itself stays as it is.
#[tauri::command(async)]
pub fn front_forget(app: AppHandle, s: St, item: i64, store: String) -> Out<()> {
    say(s.with(|d| { d.conn.execute("DELETE FROM fronts WHERE item=?1 AND store=?2", params![item, store])?; Ok(()) }))?;
    let _ = app.emit("fronts", ());
    Ok(())
}

/// Opens it in the browser.
#[tauri::command(async)]
pub fn front_open(s: St, item: i64, store: String) -> Out<()> {
    let f = say(s.with(|d| d.fronts()))?.into_iter().find(|f| f.item == item && f.store == store);
    let url = f.map(|f| f.url).filter(|u| https(u).is_some()).ok_or("The store didn't say where it is.")?;
    crate::browse(&url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_safe_on_a_page() {
        assert_eq!(html("Fits <b>LG</b> & GE\nNew\n\n\nTwo"), "<p>Fits &lt;b&gt;LG&lt;/b&gt; &amp; GE<br>New</p><p>Two</p>");
        assert_eq!((money(2405), money(5)), ("24.05".into(), "0.05".into()));
    }

    #[test]
    fn the_words_say_each_thing_once() {
        let i = Item { name: "Whirlpool door bin".into(), brand: "Whirlpool".into(), part_no: "WPW10321304".into(), alt: "W10321304\nAP6019471".into(), condition: "1000".into(), ..Default::default() };
        assert_eq!(plain(&i), ("Whirlpool door bin WPW10321304".into(), "Part number: WPW10321304\nBrand: Whirlpool\nCondition: New\n\nAlso known as: W10321304, AP6019471".into()));
        assert_eq!(title(&"word ".repeat(30)).chars().count(), 79);
        assert_eq!((cents("24.99"), cents(""), cents("-1")), (2499, 0, 0));
    }

    #[test]
    fn only_finished_parts_go_up_by_themselves() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Db::open(dir.path()).unwrap();
        let mut add = |name: &str, price: &str, count: i64, photo: &str| {
            let i = d.add(Item { name: name.into(), part_no: name.into(), price: price.into(), count, ..Default::default() }, "test").unwrap();
            d.conn.execute("UPDATE items SET photo=? WHERE id=?", params![photo, i.id]).unwrap();
            i.id
        };
        let a = add("A1", "10", 2, "m1");
        for (n, p, c, f) in [("B1", "", 2, "m1"), ("C1", "10", 0, "m1"), ("D1", "10", 2, "w1"), ("E1", "10", 2, "")] {
            add(n, p, c, f);
        }
        let due = |d: &Db| d.front_due("wix").unwrap().iter().map(|i| i.id).collect::<Vec<_>>();
        assert_eq!(due(&d), [a]);
        // One that failed waits until something about it changes.
        d.conn.execute("INSERT INTO front_woes VALUES(?1,'wix',?2,'no','')", params![a, looks(&d.get(a).unwrap().unwrap())]).unwrap();
        assert!(due(&d).is_empty());
        d.conn.execute("UPDATE items SET price='11' WHERE id=?", [a]).unwrap();
        assert_eq!(due(&d), [a]);
        d.conn.execute("INSERT INTO fronts(item,store,ext,name,words,price,live,at,born) VALUES(?1,'wix','x','A','',1100,1,'','')", [a]).unwrap();
        assert!(due(&d).is_empty() && d.front_due("woo").unwrap().len() == 1);
    }

    #[test]
    fn a_form_has_its_fields_before_the_file() {
        let Body::Bytes(kind, b) = form("file", &[("key".into(), "a/b".into())], b"JPEG") else { panic!() };
        let (t, line) = (String::from_utf8(b).unwrap(), kind.split("boundary=").nth(1).unwrap().to_string());
        assert!(t.starts_with(&format!("--{line}\r\n")) && t.ends_with(&format!("\r\n\r\nJPEG\r\n--{line}--\r\n")));
        assert!(t.find("name=\"key\"").unwrap() < t.find("name=\"file\"").unwrap());
    }
}
