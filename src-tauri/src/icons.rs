//! The stores' own icons, each from its own website, so that nothing of theirs is built into the app.

use crate::photos;
use crate::web::{fetch, host, https, join};
use anyhow::{Context, Result};
use image::{DynamicImage, ImageFormat};
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

const SITES: [(&str, &str); 14] = [("usps", "www.usps.com"), ("shopify", "www.shopify.com"), ("ebay", "www.ebay.com"), ("walmart", "www.walmart.com"), ("amazon", "www.amazon.com"), ("etsy", "www.etsy.com"), ("shippo", "goshippo.com"), ("wix", "www.wix.com"), ("godaddy", "www.godaddy.com"), ("woo", "woocommerce.com"), ("squarespace", "www.squarespace.com"), ("bigcommerce", "www.bigcommerce.com"), ("magento", "business.adobe.com"), ("youtube", "www.youtube.com")];
const DAY: Duration = Duration::from_secs(24 * 3600);

/// One look at a time for each of them.
static BUSY: [Mutex<()>; SITES.len()] = [const { Mutex::new(()) }; SITES.len()];

/// The part of a host's name that one owner has. All of these end in .com and the like.
fn owner(url: &str) -> Option<String> {
    let h = https(url)?;
    let p: Vec<&str> = h.rsplit('.').take(2).collect();
    (p.len() == 2).then(|| format!("{}.{}", p[1], p[0]))
}

/// Never past the owner of the address that it started from.
fn get(url: &str) -> Result<(String, Vec<u8>)> {
    let own = owner(url);
    fetch(url, 3_000_000, &|next| own.is_some() && owner(next) == own)
}

fn picture(url: &str) -> Result<DynamicImage> {
    let p = photos::read(&get(url)?.1, 180, &[ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::WebP, ImageFormat::Ico])?;
    if p.width() < 16 || p.height() < 16 {
        anyhow::bail!("That icon is too small.");
    }
    Ok(p)
}

/// The words inside a tag, such as rel="icon".
fn inside(tag: &str, name: &str) -> Option<String> {
    let low = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(n) = low[from..].find(name) {
        let at = from + n;
        from = at + name.len();
        let rest = tag[from..].trim_start();
        // Whole words only, so that data-href isn't href.
        if !low[..at].ends_with(|c: char| c.is_ascii_whitespace() || c == '"' || c == '\'') || !rest.starts_with('=') {
            continue;
        }
        let v = rest[1..].trim_start();
        let v = match v.chars().next()? {
            q @ ('"' | '\'') => v[1..].split(q).next()?,
            _ => v.split([' ', '\t', '\n', '\r', '>']).next()?,
        };
        return Some(v.replace("&amp;", "&"));
    }
    None
}

/// The icons that a page names, the best first: made for a phone's home screen, then the biggest.
fn named(page: &str, html: &str) -> Vec<String> {
    let low = html.to_ascii_lowercase();
    let mut out: Vec<(i64, String)> = vec![];
    for (at, _) in low.match_indices("<link") {
        let tag = &html[at..at + low[at..].find('>').unwrap_or(0)];
        let rel = inside(tag, "rel").unwrap_or_default().to_ascii_lowercase();
        let rel: Vec<&str> = rel.split_ascii_whitespace().collect();
        let phone = rel.iter().any(|r| r.starts_with("apple-touch-icon"));
        if !phone && !rel.contains(&"icon") {
            continue;
        }
        let Some(url) = inside(tag, "href").and_then(|h| join(page, &h)) else { continue };
        // A drawing in SVG isn't something this can read.
        if url.split('?').next().unwrap_or("").ends_with(".svg") || inside(tag, "type").is_some_and(|t| t.contains("svg")) {
            continue;
        }
        let size = inside(tag, "sizes").and_then(|s| s.split(['x', 'X', ' ']).next()?.parse::<i64>().ok()).unwrap_or(0);
        out.push((size.min(512) + if phone { 1000 } else { 0 }, url));
    }
    out.sort_by_key(|o| -o.0);
    out.into_iter().map(|o| o.1).collect()
}

/// Where it was found, and the icon.
pub fn look(store: &str) -> Result<(String, DynamicImage)> {
    let site = SITES.iter().find(|s| s.0 == store).context("No such store.")?.1;
    let base = host(&format!("icons/{store}"), &format!("https://{site}"));
    let mut last = None;
    let mut tried = |url: String| match picture(&url) {
        Ok(p) => Some((url, p)),
        Err(e) => {
            last = Some(e);
            None
        }
    };
    if let Some(f) = tried(format!("{base}/apple-touch-icon.png")) {
        return Ok(f);
    }
    // YouTube doesn't want programs to read its pages, and its icon is in the usual place anyway.
    if let Ok((page, html)) = if store == "youtube" { Err(anyhow::anyhow!("Not read.")) } else { get(&format!("{base}/")) } {
        if let Some(f) = named(&page, &String::from_utf8_lossy(&html)).into_iter().take(5).find_map(&mut tried) {
            return Ok(f);
        }
    }
    if let Some(f) = tried(format!("{base}/favicon.ico")) {
        return Ok(f);
    }
    Err(last.context("It has no icon.")?)
}

/// The icon as a picture for the screen. It is kept for 30 days, and after a miss it waits a day.
pub fn icon(dir: &Path, store: &str) -> Option<String> {
    let n = SITES.iter().position(|s| s.0 == store)?;
    let _one = BUSY[n].lock().unwrap_or_else(|e| e.into_inner());
    let (file, miss) = (dir.join("icons").join(format!("{store}.png")), dir.join("icons").join(format!("{store}.none")));
    let newer = |f: &Path, than: Duration| std::fs::metadata(f).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().unwrap_or_default() < than);
    if !newer(&file, DAY * 30) && !newer(&miss, DAY) {
        let _ = std::fs::create_dir_all(dir.join("icons"));
        let got = look(store).and_then(|(_, p)| Ok(p.save_with_format(&file, ImageFormat::Png)?));
        let _ = if got.is_ok() { std::fs::remove_file(&miss) } else { std::fs::write(&miss, "") };
    }
    // An old one is better than none.
    use base64::Engine;
    Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(std::fs::read(&file).ok()?)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_icons_that_a_page_names() {
        let html = r#"<head><LINK rel="stylesheet" href="/a.css"><link rel="shortcut icon" href="/favicon.ico?a=1&amp;b=2"/><link data-href="no" sizes="32x32" rel=icon href=small.png>
            <link href='//cdn.other.com/t.png' rel='apple-touch-icon' sizes='180x180'><link rel="icon" type="image/svg+xml" href="/x.svg"><link rel="icon" sizes="192x192" href="https://cdn.other.com/big.png"><link rel="mask-icon" href="/m.png"><link rel="icon" href="data:image/png;base64,AA=="><link rel="icon""#;
        assert_eq!(named("https://www.a.com/us/", html), ["https://cdn.other.com/t.png", "https://cdn.other.com/big.png", "https://www.a.com/us/small.png", "https://www.a.com/favicon.ico?a=1&b=2"]);
        assert!(named("https://a.com", "").is_empty());
    }

    #[test]
    fn stays_with_the_owner() {
        assert_eq!(owner("https://www.ebay.com/x"), owner("https://ebay.com"));
        assert_ne!(owner("https://ebay.com.evil.com/"), owner("https://ebay.com"));
        assert_eq!(owner("http://www.ebay.com"), None);
    }

    #[test]
    fn a_kept_icon_and_a_miss_need_no_internet() {
        let t = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(t.path().join("icons")).unwrap();
        std::fs::write(t.path().join("icons/ebay.png"), "x").unwrap();
        std::fs::write(t.path().join("icons/etsy.none"), "").unwrap();
        assert_eq!(icon(t.path(), "ebay").unwrap(), "data:image/png;base64,eA==");
        assert_eq!(icon(t.path(), "etsy"), None);
        assert_eq!(icon(t.path(), "../x"), None);
    }

    #[test]
    fn reads_an_ico_file() {
        let mut b = std::io::Cursor::new(vec![]);
        DynamicImage::new_rgba8(32, 32).write_to(&mut b, ImageFormat::Ico).unwrap();
        assert_eq!(photos::read(b.get_ref(), 180, &[ImageFormat::Ico]).unwrap().width(), 32);
        assert!(photos::read(b.get_ref(), 180, &[ImageFormat::Png]).is_err());
    }
}
