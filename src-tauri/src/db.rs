//! The list itself: one SQLite file, its history, trash, undo and backups.

use anyhow::{bail, Context, Result};
use chrono::Local;
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Item {
    pub id: i64,
    /// The app's own number, such as WH-1004. Comes from the id, so it is never reused.
    pub no: String,
    pub name: String,
    pub brand: String,
    pub part_no: String,
    pub count: i64,
    pub place: String,
    pub notes: String,
    /// eBay condition number: 1000 new, 1500 open box, 3000 used, 7000 for parts.
    pub condition: String,
    pub price: String,
    pub category: String,
    pub on_ebay: bool,
    pub deleted: Option<String>,
    /// What sort of part it is, such as "Drain pump".
    pub kind: String,
    /// The seller's own number.
    pub sku: String,
    pub upc: String,
    pub asin: String,
    /// Other numbers for the same part, with commas between them.
    pub alt: String,
    /// Older numbers that this part takes the place of.
    pub replaces: String,
    /// Model numbers of the appliances it fits.
    pub fits: String,
    /// Length, width and height of the part itself in inches, like 10 x 4 x 3.
    pub size: String,
    pub cost: String,
    /// Ounces.
    pub weight: String,
    /// Nothing yet, "none" (looked and found nothing, or taken away by the person), or a stamp that is new for each photo.
    pub photo: String,
    /// Who it is bought from.
    pub supplier: String,
    /// "1" when the number on each one is noted before it ships.
    pub serials: String,
    /// How to pack it: read out and shown wherever somebody packs it. `notes` is for everything else.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub care: String,
    /// Came with the samples and goes away with them.
    pub sample: bool,
    /// What goes into it, when it is a kit. Changed by itself, never by saving the item.
    pub kit: Vec<crate::shelf::Piece>,
    /// How many of them are at another address that orders ship from. The rest is at the main one.
    #[serde(skip_deserializing)]
    pub rooms: Vec<crate::rooms::Room>,
    /// The video that shows how to put it in, when one was picked (videos.rs). Never changed by saving the item.
    #[serde(skip_deserializing, skip_serializing_if = "String::is_empty")]
    pub video: String,
}

/// The columns that version 3 and later added. Older lists get them when they are opened.
const NEWER: [&str; 14] = ["kind", "sku", "upc", "asin", "alt", "replaces", "fits", "cost", "weight", "photo", "supplier", "serials", "size", "care"];

/// For everything that would mix real things into the made-up shop.
pub const MOCKUP: &str = "Mockup mode is on. Turn it off under Settings first.";

pub fn number(id: i64) -> String {
    format!("WH-{}", 1000 + id)
}

/// Part numbers match whatever dashes, dots and spaces were typed.
pub fn squash(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, '-' | '.' | ' ' | '\t'))
        .flat_map(char::to_lowercase)
        .collect()
}

/// A number to look things up by. A bar code can come with or without zeros in front.
fn tidy(s: &str) -> String {
    let s = squash(s);
    if s.len() >= 12 && s.bytes().all(|b| b.is_ascii_digit()) { s.trim_start_matches('0').into() } else { s }
}

/// Finds the item that a store's own number means.
pub struct Finder(HashMap<String, (usize, i64)>);

impl Finder {
    /// Samples only ever match samples, so that trying things out never touches the real list.
    pub fn new(items: &[Item], sample: bool) -> Self {
        let mut all: HashMap<String, (usize, i64)> = HashMap::new();
        for i in items.iter().filter(|i| i.deleted.is_none() && i.sample == sample) {
            // A part's own number counts for more than one that it replaces.
            for (rank, list) in [&i.no, &i.sku, &i.part_no, &i.upc, &i.asin, &i.alt, &i.replaces].into_iter().enumerate() {
                for n in list.split(',').map(tidy).filter(|n| !n.is_empty()) {
                    let is = all.entry(n).or_insert((rank, i.id));
                    if rank < is.0 {
                        *is = (rank, i.id);
                    }
                }
            }
        }
        Self(all)
    }
    pub fn find(&self, number: &str) -> Option<i64> {
        self.0.get(&tidy(number)).map(|n| n.1)
    }
}

pub fn now() -> String {
    Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

const COLS: &str =
    "id,name,brand,part_no,count,place,notes,condition,price,category,on_ebay,deleted,kind,sku,upc,asin,alt,replaces,fits,cost,weight,photo,supplier,serials,sample,size,care";

fn read(r: &Row) -> rusqlite::Result<Item> {
    let id = r.get(0)?;
    Ok(Item {
        id,
        no: number(id),
        name: r.get(1)?,
        brand: r.get(2)?,
        part_no: r.get(3)?,
        count: r.get(4)?,
        place: r.get(5)?,
        notes: r.get(6)?,
        condition: r.get(7)?,
        price: r.get(8)?,
        category: r.get(9)?,
        on_ebay: r.get(10)?,
        deleted: r.get(11)?,
        kind: r.get(12)?,
        sku: r.get(13)?,
        upc: r.get(14)?,
        asin: r.get(15)?,
        alt: r.get(16)?,
        replaces: r.get(17)?,
        fits: r.get(18)?,
        cost: r.get(19)?,
        weight: r.get(20)?,
        photo: r.get(21)?,
        supplier: r.get(22)?,
        serials: r.get(23)?,
        sample: r.get(24)?,
        size: r.get(25)?,
        care: r.get(26)?,
        kit: vec![],
        rooms: vec![],
        video: String::new(),
    })
}

#[derive(Serialize)]
pub struct Event {
    pub at: String,
    pub what: String,
}

pub struct Db {
    pub conn: Connection,
    pub dir: PathBuf,
    /// How the items of the last big change looked before it. None means it did not exist.
    pub undo: Vec<(i64, Option<Item>)>,
    pub known: crate::since::Known,
}

/// The shape of the tables. Each change to it counts one up.
pub const SCHEMA: i64 = 25;

impl Db {
    pub fn open(dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(dir.join("backups"))?;
        let conn = Connection::open(dir.join("inventory.db"))?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        // Every key press in a form is saved, so writes have to be cheap.
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;")?;
        let db = Self { conn, dir: dir.into(), undo: vec![], known: Default::default() };
        db.schema()?;
        Ok(db)
    }

    fn schema(&self) -> Result<()> {
        let v: i64 = self.conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if v > SCHEMA {
            bail!("This list was made by a newer version of the app. Update the app to open it.");
        }
        self.conn.execute_batch(&format!(
            "BEGIN;
             CREATE TABLE IF NOT EXISTS items(
               id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, brand TEXT NOT NULL,
               part_no TEXT NOT NULL, count INTEGER NOT NULL, place TEXT NOT NULL, notes TEXT NOT NULL,
               condition TEXT NOT NULL, price TEXT NOT NULL, category TEXT NOT NULL,
               on_ebay INTEGER NOT NULL, deleted TEXT);
             CREATE TABLE IF NOT EXISTS history(
               id INTEGER PRIMARY KEY, item INTEGER NOT NULL, at TEXT NOT NULL,
               kind TEXT NOT NULL, was TEXT NOT NULL, what TEXT NOT NULL);
             CREATE INDEX IF NOT EXISTS history_item ON history(item);
             CREATE TABLE IF NOT EXISTS settings(k TEXT PRIMARY KEY, v TEXT NOT NULL);
             {}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}",
            crate::orders::TABLES,
            crate::books::TABLES,
            crate::parcels::TABLES,
            crate::stock::TABLES,
            crate::extras::TABLES,
            crate::customs::TABLES,
            crate::crew::TABLES,
            crate::shelf::TABLES,
            crate::mail::TABLES,
            crate::front::TABLES,
            crate::inbox::TABLES,
            crate::news::TABLES,
            crate::serials::TABLES,
            crate::resends::TABLES,
            crate::returns::TABLES,
            crate::rooms::TABLES,
            crate::programs::TABLES,
            crate::cartons::TABLES,
            crate::videos::TABLES,
            crate::switch::TABLES
        ))?;
        let newer = || -> Result<()> {
            for c in NEWER {
                self.column("items", c, "TEXT NOT NULL DEFAULT ''")?;
            }
            self.column("items", "sample", "INTEGER NOT NULL DEFAULT 0")?;
            self.column("orders", "via", "TEXT NOT NULL DEFAULT ''")?;
            self.column("lines", "image", "TEXT NOT NULL DEFAULT ''")?;
            self.column("orders", "packed_at", "TEXT NOT NULL DEFAULT ''")?;
            self.column("orders", "why", "TEXT NOT NULL DEFAULT ''")?;
            self.column("orders", "tags", "TEXT NOT NULL DEFAULT ''")?;
            self.column("orders", "joined", "INTEGER NOT NULL DEFAULT 0")?;
            self.column("orders", "piece_of", "INTEGER NOT NULL DEFAULT 0")?;
            self.column("orders", "extra", "TEXT NOT NULL DEFAULT ''")?;
            self.column("orders", "again", "INTEGER NOT NULL DEFAULT 0")?;
            self.column("orders", "mail", "TEXT NOT NULL DEFAULT ''")?;
            self.column("orders", "l_txn", "TEXT NOT NULL DEFAULT ''")?;
            self.column("orders", "packed_by", "TEXT NOT NULL DEFAULT ''")?;
            self.column("orders", "ship_from", "TEXT NOT NULL DEFAULT ''")?;
            for c in ["said", "gift", "until", "whose"] {
                self.column("orders", c, "TEXT NOT NULL DEFAULT ''")?;
            }
            self.column("orders", "ship_paid", "INTEGER NOT NULL DEFAULT 0")?;
            // What the buyer wrote about one line, and what was noted here for it.
            for c in ["said", "note"] {
                self.column("lines", c, "TEXT NOT NULL DEFAULT ''")?;
            }
            if (1..24).contains(&v) {
                // The stores are asked for their last month once more, so that what waits already gets the amount and the words too.
                self.conn.execute("DELETE FROM settings WHERE k GLOB 'since_*'", [])?;
            }
            Ok(self.conn.execute_batch(&format!("PRAGMA user_version={SCHEMA}; COMMIT;"))?)
        };
        newer().inspect_err(|_| _ = self.conn.execute_batch("ROLLBACK"))
    }

    fn column(&self, table: &str, name: &str, kind: &str) -> Result<()> {
        let has: bool = self.conn.query_row("SELECT COUNT(*) FROM pragma_table_info(?) WHERE name=?", [table, name], |r| r.get(0))?;
        if !has {
            self.conn.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {name} {kind}"))?;
        }
        Ok(())
    }

    /// A setting that is a number, or what it is when nobody has set it.
    pub fn number(&self, k: &str, or: i64) -> i64 {
        self.settings().ok().and_then(|s| s.get(k)?.trim().parse().ok()).unwrap_or(or)
    }

    /// Only made-up things are shown while this is on, and only real ones while it is off.
    pub fn mockup(&self) -> bool {
        self.number("mockup", 0) == 1
    }

    /// The items that the screens show.
    pub fn items_shown(&self) -> Result<Vec<Item>> {
        let made_up = self.mockup();
        Ok(self.items()?.into_iter().filter(|i| i.sample == made_up).collect())
    }

    pub fn items(&self) -> Result<Vec<Item>> {
        let mut q = self.conn.prepare(&format!("SELECT {COLS} FROM items ORDER BY id DESC"))?;
        let mut v: Vec<Item> = q.query_map([], read)?.collect::<rusqlite::Result<_>>()?;
        self.fill_kits(&mut v)?;
        self.fill_rooms(&mut v)?;
        self.fill_videos(&mut v)?;
        Ok(v)
    }

    pub fn get(&self, id: i64) -> Result<Option<Item>> {
        let mut i = self.conn.query_row(&format!("SELECT {COLS} FROM items WHERE id=?"), [id], read).optional()?;
        self.fill_kits(i.as_mut_slice())?;
        self.fill_rooms(i.as_mut_slice())?;
        self.fill_videos(i.as_mut_slice())?;
        Ok(i)
    }

    pub fn put(&self, i: &Item) -> Result<i64> {
        let id = (i.id != 0).then_some(i.id);
        self.conn.execute(
            &format!("INSERT OR REPLACE INTO items({COLS}) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)"),
            params![
                id, i.name, i.brand, i.part_no, i.count, i.place, i.notes, i.condition, i.price,
                i.category, i.on_ebay, i.deleted, i.kind, i.sku, i.upc, i.asin, i.alt, i.replaces,
                i.fits, i.cost, i.weight, i.photo, i.supplier, i.serials, i.sample, i.size, i.care
            ],
        )?;
        let id = id.unwrap_or_else(|| self.conn.last_insert_rowid());
        self.trim_rooms(id)?;
        Ok(id)
    }

    /// Typing 1, 12, 120 into a box is one change, so quick changes of one kind share a line.
    pub fn log(&self, item: i64, kind: &str, was: &str, is: &str) -> Result<()> {
        let last: Option<(i64, String, String, String)> = self
            .conn
            .query_row(
                "SELECT id,at,kind,was FROM history WHERE item=? ORDER BY id DESC LIMIT 1",
                [item],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;
        let recent = (Local::now() - chrono::Duration::minutes(3)).format("%Y-%m-%d %H:%M:%S").to_string();
        let words = |was: &str| match kind {
            "count" => format!("Count changed from {was} to {is}"),
            "place" if is.is_empty() => "Place removed".into(),
            "place" => format!("Moved to {is}"),
            _ => is.to_string(),
        };
        match last {
            Some((id, at, k, first)) if k == kind && (kind == "count" || kind == "place") && at >= recent => {
                if first == is {
                    self.conn.execute("DELETE FROM history WHERE id=?", [id])?;
                } else {
                    self.conn.execute(
                        "UPDATE history SET at=?, what=? WHERE id=?",
                        params![now(), words(&first), id],
                    )?;
                }
            }
            _ => {
                self.conn.execute(
                    "INSERT INTO history(item,at,kind,was,what) VALUES(?,?,?,?,?)",
                    params![item, now(), kind, was, words(was)],
                )?;
            }
        }
        Ok(())
    }

    pub fn history(&self, id: i64) -> Result<Vec<Event>> {
        let mut q = self
            .conn
            .prepare("SELECT at,what FROM history WHERE item=? ORDER BY id DESC LIMIT 100")?;
        let v = q
            .query_map([id], |r| Ok(Event { at: r.get(0)?, what: r.get(1)? }))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    pub fn clean(mut i: Item) -> Result<Item> {
        for s in [&mut i.name, &mut i.brand, &mut i.part_no, &mut i.price, &mut i.category, &mut i.kind, &mut i.sku, &mut i.upc, &mut i.asin, &mut i.cost, &mut i.weight, &mut i.size, &mut i.care] {
            *s = s.trim().to_string();
        }
        for s in [&mut i.place, &mut i.alt, &mut i.replaces, &mut i.fits] {
            *s = s.split(',').map(str::trim).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(", ");
        }
        i.count = i.count.clamp(0, 1_000_000_000);
        if i.name.is_empty() {
            bail!("An item needs a name.");
        }
        Ok(i)
    }

    pub fn add(&mut self, i: Item, from: &str) -> Result<Item> {
        let mut i = Self::clean(i)?;
        (i.id, i.deleted, i.photo, i.sample) = (0, None, String::new(), self.mockup());
        let id = self.put(&i)?;
        self.log(id, "new", "", from)?;
        self.undo = vec![(id, None)];
        self.get(id)?.context("The item was not saved.")
    }

    /// Edits from the form. Small ones, so they are not part of undo.
    pub fn save(&mut self, i: Item) -> Result<Item> {
        let old = self.get(i.id)?.context("This item is gone.")?;
        let mut i = Self::clean(i)?;
        // A form that was opened a while ago doesn't know what has happened to the photo since.
        (i.deleted, i.photo, i.sample) = (old.deleted.clone(), old.photo.clone(), old.sample);
        if !old.kit.is_empty() {
            i.count = old.count;
        }
        // With another number, it is worth looking again. A photo found for the old number may show something else.
        let other = squash(&i.part_no) != squash(&old.part_no);
        if i.photo == "none" && (other || i.upc != old.upc) || i.photo.starts_with('w') && other && !old.part_no.is_empty() {
            i.photo.clear();
        }
        self.put(&i)?;
        // Undo would put the whole item back as it was, this edit included.
        if self.undo.iter().any(|u| u.0 == i.id) {
            self.undo.clear();
        }
        if old.count != i.count {
            self.log(i.id, "count", &old.count.to_string(), &i.count.to_string())?;
        }
        if old.place != i.place {
            self.log(i.id, "place", &old.place, &i.place)?;
        }
        self.get(i.id)?.context("This item is gone.")
    }

    /// Runs one change that Undo takes back as a whole, or that leaves nothing behind if it fails.
    pub fn step(&mut self, f: impl FnOnce(&mut Self, &mut Vec<(i64, Option<Item>)>) -> Result<()>) -> Result<()> {
        let mut before = vec![];
        self.conn.execute_batch("BEGIN")?;
        match f(self, &mut before) {
            Ok(()) => {
                self.conn.execute_batch("COMMIT")?;
                self.undo = before;
                Ok(())
            }
            Err(e) => {
                let _ = self.conn.execute_batch("ROLLBACK");
                Err(e)
            }
        }
    }

    pub fn raise(&mut self, id: i64, by: i64) -> Result<()> {
        self.step(|d, before| {
            let old = d.get(id)?.context("This item is gone.")?;
            anyhow::ensure!(old.kit.is_empty(), "A kit has no count of its own. It goes by the parts in it.");
            let mut i = old.clone();
            i.count += by;
            d.put(&i)?;
            d.log(id, "count", &old.count.to_string(), &i.count.to_string())?;
            before.push((id, Some(old)));
            Ok(())
        })
    }

    pub fn trash(&mut self, id: i64, away: bool) -> Result<()> {
        self.step(|d, before| {
            let old = d.get(id)?.context("This item is gone.")?;
            let mut i = old.clone();
            i.deleted = away.then(now);
            d.put(&i)?;
            d.log(id, "trash", "", if away { "Moved to trash" } else { "Put back" })?;
            before.push((id, Some(old)));
            Ok(())
        })
    }

    /// Everything in the place moves with it, and so does what is inside it.
    pub fn rename_place(&mut self, from: &str, to: &str) -> Result<()> {
        self.step(|d, before| {
            for old in d.items()? {
                let Some(rest) = old.place.strip_prefix(from).filter(|r| r.is_empty() || r.starts_with(',')) else { continue };
                let i = Self::clean(Item { place: format!("{to}{rest}"), ..old.clone() })?;
                d.put(&i)?;
                d.log(i.id, "renamed", "", &format!("Place renamed to {}", i.place))?;
                before.push((i.id, Some(old)));
            }
            Ok(())
        })
    }

    pub fn undo(&mut self) -> Result<()> {
        let was = std::mem::take(&mut self.undo);
        if was.is_empty() {
            bail!("There is nothing to undo.");
        }
        self.step(|d, _| {
            for (id, old) in was {
                match old {
                    Some(mut i) => {
                        i.photo = d.get(id)?.map_or(i.photo, |is| is.photo);
                        d.put(&i)?;
                        d.log(id, "undo", "", "Last change undone")?;
                    }
                    None => {
                        d.conn.execute("DELETE FROM items WHERE id=?", [id])?;
                        d.conn.execute("DELETE FROM history WHERE item=?", [id])?;
                    }
                }
            }
            Ok(())
        })
    }

    /// They are on eBay now, so they leave the list and can't be sent twice by accident.
    pub fn sent(&mut self, ids: &[i64], kind: &str) -> Result<()> {
        self.step(|d, _| {
            for id in ids {
                d.conn.execute("UPDATE items SET on_ebay=0 WHERE id=?", [id])?;
                d.log(*id, "ebay", "", kind)?;
            }
            Ok(())
        })
    }

    pub fn empty_old_trash(&self) -> Result<()> {
        let limit = (Local::now() - chrono::Duration::days(30)).format("%Y-%m-%d %H:%M:%S").to_string();
        let old = self.items()?.into_iter().filter(|i| i.deleted.as_ref().is_some_and(|d| *d < limit)).map(|i| i.id).collect::<Vec<_>>();
        self.forget_items(&old)
    }

    /// For good, with their history and photos.
    fn forget_items(&self, ids: &[i64]) -> Result<()> {
        for id in ids {
            self.conn.execute("DELETE FROM history WHERE item=?", [id])?;
            self.conn.execute("DELETE FROM items WHERE id=?", [id])?;
            self.conn.execute("DELETE FROM videos WHERE item=?", [id])?;
            let _ = std::fs::remove_file(crate::photos::file(&self.dir, *id));
        }
        Ok(())
    }

    /// The sample parts, by their place in sample.json. None when they are in already.
    pub fn add_samples(&mut self, parts: Vec<Item>) -> Result<Option<Vec<i64>>> {
        if self.items()?.iter().any(|i| i.sample) {
            return Ok(None);
        }
        let mut ids = vec![];
        self.step(|d, _| {
            for p in parts {
                let id = d.put(&Item { id: 0, sample: true, ..Self::clean(p)? })?;
                d.log(id, "new", "", "Added with the samples")?;
                ids.push(id);
            }
            Ok(())
        })?;
        Ok(Some(ids))
    }

    pub fn drop_samples(&mut self) -> Result<()> {
        let ids: Vec<i64> = self.items()?.iter().filter(|i| i.sample).map(|i| i.id).collect();
        self.undo.retain(|u| !ids.contains(&u.0));
        self.forget_items(&ids)
    }

    /// Writes down which photo an item has now, and what else the search found that it didn't have yet.
    pub fn photo(&self, id: i64, photo: &str, upc: &str, asin: &str, brand: &str) -> Result<()> {
        let old = self.get(id)?.context("This item is gone.")?;
        self.conn.execute("UPDATE items SET photo=? WHERE id=?", params![photo, id])?;
        for (col, name, was, is) in [("upc", "UPC", &old.upc, upc), ("asin", "ASIN", &old.asin, asin), ("brand", "Brand", &old.brand, brand)] {
            if was.is_empty() && !is.is_empty() {
                self.conn.execute(&format!("UPDATE items SET {col}=? WHERE id=?"), params![is, id])?;
                self.log(id, "found", "", &format!("{name} {is} found on the web"))?;
            }
        }
        Ok(())
    }

    pub fn settings(&self) -> Result<HashMap<String, String>> {
        let mut q = self.conn.prepare("SELECT k,v FROM settings")?;
        let v = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    pub fn set(&self, k: &str, v: &str) -> Result<()> {
        self.conn.execute("INSERT OR REPLACE INTO settings(k,v) VALUES(?,?)", [k, v])?;
        Ok(())
    }

    /// Rows from a spreadsheet. A row is the same item when its part number and place match,
    /// or its name and place when it has no part number.
    pub fn import(&mut self, rows: Vec<Item>, repeat: Repeat) -> Result<Imported> {
        if self.mockup() {
            bail!("{MOCKUP}");
        }
        // A SKU says best what something is. Without one it is the part number, and where it lies.
        let sku = |i: &Item| Some(squash(&i.sku)).filter(|s| !s.is_empty());
        let key = |i: &Item| {
            let what = if i.part_no.is_empty() { format!("n{}", i.name.to_lowercase()) } else { format!("p{}", squash(&i.part_no)) };
            (what, i.place.to_lowercase())
        };
        let mut done = Imported::default();
        let mut mine: HashMap<_, i64> = HashMap::new();
        let mut known: HashMap<String, i64> = HashMap::new();
        // Those without a SKU yet. A row with a SKU never lands on something that has another one.
        let mut bare: HashMap<_, i64> = HashMap::new();
        for i in self.items()?.into_iter().filter(|i| i.deleted.is_none() && !i.sample) {
            if let Some(s) = sku(&i) {
                known.entry(s).or_insert(i.id);
            }
            if sku(&i).is_none() {
                bare.insert(key(&i), i.id);
            }
            mine.insert(key(&i), i.id);
        }
        // Two rows for the same thing in one file are added together.
        let mut merged: Vec<Item> = vec![];
        let mut at: HashMap<_, usize> = HashMap::new();
        // One more of the same, when both rows say how many.
        let more = |a: i64, b: i64| if a < 0 { b } else { a + b.max(0) };
        let one = |i: &Item| sku(i).map_or_else(|| key(i), |s| (format!("s{s}"), String::new()));
        for r in rows {
            let unknown = r.count < 0;
            let mut r = Self::clean(r)?;
            if unknown {
                r.count = -1;
            }
            match at.get(&one(&r)) {
                Some(&n) => merged[n].count = more(merged[n].count, r.count),
                None => {
                    at.insert(one(&r), merged.len());
                    merged.push(r);
                }
            }
        }
        self.step(|d, before| {
            for r in merged {
                let Some(id) = sku(&r).and_then(|s| known.get(&s)).or_else(|| mine.get(&key(&r)).filter(|_| sku(&r).is_none())).copied().or_else(|| bare.remove(&key(&r))) else {
                    let id = d.put(&Item { id: 0, deleted: None, count: r.count.max(0), ..r })?;
                    d.log(id, "new", "", "Added from a spreadsheet")?;
                    before.push((id, None));
                    done.added += 1;
                    continue;
                };
                let old = d.get(id)?.context("This item is gone.")?;
                let count = match repeat {
                    // The file only has things to add, and nothing to disagree about.
                    _ if r.count < 0 => old.count,
                    Repeat::Skip => {
                        done.skipped += 1;
                        continue;
                    }
                    Repeat::Replace => r.count,
                    Repeat::Add => old.count + r.count,
                };
                let mut i = Item { count, ..old.clone() };
                // What the list doesn't know yet comes along. What it knows stays.
                for (is, new) in [(&mut i.kind, r.kind), (&mut i.upc, r.upc), (&mut i.replaces, r.replaces), (&mut i.fits, r.fits), (&mut i.alt, r.alt), (&mut i.price, r.price), (&mut i.cost, r.cost), (&mut i.supplier, r.supplier), (&mut i.size, r.size), (&mut i.sku, r.sku), (&mut i.weight, r.weight), (&mut i.asin, r.asin), (&mut i.place, r.place), (&mut i.care, r.care)] {
                    if is.is_empty() {
                        *is = new;
                    }
                }
                d.put(&i)?;
                if count != old.count {
                    d.log(id, "count", &old.count.to_string(), &count.to_string())?;
                }
                before.push((id, Some(old)));
                done.changed += 1;
            }
            Ok(())
        })?;
        Ok(done)
    }

    /// The box that one of a product ships in, from a list of another program. What was weighed here stays.
    pub fn import_boxes(&self, all: &[(String, crate::orders::Parcel)]) -> Result<usize> {
        let mut n = 0;
        for (sku, p) in all.iter().filter(|(_, p)| p.ounces <= 1120.0) {
            let key = crate::orders::key(&[crate::orders::Line { sku: sku.clone(), count: 1, ..Default::default() }]);
            n += self.conn.execute("INSERT OR IGNORE INTO parcels(key,ounces,long,wide,high) VALUES(?,?,?,?,?)", params![key, p.ounces, p.long, p.wide, p.high])?;
        }
        Ok(n)
    }

    pub fn backup(&self, name: &str) -> Result<()> {
        let to = self.dir.join("backups").join(format!("{name}.db"));
        let tmp = to.with_extension("part");
        let _ = std::fs::remove_file(&tmp);
        self.conn.execute("VACUUM INTO ?", [tmp.to_string_lossy()])?;
        std::fs::rename(tmp, to)?;
        Ok(())
    }

    /// One a day. How many are kept is a setting. Backups made before an update or a restore are kept apart.
    pub fn daily_backup(&self) -> Result<()> {
        let today = Local::now().format("%Y-%m-%d").to_string();
        if !self.dir.join("backups").join(format!("{today}.db")).exists() {
            self.backup(&today)?;
        }
        let (daily, extra): (Vec<_>, Vec<_>) = self.backups()?.into_iter().partition(|b| b.len() == 10);
        let keep = self.number("keepBackups", 30).clamp(1, 3650) as usize;
        for old in daily.iter().skip(keep).chain(extra.iter().skip(5)) {
            let _ = std::fs::remove_file(self.dir.join("backups").join(format!("{old}.db")));
        }
        Ok(())
    }

    /// Newest first.
    pub fn backups(&self) -> Result<Vec<String>> {
        let mut v: Vec<String> = std::fs::read_dir(self.dir.join("backups"))?
            .flatten()
            .filter_map(|f| Some(f.file_name().to_str()?.strip_suffix(".db")?.to_string()))
            .collect();
        v.sort_by(|a, b| b.cmp(a));
        Ok(v)
    }

    pub fn restore(&mut self, name: &str) -> Result<()> {
        if !self.backups()?.iter().any(|b| b == name) {
            bail!("That backup is gone.");
        }
        let from = self.dir.join("backups").join(format!("{name}.db"));
        let ok: String = Connection::open(&from)?.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        if ok != "ok" {
            bail!("That backup is damaged, so your list was left as it is.");
        }
        self.backup(&format!("{} before restore", Local::now().format("%Y-%m-%d %H%M%S")))?;
        self.conn.restore("main", from, None::<fn(rusqlite::backup::Progress)>)?;
        self.undo.clear();
        self.schema()
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Repeat {
    Skip,
    Replace,
    Add,
}

#[derive(Default, Debug, PartialEq, Serialize)]
pub struct Imported {
    pub added: usize,
    pub changed: usize,
    pub skipped: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> (tempfile::TempDir, Db) {
        let t = tempfile::tempdir().unwrap();
        let d = Db::open(t.path()).unwrap();
        (t, d)
    }
    fn item(name: &str, pn: &str, count: i64, place: &str) -> Item {
        Item { name: name.into(), part_no: pn.into(), count, place: place.into(), ..Default::default() }
    }

    #[test]
    fn numbers_are_never_reused() {
        let (_t, mut d) = db();
        assert_eq!(d.add(item("a", "", 1, ""), "Added").unwrap().no, "WH-1001");
        d.undo().unwrap();
        assert!(d.items().unwrap().is_empty());
        assert_eq!(d.add(item("b", "", 1, ""), "Added").unwrap().no, "WH-1002");
    }

    #[test]
    fn edits_tidy_and_log() {
        let (_t, mut d) = db();
        let mut i = d.add(item("  Switch ", "7L", 4, "Garage ,  workbench,"), "Added").unwrap();
        assert_eq!((i.name.as_str(), i.place.as_str()), ("Switch", "Garage, workbench"));
        for n in [1, 12] {
            i.count = n;
            i = d.save(i).unwrap();
        }
        let h = d.history(i.id).unwrap();
        assert_eq!(h.len(), 2);
        assert_eq!(h[0].what, "Count changed from 4 to 12");
        i.count = 4;
        i = d.save(i).unwrap();
        assert_eq!(d.history(i.id).unwrap().len(), 1);
        i.name = " ".into();
        assert!(d.save(i).is_err());
    }

    #[test]
    fn trash_raise_and_undo() {
        let (_t, mut d) = db();
        let i = d.add(item("a", "", 4, ""), "Added").unwrap();
        d.raise(i.id, 3).unwrap();
        assert_eq!(d.get(i.id).unwrap().unwrap().count, 7);
        d.undo().unwrap();
        assert_eq!(d.get(i.id).unwrap().unwrap().count, 4);
        d.trash(i.id, true).unwrap();
        assert!(d.get(i.id).unwrap().unwrap().deleted.is_some());
        d.empty_old_trash().unwrap();
        d.undo().unwrap();
        assert!(d.get(i.id).unwrap().unwrap().deleted.is_none());
        assert!(d.undo().is_err());
        d.conn.execute("UPDATE items SET deleted='2020-01-01 00:00:00'", []).unwrap();
        d.empty_old_trash().unwrap();
        assert!(d.items().unwrap().is_empty());
    }

    #[test]
    fn renames_a_place_and_what_is_in_it() {
        let (_t, mut d) = db();
        for p in ["Garage", "Garage, shelf", "Garage two", "Attic, Garage"] {
            d.add(item("a", "", 1, p), "Added").unwrap();
        }
        let all = |d: &Db| d.items().unwrap().into_iter().rev().map(|i| i.place).collect::<Vec<_>>();
        d.rename_place("Garage", "Shop, back").unwrap();
        assert_eq!(all(&d), ["Shop, back", "Shop, back, shelf", "Garage two", "Attic, Garage"]);
        d.undo().unwrap();
        assert_eq!(all(&d), ["Garage", "Garage, shelf", "Garage two", "Attic, Garage"]);
    }

    #[test]
    fn imports_without_copies() {
        let (_t, mut d) = db();
        d.add(item("Switch", "7L-2204-A", 4, "Garage"), "Added").unwrap();
        let rows = || vec![item("Switch", "7l 2204 a", 2, "garage"), item("Fuse", "", 1, "Garage"), item("fuse", "", 2, "Garage"), item("Fuse", "", 5, "Attic")];
        assert_eq!(d.import(rows(), Repeat::Skip).unwrap(), Imported { added: 2, changed: 0, skipped: 1 });
        let total = |d: &Db| d.items().unwrap().iter().map(|i| i.count).sum::<i64>();
        assert_eq!(total(&d), 12);
        assert_eq!(d.import(rows(), Repeat::Replace).unwrap().changed, 3);
        assert_eq!(total(&d), 10);
        d.import(rows(), Repeat::Add).unwrap();
        assert_eq!(total(&d), 20);
        d.undo().unwrap();
        assert_eq!(total(&d), 10);
    }

    #[test]
    fn products_of_another_program_come_with_their_boxes() {
        let (_t, mut d) = db();
        let belt = d.add(Item { sku: "SHOP-341241".into(), ..item("Belt", "341241", 6, "A-04") }, "Added").unwrap().id;
        let of = |sku: &str, oz: &str| Item { sku: sku.into(), weight: oz.into(), count: -1, ..item("From the other list", sku, 0, "B-01") };
        let i = d.import(vec![of("shop-341241", "8"), of("SHOP-9", "3"), of("SHOP-9", "3")], Repeat::Replace).unwrap();
        assert_eq!(i, Imported { added: 1, changed: 1, skipped: 0 });
        // What was here stays, the weight is new, and a part nobody counted has none.
        let b = d.get(belt).unwrap().unwrap();
        assert_eq!((b.name.as_str(), b.count, b.weight.as_str(), b.place.as_str(), b.part_no.as_str()), ("Belt", 6, "8", "A-04", "341241"));
        assert_eq!(d.items().unwrap().iter().find(|i| i.sku == "SHOP-9").unwrap().count, 0);
        // A single and a pack of the same part, on the same shelf, stay two things.
        let twin = |sku: &str, n| Item { sku: sku.into(), ..item("Knob", "W101", n, "C-01") };
        d.add(twin("", 2), "Added").unwrap();
        let i = d.import(vec![twin("KNOB-1", 4), twin("KNOB-5", 9)], Repeat::Replace).unwrap();
        assert_eq!((i.added, i.changed), (1, 1));
        d.import(vec![twin("KNOB-5", 8), twin("KNOB-6", 1)], Repeat::Replace).unwrap();
        let mut l: Vec<_> = d.items().unwrap().into_iter().filter(|i| i.name == "Knob").map(|i| (i.sku, i.count)).collect();
        l.sort();
        assert_eq!(l, [("KNOB-1".to_string(), 4), ("KNOB-5".into(), 8), ("KNOB-6".into(), 1)]);
        let p = |oz| crate::orders::Parcel { ounces: oz, long: 7.0, wide: 5.0, high: 5.0 };
        assert_eq!(d.import_boxes(&[("SHOP-341241".into(), p(8.0))]).unwrap(), 1);
        assert_eq!(d.import_boxes(&[("shop 341241".into(), p(9.0))]).unwrap(), 0);
        let o = crate::orders::FromStore { ext: "1".into(), no: "1".into(), lines: vec![crate::orders::Line { sku: "SHOP-341241".into(), name: "Belt".into(), count: 1, ..Default::default() }], ..Default::default() };
        d.take_orders("ebay", &[o]).unwrap();
        assert_eq!(d.order(1).unwrap().parcel, Some(p(8.0)));
    }

    #[test]
    fn backs_up_and_restores() {
        let (_t, mut d) = db();
        d.add(item("a", "", 1, ""), "Added").unwrap();
        d.backup("2020-01-01").unwrap();
        d.add(item("b", "", 1, ""), "Added").unwrap();
        d.restore("2020-01-01").unwrap();
        assert_eq!(d.items().unwrap().len(), 1);
        assert_eq!(d.backups().unwrap().len(), 2);
        assert!(d.restore("../inventory").is_err());
        for n in 10..28 {
            std::fs::write(d.dir.join(format!("backups/2020-02-{n}.db")), "").unwrap();
        }
        for (keep, left) in [("", 20), ("14", 14), ("0", 1)] {
            d.set("keepBackups", keep).unwrap();
            d.daily_backup().unwrap();
            assert_eq!(d.backups().unwrap().iter().filter(|b| b.len() == 10).count(), left, "{keep}");
        }
    }

    /// The tables as versions 1 and 2 made them.
    const OLD: &str = "CREATE TABLE items(id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, brand TEXT NOT NULL,
           part_no TEXT NOT NULL, count INTEGER NOT NULL, place TEXT NOT NULL, notes TEXT NOT NULL, condition TEXT NOT NULL, price TEXT NOT NULL,
           category TEXT NOT NULL, on_ebay INTEGER NOT NULL, deleted TEXT);
         CREATE TABLE history(id INTEGER PRIMARY KEY, item INTEGER NOT NULL, at TEXT NOT NULL, kind TEXT NOT NULL, was TEXT NOT NULL, what TEXT NOT NULL);
         CREATE TABLE settings(k TEXT PRIMARY KEY, v TEXT NOT NULL);
         INSERT INTO items VALUES(7,'Switch','Norrick','7L-2204-A',4,'Garage','n','3000','24','33710',1,NULL);
         INSERT INTO history VALUES(1,7,'2026-01-01 10:00:00','new','','Added');
         INSERT INTO settings VALUES('auto','0'),('since_ebay','2026-12-01T00:00:00Z');
         PRAGMA user_version=1;";
    const TWO: &str = "CREATE TABLE orders(id INTEGER PRIMARY KEY AUTOINCREMENT, store TEXT NOT NULL, ext TEXT NOT NULL, no TEXT NOT NULL, addr TEXT NOT NULL,
           total INTEGER NOT NULL, placed TEXT NOT NULL, due TEXT NOT NULL, service TEXT NOT NULL, status TEXT NOT NULL, refunded INTEGER NOT NULL DEFAULT 0,
           packed INTEGER NOT NULL DEFAULT 0, note TEXT NOT NULL DEFAULT '', shipped TEXT NOT NULL DEFAULT '', l_state TEXT NOT NULL DEFAULT '',
           l_rate TEXT NOT NULL DEFAULT '', l_file TEXT NOT NULL DEFAULT '', l_carrier TEXT NOT NULL DEFAULT '', l_service TEXT NOT NULL DEFAULT '',
           l_tracking TEXT NOT NULL DEFAULT '', l_cost INTEGER NOT NULL DEFAULT 0, l_at TEXT NOT NULL DEFAULT '', l_told INTEGER NOT NULL DEFAULT 0, UNIQUE(store,ext));
         CREATE TABLE lines(id INTEGER PRIMARY KEY, ord INTEGER NOT NULL, ext TEXT NOT NULL, sku TEXT NOT NULL, name TEXT NOT NULL, options TEXT NOT NULL,
           count INTEGER NOT NULL, price INTEGER NOT NULL, item INTEGER NOT NULL);
         CREATE TABLE parcels(key TEXT PRIMARY KEY, ounces REAL NOT NULL, long REAL NOT NULL, wide REAL NOT NULL, high REAL NOT NULL);
         INSERT INTO orders(store,ext,no,addr,total,placed,due,service,status,l_state,l_tracking,l_cost) VALUES('ebay','e1','03-1','{\"name\":\"Dana\"}',1400,'2026-12-01T10:00:00Z','','','shipped','bought','9400',512);
         INSERT INTO lines VALUES(1,1,'5','7L2204A','Switch','',2,700,7);
         INSERT INTO parcels VALUES('k',12,6,6,5);
         PRAGMA user_version=2;";

    #[test]
    fn older_lists_open_with_everything_in_them() {
        for two in [false, true] {
            let t = tempfile::tempdir().unwrap();
            let c = Connection::open(t.path().join("inventory.db")).unwrap();
            c.execute_batch(OLD).unwrap();
            if two {
                c.execute_batch(TWO).unwrap();
            }
            drop(c);
            // Opening it twice is the same as opening it once.
            for _ in 0..2 {
                let d = Db::open(t.path()).unwrap();
                assert_eq!(d.conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0)).unwrap(), SCHEMA);
                let i = d.get(7).unwrap().unwrap();
                assert_eq!(i, Item { id: 7, no: "WH-1007".into(), name: "Switch".into(), brand: "Norrick".into(), part_no: "7L-2204-A".into(), count: 4, place: "Garage".into(), notes: "n".into(), condition: "3000".into(), price: "24".into(), category: "33710".into(), on_ebay: true, ..Default::default() });
                assert_eq!((d.history(7).unwrap().len(), d.settings().unwrap()["auto"].as_str(), d.settings().unwrap().contains_key("since_ebay")), (1, "0", false));
                let o = d.orders(None).unwrap();
                assert_eq!(o.len(), usize::from(two));
                if two {
                    assert_eq!((o[0].via.as_str(), o[0].label.tracking.as_str(), o[0].label.cost, o[0].to.name.as_str(), o[0].lines[0].part_no.as_str(), o[0].lines[0].count), ("", "9400", 512, "Dana", "7L-2204-A", 2));
                    assert_eq!(o[0].ship_paid, 0);
                }
            }
            let mut d = Db::open(t.path()).unwrap();
            assert_eq!(d.add(item("b", "", 1, ""), "Added").unwrap().no, "WH-1008");
        }
        let t = tempfile::tempdir().unwrap();
        Db::open(t.path()).unwrap().conn.execute_batch("PRAGMA user_version=999").unwrap();
        assert!(Db::open(t.path()).err().unwrap().to_string().contains("newer version"));
    }

    #[test]
    fn a_line_finds_its_item_by_any_number() {
        let i = Item { id: 4, no: number(4), sku: "BIN 12".into(), part_no: "WPW10321304".into(), upc: "045901893924".into(), asin: "B00ABC1234".into(), alt: "AP6019471, PS-11752778".into(), replaces: "W10321304, 2179574".into(), fits: "ED25RFXFW01".into(), ..Default::default() };
        let newer = Item { id: 9, no: number(9), part_no: "2179574".into(), ..Default::default() };
        let gone = Item { id: 10, no: number(10), part_no: "X-1".into(), deleted: Some("now".into()), ..Default::default() };
        let sample = Item { id: 11, no: number(11), part_no: "279838".into(), sample: true, ..Default::default() };
        let all = [i, newer, gone, sample];
        let f = Finder::new(&all, false);
        for n in ["WH-1004", " wh 1004", "bin-12", "wpw-1032 1304", "WPW10321304", "45901893924", "0045901893924", "b00abc1234", "ap6019471", "PS11752778", "w10321304"] {
            assert_eq!(f.find(n), Some(4), "{n}");
        }
        // Its own number beats being the older number of something else.
        assert_eq!(f.find("2179574"), Some(9));
        for n in ["", " - ", "ED25RFXFW01", "X-1", "WH-1010", "WPW1032130", "279838"] {
            assert_eq!(f.find(n), None, "{n}");
        }
        assert_eq!(Finder::new(&all, true).find("279838"), Some(11));
    }

    #[test]
    fn a_photo_outlives_an_open_form() {
        let (_t, mut d) = db();
        let form = d.add(Item { photo: "9".into(), sample: true, ..item("Bin", "WPW10321304", 1, "") }, "Added").unwrap();
        assert!(form.photo.is_empty() && !form.sample);
        d.raise(form.id, 1).unwrap();
        d.photo(form.id, "w1", "045901893924", "", "Whirlpool").unwrap();
        d.undo().unwrap();
        let i = d.save(Item { notes: "x".into(), upc: "5".into(), ..form }).unwrap();
        assert_eq!((i.photo.as_str(), i.upc.as_str(), i.count), ("w1", "5", 1));
        d.photo(i.id, "none", "7", "B1", "").unwrap();
        let i = d.get(i.id).unwrap().unwrap();
        assert_eq!((i.upc.as_str(), i.asin.as_str()), ("5", "B1"));
        assert_eq!(d.save(Item { part_no: "wpw-10321304".into(), ..i.clone() }).unwrap().photo, "none");
        assert_eq!(d.save(Item { part_no: "279838".into(), ..i }).unwrap().photo, "");
    }
}
