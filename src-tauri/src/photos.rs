//! Product photos. It looks where the seller already sells, then at what is for sale on eBay under the part
//! number, then in a free list of products. A photo only counts when what it came with names the same part, by its own
//! number or by another one that it goes by. No pictures are taken from a search engine's results.

use crate::db::{now, squash, Db, Item};
use crate::web::{ask_within, encode, fetch, host, https};
use crate::App;
use anyhow::{bail, Context, Result};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};
use serde_json::Value;
use std::collections::{HashSet, VecDeque};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

const BIGGEST: u64 = 8_000_000;

/// Keeps the searches in line: one at a time, and not too often.
#[derive(Default)]
pub struct Desk {
    one: Mutex<()>,
    asked: Mutex<Option<Instant>>,
    /// When something last changed that may need a photo.
    news: Mutex<Option<Instant>>,
    bell: Condvar,
    /// The pictures that are on the screen to pick from, and the part they are for.
    choices: Mutex<(i64, Vec<Vec<u8>>)>,
}

impl Desk {
    pub fn nudge(&self) {
        *self.news.lock().unwrap() = Some(Instant::now());
        self.bell.notify_all();
    }

    /// Waits for news, or an hour. A form saves on every key press, so it also waits until the typing is over.
    fn wait(&self, quiet: Duration) {
        let mut n = self.news.lock().unwrap();
        if n.is_none() {
            n = self.bell.wait_timeout(n, Duration::from_secs(3600)).unwrap().0;
        }
        while let Some(left) = n.and_then(|at| quiet.checked_sub(at.elapsed())).filter(|l| !l.is_zero()) {
            n = self.bell.wait_timeout(n, left).unwrap().0;
        }
        *n = None;
    }
}

pub fn file(dir: &Path, id: i64) -> PathBuf {
    dir.join("photos").join(format!("{id}.jpg"))
}

/// Long enough, and with a digit in it, so that a search for it means something.
fn worth(part: &str) -> bool {
    let p = squash(part);
    p.len() >= 4 && p.bytes().any(|b| b.is_ascii_digit())
}

/// Whether a title names this very part. Dashes and spaces don't matter, but 279838 isn't in 2798381 or 279838A.
/// "WP" in front is how Whirlpool writes its own older numbers, so that may be there.
pub fn names(title: &str, part: &str) -> bool {
    let want: Vec<char> = part.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
    if want.is_empty() {
        return false;
    }
    // Each letter, and whether something stood between it and the one before.
    let (mut all, mut gap) = (vec![], true);
    for c in title.to_lowercase().chars() {
        if c.is_alphanumeric() {
            all.push((c, gap));
        }
        gap = !c.is_alphanumeric();
    }
    (0..all.len()).any(|a| {
        let b = a + want.len();
        let free = |n: usize| all.get(n).is_none_or(|c| c.1);
        b <= all.len() && all[a..b].iter().map(|c| &c.0).eq(&want) && free(b) && (free(a) || a >= 2 && free(a - 2) && !all[a - 1].1 && all[a - 2].0 == 'w' && all[a - 1].0 == 'p')
    })
}

/// Every number that a part goes by and that is worth looking for: its own, how Whirlpool wrote it before it put "WP" in
/// front, then the other ones and the older ones.
pub fn numbers(i: &Item) -> Vec<String> {
    let mut all: Vec<String> = vec![];
    let mut add = |n: &str| {
        if worth(n) && !all.iter().any(|a| squash(a) == squash(n)) {
            all.push(n.trim().into());
        }
    };
    for n in std::iter::once(i.part_no.as_str()).chain(i.alt.split(',')).chain(i.replaces.split(',')) {
        add(n);
        let low = squash(n);
        if let Some(rest) = low.strip_prefix("wp").filter(|r| r.starts_with('w') || r.starts_with(|c: char| c.is_ascii_digit())) {
            add(&rest.to_uppercase());
        }
    }
    all
}

/// How much of the free list has been used today. Its own limits are 100 looks a day and 40 of them by words.
#[derive(Debug, PartialEq)]
struct Used {
    day: String,
    all: u32,
    words: u32,
}

impl Used {
    fn read(s: &str, today: &str) -> Used {
        let mut p = s.split(' ');
        let same = p.next() == Some(today);
        let mut n = || p.next().and_then(|n| n.parse().ok()).filter(|_| same).unwrap_or(0);
        Used { day: today.into(), all: n(), words: n() }
    }
    fn write(&self) -> String {
        format!("{} {} {}", self.day, self.all, self.words)
    }
    fn full(&self, words: bool) -> bool {
        self.all >= 90 || words && self.words >= 38
    }
}

/// One look in the free list, by bar code or by words. None means that it knows no such thing.
fn upc_list(what: &str, words: bool) -> Result<Option<Vec<Value>>> {
    let base = host("upc", "https://api.upcitemdb.com");
    let url = if words { format!("{base}/prod/trial/search?s={}&match_mode=0&type=product", encode(what)) } else { format!("{base}/prod/trial/lookup?upc={}", encode(what)) };
    let a = ask_within("the product list", "GET", &url, &[], None, 20)?;
    match a.status {
        429 => bail!("429"),
        400 | 404 => Ok(None),
        _ if a.ok() => Ok(Some(a.json()["items"].as_array().cloned().unwrap_or_default())),
        _ => bail!("The product list isn't answering right now."),
    }
}

const FULL: &str = "The free photo search is used up for today. It goes on tomorrow.";

/// Asks the free list when it may be asked, and remembers that it was.
fn upc_ask(s: &App, what: &str, words: bool) -> Result<Vec<Value>> {
    let look = || -> Result<Used> { Ok(Used::read(s.with(|d| d.settings())?.get("upcUsed").map_or("", |v| v), &now()[..10])) };
    if look()?.full(words) {
        bail!(FULL);
    }
    // It allows six a minute. The stand-in doesn't mind.
    let apart = Duration::from_secs(if host("", "").is_empty() { 12 } else { 1 });
    let mut asked = s.photos.asked.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(left) = asked.and_then(|a| apart.checked_sub(a.elapsed())) {
        std::thread::sleep(left);
    }
    let mut used = look()?;
    (used.all, used.words) = (used.all + 1, used.words + u32::from(words));
    s.with(|d| d.set("upcUsed", &used.write()))?;
    let r = upc_list(what, words);
    *asked = Some(Instant::now());
    match r {
        Err(e) if e.to_string() == "429" => {
            (used.all, used.words) = (90, 38);
            s.with(|d| d.set("upcUsed", &used.write()))?;
            bail!(FULL)
        }
        Err(e) => {
            // It never got there, so it doesn't count.
            (used.all, used.words) = (used.all - 1, used.words - u32::from(words));
            s.with(|d| d.set("upcUsed", &used.write()))?;
            Err(e)
        }
        Ok(r) => Ok(r.unwrap_or_default()),
    }
}

/// Something that names the same part, with its pictures and what else it says about it.
#[derive(Clone, Debug, Default, PartialEq)]
struct Match {
    title: String,
    images: Vec<String>,
    upc: String,
    asin: String,
    brand: String,
}

/// The ones in the free list's answer that are this part, its own brand first.
fn matches(found: &[Value], i: &Item) -> Vec<Match> {
    matches_no(found, i, &i.part_no)
}

/// The same for another number of the part. What else the list says then belongs to that one, so only pictures count.
fn matches_no(found: &[Value], i: &Item, no: &str) -> Vec<Match> {
    let own = no == i.part_no;
    let text = |v: &Value, k: &str| v[k].as_str().unwrap_or("").trim().to_string();
    let code = |s: &str| s.trim().trim_start_matches('0').to_string();
    let mut out: Vec<(bool, Match)> = vec![];
    for v in found {
        let same_code = !i.sample && !code(&i.upc).is_empty() && ["upc", "ean", "gtin"].iter().any(|k| code(&text(v, k)) == code(&i.upc));
        if !same_code && !(worth(no) && ["title", "model"].iter().any(|k| names(&text(v, k), no))) {
            continue;
        }
        let brand = text(v, "brand");
        let ours = same_code || i.brand.is_empty() || brand.eq_ignore_ascii_case(&i.brand);
        let title = text(v, "title");
        let digits = |s: String| if matches!(s.len(), 12 | 13) && s.bytes().all(|b| b.is_ascii_digit()) { s } else { String::new() };
        let asin = text(v, "asin");
        let mut m = Match { images: v["images"].as_array().into_iter().flatten().filter_map(|u| u.as_str()).map(String::from).collect(), title: title.chars().take(120).collect(), ..Default::default() };
        // Another maker's copy of the part looks the same, but its codes are its own.
        if ours && (own || same_code) {
            m.upc = digits(text(v, "upc"));
            m.asin = if asin.len() == 10 && asin.bytes().all(|b| b.is_ascii_alphanumeric()) { asin } else { String::new() };
            m.brand = brand.chars().take(60).collect();
        }
        out.push((!ours, m));
    }
    out.sort_by_key(|m| m.0);
    out.into_iter().map(|m| m.1).collect()
}

/// Reads a picture and gives it back upright, no bigger than `most`.
pub fn read(bytes: &[u8], most: u32, kinds: &[ImageFormat]) -> Result<DynamicImage> {
    const BAD: &str = "That picture can't be read. Use a PNG, JPEG or WebP file.";
    let mut r = ImageReader::new(Cursor::new(bytes)).with_guessed_format().context(BAD)?;
    if !r.format().is_some_and(|f| kinds.contains(&f)) {
        bail!(BAD);
    }
    let mut limits = image::Limits::default();
    (limits.max_image_width, limits.max_image_height, limits.max_alloc) = (Some(12_000), Some(12_000), Some(400_000_000));
    r.limits(limits);
    let mut d = r.into_decoder().context(BAD)?;
    let turn = d.orientation().ok();
    let mut p = DynamicImage::from_decoder(d).context(BAD)?;
    if let Some(t) = turn {
        p.apply_orientation(t);
    }
    Ok(if p.width() > most || p.height() > most { p.resize(most, most, image::imageops::FilterType::CatmullRom) } else { p })
}

const PHOTOS: [ImageFormat; 3] = [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::WebP];

/// The photo as it is kept: a JPEG of at most 900 dots, on white where it was see-through.
pub fn shrink(bytes: &[u8]) -> Result<Vec<u8>> {
    let p = read(bytes, 900, &PHOTOS)?;
    if p.width() < 40 || p.height() < 40 {
        bail!("That picture is too small to use.");
    }
    let p = p.to_rgba8();
    let flat = image::RgbImage::from_fn(p.width(), p.height(), |x, y| {
        let [r, g, b, a] = p.get_pixel(x, y).0;
        image::Rgb([r, g, b].map(|c| ((u32::from(c) * u32::from(a) + 255 * (255 - u32::from(a))) / 255) as u8))
    });
    let mut out = vec![];
    flat.write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 86))?;
    Ok(out)
}

fn download(url: &str) -> Result<Vec<u8>> {
    // Lists still hold old addresses. The same picture is nearly always there over https.
    let url = match url.strip_prefix("http://") {
        Some(r) if !cfg!(debug_assertions) || std::env::var("OPENSHIP_WEB").is_err() => format!("https://{r}"),
        _ => url.to_string(),
    };
    shrink(&fetch(&url, BIGGEST, &|_| true)?.1)
}

/// eBay names the size at the end of the address. The big one is asked for first.
fn bigger(url: &str) -> Vec<String> {
    let mut all = vec![url.to_string()];
    if https(url).is_some_and(|h| h.ends_with(".ebayimg.com")) {
        if let Some((a, b)) = url.rsplit_once("/s-l") {
            if let Some((_, end)) = b.split_once('.').filter(|b| b.0.bytes().all(|c| c.is_ascii_digit()) && b.0 != "1600") {
                all.insert(0, format!("{a}/s-l1600.{end}"));
            }
        }
    }
    all
}

/// Where a store's own picture is. eBay and Amazon only name the listing, so they are asked for its picture.
fn address(s: &App, picture: &str) -> Option<String> {
    match picture.split_once(':') {
        Some(("ebay", id)) => s.ebay.listing_picture(id).ok(),
        Some(("amazon", id)) => crate::web::keys::get("amazon").ok().flatten().and_then(|k| s.passes.amazon_picture(&k, id).ok()),
        _ => Some(picture.to_string()),
    }
    .filter(|u| !u.is_empty())
}

/// Looks everywhere. None means that every place was asked and has nothing.
/// The error means that some place couldn't be asked now, so it is worth another try later.
fn look(s: &App, i: &Item) -> Result<Option<(Vec<u8>, Match)>> {
    let first = |all: &[String]| all.iter().take(4).flat_map(|u| bigger(u)).find_map(|u| download(&u).ok());
    if let Some(p) = s.with(|d| d.picture_of(i.id))?.and_then(|u| address(s, &u)).and_then(|u| first(&[u])) {
        return Ok(Some((p, Match::default())));
    }
    let mut trouble = None;
    let nos = numbers(i);
    if s.ebay.linked() {
        // Its own number first. When nothing is for sale under that, the next ones.
        for no in nos.iter().take(3) {
            match s.ebay.for_sale(no) {
                Ok(all) => {
                    let good: Vec<String> = all.into_iter().filter(|(t, _)| names(t, no)).map(|a| a.1).collect();
                    if let Some(p) = first(&good) {
                        return Ok(Some((p, Match::default())));
                    }
                }
                Err(e) => {
                    trouble = Some(e);
                    break;
                }
            }
        }
    }
    // The bar codes of samples are made up, so they could belong to anything.
    let by_code = !i.sample && i.upc.len() >= 8 && i.upc.bytes().all(|b| b.is_ascii_digit());
    // The free list allows few searches by words, so there it is the part's own number and one more.
    for (words, what) in std::iter::once((false, &i.upc)).filter(|_| by_code).chain(nos.iter().take(2).map(|n| (true, n))) {
        match upc_ask(s, what, words) {
            Ok(all) => {
                for m in if words { matches_no(&all, i, what) } else { matches(&all, i) } {
                    if let Some(p) = first(&m.images) {
                        return Ok(Some((p, m)));
                    }
                }
            }
            Err(e) => trouble = Some(e),
        }
    }
    trouble.map_or(Ok(None), Err)
}

fn stamp(from: char) -> String {
    format!("{from}{}", chrono::Utc::now().timestamp_millis())
}

fn write(dir: &Path, id: i64, jpeg: &[u8]) -> Result<()> {
    let to = file(dir, id);
    std::fs::create_dir_all(dir.join("photos"))?;
    let part = to.with_extension("part");
    std::fs::write(&part, jpeg)?;
    Ok(std::fs::rename(part, to)?)
}

/// Looks for one item's photo now. True when there is a new one.
pub fn find(app: &AppHandle, id: i64) -> Result<bool> {
    let s = app.state::<App>();
    let _one = s.photos.one.lock().unwrap_or_else(|e| e.into_inner());
    let get = || s.with(|d| d.get(id))?.context("This item is gone.");
    let i = get()?;
    let found = look(&s, &i)?;
    let is = get()?;
    // The number was changed meanwhile, or the person picked a photo. This one is about how it was before.
    if (&is.part_no, &is.upc, &is.photo) != (&i.part_no, &i.upc, &i.photo) {
        s.photos.nudge();
        return Ok(false);
    }
    let new = match found {
        Some((jpeg, m)) => {
            write(&s.dir, id, &jpeg)?;
            s.with(|d| d.photo(id, &stamp('w'), &m.upc, &m.asin, &m.brand))?;
            true
        }
        // One that is there already stays.
        None if there(&s.dir, &i) => return Ok(false),
        None => {
            s.with(|d| d.photo(id, "none", "", "", ""))?;
            false
        }
    };
    let _ = app.emit("photo", id);
    Ok(new)
}

fn there(dir: &Path, i: &Item) -> bool {
    !matches!(i.photo.as_str(), "" | "none") && file(dir, i.id).is_file()
}

/// The photo itself, to send along.
pub fn bytes(s: &App, id: i64) -> Result<Option<Vec<u8>>> {
    let Some(i) = s.with(|d| d.get(id))?.filter(|i| there(&s.dir, i)) else { return Ok(None) };
    Ok(Some(std::fs::read(file(&s.dir, i.id))?))
}

/// The photo, ready for the screen.
pub fn show(s: &App, id: i64) -> Result<Option<String>> {
    use base64::Engine;
    let Some(i) = s.with(|d| d.get(id))?.filter(|i| there(&s.dir, i)) else { return Ok(None) };
    Ok(Some(format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(std::fs::read(file(&s.dir, i.id))?))))
}

/// The picture for something on an order that isn't in the list of products, or has no photo there: the store's own,
/// or else one that is for sale under the same number. What was found, or that there is nothing, is kept in a file.
pub fn of_line(s: &App, order: i64, n: usize) -> Result<Option<String>> {
    use base64::Engine;
    use sha2::Digest;
    let screen = |b: &[u8]| format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(b));
    let Some(l) = s.with(|d| d.order(order))?.lines.into_iter().nth(n) else { return Ok(None) };
    let own = !l.image.is_empty();
    if !own && !worth(&l.sku) {
        return Ok(None);
    }
    let name: String = sha2::Sha256::digest(if own { &l.image } else { &l.sku }).iter().take(12).map(|b| format!("{b:02x}")).collect();
    let (to, no) = (s.dir.join("photos").join(format!("line-{name}.jpg")), s.dir.join("photos").join(format!("line-{name}.none")));
    let kept = || {
        // Nothing last week may be something now.
        let old = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_none_or(|t| t.as_secs() > 7 * 86_400);
        std::fs::read(&to).ok().map(Some).or_else(|| (!old(&no)).then_some(None))
    };
    if let Some(p) = kept() {
        return Ok(p.map(|b| screen(&b)));
    }
    if s.with(|d| d.settings())?.get("photos").is_some_and(|p| p == "0") {
        return Ok(None);
    }
    let _one = s.photos.one.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(p) = kept() {
        return Ok(p.map(|b| screen(&b)));
    }
    let like = Item { part_no: l.sku.clone(), sample: true, ..Default::default() };
    let mut found = address(s, &l.image).and_then(|u| bigger(&u).iter().find_map(|u| download(u).ok()));
    if found.is_none() && worth(&l.sku) {
        found = look(s, &like)?.map(|f| f.0);
    }
    std::fs::create_dir_all(s.dir.join("photos"))?;
    match &found {
        Some(b) => std::fs::write(&to, b)?,
        None => std::fs::write(&no, "")?,
    }
    Ok(found.map(|b| screen(&b)))
}

/// One picture to pick from.
#[derive(serde::Serialize)]
pub struct Choice {
    /// Where it is from, in words for a person.
    from: String,
    /// What it is called there.
    title: String,
    pic: String,
}

/// How many are shown to pick from.
const CHOICES: usize = 9;

/// Pictures from everywhere that is asked for one, the stores' own listings of this part first. Only what names the part
/// by one of its numbers is in it.
pub fn more(s: &App, id: i64) -> Result<Vec<Choice>> {
    use base64::Engine;
    let i = s.with(|d| d.get(id))?.context("This item is gone.")?;
    let _one = s.photos.one.lock().unwrap_or_else(|e| e.into_inner());
    let nos = numbers(&i);
    let mut all: Vec<(String, String, String)> = vec![];
    for (store, picture) in s.with(|d| d.pictures_of(id))? {
        if let Some(u) = address(s, &picture) {
            all.push((format!("Your listing on {}", crate::stores::name(&store)), String::new(), u));
        }
    }
    let mut trouble = None;
    if s.ebay.linked() {
        for no in nos.iter().take(4) {
            match s.ebay.for_sale(no) {
                Ok(l) => all.extend(l.into_iter().filter(|(t, _)| names(t, no)).map(|(t, u)| ("For sale on eBay".to_string(), t, u))),
                Err(e) => {
                    trouble = Some(e);
                    break;
                }
            }
        }
    }
    let by_code = !i.sample && i.upc.len() >= 8 && i.upc.bytes().all(|b| b.is_ascii_digit());
    for (words, what) in std::iter::once((false, &i.upc)).filter(|_| by_code).chain(nos.iter().take(2).map(|n| (true, n))) {
        if all.len() >= CHOICES * 2 {
            break;
        }
        match upc_ask(s, what, words) {
            Ok(l) => all.extend((if words { matches_no(&l, &i, what) } else { matches(&l, &i) }).into_iter().flat_map(|m| m.images.into_iter().take(3).map(move |u| ("Product list at upcitemdb.com".to_string(), m.title.clone(), u)))),
            Err(e) => trouble = Some(e),
        }
    }
    let (mut had, mut out, mut bytes): (HashSet<String>, Vec<Choice>, Vec<Vec<u8>>) = (HashSet::new(), vec![], vec![]);
    let start = Instant::now();
    for (from, title, url) in all {
        if out.len() >= CHOICES || start.elapsed() > Duration::from_secs(45) {
            break;
        }
        if !had.insert(url.clone()) {
            continue;
        }
        // The same picture can stand at two addresses.
        let Some(jpeg) = bigger(&url).iter().find_map(|u| download(u).ok()).filter(|j| !bytes.contains(j)) else { continue };
        out.push(Choice { from, title: title.chars().take(120).collect(), pic: format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(&jpeg)) });
        bytes.push(jpeg);
    }
    *s.photos.choices.lock().unwrap_or_else(|e| e.into_inner()) = (id, bytes);
    match trouble {
        Some(e) if out.is_empty() => Err(e),
        _ => Ok(out),
    }
}

/// Takes one of them. It is still from the web and not the seller's own, so nothing puts it up for sale by itself.
pub fn pick(app: &AppHandle, id: i64, n: usize) -> Result<()> {
    let s = app.state::<App>();
    let jpeg = {
        let all = s.photos.choices.lock().unwrap_or_else(|e| e.into_inner());
        all.1.get(n).filter(|_| all.0 == id).cloned().context("Look for them once more.")?
    };
    s.with(|d| d.get(id))?.context("This item is gone.")?;
    write(&s.dir, id, &jpeg)?;
    s.with(|d| d.photo(id, &stamp('w'), "", "", ""))?;
    let _ = app.emit("photo", id);
    Ok(())
}

/// The person's own picture.
pub fn put(app: &AppHandle, id: i64, from: &Path) -> Result<()> {
    let s = app.state::<App>();
    if std::fs::metadata(from)?.len() > 40_000_000 {
        bail!("That picture is too big. The limit is 40 MB.");
    }
    let jpeg = shrink(&std::fs::read(from)?)?;
    s.with(|d| d.get(id))?.context("This item is gone.")?;
    write(&s.dir, id, &jpeg)?;
    s.with(|d| d.photo(id, &stamp('m'), "", "", ""))?;
    let _ = app.emit("photo", id);
    Ok(())
}

/// Takes the photo away, and doesn't look for another.
pub fn remove(app: &AppHandle, id: i64) -> Result<()> {
    let s = app.state::<App>();
    s.with(|d| d.photo(id, "none", "", "", ""))?;
    let _ = std::fs::remove_file(file(&s.dir, id));
    let _ = app.emit("photo", id);
    Ok(())
}

/// The items that have no photo and something to find one by. The ones with a store's own picture come first.
fn wanting(d: &Db) -> Result<Vec<i64>> {
    let (mut out, mut rest) = (vec![], vec![]);
    for i in d.items()?.into_iter().filter(|i| i.deleted.is_none() && i.photo != "none" && !there(&d.dir, i)) {
        if d.picture_of(i.id)?.is_some() {
            out.push(i.id);
        } else if worth(&i.part_no) || !i.sample && !i.upc.is_empty() {
            rest.push(i.id);
        }
    }
    out.extend(rest);
    Ok(out)
}

/// Finds photos in the background for as long as the app runs.
pub fn work(app: &AppHandle) {
    let s = app.state::<App>();
    let real = host("", "").is_empty();
    let on = || s.with(|d| d.settings()).is_ok_and(|v| v.get("photos").is_none_or(|p| p != "0"));
    std::thread::sleep(Duration::from_secs(if real { 20 } else { 2 }));
    loop {
        // Those that couldn't be looked for now. They get another turn with the next news, or in an hour.
        let (mut later, mut bad) = (HashSet::new(), 0);
        // Going through all parts takes a moment when there are thousands, so the list is made once and used up. News
        // makes a new one, with a store's own pictures first again.
        let mut todo = VecDeque::new();
        while on() {
            if todo.is_empty() || s.photos.news.lock().unwrap().take().is_some() {
                todo = s.with(|d| wanting(d)).unwrap_or_default().into_iter().filter(|id| !later.contains(id)).collect();
            }
            let Some(id) = todo.pop_front() else { break };
            if !s.with(|d| Ok(d.get(id)?.is_some_and(|i| i.deleted.is_none() && i.photo != "none" && !there(&d.dir, &i)))).unwrap_or(false) {
                continue;
            }
            match find(app, id) {
                Ok(yes) => {
                    bad = 0;
                    if !yes {
                        later.insert(id);
                    }
                }
                Err(e) => {
                    later.insert(id);
                    // eBay may still know the next one when only the free list is used up.
                    bad += usize::from(e.to_string() != FULL || !s.ebay.linked());
                    if bad >= 3 {
                        break;
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(if real { 1500 } else { 400 }));
        }
        s.photos.wait(Duration::from_secs(if real { 8 } else { 2 }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    pub fn png(w: u32, h: u32) -> Vec<u8> {
        let mut out = Cursor::new(vec![]);
        DynamicImage::ImageRgba8(image::RgbaImage::from_fn(w, h, |x, _| image::Rgba([200, 30, 30, if x < w / 2 { 0 } else { 255 }]))).write_to(&mut out, ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn only_the_same_part_counts() {
        for t in ["Whirlpool WPW10321304 Refrigerator Door Shelf Bin", "Door bin (WPW-1032 1304)", "2179574/WPW10321304", "wpw10321304"] {
            assert!(names(t, "WPW10321304"), "{t}");
        }
        assert!(names("Genuine WPW10321304 bin", "W10321304") && names("DC47-00019A Samsung", "DC4700019A"));
        for (t, p) in [("Whirlpool WPW10321305 bin", "WPW10321304"), ("Kit 2798381", "279838"), ("Kit 1279838", "279838"), ("Kit 279838A", "279838"), ("AP279838 kit", "279838"), ("W10321304 bin", "WPW10321304"), ("Door bin", ""), ("", "279838")] {
            assert!(!names(t, p), "{p} in {t}");
        }
        assert!(!worth("A1") && !worth("knob") && !worth("7-L") && worth("279838"));
    }

    #[test]
    fn takes_only_matches_and_their_own_codes() {
        let i = Item { part_no: "279838".into(), brand: "Whirlpool".into(), ..Default::default() };
        let v = |title: &str, brand: &str, upc: &str, asin: &str| json!({"title": title, "brand": brand, "model": "", "upc": upc, "ean": "", "asin": asin, "images": ["https://a.com/1.jpg", 5]});
        let all = [v("Dryer element 279838 copy", "Other", "111111111111", "B000000001"), v("Dryer belt 341241", "Whirlpool", "222222222222", ""), v("Whirlpool 279838", "whirlpool", "333333333333", "B000000003")];
        let m = matches(&all, &i);
        assert_eq!(m.len(), 2);
        assert_eq!((m[0].upc.as_str(), m[0].asin.as_str(), m[0].images.len()), ("333333333333", "B000000003", 1));
        assert_eq!((m[1].upc.as_str(), m[1].asin.as_str(), m[1].brand.as_str()), ("", "", ""));
        // By bar code, whatever the title says, and never by the made-up one of a sample.
        let i = Item { upc: "0222222222222".into(), ..Default::default() };
        assert_eq!(matches(&all, &i).len(), 1);
        assert!(matches(&all, &Item { sample: true, ..i }).is_empty());
        assert!(matches(&all, &Item::default()).is_empty());
        // Nonsense isn't written down.
        assert_eq!(matches(&[v("279838", "", "12", "<b>")], &Item { part_no: "279838".into(), ..Default::default() }), [Match { title: "279838".into(), images: vec!["https://a.com/1.jpg".into()], ..Default::default() }]);
    }

    #[test]
    fn knows_every_number_of_a_part() {
        let i = Item { part_no: "WPW10321304".into(), alt: "AP6019471, ps11752778,".into(), replaces: "2171046, W10321304, bin, WP2187172".into(), ..Default::default() };
        assert_eq!(numbers(&i), ["WPW10321304", "W10321304", "AP6019471", "ps11752778", "2171046", "WP2187172", "2187172"]);
        assert!(numbers(&Item { part_no: "knob".into(), replaces: "A1".into(), ..Default::default() }).is_empty());
        // WPL is a maker's name and no "WP" in front of a number.
        assert_eq!(numbers(&Item { part_no: "WPL-3344".into(), ..Default::default() }), ["WPL-3344"]);
        // Found by an older number, the codes in the answer are that one's.
        let v = json!({"title": "Whirlpool 2171046 door bin", "brand": "Whirlpool", "model": "", "upc": "333333333333", "ean": "", "asin": "B000000003", "images": ["https://a.com/1.jpg"]});
        let i = Item { brand: "Whirlpool".into(), ..i };
        assert!(matches(std::slice::from_ref(&v), &i).is_empty());
        assert_eq!(matches_no(&[v], &i, "2171046"), [Match { title: "Whirlpool 2171046 door bin".into(), images: vec!["https://a.com/1.jpg".into()], ..Default::default() }]);
    }

    #[test]
    fn the_stores_own_pictures_are_found_once() {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        let id = d.add(Item { name: "a".into(), part_no: "279838".into(), ..Default::default() }, "Added").unwrap().id;
        let one = |ext: &str, image: &str| crate::orders::FromStore { ext: ext.into(), lines: vec![crate::orders::Line { sku: "279838".into(), name: "a".into(), image: image.into(), ..Default::default() }], ..Default::default() };
        d.take_orders("shopify", &[one("1", "https://a.com/1.jpg"), one("2", "https://a.com/1.jpg")]).unwrap();
        d.take_orders("ebay", &[one("3", "ebay:1100"), one("4", "")]).unwrap();
        d.conn.execute("INSERT INTO listings(store,ext,sku,title) VALUES('ebay','1100','279838','x'),('ebay','1200/K','279-838','x'),('ebay','1300','999','x'),('shopify','5','279838','x')", []).unwrap();
        assert_eq!(d.pictures_of(id).unwrap(), [("ebay".to_string(), "ebay:1100".to_string()), ("shopify".into(), "https://a.com/1.jpg".into()), ("ebay".into(), "ebay:1200".into())]);
    }

    #[test]
    fn the_free_list_is_asked_no_more_than_it_allows() {
        let u = Used::read("2026-12-28 90 38", "2026-12-29");
        assert_eq!(u, Used { day: "2026-12-29".into(), all: 0, words: 0 });
        let u = Used::read("2026-12-29 40 38", "2026-12-29");
        assert!(u.full(true) && !u.full(false));
        assert_eq!(u.write(), "2026-12-29 40 38");
        assert!(Used::read("2026-12-29 90 1", "2026-12-29").full(false));
        assert!(!Used::read("", "2026-12-29").full(true) && !Used::read("junk x y", "2026-12-29").full(true));
    }

    #[test]
    fn keeps_a_small_upright_jpeg() {
        let j = shrink(&png(1800, 600)).unwrap();
        let p = image::load_from_memory_with_format(&j, ImageFormat::Jpeg).unwrap();
        assert_eq!((p.width(), p.height()), (900, 300));
        // See-through turns white, not black.
        assert!(p.to_rgb8().get_pixel(20, 20).0.iter().all(|c| *c > 240));
        for bad in [&b"<html>no</html>"[..], b"GIF89a", b"", &png(1800, 600)[..200], &png(20, 20)] {
            assert!(shrink(bad).is_err());
        }
    }

    #[test]
    fn asks_ebay_for_the_big_picture() {
        assert_eq!(bigger("https://i.ebayimg.com/images/g/x/s-l225.jpg")[0], "https://i.ebayimg.com/images/g/x/s-l1600.jpg");
        for u in ["https://i.ebayimg.com/images/g/x/s-l1600.jpg", "https://a.com/s-l225.jpg", "http://i.ebayimg.com/s-l225.jpg"] {
            assert_eq!(bigger(u), [u]);
        }
    }

    #[test]
    fn looks_for_what_has_no_photo_yet() {
        let t = tempfile::tempdir().unwrap();
        let mut d = Db::open(t.path()).unwrap();
        for (name, part, upc) in [("a", "279838", ""), ("b", "", "045901893924"), ("c", "", ""), ("d", "knob", ""), ("e", "341241", ""), ("f", "341242", "")] {
            d.add(Item { name: name.into(), part_no: part.into(), upc: upc.into(), ..Default::default() }, "Added").unwrap();
        }
        d.photo(5, "none", "", "", "").unwrap();
        d.photo(6, "w1", "", "", "").unwrap();
        write(t.path(), 6, b"x").unwrap();
        assert_eq!(wanting(&d).unwrap(), [2, 1]);
        // A store's own picture is enough, and a photo whose file is gone is looked for again.
        let line = crate::orders::Line { sku: "WH-1003".into(), name: "c".into(), image: "https://a.com/1.jpg".into(), ..Default::default() };
        d.take_orders("shopify", &[crate::orders::FromStore { ext: "1".into(), lines: vec![line], ..Default::default() }]).unwrap();
        std::fs::remove_file(file(t.path(), 6)).unwrap();
        assert_eq!(wanting(&d).unwrap(), [3, 6, 2, 1]);
        assert_eq!(d.picture_of(3).unwrap().unwrap(), "https://a.com/1.jpg");
    }

    /// The real internet: one part and four icons. It only fails when nothing at all came back.
    #[test]
    #[ignore]
    fn finds_real_photos() {
        let mut got = 0;
        let i = Item { part_no: "WPW10321304".into(), brand: "Whirlpool".into(), ..Default::default() };
        match upc_list(&i.part_no, true) {
            Err(e) => println!("product list: {e}"),
            Ok(found) => {
                let found = found.unwrap_or_default();
                let good = matches(&found, &i);
                println!("product list: {} results, {} match, {good:?}", found.len(), good.len());
                for u in good.iter().flat_map(|m| &m.images).take(6) {
                    match download(u) {
                        Ok(j) => {
                            got += 1;
                            println!("  {u}: {} bytes", j.len());
                        }
                        Err(e) => println!("  {u}: {e}"),
                    }
                }
            }
        }
        for store in ["shopify", "ebay", "walmart", "amazon"] {
            match crate::icons::look(store) {
                Ok((from, p)) => {
                    got += 1;
                    println!("{store}: {} x {} from {from}", p.width(), p.height());
                }
                Err(e) => println!("{store}: {e}"),
            }
        }
        assert!(got > 0, "nothing could be fetched");
    }
}
