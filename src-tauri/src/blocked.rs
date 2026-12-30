//! Buyers and addresses that you don't want to ship to. A new order that fits one of them goes on hold as it comes in,
//! with the reason beside it. Nothing is cancelled and the store hears nothing: what happens next is up to you.

use crate::db::{squash, Db};
use crate::orders::Order;
use crate::{say, station, Out, St};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

const MOST: usize = 2000;

/// Any one of these is enough: the same email, the same house, or the same name in the same ZIP code.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Blocked {
    pub id: u64,
    pub name: String,
    pub mail: String,
    pub street: String,
    pub zip: String,
    pub why: String,
    pub on: String,
}

/// The same mailbox, however it is written: a dot or a word behind a plus changes nothing at Gmail.
fn mailbox(s: &str) -> String {
    let s = s.trim().to_lowercase();
    let Some((who, at)) = s.split_once('@') else { return String::new() };
    let who = who.split('+').next().unwrap_or("");
    if ["gmail.com", "googlemail.com"].contains(&at) { format!("{}@gmail.com", who.replace('.', "")) } else { format!("{who}@{at}") }
}
/// The same street, however it is shortened, without the flat or the unit.
fn street(s: &str) -> String {
    let mut out = vec![];
    let s = s.to_lowercase();
    for w in s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) {
        if ["apt", "unit", "suite", "ste", "apartment", "flat", "floor", "fl"].contains(&w) {
            break;
        }
        out.push(match w {
            "street" => "st", "avenue" | "av" => "ave", "road" => "rd", "drive" => "dr", "lane" => "ln", "court" => "ct", "place" => "pl", "boulevard" => "blvd", "highway" => "hwy", "circle" => "cir", "parkway" => "pkwy",
            "north" => "n", "south" => "s", "east" => "e", "west" => "w", "northeast" => "ne", "northwest" => "nw", "southeast" => "se", "southwest" => "sw",
            w => w,
        });
    }
    out.join(" ")
}
/// The first five of "83837-1204", and all of a code from elsewhere.
fn zip(s: &str) -> String {
    let z = squash(s);
    if z.len() == 9 && z.bytes().all(|c| c.is_ascii_digit()) { z[..5].into() } else { z }
}

impl Blocked {
    pub fn fits(&self, o: &Order) -> bool {
        let (m, s, z) = (mailbox(&self.mail), street(&self.street), zip(&self.zip));
        let near = !z.is_empty() && z == zip(&o.to.zip);
        !m.is_empty() && m == mailbox(&o.mail) || near && !s.is_empty() && s == street(&o.to.street1) || near && s.is_empty() && !self.name.trim().is_empty() && squash(&self.name) == squash(&o.to.name)
    }
}

impl Db {
    pub fn blocked(&self) -> Vec<Blocked> {
        self.settings().ok().and_then(|s| serde_json::from_str(s.get("blocked")?).ok()).unwrap_or_default()
    }

    /// Puts orders that fit on hold, and says how many.
    pub fn stop_blocked(&self, ids: &[i64]) -> Result<usize> {
        let all = self.blocked();
        let mut n = 0;
        if all.is_empty() {
            return Ok(0);
        }
        for id in ids {
            let o = self.order(*id)?;
            // One that is on hold already keeps its note, and one with a paid label is on its way.
            let open = matches!(o.status.as_str(), "ready" | "hold") && matches!(o.label.state.as_str(), "" | "practice");
            if let Some(b) = all.iter().find(|b| open && b.fits(&o)) {
                self.hold(&[o.id], true)?;
                self.note(o.id, &if b.why.is_empty() { "Blocked buyer".to_string() } else { format!("Blocked: {}", b.why) })?;
                n += 1;
            }
        }
        Ok(n)
    }

    /// Adds one, and holds what is already here. Gives back how many orders that were.
    pub fn block(&mut self, mut b: Blocked) -> Result<usize> {
        for s in [&mut b.name, &mut b.mail, &mut b.street, &mut b.zip, &mut b.why] {
            *s = s.trim().chars().take(200).collect();
        }
        ensure!(!mailbox(&b.mail).is_empty() || !zip(&b.zip).is_empty() && (!street(&b.street).is_empty() || !squash(&b.name).is_empty()), "Fill in an email address, or a ZIP code with a street or a name.");
        let mut all = self.blocked();
        ensure!(all.len() < MOST, "That's the most that fit on the list.");
        b.id = all.iter().map(|b| b.id).max().unwrap_or(0) + 1;
        b.on = crate::db::now()[..10].into();
        let was: Vec<i64> = self.orders_shown()?.iter().filter(|o| o.status == "ready" && b.fits(o)).map(|o| o.id).collect();
        all.push(b);
        self.set("blocked", &serde_json::to_string(&all)?)?;
        self.stop_blocked(&was)
    }

    pub fn unblock(&mut self, id: u64) -> Result<()> {
        let all: Vec<_> = self.blocked().into_iter().filter(|b| b.id != id).collect();
        self.set("blocked", &serde_json::to_string(&all)?)
    }
}

#[tauri::command]
pub fn block(app: AppHandle, s: St, who: Blocked) -> Out<usize> {
    let n = say(s.with(|d| d.block(who)))?;
    station::show(&app);
    let _ = app.emit("orders", ());
    Ok(n)
}
#[tauri::command]
pub fn unblock(s: St, id: u64) -> Out<()> {
    say(s.with(|d| d.unblock(id)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orders::{Address, FromStore, Is, Line};

    #[test]
    fn the_same_buyer_is_known_however_it_is_written() {
        assert_eq!(mailbox(" J.Doe+shop@GMail.com"), mailbox("jdoe@googlemail.com"));
        assert_ne!(mailbox("j.doe@example.com"), mailbox("jdoe@example.com"));
        assert_eq!(street("12 North Main Street, Apt 4"), street("12 N. Main St #4".split('#').next().unwrap()));
        assert_ne!(street("12 Main St"), street("120 Main St"));
        assert_eq!((zip("83837-1204"), zip("sw1a 1aa")), ("83837".into(), "sw1a1aa".into()));
    }

    #[test]
    fn new_orders_from_a_blocked_buyer_wait() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Db::open(dir.path()).unwrap();
        let one = |ext: &str, name: &str, mail: &str, street: &str| FromStore { ext: ext.into(), no: ext.into(), is: Is::Ready, mail: mail.into(), to: Address { name: name.into(), street1: street.into(), city: "Kellogg".into(), state: "ID".into(), zip: "83837".into(), ..Default::default() }, lines: vec![Line { name: "Pump".into(), count: 1, ..Default::default() }], placed: "2026-12-30T10:00:00Z".into(), ..Default::default() };
        d.take_orders("ebay", &[one("1", "Bo Li", "bo@example.com", "1 Main Street"), one("2", "Al Fox", "al@example.com", "9 Side Rd")]).unwrap();
        let here = |d: &Db, no: &str| d.orders_shown().unwrap().into_iter().find(|o| o.no == no).map(|o| (o.status, o.note)).unwrap();
        // Blocking somebody holds what is already here.
        assert_eq!(d.block(Blocked { name: "Bo Li".into(), mail: "BO@example.com".into(), street: "1 Main St.".into(), zip: "83837-0001".into(), why: "Never paid".into(), ..Default::default() }).unwrap(), 1);
        assert_eq!(here(&d, "1"), ("hold".into(), "Blocked: Never paid".into()));
        assert_eq!(here(&d, "2").0, "ready");
        // Another name at the same house, the same email elsewhere, and somebody else next door.
        d.take_orders("ebay", &[one("3", "B. L.", "", "1 Main Street Apt 2"), one("4", "Somebody", "bo@example.com", "77 Far Away"), one("5", "Cy Day", "", "11 Main Street")]).unwrap();
        assert_eq!([here(&d, "3").0, here(&d, "4").0, here(&d, "5").0], ["hold", "hold", "ready"]);
        // Taken off hold by hand, it stays off when the store sends it again.
        let id = d.orders_shown().unwrap().iter().find(|o| o.no == "3").unwrap().id;
        d.hold(&[id], false).unwrap();
        d.take_orders("ebay", &[one("3", "B. L.", "", "1 Main Street Apt 2")]).unwrap();
        assert_eq!(here(&d, "3").0, "ready");
        d.unblock(1).unwrap();
        d.take_orders("ebay", &[one("6", "Bo Li", "bo@example.com", "1 Main Street")]).unwrap();
        assert_eq!(here(&d, "6").0, "ready");
        assert!(d.block(Blocked { name: "Bo Li".into(), ..Default::default() }).is_err());
    }
}
