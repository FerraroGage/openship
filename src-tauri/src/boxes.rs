//! Several orders in one box, one order in several boxes, and tags.
//! An order that goes into the box of another keeps its own row and lines, because its store has to hear about it by
//! itself. `joined` names the order that it travels with, and `Db::orders` shows the two as one.
//! A box that is split off is a row of its own with `piece_of`, and holds the lines that the first one no longer has.

use crate::db::{now, squash, Db};
use crate::orders::{Address, Line, Order};
use crate::{say, station, Out, St};
use anyhow::{bail, ensure, Result};
use rusqlite::params;
use serde::Serialize;
use std::collections::HashMap;
use tauri::AppHandle;

/// Between the store's own number for an order and the number of the box.
pub const BOX: char = '\u{1f}';

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Mate {
    pub id: i64,
    pub no: String,
    pub store: String,
}

/// The number that the store knows, without the number of the box.
pub fn real(ext: &str) -> &str {
    ext.split(BOX).next().unwrap_or(ext)
}

/// Whether two orders go to the same person at the same door.
pub fn same_door(a: &Address, b: &Address) -> bool {
    let of = |x: &Address| (squash(&x.name), squash(&format!("{}{}", x.street1, x.street2)), x.zip.chars().take(5).collect::<String>(), squash(&x.country));
    a.whole() && of(a) == of(b)
}

/// Takes `n` off a line. Walmart numbers each one of a line, so the numbers are shared out too.
fn cut(l: &mut Line, n: i64) -> Line {
    let mut off = Line { count: n, ..l.clone() };
    let nums: Vec<&str> = l.ext.split(',').collect();
    if nums.len() > 1 && nums.len() as i64 == l.count {
        let (stay, go) = nums.split_at((l.count - n) as usize);
        (off.ext, l.ext) = (go.join(","), stay.join(","));
    }
    l.count -= n;
    off
}

/// What is left of a line that a store sent, once the ones in other boxes are taken off. Nothing when all of it is.
pub fn left(mut l: Line, gone: &[Line]) -> Option<Line> {
    for g in gone.iter().filter(|g| squash(&g.sku) == squash(&l.sku)) {
        if g.ext == l.ext {
            l.count -= g.count;
        } else if l.ext.contains(',') {
            let (went, stay): (Vec<&str>, Vec<&str>) = l.ext.split(',').partition(|n| g.ext.split(',').any(|x| x == *n));
            if went.is_empty() {
                continue;
            }
            l.count -= g.count;
            l.ext = stay.join(",");
        }
    }
    (l.count > 0).then_some(l)
}

impl Db {
    /// Puts orders into the box of the first of them, the one that has to go out soonest.
    pub fn join(&self, ids: &[i64]) -> Result<i64> {
        let mut all = self.orders(Some(ids))?;
        ensure!(all.len() > 1, "Pick two orders or more.");
        if let Some(o) = all.iter().find(|o| o.status != "ready" || !matches!(o.label.state.as_str(), "" | "practice")) {
            bail!("Order {} isn't waiting for a label, so it can't go in with another.", o.no);
        }
        if all.iter().any(|o| !same_door(&o.to, &all[0].to)) {
            bail!("These don't all go to the same person at the same address.");
        }
        if all.iter().any(|o| o.piece_of != 0 || o.pieces) {
            bail!("One of these is already split into boxes. Put it back together first.");
        }
        // One that was paid for goes before a replacement, because the first one stands for the sale.
        all.sort_by(|a, b| (a.resend.is_some(), a.due.is_empty(), &a.due, a.id).cmp(&(b.resend.is_some(), b.due.is_empty(), &b.due, b.id)));
        let first = all[0].id;
        for o in &all[1..] {
            self.conn.execute("UPDATE orders SET joined=?1 WHERE id=?2 OR joined=?2", [first, o.id])?;
        }
        self.conn.execute("UPDATE orders SET packed=0, packed_at='' WHERE id=?", [first])?;
        Ok(first)
    }

    /// Each order gets a box of its own again.
    pub fn part(&self, id: i64) -> Result<()> {
        let o = self.order(id)?;
        ensure!(matches!(o.status.as_str(), "ready" | "hold") && matches!(o.label.state.as_str(), "" | "practice"), "This box already has its label.");
        self.conn.execute("UPDATE orders SET joined=0 WHERE joined=?", [id])?;
        Ok(())
    }

    /// Orders that no longer share the fate of the one they were put with stand on their own again: cancelled at the
    /// store, shipped from somewhere else, or put with one that is gone.
    pub fn loosen(&self) -> Result<()> {
        self.conn.execute(
            "UPDATE orders SET joined=0 WHERE joined<>0 AND (NOT EXISTS(SELECT 1 FROM orders p WHERE p.id=orders.joined) OR status<>(SELECT p.status FROM orders p WHERE p.id=orders.joined))",
            [],
        )?;
        Ok(())
    }

    /// Sends some of an order in a second box: `take` says how many of each line go into it.
    pub fn split(&self, id: i64, take: &[i64]) -> Result<i64> {
        let mut o = self.order(id)?;
        ensure!(o.status == "ready" && matches!(o.label.state.as_str(), "" | "practice"), "This order can't be split any more.");
        ensure!(o.with.is_empty(), "Orders that share a box have to be taken apart first.");
        ensure!(take.len() == o.lines.len() && take.iter().zip(&o.lines).all(|(n, l)| (0..=l.count).contains(n)), "The order changed meanwhile. Try again.");
        let (go, all): (i64, i64) = (take.iter().sum(), o.lines.iter().map(|l| l.count).sum());
        ensure!(go > 0 && go < all, "Put at least one thing in each box.");
        let whole = if o.piece_of != 0 { o.piece_of } else { o.id };
        let boxes: i64 = self.conn.query_row("SELECT COUNT(*) FROM orders WHERE piece_of=?", [whole], |r| r.get(0))?;
        let first = self.order(whole)?;
        // A number that was used before and put back can come again, so the next free one is looked for.
        let free = |n: &i64| self.conn.query_row("SELECT NOT EXISTS(SELECT 1 FROM orders WHERE store=? AND ext=?)", params![first.store, format!("{}{BOX}{n}", first.ext)], |r| r.get::<_, bool>(0)).unwrap_or(false);
        let n = (boxes + 2..boxes + 200).find(free).unwrap_or(boxes + 2);
        let off: Vec<Line> = o.lines.iter_mut().zip(take).filter(|(_, n)| **n > 0).map(|(l, n)| cut(l, *n)).collect();
        let paid: i64 = off.iter().map(|l| l.price * l.count).sum::<i64>().min(o.total);
        self.conn.execute_batch("SAVEPOINT split")?;
        let done = (|| -> Result<i64> {
            self.conn.execute(
                "INSERT INTO orders(store,ext,no,addr,mail,total,placed,due,service,status,note,via,tags,ship_from,said,gift,whose,ship_paid,piece_of) SELECT store,?,?,addr,mail,?,placed,due,service,status,note,via,tags,ship_from,said,gift,whose,ship_paid,? FROM orders WHERE id=?",
                params![format!("{}{BOX}{n}", first.ext), format!("{}-{n}", first.no), paid, whole, id],
            )?;
            let new = self.conn.last_insert_rowid();
            self.conn.execute("UPDATE orders SET total=total-?, packed=0, packed_at='', l_state='' WHERE id=?", params![paid, id])?;
            self.conn.execute("DELETE FROM lines WHERE ord=?", [id])?;
            self.put_lines(id, o.lines.iter().filter(|l| l.count > 0))?;
            self.put_lines(new, off.iter())?;
            Ok(new)
        })();
        self.conn.execute_batch(if done.is_ok() { "RELEASE split" } else { "ROLLBACK TO split; RELEASE split" })?;
        done
    }

    pub fn put_lines<'a>(&self, id: i64, lines: impl Iterator<Item = &'a Line>) -> Result<()> {
        for l in lines {
            self.conn.execute("INSERT INTO lines(ord,ext,sku,name,options,count,price,item,image,said,note) VALUES(?,?,?,?,?,?,?,?,?,?,?)", params![id, l.ext, l.sku, l.name, l.options, l.count, l.price, l.item, l.image, l.said, l.note])?;
        }
        Ok(())
    }

    /// Puts the boxes of an order that haven't gone out back into one. Gives back the order they are in.
    pub fn unsplit(&self, id: i64) -> Result<i64> {
        let o = self.order(id)?;
        let whole = if o.piece_of != 0 { o.piece_of } else { o.id };
        let mut boxes: Vec<Order> = self.boxes_of(whole)?.into_iter().filter(|b| b.status == "ready" && matches!(b.label.state.as_str(), "" | "practice")).collect();
        ensure!(boxes.len() > 1, "The other box is already on its way.");
        // The first one stays when it is still here, because it is the one that the store's news goes to.
        boxes.sort_by_key(|b| b.id);
        let stay = boxes.remove(0);
        let mut lines = stay.lines;
        for l in boxes.iter().flat_map(|b| &b.lines) {
            match lines.iter_mut().find(|x| squash(&x.sku) == squash(&l.sku) && (x.ext == l.ext || x.ext.contains(',') || l.ext.contains(',')) && x.name == l.name && x.said == l.said) {
                Some(x) => {
                    x.count += l.count;
                    // Each box may have got a note of its own meanwhile.
                    if !l.note.is_empty() && !x.note.lines().any(|t| t == l.note) {
                        x.note = [x.note.as_str(), &l.note].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n");
                    }
                    if x.ext != l.ext {
                        x.ext = format!("{},{}", x.ext, l.ext);
                    }
                }
                None => lines.push(l.clone()),
            }
        }
        self.conn.execute_batch("SAVEPOINT unsplit")?;
        let done = (|| -> Result<i64> {
            for b in &boxes {
                self.conn.execute("DELETE FROM lines WHERE ord=?", [b.id])?;
                self.conn.execute("DELETE FROM checks WHERE ord=?", [b.id])?;
                self.conn.execute("DELETE FROM orders WHERE id=?", [b.id])?;
            }
            self.conn.execute("DELETE FROM lines WHERE ord=?", [stay.id])?;
            self.put_lines(stay.id, lines.iter())?;
            self.conn.execute("UPDATE orders SET total=total+?, packed=0, packed_at='' WHERE id=?", params![boxes.iter().map(|b| b.total).sum::<i64>(), stay.id])?;
            Ok(stay.id)
        })();
        self.conn.execute_batch(if done.is_ok() { "RELEASE unsplit" } else { "ROLLBACK TO unsplit; RELEASE unsplit" })?;
        done
    }

    /// Every box of an order, the first one included.
    pub fn boxes_of(&self, whole: i64) -> Result<Vec<Order>> {
        let mut q = self.conn.prepare("SELECT id FROM orders WHERE id=?1 OR piece_of=?1")?;
        let ids: Vec<i64> = q.query_map([whole], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        self.orders(Some(&ids))
    }

    /// The lines of an order that went into other boxes, and what was paid for them.
    pub fn elsewhere(&self, id: i64) -> Result<(Vec<Line>, i64)> {
        let mut q = self.conn.prepare("SELECT l.ext,l.sku,l.count FROM lines l JOIN orders o ON o.id=l.ord WHERE o.piece_of=?")?;
        let lines = q.query_map([id], |r| Ok(Line { ext: r.get(0)?, sku: r.get(1)?, count: r.get(2)?, ..Default::default() }))?.collect::<rusqlite::Result<_>>()?;
        Ok((lines, self.conn.query_row("SELECT COALESCE(SUM(total),0) FROM orders WHERE piece_of=?", [id], |r| r.get(0))?))
    }

    /// What was done to the order whose label was bought holds for the ones that travel with it, at no cost of their own.
    pub fn along(&self, id: i64) -> Result<()> {
        self.conn.execute(
            "UPDATE orders SET status='shipped', shipped=?1, (l_state,l_carrier,l_service,l_tracking,l_at)=(SELECT l_state,l_carrier,l_service,l_tracking,l_at FROM orders p WHERE p.id=?2) WHERE joined=?2",
            params![now(), id],
        )?;
        Ok(())
    }

    /// Shows orders that travel together as one: the things in all of them, and what was paid for all of them.
    pub fn merged(&self, all: Vec<Order>, rows: impl Fn(&[i64]) -> Result<Vec<Order>>) -> Result<Vec<Order>> {
        let mut q = self.conn.prepare("SELECT id,joined FROM orders WHERE joined<>0 ORDER BY id")?;
        let mut mates: HashMap<i64, Vec<i64>> = HashMap::new();
        for r in q.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
            let (id, with) = r?;
            mates.entry(with).or_default().push(id);
        }
        if mates.is_empty() {
            return Ok(all);
        }
        let wanted: Vec<i64> = all.iter().filter_map(|o| mates.get(&o.id)).flatten().copied().collect();
        let mut there: HashMap<i64, Order> = if wanted.is_empty() { HashMap::new() } else { rows(&wanted)?.into_iter().map(|o| (o.id, o)).collect() };
        let mut out = vec![];
        for mut o in all {
            // Every box of a split order has what was paid for shipping, and here it counts once.
            let whole = |o: &Order| if o.piece_of != 0 { o.piece_of } else { o.id };
            let mut paid = vec![whole(&o)];
            for m in mates.get(&o.id).into_iter().flatten().filter_map(|id| there.remove(id)) {
                o.total += m.total;
                if !paid.contains(&whole(&m)) {
                    paid.push(whole(&m));
                    o.ship_paid += m.ship_paid;
                }
                for (all, more) in [(&mut o.said, m.said), (&mut o.gift, m.gift)] {
                    if !more.is_empty() && !all.contains(&more) {
                        *all = [std::mem::take(all), more].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("\n");
                    }
                }
                o.with.push(Mate { id: m.id, no: m.no, store: if m.via.is_empty() { m.store } else { m.via } });
                for l in m.lines {
                    // Two of the same thing from two orders are one line here. Each order still has its own.
                    match o.lines.iter_mut().find(|x| x.alike(&l)) {
                        Some(x) => x.count += l.count,
                        None => o.lines.push(l),
                    }
                }
                for t in m.tags {
                    if !o.tags.contains(&t) {
                        o.tags.push(t);
                    }
                }
            }
            out.push(o);
        }
        Ok(out)
    }

    pub fn tag(&self, ids: &[i64], tag: &str, on: bool) -> Result<()> {
        let tag = tag.trim().replace('\n', " ");
        ensure!(!tag.is_empty() && tag.chars().count() <= 30, "A tag has 1 to 30 letters.");
        for id in ids {
            let was: String = self.conn.query_row("SELECT tags FROM orders WHERE id=?", [id], |r| r.get(0))?;
            let mut all = tags(&was);
            all.retain(|t| *t != tag);
            if on {
                all.push(tag.clone());
            }
            self.conn.execute("UPDATE orders SET tags=?2 WHERE id=?1 OR joined=?1", params![id, all.join("\n")])?;
        }
        Ok(())
    }

    /// A tag that is given up leaves every order.
    pub fn tag_gone(&self, tag: &str) -> Result<()> {
        let mut q = self.conn.prepare("SELECT id,tags FROM orders WHERE tags<>''")?;
        let all: Vec<(i64, String)> = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        for (id, was) in all {
            let left: Vec<String> = tags(&was).into_iter().filter(|t| t != tag).collect();
            self.conn.execute("UPDATE orders SET tags=? WHERE id=?", params![left.join("\n"), id])?;
        }
        Ok(())
    }
}

pub fn tags(s: &str) -> Vec<String> {
    s.lines().map(str::trim).filter(|t| !t.is_empty()).map(String::from).collect()
}

pub fn news(app: &AppHandle) {
    use tauri::Emitter;
    station::arrived(app);
    let _ = app.emit("orders", ());
}

#[tauri::command(async)]
pub fn box_join(app: AppHandle, s: St, ids: Vec<i64>) -> Out<i64> {
    let id = say(s.with(|d| d.join(&ids)))?;
    news(&app);
    Ok(id)
}

#[tauri::command(async)]
pub fn box_part(app: AppHandle, s: St, id: i64) -> Out<()> {
    say(s.with(|d| d.part(id)))?;
    news(&app);
    Ok(())
}

#[tauri::command(async)]
pub fn box_split(app: AppHandle, s: St, id: i64, take: Vec<i64>) -> Out<i64> {
    let new = say(s.with(|d| d.split(id, &take)))?;
    news(&app);
    Ok(new)
}

#[tauri::command(async)]
pub fn box_unsplit(app: AppHandle, s: St, id: i64) -> Out<i64> {
    let id = say(s.with(|d| d.unsplit(id)))?;
    news(&app);
    Ok(id)
}

#[tauri::command(async)]
pub fn order_tag(s: St, ids: Vec<i64>, tag: String, on: bool) -> Out<()> {
    say(s.with(|d| d.tag(&ids, &tag, on)))
}

#[tauri::command(async)]
pub fn tag_gone(s: St, tag: String) -> Out<()> {
    say(s.with(|d| d.tag_gone(&tag)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Item;
    use crate::orders::{FromStore, Is, Label};

    fn door(name: &str) -> Address {
        Address { name: name.into(), street1: "12 Example St.".into(), city: "Boise".into(), state: "ID".into(), zip: "83702".into(), country: "US".into(), ..Default::default() }
    }

    fn line(ext: &str, sku: &str, count: i64) -> Line {
        Line { ext: ext.into(), sku: sku.into(), name: format!("Part {sku}"), count, price: 1000, ..Default::default() }
    }

    fn order(ext: &str, name: &str, due: &str, lines: &[Line]) -> FromStore {
        FromStore { ext: ext.into(), no: format!("#{ext}"), to: door(name), due: due.into(), total: lines.iter().map(|l| l.price * l.count).sum(), lines: lines.to_vec(), ..Default::default() }
    }

    fn db() -> (tempfile::TempDir, Db) {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        for sku in ["A1", "B2"] {
            d.add(Item { name: sku.into(), part_no: sku.into(), count: 10, ..Default::default() }, "Added").unwrap();
        }
        (t, d)
    }

    fn sees(d: &Db) -> Vec<(String, String, Vec<(String, i64)>, i64)> {
        let mut v: Vec<_> = d.orders_shown().unwrap().into_iter().map(|o| (o.no, o.status, o.lines.into_iter().map(|l| (l.sku, l.count)).collect(), o.total)).collect();
        v.sort();
        v
    }

    fn bought() -> Label {
        Label { state: "bought".into(), carrier: "USPS".into(), tracking: "9400".into(), cost: 512, ..Default::default() }
    }

    #[test]
    fn what_was_paid_for_shipping_goes_along() {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        let line = |sku: &str, count| Line { ext: sku.into(), sku: sku.into(), name: sku.into(), count, price: 1000, ..Default::default() };
        let mut a = FromStore { ship_paid: 988, ..order("1", "Ann Doe", "", &[line("A", 2)]) };
        let b = FromStore { ship_paid: 500, ..order("2", "Ann Doe", "", &[line("B", 1)]) };
        d.take_orders("ebay", &[a.clone(), b, order("3", "Bob Roe", "", &[line("C", 1)])]).unwrap();
        let paid = |d: &Db, id| d.order(id).unwrap().ship_paid;
        assert_eq!([paid(&d, 1), paid(&d, 2), paid(&d, 3)], [988, 500, 0]);
        // Nothing is said of it where nothing was paid.
        let json = |id| serde_json::to_value(d.order(id).unwrap()).unwrap().get("shipPaid").cloned();
        assert_eq!((json(1), json(3)), (Some(988.into()), None));
        // Both boxes of an order go first, and together they paid once.
        let two = d.split(1, &[1]).unwrap();
        assert_eq!([paid(&d, 1), paid(&d, two)], [988, 988]);
        d.conn.execute("UPDATE orders SET joined=1 WHERE id IN (2,?)", [two]).unwrap();
        assert_eq!(paid(&d, 1), 1488);
        d.conn.execute("UPDATE orders SET joined=0", []).unwrap();
        d.unsplit(1).unwrap();
        assert_eq!(paid(&d, 1), 988);
        // The store knows it better.
        a.ship_paid = 0;
        d.take_orders("ebay", &[a]).unwrap();
        assert_eq!(paid(&d, 1), 0);
    }

    #[test]
    fn a_note_stays_with_its_line() {
        let (_t, mut d) = db();
        let from = |said: &str| order("1", "Ann Doe", "", &[Line { said: said.into(), ..line("x", "A1", 3) }, line("y", "B2", 1)]);
        d.take_orders("etsy", &[from("For Kim"), order("2", "Ann Doe", "", &[line("z", "A1", 1), line("v", "B2", 2)])]).unwrap();
        d.line_note(1, 0, "Part A1", " Two layers of foam ").unwrap();
        assert!(d.line_note(1, 1, "Part A1", "x").is_err() && d.line_note(1, 7, "Part A1", "x").is_err());
        let sees = |d: &Db, id| d.order(id).unwrap().lines.into_iter().map(|l| (l.sku, l.count, l.said, l.note)).collect::<Vec<_>>();
        let s = String::from;
        // The store says the order again, with other words of the buyer's.
        d.take_orders("etsy", &[from("For Tim")]).unwrap();
        assert_eq!(sees(&d, 1), [(s("A1"), 3, s("For Tim"), s("Two layers of foam")), (s("B2"), 1, s(""), s(""))]);
        // It goes along into a second box, and comes back.
        let two = d.split(1, &[1, 0]).unwrap();
        assert_eq!(sees(&d, two), [(s("A1"), 1, s("For Tim"), s("Two layers of foam"))]);
        d.line_note(two, 0, "Part A1", "Glass").unwrap();
        d.unsplit(1).unwrap();
        assert_eq!(sees(&d, 1)[0], (s("A1"), 3, s("For Tim"), s("Two layers of foam\nGlass")));
        // In a box with another order, what has words on it stays a line of its own, and the rest is added up.
        let id = d.join(&[1, 2]).unwrap();
        assert_eq!(sees(&d, id).iter().map(|l| (l.0.as_str(), l.1)).collect::<Vec<_>>(), [("A1", 3), ("B2", 3), ("A1", 1)]);
        d.line_note(id, 1, "Part B2", "Careful").unwrap();
        assert_eq!(d.conn.query_row("SELECT COUNT(*) FROM lines WHERE note='Careful'", [], |r| r.get::<_, i64>(0)).unwrap(), 2);
        // Lines without any say nothing of it.
        let v = serde_json::to_value(d.order(id).unwrap()).unwrap();
        assert!(v["lines"][2].get("said").is_none() && v["lines"][2].get("note").is_none() && v["lines"][0].get("care").is_none());
    }

    #[test]
    fn two_orders_go_in_one_box() {
        let (_t, mut d) = db();
        let (one, two) = (order("1", "Ann Doe", "2027-01-05", &[line("x", "A1", 1)]), order("2", "ann doe", "2027-01-03", &[line("y", "A1", 2), line("z", "B2", 1)]));
        d.take_orders("shopify", &[one.clone(), order("3", "Bob", "", &[line("w", "A1", 1)])]).unwrap();
        d.take_orders("ebay", &[two.clone()]).unwrap();
        let id = |d: &Db, no: &str| d.orders(None).unwrap().into_iter().find(|o| o.no == no).unwrap().id;
        let (a, b, c) = (id(&d, "#1"), id(&d, "#2"), id(&d, "#3"));
        assert!(d.join(&[a, c]).is_err() && d.join(&[a]).is_err());
        // The one that is due first leads.
        assert_eq!(d.join(&[a, b]).unwrap(), b);
        let o = d.order(b).unwrap();
        assert_eq!((o.with.len(), o.with[0].no.as_str(), o.total), (1, "#1", 4000));
        assert_eq!(sees(&d)[0].2, [("A1".to_string(), 3), ("B2".to_string(), 1)]);
        assert_eq!((sees(&d).len(), d.on_table(&[]).unwrap().len()), (2, 2));
        // News from the stores changes nothing about that.
        d.take_orders("shopify", &[one.clone()]).unwrap();
        d.take_orders("ebay", &[two]).unwrap();
        assert_eq!(sees(&d).len(), 2);
        // On hold and off again, both together.
        d.hold(&[b], true).unwrap();
        d.loosen().unwrap();
        d.hold(&[b], false).unwrap();
        d.loosen().unwrap();
        assert_eq!(sees(&d).len(), 2);
        // One label. Everything comes off the shelf once, it is paid for once, and both stores hear of it with their own lines.
        d.buying(b, "r").unwrap();
        d.labelled(b, &bought()).unwrap();
        assert_eq!(d.items().unwrap().iter().map(|i| i.count).sum::<i64>(), 16);
        let mut told: Vec<_> = d.untold().unwrap().into_iter().map(|o| (o.store, o.ext, o.lines.iter().map(|l| l.count).sum::<i64>(), o.label.tracking, o.label.cost)).collect();
        told.sort();
        assert_eq!(told, [("ebay".into(), "2".into(), 3, "9400".into(), 512), ("shopify".into(), "1".into(), 1, "9400".into(), 0)]);
        assert!(d.part(b).is_err());
    }

    #[test]
    fn orders_come_apart_again() {
        let (_t, mut d) = db();
        let mut two = [order("1", "Ann", "", &[line("x", "A1", 1)]), order("2", "Ann", "", &[line("y", "B2", 1)])];
        d.take_orders("shopify", &two).unwrap();
        d.join(&[1, 2]).unwrap();
        d.part(1).unwrap();
        assert_eq!(sees(&d).len(), 2);
        // One is cancelled at the store while they are together. The other still has to go out.
        d.join(&[1, 2]).unwrap();
        two[0].is = Is::Cancelled;
        d.take_orders("shopify", &two).unwrap();
        assert_eq!(sees(&d).iter().map(|o| o.1.as_str()).collect::<Vec<_>>(), ["cancelled", "ready"]);
        assert_eq!(sees(&d)[1].2, [("B2".to_string(), 1)]);
    }

    #[test]
    fn one_order_goes_in_two_boxes() {
        let (_t, mut d) = db();
        let mut o = order("1", "Ann", "2027-01-05", &[line("x", "A1", 3), line("y", "B2", 1)]);
        d.take_orders("shopify", &[o.clone()]).unwrap();
        assert!(d.split(1, &[0, 0]).is_err() && d.split(1, &[3, 1]).is_err() && d.split(1, &[4, 0]).is_err() && d.split(1, &[1]).is_err());
        let new = d.split(1, &[1, 1]).unwrap();
        let want = [("#1".to_string(), "ready".to_string(), vec![("A1".to_string(), 2)], 2000), ("#1-2".to_string(), "ready".to_string(), vec![("A1".to_string(), 1), ("B2".to_string(), 1)], 2000)];
        assert_eq!(sees(&d), want);
        // The store still says that it is one order.
        d.take_orders("shopify", &[o.clone()]).unwrap();
        assert_eq!(sees(&d), want);
        assert!(d.order(1).unwrap().pieces && d.order(new).unwrap().piece_of == 1);
        assert!(d.join(&[1, new]).is_err());
        // A third box, from the second one, and then all of it back.
        d.split(new, &[1, 0]).unwrap();
        assert_eq!(sees(&d).iter().map(|o| o.0.as_str()).collect::<Vec<_>>(), ["#1", "#1-2", "#1-3"]);
        assert_eq!(d.unsplit(new).unwrap(), 1);
        assert_eq!(sees(&d), [("#1".to_string(), "ready".to_string(), vec![("A1".to_string(), 3), ("B2".to_string(), 1)], 4000)]);
        // The first box goes out, and the store hears about its lines only. The second one still waits, whatever the store thinks.
        let new = d.split(1, &[1, 1]).unwrap();
        d.buying(1, "r").unwrap();
        d.labelled(1, &bought()).unwrap();
        let told = d.untold().unwrap();
        assert_eq!((told.len(), told[0].ext.as_str(), told[0].lines.len(), told[0].lines[0].count, told[0].pieces), (1, "1", 1, 2, true));
        o.is = Is::Shipped;
        d.take_orders("shopify", &[o.clone()]).unwrap();
        assert_eq!(d.order(new).unwrap().status, "ready");
        assert!(d.unsplit(new).is_err());
        d.buying(new, "r2").unwrap();
        d.labelled(new, &bought()).unwrap();
        assert_eq!(d.untold().unwrap().iter().map(|o| o.ext.as_str()).collect::<Vec<_>>(), ["1", "1"]);
        assert_eq!(d.items().unwrap().iter().map(|i| i.count).sum::<i64>(), 16);
    }

    #[test]
    fn a_cancelled_order_takes_its_boxes_along() {
        let (_t, mut d) = db();
        let mut o = order("1", "Ann", "", &[line("1,2,3", "A1", 3)]);
        d.take_orders("walmart", &[o.clone()]).unwrap();
        d.split(1, &[2]).unwrap();
        d.take_orders("walmart", &[o.clone()]).unwrap();
        // Walmart numbers each one, so each box has its own numbers.
        let mut nums: Vec<_> = d.orders(None).unwrap().iter().map(|o| (o.lines[0].count, o.lines[0].ext.clone())).collect();
        nums.sort();
        assert_eq!(nums, [(1, "1".to_string()), (2, "2,3".to_string())]);
        o.is = Is::Cancelled;
        d.take_orders("walmart", &[o]).unwrap();
        assert!(d.orders(None).unwrap().iter().all(|o| o.status == "cancelled"));
    }

    #[test]
    fn tags_go_on_and_off() {
        let (_t, mut d) = db();
        d.take_orders("shopify", &[order("1", "Ann", "", &[line("x", "A1", 1)]), order("2", "Bob", "", &[line("y", "B2", 1)])]).unwrap();
        d.tag(&[1, 2], " Fragile ", true).unwrap();
        d.tag(&[1], "Gift", true).unwrap();
        d.tag(&[1], "Fragile", true).unwrap();
        assert!(d.tag(&[1], "  ", true).is_err());
        assert_eq!((d.order(1).unwrap().tags, d.order(2).unwrap().tags), (vec!["Gift".to_string(), "Fragile".into()], vec!["Fragile".to_string()]));
        d.tag(&[1], "Gift", false).unwrap();
        d.tag_gone("Fragile").unwrap();
        assert!(d.orders(None).unwrap().iter().all(|o| o.tags.is_empty()));
    }
}
