//! The computer's printers. Linux prints the PDF. On Windows the labels are drawn straight onto
//! the printer's paper, at their real size and with no print window in between.

use anyhow::{bail, Context, Result};

#[cfg(not(windows))]
mod system {
    use super::*;
    use crate::outside;
    use std::path::Path;

    /// The usual printer first.
    pub fn list() -> Vec<String> {
        let ask = |a: &str| outside("lpstat").env("LC_ALL", "C").arg(a).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
        let usual = ask("-d").rsplit_once(": ").map(|l| l.1.trim().to_string());
        let mut all: Vec<String> = ask("-e").lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
        all.sort_by_key(|p| Some(p) != usual.as_ref());
        all
    }

    /// `size` is in points.
    pub fn print(pdf: &Path, size: (f64, f64), printer: &str) -> Result<()> {
        let paper = if size.0 > 600.0 { "media=Letter".to_string() } else { format!("media=Custom.{}x{}", size.0, size.1) };
        let out = outside("lp")
            .args(["-d", printer, "-t", "OpenShip labels", "-o", &paper, "-o", "print-scaling=none", "--"])
            .arg(pdf)
            .output()
            .context("Couldn't reach the printer. Try Save as PDF.")?;
        if !out.status.success() {
            bail!("The printer said: {}", String::from_utf8_lossy(&out.stderr).trim());
        }
        Ok(())
    }
}

#[cfg(windows)]
mod system {
    use super::*;
    use crate::labels::{Font, Op};
    use windows::core::{w, HSTRING, PCWSTR, PWSTR};
    use windows::Win32::Foundation::{COLORREF, RECT};
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::Graphics::Printing::*;
    use windows::Win32::Storage::Xps::{AbortDoc, EndDoc, EndPage, StartDocW, StartPage, DOCINFOW};

    /// The usual printer first.
    pub fn list() -> Vec<String> {
        let (mut need, mut count) = (0, 0);
        let mut all: Vec<String> = unsafe {
            let which = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
            let _ = EnumPrintersW(which, None, 4, None, &mut need, &mut count);
            // Made of u64 so that the records at its start are aligned.
            let mut room = vec![0u64; (need as usize).div_ceil(8)];
            let bytes = std::slice::from_raw_parts_mut(room.as_mut_ptr().cast::<u8>(), room.len() * 8);
            if need == 0 || EnumPrintersW(which, None, 4, Some(bytes), &mut need, &mut count).is_err() {
                return vec![];
            }
            std::slice::from_raw_parts(room.as_ptr().cast::<PRINTER_INFO_4W>(), count as usize)
                .iter()
                .filter_map(|p| p.pPrinterName.to_string().ok())
                .collect()
        };
        let mut name = [0u16; 512];
        let mut len = name.len() as u32;
        let usual = unsafe { GetDefaultPrinterW(Some(PWSTR(name.as_mut_ptr())), &mut len) }.as_bool().then(|| String::from_utf16_lossy(&name[..(len as usize).saturating_sub(1)]));
        all.sort_by_key(|p| (Some(p) != usual.as_ref(), p.to_lowercase()));
        all
    }

    /// The printer, opened with one kind of paper in mind.
    struct Paper {
        dc: HDC,
        dpi: (f64, f64),
        /// The whole sheet in inches, and how far in from its corner the printer can start.
        sheet: (f64, f64),
        edge: (i32, i32),
    }
    impl Drop for Paper {
        fn drop(&mut self) {
            unsafe {
                let _ = DeleteDC(self.dc);
            }
        }
    }

    /// The printer's own settings, asking for another paper if one is given (in tenths of a millimetre).
    fn settings(name: &HSTRING, paper: Option<(i16, i16)>) -> Option<Vec<u64>> {
        unsafe {
            let mut h = PRINTER_HANDLE::default();
            OpenPrinterW(name, &mut h, None).ok()?;
            let get = |out: Option<*mut DEVMODEW>, put: Option<*const DEVMODEW>, mode: u32| DocumentPropertiesW(None, h, name, out, put, mode);
            let size = get(None, None, 0);
            let mut room = vec![0u64; (size.max(0) as usize).div_ceil(8)];
            let d = room.as_mut_ptr().cast::<DEVMODEW>();
            let mut ok = size > 0 && get(Some(d), None, DM_OUT_BUFFER.0) >= 0;
            if let (true, Some((x, y))) = (ok, paper) {
                let p = &mut (*d).Anonymous1.Anonymous1;
                (p.dmOrientation, p.dmPaperSize, p.dmPaperWidth, p.dmPaperLength) = (DMORIENT_PORTRAIT as i16, DMPAPER_USER as i16, x, y);
                (*d).dmFields |= DM_ORIENTATION | DM_PAPERSIZE | DM_PAPERWIDTH | DM_PAPERLENGTH;
                ok = get(Some(d), Some(d), DM_IN_BUFFER.0 | DM_OUT_BUFFER.0) >= 0;
            }
            let _ = ClosePrinter(h);
            ok.then_some(room)
        }
    }

    fn open(name: &HSTRING, paper: Option<(i16, i16)>) -> Option<Paper> {
        let set = settings(name, paper)?;
        unsafe {
            let dc = CreateDCW(w!("WINSPOOL"), name, PCWSTR::null(), Some(set.as_ptr().cast()));
            if dc.is_invalid() {
                return None;
            }
            let ask = |i| GetDeviceCaps(Some(dc), i);
            let dpi = (f64::from(ask(LOGPIXELSX).max(1)), f64::from(ask(LOGPIXELSY).max(1)));
            Some(Paper {
                dc,
                dpi,
                sheet: (f64::from(ask(PHYSICALWIDTH)) / dpi.0, f64::from(ask(PHYSICALHEIGHT)) / dpi.1),
                edge: (ask(PHYSICALOFFSETX), ask(PHYSICALOFFSETY)),
            })
        }
    }

    /// `size` is in points.
    pub fn print(pages: &[Vec<Op>], size: (f64, f64), printer: &str) -> Result<()> {
        let name = HSTRING::from(printer);
        let (wide, tall) = (size.0 / 72.0, size.1 / 72.0);
        let tenths = ((wide * 254.0).round() as i16, (tall * 254.0).round() as i16);
        let near = |a: f64, b: f64| (a - b).abs() < 0.12;
        // The label's own paper if the printer takes it, or else whatever paper it is set to.
        let right = |p: &Paper| (near(p.sheet.0, wide) && near(p.sheet.1, tall)) || (near(p.sheet.0, tall) && near(p.sheet.1, wide));
        let paper = open(&name, Some(tenths)).filter(|p| right(p)).or_else(|| open(&name, None));
        let paper = paper.with_context(|| format!("{printer} isn't answering. Check that it's on and connected."))?;
        // A roll that feeds the short side first needs the label turned.
        let turn = near(paper.sheet.0, tall) && near(paper.sheet.1, wide) && !near(wide, tall);
        if !turn && (paper.sheet.0 < wide - 0.12 || paper.sheet.1 < tall - 0.12) {
            let label = match size.0 as i32 {
                162 => "2¼ × 1¼ in",
                288 => "4 × 6 in",
                _ => "Letter",
            };
            bail!("The paper in {printer} is too small. In its Windows settings, set the paper to {label}.");
        }
        let title = HSTRING::from("OpenShip labels");
        let doc = DOCINFOW { cbSize: size_of::<DOCINFOW>() as i32, lpszDocName: PCWSTR(title.as_ptr()), ..Default::default() };
        unsafe {
            if StartDocW(paper.dc, &doc) <= 0 {
                bail!("{printer} didn't take the labels. Try Save as PDF and print that.");
            }
            for page in pages {
                if StartPage(paper.dc) <= 0 || !draw(&paper, page, turn) || EndPage(paper.dc) <= 0 {
                    AbortDoc(paper.dc);
                    bail!("{printer} stopped partway. Check it and try again.");
                }
            }
            if EndDoc(paper.dc) <= 0 {
                bail!("{printer} stopped partway. Check it and try again.");
            }
        }
        Ok(())
    }

    unsafe fn draw(p: &Paper, ops: &[Op], turn: bool) -> bool {
        let dc = p.dc;
        // Dots for each point, across the label and down it.
        let (x, y) = if turn { (p.dpi.1 / 72.0, p.dpi.0 / 72.0) } else { (p.dpi.0 / 72.0, p.dpi.1 / 72.0) };
        let (ex, ey) = (-p.edge.0 as f32, -p.edge.1 as f32);
        let place = if turn {
            XFORM { eM11: 0.0, eM12: 1.0, eM21: -1.0, eM22: 0.0, eDx: (p.sheet.0 * p.dpi.0) as f32 + ex, eDy: ey }
        } else {
            XFORM { eM11: 1.0, eM12: 0.0, eM21: 0.0, eM22: 1.0, eDx: ex, eDy: ey }
        };
        if SetGraphicsMode(dc, GM_ADVANCED) == 0 || !SetWorldTransform(dc, &place).as_bool() {
            return false;
        }
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, COLORREF(0));
        SetTextAlign(dc, TA_BASELINE | TA_LEFT);
        let black = HBRUSH(GetStockObject(BLACK_BRUSH).0);
        for o in ops {
            match o {
                Op::Dot(a, b, w, h) => {
                    // Both edges are rounded, so that neighbours meet without a gap.
                    let at = |v: f64, k: f64| (v * k).round() as i32;
                    let r = RECT { left: at(*a, x), top: at(*b, y), right: at(a + w, x), bottom: at(b + h, y) };
                    FillRect(dc, &r, black);
                }
                Op::Picture(a, b, w, h, pic) => {
                    // Windows can't stretch a picture while the paper is turned, so the picture is turned here instead.
                    let at = |v: f64, k: f64| (v * k).round() as i32;
                    let (wide, high, grey, r) = if turn {
                        let mut g = vec![255u8; pic.grey.len()];
                        for (n, v) in pic.grey.iter().enumerate() {
                            g[n % pic.wide * pic.high + pic.high - 1 - n / pic.wide] = *v;
                        }
                        let _ = SetWorldTransform(dc, &XFORM { eM11: 1.0, eM12: 0.0, eM21: 0.0, eM22: 1.0, eDx: ex, eDy: ey });
                        (pic.high, pic.wide, g, (at(p.sheet.0 * 72.0 - b - h, y), at(*a, x), at(*h, y), at(*w, x)))
                    } else {
                        (pic.wide, pic.high, pic.grey.clone(), (at(*a, x), at(*b, y), at(*w, x), at(*h, y)))
                    };
                    // Each row has to end on a multiple of four bytes.
                    let step = wide.div_ceil(4) * 4;
                    let mut rows = vec![255u8; step * high];
                    for (to, from) in rows.chunks_exact_mut(step).zip(grey.chunks_exact(wide)) {
                        to[..wide].copy_from_slice(from);
                    }
                    #[repr(C)]
                    struct Info(BITMAPINFOHEADER, [RGBQUAD; 256]);
                    let head = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: wide as i32, biHeight: -(high as i32), biPlanes: 1, biBitCount: 8, ..Default::default() };
                    let info = Info(head, std::array::from_fn(|n| RGBQUAD { rgbBlue: n as u8, rgbGreen: n as u8, rgbRed: n as u8, rgbReserved: 0 }));
                    SetStretchBltMode(dc, HALFTONE);
                    let done = StretchDIBits(dc, r.0, r.1, r.2, r.3, 0, 0, wide as i32, high as i32, Some(rows.as_ptr().cast()), std::ptr::from_ref(&info).cast(), DIB_RGB_COLORS, SRCCOPY);
                    let _ = SetWorldTransform(dc, &place);
                    if done <= 0 {
                        return false;
                    }
                }
                Op::Text(a, b, s, f, t) => {
                    let (face, weight) = match f {
                        Font::Bold => (w!("Arial"), 700),
                        Font::Plain => (w!("Arial"), 400),
                        Font::Mono => (w!("Courier New"), 700),
                    };
                    let font = CreateFontW(-(s * y).round() as i32, 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_TT_PRECIS, CLIP_DEFAULT_PRECIS, DEFAULT_QUALITY, 0, face);
                    let old = SelectObject(dc, font.into());
                    let words: Vec<u16> = t.encode_utf16().collect();
                    let _ = TextOutW(dc, (a * x).round() as i32, (b * y).round() as i32, &words);
                    SelectObject(dc, old);
                    let _ = DeleteObject(font.into());
                }
            }
        }
        true
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::{db::Item, labels, labels::Size};

        /// Draws on a picture the size of the paper, and gives back which spots are black.
        fn picture(sheet: (f64, f64), dpi: f64, edge: (i32, i32), ops: &[Op], turn: bool) -> impl Fn(f64, f64) -> bool {
            let (w, h) = ((sheet.0 * dpi) as i32, (sheet.1 * dpi) as i32);
            unsafe {
                let dc = CreateCompatibleDC(None);
                let mut info = BITMAPINFO::default();
                info.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() };
                let mut dots = std::ptr::null_mut();
                let map = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut dots, None, 0).unwrap();
                SelectObject(dc, map.into());
                let _ = PatBlt(dc, 0, 0, w, h, WHITENESS);
                let p = Paper { dc, dpi: (dpi, dpi), sheet, edge };
                assert!(draw(&p, ops, turn));
                let _ = GdiFlush();
                let all = std::slice::from_raw_parts(dots.cast::<u32>(), (w * h) as usize).to_vec();
                let _ = DeleteObject(map.into());
                // In points, from the corner of the paper.
                move |x: f64, y: f64| {
                    let (x, y) = ((x * dpi / 72.0) as i32 - edge.0, (y * dpi / 72.0) as i32 - edge.1);
                    x >= 0 && y >= 0 && x < w && y < h && all[(y * w + x) as usize] & 0xff < 128
                }
            }
        }

        #[test]
        fn draws_upright_and_turned() {
            let i = Item { no: "WH-1004".into(), name: "Headlight switch".into(), part_no: "7L-2204-A".into(), place: "Garage".into(), ..Default::default() };
            let ops = labels::drawn(&[(i, 1)], Size::Small, 1).unwrap().remove(0);
            let up = picture((2.25, 1.25), 203.0, (0, 0), &ops, false);
            let inset = picture((2.25, 1.25), 203.0, (12, 8), &ops, false);
            let turned = picture((1.25, 2.25), 203.0, (0, 0), &ops, true);
            let mut dots = 0;
            for o in &ops {
                match o {
                    Op::Dot(x, y, w, h) => {
                        let (x, y) = (x + w / 2.0, y + h / 2.0);
                        assert!(up(x, y) && inset(x, y) && turned(90.0 - y, x), "no dot at {x} {y}");
                        dots += 1;
                    }
                    Op::Text(x, y, s, _, t) => {
                        // Letters stand on their line and start where they should, whichever way the paper runs.
                        let ink = |f: &dyn Fn(f64, f64) -> bool| (0..400).filter(|n| f(x + f64::from(n % 40) * 0.4, y - f64::from(n / 40) * s * 0.07)).count();
                        assert!(ink(&up) > 5 && ink(&inset) > 5 && ink(&|a, b| turned(90.0 - b, a)) > 5, "no words for {t}");
                    }
                    Op::Picture(..) => panic!(),
                }
            }
            assert!(dots > 100);
            // A carrier's label: a black corner at the top left, whichever way the paper runs.
            let mut grey = vec![255; 100 * 150];
            for y in 0..30 {
                grey[y * 100..y * 100 + 20].fill(0);
            }
            let ops = labels::shipping(labels::Picture { wide: 100, high: 150, grey });
            let up = picture((4.0, 6.0), 203.0, (0, 0), &ops, false);
            let turned = picture((6.0, 4.0), 203.0, (0, 0), &ops, true);
            for (x, y, black) in [(20.0, 20.0, true), (50.0, 80.0, true), (70.0, 20.0, false), (20.0, 100.0, false), (280.0, 420.0, false)] {
                assert!(up(x, y) == black && turned(432.0 - y, x) == black, "{x} {y}");
            }
        }
        #[test]
        fn leaves_the_edges_white() {
            let ops = labels::drawn(&[(Item { no: "WH-1004".into(), name: "a".into(), ..Default::default() }, 1)], Size::Small, 1).unwrap().remove(0);
            let up = picture((2.25, 1.25), 203.0, (0, 0), &ops, false);
            let turned = picture((1.25, 2.25), 203.0, (0, 0), &ops, true);
            assert!(!up(161.0, 1.0) && !up(1.0, 89.0) && !turned(1.0, 1.0));
        }
    }
}

pub use system::*;
