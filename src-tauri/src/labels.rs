//! Labels. One layout, in points, drawn as SVG for the preview, as a PDF of the exact size,
//! and by printer.rs straight onto the paper on Windows.

use crate::db::Item;
use crate::orders::{number_of, Line, Order};
use anyhow::{bail, Context, Result};
use qrcode::{EcLevel, QrCode};
use serde::Deserialize;
use std::{fmt::Write, rc::Rc};

#[derive(Clone, Copy, PartialEq, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Size {
    /// 2 1/4 x 1 1/4 in, for a label printer.
    Small,
    /// Letter page of 30 labels, 2 5/8 x 1 in. Avery 5160 and the many that copy it.
    Sheet,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Font {
    Bold,
    Plain,
    Mono,
}

#[derive(Clone)]
pub enum Op {
    /// x, y, width, height
    Dot(f64, f64, f64, f64),
    /// x, where the letters stand, size, font, words
    Text(f64, f64, f64, Font, String),
    /// x, y, width, height, and what to put there
    Picture(f64, f64, f64, f64, Rc<Picture>),
}

/// A label that a carrier drew, as one byte of grey for each dot.
pub struct Picture {
    pub wide: usize,
    pub high: usize,
    pub grey: Vec<u8>,
}

/// 4 x 6 in, the size of a shipping label.
pub const SHIP: (f64, f64) = (288.0, 432.0);

/// Helvetica Bold, for the letters from space to ~. The plain weight is narrower, so it fits too.
const W: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556,
    556, 556, 556, 333, 333, 584, 584, 584, 611, 975, 722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833,
    722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333, 278, 333, 584, 556, 333, 556, 611, 556, 611,
    556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611, 611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389,
    280, 389, 584,
];

fn width(s: &str, size: f64, f: Font) -> f64 {
    s.chars()
        .map(|c| match (f, c) {
            (Font::Mono, _) => 600.0,
            (_, ' '..='~') => f64::from(W[c as usize - 32]),
            _ => 750.0,
        })
        .sum::<f64>()
        * size
        / 1000.0
}

/// Cuts text to at most `lines` lines, with three dots where something is left out.
fn wrap(s: &str, room: f64, size: f64, f: Font, lines: usize) -> Vec<String> {
    let mut out: Vec<String> = vec![String::new()];
    let mut words: Vec<&str> = s.split_whitespace().rev().collect();
    while let Some(w) = words.pop() {
        let last = out.last().cloned().unwrap_or_default();
        let try_ = if last.is_empty() { w.to_string() } else { format!("{last} {w}") };
        if width(&try_, size, f) <= room {
            *out.last_mut().unwrap() = try_;
        } else if out.len() < lines && !last.is_empty() {
            out.push(String::new());
            words.push(w);
        } else {
            let mut t = try_;
            while !t.is_empty() && width(&format!("{t}..."), size, f) > room {
                t.pop();
            }
            *out.last_mut().unwrap() = format!("{}...", t.trim_end());
            break;
        }
    }
    out
}

fn layout(i: &Item, w: f64, h: f64) -> Result<Vec<Op>> {
    let mut ops = vec![];
    let pad = 7.0;
    let code = QrCode::with_error_correction_level(&i.no, EcLevel::M)?;
    let n = code.width();
    let side = (h - 2.0 * pad).min(w * 0.36);
    let (m, top) = (side / n as f64, (h - side) / 2.0);
    for (y, row) in code.to_colors().chunks(n).enumerate() {
        let mut x = 0;
        while x < n {
            let run = row[x..].iter().take_while(|c| **c == qrcode::Color::Dark).count();
            if run > 0 {
                ops.push(Op::Dot(pad + x as f64 * m, top + y as f64 * m, run as f64 * m, m));
            }
            x += run.max(1);
        }
    }
    let x = pad + side + 8.0;
    let room = w - x - pad;
    // (text, size, font, space above)
    let mut lines: Vec<(String, f64, Font, f64)> = vec![];
    for (k, l) in wrap(&i.name, room, 9.0, Font::Bold, 2).into_iter().enumerate() {
        lines.push((l, 9.0, Font::Bold, if k > 0 { 1.0 } else { 0.0 }));
    }
    // A part number is only useful whole, so it gets smaller, then folds, and is never cut.
    let big = if i.part_no.is_empty() { &i.no } else { &i.part_no };
    let fit = (room / (big.chars().count() as f64 * 0.6)).min(14.0);
    if fit >= 7.0 {
        lines.push((big.clone(), fit, Font::Mono, 3.0));
    } else {
        let per = (room / 4.2) as usize;
        for part in big.chars().collect::<Vec<_>>().chunks(per.max(1)).take(3) {
            lines.push((part.iter().collect(), 7.0, Font::Mono, 1.0));
        }
    }
    if !i.part_no.is_empty() {
        lines.push((i.no.clone(), 6.5, Font::Plain, 3.0));
    }
    for l in wrap(&i.place, room, 6.5, Font::Plain, 2).into_iter().filter(|l| !l.is_empty()) {
        lines.push((l, 6.5, Font::Plain, 1.5));
    }
    let tall = |l: &[(String, f64, Font, f64)]| l.iter().map(|l| l.1 + l.3).sum::<f64>();
    while tall(&lines) > h - 8.0 {
        lines.pop();
    }
    let mut y = (h - tall(&lines)) / 2.0;
    for (t, size, f, gap) in lines {
        y += gap + size;
        ops.push(Op::Text(x, y - size * 0.22, size, f, t));
    }
    Ok(ops)
}

/// Page size in points, and the pages: each a list of (x, y, label).
type Pages<'a> = (f64, f64, Vec<Vec<(f64, f64, &'a Item)>>);
const LABEL: fn(Size) -> (f64, f64) = |s| if s == Size::Small { (162.0, 90.0) } else { (189.0, 72.0) };

fn pages(items: &[(Item, usize)], size: Size, start: usize) -> Pages<'_> {
    let all = items.iter().flat_map(|(i, n)| std::iter::repeat_n(i, *n));
    if size == Size::Small {
        return (162.0, 90.0, all.map(|i| vec![(0.0, 0.0, i)]).collect());
    }
    let mut out: Vec<Vec<_>> = vec![];
    for (n, i) in all.enumerate() {
        let n = n + start.clamp(1, 30) - 1;
        let (page, at) = (n / 30, n % 30);
        out.resize_with(out.len().max(page + 1), Vec::new);
        out[page].push((13.5 + (at % 3) as f64 * 198.0, 36.0 + (at / 3) as f64 * 72.0, i));
    }
    (612.0, 792.0, out)
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn draw_svg(out: &mut String, ops: &[Op]) {
    let mut d = String::new();
    for o in ops {
        match o {
            Op::Dot(x, y, w, h) => _ = write!(d, "M{x:.3} {y:.3}h{w:.3}v{h:.3}h-{w:.3}z"),
            Op::Text(x, y, s, f, t) => {
                let (fam, wt) = match f {
                    Font::Bold => ("Arial,'Liberation Sans',Helvetica,sans-serif", 700),
                    Font::Plain => ("Arial,'Liberation Sans',Helvetica,sans-serif", 400),
                    Font::Mono => ("'Courier New','Liberation Mono',monospace", 700),
                };
                _ = write!(out, "<text x=\"{x:.2}\" y=\"{y:.2}\" font-size=\"{s:.2}\" font-weight=\"{wt}\" font-family=\"{fam}\" xml:space=\"preserve\">{}</text>", xml(t));
            }
            Op::Picture(..) => {}
        }
    }
    _ = write!(out, "<path d=\"{d}\" shape-rendering=\"crispEdges\"/>");
}

/// One label, for the preview.
pub fn preview(i: &Item, size: Size) -> Result<String> {
    let (w, h) = LABEL(size);
    let mut s = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" fill=\"#000\" role=\"img\" aria-label=\"Label for {}\">", xml(&i.name).replace('"', "&quot;"));
    draw_svg(&mut s, &layout(i, w, h)?);
    Ok(s + "</svg>")
}

/// Everything on each page, measured from the page's own corner.
pub fn drawn(items: &[(Item, usize)], size: Size, start: usize) -> Result<Vec<Vec<Op>>> {
    let (lw, lh) = LABEL(size);
    pages(items, size, start)
        .2
        .iter()
        .map(|p| {
            let mut out = vec![];
            for (x, y, i) in p {
                out.extend(layout(i, lw, lh)?.into_iter().map(|o| match o {
                    Op::Dot(a, b, w, h) => Op::Dot(x + a, y + b, w, h),
                    Op::Text(a, b, s, f, t) => Op::Text(x + a, y + b, s, f, t),
                    Op::Picture(a, b, w, h, p) => Op::Picture(x + a, y + b, w, h, p),
                }));
            }
            Ok(out)
        })
        .collect()
}

pub fn paper(size: Size) -> (f64, f64) {
    if size == Size::Small { (162.0, 90.0) } else { (612.0, 792.0) }
}

pub fn pdf(items: &[(Item, usize)], size: Size, start: usize) -> Result<Vec<u8>> {
    pdf_of(paper(size), &drawn(items, size, start)?)
}

pub fn pdf_of((w, h): (f64, f64), pages: &[Vec<Op>]) -> Result<Vec<u8>> {
    let mut objs: Vec<Vec<u8>> = vec![b"<</Type/Catalog/Pages 2 0 R/ViewerPreferences<</PrintScaling/None>>>>".to_vec(), vec![]];
    for f in ["Helvetica-Bold", "Helvetica", "Courier-Bold"] {
        objs.push(format!("<</Type/Font/Subtype/Type1/BaseFont/{f}/Encoding/WinAnsiEncoding>>").into_bytes());
    }
    let mut kids = String::new();
    for p in pages {
        let mut c: Vec<u8> = vec![];
        let (mut dots, mut names) = (String::new(), String::new());
        for o in p {
            match o {
                Op::Dot(a, b, dw, dh) => _ = write!(dots, "{a:.3} {:.3} {dw:.3} {dh:.3} re ", h - b - dh),
                Op::Picture(a, b, dw, dh, pic) => {
                    let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
                    std::io::Write::write_all(&mut z, &pic.grey)?;
                    let z = z.finish()?;
                    let mut x = format!("<</Type/XObject/Subtype/Image/Width {}/Height {}/ColorSpace/DeviceGray/BitsPerComponent 8/Filter/FlateDecode/Length {}>>stream\n", pic.wide, pic.high, z.len()).into_bytes();
                    x.extend(z);
                    x.extend(b"\nendstream");
                    objs.push(x);
                    let n = objs.len();
                    _ = write!(names, "/P{n} {n} 0 R ");
                    c.extend(format!("q {dw:.3} 0 0 {dh:.3} {a:.3} {:.3} cm /P{n} Do Q\n", h - b - dh).bytes());
                }
                Op::Text(a, b, s, f, t) => {
                    let f = match f { Font::Bold => 1, Font::Plain => 2, Font::Mono => 3 };
                    c.extend(format!("BT /F{f} {s:.2} Tf {a:.2} {:.2} Td (", h - b).bytes());
                    for ch in t.chars() {
                        let one = ch.to_string();
                        let (b, _, lost) = encoding_rs::WINDOWS_1252.encode(&one);
                        let b = if lost { b'?' } else { b[0] };
                        if matches!(b, b'(' | b')' | b'\\') {
                            c.push(b'\\');
                        }
                        c.push(b);
                    }
                    c.extend(b") Tj ET\n");
                }
            }
        }
        if !dots.is_empty() {
            c.extend(dots.bytes());
            c.extend(b"f\n");
        }
        let n = objs.len() + 1;
        _ = write!(kids, "{} 0 R ", n + 1);
        let mut s = format!("<</Length {}>>stream\n", c.len()).into_bytes();
        s.extend(c);
        s.extend(b"\nendstream");
        objs.push(s);
        objs.push(format!("<</Type/Page/Parent 2 0 R/MediaBox[0 0 {w} {h}]/Contents {n} 0 R/Resources<</Font<</F1 3 0 R/F2 4 0 R/F3 5 0 R>>/XObject<<{names}>>>>>>").into_bytes());
    }
    objs[1] = format!("<</Type/Pages/Count {}/Kids[{kids}]>>", pages.len()).into_bytes();
    let mut out = b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut at = vec![];
    for (n, o) in objs.iter().enumerate() {
        at.push(out.len());
        out.extend(format!("{} 0 obj\n", n + 1).bytes());
        out.extend(o);
        out.extend(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).bytes());
    for a in at {
        out.extend(format!("{a:010} 00000 n \n").bytes());
    }
    out.extend(format!("trailer<</Size {}/Root 1 0 R>>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).bytes());
    Ok(out)
}

/// What a carrier sent, turned upright and kept inside the paper.
pub fn picture(png: &[u8]) -> Result<Picture> {
    let mut d = png::Decoder::new(std::io::Cursor::new(png));
    d.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = d.read_info().context("The label isn't a picture that can be printed.")?;
    let (w, h) = (r.info().width as usize, r.info().height as usize);
    if w * h > 40_000_000 {
        bail!("The label is too big to print.");
    }
    let mut buf = vec![0; r.output_buffer_size().context("The label is too big to print.")?];
    let f = r.next_frame(&mut buf)?;
    let n = f.color_type.samples();
    let grey: Vec<u8> = buf[..f.buffer_size()]
        .chunks_exact(n)
        .map(|p| {
            let g = if n < 3 { u32::from(p[0]) } else { (u32::from(p[0]) * 299 + u32::from(p[1]) * 587 + u32::from(p[2]) * 114) / 1000 };
            // See-through means white paper.
            let a = if n % 2 == 0 { u32::from(p[n - 1]) } else { 255 };
            ((g * a + 255 * (255 - a)) / 255) as u8
        })
        .collect();
    if w <= h {
        return Ok(Picture { wide: w, high: h, grey });
    }
    let mut up = vec![255; w * h];
    for y in 0..h {
        for x in 0..w {
            up[x * h + (h - 1 - y)] = grey[y * w + x];
        }
    }
    Ok(Picture { wide: h, high: w, grey: up })
}

/// One picture on 4 x 6 in paper, as big as fits.
pub fn shipping(p: Picture) -> Vec<Op> {
    let (w, h) = SHIP;
    let k = (w / p.wide as f64).min(h / p.high as f64);
    let (pw, ph) = (p.wide as f64 * k, p.high as f64 * k);
    vec![Op::Picture((w - pw) / 2.0, (h - ph) / 2.0, pw, ph, Rc::new(p))]
}

/// Looks like a shipping label from across the room, and says plainly that it isn't one.
pub fn practice(o: &Order) -> Vec<Op> {
    let mut ops = vec![];
    let (w, h) = SHIP;
    let rule = |y: f64| Op::Dot(14.0, y, w - 28.0, 1.5);
    let text = |ops: &mut Vec<Op>, y: f64, size: f64, f: Font, s: &str| ops.push(Op::Text(18.0, y, size, f, wrap(s, w - 36.0, size, f, 1).remove(0)));
    text(&mut ops, 46.0, 30.0, Font::Bold, "PRACTICE");
    text(&mut ops, 66.0, 13.0, Font::Plain, "Not postage. Don't put it on a box.");
    ops.push(rule(80.0));
    text(&mut ops, 104.0, 10.0, Font::Plain, "SHIP TO");
    let town = format!("{}, {} {}", o.to.city, o.to.state, o.to.zip);
    let mut y = 126.0;
    for l in [&o.to.name, &o.to.company, &o.to.street1, &o.to.street2, &town].into_iter().filter(|l| !l.is_empty()) {
        text(&mut ops, y, 16.0, Font::Bold, l);
        y += 21.0;
    }
    ops.push(rule(238.0));
    text(&mut ops, 262.0, 14.0, Font::Bold, &format!("Order {}", o.no));
    y = 282.0;
    for l in o.lines.iter().take(6) {
        let more = if l.options.is_empty() { String::new() } else { format!(", {}", l.options) };
        text(&mut ops, y, 11.5, Font::Plain, &format!("{} x {}{more}", l.count, l.name));
        y += 17.0;
    }
    text(&mut ops, h - 20.0, 9.0, Font::Plain, "Printed by OpenShip to try out your printer.");
    ops
}

/// What goes in the box, for the buyer.
pub fn slip(o: &Order) -> Vec<Op> {
    let (w, h) = SHIP;
    let mut ops = vec![];
    let mut y = 36.0;
    for l in wrap(&format!("Order {}", o.no), w - 36.0, 18.0, Font::Bold, 1) {
        ops.push(Op::Text(18.0, y, 18.0, Font::Bold, l));
    }
    y += 20.0;
    ops.push(Op::Text(18.0, y, 11.0, Font::Plain, wrap(&format!("For {}", o.to.name), w - 36.0, 11.0, Font::Plain, 1).remove(0)));
    y += 14.0;
    ops.push(Op::Dot(18.0, y, w - 36.0, 1.0));
    for (n, l) in o.lines.iter().enumerate() {
        if y > h - 60.0 {
            ops.push(Op::Text(18.0, y + 18.0, 10.0, Font::Plain, format!("And {} more.", o.lines.len() - n)));
            break;
        }
        y += 18.0;
        ops.push(Op::Text(18.0, y, 12.0, Font::Bold, l.count.to_string()));
        for (k, t) in wrap(&l.name, w - 76.0, 12.0, Font::Bold, 2).into_iter().enumerate() {
            y += if k > 0 { 14.0 } else { 0.0 };
            ops.push(Op::Text(50.0, y, 12.0, Font::Bold, t));
        }
        for t in wrap(&[l.options.as_str(), &number_of(l)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "), w - 76.0, 9.5, Font::Plain, 1).into_iter().filter(|t| !t.is_empty()) {
            y += 13.0;
            ops.push(Op::Text(50.0, y, 9.5, Font::Plain, t));
        }
        // Once for each part, also when two lines hold the same one.
        let mine = |item: i64| item != 0 && (l.item == item || l.inside.iter().any(|p| p.item == item)) && !o.lines[..n].iter().any(|b| b.item == item || b.inside.iter().any(|p| p.item == item));
        let nos: Vec<&str> = o.serials.iter().filter(|s| mine(s.item)).map(|s| s.no.as_str()).collect();
        for t in wrap(&format!("Serial no. {}", nos.join(", ")), w - 76.0, 9.5, Font::Plain, 3).into_iter().filter(|_| !nos.is_empty()) {
            y += 13.0;
            ops.push(Op::Text(50.0, y, 9.5, Font::Plain, t));
        }
    }
    ops
}

/// Everything that these orders need, shelf by shelf, on as many pages as it takes.
pub fn picks(orders: &[Order]) -> Vec<Vec<Op>> {
    let (w, h) = SHIP;
    let mut all: Vec<Line> = vec![];
    // A kit is picked as its parts.
    let parts = |l: &Line| -> Vec<Line> {
        if l.inside.is_empty() {
            return vec![l.clone()];
        }
        l.inside.iter().map(|i| Line { name: i.name.clone(), part_no: i.part_no.clone(), place: i.place.clone(), item: i.item, count: i.count * l.count, ..Default::default() }).collect()
    };
    for l in orders.iter().flat_map(|o| &o.lines).flat_map(parts) {
        match all.iter_mut().find(|x| if l.item != 0 { x.item == l.item } else { x.item == 0 && (&x.sku, &x.name, &x.options) == (&l.sku, &l.name, &l.options) }) {
            Some(x) => x.count += l.count,
            None => all.push(l.clone()),
        }
    }
    all.sort_by_cached_key(|l| (l.place.is_empty(), shelf_key(&l.place), l.name.to_lowercase()));
    let (mut pages, mut ops, mut y, mut place) = (vec![], vec![], h, None::<String>);
    for l in &all {
        let names = wrap(&l.name, w - 100.0, 12.0, Font::Bold, 2);
        let new_place = place.as_deref() != Some(&l.place);
        let tall = 16.0 * names.len() as f64 + 16.0 + if new_place { 24.0 } else { 0.0 };
        if y + tall > h - 20.0 {
            if !ops.is_empty() {
                pages.push(std::mem::take(&mut ops));
            }
            ops.push(Op::Text(18.0, 34.0, 18.0, Font::Bold, "Pick list".into()));
            ops.push(Op::Text(120.0, 34.0, 11.0, Font::Plain, format!("{} orders, page {}", orders.len(), pages.len() + 1)));
            (y, place) = (44.0, None);
        }
        if place.as_deref() != Some(&l.place) {
            y += 22.0;
            ops.push(Op::Text(18.0, y, 11.0, Font::Plain, if l.place.is_empty() { "No place yet".into() } else { wrap(&l.place, w - 36.0, 11.0, Font::Plain, 1).remove(0) }));
            ops.push(Op::Dot(18.0, y + 4.0, w - 36.0, 1.0));
            y += 4.0;
            place = Some(l.place.clone());
        }
        y += 16.0;
        ops.push(Op::Text(18.0, y, 14.0, Font::Bold, l.count.to_string()));
        for (k, t) in names.into_iter().enumerate() {
            y += if k > 0 { 14.0 } else { 0.0 };
            ops.push(Op::Text(56.0, y, 12.0, Font::Bold, t));
        }
        // A box to tick.
        for (x, dy, dw, dh) in [(0.0, 0.0, 12.0, 1.0), (0.0, 11.0, 12.0, 1.0), (0.0, 0.0, 1.0, 12.0), (11.0, 0.0, 1.0, 12.0)] {
            ops.push(Op::Dot(w - 30.0 + x, y - 10.0 + dy, dw, dh));
        }
        let small: Vec<&str> = [l.options.as_str(), if l.part_no.is_empty() { &l.sku } else { &l.part_no }].into_iter().filter(|s| !s.is_empty()).collect();
        if !small.is_empty() {
            y += 13.0;
            ops.push(Op::Text(56.0, y, 9.5, Font::Plain, wrap(&small.join(", "), w - 100.0, 9.5, Font::Plain, 1).remove(0)));
        }
    }
    if !ops.is_empty() {
        pages.push(ops);
    }
    pages
}

/// So that shelf 2 comes before shelf 10.
fn shelf_key(place: &str) -> Vec<(u64, String)> {
    let mut out = vec![];
    let (mut num, mut word) = (String::new(), String::new());
    for c in place.to_lowercase().chars() {
        if c.is_ascii_digit() {
            if !word.is_empty() {
                out.push((u64::MAX, std::mem::take(&mut word)));
            }
            num.push(c);
        } else {
            if !num.is_empty() {
                out.push((num.parse().unwrap_or(0), String::new()));
                num.clear();
            }
            word.push(c);
        }
    }
    if !num.is_empty() {
        out.push((num.parse().unwrap_or(0), String::new()));
    }
    if !word.is_empty() {
        out.push((u64::MAX, word));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, pn: &str, place: &str) -> Item {
        Item { no: "WH-1004".into(), name: name.into(), part_no: pn.into(), place: place.into(), ..Default::default() }
    }

    #[test]
    fn everything_stays_on_the_label() {
        let long = "Extraordinarily long name of a thing with (parentheses) and more ".repeat(3);
        for i in [item("Switch", "7L-2204-A", "Garage, workbench"), item(&long, &"X9-".repeat(14), &long), item("Ünïcode 漢字", "", ""), item(&"W".repeat(60), "1", &"M".repeat(90))] {
            for size in [Size::Small, Size::Sheet] {
                let (w, h) = LABEL(size);
                for o in layout(&i, w, h).unwrap() {
                    let (x, y, r, b) = match o {
                        Op::Dot(x, y, a, c) => (x, y, x + a, y + c),
                        Op::Text(x, y, s, f, t) => (x, y - s, x + width(&t, s, f), y + s * 0.22),
                        Op::Picture(..) => panic!(),
                    };
                    assert!(x >= 6.0 && y >= 2.0 && r <= w - 6.0 && b <= h - 2.0, "{x} {y} {r} {b} on {w}x{h}");
                }
            }
        }
    }

    #[test]
    fn a_part_number_is_never_cut() {
        for pn in ["7L-2204-A", "ABCDEFGHIJKLMNOPQRSTUVWX", "0123456789012345678901234567890123456789"] {
            let got: String = layout(&item("Name", pn, "Garage"), 162.0, 90.0).unwrap().iter().filter_map(|o| match o {
                Op::Text(.., Font::Mono, t) => Some(t.as_str()),
                _ => None,
            }).collect();
            assert_eq!(got, pn);
        }
    }

    #[test]
    fn sheets_start_where_asked() {
        let v = [(item("a", "", ""), 4)];
        let p = pages(&v, Size::Sheet, 29).2;
        assert_eq!(p.iter().map(Vec::len).collect::<Vec<_>>(), [2, 2]);
        assert_eq!((p[0][0].0, p[0][0].1), (211.5, 684.0));
        assert_eq!((p[1][0].0, p[1][0].1), (13.5, 36.0));
        assert_eq!(pages(&v, Size::Small, 1).2.len(), 4);
    }

    #[test]
    fn a_carriers_label_comes_out_upright() {
        // Two dots wide and one high, black then white, see-through at the end.
        let mut b = vec![];
        let mut e = png::Encoder::new(&mut b, 3, 1);
        e.set_color(png::ColorType::Rgba);
        e.write_header().unwrap().write_image_data(&[0, 0, 0, 255, 255, 255, 255, 255, 0, 0, 0, 0]).unwrap();
        let p = picture(&b).unwrap();
        assert_eq!((p.wide, p.high, p.grey.clone()), (1, 3, vec![0, 255, 255]));
        let ops = shipping(p);
        assert!(matches!(ops[0], Op::Picture(x, y, w, h, _) if (x, y, w, h) == (72.0, 0.0, 144.0, 432.0)));
        let f = pdf_of(SHIP, &[ops]).unwrap();
        assert!(String::from_utf8_lossy(&f).contains("/MediaBox[0 0 288 432]"));
        assert!(picture(b"nonsense").is_err());
    }

    #[test]
    fn slips_and_practice_labels_stay_on_the_paper() {
        let mut o = Order { no: "112-3456789-1234567".into(), ..Default::default() };
        o.to = crate::orders::Address { name: "W".repeat(60), street1: "M".repeat(80), city: "x".repeat(50), ..Default::default() };
        o.lines = (0..40).map(|_| crate::orders::Line { name: "Extraordinarily long name of a thing, and more ".repeat(3), count: 100, options: "Blue".into(), ..Default::default() }).collect();
        let many = picks(&vec![o.clone(); 3]);
        assert_eq!(many.len(), 1);
        let mut every = o.clone();
        for (n, l) in every.lines.iter_mut().enumerate() {
            (l.sku, l.place) = (format!("S{n}"), format!("Aisle {}, bin {n}", 40 - n));
        }
        let long = picks(&[every]);
        assert!(long.len() > 3);
        assert!(long[0].iter().any(|op| matches!(op, Op::Text(.., t) if t.starts_with("Aisle 1,"))) && !long[0].iter().any(|op| matches!(op, Op::Text(.., t) if t.starts_with("Aisle 10,"))));
        for ops in [practice(&o), slip(&o)].into_iter().chain(many).chain(long) {
            for op in ops {
                if let Op::Text(x, y, s, f, t) = op {
                    assert!(x + width(&t, s, f) <= SHIP.0 - 10.0 && y > s && y < SHIP.1 - 8.0, "{t} at {x} {y}");
                }
            }
        }
    }
}
