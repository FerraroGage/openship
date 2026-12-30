//! Rules: when something about an order is so, do this. They run once for every order as it comes in, and again only
//! when somebody asks for it. A rule can tag, hold, cover, ask for a signature, pick a box or the shipping, or leave a note. It never
//! buys, ships or cancels anything.

use crate::db::{squash, Db};
use crate::extras::Extra;
use crate::orders::{Order, Parcel};
use crate::{say, station, Out, St};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tauri::{AppHandle, Emitter};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rule {
    pub name: String,
    pub off: bool,
    /// All of these have to be so. A rule without any never fits.
    pub when: Vec<Test>,
    pub then: Vec<Deed>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Test {
    /// store, total, part, count, state, country, service, buyer, weight or orders.
    pub what: String,
    /// is, not, has, over or under.
    pub how: String,
    pub value: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Deed {
    /// tag, hold, cover, sign, box, by, from or note.
    #[serde(rename = "do")]
    pub act: String,
    pub value: String,
}

/// What a rule looks at besides the order: what each part weighs, in ounces, and its numbers.
pub struct Parts {
    weight: HashMap<i64, f64>,
    numbers: HashMap<i64, String>,
}

impl Parts {
    /// A kit weighs what its parts do, unless it was weighed itself.
    fn kits(mut self, items: &[crate::db::Item]) -> Self {
        for i in items.iter().filter(|i| !i.kit.is_empty() && self.weight.get(&i.id).is_none_or(|w| *w <= 0.0)).collect::<Vec<_>>() {
            let all: Option<f64> = i.kit.iter().map(|p| self.weight.get(&p.item).filter(|w| **w > 0.0).map(|w| w * p.count as f64)).sum();
            self.weight.insert(i.id, all.unwrap_or(0.0));
        }
        self
    }

    fn ounces(&self, o: &Order) -> Option<f64> {
        if let Some(p) = &o.parcel {
            return Some(p.ounces);
        }
        o.lines.iter().map(|l| self.weight.get(&l.item).filter(|w| **w > 0.0).map(|w| w * l.count as f64)).sum()
    }
}

fn number(s: &str) -> Option<f64> {
    s.trim().trim_start_matches('$').replace(',', "").parse().ok()
}

impl Test {
    fn fits(&self, o: &Order, parts: &Parts) -> bool {
        let want = self.value.trim().to_lowercase();
        if want.is_empty() {
            return false;
        }
        // Several with commas between them: one of them is enough.
        let any: Vec<&str> = want.split(',').map(str::trim).filter(|w| !w.is_empty()).collect();
        if any.is_empty() {
            return false;
        }
        let words = |all: Vec<String>| {
            let hit = |exact: bool| all.iter().any(|s| { let s = s.trim().to_lowercase(); any.iter().any(|w| if exact { s == *w } else { s.contains(w) }) });
            match self.how.as_str() {
                "is" => hit(true),
                // A state or country is short, so only the whole of it counts. For words, a part is enough.
                "not" => !hit(matches!(self.what.as_str(), "state" | "country")),
                _ => hit(false),
            }
        };
        let amount = |n: Option<f64>| match (n, number(&want)) {
            (Some(n), Some(w)) => match self.how.as_str() {
                "over" => n >= w,
                "under" => n < w,
                _ => (n - w).abs() < 0.005,
            },
            _ => false,
        };
        match self.what.as_str() {
            "store" => { let s = if o.via.is_empty() { &o.store } else { &o.via }; if self.how == "not" { *s != want } else { *s == want } }
            "total" => amount(Some(o.total as f64 / 100.0)),
            "count" => amount(Some(o.lines.iter().map(|l| l.count).sum::<i64>() as f64)),
            "weight" => amount(parts.ounces(o)),
            "state" => words(vec![o.to.state.clone()]),
            "country" => words(vec![if o.to.country.is_empty() { "US".into() } else { o.to.country.clone() }]),
            "said" => words([o.said.clone(), o.gift.clone()].into_iter().chain(o.lines.iter().map(|l| l.said.clone())).collect()),
            "service" => words(vec![o.service.clone()]),
            "buyer" => words(vec![o.to.name.clone(), o.to.company.clone()]),
            "part" => {
                let one = |want: &str| {
                    let bare = squash(want);
                    o.lines.iter().any(|l| l.name.to_lowercase().contains(want) || l.picked().to_lowercase().contains(want) || !bare.is_empty() && (squash(&l.sku).contains(&bare) || parts.numbers.get(&l.item).is_some_and(|n| n.contains(&bare))))
                };
                let hit = any.iter().any(|w| one(w));
                hit != (self.how == "not")
            }
            _ => false,
        }
    }
}

impl Rule {
    pub fn fits(&self, o: &Order, parts: &Parts) -> bool {
        !self.when.is_empty() && self.when.iter().all(|t| t.fits(o, parts))
    }
}

impl Db {
    pub fn rules(&self) -> Vec<Rule> {
        self.settings().ok().and_then(|s| serde_json::from_str(s.get("rules")?).ok()).unwrap_or_default()
    }

    pub fn parts_known(&self) -> Result<Parts> {
        let items = self.items()?;
        Ok(Parts {
            weight: items.iter().map(|i| (i.id, number(&i.weight).unwrap_or(0.0))).collect(),
            numbers: items.iter().map(|i| (i.id, squash(&[&i.part_no, &i.sku, &i.brand, &i.kind].map(|s| s.as_str()).join(" ")))).collect(),
        }.kits(&items))
    }

    /// Runs rules over orders that still wait. Gives back how many orders something was done to.
    pub fn apply(&mut self, rules: &[Rule], ids: &[i64]) -> Result<usize> {
        if rules.is_empty() || ids.is_empty() {
            return Ok(0);
        }
        let parts = self.parts_known()?;
        let mut n = 0;
        for id in ids {
            let mut done = false;
            for r in rules.iter().filter(|r| !r.off) {
                // Each rule sees what the ones before it did.
                let o = self.order(*id)?;
                if !matches!(o.status.as_str(), "ready" | "hold") || !matches!(o.label.state.as_str(), "" | "practice") || !r.fits(&o, &parts) {
                    continue;
                }
                for d in &r.then {
                    self.carry_out(&o, r, d, &parts)?;
                    done = true;
                }
            }
            n += usize::from(done);
        }
        Ok(n)
    }

    fn carry_out(&self, o: &Order, r: &Rule, d: &Deed, parts: &Parts) -> Result<()> {
        let v = d.value.trim();
        // An earlier deed of the same rule may have changed it already.
        // And what the settings want for it stays.
        let was = || -> Result<Extra> {
            let mut all = [self.order(o.id)?];
            self.with_extras(&mut all);
            Ok(all[0].extra.take().unwrap_or_default())
        };
        match d.act.as_str() {
            "tag" if !v.is_empty() => self.tag(&[o.id], v, true)?,
            "hold" => {
                self.hold(&[o.id], true)?;
                if o.note.is_empty() {
                    self.note(o.id, if v.is_empty() { &r.name } else { v })?;
                }
            }
            "note" if !v.is_empty() && !o.note.contains(v) => self.note(o.id, [o.note.as_str(), v].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ").as_str())?,
            "cover" => self.set_extra(&[o.id], &Extra { cover: o.total.min(1_000_000), ..was()? })?,
            "sign" => self.set_extra(&[o.id], &Extra { sign: if v == "adult" { "adult".into() } else { "standard".into() }, ..was()? })?,
            "by" if crate::carriers::known_by(v) => self.set_extra(&[o.id], &Extra { by: v.into(), ..was()? })?,
            "whose" if !v.is_empty() => self.give_to(&[o.id], v)?,
            "from" => {
                let places = self.places();
                if places.real(v) == v {
                    self.send_from(&[o.id], v)?;
                }
            }
            "box" => {
                // A box is remembered for everything with the same things in it, so one that was typed in stays.
                let Some(b) = self.boxes_saved().into_iter().find(|b| b.name == v) else { return Ok(()) };
                match (&o.parcel, parts.ounces(o)) {
                    (None, Some(oz)) => {
                        self.parcel(&o.key, &Parcel { ounces: oz + b.weight.max(0.0), long: b.long, wide: b.wide, high: b.high })?;
                        // A rule's box stays, so no other one is tried for a lower price.
                        self.carton(&o.key, b.long, b.wide, b.high)?;
                    }
                    // Without a weight, at least the box is known.
                    (None, None) if o.carton.why != "kept" => _ = self.carton(&o.key, b.long, b.wide, b.high)?,
                    _ => {}
                }
            }
            _ => {}
        }
        Ok(())
    }
}

fn waiting(d: &Db) -> Result<Vec<Order>> {
    Ok(d.orders_shown()?.into_iter().filter(|o| matches!(o.status.as_str(), "ready" | "hold") && matches!(o.label.state.as_str(), "" | "practice")).collect())
}

/// The numbers of the waiting orders that a rule fits, so that it can be tried out before it is saved.
#[tauri::command(async)]
pub fn rule_try(s: St, rule: Rule) -> Out<Vec<String>> {
    say(s.with(|d| {
        let parts = d.parts_known()?;
        Ok(waiting(d)?.iter().filter(|o| rule.fits(o, &parts)).map(|o| o.no.clone()).collect())
    }))
}

/// Runs all rules over everything that waits.
#[tauri::command(async)]
pub fn rules_run(app: AppHandle, s: St) -> Out<usize> {
    let n = say(s.with(|d| {
        let ids: Vec<i64> = waiting(d)?.iter().map(|o| o.id).collect();
        let rules = d.rules();
        d.apply(&rules, &ids)
    }))?;
    station::arrived(&app);
    let _ = app.emit("orders", ());
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Item;
    use crate::orders::{Address, FromStore, Line};

    fn t(what: &str, how: &str, value: &str) -> Test {
        Test { what: what.into(), how: how.into(), value: value.into() }
    }

    fn d(act: &str, value: &str) -> Deed {
        Deed { act: act.into(), value: value.into() }
    }

    fn order(ext: &str, sku: &str, count: i64, price: i64, state: &str) -> FromStore {
        FromStore { ext: ext.into(), no: format!("#{ext}"), to: Address { name: "Ann Doe".into(), street1: "1 Example St".into(), city: "Town".into(), state: state.into(), zip: "83702".into(), country: "US".into(), ..Default::default() }, total: count * price, service: "Expedited".into(), lines: vec![Line { ext: "x".into(), sku: sku.into(), name: format!("Part {sku}"), count, price, ..Default::default() }], ..Default::default() }
    }

    fn db() -> (tempfile::TempDir, Db) {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Db::open(dir.path()).unwrap();
        d.add(Item { name: "Pump".into(), part_no: "WP-100".into(), count: 9, weight: "20".into(), ..Default::default() }, "Added").unwrap();
        (dir, d)
    }

    #[test]
    fn every_kind_of_question() {
        let (_t, mut db) = db();
        db.take_orders("ebay", &[order("1", "WP100", 2, 7500, "ID")]).unwrap();
        let (o, parts) = (db.order(1).unwrap(), db.parts_known().unwrap());
        for (x, want) in [
            (t("store", "is", "ebay"), true), (t("store", "not", "ebay"), false), (t("total", "over", "150"), true), (t("total", "over", "$150.01"), false), (t("total", "under", "1,000"), true),
            (t("count", "over", "2"), true), (t("weight", "over", "40"), true), (t("weight", "under", "40"), false), (t("state", "is", "id"), true), (t("state", "not", "AK"), true),
            (t("country", "is", "us"), true), (t("service", "has", "exped"), true), (t("buyer", "has", "doe"), true), (t("part", "has", "wp-100"), true), (t("part", "not", "wp-100"), false), (t("part", "has", "belt"), false), (t("part", "has", "belt, pump, wp-100"), true), (t("state", "is", "AK, HI"), false), (t("state", "is", "HI, ID"), true), (t("state", "not", "HI, ID"), false), (t("country", "is", " , "), false),
            (t("total", "over", ""), false), (t("total", "over", "lots"), false), (t("odd", "is", "x"), false),
        ] {
            assert_eq!(x.fits(&o, &parts), want, "{x:?}");
        }
        assert!(!Rule::default().fits(&o, &parts));
    }

    #[test]
    fn rules_run_once_on_what_comes_in() {
        let (_t, mut db) = db();
        db.set("boxes", r#"[{"name":"Small","long":9,"wide":6,"high":4,"weight":3}]"#).unwrap();
        let rules = vec![
            Rule { name: "Worth a lot".into(), when: vec![t("total", "over", "100")], then: vec![d("cover", ""), d("sign", "adult"), d("tag", "Careful")], ..Default::default() },
            Rule { name: "Ask first".into(), when: vec![t("state", "is", "AK")], then: vec![d("hold", "")], ..Default::default() },
            Rule { name: "Pumps".into(), when: vec![t("part", "has", "wp100")], then: vec![d("box", "Small")], ..Default::default() },
            Rule { name: "Off".into(), off: true, when: vec![t("total", "over", "0")], then: vec![d("tag", "Never")] },
        ];
        db.set("rules", &serde_json::to_string(&rules).unwrap()).unwrap();
        let all = [order("1", "WP100", 2, 7500, "ID"), order("2", "other", 1, 500, "AK")];
        db.take_orders("ebay", &all).unwrap();
        let (one, two) = (db.order(1).unwrap(), db.order(2).unwrap());
        assert_eq!((one.extra.clone().unwrap(), one.tags.clone(), one.status.as_str()), (Extra { cover: 15000, sign: "adult".into(), ..Default::default() }, vec!["Careful".to_string()], "ready"));
        assert_eq!((one.parcel.clone().unwrap().ounces, one.parcel.unwrap().long), (43.0, 9.0));
        // Picking the shipping leaves the cover that the settings want.
        db.set("coverOver", "4").unwrap();
        db.apply(&[Rule { name: "Far".into(), when: vec![t("state", "is", "AK")], then: vec![d("by", "usps priority"), d("by", "pigeon")], ..Default::default() }], &[2]).unwrap();
        assert_eq!(db.order(2).unwrap().extra, Some(Extra { cover: 500, by: "usps priority".into(), ..Default::default() }));
        db.set("coverOver", "0").unwrap();
        assert_eq!((two.status.as_str(), two.note.as_str(), two.tags.len(), two.extra), ("hold", "Ask first", 0, None));
        // What a person decides afterwards stands, whatever the store sends again.
        db.hold(&[2], false).unwrap();
        db.tag(&[1], "Careful", false).unwrap();
        db.take_orders("ebay", &all).unwrap();
        assert_eq!((db.order(2).unwrap().status.as_str(), db.order(1).unwrap().tags.len()), ("ready", 0));
        // Until somebody asks for it.
        assert_eq!(db.apply(&rules, &[1, 2]).unwrap(), 2);
        assert_eq!((db.order(2).unwrap().status.as_str(), db.order(1).unwrap().tags.len()), ("hold", 1));
    }
}
