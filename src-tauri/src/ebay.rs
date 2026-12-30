//! The linked eBay account: signing in, sending drafts and asking what has sold.
//!
//! eBay lets an app in with keys that belong to the person using it, so nothing here is built in.
//! The keys and the sign-in stay in the system's own password store.

use crate::orders::{FromStore, Order};
use crate::stock::Listing;
use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const SCOPES: &str = "https://api.ebay.com/oauth/api_scope https://api.ebay.com/oauth/api_scope/sell.inventory https://api.ebay.com/oauth/api_scope/sell.fulfillment";
/// What sign-ins before 0.5.3 asked for. They go on working, without changing counts.
const OLDER: &str = "https://api.ebay.com/oauth/api_scope/sell.inventory https://api.ebay.com/oauth/api_scope/sell.fulfillment";
const MARKET: &str = "EBAY_US";

#[derive(Clone, Default, Serialize, Deserialize)]
struct Keys {
    id: String,
    secret: String,
    ru_name: String,
    refresh: String,
}

#[derive(Default)]
pub struct Ebay {
    /// Typed in, but not signed in yet, with the word that has to come back with the answer.
    pending: Mutex<Option<(Keys, String)>>,
    token: Mutex<Option<(String, Instant)>>,
    /// A pass for looking at what is for sale. It comes from the keys alone.
    shopper: Mutex<Option<(String, Instant)>>,
}

/// Test builds can talk to a stand-in. Released ones can't.
fn host(real: &str) -> String {
    #[cfg(debug_assertions)]
    if let Ok(h) = std::env::var("OPENSHIP_EBAY") {
        return h;
    }
    format!("https://{real}.ebay.com")
}

mod store {
    use super::*;

    #[cfg(debug_assertions)]
    fn file() -> Option<std::path::PathBuf> {
        std::env::var_os("OPENSHIP_EBAY_KEYS").map(Into::into)
    }
    fn entry() -> Result<keyring::Entry> {
        keyring::Entry::new("OpenShip", "ebay").map_err(refused)
    }
    fn refused(_: keyring::Error) -> anyhow::Error {
        anyhow!("Your system's password store isn't available, so the app has nowhere safe to keep your eBay sign-in.")
    }

    pub fn get() -> Result<Option<Keys>> {
        #[cfg(debug_assertions)]
        if let Some(f) = file() {
            return Ok(std::fs::read(f).ok().and_then(|b| serde_json::from_slice(&b).ok()));
        }
        match entry()?.get_password() {
            Ok(s) => Ok(serde_json::from_str(&s).ok()),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(refused(e)),
        }
    }
    pub fn put(k: &Keys) -> Result<()> {
        let s = serde_json::to_string(k)?;
        #[cfg(debug_assertions)]
        if let Some(f) = file() {
            return Ok(std::fs::write(f, s)?);
        }
        entry()?.set_password(&s).map_err(refused)
    }
    pub fn clear() -> Result<()> {
        #[cfg(debug_assertions)]
        if let Some(f) = file() {
            let _ = std::fs::remove_file(f);
            return Ok(());
        }
        match entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(refused(e)),
        }
    }
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| b.get(i + 1..i + 3)).flatten().and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok());
        out.push(hex.unwrap_or(if b[i] == b'+' { b' ' } else { b[i] }));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// What eBay put in the address of the page it ended on.
fn answer(address: &str, state: &str) -> Result<String> {
    let query = address.trim().split_once('?').map_or("", |a| a.1);
    let get = |k: &str| query.split(['&', '#']).find_map(|p| p.split_once('=').filter(|p| p.0 == k)).map(|p| decode(p.1));
    let Some(code) = get("code").filter(|c| !c.is_empty()) else {
        bail!("That address doesn't have eBay's answer in it. Copy the whole address from the page that opens after you press Agree.");
    };
    if get("state").as_deref() != Some(state) {
        bail!("That address is from an older try. Press Back and sign in again.");
    }
    Ok(code)
}

fn web() -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .user_agent("OpenShip")
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(60)))
        .build()
        .into()
}

fn away<T>(r: std::result::Result<T, ureq::Error>) -> Result<T> {
    r.map_err(|_| anyhow!("Couldn't reach eBay. Check your internet and try again."))
}

/// eBay's own words for what went wrong, when it gives any.
fn reason(body: &str) -> String {
    let v: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    let e = &v["errors"][0];
    let said = [&e["longMessage"], &e["message"], &v["error_description"]].into_iter().find_map(|m| m.as_str());
    said.map_or(String::new(), |m| format!(" eBay said: {}", m.chars().take(200).collect::<String>()))
}

#[derive(Deserialize)]
struct Grant {
    access_token: String,
    expires_in: u64,
    #[serde(default)]
    refresh_token: String,
}

fn grant(k: &Keys, form: &[(&str, &str)]) -> Result<Grant> {
    use base64::Engine;
    let who = base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", k.id, k.secret));
    let mut r = away(web().post(format!("{}/identity/v1/oauth2/token", host("api"))).header("Authorization", format!("Basic {who}")).send_form(form.iter().copied()))?;
    let (ok, body) = (r.status().is_success(), away(r.body_mut().read_to_string())?);
    if ok {
        return serde_json::from_str(&body).context("eBay's answer didn't make sense. Try again.");
    }
    if body.contains("invalid_client") {
        bail!("eBay doesn't know those keys. Check the App ID and Cert ID, and that both are from Production.");
    }
    if (body.contains("invalid_grant") || body.contains("invalid_scope")) && form[0].1 == "refresh_token" {
        bail!("Your eBay sign-in has ended. Unlink the account and link it again.");
    }
    bail!("eBay didn't accept the sign-in. Try again.{}", reason(&body));
}

/// The app's own part of eBay's older interface, which is the only one that can change listings made on eBay itself.
fn between<'a>(x: &'a str, tag: &str) -> Vec<&'a str> {
    let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
    let (mut out, mut rest) = (vec![], x);
    while let Some(a) = rest.find(&open) {
        let Some(b) = rest[a..].find(&close) else { break };
        out.push(&rest[a + open.len()..a + b]);
        rest = &rest[a + b + close.len()..];
    }
    out
}
fn first(x: &str, tag: &str) -> String {
    let t = between(x, tag).first().copied().unwrap_or("");
    let t = t.trim().trim_start_matches("<![CDATA[").trim_end_matches("]]>");
    t.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&#39;", "'").replace("&amp;", "&")
}
fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The listings on one page. One with several kinds in it gives one for each kind.
fn listed(x: &str) -> Vec<Listing> {
    let mut out = vec![];
    for i in between(x, "Item") {
        // An auction sells what it says, and its number can't be changed like this.
        if first(i, "ListingType") == "Chinese" {
            continue;
        }
        let (kinds, own) = (between(i, "Variation"), i.split("<Variations>").next().unwrap_or(i));
        let (id, title, n) = (first(own, "ItemID"), first(own, "Title"), |x: &str, t: &str| first(x, t).parse::<i64>().ok());
        if id.is_empty() {
            continue;
        }
        if kinds.is_empty() {
            out.push(Listing { store: "ebay".into(), ext: id, sku: first(own, "SKU"), title, there: n(own, "QuantityAvailable").or_else(|| n(own, "Quantity")), ..Default::default() });
            continue;
        }
        for k in kinds {
            let sku = first(k, "SKU");
            let name = first(k, "VariationTitle");
            out.push(Listing { store: "ebay".into(), ext: format!("{id}/{sku}"), title: if name.is_empty() { title.clone() } else { name }, there: n(k, "Quantity").map(|q| (q - n(k, "QuantitySold").unwrap_or(0)).max(0)), sku, ..Default::default() });
        }
    }
    out
}

impl Ebay {
    fn older(&self, call: &str, inside: &str) -> Result<String> {
        let me = self.bearer()?;
        let body = format!("<?xml version=\"1.0\" encoding=\"utf-8\"?><{call}Request xmlns=\"urn:ebay:apis:eBLBaseComponents\"><ErrorLanguage>en_US</ErrorLanguage><WarningLevel>Low</WarningLevel>{inside}</{call}Request>");
        let mut r = away(web().post(format!("{}/ws/api.dll", host("api")))
            .header("X-EBAY-API-IAF-TOKEN", me.trim_start_matches("Bearer "))
            .header("X-EBAY-API-CALL-NAME", call)
            .header("X-EBAY-API-SITEID", "0")
            .header("X-EBAY-API-COMPATIBILITY-LEVEL", "1451")
            .header("Content-Type", "text/xml")
            .send(body))?;
        let text = away(r.body_mut().with_config().limit(30_000_000).read_to_string())?;
        if first(&text, "Ack") == "Failure" || !text.contains("<Ack>") {
            let all = between(&text, "Errors");
            let e = all.iter().find(|e| first(e, "SeverityCode") == "Error").or(all.first()).copied().unwrap_or("");
            // The sign-in was made before the app asked for this.
            if matches!(first(e, "ErrorCode").as_str(), "931" | "932" | "21917053" | "21916984") {
                bail!("eBay needs a new sign-in for this. Disconnect eBay and connect it again.");
            }
            let why = Some(first(e, "LongMessage")).filter(|m| !m.is_empty()).unwrap_or_else(|| first(e, "ShortMessage"));
            bail!("eBay didn't do that. {}", why.chars().take(200).collect::<String>());
        }
        Ok(text)
    }

    /// Everything that is for sale now at a fixed price.
    pub fn listings(&self) -> Result<Vec<Listing>> {
        let mut out = vec![];
        for page in 1..=100 {
            let x = self.older("GetMyeBaySelling", &format!("<ActiveList><Include>true</Include><Pagination><EntriesPerPage>200</EntriesPerPage><PageNumber>{page}</PageNumber></Pagination></ActiveList><DetailLevel>ReturnAll</DetailLevel>"))?;
            let list = between(&x, "ActiveList").first().copied().unwrap_or("").to_string();
            out.extend(listed(&list));
            if page >= first(&list, "TotalNumberOfPages").parse().unwrap_or(1) {
                break;
            }
        }
        Ok(out)
    }

    /// Makes up to four listings show `want` as left. One answer for each.
    pub fn put(&self, some: &[Listing]) -> Vec<Result<(), String>> {
        let one = |l: &Listing| {
            let sku = if l.ext.contains('/') { format!("<SKU>{}</SKU>", xml(&l.sku)) } else { String::new() };
            format!("<InventoryStatus><ItemID>{}</ItemID>{sku}<Quantity>{}</Quantity></InventoryStatus>", xml(l.ext.split('/').next().unwrap_or("")), l.want)
        };
        match self.older("ReviseInventoryStatus", &some.iter().map(one).collect::<String>()) {
            Ok(_) => some.iter().map(|_| Ok(())).collect(),
            // One that it doesn't take spoils the others, so each gets its own try.
            Err(_) if some.len() > 1 => some.iter().flat_map(|l| self.put(std::slice::from_ref(l))).collect(),
            Err(e) if some.iter().any(|l| l.want == 0) => vec![Err(format!("{e} To show 0, turn on “Out of stock” under Site preferences on eBay."))],
            Err(e) => vec![Err(e.to_string())],
        }
    }

    pub fn linked(&self) -> bool {
        store::get().is_ok_and(|k| k.is_some())
    }

    /// The page to sign in on.
    pub fn begin(&self, id: &str, secret: &str, ru_name: &str) -> Result<String> {
        let k = Keys { id: id.trim().into(), secret: secret.trim().into(), ru_name: ru_name.trim().into(), ..Default::default() };
        if k.id.is_empty() || k.secret.is_empty() || k.ru_name.is_empty() {
            bail!("Fill in all three.");
        }
        if k.id.contains("-SBX-") || k.secret.starts_with("SBX-") {
            bail!("Those are Sandbox keys, which are only for practice. Use the ones under Production.");
        }
        let mut state = [0u8; 16];
        getrandom::fill(&mut state).map_err(|_| anyhow!("Couldn't start. Try again."))?;
        let state: String = state.iter().map(|b| format!("{b:02x}")).collect();
        let url = format!(
            "{}/oauth2/authorize?client_id={}&response_type=code&redirect_uri={}&scope={}&state={state}",
            host("auth"), encode(&k.id), encode(&k.ru_name), encode(SCOPES)
        );
        *self.pending.lock().unwrap() = Some((k, state));
        Ok(url)
    }

    pub fn finish(&self, address: &str) -> Result<()> {
        let (mut k, state) = self.pending.lock().unwrap().clone().context("Start again from the keys.")?;
        let code = answer(address, &state)?;
        let g = grant(&k, &[("grant_type", "authorization_code"), ("code", &code), ("redirect_uri", &k.ru_name)])?;
        k.refresh = g.refresh_token;
        store::put(&k)?;
        *self.token.lock().unwrap() = Some((g.access_token, Instant::now() + Duration::from_secs(g.expires_in.saturating_sub(120))));
        *self.shopper.lock().unwrap() = None;
        *self.pending.lock().unwrap() = None;
        Ok(())
    }

    pub fn unlink(&self) -> Result<()> {
        store::clear()?;
        *self.token.lock().unwrap() = None;
        *self.shopper.lock().unwrap() = None;
        Ok(())
    }

    fn bearer(&self) -> Result<String> {
        let mut t = self.token.lock().unwrap();
        if let Some((s, _)) = t.as_ref().filter(|t| t.1 > Instant::now()) {
            return Ok(format!("Bearer {s}"));
        }
        let k = store::get()?.context("Link your eBay account first.")?;
        let ask = |scope: &str| grant(&k, &[("grant_type", "refresh_token"), ("refresh_token", &k.refresh), ("scope", scope)]);
        let g = ask(SCOPES).or_else(|e| ask(OLDER).map_err(|_| e))?;
        let s = format!("Bearer {}", g.access_token);
        *t = Some((g.access_token, Instant::now() + Duration::from_secs(g.expires_in.saturating_sub(120))));
        Ok(s)
    }

    /// Asks eBay's shop window, the way any buyer would see it.
    fn shop_window(&self, path: &str) -> Result<serde_json::Value> {
        let me = {
            let mut t = self.shopper.lock().unwrap();
            match t.as_ref().filter(|t| t.1 > Instant::now()) {
                Some((s, _)) => s.clone(),
                None => {
                    let k = store::get()?.context("Link your eBay account first.")?;
                    let g = grant(&k, &[("grant_type", "client_credentials"), ("scope", "https://api.ebay.com/oauth/api_scope")])?;
                    let s = format!("Bearer {}", g.access_token);
                    *t = Some((s.clone(), Instant::now() + Duration::from_secs(g.expires_in.saturating_sub(120))));
                    s
                }
            }
        };
        let mut r = away(web().get(format!("{}/buy/browse/v1/{path}", host("api"))).header("Authorization", &me).header("X-EBAY-C-MARKETPLACE-ID", MARKET).call())?;
        let body = away(r.body_mut().read_to_string())?;
        if !r.status().is_success() {
            bail!("eBay didn't look for that.{}", reason(&body));
        }
        Ok(serde_json::from_str(&body).unwrap_or_default())
    }

    /// The picture on a listing, by the listing's number. One with several choices is asked for as a group.
    pub fn listing_picture(&self, listing: &str) -> Result<String> {
        let v = self.shop_window(&format!("item/get_item_by_legacy_id?legacy_item_id={}", encode(listing))).or_else(|_| self.shop_window(&format!("item/get_items_by_item_group?item_group_id={}", encode(listing))).map(|v| v["items"][0].clone()))?;
        Ok(v["image"]["imageUrl"].as_str().unwrap_or("").to_string())
    }

    /// What is for sale under a part number: the title and the picture of each.
    pub fn for_sale(&self, part: &str) -> Result<Vec<(String, String)>> {
        let v = self.shop_window(&format!("item_summary/search?q={}&limit=5", encode(part)))?;
        let text = |v: &serde_json::Value| v.as_str().unwrap_or("").to_string();
        Ok(v["itemSummaries"].as_array().into_iter().flatten().map(|i| (text(&i["title"]), text(&i["image"]["imageUrl"]))).filter(|i| !i.1.is_empty()).collect())
    }

    /// Hands eBay the same file that the app saves. Ok holds how many became drafts, or None when
    /// eBay has the file but is still working through it.
    ///
    /// eBay's pages name FX_LISTING for this, which turns drafts away. FX_DRAFT is the one that takes them.
    pub fn send(&self, csv: Vec<u8>, wait: Duration) -> Result<Option<i64>> {
        let (web, me, tasks) = (web(), self.bearer()?, format!("{}/sell/feed/v1/task", host("api")));
        let mut r = away(
            web.post(&tasks)
                .header("Authorization", &me)
                .header("X-EBAY-C-MARKETPLACE-ID", MARKET)
                .send_json(serde_json::json!({ "feedType": "FX_DRAFT", "schemaVersion": "1.0" })),
        )?;
        if !r.status().is_success() {
            let why = reason(&away(r.body_mut().read_to_string())?);
            bail!("eBay didn't take the drafts. Press Save file and upload it on eBay instead.{why}");
        }
        let id = r.headers().get("location").and_then(|l| l.to_str().ok()?.rsplit('/').next().map(String::from));
        let id = id.filter(|i| !i.is_empty() && i.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))).context("eBay's answer didn't make sense. Nothing was sent.")?;

        let edge = "openship-7f3b1c9e5a2d4860";
        let mut body = format!("--{edge}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"drafts.csv\"\r\nContent-Type: text/csv\r\n\r\n").into_bytes();
        body.extend(csv);
        body.extend(format!("\r\n--{edge}--\r\n").bytes());
        let mut r = away(
            web.post(format!("{tasks}/{id}/upload_file"))
                .header("Authorization", &me)
                .header("X-EBAY-C-MARKETPLACE-ID", MARKET)
                .content_type(format!("multipart/form-data; boundary={edge}"))
                .send(&body[..]),
        )?;
        if !r.status().is_success() {
            let why = reason(&away(r.body_mut().read_to_string())?);
            bail!("eBay didn't take the drafts. Press Save file and upload it on eBay instead.{why}");
        }

        let until = Instant::now() + wait;
        while Instant::now() < until {
            std::thread::sleep(Duration::from_millis(1500).min(wait / 4));
            // From here eBay has the file, so a hiccup is no reason to say that sending failed.
            let Ok(mut r) = web.get(format!("{tasks}/{id}")).header("Authorization", &me).header("X-EBAY-C-MARKETPLACE-ID", MARKET).call() else { continue };
            let Ok(v) = r.body_mut().read_json::<serde_json::Value>() else { continue };
            let n = |k: &str| v["uploadSummary"][k].as_i64().unwrap_or(0);
            match v["status"].as_str().unwrap_or("") {
                "COMPLETED" if n("failureCount") == 0 => return Ok(Some(n("successCount"))),
                "COMPLETED" | "COMPLETED_WITH_ERROR" | "PARTIALLY_PROCESSED" if n("successCount") > 0 => {
                    bail!("eBay made {} of the drafts and turned {} away. Open Uploads on eBay to see which, and remove the ones that went through before you send again.", n("successCount"), n("failureCount"))
                }
                "COMPLETED" | "COMPLETED_WITH_ERROR" | "FAILED" | "ABORTED" => bail!("eBay turned the drafts away. Open Uploads on eBay to see why, or press Save file and upload it there."),
                _ => {}
            }
        }
        Ok(None)
    }

    /// Every order changed since `since`, which is a time like 2026-12-28T23:00:00Z.
    pub fn orders(&self, since: &str) -> Result<Vec<FromStore>> {
        let (web, me) = (web(), self.bearer()?);
        let mut out = vec![];
        for page in 0..50 {
            let filter = encode(&format!("lastmodifieddate:[{since}..]"));
            let mut r = away(web.get(format!("{}/sell/fulfillment/v1/order?filter={filter}&limit=200&offset={}", host("api"), page * 200)).header("Authorization", &me).call())?;
            let body = away(r.body_mut().read_to_string())?;
            if !r.status().is_success() {
                bail!("eBay didn't list your orders.{}", reason(&body));
            }
            let v: serde_json::Value = serde_json::from_str(&body).context("eBay's answer didn't make sense. Try again.")?;
            out.extend(v["orders"].as_array().into_iter().flatten().filter_map(crate::stores::from_ebay));
            if v["next"].as_str().is_none() {
                break;
            }
        }
        Ok(out)
    }

    /// Gives eBay the tracking number, which marks the order as shipped there.
    pub fn tell(&self, o: &Order) -> Result<()> {
        let items: Vec<_> = o.lines.iter().map(|l| serde_json::json!({ "lineItemId": l.ext, "quantity": l.count })).collect();
        // eBay takes letters and numbers only, and turns the whole thing away over a dash.
        let track: String = o.label.tracking.chars().filter(char::is_ascii_alphanumeric).collect();
        let body = serde_json::json!({ "lineItems": items, "shippedDate": chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S.000Z").to_string(), "shippingCarrierCode": o.label.carrier, "trackingNumber": track });
        let mut r = away(web().post(format!("{}/sell/fulfillment/v1/order/{}/shipping_fulfillment", host("api"), encode(&o.ext))).header("Authorization", self.bearer()?).send_json(body))?;
        if !r.status().is_success() {
            bail!("eBay didn't take the tracking number.{}", reason(&away(r.body_mut().read_to_string())?));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_is_for_sale() {
        let x = "<ItemArray><Item><ItemID>11</ItemID><ListingType>FixedPriceItem</ListingType><Quantity>9</Quantity><QuantityAvailable>7</QuantityAvailable><SKU>A&amp;B-1</SKU><Title>Pump &amp; motor</Title></Item>\
            <Item><ItemID>12</ItemID><ListingType>Chinese</ListingType><Quantity>1</Quantity><Title>Auction</Title></Item>\
            <Item><ItemID>13</ItemID><Title>Belt</Title><Quantity>12</Quantity><Variations><Variation><SKU>B-S</SKU><Quantity>5</Quantity><SellingStatus><QuantitySold>2</QuantitySold></SellingStatus><VariationTitle>Belt[Small]</VariationTitle></Variation><Variation><SKU>B-L</SKU><Quantity>4</Quantity></Variation></Variations></Item></ItemArray>";
        let all: Vec<_> = listed(x).into_iter().map(|l| (l.ext, l.sku, l.title, l.there)).collect();
        let is = |e: &str, s: &str, t: &str, n: i64| (e.to_string(), s.to_string(), t.to_string(), Some(n));
        assert_eq!(all, [is("11", "A&B-1", "Pump & motor", 7), is("13/B-S", "B-S", "Belt[Small]", 3), is("13/B-L", "B-L", "Belt", 4)]);
    }

    #[test]
    fn reads_the_address_ebay_ends_on() {
        let a = "https://signin.ebay.com/ws/eBayISAPI.dll?ThirdPartyAuthSucessFailure&isAuthSuccessful=true&state=abc&code=v%5E1.1%23i%5E1%23f%5E0%3D%3D&expires_in=299";
        assert_eq!(answer(a, "abc").unwrap(), "v^1.1#i^1#f^0==");
        assert!(answer(a, "other").is_err());
        assert!(answer("https://www.ebay.com", "abc").is_err());
        assert!(answer("%zz?code=", "abc").is_err());
        assert_eq!(decode(&encode("a b+c/é%")), "a b+c/é%");
    }

    #[test]
    fn asks_for_the_right_keys() {
        let e = Ebay::default();
        assert!(e.begin("a", "", "c").is_err());
        assert!(e.begin("Me-App-SBX-1", "SBX-2", "Me").is_err());
        let u = e.begin(" Me-App-PRD-1 ", "PRD-2", "Me-App-x").unwrap();
        assert!(u.contains("client_id=Me-App-PRD-1&response_type=code&redirect_uri=Me-App-x&scope=https%3A%2F%2Fapi.ebay.com%2Foauth%2Fapi_scope%20https"));
        assert!(!u.contains("PRD-2"));
    }

    /// Uses the real password store, which every Windows account has.
    #[cfg(windows)]
    #[test]
    fn keeps_and_forgets_the_sign_in() {
        assert!(store::get().unwrap().is_none());
        let k = Keys { id: "i".repeat(60), secret: "s".repeat(60), ru_name: "r".repeat(60), refresh: "v^1.1#".repeat(60) };
        store::put(&k).unwrap();
        assert_eq!(store::get().unwrap().unwrap().refresh, k.refresh);
        store::clear().unwrap();
        store::clear().unwrap();
        assert!(store::get().unwrap().is_none());
    }
}
