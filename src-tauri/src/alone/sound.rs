//! The phone picks its microphone and its speaker itself, so there is nothing to list or to keep open here.
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Default, Serialize)]
pub struct Dev {
    pub id: String,
    pub name: String,
    pub usual: bool,
    pub own: bool,
    pub call: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Shown {
    pub id: String,
    pub name: String,
    pub woe: String,
    pub blocked: bool,
}
pub struct Want;
impl Want {
    pub fn of(_: &HashMap<String, String>) -> Want {
        Want
    }
}
pub const KEYS: &[&str] = &[];
type All = (Vec<Dev>, Vec<Dev>);
pub fn now(_: Duration) -> Arc<All> {
    Arc::default()
}

/// Nothing here has levels to show, or several microphones to pick the best from.
pub const RATE: i32 = 48000;
#[derive(Clone, Debug, Serialize)]
pub struct Bar;
pub fn bars(_: bool, _: impl FnMut() -> bool, _: impl FnMut(&[Bar])) {}
#[derive(Clone, Debug, Serialize)]
pub struct Ear {
    pub id: String,
    pub points: f32,
    pub voice: f32,
}
#[derive(Clone, Debug, Default, Serialize)]
pub struct Found {
    pub best: Option<Dev>,
    pub why: String,
    pub blocked: bool,
    pub all: Vec<Ear>,
}
pub fn search(_: &std::path::Path, _: Duration, _: impl FnMut(&[Bar])) -> Found {
    Found::default()
}
pub fn beep(_: &Want, _: &[f32]) -> anyhow::Result<()> {
    crate::alone::tell("own-chime", serde_json::Value::Null);
    Ok(())
}
