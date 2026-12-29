//! Stands in for Windows, to look at the window on another system. It really writes files, slowly, so the
//! progress is the real one. PRETEND holds words for what should be there: update, newer, old, open, stuck, fail.
use crate::plan::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

static CLOSED: AtomicBool = AtomicBool::new(false);
fn said(w: &str) -> bool {
    std::env::var("PRETEND").is_ok_and(|p| p.split(',').any(|x| x == w))
}
fn nap(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

pub fn line() -> String {
    String::new()
}
pub fn pass_on(_: &str) -> i32 {
    0
}
pub fn first() -> bool {
    true
}
pub fn look() -> Found {
    let version = if said("update") { Some("0.0.0-old".into()) } else if said("newer") { Some("9.0.0".into()) } else { None };
    Found { version, folder: r"C:\Users\Pat\AppData\Local\OpenShip".into(), old: said("old"), desktop: true, menu: true, boot: false }
}
pub fn running(_old: bool) -> bool {
    said("open") && !CLOSED.load(Ordering::Relaxed)
}
pub fn close(_old: bool) -> bool {
    nap(900);
    CLOSED.store(!said("stuck"), Ordering::Relaxed);
    !said("stuck")
}
pub fn usable(_: &str, _: u64) -> Result<(), String> {
    Ok(())
}
pub fn pick(_: isize, _: &str) -> Option<String> {
    Some(r"D:\Tools".into())
}
pub fn install(_: &Plan, whole: u64, tell: &dyn Fn(f64, &str)) -> Result<Option<String>, Failed> {
    let t = std::env::temp_dir().join(format!("openship-pretend-{}", std::process::id()));
    let (temp, to) = (t.join("t"), t.join("OpenShip"));
    let _ = std::fs::create_dir_all(&temp).and(std::fs::create_dir_all(&to));
    let mut m = Meter::new(whole, &to);
    let slow = |f: PathBuf, steps: u64, m: &mut Meter| {
        let out = std::fs::File::create(&f).unwrap();
        for i in 1..=steps {
            out.set_len(whole * i / steps).unwrap();
            nap(50);
            let (at, words) = m.look(&temp, &to);
            tell(at, words);
        }
    };
    slow(temp.join("ns1.tmp"), 70, &mut m);
    if said("fail") {
        let _ = std::fs::remove_dir_all(&t);
        return Err(failed("The setup stopped before it was finished (code 2).", "Check that no virus scanner holds it back, then try again. Your orders are not touched."));
    }
    slow(to.join("openship.exe"), 20, &mut m);
    let _ = std::fs::remove_dir_all(&t);
    Ok(None)
}
pub fn open(_: &str) -> bool {
    nap(1200);
    true
}
pub fn plain() {}
pub fn web(_: &Path) {}
pub fn round(_: &tao::window::Window) {}
pub fn has_web() -> bool {
    true
}
