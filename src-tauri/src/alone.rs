//! OpenShip on a phone without a PC. The same program runs inside the Android app (android/core), and the page in the
//! app asks it over a link that only this phone can reach. phone.rs serves it, and every command is let out, because
//! this is the owner's own device. crew.rs still has its say.
//! What the program can't do there itself, it asks of the page: to talk, to listen, to pick a file, to print.
//! Those go out as news with names that start with "own-", and ui/alone.js does them.
use crate::phone::{self, Desk};
use crate::words::Cmd;
use crate::{crew, station, App};
use anyhow::{Context, Result};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime};
use tauri::{ipc::InvokeBody, AppHandle, Emitter, Manager, Places};
use tauri_plugin_dialog::Ask;

static APP: OnceLock<AppHandle> = OnceLock::new();

/// News for the page alone.
pub fn tell(name: &str, what: Value) {
    if let Some(a) = APP.get() {
        let _ = a.emit(name, what);
    }
}
pub fn open(url: &str) {
    tell("own-open", json!(url));
}

/// Files that the app has made for its owner lie here until they are shared, printed or saved.
fn out() -> PathBuf {
    APP.get().and_then(|a| a.path().download_dir().ok()).unwrap_or_default()
}
/// Hands a file to the page: to print it, or to share it.
pub fn file(p: &Path, print: bool) -> Result<()> {
    let name = p.file_name().context("That file has no name.")?.to_string_lossy().into_owned();
    let to = out().join(&name);
    if p != to {
        std::fs::copy(p, &to)?;
    }
    note(&to);
    tell("own-file", json!({ "name": name, "print": print }));
    Ok(())
}

static SEEN: Mutex<Option<HashMap<PathBuf, SystemTime>>> = Mutex::new(None);
/// True when that file is new, or has changed.
fn note(p: &Path) -> bool {
    let Ok(at) = std::fs::metadata(p).and_then(|m| m.modified()) else { return false };
    SEEN.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(p.into(), at) != Some(at)
}
/// Many commands save something into Downloads. Whatever has turned up there is handed over.
fn gather() {
    for f in std::fs::read_dir(out()).into_iter().flatten().flatten() {
        if note(&f.path()) {
            tell("own-file", json!({ "name": f.file_name().to_string_lossy(), "print": false }));
        }
    }
}

/// Who waits for a file to be picked on the page.
static PICKING: Mutex<Option<(u64, Sender<Option<PathBuf>>)>> = Mutex::new(None);
fn picked(a: Ask) -> Option<PathBuf> {
    match a {
        Ask::Save(name) => Some(out().join(name)),
        Ask::Pick(fits) => {
            let (to, from) = channel();
            let n = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
            *PICKING.lock().unwrap_or_else(|e| e.into_inner()) = Some((n, to));
            tell("own-pick", json!({ "n": n, "fits": fits }));
            from.recv_timeout(Duration::from_secs(600)).ok().flatten()
        }
    }
}
fn give(p: Option<PathBuf>) {
    if let Some((_, to)) = PICKING.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let _ = to.send(p);
    }
}
/// Only the name itself, with nothing in it that a folder could be made of.
fn plain(name: &str) -> String {
    let n: String = name.chars().filter(|c| !c.is_control() && !r#"/\:*?"<>|"#.contains(*c)).collect();
    let n = n.trim_matches(['.', ' ']);
    if n.is_empty() { "file".into() } else { n.chars().take(120).collect() }
}

struct Here(AppHandle, PathBuf);

impl Desk for Here {
    fn see(&self) -> Value {
        station::phone_view(&self.0.state::<App>())
    }
    fn act(&self, what: &str) {
        if let Ok(c) = serde_json::from_value::<Cmd>(json!(what)) {
            station::command(&self.0, c);
        }
    }
    fn call(&self, name: &str, args: Value) -> std::result::Result<Value, String> {
        if name == "own_told" {
            crate::voice::told(&args);
            return Ok(Value::Null);
        }
        if name == "own_unpicked" {
            give(None);
            return Ok(Value::Null);
        }
        let args = InvokeBody::Json(args);
        if let Some(why) = crew::stops(&self.0, name, &args) {
            return Err(why.to_string());
        }
        let InvokeBody::Json(args) = args else { unreachable!() };
        let done = crate::carry(&self.0, name, &args).unwrap_or_else(|| Err("That isn’t possible on a phone.".into()));
        gather();
        done
    }
    fn voice(&self, _: &str, _: &[u8]) -> Option<Vec<u8>> {
        None
    }
    fn mark(&self) -> u64 {
        0
    }
    fn alone(&self) -> bool {
        true
    }
    fn upload(&self, name: &str, b: Vec<u8>) -> bool {
        let to = self.1.join("in");
        let f = to.join(plain(name));
        let ok = std::fs::create_dir_all(&to).and_then(|_| std::fs::write(&f, b)).is_ok();
        give(ok.then_some(f));
        ok
    }
    fn take(&self, name: &str) -> Option<Vec<u8>> {
        (plain(name) == name).then(|| std::fs::read(out().join(name)).ok()).flatten()
    }
}

/// Opens the shop that is in `dir` and gives back the address of its page.
pub fn start(dir: PathBuf, secret: [u8; 32], version: &str) -> Result<String> {
    static LINK: Mutex<Option<phone::Link>> = Mutex::new(None);
    let mut link = LINK.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(l) = &*link {
        return Ok(l.url.clone());
    }
    let down = dir.join("out");
    std::fs::create_dir_all(&down)?;
    // What was picked the last time isn't needed any more, and neither is what was handed over long ago.
    let _ = std::fs::remove_dir_all(dir.join("in"));
    for f in std::fs::read_dir(&down).into_iter().flatten().flatten() {
        let old = f.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t > Duration::from_secs(7 * 86_400));
        if old {
            let _ = std::fs::remove_file(f.path());
        } else {
            note(&f.path());
        }
    }
    keyring::set_home(dir.join("keys"), secret);
    let app = AppHandle::new(Places { data: dir.clone(), downloads: down, version: version.into() });
    let _ = APP.set(app.clone());
    tauri_plugin_dialog::answer_with(picked);
    crate::begin(&app, dir.clone());
    let l = phone::start_here(Arc::new(Here(app.clone(), dir)), &phone::new_key()?)?;
    let news = l.news.clone();
    app.tap(move |name, what| {
        if name == "saved" {
            return gather();
        }
        news.tell(name, what.clone());
    });
    let url = format!("{}app/", l.url);
    *link = Some(l);
    Ok(url)
}

/// What Core.java calls. An answer that starts with "!" says why it didn't work.
#[no_mangle]
pub extern "system" fn Java_io_github_ferrarogage_openship_Core_start<'l>(mut env: jni::JNIEnv<'l>, _: jni::objects::JClass<'l>, dir: jni::objects::JString<'l>, secret: jni::objects::JByteArray<'l>, version: jni::objects::JString<'l>) -> jni::sys::jstring {
    let r = (|| -> Result<String> {
        let dir: String = env.get_string(&dir)?.into();
        let version: String = env.get_string(&version)?.into();
        let secret: [u8; 32] = env.convert_byte_array(&secret)?.try_into().ok().context("The key has the wrong length.")?;
        // Android has no folder for passing things that a program finds by itself, and the database needs one now and then.
        let passing = Path::new(&dir).join("tmp");
        std::fs::create_dir_all(&passing)?;
        std::env::set_var("TMPDIR", &passing);
        std::panic::catch_unwind(|| start(dir.into(), secret, &version)).unwrap_or_else(|_| Err(anyhow::anyhow!("The shop on this phone couldn't be opened.")))
    })();
    let said = r.unwrap_or_else(|e| format!("!{e}"));
    env.new_string(said).map_or(std::ptr::null_mut(), |s| s.into_raw())
}
