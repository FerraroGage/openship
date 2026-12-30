//! The paper that goes in the box: on the label's paper or on a full sheet, with your name or logo, prices, a line of
//! your own, and a code that brings the order up again when it is scanned.

use crate::db::Db;
use crate::labels::{self, wrap, Font, Op, Picture};
use crate::orders::{Address, Line, Order};
use crate::{say, App, Out, St};
use anyhow::{Context, Result};
use base64::Engine;
use qrcode::{EcLevel, QrCode};
use std::collections::HashMap;
use std::io::Cursor;
use std::rc::Rc;
use tauri::{AppHandle, Emitter, Manager};

const SHEET: (f64, f64) = (612.0, 792.0);
const LOGO: &str = "slip-logo.png";

#[derive(Default)]
pub struct Looks {
    /// A full sheet instead of the label's paper.
    pub sheet: bool,
    pub shop: String,
    pub logo: Option<Rc<Picture>>,
    pub note: String,
    pub prices: bool,
    pub numbers: bool,
    pub places: bool,
    pub code: bool,
    /// The picked video of each part, when a code for it is wanted.
    pub videos: HashMap<i64, String>,
}

impl Looks {
    pub fn paper(&self) -> (f64, f64) {
        if self.sheet { SHEET } else { labels::SHIP }
    }
}

pub fn looks(d: &Db) -> Result<Looks> {
    let s = d.settings()?;
    let on = |k: &str, usual: bool| s.get(k).map_or(usual, |v| v == "1");
    let from = s.get("from").and_then(|v| serde_json::from_str::<Address>(v).ok()).unwrap_or_default();
    let shop = ["slipShop", "mailShop"].iter().filter_map(|k| s.get(*k)).map(|v| v.trim()).find(|v| !v.is_empty()).map_or(from.name, String::from);
    Ok(Looks {
        sheet: s.get("slipPaper").is_some_and(|v| v == "letter"),
        shop,
        logo: std::fs::read(d.dir.join(LOGO)).ok().and_then(|b| labels::grey(&b).ok()).map(Rc::new),
        note: s.get("slipNote").map(|v| v.trim().to_string()).unwrap_or_default(),
        prices: on("slipPrices", false),
        numbers: on("slipNumbers", true),
        places: on("slipPlaces", false),
        code: on("slipCode", true),
        videos: if on("slipVideo", false) { d.picked_videos()? } else { HashMap::new() },
    })
}

fn dollars(c: i64) -> String {
    let n = (c / 100).to_string();
    let mut out = String::new();
    for (k, ch) in n.chars().enumerate() {
        if k > 0 && (n.len() - k) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    format!("${out}.{:02}", c % 100)
}

struct Sheet {
    pages: Vec<Vec<Op>>,
    y: f64,
    w: f64,
    pad: f64,
    floor: f64,
    k: f64,
}
impl Sheet {
    fn put(&mut self, x: f64, y: f64, s: f64, f: Font, t: &str) {
        if !t.is_empty() {
            self.pages.last_mut().unwrap().push(Op::Text(x, y, s, f, t.into()));
        }
    }
    fn right(&mut self, x: f64, y: f64, s: f64, f: Font, t: &str) {
        self.put(x - labels::width(t, s, f), y, s, f, t);
    }
    fn rule(&mut self) {
        let (y, w, pad) = (self.y, self.w, self.pad);
        self.pages.last_mut().unwrap().push(Op::Dot(pad, y, w - 2.0 * pad, 0.8));
    }
    /// Starts another page when this much doesn't fit any more.
    fn room(&mut self, tall: f64, no: &str) {
        if self.y + tall > self.floor {
            self.pages.push(vec![]);
            let (s, pad) = (11.0 * self.k, self.pad);
            self.y = pad + s;
            let t = wrap(&format!("Order {no}, page {}", self.pages.len()), self.w - 2.0 * pad, s, Font::Bold, 1).remove(0);
            self.put(pad, self.y, s, Font::Bold, &t);
            self.y += 6.0 * self.k;
            self.rule();
        }
    }
}

/// A code to scan, as wide as `side`.
fn draw_code(on: &mut Vec<Op>, code: &QrCode, at: f64, top: f64, side: f64) {
    let n = code.width();
    let m = side / n as f64;
    for (y, row) in code.to_colors().chunks(n).enumerate() {
        let mut x = 0;
        while x < n {
            let run = row[x..].iter().take_while(|c| **c == qrcode::Color::Dark).count();
            if run > 0 {
                on.push(Op::Dot(at + x as f64 * m, top + y as f64 * m, run as f64 * m, m));
            }
            x += run.max(1);
        }
    }
}

pub fn slip(o: &Order, l: &Looks) -> Vec<Vec<Op>> {
    let (w, h) = l.paper();
    let (pad, k) = if l.sheet { (48.0, 1.0) } else { (18.0, 1.0) };
    let mut s = Sheet { pages: vec![vec![]], y: pad, w, pad, floor: h - pad - 4.0, k };
    // The code stands on the right, and everything beside it keeps clear of it.
    let side = if l.sheet { 72.0 } else { 58.0 };
    let mut room = w - 2.0 * pad;
    if let Some(code) = l.code.then(|| QrCode::with_error_correction_level(&o.no, EcLevel::M).ok()).flatten() {
        draw_code(&mut s.pages[0], &code, w - pad - side, pad, side);
        room -= side + 12.0;
    }
    if let Some(p) = &l.logo {
        let (most_w, most_h) = if l.sheet { (220.0f64.min(room), 64.0) } else { (room, 44.0) };
        let by = (most_w / p.wide as f64).min(most_h / p.high as f64);
        s.pages[0].push(Op::Picture(pad, s.y, p.wide as f64 * by, p.high as f64 * by, p.clone()));
        s.y += p.high as f64 * by + 8.0;
    } else if !l.shop.is_empty() {
        for t in wrap(&l.shop, room, 15.0, Font::Bold, 2) {
            s.y += 15.0;
            let y = s.y;
            s.put(pad, y, 15.0, Font::Bold, &t);
        }
        s.y += 6.0;
    }
    let size = if l.logo.is_none() && l.shop.is_empty() { 18.0 } else { 12.0 };
    for t in wrap(&format!("Order {}", o.no), room, size, Font::Bold, 1) {
        s.y += size;
        let y = s.y;
        s.put(pad, y, size, Font::Bold, &t);
    }
    let mut who = vec![format!("For {}", o.to.name)];
    if l.sheet {
        let town = [[o.to.city.as_str(), o.to.state.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", "), o.to.zip.clone()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
        who.extend([o.to.company.clone(), o.to.street1.clone(), o.to.street2.clone(), town]);
    }
    for t in who.iter().filter(|t| !t.trim().is_empty()) {
        s.y += 14.0;
        let (y, t) = (s.y, wrap(t, room, 11.0, Font::Plain, 1).remove(0));
        s.put(pad, y, 11.0, Font::Plain, &t);
    }
    if l.code {
        s.y = s.y.max(pad + side);
    }
    s.y += 12.0;
    s.rule();
    let names = pad + 32.0;
    let money = if l.prices { 58.0 } else { 0.0 };
    let wide = w - pad - names - money;
    for (n, line) in o.lines.iter().enumerate() {
        let name = wrap(&line.name, wide, 12.0, Font::Bold, 2);
        let mut small: Vec<String> = vec![];
        // Words that came with the options are on it, as they always were. Notes of the shop's own never are.
        let picked = if o.store == "shopify" { line.options.clone() } else { line.picked() };
        let about: Vec<String> = [picked, if !l.numbers { String::new() } else if !line.part_no.is_empty() { line.part_no.clone() } else { crate::orders::number_of(line) }, if l.places { line.place.clone() } else { String::new() }].into_iter().filter(|t| !t.is_empty()).collect();
        small.extend(wrap(&about.join(", "), wide, 9.5, Font::Plain, 2).into_iter().filter(|t| !t.is_empty()));
        if l.prices && line.count > 1 && line.price > 0 {
            small.push(format!("{} each", dollars(line.price)));
        }
        // Once for each part, also when two lines hold the same one.
        let has = |x: &Line, item: i64| x.item == item || x.inside.iter().any(|p| p.item == item);
        let nos: Vec<&str> = o.serials.iter().filter(|x| x.item != 0 && has(line, x.item) && !o.lines[..n].iter().any(|b| has(b, x.item))).map(|x| x.no.as_str()).collect();
        if !nos.is_empty() {
            small.extend(wrap(&format!("{} {}", if line.lot || line.inside.iter().any(|p| p.lot) { "Lot" } else { "Serial no." }, nos.join(", ")), wide, 9.5, Font::Plain, 3));
        }
        s.room(18.0 + 14.0 * (name.len() as f64 - 1.0) + 13.0 * small.len() as f64 + 2.0, &o.no);
        s.y += 18.0;
        let y = s.y;
        s.put(pad, y, 12.0, Font::Bold, &line.count.to_string());
        if l.prices && line.price > 0 {
            s.right(w - pad, y, 11.0, Font::Plain, &dollars(line.price * line.count));
        }
        for (k, t) in name.iter().enumerate() {
            s.y += if k > 0 { 14.0 } else { 0.0 };
            let y = s.y;
            s.put(names, y, 12.0, Font::Bold, t);
        }
        for t in &small {
            s.y += 13.0;
            let y = s.y;
            s.put(names, y, 9.5, Font::Plain, t);
        }
    }
    let parts: i64 = o.lines.iter().map(|x| x.price * x.count).sum();
    if l.prices && o.total > 0 && parts > 0 {
        let mut sums = vec![];
        if o.total > parts {
            sums.extend([("Parts", parts), ("Shipping and tax", o.total - parts)]);
        }
        sums.push(("Total", o.total));
        s.room(12.0 + 15.0 * sums.len() as f64, &o.no);
        s.y += 10.0;
        s.rule();
        for (t, c) in sums {
            let f = if t == "Total" { Font::Bold } else { Font::Plain };
            s.y += 15.0;
            let y = s.y;
            s.put(names, y, 11.0, f, t);
            s.right(w - pad, y, 11.0, f, &dollars(c));
        }
    }
    // The words that go with a gift.
    let gift: Vec<String> = o.gift.lines().take(12).flat_map(|t| wrap(t, w - 2.0 * pad, 12.0, Font::Plain, 6)).filter(|t| !t.is_empty()).take(16).collect();
    if !gift.is_empty() {
        s.room(20.0 + 16.0 * gift.len() as f64, &o.no);
        s.y += 10.0;
        s.rule();
        s.y += 2.0;
        for t in &gift {
            s.y += 16.0;
            let y = s.y;
            s.put(pad, y, 12.0, Font::Plain, t);
        }
    }
    // The videos that somebody picked for these parts, two at most so that the slip stays one.
    let mut how: Vec<(&str, &String)> = vec![];
    for (item, name) in o.lines.iter().flat_map(|x| std::iter::once((x.item, x.name.as_str())).chain(x.inside.iter().map(|p| (p.item, p.name.as_str())))) {
        if let Some(v) = l.videos.get(&item).filter(|v| how.len() < 2 && !how.iter().any(|h| h.1 == *v)) {
            how.push((name, v));
        }
    }
    for (name, v) in how {
        let Ok(code) = QrCode::with_error_correction_level(crate::videos::link(v), EcLevel::M) else { continue };
        let tall = 54.0;
        s.room(tall + 24.0, &o.no);
        s.y += 10.0;
        s.rule();
        let top = s.y + 9.0;
        draw_code(s.pages.last_mut().unwrap(), &code, pad, top, tall);
        let (x, wide) = (pad + tall + 14.0, w - 2.0 * pad - tall - 14.0);
        s.put(x, top + 18.0, 12.0, Font::Bold, "How to install it");
        for (k, t) in wrap(name, wide, 10.5, Font::Plain, 1).into_iter().chain(["Scan this with your phone’s camera.".to_string()]).enumerate() {
            s.put(x, top + 33.0 + 14.0 * k as f64, 10.5, Font::Plain, &t);
        }
        s.y = top + tall;
    }
    let note: Vec<String> = l.note.lines().take(6).flat_map(|t| wrap(t, w - 2.0 * pad, 10.5, Font::Plain, 4)).filter(|t| !t.is_empty()).take(8).collect();
    if !note.is_empty() {
        let tall = 10.0 + 14.0 * note.len() as f64;
        s.room(tall + 6.0, &o.no);
        // It stands at the foot of the page.
        s.y = s.floor - tall;
        s.rule();
        s.y += 4.0;
        for t in &note {
            s.y += 14.0;
            let y = s.y;
            s.put(pad, y, 10.5, Font::Plain, t);
        }
    }
    s.pages
}

/// Prints them, on the label printer or on the one for full sheets.
pub fn print(app: &AppHandle, orders: &[Order]) -> Result<()> {
    let s = app.state::<App>();
    let l = s.with(|d| looks(d))?;
    let pages: Vec<Vec<Op>> = orders.iter().flat_map(|o| slip(o, &l)).collect();
    crate::print_on(app, &pages, l.paper(), if l.sheet { "slipPrinter" } else { "shipPrinter" }, "Packing slips")
}

/// An order to show how it looks, when there is none yet.
fn example() -> Order {
    let line = |name: &str, no: &str, count, price| Line { name: name.into(), sku: no.into(), count, price, ..Default::default() };
    Order {
        no: "1042".into(), total: 7343,
        to: Address { name: "Sam Taylor".into(), street1: "12 Example Street".into(), city: "Springfield".into(), state: "IL".into(), zip: "62701".into(), country: "US".into(), ..Default::default() },
        lines: vec![line("Dryer Drum Belt", "DB-1012", 2, 1250), line("Refrigerator Water Filter", "WF-330", 1, 3895)],
        ..Default::default()
    }
}

/// The first page as a picture for the settings.
#[tauri::command(async)]
pub fn slip_look(s: St) -> Out<String> {
    say((|| {
        let (l, o) = s.with(|d| {
            let newest = d.orders_shown()?.into_iter().find(|o| o.status == "ready" && o.lines.len() < 6);
            Ok((looks(d)?, newest.unwrap_or_else(example)))
        })?;
        let (w, h) = l.paper();
        let mut out = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" fill=\"#000\" role=\"img\" aria-label=\"How the packing slip looks\">");
        let first = slip(&o, &l).remove(0);
        for op in &first {
            if let Op::Picture(x, y, w, h, p) = op {
                let mut b = vec![];
                let mut e = png::Encoder::new(&mut b, p.wide as u32, p.high as u32);
                e.set_color(png::ColorType::Grayscale);
                e.write_header()?.write_image_data(&p.grey)?;
                out += &format!("<image x=\"{x:.1}\" y=\"{y:.1}\" width=\"{w:.1}\" height=\"{h:.1}\" href=\"data:image/png;base64,{}\"/>", base64::engine::general_purpose::STANDARD.encode(b));
            }
        }
        labels::draw_svg(&mut out, &first);
        Ok(out + "</svg>")
    })())
}

/// Takes a picture as the logo, or takes the logo away. Says whether there is one now.
#[tauri::command(async)]
pub fn slip_logo(app: AppHandle, s: St, take: bool) -> Out<bool> {
    let file = s.dir.join(LOGO);
    if !take {
        let _ = std::fs::remove_file(&file);
        return Ok(false);
    }
    let Some(f) = crate::picker(&app).add_filter("Pictures", &["png", "jpg", "jpeg", "webp"]).blocking_pick_file() else { return Ok(file.exists()) };
    let path = f.into_path().map_err(|e| e.to_string())?;
    say(keep_logo(&std::fs::read(path).map_err(|e| e.to_string())?, &file))?;
    let _ = app.emit("slip", ());
    Ok(true)
}
fn keep_logo(b: &[u8], file: &std::path::Path) -> Result<()> {
    let p = image::load_from_memory(b).context("That file isn't a picture that can be used. Take a PNG or a JPG.")?;
    let p = if p.width() > 900 || p.height() > 500 { p.resize(900, 500, image::imageops::FilterType::Triangle) } else { p };
    let mut out = Cursor::new(vec![]);
    p.write_to(&mut out, image::ImageFormat::Png)?;
    std::fs::write(file, out.into_inner())?;
    Ok(())
}
#[tauri::command]
pub fn slip_logo_there(s: St) -> bool {
    s.dir.join(LOGO).exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_notes_are_never_on_a_slip() {
        let l = Line { name: "Sign".into(), count: 1, options: "Oak".into(), said: "Kim".into(), note: "SECRETLINE".into(), care: "SECRETCARE".into(), ..Default::default() };
        let mut o = Order { no: "1".into(), store: "etsy".into(), note: "SECRETNOTE".into(), said: "Leave it".into(), lines: vec![l], ..Default::default() };
        let words = |o: &Order| slip(o, &Looks { sheet: true, numbers: true, places: true, ..Default::default() }).concat().iter().filter_map(|x| if let Op::Text(_, _, _, _, t) = x { Some(t.clone()) } else { None }).collect::<Vec<_>>().join("|");
        let t = words(&o);
        assert!(t.contains("Oak, Kim") && !t.contains("SECRET") && !t.contains("Leave it"), "{t}");
        o.store = "shopify".into();
        assert!(!words(&o).contains("Kim"));
    }

    fn long(n: usize) -> Order {
        Order {
            no: "112-3456789-1234567".into(), total: 123_456_789,
            to: Address { name: "W".repeat(60), street1: "M".repeat(80), city: "x".repeat(50), zip: "98032".into(), ..Default::default() },
            lines: (0..n).map(|_| Line { name: "Extraordinarily long name of a thing, and more ".repeat(3), count: 100, price: 999_999, options: "Blue".into(), place: "Aisle 4".into(), ..Default::default() }).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn everything_stays_on_the_paper_and_nothing_is_left_out() {
        let logo = Some(Rc::new(Picture { wide: 600, high: 200, grey: vec![0; 120_000] }));
        for sheet in [false, true] {
            for logo in [None, logo.clone()] {
                let l = Looks { sheet, shop: "The Longest Name of a Shop That Anybody Has Seen ".repeat(3), logo, note: "Thank you! ".repeat(60), prices: true, numbers: true, places: true, code: true, videos: HashMap::from([(0, "aaaaaaaaaaa".into())]) };
                let (w, h) = l.paper();
                let all = slip(&long(40), &l);
                assert!(all.len() > 1);
                let names = all.iter().flatten().filter(|o| matches!(o, Op::Text(.., t) if t == "100")).count();
                assert_eq!(names, 40);
                for op in all.into_iter().flatten() {
                    match op {
                        Op::Text(x, y, s, f, t) => assert!(x > 0.0 && x + labels::width(&t, s, f) <= w - 10.0 && y > s && y < h - 8.0, "{t} at {x} {y}"),
                        Op::Dot(x, y, a, b) | Op::Picture(x, y, a, b, _) => assert!(x > 0.0 && y > 0.0 && x + a <= w - 10.0 && y + b <= h - 8.0),
                    }
                }
            }
        }
    }

    #[test]
    fn prices_only_when_they_are_wanted() {
        let o = example();
        let words = |l: &Looks| slip(&o, l).into_iter().flatten().filter_map(|op| if let Op::Text(.., t) = op { Some(t) } else { None }).collect::<Vec<_>>().join("|");
        let plain = words(&Looks { shop: "Garage Parts".into(), numbers: true, ..Default::default() });
        assert!(plain.contains("Garage Parts|Order 1042|For Sam Taylor") && plain.contains("DB-1012") && !plain.contains('$'), "{plain}");
        let dear = words(&Looks { prices: true, note: "Thanks!\nCall us".into(), ..Default::default() });
        assert!(dear.contains("$12.50 each") && dear.contains("Shipping and tax|$9.48|Total|$73.43|Thanks!|Call us") && !dear.contains("DB-1012"), "{dear}");
        assert_eq!((dollars(5), dollars(123_456_789)), ("$0.05".into(), "$1,234,567.89".into()));
    }

    #[test]
    fn a_picked_video_has_a_code_once() {
        let mut o = example();
        (o.lines[0].item, o.lines[1].item) = (4, 5);
        let count = |l: &Looks| slip(&o, l).into_iter().flatten().filter(|op| matches!(op, Op::Text(.., t) if t == "How to install it")).count();
        assert_eq!(count(&Looks::default()), 0);
        assert_eq!(count(&Looks { videos: HashMap::from([(4, "aaaaaaaaaaa".into()), (9, "bbbbbbbbbbb".into())]), ..Default::default() }), 1);
        assert_eq!(count(&Looks { videos: HashMap::from([(4, "aaaaaaaaaaa".into()), (5, "aaaaaaaaaaa".into())]), ..Default::default() }), 1);
    }

    #[test]
    fn a_logo_is_kept_small_and_read_again() {
        let dir = tempfile::tempdir().unwrap();
        let mut b = Cursor::new(vec![]);
        image::DynamicImage::new_rgb8(2000, 400).write_to(&mut b, image::ImageFormat::Png).unwrap();
        let f = dir.path().join(LOGO);
        keep_logo(&b.into_inner(), &f).unwrap();
        let p = labels::grey(&std::fs::read(&f).unwrap()).unwrap();
        assert_eq!((p.wide, p.high), (900, 180));
        assert!(keep_logo(b"nothing", &f).is_err());
    }
}
