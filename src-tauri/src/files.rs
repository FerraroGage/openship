//! Spreadsheets in and out, and the file eBay turns into drafts.

use crate::db::Item;
use crate::orders::{Address, FromStore, Line, Parcel};
use anyhow::{bail, Context, Result};
use serde::Serialize;
use std::path::Path;


#[derive(Serialize)]
pub struct Sheet {
    pub path: String,
    pub headers: Vec<String>,
    pub sample: Vec<Vec<String>>,
    pub rows: usize,
    /// The column that looks right for name, brand, part number, count, place, notes, type, UPC,
    /// replaces, fits, other numbers, price, cost, supplier, SKU, weight, the three sides of the box, size, ASIN and how to pack it,
    /// in that order.
    pub guess: Vec<Option<usize>>,
}

pub fn load(path: &Path) -> Result<Vec<Vec<String>>> {
    if std::fs::metadata(path)?.len() > 50_000_000 {
        bail!("That file is too big. The limit is 50 MB.");
    }
    let raw = std::fs::read(path)?;
    if raw.starts_with(b"PK") || raw.starts_with(b"\xd0\xcf") {
        bail!("That is an Excel file. In Excel, use Save As and pick CSV, then import the CSV.");
    }
    // Excel on Windows still saves plain CSV in the old Windows letters.
    let text = match String::from_utf8(raw) {
        Ok(s) => s,
        Err(e) => {
            let raw = e.into_bytes();
            let enc = encoding_rs::Encoding::for_bom(&raw).map_or(encoding_rs::WINDOWS_1252, |b| b.0);
            enc.decode(&raw).0.into_owned()
        }
    };
    let text = text.trim_start_matches('\u{feff}');
    let first = text.lines().next().unwrap_or("");
    let sep = [b',', b';', b'\t'].into_iter().max_by_key(|s| first.bytes().filter(|b| b == s).count()).unwrap_or(b',');
    // max_by_key takes the last of equals, and a one-column file has none of them.
    let sep = if first.as_bytes().contains(&sep) { sep } else { b',' };
    let mut out = vec![];
    for r in csv::ReaderBuilder::new().has_headers(false).flexible(true).delimiter(sep).from_reader(text.as_bytes()).records() {
        let r: Vec<String> = r.context("That file isn't a spreadsheet I can read.")?.iter().map(|c| c.trim().to_string()).collect();
        if r.iter().any(|c| !c.is_empty()) {
            out.push(r);
        }
    }
    if out.len() < 2 {
        bail!("That file has no rows under its headings.");
    }
    Ok(out)
}

fn guess(headers: &[String]) -> Vec<Option<usize>> {
    let words: [&[&str]; 22] = [
        &["name", "item", "title", "product", "description"],
        &["brand", "manufacturer", "maker", "make"],
        &["part number", "part no", "part #", "mpn", "part", "model"],
        &["count", "quantity", "qty", "stock", "on hand"],
        &["place", "location", "bin", "shelf", "where"],
        &["notes", "note", "comment"],
        &["type", "part type", "kind"],
        &["upc", "gtin", "ean", "barcode", "bar code"],
        &["replaces", "replaced", "supersedes", "older numbers", "old part number"],
        &["fits", "fits models", "compatible", "models", "model numbers"],
        &["other numbers", "alternate", "cross reference", "other part numbers", "skualias"],
        &["price", "sell price", "selling price"],
        &["cost", "unit cost", "paid"],
        &["supplier", "vendor", "bought from", "distributor"],
        &["sku", "custom label", "custom label (sku)", "seller sku", "item sku", "variant sku"],
        // ShipStation has the weight twice, and this one is always in ounces.
        &["weightoz", "weight (oz)", "weight oz", "ounces", "weight"],
        // The box it ships in, the way ShipStation keeps it for each product.
        &["length", "box length"],
        &["width", "box width"],
        &["height", "box height"],
        &["size (in)", "size"],
        &["asin"],
        &["how to pack it", "packing note", "packing notes", "packing instructions"],
    ];
    let mut used = vec![];
    let mut out = vec![None; words.len()];
    // Whole matches first, so that "Item number" doesn't take the place of "Name".
    for whole in [true, false] {
        for (f, ws) in words.iter().enumerate() {
            if out[f].is_some() {
                continue;
            }
            out[f] = ws.iter().find_map(|w| {
                headers.iter().enumerate().position(|(n, h)| {
                    let h = h.to_lowercase();
                    !used.contains(&n) && if whole { h == *w } else { h.contains(w) }
                })
            });
            used.extend(out[f]);
        }
    }
    out
}

pub fn look(path: &Path) -> Result<Sheet> {
    let mut rows = load(path)?;
    let headers = rows.remove(0);
    Ok(Sheet {
        path: path.to_string_lossy().into(),
        guess: guess(&headers),
        rows: rows.len(),
        sample: rows.into_iter().take(3).collect(),
        headers,
    })
}

fn count(s: &str) -> Option<i64> {
    if s.is_empty() {
        return Some(1);
    }
    let n: f64 = s.replace([',', ' '], "").parse().ok()?;
    (n >= 0.0 && n.fract() == 0.0 && n < 1e9).then_some(n as i64)
}

/// Some sheets put a line or a semicolon between numbers.
pub fn numbers(s: &str) -> String {
    s.replace([';', '\n', '\r', '|'], ",")
}

/// "$1,024.50" is kept as 1024.50, and words are left out.
pub fn money(s: &str) -> String {
    let n = s.replace(['$', ',', ' '], "");
    if n.parse::<f64>().is_ok_and(|n| n.is_finite() && n >= 0.0) { n } else { String::new() }
}

/// How many ounces one of what a heading names is.
fn per(head: &str) -> f64 {
    let words: Vec<String> = head.to_lowercase().split(|c: char| !c.is_ascii_alphabetic()).map(Into::into).collect();
    let has = |l: &[&str]| words.iter().any(|w| l.contains(&w.as_str()));
    if has(&["oz", "ounce", "ounces"]) { 1.0 } else if has(&["lb", "lbs", "pound", "pounds"]) { 16.0 } else if has(&["kg", "kgs", "kilogram", "kilograms"]) { 35.274 } else if has(&["g", "gr", "gram", "grams"]) { 0.035274 } else { 1.0 }
}

/// "8", "8 oz", "1.5 lb" or "1 lb 4 oz" in ounces.
pub fn ounces(s: &str) -> Option<f64> {
    let low = s.to_lowercase().replace(',', "");
    if let Ok(n) = low.trim().parse::<f64>() {
        return (n > 0.0 && n < 100_000.0).then_some(n);
    }
    let mut all = 0.0;
    let mut rest = low.trim();
    while !rest.is_empty() {
        let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.'))?;
        let (n, after) = rest.split_at(end);
        let after = after.trim_start();
        let unit = after.split(|c: char| !c.is_alphabetic()).next().unwrap_or("");
        all += n.parse::<f64>().ok()?
            * match unit {
                "lb" | "lbs" | "pound" | "pounds" => 16.0,
                "oz" | "ozs" | "ounce" | "ounces" => 1.0,
                _ => return None,
            };
        rest = after[unit.len()..].trim_start_matches(|c: char| c == '.' || c.is_whitespace());
    }
    (all > 0.0 && all < 100_000.0).then_some(all)
}

/// The items, a line for each row that could not be used, and the box that one of a SKU ships in.
pub type Rows = (Vec<Item>, Vec<String>, Vec<(String, Parcel)>);
pub fn rows(path: &Path, cols: &[Option<usize>]) -> Result<Rows> {
    let (mut items, mut bad, mut boxes) = (vec![], vec![], vec![]);
    let all = load(path)?;
    let has = |f: usize| cols.get(f).copied().flatten().is_some();
    // A list with SKUs and no counts is about the products, and says nothing of how many there are.
    let uncounted = has(14) && !has(3);
    // A heading like "Weight (lb)" says what its bare numbers are.
    let each = cols.get(15).copied().flatten().and_then(|c| all.first()?.get(c)).map_or(1.0, |h| per(h));
    for (n, r) in all.into_iter().enumerate().skip(1) {
        let cell = |f: usize| cols.get(f).copied().flatten().and_then(|c| r.get(c)).cloned().unwrap_or_default();
        let sku = cell(14);
        let part_no = if cell(2).is_empty() { sku.clone() } else { cell(2) };
        let name = if cell(0).is_empty() { part_no.clone() } else { cell(0) };
        let oz = ounces(&cell(15)).map(|n| if cell(15).trim().parse::<f64>().is_ok() { n * each } else { n });
        let side = |f: usize| cell(f).parse::<f64>().ok().filter(|n| *n > 0.0 && *n <= 108.0);
        if let (false, Some(ounces), Some(long), Some(wide), Some(high)) = (sku.is_empty(), oz, side(16), side(17), side(18)) {
            boxes.push((sku.clone(), Parcel { ounces, long, wide, high }));
        }
        match (name.is_empty(), if uncounted { Some(-1) } else { count(&cell(3)) }) {
            (true, _) => bad.push(format!("Row {}: no name", n + 1)),
            (_, None) => bad.push(format!("Row {}: the count is “{}”", n + 1, cell(3))),
            (_, Some(count)) => items.push(Item {
                name, brand: cell(1), part_no, count, place: cell(4), notes: cell(5), kind: cell(6), upc: cell(7),
                replaces: numbers(&cell(8)), fits: numbers(&cell(9)), alt: numbers(&cell(10)), price: money(&cell(11)), cost: money(&cell(12)), supplier: cell(13), sku,
                weight: oz.map_or(String::new(), |n| ((n * 100.0).round() / 100.0).to_string()), size: cell(19), asin: cell(20), care: cell(21), ..Default::default()
            }),
        }
    }
    Ok((items, bad, boxes))
}

/// Orders from a file that a store lets you download. Amazon, eBay, Etsy, Shopify, TikTok Shop and Walmart all have
/// one, and each names its columns its own way. Rows with the same order number are one order.
pub fn orders(path: &Path) -> Result<Vec<FromStore>> {
    let mut all = load(path)?;
    // eBay puts an empty heading or a title above the real headings.
    let known = |h: &str| h.to_lowercase().replace(['-', '_'], " ").trim_start_matches('*').trim().to_string();
    let top = all.iter().take(5).position(|r| r.iter().any(|c| ORDER.contains(&known(c).as_str()))).context("I can't find an order number column in that file.")?;
    let heads: Vec<String> = all[top].iter().map(|h| known(h)).collect();
    all.drain(..=top);
    let col = |names: &[&str]| names.iter().find_map(|n| heads.iter().position(|h| h == n));
    let first = |lists: &[&[&str]]| lists.iter().find_map(|l| col(l));
    let c = [
        first(&[ORDER]),
        col(&["recipient name", "ship name", "ship to name", "shipping name", "buyer name", "full name", "customer name", "recipient", "name"]),
        col(&["ship address 1", "ship to address 1", "shipping address1", "shipping street", "shipping address 1", "street 1", "address 1", "ship address1", "address1", "address line 1"]),
        col(&["ship address 2", "ship to address 2", "shipping address2", "shipping address 2", "street 2", "address 2", "ship address2", "address2", "address line 2"]),
        col(&["ship city", "ship to city", "shipping city", "city"]),
        col(&["ship state", "ship to state", "shipping province", "shipping state", "state"]),
        col(&["ship postal code", "ship to zip", "shipping zip", "ship zipcode", "ship zip", "zip", "zip code", "zipcode", "postal code"]),
        col(&["ship country", "ship to country", "shipping country", "country"]),
        col(&["ship phone number", "ship to phone", "shipping phone", "customer phone number", "phone", "phone #"]),
        col(&["sku", "custom label", "lineitem sku", "custom label (sku)", "seller sku"]),
        col(&["product name", "item title", "item name", "lineitem name", "item description", "title", "product"]),
        col(&["quantity to ship", "quantity purchased", "quantity", "qty", "lineitem quantity", "number of items"]),
        col(&["item price", "sold for", "price", "lineitem price", "item cost", "sku unit original price"]),
        col(&["purchase date", "sale date", "order date", "created at", "created time", "date"]),
        col(&["variation details", "variations", "variation", "options"]),
        col(&["order item id", "transaction id", "item number", "listing id", "line#", "sku id"]),
        col(&["email", "buyer email", "customer email", "ship to email", "contact email"]),
        col(&["buyer note", "buyer notes", "buyer message", "customer note", "customer notes", "message from buyer", "notes from buyer", "notes"]),
        col(&["gift message"]),
    ];
    if c[10].is_none() {
        bail!("I can't find a column with the names of the things that sold.");
    }
    // TikTok explains its columns in the row under them, and puts every order in the file, also the ones that are gone.
    // Amazon says for each line what was paid for shipping and what was taken off, and Shopify once, in the first line of an order.
    let shipping = (col(&["shipping price"]), col(&["ship promotion discount"]), heads.iter().any(|h| h == "lineitem name").then(|| col(&["shipping"])).flatten());
    let tiktok = col(&["order substatus"]);
    let mut out: Vec<FromStore> = vec![];
    for r in all {
        let cell = |n: usize| c[n].and_then(|k| r.get(k)).map(|s| s.trim().trim_start_matches('\'').to_string()).unwrap_or_default();
        let (no, title) = (cell(0), cell(10));
        if no.is_empty() || title.is_empty() {
            continue;
        }
        if let Some(k) = tiktok {
            let is = r.get(k).map(|s| s.trim().to_lowercase()).unwrap_or_default();
            if !no.bytes().all(|b| b.is_ascii_digit()) || !(is.is_empty() || is.starts_with("awaiting") || is == "to ship") {
                continue;
            }
        }
        let count = self::count(&cell(11)).unwrap_or(1).max(1);
        let price = crate::web::cents(&serde_json::Value::String(cell(12).trim_end_matches(|c: char| c.is_alphabetic() || c == ' ').into())) / if heads.iter().any(|h| h == "quantity to ship" || h == "quantity purchased") { count } else { 1 };
        let line = Line { ext: cell(15), sku: cell(9), name: title, options: cell(14), count, price, ..Default::default() };
        let cash = |k: Option<usize>| k.and_then(|k| r.get(k)).map_or(0, |t| crate::web::cents(&serde_json::Value::String(t.clone())));
        let ship_paid = (cash(shipping.0) - cash(shipping.1).abs()).max(0) + cash(shipping.2);
        if let Some(o) = out.iter_mut().find(|o| o.no == no) {
            o.ship_paid += ship_paid;
            o.total += line.price * line.count;
            o.lines.push(line);
            continue;
        }
        let country = match cell(7).as_str() {
            "" | "USA" | "United States" => "US".to_string(),
            other => other.to_string(),
        };
        let state = if country == "US" { state(cell(5)) } else { cell(5) };
        out.push(FromStore {
            ext: no.clone(),
            no,
            mail: cell(16),
            said: cell(17),
            gift: cell(18),
            to: Address { name: cell(1), street1: cell(2), street2: cell(3), city: cell(4), state, zip: cell(6), country, phone: cell(8), ..Default::default() },
            total: line.price * line.count,
            ship_paid,
            placed: day(&cell(13)),
            lines: vec![line],
            ..Default::default()
        });
    }
    if out.is_empty() {
        bail!("There are no orders in that file.");
    }
    Ok(out)
}

/// Labels want two letters, and some files write a state out.
const STATES: [(&str, &str); 52] = [
    ("alabama", "AL"), ("alaska", "AK"), ("arizona", "AZ"), ("arkansas", "AR"), ("california", "CA"), ("colorado", "CO"), ("connecticut", "CT"), ("delaware", "DE"),
    ("district of columbia", "DC"), ("florida", "FL"), ("georgia", "GA"), ("hawaii", "HI"), ("idaho", "ID"), ("illinois", "IL"), ("indiana", "IN"), ("iowa", "IA"),
    ("kansas", "KS"), ("kentucky", "KY"), ("louisiana", "LA"), ("maine", "ME"), ("maryland", "MD"), ("massachusetts", "MA"), ("michigan", "MI"), ("minnesota", "MN"),
    ("mississippi", "MS"), ("missouri", "MO"), ("montana", "MT"), ("nebraska", "NE"), ("nevada", "NV"), ("new hampshire", "NH"), ("new jersey", "NJ"), ("new mexico", "NM"),
    ("new york", "NY"), ("north carolina", "NC"), ("north dakota", "ND"), ("ohio", "OH"), ("oklahoma", "OK"), ("oregon", "OR"), ("pennsylvania", "PA"), ("rhode island", "RI"),
    ("south carolina", "SC"), ("south dakota", "SD"), ("tennessee", "TN"), ("texas", "TX"), ("utah", "UT"), ("vermont", "VT"), ("virginia", "VA"), ("washington", "WA"),
    ("west virginia", "WV"), ("wisconsin", "WI"), ("wyoming", "WY"), ("puerto rico", "PR"),
];
pub fn state(s: String) -> String {
    STATES.iter().find(|x| x.0 == s.to_lowercase()).map_or(s, |x| x.1.into())
}

const ORDER: &[&str] = &["order id", "order number", "sales record number", "order#", "order no", "po#"];

/// Stores write dates in many ways. One that can't be read counts as today.
fn day(s: &str) -> String {
    let clock = |t: chrono::NaiveDateTime| t.format("%Y-%m-%dT%H:%M:%SZ").to_string();
    if let Ok(t) = chrono::DateTime::parse_from_rfc3339(s).or_else(|_| chrono::DateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S %z")) {
        return clock(t.naive_utc());
    }
    for f in ["%m/%d/%Y %I:%M:%S %p", "%m/%d/%Y %H:%M:%S"] {
        if let Ok(t) = chrono::NaiveDateTime::parse_from_str(s, f) {
            return clock(t);
        }
    }
    for f in ["%m/%d/%Y", "%m/%d/%y", "%Y-%m-%d", "%b-%d-%y", "%b %d, %Y"] {
        if let Ok(d) = chrono::NaiveDate::parse_from_str(s, f) {
            return clock(d.and_hms_opt(12, 0, 0).unwrap());
        }
    }
    crate::stores::ago(0)
}

fn save(path: &Path, bytes: Vec<u8>) -> Result<()> {
    std::fs::write(path, bytes).with_context(|| format!("Couldn't save to {}. Is it open in another app?", path.display()))
}

pub fn export(path: &Path, items: &[Item]) -> Result<()> {
    let mut w = csv::Writer::from_writer(b"\xef\xbb\xbf".to_vec());
    w.write_record(["Number", "Name", "Brand", "Part number", "Count", "Place", "Notes", "Type", "UPC", "Replaces", "Fits", "Other numbers", "Price", "Cost", "SKU", "ASIN", "Weight (oz)", "Size (in)", "Supplier", "How to pack it"])?;
    for i in items {
        w.write_record([&i.no, &i.name, &i.brand, &i.part_no, &i.count.to_string(), &i.place, &i.notes, &i.kind, &i.upc, &i.replaces, &i.fits, &i.alt, &i.price, &i.cost, &i.sku, &i.asin, &i.weight, &i.size, &i.supplier, &i.care])?;
    }
    save(path, w.into_inner()?)
}

/// A table from the screen, such as what to order.
pub fn table(path: &Path, rows: &[Vec<String>]) -> Result<()> {
    let mut w = csv::WriterBuilder::new().flexible(true).from_writer(b"\xef\xbb\xbf".to_vec());
    for r in rows {
        // A name that starts like a formula would be worked out by the spreadsheet, so it gets a mark in front.
        w.write_record(r.iter().map(|c| if c.starts_with(['=', '+', '@']) || c.starts_with('-') && c.parse::<f64>().is_err() { format!("'{c}") } else { c.clone() }))?;
    }
    save(path, w.into_inner()?)
}

/// eBay cuts nothing itself: a title over 80 characters fails the row.
pub fn title(i: &Item) -> String {
    let has = |all: &str, s: &str| all.to_lowercase().contains(&s.to_lowercase());
    let mut t = i.name.clone();
    if !i.brand.is_empty() && !has(&t, &i.brand) {
        t = format!("{} {t}", i.brand);
    }
    if !i.part_no.is_empty() && !has(&t, &i.part_no) && t.chars().count() + i.part_no.chars().count() < 80 {
        t = format!("{t} {}", i.part_no);
    }
    if t.chars().count() <= 80 {
        return t;
    }
    let cut: String = t.chars().take(80).collect();
    cut.rsplit_once(' ').map_or(cut.clone(), |c| c.0.to_string())
}

/// What still has to be filled in before eBay takes the item.
pub fn missing(i: &Item) -> Option<&'static str> {
    let price: Option<f64> = i.price.parse().ok();
    if !price.is_some_and(|p| p.is_finite() && (0.99..1e7).contains(&p)) {
        Some("price")
    } else if i.category.is_empty() || i.category.len() > 10 || !i.category.bytes().all(|b| b.is_ascii_digit()) {
        Some("category number")
    } else if i.count < 1 {
        Some("count")
    } else {
        None
    }
}


/// Same lines as the US template from Seller Hub, Reports, Create new drafts (version 0.0.2, Oct 2026).
pub fn drafts(items: &[Item]) -> Result<Vec<u8>> {
    if let Some((i, m)) = items.iter().find_map(|i| Some((i, missing(i)?))) {
        bail!("{} still needs a {m}.", i.name);
    }
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let mut w = csv::WriterBuilder::new().flexible(true).terminator(csv::Terminator::CRLF).from_writer(
        b"#INFO,Version=0.0.2,Template= eBay-draft-listings-template_US,,,,,,,,\r\n#INFO,,,,,,,,,,\r\n".to_vec(),
    );
    w.write_record([
        "Action(SiteID=US|Country=US|Currency=USD|Version=1193|CC=UTF-8)", "Custom label (SKU)", "Category ID", "Title",
        "UPC", "Price", "Quantity", "Item photo URL", "Condition ID", "Description", "Format",
    ])?;
    for i in items {
        let mut d = format!("<p>{}</p>", esc(&i.name));
        for (l, v) in [("Brand", &i.brand), ("Part number", &i.part_no)] {
            if !v.is_empty() {
                d += &format!("<p>{l}: {}</p>", esc(v));
            }
        }
        let price = format!("{:.2}", i.price.parse::<f64>()?);
        let cond = if i.condition.is_empty() { "3000" } else { &i.condition };
        w.write_record(["Draft", &i.no, &i.category, &title(i), "", &price, &i.count.to_string(), "", cond, &d, "FixedPrice"])?;
    }
    Ok(w.into_inner()?)
}

pub fn ebay(path: &Path, items: &[Item]) -> Result<()> {
    save(path, drafts(items)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(b: &[u8]) -> tempfile::NamedTempFile {
        let f = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(f.path(), b).unwrap();
        f
    }

    #[test]
    fn reads_messy_sheets() {
        let f = file("\u{feff}Item name;Qty;MPN;Location\r\n\"Fuse; 5A\";1,200;FK-1;Garage\r\n;3;AB-2;\r\nBolt;lots;;\r\n;;;\r\nNut;;;\r\n".as_bytes());
        let s = look(f.path()).unwrap();
        assert_eq!(s.guess[..6], [Some(0), None, Some(2), Some(1), Some(3), None]);
        assert_eq!(s.guess[6..], [None; 16]);
        assert_eq!(s.rows, 4);
        let (items, bad, _) = rows(f.path(), &s.guess).unwrap();
        assert_eq!(items.iter().map(|i| (i.name.as_str(), i.count)).collect::<Vec<_>>(), [("Fuse; 5A", 1200), ("AB-2", 3), ("Nut", 1)]);
        assert_eq!(bad.len(), 1);
        assert_eq!(look(file(b"Name,Place\nCaf\xe9 cup,Shelf\n").path()).unwrap().sample[0][0], "Café cup");
        assert!(look(file(b"PK\x03\x04").path()).is_err());
        assert!(look(file(b"Name\n").path()).is_err());
    }

    #[test]
    fn export_reads_back() {
        let i = Item { no: "WH-1001".into(), name: "A \"b\", c".into(), part_no: "7L".into(), count: 4, place: "Garage, shelf".into(), notes: "x\ny".into(), kind: "Drain pump".into(), sku: "S1".into(), upc: "045901893924".into(), alt: "AP1, PS2".into(), replaces: "6L, 5L".into(), fits: "M1".into(), price: "24.50".into(), cost: "9".into(), supplier: "Parts Depot".into(), care: "It breaks, wrap it twice.".into(), ..Default::default() };
        let f = file(b"");
        export(f.path(), std::slice::from_ref(&i)).unwrap();
        let s = look(f.path()).unwrap();
        let (r, _, _) = rows(f.path(), &s.guess).unwrap();
        assert_eq!((&r[0].name, &r[0].part_no, r[0].count, &r[0].place, &r[0].notes), (&i.name, &i.part_no, 4, &i.place, &i.notes));
        assert_eq!(r[0].care, i.care);
        assert_eq!((&r[0].kind, &r[0].upc, &r[0].alt, &r[0].replaces, &r[0].fits, &r[0].price, &r[0].cost, &r[0].supplier), (&i.kind, &i.upc, &i.alt, &i.replaces, &i.fits, &i.price, &i.cost, &i.supplier));
        // The first six alone are fine too.
        assert_eq!(rows(f.path(), &s.guess[..6]).unwrap().0[0].kind, "");
        let s = look(file(b"Description,Type,Barcode,Supersedes,Models,Part #,Our cost,List price\nPump,Drain pump,1,A;B,M1|M2,P-1,$9,\"$1,024.50\"\n").path()).unwrap();
        assert_eq!(s.guess, [0, 9, 5, 9, 9, 9, 1, 2, 3, 4, 9, 7, 6, 9, 9, 9, 9, 9, 9, 9, 9, 9].map(|n| (n < 9).then_some(n)));
        assert_eq!((numbers("A;B"), money("$1,024.50"), money("ask me")), ("A,B".into(), "1024.50".into(), String::new()));
    }

    #[test]
    fn products_from_shipstation() {
        // The columns of its product export, as its help pages list them.
        let f = file(b"SKU,Name,WarehouseLocation,WeightOz,Weight,Category,Tag1,CustomsDescription,ThumbnailUrl,UPC,FillSKU,Length,Width,Height,UseProductName,Active,ParentSKU,SKUAlias,Serial Number Required,ShouldTrackInventory,ItemWeight,Price,Cost\n2PK-SHOP-341241-BELT,Dryer belt (2 pack),A-04,8,8 oz,Belts,,,,012345678905,,7,5,5,FALSE,TRUE,,BELT-2,,,,18.88,4.10\nSHOP-W20190961-ICE,Ice maker,,,2 lb 3 oz,,,,,,,0,0,0,,TRUE,,,,,,,\n");
        let s = look(f.path()).unwrap();
        let (r, bad, boxes) = rows(f.path(), &s.guess).unwrap();
        assert!(bad.is_empty() && r.len() == 2);
        let i = &r[0];
        assert_eq!([&i.name, &i.sku, &i.part_no, &i.place, &i.weight, &i.upc, &i.alt, &i.price, &i.cost], ["Dryer belt (2 pack)", "2PK-SHOP-341241-BELT", "2PK-SHOP-341241-BELT", "A-04", "8", "012345678905", "BELT-2", "18.88", "4.10"]);
        // How many there are isn't in it, and nobody makes that up.
        assert_eq!((i.count, i.brand.as_str(), i.fits.as_str(), i.notes.as_str()), (-1, "", "", ""));
        assert_eq!(boxes, [("2PK-SHOP-341241-BELT".to_string(), Parcel { ounces: 8.0, long: 7.0, wide: 5.0, high: 5.0 })]);
        for (t, oz) in [("8", Some(8.0)), ("8 oz", Some(8.0)), ("1.5 lb", Some(24.0)), ("2 lbs 3 ounces", Some(35.0)), ("1 pound", Some(16.0)), ("", None), ("0", None), ("heavy", None), ("3 kg", None)] {
            assert_eq!(ounces(t), oz, "{t}");
        }
        assert_eq!(["Weight", "WeightOz", "Weight (lb)", "Weight in pounds", "Weight (g)", "Shipping weight"].map(per), [1.0, 1.0, 16.0, 16.0, 0.035274, 1.0]);
    }

    #[test]
    fn ebay_file_matches_the_template() {
        let mut i = Item { no: "WH-1004".into(), name: "Switch <x>".into(), brand: "Norrick".into(), part_no: "7L-2204-A".into(), count: 4, price: "24".into(), ..Default::default() };
        let f = file(b"");
        assert!(ebay(f.path(), std::slice::from_ref(&i)).is_err());
        i.category = "33710".into();
        ebay(f.path(), &[i.clone()]).unwrap();
        let t = std::fs::read_to_string(f.path()).unwrap();
        let l: Vec<_> = t.split("\r\n").collect();
        assert!(l[2].starts_with("Action(SiteID=US|Country=US|Currency=USD|Version=1193|CC=UTF-8),Custom label (SKU),Category ID,Title,UPC,Price,Quantity,"));
        assert_eq!(l[3], "Draft,WH-1004,33710,Norrick Switch <x> 7L-2204-A,,24.00,4,,3000,<p>Switch &lt;x&gt;</p><p>Brand: Norrick</p><p>Part number: 7L-2204-A</p>,FixedPrice");
        i.name = "word ".repeat(30);
        assert!(title(&i).chars().count() <= 80);
        for p in ["", "abc", "0", "NaN", "-4"] {
            i.price = p.into();
            assert_eq!(missing(&i), Some("price"));
        }
    }

    #[test]
    fn reads_orders_from_each_store() {
        // The headings that each store uses.
        let amazon = "order-id\torder-item-id\tpurchase-date\tbuyer-name\tsku\tproduct-name\tquantity-purchased\titem-price\trecipient-name\tship-address-1\tship-city\tship-state\tship-postal-code\tship-country\n112-1\t9\t2026-12-27T10:00:00-08:00\tX\tMUG\tEnamel Mug\t2\t28.00\tDana W\t1 Example St\tBoise\tID\t83702\tUS\n112-1\t10\t2026-12-27T10:00:00-08:00\tX\tCORK\tCoaster\t1\t9.50\tDana W\t1 Example St\tBoise\tID\t83702\tUS\n";
        let o = orders(file(amazon.as_bytes()).path()).unwrap();
        assert_eq!((o.len(), o[0].lines.len(), o[0].lines[0].price, o[0].total, o[0].placed.as_str(), o[0].to.zip.as_str()), (1, 2, 1400, 3750, "2026-12-27T18:00:00Z", "83702"));
        assert_eq!(o[0].ship_paid, 0);
        let amazon = "order-id\torder-item-id\tsku\tproduct-name\tquantity-purchased\titem-price\tshipping-price\tship-promotion-discount\n112-1\t9\tMUG\tEnamel Mug\t2\t28.00\t9.88\t\n112-1\t10\tCORK\tCoaster\t1\t9.50\t4.00\t-4.00\n112-2\t11\tCORK\tCoaster\t1\t9.50\t4.00\t4.00\n";
        let o = orders(file(amazon.as_bytes()).path()).unwrap();
        assert_eq!((o[0].total, o[0].ship_paid, o[1].ship_paid), (3750, 988, 0));
        let shopify = "Name,Order ID,Shipping,Shipping Method,Lineitem quantity,Lineitem name,Lineitem price,Lineitem sku\n#1,1,9.88,Standard,1,Mug,14.00,MUG\n#1,1,,,1,Coaster,9.50,CORK\n";
        let o = orders(file(shopify.as_bytes()).path()).unwrap();
        assert_eq!((o.len(), o[0].total, o[0].ship_paid), (1, 2350, 988));
        let ebay = ",,,\nSales Record Number,Order Number,Buyer Name,Ship To Name,Ship To Address 1,Ship To City,Ship To State,Ship To Zip,Item Title,Custom Label,Quantity,Sold For,Sale Date\n5,03-1,Q,Theo L,2 Example St,Asheville,NC,28801,Mug,WH-1001,1,$14.00,Dec-27-26\n";
        let o = orders(file(ebay.as_bytes()).path()).unwrap();
        assert_eq!((o[0].no.as_str(), o[0].to.name.as_str(), o[0].lines[0].sku.as_str(), o[0].total, o[0].placed.as_str()), ("03-1", "Theo L", "WH-1001", 1400, "2026-12-27T12:00:00Z"));
        let etsy = "Sale Date,Item Name,Quantity,Price,Order ID,Ship Name,Ship Address1,Ship City,Ship State,Ship Zipcode,Ship Country,Variations,SKU\n12/27/26,Mug,3,14.00,77,Imani B,3 Example St,Toledo,OH,43604,United States,Color:Blue,\n";
        let o = orders(file(etsy.as_bytes()).path()).unwrap();
        assert_eq!((o[0].lines[0].count, o[0].total, o[0].to.country.as_str(), o[0].lines[0].options.as_str()), (3, 4200, "US", "Color:Blue"));
        assert!(orders(file(b"a,b\n1,2\n").path()).is_err());
        let tiktok = "Order ID,Order Status,Order Substatus,SKU ID,Seller SKU,Product Name,Variation,Quantity,SKU Unit Original Price,Created Time,Recipient,Phone #,Country,State,City,Zipcode,Address Line 1,Address Line 2\nPlatform unique order ID.,Current order status.,Current order substatus.,Platform unique SKU ID.,Seller's own SKU.,Product name.,Variation.,SKU sold quantity.,Price.,Time.,Recipient name.,Phone.,Country.,State.,City.,Zip.,Address.,Address.\n576461234567890123,To ship,Awaiting shipment,17,BIN-1,Door bin,Default,2,14.00 USD,12/27/2026 10:15:00 AM,Theo L,5550100,United States,Idaho,Boise,83702,1 Example St,\n576461234567890124,Shipped,In transit,17,BIN-1,Door bin,Default,1,14.00 USD,12/26/2026 10:15:00 AM,Ann,5550100,United States,Idaho,Boise,83702,2 Example St,\n";
        let o = orders(file(tiktok.as_bytes()).path()).unwrap();
        assert_eq!((o.len(), o[0].no.as_str(), o[0].to.name.as_str(), o[0].to.state.as_str(), o[0].lines[0].sku.as_str(), o[0].total, o[0].placed.as_str()), (1, "576461234567890123", "Theo L", "ID", "BIN-1", 2800, "2026-12-27T10:15:00Z"));
    }
}
