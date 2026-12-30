//! Android has a print window of its own, with every printer the phone knows and "Save as PDF" in it.
use crate::alone;
use anyhow::Result;
use std::path::Path;

pub fn list() -> Vec<String> {
    vec!["This phone’s printers".into()]
}
pub fn print(pdf: &Path, _: (f64, f64), _: &str) -> Result<()> {
    alone::file(pdf, true)
}
