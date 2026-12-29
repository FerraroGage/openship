//! What has nothing to do with Windows itself, so that it can be tested anywhere.
#![cfg_attr(not(windows), allow(dead_code))]
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// What was picked on the first screen.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Plan {
    pub folder: String,
    pub desktop: bool,
    pub menu: bool,
    pub boot: bool,
    /// Remove "Test 1" too.
    pub old: bool,
}

/// What is on this PC already.
#[derive(Clone, Debug, Default)]
pub struct Found {
    pub version: Option<String>,
    pub folder: String,
    pub old: bool,
    pub desktop: bool,
    pub menu: bool,
    pub boot: bool,
}

#[derive(Debug, Serialize)]
pub struct Failed {
    pub what: String,
    pub todo: String,
}
pub fn failed(what: impl Into<String>, todo: impl Into<String>) -> Failed {
    Failed { what: what.into(), todo: todo.into() }
}

/// The words behind the program's name, exactly as they were typed, when there is a switch among them.
/// Then no window comes up and the plain setup does all of it: the app updates itself that way.
pub fn switches(line: &str) -> Option<&str> {
    let line = line.trim_start();
    let rest = match line.strip_prefix('"') {
        Some(l) => l.split_once('"').map_or("", |(_, r)| r),
        None => line.split_once(char::is_whitespace).map_or("", |(_, r)| r),
    };
    let rest = rest.trim();
    rest.split_whitespace().any(|w| w.starts_with('/') && w.len() > 1).then_some(rest)
}

/// Whether `a` is a higher version than `b`.
pub fn newer(a: &str, b: &str) -> bool {
    let n = |s: &str| s.trim_start_matches('v').split(['.', '-', '+']).take(3).map(|p| p.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    n(a) > n(b)
}

/// A program's entry in the list of installed ones.
#[derive(Clone, Debug, Default)]
pub struct Entry {
    pub key: String,
    pub name: String,
    pub binary: String,
    pub uninstall: String,
}
/// The first version of the app was called "Test 1". Only that very one is taken, never another program with
/// a similar name: everything Tauri's setup wrote for it has to fit. Gives the uninstaller.
pub fn old_one(all: &[Entry]) -> Option<PathBuf> {
    let e = all.iter().find(|e| e.key == "Test 1" && e.name == "Test 1" && e.binary.eq_ignore_ascii_case("test-1.exe"))?;
    let path = e.uninstall.trim().trim_matches('"');
    (full(path) && path.to_lowercase().ends_with(r"\test 1\uninstall.exe")).then(|| path.into())
}

fn full(p: &str) -> bool {
    let b = p.as_bytes();
    b.len() > 3 && b[0].is_ascii_alphabetic() && &b[1..3] == b":\\"
}

/// The folder to install into, from what was typed or picked. It always ends in OpenShip, so that nothing else
/// is in there and removing the app later takes only the app.
pub fn folder(typed: &str) -> Result<String, String> {
    let t = typed.trim().trim_matches('"').replace('/', "\\");
    let t = if t.len() == 2 && t.ends_with(':') { t + "\\" } else { t };
    if t.starts_with(r"\\") {
        return Err("That is a folder on another computer. Pick one on this PC.".into());
    }
    if !full(&format!("{t}x")) || t.split('\\').any(|p| p == "..") {
        return Err(r"Type the whole folder, like C:\OpenShip.".into());
    }
    if t[3..].contains(['<', '>', ':', '"', '|', '?', '*']) || t.contains(char::is_control) {
        return Err("A folder name can't have any of these in it: < > : \" | ? *".into());
    }
    let t = t.trim_end_matches('\\');
    let last = t.rsplit('\\').next().unwrap_or("");
    Ok(if last.eq_ignore_ascii_case("OpenShip") { t.into() } else { format!("{t}\\OpenShip") })
}

/// How far the setup is, only from what it has really written. It first unpacks everything into its own temporary
/// file, which takes most of the time, and then copies that into the folder.
pub struct Meter {
    whole: u64,
    /// Files that were there before. They count once they have changed, or an update would start out as finished.
    before: HashMap<PathBuf, (u64, Option<SystemTime>)>,
    at: f64,
}
const UNPACKING: f64 = 0.85;

impl Meter {
    pub fn new(whole: u64, to: &Path) -> Self {
        Self { whole: whole.max(1), before: files(to).into_iter().map(|(p, n, t)| (p, (n, t))).collect(), at: 0.0 }
    }
    pub fn look(&mut self, temp: &Path, to: &Path) -> (f64, &'static str) {
        let unpacked = files(temp).iter().map(|f| f.1).sum();
        let written = files(to).into_iter().filter(|(p, n, t)| self.before.get(p) != Some(&(*n, *t))).map(|f| f.1).sum();
        self.count(unpacked, written)
    }
    fn count(&mut self, unpacked: u64, written: u64) -> (f64, &'static str) {
        let part = |n: u64| (n as f64 / self.whole as f64).min(1.0);
        let now = if written > 0 { UNPACKING + (1.0 - UNPACKING) * part(written) } else { UNPACKING * part(unpacked) };
        // It never goes back, and it is finished only when the setup says so.
        self.at = self.at.max(now.min(0.99));
        (self.at, if written > 0 { "Putting it in its folder" } else if unpacked > 0 { "Unpacking OpenShip" } else { "Getting ready" })
    }
}

fn files(dir: &Path) -> Vec<(PathBuf, u64, Option<SystemTime>)> {
    let mut out = vec![];
    let mut dirs = vec![(dir.to_path_buf(), 0)];
    while let Some((d, deep)) = dirs.pop() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            // Asks the file itself: the size in a folder's list lags behind while a file is being written.
            let p = e.path();
            match std::fs::metadata(&p) {
                Ok(m) if m.is_dir() && deep < 4 => dirs.push((p, deep + 1)),
                Ok(m) if m.is_file() => out.push((p, m.len(), m.modified().ok())),
                _ => {}
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passes_switches_on() {
        let up = r#""C:\Users\Pat Doe\AppData\Roaming\x\update\0.3.0-OpenShip-Setup.exe" /P /R /UPDATE"#;
        assert_eq!(switches(up), Some("/P /R /UPDATE"));
        assert_eq!(switches(r#"OpenShip-Setup.exe /S"#), Some("/S"));
        // As it was typed, because the folder has to be last and without quotes.
        assert_eq!(switches(r#""C:\a.exe"  /S /D=C:\My  Apps\OpenShip"#), Some(r"/S /D=C:\My  Apps\OpenShip"));
        assert_eq!(switches(r#""C:\Users\Pat Doe\OpenShip-Setup.exe""#), None);
        assert_eq!(switches(r#""C:\a.exe" "#), None);
        assert_eq!(switches(r"C:\a.exe"), None);
        assert_eq!(switches(r#""C:\a.exe" something"#), None);
    }

    #[test]
    fn compares_versions() {
        assert!(newer("0.3.10", "0.3.9") && newer("1.0.0", "0.9.9") && !newer("0.3.0", "0.3.0") && !newer("0.2.9", "0.3.0"));
    }

    #[test]
    fn finds_only_the_real_old_one() {
        let e = |key: &str, name: &str, binary: &str, un: &str| Entry { key: key.into(), name: name.into(), binary: binary.into(), uninstall: un.into() };
        let un = r#""C:\Users\Pat\AppData\Local\Test 1\uninstall.exe""#;
        let good = e("Test 1", "Test 1", "test-1.exe", un);
        let path = PathBuf::from(r"C:\Users\Pat\AppData\Local\Test 1\uninstall.exe");
        assert_eq!(old_one(&[e("OpenShip", "OpenShip", "openship.exe", r#""C:\x\uninstall.exe""#), good.clone()]), Some(path));
        assert_eq!(old_one(&[]), None);
        assert_eq!(old_one(&[e("Test 1", "Test 1", "other.exe", un)]), None);
        assert_eq!(old_one(&[e("Test 10", "Test 10", "test-1.exe", un)]), None);
        assert_eq!(old_one(&[e("Test 1", "Test 1", "test-1.exe", "")]), None);
        assert_eq!(old_one(&[e("Test 1", "Test 1", "test-1.exe", r"MsiExec.exe /X{1}")]), None);
        assert_eq!(old_one(&[e("Test 1", "Test 1", "test-1.exe", r"C:\Windows\uninstall.exe")]), None);
    }

    #[test]
    fn makes_a_safe_folder() {
        let ok = |a: &str, b: &str| assert_eq!(folder(a).as_deref(), Ok(b), "{a}");
        ok(r"C:\Users\Pat\AppData\Local\OpenShip", r"C:\Users\Pat\AppData\Local\OpenShip");
        ok(r" D:\Tools\ ", r"D:\Tools\OpenShip");
        ok(r"D:\", r"D:\OpenShip");
        ok("d:", r"d:\OpenShip");
        ok("D:/My Apps/openship/", r"D:\My Apps\openship");
        ok(r#""E:\Größe""#, r"E:\Größe\OpenShip");
        for bad in ["", "OpenShip", r"\\server\share", r"C:\a\..\Windows", r"C:\a?b", "C:\\a\"/S", r"C:a", r"1:\x"] {
            assert!(folder(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn counts_only_what_was_written() {
        let t = std::env::temp_dir().join(format!("openship-meter-{}", std::process::id()));
        let (temp, to) = (t.join("temp"), t.join("to"));
        std::fs::create_dir_all(temp.join("deeper")).unwrap();
        std::fs::create_dir_all(&to).unwrap();
        // An older version is there already, and as large as the new one.
        std::fs::write(to.join("openship.exe"), vec![1; 1000]).unwrap();
        let mut m = Meter::new(1000, &to);
        assert_eq!(m.look(&temp, &to), (0.0, "Getting ready"));
        std::fs::write(temp.join("deeper/ns1.tmp"), vec![0; 500]).unwrap();
        assert_eq!(m.look(&temp, &to), (UNPACKING / 2.0, "Unpacking OpenShip"));
        std::fs::write(temp.join("ns2.tmp"), vec![0; 900]).unwrap();
        assert_eq!(m.look(&temp, &to).0, UNPACKING);
        std::fs::write(to.join("openship.exe"), vec![2; 400]).unwrap();
        let (at, words) = m.look(&temp, &to);
        assert!((at - (UNPACKING + (1.0 - UNPACKING) * 0.4)).abs() < 1e-9 && words == "Putting it in its folder");
        // The temporary file goes away at the end. That is no step back, and it isn't finished yet either.
        std::fs::remove_dir_all(&temp).unwrap();
        assert_eq!(m.look(&temp, &to).0, at);
        std::fs::write(to.join("openship.exe"), vec![2; 5000]).unwrap();
        assert_eq!(m.look(&temp, &to).0, 0.99);
        std::fs::remove_dir_all(t).unwrap();
    }
}
