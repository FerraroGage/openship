//! A phone has one screen.
use crate::Out;
use serde_json::{json, Value};
use tauri::AppHandle;

pub fn changed(_: &AppHandle) {}
#[tauri::command(async)]
pub fn screens_now() -> Value {
    json!({ "monitors": [], "open": [], "conf": "[]" })
}
#[tauri::command(async)]
pub fn screen_open(_id: Option<u32>, _on: bool) -> Out<Vec<u32>> {
    Ok(vec![])
}
#[tauri::command(async)]
pub fn screens_point() -> Out<()> {
    Ok(())
}

/// A phone has no screens of its own on the wall.
#[tauri::command(async)]
pub fn orders_left() -> Out<serde_json::Value> {
    Ok(serde_json::json!({ "orders": 0, "stores": [] }))
}

#[tauri::command(async)]
pub fn screen_edit() -> Out<()> {
    Ok(())
}
