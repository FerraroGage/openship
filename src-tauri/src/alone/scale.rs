//! Scales need a USB port. On a phone the weight is typed.
use crate::Out;

#[tauri::command(async)]
pub fn scale_now() -> Out<Option<f64>> {
    Ok(None)
}
