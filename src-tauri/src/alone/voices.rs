//! A phone that runs the shop by itself has one voice: its own. See voice.rs beside this file.
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const FIRST: [(&str, i32); 0] = [];
pub const MORE: [(&str, i32); 0] = [];
pub const WOMEN: [&str; 0] = [];
pub const SAMPLE: &str = "Group 2 of 5. Three orders, all the same. In each box, one dryer drum belt.";

pub fn known(_: &str) -> String {
    "own".into()
}
pub fn local(_: &str) -> bool {
    true
}

#[allow(dead_code)]
#[derive(Clone, PartialEq, Debug)]
pub struct Tone {
    pub voice: String,
    pub speed: f32,
    pub model: String,
}
impl Tone {
    pub fn new(_: &str, speed: f32, _: &str, _: &str) -> Tone {
        Tone { voice: "own".into(), speed, model: String::new() }
    }
}

pub struct Places {
    pub files: PathBuf,
}
impl Places {
    pub fn of(dir: &Path) -> Places {
        Places { files: crate::voice::home(dir) }
    }
}

/// Nothing leaves the phone, so nothing has to be held back.
pub struct Secrets;
impl Secrets {
    pub fn new(_: &[String], _: &[String], _: &[String]) -> Secrets {
        Secrets
    }
    pub fn with(self, _: Vec<String>) -> Secrets {
        self
    }
}

pub struct Booth;
impl Booth {
    pub fn fetch(&self, _: Vec<String>, _: &Tone) -> Result<Option<Duration>> {
        Ok(None)
    }
    pub fn forget(&self, _: &str) {}
    pub fn take(&self, _: &str, _: &Tone, _: &[f32]) -> bool {
        false
    }
}
pub fn clear_said(_: &Places, _: &str) {}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct One {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub about: String,
    #[serde(default)]
    pub who: String,
}
pub fn filed(_: &Places) -> Vec<One> {
    vec![]
}
pub fn drop_file(_: &Places, _: &str) -> Result<()> {
    Ok(())
}
pub fn add(_: &Places, _: &Path, _: impl Fn(&Path) -> Result<()>) -> Result<One> {
    bail!("Voices from files need a PC.")
}
pub fn try_apart(_: &Path) -> Result<()> {
    Ok(())
}
