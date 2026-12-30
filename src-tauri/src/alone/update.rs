//! The Android app looks for its own new versions (Updates.java), and this comes with it.
use anyhow::{bail, Result};
use std::path::Path;

pub const REPO: &str = match option_env!("GITHUB_REPOSITORY") {
    Some(r) => r,
    None => "FerraroGage/openship",
};
#[derive(Clone, Debug)]
pub struct Ready {
    pub version: String,
}
pub fn fetch(_: &Path, _: &str) -> Result<Option<Ready>> {
    Ok(None)
}
pub fn install(_: &Ready, _: bool) -> Result<()> {
    bail!("The app does this by itself.")
}
