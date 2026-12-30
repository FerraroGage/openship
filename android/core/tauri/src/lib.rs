//! The few things of Tauri that src-tauri/src uses outside its windows, for the phone. The real one draws windows
//! and needs a program of its own on Android. Here the screens are a page in the app, and they ask over HTTP.
use serde::{de::DeserializeOwned, Serialize};
use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::ops::Deref;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, RwLock};

pub use serde_json::Value;
pub use tauri_macros::{command, generate_handler};

type Ear = Arc<dyn Fn(&str, &Value) + Send + Sync>;

#[derive(Default)]
struct Inner {
    kept: RwLock<HashMap<TypeId, &'static (dyn Any + Send + Sync)>>,
    ears: Mutex<Vec<Ear>>,
    places: OnceLock<Places>,
}

/// Where files go on this phone.
#[derive(Clone, Default)]
pub struct Places {
    pub data: PathBuf,
    pub downloads: PathBuf,
    pub version: String,
}

/// There are no windows here, so asking for one gives none.
pub struct WebviewWindow;
pub struct Wry;
pub struct PackageInfo {
    pub version: String,
}

#[derive(Clone, Default)]
pub struct AppHandle(Arc<Inner>);

pub struct State<'a, T>(&'a T);
impl<T> Clone for State<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for State<'_, T> {}
impl<T> Deref for State<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        self.0
    }
}

impl AppHandle {
    pub fn new(places: Places) -> Self {
        let app = AppHandle::default();
        let _ = app.0.places.set(places);
        app
    }
    /// Hears everything that is emitted.
    pub fn tap(&self, f: impl Fn(&str, &Value) + Send + Sync + 'static) {
        self.0.ears.lock().unwrap_or_else(|e| e.into_inner()).push(Arc::new(f));
    }
    pub fn exit(&self, _: i32) {}
    pub fn package_info(&self) -> PackageInfo {
        PackageInfo { version: self.0.places.get().map(|p| p.version.clone()).unwrap_or_default() }
    }
}

pub trait Manager {
    fn app_handle(&self) -> &AppHandle;
    /// Kept until the app is gone.
    fn manage<T: Send + Sync + 'static>(&self, t: T) {
        self.app_handle().0.kept.write().unwrap_or_else(|e| e.into_inner()).insert(TypeId::of::<T>(), Box::leak(Box::new(t)));
    }
    fn state<T: Send + Sync + 'static>(&self) -> State<'_, T> {
        let t = *self.app_handle().0.kept.read().unwrap_or_else(|e| e.into_inner()).get(&TypeId::of::<T>()).expect("nothing of that kind is kept");
        State(t.downcast_ref().unwrap())
    }
    fn get_webview_window(&self, _: &str) -> Option<WebviewWindow> {
        None
    }
    fn path(&self) -> Paths {
        Paths(self.app_handle().0.places.get().cloned().unwrap_or_default())
    }
}
impl Manager for AppHandle {
    fn app_handle(&self) -> &AppHandle {
        self
    }
}

pub struct Paths(Places);
impl Paths {
    pub fn app_data_dir(&self) -> Result<PathBuf, String> {
        Ok(self.0.data.clone())
    }
    pub fn download_dir(&self) -> Result<PathBuf, String> {
        Ok(self.0.downloads.clone())
    }
}

pub trait Emitter: Manager {
    fn emit<S: Serialize>(&self, name: &str, what: S) -> Result<(), String> {
        let what = json(what)?;
        // Not under the lock, because hearing one thing may lead to another.
        let ears = self.app_handle().0.ears.lock().unwrap_or_else(|e| e.into_inner()).clone();
        ears.iter().for_each(|f| f(name, &what));
        Ok(())
    }
}
impl Emitter for AppHandle {}

pub struct Event(String);
impl Event {
    pub fn payload(&self) -> &str {
        &self.0
    }
}
pub trait Listener: Manager {
    fn listen_any(&self, name: &str, f: impl Fn(Event) + Send + Sync + 'static) {
        let name = name.to_string();
        self.app_handle().tap(move |n, v| {
            if n == name {
                f(Event(v.to_string()))
            }
        });
    }
}
impl Listener for AppHandle {}

pub mod ipc {
    pub enum InvokeBody {
        Json(serde_json::Value),
        Raw(Vec<u8>),
    }
}

/// One argument of a command, from what the screens sent.
pub fn arg<T: DeserializeOwned>(args: &Value, name: &str) -> Result<T, String> {
    serde_json::from_value(args.get(name).cloned().unwrap_or_default()).map_err(|e| format!("{name}: {e}"))
}
pub fn json<T: Serialize>(t: T) -> Result<Value, String> {
    serde_json::to_value(t).map_err(|e| e.to_string())
}
