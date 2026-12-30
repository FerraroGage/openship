//! What changed since a screen last asked. With 10,000 orders the whole list is several megabytes, and reading that made
//! the screen stand still for a moment after every press. So a screen says up to where it knows, and gets only the rest.

use crate::db::Db;
use crate::orders::Order;
use crate::{say, Out, St};
use anyhow::Result;
use serde::Serialize;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

/// What every order looked like the last time, and at which number that was.
#[derive(Default)]
pub struct Known {
    /// How much had been written to the shop then. The same number means that nothing changed at all.
    written: u64,
    no: u64,
    ids: Vec<i64>,
    ids_at: u64,
    each: HashMap<i64, (u64, u64)>,
}

#[derive(Debug, Default, Serialize)]
pub struct News {
    pub no: u64,
    /// Every order in its place, when one came, went or moved.
    pub ids: Option<Vec<i64>>,
    pub some: Vec<Order>,
}

impl Db {
    /// `seen` is the number that came with the last answer, or 0. Numbers start at the clock, so that one from before a
    /// restart is never taken for one of now.
    pub fn orders_since(&mut self, seen: u64) -> Result<News> {
        let written: u64 = self.conn.query_row("SELECT total_changes()", [], |r| r.get::<_, i64>(0))? as u64;
        let k = &self.known;
        if k.no != 0 && k.written == written && seen == k.no {
            return Ok(News { no: seen, ..Default::default() });
        }
        let all = self.orders_shown()?;
        let k = &mut self.known;
        if k.no == 0 {
            k.no = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_millis() as u64;
        }
        let next = k.no + 1;
        let mut new = false;
        let mut each = HashMap::with_capacity(all.len());
        for o in &all {
            let mut h = DefaultHasher::new();
            serde_json::to_vec(o)?.hash(&mut h);
            let h = h.finish();
            let at = k.each.get(&o.id).filter(|x| x.0 == h).map_or(next, |x| x.1);
            new |= at == next;
            each.insert(o.id, (h, at));
        }
        let ids: Vec<i64> = all.iter().map(|o| o.id).collect();
        if ids != k.ids {
            (k.ids, k.ids_at, new) = (ids, next, true);
        }
        (k.each, k.written) = (each, written);
        if new {
            k.no = next;
        }
        let known = seen != 0 && seen <= k.no && k.no - seen < 1_000_000_000;
        let some = all.into_iter().filter(|o| !known || k.each[&o.id].1 > seen).collect();
        Ok(News { no: k.no, ids: (!known || k.ids_at > seen).then(|| k.ids.clone()), some })
    }
}

#[tauri::command(async)]
pub fn orders_since(s: St, seen: u64) -> Out<News> {
    say(s.with(|d| d.orders_since(seen)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orders::{Address, FromStore, Line};

    #[test]
    fn only_what_changed_is_told() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Db::open(dir.path()).unwrap();
        let one = |n: &str| FromStore { ext: n.into(), no: n.into(), placed: format!("2026-12-0{n}T10:00:00Z"), to: Address { name: "Bo".into(), street1: "1 A St".into(), city: "B".into(), zip: "83837".into(), ..Default::default() }, lines: vec![Line { name: "Pump".into(), count: 1, ..Default::default() }], ..Default::default() };
        d.take_orders("ebay", &[one("1"), one("2"), one("3")]).unwrap();
        let first = d.orders_since(0).unwrap();
        assert_eq!((first.some.len(), first.ids.as_ref().unwrap().len()), (3, 3));
        // Nothing happened, or only something that no order shows.
        d.set("clock", "24").unwrap();
        let none = d.orders_since(first.no).unwrap();
        assert!(none.some.is_empty() && none.ids.is_none() && none.no == first.no);
        let id = first.some[0].id;
        d.note(id, "Call first").unwrap();
        let second = d.orders_since(first.no).unwrap();
        assert!(second.ids.is_none() && second.no > first.no);
        assert_eq!(second.some.iter().map(|o| (o.id, o.note.as_str())).collect::<Vec<_>>(), [(id, "Call first")]);
        d.take_orders("ebay", &[one("4")]).unwrap();
        let third = d.orders_since(second.no).unwrap();
        assert_eq!((third.some.len(), third.ids.unwrap().len()), (1, 4));
        // A screen that missed something in between gets both, and one that knows nothing gets everything.
        assert_eq!(d.orders_since(first.no).unwrap().some.len(), 2);
        assert_eq!(d.orders_since(0).unwrap().some.len(), 4);
        assert_eq!(d.orders_since(5).unwrap().some.len(), 4);
        let now = d.orders_since(0).unwrap().no;
        d.hold(&[id], true).unwrap();
        assert_eq!(d.orders_since(now).unwrap().some.len(), 1);
    }
}
