//! Where orders ship from. There is one main address, and there can be more of them, like a second building or a helper
//! at home. An order keeps the number of its place, picked by hand or by a rule. Without one, or when the place is gone,
//! it goes from the main address.

use crate::db::Db;
use crate::orders::{Address, Order};
use crate::{say, station, App, Out, St};
use anyhow::{ensure, Result};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    pub id: String,
    /// What people call it here. It stands on no label.
    pub title: String,
    pub email: String,
    #[serde(flatten)]
    pub at: Address,
}

/// All of them, the main one first, with nothing for its number.
#[derive(Clone, Debug, Default)]
pub struct Places(Vec<Place>);

impl Places {
    fn new(main: Place, more: Vec<Place>) -> Self {
        let mut all = vec![Place { id: String::new(), ..main.clone() }];
        for mut p in more.into_iter().filter(|p| !p.id.is_empty()) {
            // Whoever leaves these empty means the same as at the main one.
            for (its, or) in [(&mut p.at.name, &main.at.name), (&mut p.at.company, &main.at.company), (&mut p.at.phone, &main.at.phone), (&mut p.at.country, &main.at.country), (&mut p.email, &main.email)] {
                if its.trim().is_empty() {
                    *its = or.clone();
                }
            }
            all.push(p);
        }
        Self(all)
    }

    pub fn get(&self, id: &str) -> &Place {
        self.0.iter().find(|p| p.id == id).unwrap_or(&self.0[0])
    }

    /// The number of the place that really counts for one that was picked once.
    pub fn real(&self, id: &str) -> String {
        self.get(id).id.clone()
    }

    pub fn of(&self, o: &Order) -> &Place {
        self.get(&o.from)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Place> {
        self.0.iter()
    }
}

impl Db {
    pub fn places(&self) -> Places {
        let s = self.settings().unwrap_or_default();
        let get = |k: &str| s.get(k).cloned().unwrap_or_default();
        let main = Place { title: get("fromTitle"), email: get("email"), at: serde_json::from_str(&get("from")).unwrap_or_default(), ..Default::default() };
        Places::new(main, serde_json::from_str(&get("froms")).unwrap_or_default())
    }

    /// Only for orders that still wait, because the others went out from where they did.
    pub fn send_from(&self, ids: &[i64], place: &str) -> Result<()> {
        ensure!(self.places().real(place) == place, "That address isn't there any more.");
        for id in ids {
            self.conn.execute("UPDATE orders SET ship_from=?1 WHERE id=?2 AND status IN ('ready','hold') AND l_state IN ('','practice')", params![place, id])?;
        }
        Ok(())
    }
}

pub fn all(s: &App) -> Places {
    s.with(|d| Ok(d.places())).unwrap_or_else(|_| Places::new(Place::default(), vec![]))
}

/// No price that was asked for before counts for these any more, because a label holds where it comes from.
pub fn forget_prices(app: &AppHandle, s: &App, ids: Option<&[i64]>) {
    s.quotes.lock().unwrap().retain(|_, q| ids.is_some_and(|ids| q.rates.iter().all(|r| !ids.contains(&r.0))));
    if let Some(r) = &mut *s.station.run.lock().unwrap() {
        for id in ids.map_or_else(|| r.ids(), <[i64]>::to_vec) {
            r.changed(id);
        }
    }
    station::show(app);
}

#[tauri::command(async)]
pub fn order_from(app: AppHandle, s: St, ids: Vec<i64>, place: String) -> Out<()> {
    say(s.with(|d| d.send_from(&ids, &place)))?;
    forget_prices(&app, &s, Some(&ids));
    let _ = app.emit("orders", ());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orders::{FromStore, Line};

    #[test]
    fn each_order_has_its_place() {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        d.set("from", r#"{"name":"Shop","street1":"1 Main St","city":"Boise","state":"ID","zip":"83702","country":"US","phone":"1"}"#).unwrap();
        d.set("email", "shop@example.com").unwrap();
        d.set("froms", r#"[{"id":"2","title":"Garage","street1":"9 Side St","city":"Kent","state":"WA","zip":"98030"},{"id":"3","title":"Ann","name":"Ann","street1":"5 Far St","email":"ann@example.com"}]"#).unwrap();
        d.set("rules", r#"[{"name":"Heavy","when":[{"what":"total","how":"over","value":"50"}],"then":[{"do":"from","value":"3"}]},{"name":"Gone","when":[{"what":"total","how":"over","value":"1"}],"then":[{"do":"from","value":"8"}]}]"#).unwrap();
        let one = |n: &str, total| FromStore { ext: n.into(), no: n.into(), total, lines: vec![Line { ext: "x".into(), name: "Pump".into(), count: 2, price: total / 2, ..Default::default() }], ..Default::default() };
        d.take_orders("shopify", &[one("1", 1000), one("2", 1000), one("3", 9000)]).unwrap();
        d.send_from(&[2], "2").unwrap();
        assert!(d.send_from(&[1], "7").is_err());
        let at = |d: &Db, id| { let o = d.order(id).unwrap(); let all = d.places(); let p = all.of(&o); (p.at.name.clone(), p.at.zip.clone(), p.at.phone.clone(), p.email.clone()) };
        let is = |a: &str, b: &str, c: &str, e: &str| (a.to_string(), b.to_string(), c.to_string(), e.to_string());
        assert_eq!(at(&d, 1), is("Shop", "83702", "1", "shop@example.com"));
        assert_eq!(at(&d, 2), is("Shop", "98030", "1", "shop@example.com"));
        // The rule picked this one, and the rule with a place that is gone did nothing.
        assert_eq!(at(&d, 3), is("Ann", "", "1", "ann@example.com"));
        // The second box of an order goes from the same place.
        let new = d.split(2, &[1]).unwrap();
        assert_eq!(d.order(new).unwrap().from, "2");
        // What went out stays where it went from, and a place that is gone means the main one.
        d.conn.execute("UPDATE orders SET status='shipped' WHERE id=2", []).unwrap();
        d.send_from(&[2], "").unwrap();
        assert_eq!(d.order(2).unwrap().from, "2");
        d.set("froms", "[]").unwrap();
        assert_eq!(at(&d, 2).1, "83702");
        assert_eq!(d.places().iter().count(), 1);
    }
}
