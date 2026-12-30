//! Which box a group of parts goes in, worked out before anything is weighed: the one that was used for the same
//! things before, or the smallest saved box that they fit in, or the usual one. `others` has the boxes that may turn
//! out to be cheaper to send, for station.rs to ask about.
use crate::{db::Db, orders::{Order, Parcel}};
use anyhow::{bail, Context, Result};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A box that was picked for a kind of order while its weight isn't known yet. With the weight it is a parcel.
pub const TABLES: &str = "
 CREATE TABLE IF NOT EXISTS cartons(key TEXT PRIMARY KEY, long REAL NOT NULL, wide REAL NOT NULL, high REAL NOT NULL);
 CREATE TABLE IF NOT EXISTS boxed(ord INTEGER PRIMARY KEY, long REAL NOT NULL, wide REAL NOT NULL, high REAL NOT NULL);";

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Carton {
    pub long: f64,
    pub wide: f64,
    pub high: f64,
    /// What a saved box with this size is called.
    pub name: String,
    /// kept: used for these things before. fits: the smallest one that they fit in. big: they fit in none, and this is
    /// the room that they need. usual: nothing is known yet. cheap: another box, because it costs less to send.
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

/// Which other box somebody asked for in words.
#[derive(Clone, Debug, PartialEq)]
pub enum How {
    Size(Size),
    Named(String),
    Bigger,
    Smaller,
    /// The one that the app picks by itself.
    Usual,
}

/// What was written down about a group before somebody changed it, so that it can be put back.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept {
    parcel: Option<Parcel>,
    carton: Option<Size>,
}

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

/// The same box, whichever way around it was written down. Sizes that were typed in centimeters are a hair off.
fn alike(a: Size, b: Size) -> bool {
    let (a, b) = (sorted(a), sorted(b));
    (0..3).all(|i| (a[i] - b[i]).abs() < 0.06)
}
/// As long as a parcel may be, and as much around it, at UPS and FedEx. USPS takes less.
fn may_go(s: Size) -> bool {
    let s = sorted(s);
    s[0] <= 108.0 && s[0] + 2.0 * (s[1] + s[2]) <= 165.0
}
/// How many boxes are asked about, with the one that it would go in anyway.
pub const MOST: usize = 4;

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
        let name = self.saved.iter().find(|b| alike([b.long, b.wide, b.high], [long, wide, high])).map(|b| b.name.clone()).unwrap_or_default();
        Carton { long, wide, high, name, why: why.into() }
    }

    pub fn of(&self, o: &Order) -> Carton {
        if let Some(p) = o.parcel.as_ref().filter(|p| p.long > 0.0 && p.wide > 0.0 && p.high > 0.0) {
            return self.named(p.long, p.wide, p.high, "kept");
        }
        if let Some([l, w, h]) = self.picked.get(&o.key) {
            return self.named(*l, *w, *h, "kept");
        }
        self.guess(o)
    }

    /// Without anything that somebody said or used before.
    fn guess(&self, o: &Order) -> Carton {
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

    /// Whether a person or a rule said which box it is. A size that belongs to none of the boxes was typed by somebody.
    pub fn fixed(&self, o: &Order) -> bool {
        if self.picked.contains_key(&o.key) {
            return true;
        }
        let Some(p) = o.parcel.as_ref().filter(|p| p.long > 0.0 && p.wide > 0.0 && p.high > 0.0) else { return false };
        let is = |b: Size| alike(b, [p.long, p.wide, p.high]);
        let guess = self.guess(o);
        !(is(self.usual) || is([guess.long, guess.wide, guess.high]) || self.saved.iter().any(|b| is([b.long, b.wide, b.high])))
    }

    /// Other boxes that these could go in, and what the parcel would weigh in each. Never one that is too small: when a
    /// size of a part isn't known, only boxes that are at least as big every way as the one they go in now.
    pub fn others(&self, o: &Order) -> Vec<(Carton, Parcel)> {
        let Some(p) = o.parcel.as_ref().filter(|p| p.ounces > 0.0 && p.long > 0.0 && p.wide > 0.0 && p.high > 0.0) else { return vec![] };
        if self.fixed(o) {
            return vec![];
        }
        let (now, parts) = ([p.long, p.wide, p.high], self.sizes(o));
        let empty = |s: Size| self.saved.iter().find(|b| b.weight > 0.0 && alike([b.long, b.wide, b.high], s)).map(|b| b.weight);
        // Without this box, when it is known what that weighs and it can be part of the weight.
        let bare = empty(now).filter(|w| *w < p.ounces).map_or(p.ounces, |w| p.ounces - w);
        let mut can: Vec<Size> = vec![];
        for s in self.saved.iter().map(|b| [b.long, b.wide, b.high]).chain([self.usual]) {
            let (room, old) = (sorted(s), sorted(now));
            let right = room[2] > 0.0 && may_go(room) && !alike(s, now) && !can.iter().any(|c| alike(*c, s));
            if right && parts.as_ref().map_or((0..3).all(|i| room[i] >= old[i] - 0.01), |all| fits(all, room)) {
                can.push(s);
            }
        }
        // The two that take up the least, then the flattest of the others, because carriers charge for air.
        can.sort_by(|a, b| a.iter().product::<f64>().total_cmp(&b.iter().product()));
        let mut rest = can.split_off(can.len().min(MOST - 2));
        rest.sort_by(|a, b| sorted(*a)[2].total_cmp(&sorted(*b)[2]));
        can.extend(rest.into_iter().take(1));
        can.into_iter().map(|s| { let c = self.named(s[0], s[1], s[2], "cheap"); let w = empty(s).map_or(p.ounces, |w| bare + w); let p = c.weighing((w * 100.0).round() / 100.0); (c, p) }).collect()
    }

    /// The next box up or down from this one. Without the size of every part, up is a box that is at least as big every way,
    /// and for down somebody has to say which one.
    fn step(&self, o: &Order, from: Size, bigger: bool) -> Result<Size> {
        let (room, parts) = (|s: Size| s.iter().product::<f64>(), self.sizes(o));
        let old = sorted(from);
        let mut can: Vec<(Size, &str)> = self.saved.iter().map(|b| ([b.long, b.wide, b.high], b.name.trim())).chain([(self.usual, "")]).filter(|(s, _)| sorted(*s)[2] > 0.0 && may_go(*s) && !alike(*s, from) && if bigger { room(*s) > room(from) } else { room(*s) < room(from) }).collect();
        // The closest one first.
        can.sort_by(|a, b| (room(a.0) - room(from)).abs().total_cmp(&(room(b.0) - room(from)).abs()));
        let fit = |s: Size| match &parts {
            Some(all) => fits(all, sorted(s)),
            None => bigger && (0..3).all(|i| sorted(s)[i] >= old[i] - 0.01),
        };
        if let Some(c) = can.iter().find(|c| fit(c.0)) {
            return Ok(c.0);
        }
        match can.first() {
            _ if bigger => bail!("You have no bigger box. You can add one under Your boxes."),
            None => bail!("You have no smaller box."),
            Some(_) if parts.is_some() => bail!("It doesn't fit in a smaller box."),
            Some(_) => bail!("I don't know how big the parts are. {}", can.iter().find(|c| !c.1.is_empty()).map_or("Say the size of the box.".into(), |c| format!("If it fits, say use the {}.", self.named(c.0[0], c.0[1], c.0[2], "").called()))),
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
            let c = &o.carton;
            // Weighed, but with no box of its own.
            if let Some(p) = o.parcel.as_mut().filter(|p| p.long <= 0.0 || p.wide <= 0.0 || p.high <= 0.0) {
                (p.long, p.wide, p.high) = (c.long, c.wide, c.high);
            }
        }
        // What the label was bought for counts, whatever would be picked now.
        let mut q = self.conn.prepare("SELECT ord,long,wide,high FROM boxed")?;
        let bought: HashMap<i64, Size> = q.query_map([], |r| Ok((r.get(0)?, [r.get(1)?, r.get(2)?, r.get(3)?])))?.collect::<rusqlite::Result<_>>()?;
        if !bought.is_empty() {
            for o in all.iter_mut().filter(|o| !o.label.state.is_empty()) {
                if let Some([l, w, h]) = bought.get(&o.id) {
                    o.carton = boxes.named(*l, *w, *h, "cheap");
                }
            }
        }
        Ok(())
    }

    /// Written down with a purchase: the other box that its label is for, or nothing when it is the one it always was.
    pub fn goes_in(&self, id: i64, c: Option<&Carton>) -> Result<()> {
        match c {
            Some(c) => self.conn.execute("INSERT OR REPLACE INTO boxed(ord,long,wide,high) VALUES(?,?,?,?)", params![id, c.long, c.wide, c.high])?,
            None => self.conn.execute("DELETE FROM boxed WHERE ord=?", [id])?,
        };
        Ok(())
    }

    /// A weight that a person typed, with the size of the box. When that is another box than before, it stays that one.
    pub fn parcel_typed(&self, key: &str, p: &Parcel) -> Result<()> {
        let was: Option<Size> = self.conn.query_row("SELECT long,wide,high FROM parcels WHERE key=?1 AND long>0 UNION ALL SELECT long,wide,high FROM cartons WHERE key=?1", [key], |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?])).optional()?;
        self.parcel(key, p)?;
        if p.long > 0.0 && p.wide > 0.0 && p.high > 0.0 && was.is_some_and(|w| !alike(w, [p.long, p.wide, p.high])) {
            self.carton(key, p.long, p.wide, p.high)?;
        }
        Ok(())
    }

    /// Another box for everything with the same things as in this order, as somebody said it. Also says whether the parts
    /// are known to be too big for it.
    pub fn rebox(&self, id: i64, how: &How, from: Size) -> Result<(Carton, bool)> {
        let (o, b) = (self.order(id)?, self.boxes()?);
        let [long, wide, high] = match how {
            How::Usual => return Ok((self.carton_free(&o.key)?, false)),
            How::Size(s) => *s,
            How::Named(n) => b.saved.iter().find(|b| b.name == *n).map(|b| [b.long, b.wide, b.high]).with_context(|| format!("You have no box called {n}."))?,
            How::Bigger | How::Smaller => b.step(&o, from, *how == How::Bigger)?,
        };
        let small = b.sizes(&o).is_some_and(|all| !fits(&all, sorted([long, wide, high])));
        Ok((self.carton(&o.key, long, wide, high)?, small))
    }

    pub fn box_kept(&self, key: &str) -> Result<Kept> {
        let parcel = self.conn.query_row("SELECT ounces,long,wide,high FROM parcels WHERE key=?", [key], |r| Ok(Parcel { ounces: r.get(0)?, long: r.get(1)?, wide: r.get(2)?, high: r.get(3)? })).optional()?;
        let carton = self.conn.query_row("SELECT long,wide,high FROM cartons WHERE key=?", [key], |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?])).optional()?;
        Ok(Kept { parcel, carton })
    }

    /// Puts it back exactly as it was written down before.
    pub fn box_back(&self, key: &str, k: &Kept) -> Result<()> {
        self.conn.execute("DELETE FROM parcels WHERE key=?", [key])?;
        self.conn.execute("DELETE FROM cartons WHERE key=?", [key])?;
        if let Some(p) = &k.parcel {
            self.conn.execute("INSERT INTO parcels(key,ounces,long,wide,high) VALUES(?,?,?,?,?)", params![key, p.ounces, p.long, p.wide, p.high])?;
        }
        if let Some([l, w, h]) = k.carton {
            self.conn.execute("INSERT INTO cartons(key,long,wide,high) VALUES(?,?,?,?)", params![key, l, w, h])?;
        }
        Ok(())
    }

    /// Nobody says any more which box these go in, so the app picks it again.
    pub fn carton_free(&self, key: &str) -> Result<Carton> {
        self.conn.execute("DELETE FROM cartons WHERE key=?", [key])?;
        self.conn.execute("UPDATE parcels SET long=0,wide=0,high=0 WHERE key=?", [key])?;
        Ok(self.orders_shown()?.into_iter().find(|o| o.key == key && matches!(o.status.as_str(), "ready" | "hold")).map(|o| o.carton).unwrap_or_default())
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
    pub fn sides(&self, cm: bool) -> String {
        let one = |n: f64| { let n = if cm { n * 2.54 } else { n }; ((n * 10.0).round() / 10.0).to_string() };
        format!("{} by {} by {}", one(self.long), one(self.wide), one(self.high))
    }
    /// Its name or its size, as part of a sentence.
    pub fn brief(&self, cm: bool) -> String {
        if self.name.trim().is_empty() { format!("{} box", self.sides(cm)) } else { self.called() }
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
    fn knows_which_others_to_try() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Db::open(dir.path()).unwrap();
        let mut part = |name: &str, size: &str| db.add(Item { name: name.into(), size: size.into(), count: 5, ..Default::default() }, "").unwrap().id;
        let (rack, fuse) = (part("Oven rack", "11 x 8 x 2"), part("Fuse", ""));
        db.set("boxes", r#"[{"name":"Tiny","long":7,"wide":5,"high":2,"weight":2},{"name":"Cube","long":12,"wide":9,"high":6,"weight":6},{"name":"Same cube","long":9,"wide":12,"high":6},{"name":"Flat","long":14,"wide":10,"high":3,"weight":5},{"name":"Big","long":16,"wide":12,"high":8},{"name":"Bigger","long":20,"wide":16,"high":14},{"name":"Pole","long":100,"wide":20,"high":20},{"name":"Thin","long":24,"wide":20,"high":2.5}]"#).unwrap();
        let o = |item: i64, p: [f64; 3]| {
            let lines = vec![Line { item, name: format!("Part {item}"), count: 1, ..Default::default() }];
            Order { key: crate::orders::key(&lines), lines, parcel: Some(Parcel { ounces: 30.0, long: p[0], wide: p[1], high: p[2] }), ..Default::default() }
        };
        let tried = |db: &Db, o: &Order| db.boxes().unwrap().others(o).into_iter().map(|(c, p)| (c.name, p.ounces)).collect::<Vec<_>>();
        let (cube, usual) = ([12.0, 9.0, 6.0], [9.0, 6.0, 4.0]);
        // Never the one that is too small, nor the same one again, nor one that no carrier takes. The flattest is in it.
        // Each has its own weight in place of the cube's, where both are known.
        let want = |l: &[(&str, f64)]| l.iter().map(|(n, w)| (n.to_string(), *w)).collect::<Vec<_>>();
        assert_eq!(tried(&db, &o(rack, cube)), want(&[("Flat", 29.0), ("Thin", 30.0), ("Big", 30.0)]));
        // With no size for a part, only what is at least as big every way. "Flat" is lower than the cube.
        assert_eq!(tried(&db, &o(fuse, cube)), want(&[("Big", 30.0), ("Bigger", 30.0)]));
        assert_eq!(tried(&db, &o(fuse, usual)), want(&[("Cube", 36.0), ("Big", 30.0), ("Bigger", 30.0)]));
        assert!(db.boxes().unwrap().others(&o(rack, cube)).len() < MOST);
        // A size of nobody's box was typed by a person, and one that was picked stays too.
        assert_eq!(tried(&db, &o(rack, [13.0, 9.0, 6.0])), []);
        let one = o(rack, cube);
        db.carton(&one.key, 12.0, 9.0, 6.0).unwrap();
        assert_eq!(tried(&db, &one), []);
        db.carton_free(&one.key).unwrap();
        assert_eq!(tried(&db, &one).len(), 3);
        // Another size with the weight is as good as picking it. The same one isn't.
        let p = |long: f64| Parcel { ounces: 20.0, long, wide: 9.0, high: 6.0 };
        db.parcel_typed(&one.key, &p(12.0)).unwrap();
        db.parcel_typed(&one.key, &p(12.04)).unwrap();
        assert!(!db.boxes().unwrap().fixed(&one));
        db.parcel_typed(&one.key, &p(16.0)).unwrap();
        assert!(db.boxes().unwrap().fixed(&one));
        // Nothing to go by.
        assert_eq!(tried(&db, &Order { parcel: None, ..one }), []);
    }

    #[test]
    fn takes_the_next_box() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Db::open(dir.path()).unwrap();
        db.add(Item { name: "Enamel Mug".into(), sku: "MUG-BLUE".into(), count: 9, ..Default::default() }, "").unwrap();
        db.take_orders("etsy", &crate::orders::sample()).unwrap();
        db.set("boxes", r#"[{"name":"Small","long":7,"wide":5,"high":2},{"name":"Medium box","long":14,"wide":10,"high":6},{"name":"Flat","long":20,"wide":16,"high":3},{"name":"Big","long":20,"wide":14,"high":12}]"#).unwrap();
        let from = |db: &Db| { let c = db.order(1).unwrap().carton; [c.long, c.wide, c.high] };
        let go = |db: &Db, how: How| db.rebox(1, &how, from(db)).map(|(c, small)| (c.name, small)).map_err(|e| e.to_string());
        let ok = |n: &str| Ok((n.to_string(), false));
        let key = db.order(1).unwrap().key;
        let before = db.box_kept(&key).unwrap();
        // With no size for the parts, up is only what is at least as big every way, and down has to be named.
        assert_eq!(from(&db), [9.0, 6.0, 4.0]);
        assert_eq!(go(&db, How::Bigger), ok("Medium box"));
        assert_eq!(go(&db, How::Bigger), ok("Big"));
        assert_eq!(go(&db, How::Bigger), Err("You have no bigger box. You can add one under Your boxes.".into()));
        assert_eq!(go(&db, How::Smaller), Err("I don't know how big the parts are. If it fits, say use the flat box.".into()));
        assert_eq!(go(&db, How::Named("Small".into())), ok("Small"));
        assert_eq!(go(&db, How::Named("Huge".into())), Err("You have no box called Huge.".into()));
        assert_eq!(go(&db, How::Usual), ok(""));
        assert_eq!(from(&db), [9.0, 6.0, 4.0]);
        // Known sizes: the next one down that they still fit in, and a word when they don't.
        let item = db.order(1).unwrap().lines[0].item;
        let i = db.get(item).unwrap().unwrap();
        db.save(crate::db::Item { size: "8 x 5 x 2".into(), ..i }).unwrap();
        db.rebox(1, &How::Named("Big".into()), from(&db)).unwrap();
        assert_eq!(go(&db, How::Smaller), ok("Flat"));
        assert_eq!(go(&db, How::Smaller), ok("Medium box"));
        assert_eq!(go(&db, How::Smaller), ok(""));
        assert_eq!(go(&db, How::Smaller), Err("It doesn't fit in a smaller box.".into()));
        assert_eq!(go(&db, How::Size([7.0, 5.0, 2.0])), Ok(("Small".into(), true)));
        assert_eq!(go(&db, How::Smaller), Err("You have no smaller box.".into()));
        // Back to nothing at all, and to a weight with its box.
        db.box_back(&key, &before).unwrap();
        assert_eq!(db.box_kept(&key).unwrap(), before);
        db.parcel(&key, &Parcel { ounces: 9.0, long: 14.0, wide: 10.0, high: 6.0 }).unwrap();
        let was = db.box_kept(&key).unwrap();
        db.rebox(1, &How::Size([10.0; 3]), from(&db)).unwrap();
        db.parcel(&key, &Parcel { ounces: 90.0, ..Default::default() }).unwrap();
        db.box_back(&key, &was).unwrap();
        assert_eq!((db.box_kept(&key).unwrap(), db.order(1).unwrap().parcel.unwrap().ounces, from(&db)), (was, 9.0, [14.0, 10.0, 6.0]));
    }

    #[test]
    fn an_order_keeps_the_box_of_its_label() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Db::open(dir.path()).unwrap();
        db.take_orders("sample", &crate::orders::sample()).unwrap();
        let flat = Carton { long: 14.0, wide: 10.0, high: 3.0, ..Default::default() };
        let of = |db: &Db| { let c = db.order(1).unwrap().carton; (c.long, c.why) };
        let was = of(&db);
        db.buying(1, "r").unwrap();
        db.goes_in(1, Some(&flat)).unwrap();
        assert_eq!(of(&db), (14.0, "cheap".into()));
        db.not_bought(1).unwrap();
        assert_eq!(of(&db), was);
        // A weight without a box gets the box that it would go in.
        let key = db.order(1).unwrap().key;
        db.parcel(&key, &Parcel { ounces: 9.0, ..Default::default() }).unwrap();
        assert_eq!(db.order(1).unwrap().parcel.unwrap().long, was.0);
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
