//! Asks USPS to come and get the boxes. That is free, but Shippo only passes it on for Priority Mail, Priority Mail
//! Express and what goes abroad, and once a day. The driver takes the other boxes along when they stand beside those.
//! To call it off, a person has to tell USPS the number that comes back.

use crate::db::Db;
use crate::ship::{self, Kind};
use crate::{say, station, Out, St};
use anyhow::{bail, ensure, Result};
use chrono::{Days, Local, NaiveDate};
use serde::{Deserialize, Serialize};

/// The words that USPS has for where the boxes are.
pub const PLACES: [&str; 9] = ["Front Door", "Back Door", "Side Door", "Knock on Door", "Ring Bell", "Mail Room", "Office", "Reception", "In/At Mailbox"];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Coming {
    /// Like 2026-12-31.
    pub day: String,
    /// What USPS calls it.
    pub code: String,
    pub boxes: usize,
    /// Shippo's numbers of the labels, so that no box is asked for twice.
    pub labels: Vec<String>,
}

#[derive(Serialize)]
pub struct Waits {
    /// Boxes that USPS comes for, and all the USPS boxes that are still here.
    pub good: usize,
    pub all: usize,
    pub coming: Vec<Coming>,
}

struct Here {
    txn: String,
    rate: String,
    good: bool,
}

impl Db {
    /// The pickups from today on.
    fn pickups(&self) -> Vec<Coming> {
        let today = Local::now().format("%Y-%m-%d").to_string();
        let all: Vec<Coming> = self.settings().ok().and_then(|s| serde_json::from_str(s.get("pickups")?).ok()).unwrap_or_default();
        all.into_iter().filter(|c| c.day >= today).collect()
    }

    /// USPS labels of the last days whose boxes nobody has scanned yet.
    fn usps_here(&self) -> Result<Vec<Here>> {
        let since = (Local::now() - Days::new(5)).format("%Y-%m-%d").to_string();
        let asked: Vec<String> = self.pickups().into_iter().flat_map(|c| c.labels).collect();
        let mut q = self.conn.prepare(
            "SELECT l_txn,l_rate,lower(l_service) FROM orders WHERE l_state='bought' AND l_carrier='USPS' AND joined=0 AND l_at>=? AND l_rate<>''
             AND NOT EXISTS (SELECT 1 FROM tracks t WHERE t.ord=orders.id AND t.state NOT IN ('','label'))",
        )?;
        let all = q.query_map([since], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(all.into_iter().filter(|x| !asked.contains(&x.1)).map(|(txn, rate, s)| Here { good: s.contains("priority") || s.contains("international"), txn, rate }).collect())
    }
}

/// USPS doesn't come on Sundays, and nobody is asked further ahead than a week.
fn may(day: &str, today: NaiveDate) -> Result<()> {
    use chrono::Datelike;
    let Ok(d) = NaiveDate::parse_from_str(day, "%Y-%m-%d") else { bail!("Pick a day.") };
    ensure!(d >= today && d <= today + Days::new(7), "Pick a day within the next week.");
    ensure!(d.weekday() != chrono::Weekday::Sun, "USPS doesn't come on Sundays. Pick another day.");
    Ok(())
}

#[tauri::command(async)]
pub fn pickup_now(s: St) -> Out<Waits> {
    say(s.with(|d| {
        let here = d.usps_here()?;
        Ok(Waits { good: here.iter().filter(|h| h.good).count(), all: here.len(), coming: d.pickups() })
    }))
}

/// Asks for it. One at a time, because a second one for the same day is turned away.
#[tauri::command(async)]
pub fn pickup_ask(s: St, day: String, place: String, note: String) -> Out<Coming> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    say((|| {
        crate::crew::may_buy()?;
        may(&day, Local::now().date_naive())?;
        let note = note.trim();
        ensure!(place == "Other" && !note.is_empty() || PLACES.contains(&place.as_str()), "Say where the boxes will be.");
        ensure!(note.chars().count() <= 100, "Make the note shorter.");
        ensure!(ship::kind() == Kind::Live, "Connect your postage account with a live key first, under Stores.");
        let (mut had, here) = s.with(|d| Ok((d.pickups(), d.usps_here()?)))?;
        ensure!(!had.iter().any(|c| c.day == day), "USPS comes on that day already. Put the new boxes beside the others.");
        let good: Vec<&Here> = here.iter().filter(|h| h.good).collect();
        ensure!(!good.is_empty(), "USPS only comes when at least one box goes with Priority Mail or abroad.");
        let (from, email) = station::from(&s);
        let labels: Vec<(String, String)> = good.iter().map(|h| (h.txn.clone(), h.rate.clone())).collect();
        let code = ship::pickup(&labels, &from, &email, &day, &place, note)?;
        let c = Coming { day, code, boxes: here.len(), labels: here.iter().map(|h| h.rate.clone()).collect() };
        had.push(c.clone());
        s.with(|d| d.set("pickups", &serde_json::to_string(&had)?))?;
        Ok(c)
    })())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orders::{FromStore, Label, Line};

    #[test]
    fn only_days_that_usps_works() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 30).unwrap();
        for (day, ok) in [("2026-12-30", true), ("2027-01-02", true), ("2027-01-03", false), ("2026-12-29", false), ("2027-01-07", false), ("soon", false)] {
            assert_eq!(may(day, today).is_ok(), ok, "{day}");
        }
    }

    #[test]
    fn only_what_is_still_here() {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        let one = |n: &str| FromStore { ext: n.into(), no: n.into(), lines: vec![Line { ext: "x".into(), name: "Pump".into(), count: 1, ..Default::default() }], ..Default::default() };
        d.take_orders("shopify", &["1", "2", "3", "4", "5"].map(one)).unwrap();
        for (id, carrier, service) in [(1, "USPS", "Priority Mail"), (2, "USPS", "Ground Advantage"), (3, "UPS", "Ground"), (4, "USPS", "Priority Mail"), (5, "USPS", "Priority Mail Express")] {
            d.buying(id, &format!("r{id}")).unwrap();
            d.labelled(id, &Label { state: "bought".into(), carrier: carrier.into(), service: service.into(), tracking: "94".into(), txn: format!("t{id}"), ..Default::default() }).unwrap();
        }
        // One was scanned already, and one is on another pickup.
        d.conn.execute("INSERT INTO tracks VALUES(4,'moving','','','','','')", []).unwrap();
        let day = Local::now().format("%Y-%m-%d").to_string();
        d.set("pickups", &serde_json::to_string(&[Coming { day, labels: vec!["r5".into()], ..Default::default() }]).unwrap()).unwrap();
        let mut got: Vec<(String, bool)> = d.usps_here().unwrap().into_iter().map(|h| (h.txn, h.good)).collect();
        got.sort();
        assert_eq!(got, [("t1".to_string(), true), ("t2".to_string(), false)]);
    }
}
