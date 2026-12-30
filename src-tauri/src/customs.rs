//! The customs form for a box that leaves the country. What a part is, where it was made and its tariff code are
//! remembered, so the next form for the same part is filled in already. Nobody but the person can say that a form is
//! true, so each one waits for their name and their tick before a label can be bought.

use crate::db::{now, squash, Db};
use crate::orders::{Address, Line, Order};
use crate::{say, station, App, Out, St};
use anyhow::{bail, ensure, Context, Result};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use tauri::{AppHandle, Emitter, Manager};

pub const TABLES: &str = "
 CREATE TABLE IF NOT EXISTS goods(key TEXT PRIMARY KEY, words TEXT NOT NULL, origin TEXT NOT NULL, hs TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS customs(ord INTEGER PRIMARY KEY, form TEXT NOT NULL);";

/// What one kind of goods may be worth before the US wants an export filing for it.
const NO_FILING: i64 = 250_000;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Goods {
    pub key: String,
    /// What the store calls it. Only for the screen.
    pub name: String,
    pub sku: String,
    pub words: String,
    /// Two letters, such as MX.
    pub origin: String,
    pub hs: String,
    pub count: i64,
    /// Cents for one.
    pub price: i64,
    /// Ounces for one, or 0 when nobody knows.
    pub ounces: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Form {
    /// MERCHANDISE, GIFT, SAMPLE or RETURN_MERCHANDISE.
    pub kind: String,
    /// RETURN or ABANDON.
    pub back: String,
    /// DDU: the buyer pays the duties. DDP: the shop does.
    pub pays: String,
    /// Only when the order came without one.
    pub phone: String,
    /// The number of the store or the shop for taxes abroad, when there is one.
    pub tax: String,
    pub who: String,
    pub yes: bool,
    pub at: String,
    /// What the order was when it was signed. A change means that it has to be looked at again.
    pub of: String,
    pub goods: Vec<Goods>,
}

/// Countries that files of orders write out.
const NAMES: &[(&str, &str)] = &[
    ("canada", "CA"), ("mexico", "MX"), ("unitedkingdom", "GB"), ("greatbritain", "GB"), ("england", "GB"), ("scotland", "GB"), ("wales", "GB"), ("northernireland", "GB"), ("uk", "GB"), ("ireland", "IE"),
    ("australia", "AU"), ("newzealand", "NZ"), ("germany", "DE"), ("france", "FR"), ("spain", "ES"), ("portugal", "PT"), ("italy", "IT"), ("netherlands", "NL"), ("belgium", "BE"), ("luxembourg", "LU"),
    ("austria", "AT"), ("switzerland", "CH"), ("denmark", "DK"), ("sweden", "SE"), ("norway", "NO"), ("finland", "FI"), ("iceland", "IS"), ("poland", "PL"), ("czechrepublic", "CZ"), ("czechia", "CZ"),
    ("slovakia", "SK"), ("hungary", "HU"), ("romania", "RO"), ("bulgaria", "BG"), ("greece", "GR"), ("croatia", "HR"), ("slovenia", "SI"), ("estonia", "EE"), ("latvia", "LV"), ("lithuania", "LT"),
    ("malta", "MT"), ("cyprus", "CY"), ("turkey", "TR"), ("israel", "IL"), ("unitedarabemirates", "AE"), ("saudiarabia", "SA"), ("qatar", "QA"), ("kuwait", "KW"), ("southafrica", "ZA"), ("egypt", "EG"),
    ("nigeria", "NG"), ("kenya", "KE"), ("india", "IN"), ("japan", "JP"), ("southkorea", "KR"), ("korea", "KR"), ("china", "CN"), ("hongkong", "HK"), ("taiwan", "TW"), ("singapore", "SG"),
    ("malaysia", "MY"), ("thailand", "TH"), ("vietnam", "VN"), ("philippines", "PH"), ("indonesia", "ID"), ("brazil", "BR"), ("argentina", "AR"), ("chile", "CL"), ("colombia", "CO"), ("peru", "PE"),
    ("ecuador", "EC"), ("costarica", "CR"), ("panama", "PA"), ("guatemala", "GT"), ("dominicanrepublic", "DO"), ("jamaica", "JM"), ("bahamas", "BS"), ("trinidadandtobago", "TT"), ("bermuda", "BM"),
    ("puertorico", "PR"), ("guam", "GU"), ("usvirginislands", "VI"), ("virginislandsus", "VI"), ("americansamoa", "AS"), ("northernmarianaislands", "MP"),
    ("us", "US"), ("usa", "US"), ("unitedstates", "US"), ("unitedstatesofamerica", "US"),
];

/// The two letters of a country, whichever way it was written. What isn't known stays as it is.
pub fn code(country: &str) -> String {
    let plain = squash(country).to_lowercase();
    if plain.is_empty() {
        return "US".into();
    }
    match NAMES.iter().find(|(n, _)| *n == plain) {
        Some((_, c)) => (*c).into(),
        None => country.trim().to_uppercase(),
    }
}

/// Another country, a base abroad, or an island that the post treats like one. Puerto Rico needs no form.
pub fn needs(to: &Address) -> bool {
    match code(&to.country).as_str() {
        "PR" => false,
        "US" => matches!(to.state.trim().to_uppercase().as_str(), "AA" | "AE" | "AP" | "GU" | "VI" | "AS" | "MP" | "PW" | "FM" | "MH"),
        _ => true,
    }
}

fn key_of(l: &Line) -> String {
    let number = if l.part_no.trim().is_empty() { &l.sku } else { &l.part_no };
    let k = squash(number);
    if k.is_empty() { squash(&l.name) } else { k }.to_lowercase()
}

fn stamp(o: &Order) -> String {
    format!("{}\n{}", o.key, code(&o.to.country))
}

impl Form {
    /// What still has to be filled in, in words for the person.
    fn check(&self) -> Result<()> {
        ensure!(["MERCHANDISE", "GIFT", "SAMPLE", "RETURN_MERCHANDISE"].contains(&self.kind.as_str()), "Pick what is in the box.");
        ensure!(["RETURN", "ABANDON"].contains(&self.back.as_str()), "Pick what happens when it can't be delivered.");
        ensure!(["DDU", "DDP"].contains(&self.pays.as_str()), "Pick who pays the duties.");
        ensure!(!self.goods.is_empty(), "There is nothing in this box.");
        for g in &self.goods {
            let n = g.words.trim().chars().count();
            ensure!(g.words.chars().filter(|c| c.is_alphabetic()).count() >= 3 && n <= 100, "Say in a few plain words what “{}” is.", g.name);
            ensure!(g.origin.len() == 2 && g.origin.bytes().all(|b| b.is_ascii_uppercase()), "Pick where “{}” was made.", g.name);
            ensure!(g.price > 0, "Fill in what “{}” is worth. Customs wants a value, also for a gift.", g.name);
            ensure!(g.count > 0, "“{}” has no count.", g.name);
            let hs = digits(&g.hs);
            ensure!(hs.len() >= 6 && hs.len() <= 10, "Fill in the tariff code of “{}”, at least its first 6 digits.", g.name);
        }
        ensure!(self.who.chars().filter(|c| c.is_alphabetic()).count() >= 2, "Type your name.");
        ensure!(self.yes, "Tick that it's all true. Nobody else can say that for you.");
        Ok(())
    }

    /// The form as Shippo wants it. Every weight and value there is for all of one kind together.
    pub fn shippo(&self, o: &Order, box_ounces: f64) -> Result<Value> {
        self.check()?;
        let to = code(&o.to.country);
        let mut worth: HashMap<String, i64> = HashMap::new();
        for g in &self.goods {
            *worth.entry(digits(&g.hs)).or_default() += g.price * g.count;
        }
        if to != "CA" && worth.values().any(|c| *c > NO_FILING) {
            bail!("Order {} has more than $2,500 of one kind of goods in it. The US wants an export filing for that first, so make this label on the carrier's own site.", o.no);
        }
        let known: f64 = self.goods.iter().map(|g| g.ounces * g.count as f64).sum();
        let whole = self.goods.iter().all(|g| g.ounces > 0.0) && known <= box_ounces;
        let count: i64 = self.goods.iter().map(|g| g.count).sum();
        let items: Vec<Value> = self
            .goods
            .iter()
            .map(|g| {
                // Without the weight of each part, the box is shared out evenly. Rounded down, or together they'd be heavier than the box.
                let each = if whole { g.ounces } else { box_ounces / count as f64 };
                let ounces = ((each * g.count as f64 * 100.0).floor() / 100.0).max(0.01);
                let cents = g.price * g.count;
                json!({
                    "description": g.words.trim(), "quantity": g.count, "net_weight": format!("{ounces}"), "mass_unit": "oz",
                    "value_amount": format!("{}.{:02}", cents / 100, cents % 100), "value_currency": "USD",
                    "origin_country": g.origin, "tariff_number": digits(&g.hs), "sku_code": g.sku,
                })
            })
            .collect();
        let mut v = json!({
            "contents_type": self.kind, "non_delivery_option": self.back, "certify": true, "certify_signer": self.who.trim(),
            "eel_pfc": if to == "CA" { "NOEEI_30_36" } else { "NOEEI_30_37_a" }, "incoterm": self.pays, "items": items,
        });
        let tax = squash(&self.tax);
        if !tax.is_empty() {
            let kind = if tax.to_uppercase().starts_with("IM") { "IOSS" } else { "VAT" };
            v["exporter_identification"] = json!({ "tax_id": { "number": tax.to_uppercase(), "type": kind } });
        }
        Ok(v)
    }
}

fn digits(s: &str) -> String {
    s.chars().filter(char::is_ascii_digit).collect()
}

/// The form of an order that is ready to be used, or why there is none.
pub fn form_of(o: &Order) -> Result<&Form> {
    let f = o.form.as_ref().filter(|f| f.yes && f.of == stamp(o));
    f.with_context(|| format!("Order {} needs a customs form. Fill it in under Orders first.", o.no))
}

impl Db {
    /// Puts the forms with their orders, and says which orders still need one.
    pub fn with_customs(&self, all: &mut [Order]) -> Result<()> {
        if !all.iter().any(|o| needs(&o.to)) {
            return Ok(());
        }
        let mut q = self.conn.prepare("SELECT ord,form FROM customs")?;
        let mut forms: HashMap<i64, Form> = q.query_map([], |r| Ok((r.get(0)?, r.get::<_, String>(1)?)))?.filter_map(|r| r.ok()).filter_map(|(id, f)| Some((id, serde_json::from_str(&f).ok()?))).collect();
        for o in all.iter_mut().filter(|o| needs(&o.to)) {
            o.form = forms.remove(&o.id);
            o.customs = if form_of(o).is_ok() { "done" } else { "need" }.into();
        }
        Ok(())
    }

    /// The form as far as it is known: from this order, from the last form, and from the part itself.
    pub fn customs_start(&self, id: i64) -> Result<Form> {
        let o = self.order(id)?;
        ensure!(needs(&o.to), "Order {} stays inside the country, so it needs no form.", o.no);
        let last: Option<Form> = match &o.form {
            Some(f) => Some(f.clone()),
            None => self.conn.query_row("SELECT form FROM customs ORDER BY rowid DESC LIMIT 1", [], |r| r.get::<_, String>(0)).optional()?.and_then(|f| serde_json::from_str(&f).ok()),
        };
        let same = o.form.as_ref().is_some_and(|f| f.of == stamp(&o));
        let mut f = Form { kind: "MERCHANDISE".into(), back: "RETURN".into(), pays: "DDU".into(), of: stamp(&o), ..Default::default() };
        if let Some(l) = last {
            (f.back, f.pays, f.who) = (l.back, l.pays, l.who);
            if o.form.is_some() {
                (f.kind, f.phone, f.tax) = (l.kind, l.phone, l.tax);
            }
            if same {
                (f.yes, f.at, f.goods) = (l.yes, l.at, l.goods);
                return Ok(f);
            }
        }
        for l in &o.lines {
            let key = key_of(l);
            let (words, origin, hs) = self.conn.query_row("SELECT words,origin,hs FROM goods WHERE key=?", [&key], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?.unwrap_or_else(|| (String::new(), String::new(), String::new()));
            let weight: Option<String> = if l.item > 0 { self.conn.query_row("SELECT weight FROM items WHERE id=?", [l.item], |r| r.get(0)).optional()? } else { None };
            let number = if l.part_no.is_empty() { &l.sku } else { &l.part_no };
            f.goods.push(Goods { key, name: l.name.clone(), sku: number.clone(), words, origin, hs, count: l.count, price: l.price, ounces: weight.and_then(|w| w.trim().parse().ok()).filter(|w: &f64| *w > 0.0).unwrap_or(0.0) });
        }
        Ok(f)
    }

    pub fn customs_keep(&self, id: i64, mut f: Form) -> Result<()> {
        let o = self.order(id)?;
        ensure!(o.status == "ready" || o.status == "hold", "Order {} isn't waiting to ship any more.", o.no);
        ensure!(f.of == stamp(&o), "The order has changed. Open the form again.");
        f.check()?;
        let phone = if o.to.phone.trim().is_empty() { &f.phone } else { &o.to.phone };
        ensure!(digits(phone).len() >= 6, "Fill in the buyer's phone number. Customs may have to call them.");
        f.at = now();
        for g in &f.goods {
            self.conn.execute("INSERT OR REPLACE INTO goods(key,words,origin,hs) VALUES(?,?,?,?)", params![g.key, g.words.trim(), g.origin, digits(&g.hs)])?;
        }
        self.conn.execute("DELETE FROM customs WHERE ord=?", [id])?;
        self.conn.execute("INSERT INTO customs(ord,form) VALUES(?,?)", params![id, serde_json::to_string(&f)?])?;
        Ok(())
    }
}

#[tauri::command(async)]
pub fn customs_start(s: St, id: i64) -> Out<Form> {
    say(s.with(|d| d.customs_start(id)))
}

#[tauri::command(async)]
pub fn customs_keep(app: AppHandle, s: St, id: i64, form: Form) -> Out<()> {
    say(s.with(|d| d.customs_keep(id, form)))?;
    station::arrived(&app);
    let _ = app.emit("orders", ());
    Ok(())
}

/// A label for abroad can have up to four pages, so it comes as a PDF. It goes to Downloads and opens there.
pub fn hand_over(app: &AppHandle, no: &str, what: &str, pdf: &[u8]) -> Result<()> {
    let s = app.state::<App>();
    let no: String = no.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    let file = app.path().download_dir().unwrap_or_else(|_| s.dir.clone()).join(format!("{what} {no}.pdf"));
    std::fs::write(&file, pdf)?;
    let _ = app.emit("saved", file.to_string_lossy());
    crate::open_file(&file);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orders::{FromStore, Parcel};

    fn at(country: &str, state: &str) -> Address {
        Address { name: "Ann".into(), street1: "1 Example St".into(), city: "Town".into(), zip: "A1A 1A1".into(), state: state.into(), country: country.into(), ..Default::default() }
    }

    #[test]
    fn who_needs_one() {
        assert_eq!(["", "US", "usa", "United States", "Canada", "ca", "U.K."].map(code), ["US", "US", "US", "US", "CA", "CA", "GB"]);
        for (c, s, yes) in [("US", "ID", false), ("", "ID", false), ("PR", "", false), ("US", "PR", false), ("US", "AE", true), ("US", "gu", true), ("GU", "", true), ("Canada", "ON", true), ("DE", "", true)] {
            assert_eq!(needs(&at(c, s)), yes, "{c} {s}");
        }
    }

    #[test]
    fn a_form_is_kept_and_the_next_one_starts_from_it() {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        let line = |sku: &str, count, price| Line { ext: sku.into(), sku: sku.into(), name: format!("Part {sku}"), count, price, ..Default::default() };
        let one = |n: &str, c: &str, lines| FromStore { ext: n.into(), no: n.into(), to: at(c, ""), lines, ..Default::default() };
        d.take_orders("shopify", &[one("1", "CA", vec![line("P-1", 2, 1050)]), one("2", "DE", vec![line("P1", 1, 0), line("Q", 1, 300_000)]), one("3", "US", vec![line("P1", 1, 5)])]).unwrap();
        assert_eq!(d.orders(None).unwrap().iter().map(|o| (o.id, o.customs.clone())).collect::<HashMap<_, _>>(), HashMap::from([(1, "need".into()), (2, "need".into()), (3, String::new())]));
        assert!(d.customs_start(3).is_err() && form_of(&d.order(1).unwrap()).is_err());

        let mut f = d.customs_start(1).unwrap();
        assert_eq!((f.goods.len(), f.goods[0].count, f.goods[0].price, f.yes), (1, 2, 1050, false));
        let no = |f: &Form| d.customs_keep(1, f.clone()).unwrap_err().to_string();
        assert!(no(&f).contains("plain words"));
        f.goods[0].words = "Water pump for a washer".into();
        assert!(no(&f).contains("made"));
        f.goods[0].origin = "MX".into();
        assert!(no(&f).contains("tariff code"));
        f.goods[0].hs = "8413.70".into();
        assert!(no(&f).contains("name"));
        f.who = "Ann Seller".into();
        assert!(no(&f).contains("Tick"));
        f.yes = true;
        assert!(no(&f).contains("phone"));
        f.phone = "613 555 0100".into();
        d.customs_keep(1, f.clone()).unwrap();

        let o = d.order(1).unwrap();
        assert_eq!(o.customs, "done");
        let v = form_of(&o).unwrap().shippo(&o, 20.0).unwrap();
        assert_eq!((v["eel_pfc"].as_str(), v["certify_signer"].as_str(), v["items"][0]["value_amount"].as_str(), v["items"][0]["net_weight"].as_str(), v["items"][0]["tariff_number"].as_str()), (Some("NOEEI_30_36"), Some("Ann Seller"), Some("21.00"), Some("20"), Some("841370")));

        // The next one knows the part and the name, but never the yes.
        let mut g = d.customs_start(2).unwrap();
        assert_eq!((g.goods[0].words.as_str(), g.goods[0].origin.as_str(), g.goods[0].hs.as_str(), g.who.as_str(), g.yes, g.phone.as_str()), ("Water pump for a washer", "MX", "841370", "Ann Seller", false, ""));
        (g.yes, g.phone, g.goods[0].price) = (true, "030 5550100".into(), 500);
        (g.goods[1].words, g.goods[1].origin, g.goods[1].hs) = ("Compressor for a fridge".into(), "CN".into(), "8414.30".into());
        d.customs_keep(2, g).unwrap();
        let o = Order { parcel: Some(Parcel::default()), ..d.order(2).unwrap() };
        assert!(form_of(&o).unwrap().shippo(&o, 20.0).unwrap_err().to_string().contains("export filing"));

        // When the order changes, the form counts for nothing until somebody has looked at it again.
        d.take_orders("shopify", &[one("1", "CA", vec![line("P-1", 3, 1050)])]).unwrap();
        let o = d.order(1).unwrap();
        assert_eq!((o.lines[0].count, o.customs.as_str()), (3, "need"));
        let f = d.customs_start(1).unwrap();
        assert_eq!((f.yes, f.goods[0].count, f.phone.as_str()), (false, 3, "613 555 0100"));
    }
}
