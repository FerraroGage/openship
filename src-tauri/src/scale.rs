//! Reads a USB scale. Nearly all of them (DYMO, Stamps.com, Mettler Toledo, Fairbanks and the plain ones) speak the
//! same few bytes, which the USB standard sets out for scales, and need no driver of their own.
//! Nothing runs here by itself: a page with a box for the weight asks now and then, and that's all it costs.

use crate::Out;
use serde::Serialize;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Weight {
    /// Nothing on it is 0. Less than nothing is too.
    pub ounces: f64,
    /// It has stopped moving, so this can be used.
    pub steady: bool,
    /// There is more on it than it can weigh, or it needs to be set to 0 again.
    pub upset: bool,
}

/// One report of a scale: 3, how it is, the unit, the power of ten, and the number itself.
fn read(b: &[u8]) -> Option<Weight> {
    let &[3, state, unit, power, lo, hi, ..] = b else { return None };
    let ounces = match unit {
        2 => 1.0 / 28.349523125,
        3 => 1000.0 / 28.349523125,
        11 => 1.0,
        12 => 16.0,
        // An empty scale may not say.
        _ if lo == 0 && hi == 0 => 0.0,
        _ => return None,
    };
    let power = power as i8;
    if !(-6..=6).contains(&power) {
        return None;
    }
    let n = u16::from_le_bytes([lo, hi]) as f64 * 10f64.powi(power as i32) * ounces;
    Some(match state {
        2 | 5 => Weight { steady: true, ..Default::default() },
        3 => Weight { ounces: round(n), ..Default::default() },
        4 => Weight { ounces: round(n), steady: true, upset: false },
        1 | 6 | 7 | 8 => Weight { upset: true, ..Default::default() },
        _ => return None,
    })
}

fn round(n: f64) -> f64 {
    (n * 100.0).round() / 100.0
}

/// The one that was found, and when nothing was found the last time.
#[derive(Default)]
struct Found {
    scale: Option<hidapi::HidDevice>,
    api: Option<hidapi::HidApi>,
    none: Option<Instant>,
}

static FOUND: Mutex<Option<Found>> = Mutex::new(None);

/// What the USB standard calls a scale.
const SCALE: u16 = 0x8d;

impl Found {
    fn look(&mut self) {
        if self.scale.is_some() || self.none.is_some_and(|t| t.elapsed() < Duration::from_secs(4)) {
            return;
        }
        let api = match self.api.take() {
            Some(mut a) => a.refresh_devices().map(|()| a),
            None => hidapi::HidApi::new(),
        };
        if let Ok(a) = api {
            self.scale = a.device_list().filter(|d| d.usage_page() == SCALE).find_map(|d| d.open_device(&a).ok());
            self.api = Some(a);
        }
        self.none = self.scale.is_none().then(Instant::now);
    }

    fn now(&mut self) -> Option<Weight> {
        self.look();
        let d = self.scale.as_ref()?;
        let (mut b, mut last) = ([0u8; 16], None);
        // The oldest report comes first, so go on until there are no more waiting.
        for wait in std::iter::once(400).chain(std::iter::repeat_n(0, 64)) {
            match d.read_timeout(&mut b, wait) {
                Ok(0) => break,
                Ok(n) => last = read(&b[..n]).or(last),
                Err(_) => {
                    // Pulled out or switched off.
                    self.scale = None;
                    return None;
                }
            }
        }
        last
    }
}

/// What is on the scale. Nothing when there is none, or it is switched off.
#[tauri::command(async)]
pub fn scale_now() -> Out<Option<Weight>> {
    // Tests have no scale, so the bytes of one stand in a file.
    #[cfg(debug_assertions)]
    if let Some(f) = std::env::var_os("OPENSHIP_SCALE") {
        return Ok(std::fs::read(f).ok().and_then(|b| read(&b)));
    }
    // Two windows that ask at once would take each other's reports.
    let Ok(mut f) = FOUND.try_lock() else { return Ok(None) };
    Ok(f.get_or_insert_default().now())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_scales_say() {
        let on = |ounces, steady| Some(Weight { ounces, steady, upset: false });
        // 14.2 ounces, 2 pounds 3.5 ounces in tenths of an ounce, and 500 grams.
        assert_eq!(read(&[3, 4, 11, 255, 142, 0]), on(14.2, true));
        assert_eq!(read(&[3, 4, 11, 255, 0x63, 1]), on(35.5, true));
        assert_eq!(read(&[3, 4, 2, 0, 244, 1]), on(17.64, true));
        assert_eq!(read(&[3, 4, 12, 254, 150, 0]), on(24.0, true));
        assert_eq!(read(&[3, 4, 3, 253, 244, 1]), on(17.64, true));
        // Still moving, empty, and less than nothing.
        assert_eq!(read(&[3, 3, 11, 255, 142, 0]), on(14.2, false));
        assert_eq!(read(&[3, 2, 11, 255, 0, 0]), on(0.0, true));
        assert_eq!(read(&[3, 5, 11, 255, 9, 0]), on(0.0, true));
        assert_eq!(read(&[3, 6, 11, 255, 0, 0]), Some(Weight { upset: true, ..Default::default() }));
        // Not from a scale, or in a unit that nobody ships with.
        for b in [&[][..], &[3, 4, 11], &[4, 4, 11, 255, 142, 0], &[3, 4, 7, 255, 142, 0], &[3, 4, 11, 90, 142, 0], &[3, 9, 11, 255, 142, 0]] {
            assert_eq!(read(b), None, "{b:?}");
        }
    }
}
