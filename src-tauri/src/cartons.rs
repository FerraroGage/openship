//! Which box a group of parts goes in, worked out before anything is weighed: the one that was used for the same
//! things before, or the smallest saved box that they fit in, or the usual one.
use crate::{db::Db, orders::{Order, Parcel}};
use anyhow::{bail, Result};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A box that was picked for a kind of order while its weight isn't known yet. With the weight it is a parcel.
pub const TABLES: &str = "
 CREATE TABLE IF NOT EXISTS cartons(key TEXT PRIMARY KEY, long REAL NOT NULL, wide REAL NOT NULL, high REAL NOT NULL);";

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Carton {
    pub long: f64,
    pub wide: f64,
    pub high: f64,
    /// What a saved box with this size is called.
    pub name: String,
    /// kept: used for these things before. fits: the smallest one that they fit in. big: they fit in none, and this is
    /// the room that they need. usual: nothing is known yet.
    pub why: String,
}

/// A box that was saved under Your boxes.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub name: String,
    pub long: f64,
    pub wide: f64,
    pub high: f64,
    /// What the empty box weighs, in ounces.
    pub weight: f64,
}

type Size = [f64; 3];

/// Longest side first. Nothing unless there are three sides.
pub fn size(t: &str) -> Option<Size> {
    let n: Vec<f64> = t.split(|c: char| !c.is_ascii_digit() && c != '.').filter_map(|p| p.parse().ok()).filter(|n: &f64| *n > 0.0 && *n <= 108.0).collect();
    let &[a, b, c] = &n[..] else { return None };
    Some(sorted([a, b, c]))
}
fn sorted(mut s: Size) -> Size {
    s.sort_by(|a, b| b.total_cmp(a));
    s
}

/// The room that all of them take, lying on top of each other.
fn pile(all: &[Size]) -> Size {
    let most = |i: usize| all.iter().map(|s| s[i]).fold(0.0, f64::max);
    sorted([most(0), most(1), all.iter().map(|s| s[2]).sum()])
}

fn fits(all: &[Size], room: Size) -> bool {
    let into = |s: Size| (0..3).all(|i| s[i] <= room[i] + 0.01);
    if !all.iter().all(|s| into(*s)) {
        return false;
    }
    // In one pile, or beside each other with a good part of the box left over for how they lie.
    into(pile(all)) || all.iter().map(|s| s.iter().product::<f64>()).sum::<f64>() <= room.iter().product::<f64>() * 0.6
}

/// Everything that is needed to pick a box, read once for all orders.
pub struct Boxes {
    saved: Vec<Saved>,
    usual: Size,
    picked: HashMap<String, Size>,
    parts: HashMap<i64, Size>,
}

impl Boxes {
    fn named(&self, long: f64, wide: f64, high: f64, why: &str) -> Carton {
        let name = self.saved.iter().find(|b| sorted([b.long, b.wide, b.high]) == sorted([long, wide, high])).map(|b| b.name.clone()).unwrap_or_default();
        Carton { long, wide, high, name, why: why.into() }
    }

    pub fn of(&self, o: &Order) -> Carton {
        if let Some(p) = o.parcel.as_ref().filter(|p| p.long > 0.0 && p.wide > 0.0 && p.high > 0.0) {
            return self.named(p.long, p.wide, p.high, "kept");
        }
        if let Some([l, w, h]) = self.picked.get(&o.key) {
            return self.named(*l, *w, *h, "kept");
        }
        let [l, w, h] = self.usual;
        let usual = self.named(l, w, h, "usual");
        let Some(all) = self.sizes(o) else { return usual };
        let room = |b: &Carton| sorted([b.long, b.wide, b.high]);
        let mut can: Vec<Carton> = self.saved.iter().filter(|b| b.long > 0.0 && b.wide > 0.0 && b.high > 0.0).map(|b| Carton { long: b.long, wide: b.wide, high: b.high, name: b.name.clone(), why: String::new() }).collect();
        can.push(usual);
        match can.into_iter().filter(|b| fits(&all, room(b))).min_by(|a, b| room(a).iter().product::<f64>().total_cmp(&room(b).iter().product())) {
            Some(b) => Carton { why: "fits".into(), ..b },
            None => {
                let [long, wide, high] = pile(&all).map(f64::ceil);
                Carton { long, wide, high, name: String::new(), why: "big".into() }
            }
        }
    }

    /// The size of every single part in the box. Nothing when one of them isn't known, or when there are too many.
    fn sizes(&self, o: &Order) -> Option<Vec<Size>> {
        let mut all = vec![];
        for l in &o.lines {
            let inside: Vec<(i64, i64)> = if l.inside.is_empty() { vec![(l.item, l.count)] } else { l.inside.iter().map(|p| (p.item, p.count * l.count)).collect() };
            for (item, n) in inside {
                let s = self.parts.get(&item)?;
                if n < 1 || all.len() + n as usize > 200 {
                    return None;
                }
                all.extend(std::iter::repeat_n(*s, n as usize));
            }
        }
        (!all.is_empty()).then_some(all)
    }
}

impl Db {
    pub fn boxes_saved(&self) -> Vec<Saved> {
        self.settings().ok().and_then(|s| serde_json::from_str(s.get("boxes")?).ok()).unwrap_or_default()
    }

    /// Only for what still has to be packed. Orders with the same things have the same box.
    pub fn with_cartons(&self, all: &mut [Order]) -> Result<()> {
        let boxes = self.boxes()?;
        let mut seen: HashMap<String, Carton> = HashMap::new();
        for o in all.iter_mut().filter(|o| matches!(o.status.as_str(), "ready" | "hold")) {
            o.carton = seen.entry(o.key.clone()).or_insert_with(|| boxes.of(o)).clone();
        }
        Ok(())
    }

    pub fn boxes(&self) -> Result<Boxes> {
        let all = self.settings()?;
        let get = |k: &str, or: f64| all.get(k).and_then(|v| v.parse().ok()).filter(|n| *n > 0.0).unwrap_or(or);
        let mut q = self.conn.prepare("SELECT key,long,wide,high FROM cartons")?;
        let picked = q.query_map([], |r| Ok((r.get(0)?, [r.get(1)?, r.get(2)?, r.get(3)?])))?.collect::<rusqlite::Result<_>>()?;
        let mut q = self.conn.prepare("SELECT id,size FROM items WHERE size<>''")?;
        let parts = q.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(Boxes {
            saved: all.get("boxes").and_then(|b| serde_json::from_str(b).ok()).unwrap_or_default(),
            usual: [get("boxLong", 9.0), get("boxWide", 6.0), get("boxHigh", 4.0)],
            picked,
            parts: parts.into_iter().filter_map(|(id, s)| Some((id, size(&s)?))).collect(),
        })
    }

    /// The box for everything with the same contents, whether it was weighed yet or not.
    pub fn carton(&self, key: &str, long: f64, wide: f64, high: f64) -> Result<Carton> {
        if ![long, wide, high].iter().all(|n| *n > 0.0 && *n <= 108.0) {
            bail!("Check the size of the box.");
        }
        self.conn.execute("INSERT OR REPLACE INTO cartons(key,long,wide,high) VALUES(?,?,?,?)", params![key, long, wide, high])?;
        self.conn.execute("UPDATE parcels SET long=?2,wide=?3,high=?4 WHERE key=?1", params![key, long, wide, high])?;
        Ok(self.boxes()?.named(long, wide, high, "kept"))
    }
}

impl Carton {
    /// With this weight in it.
    pub fn weighing(&self, ounces: f64) -> Parcel {
        Parcel { ounces, long: self.long, wide: self.wide, high: self.high }
    }
    fn sides(&self, cm: bool) -> String {
        let one = |n: f64| { let n = if cm { n * 2.54 } else { n }; ((n * 10.0).round() / 10.0).to_string() };
        format!("{} by {} by {}", one(self.long), one(self.wide), one(self.high))
    }
    fn called(&self) -> String {
        let n = self.name.trim().to_lowercase();
        if ["box", "mailer", "envelope", "bag", "tube", "carton"].iter().any(|w| n.contains(w)) { n } else { format!("{n} box") }
    }
    /// Read out with the group. The usual box is only news to somebody who wants to hear a lot.
    pub fn read(&self, words: u8, cm: bool) -> String {
        let unit = if cm { "centimeters" } else { "inches" };
        match self.why.as_str() {
            _ if self.long <= 0.0 || words < 2 => String::new(),
            "usual" if words < 4 => String::new(),
            "usual" => format!("Use your usual box, {} {unit}.", self.sides(cm)),
            "big" => format!("None of your boxes is big enough. It needs {} {unit}.", self.sides(cm)),
            _ if self.name.is_empty() && words == 2 => format!("{} box.", self.sides(cm)),
            _ if self.name.is_empty() => format!("Use the {} box.", self.sides(cm)),
            _ if words == 2 => { let n = self.called(); format!("{}{}.", n[..1].to_uppercase(), &n[1..]) }
            _ if words == 3 => format!("Use the {}.", self.called()),
            _ => format!("Use the {}, {} {unit}.", self.called(), self.sides(cm)),
        }
    }
    /// The answer to "what box?".
    pub fn answer(&self, cm: bool) -> String {
        if self.why == "usual" { self.read(4, cm) } else { self.read(if self.name.is_empty() { 3 } else { 5 }, cm) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{db::Item, orders::Line};

    #[test]
    fn picks_the_box() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Db::open(dir.path()).unwrap();
        let part = |db: &mut Db, name: &str, size: &str| db.add(Item { name: name.into(), size: size.into(), count: 5, ..Default::default() }, "").unwrap().id;
        let belt = part(&mut db, "Dryer belt", "6 x 5 x 1");
        let bin = part(&mut db, "Door bin", "24, 12, 5 in");
        let fuse = part(&mut db, "Fuse", "");
        let rack = part(&mut db, "Oven rack", "30x20x1.5");
        let o = |l: &[(i64, i64)]| {
            let lines: Vec<Line> = l.iter().map(|(item, count)| Line { item: *item, name: format!("Part {item}"), count: *count, ..Default::default() }).collect();
            Order { key: crate::orders::key(&lines), lines, ..Default::default() }
        };
        let of = |db: &Db, o: &Order| { let c = db.boxes().unwrap().of(o); (c.why, c.name, c.long, c.high) };
        assert_eq!(of(&db, &o(&[(fuse, 1)])), ("usual".into(), "".into(), 9.0, 4.0));
        assert_eq!(of(&db, &o(&[(belt, 1)])), ("fits".into(), "".into(), 9.0, 4.0));
        db.set("boxes", r#"[{"name":"Small","long":7,"wide":5,"high":2},{"name":"Long box","long":26,"wide":13,"high":6}]"#).unwrap();
        assert_eq!(of(&db, &o(&[(belt, 2)])), ("fits".into(), "Small".into(), 7.0, 2.0));
        // Four on a pile are too high for the small one.
        assert_eq!(of(&db, &o(&[(belt, 4)])), ("fits".into(), "".into(), 9.0, 4.0));
        assert_eq!(of(&db, &o(&[(belt, 1), (bin, 1)])), ("fits".into(), "Long box".into(), 26.0, 6.0));
        assert_eq!(of(&db, &o(&[(rack, 2)])), ("big".into(), "".into(), 30.0, 3.0));
        assert_eq!(of(&db, &o(&[(belt, 1), (fuse, 1)])).0, "usual");
        // Once somebody says so, that is the box. With a weight too.
        let one = o(&[(fuse, 1)]);
        assert_eq!(db.carton(&one.key, 7.0, 5.0, 2.0).unwrap().name, "Small");
        assert_eq!(of(&db, &one), ("kept".into(), "Small".into(), 7.0, 2.0));
        assert!(db.carton(&one.key, 0.0, 5.0, 2.0).is_err());
        let heavy = Order { parcel: Some(Parcel { ounces: 9.0, long: 26.0, wide: 13.0, high: 6.0 }), ..one };
        assert_eq!(of(&db, &heavy).1, "Long box");
    }

    #[test]
    fn says_the_box() {
        let c = |why: &str, name: &str| Carton { long: 9.0, wide: 6.0, high: 4.5, name: name.into(), why: why.into() };
        assert_eq!(c("fits", "Small").read(2, false), "Small box.");
        assert_eq!(c("kept", "Small").read(3, false), "Use the small box.");
        assert_eq!(c("kept", "Bubble mailer").read(4, false), "Use the bubble mailer, 9 by 6 by 4.5 inches.");
        assert_eq!(c("kept", "").read(3, true), "Use the 22.9 by 15.2 by 11.4 box.");
        assert_eq!(c("usual", "").read(3, false), "");
        assert_eq!(c("usual", "").answer(false), "Use your usual box, 9 by 6 by 4.5 inches.");
        assert_eq!(c("fits", "Small").read(1, false), "");
        assert_eq!(Carton::default().answer(false), "");
        assert_eq!((size("10 x 4.5 × 3 in"), size("10x4"), size("")), (Some([10.0, 4.5, 3.0]), None, None));
    }
}
