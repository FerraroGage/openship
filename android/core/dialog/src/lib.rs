//! File windows for the phone. Whoever starts the app says how to ask: there the page shows Android's own picker.
use std::marker::PhantomData;
use std::path::PathBuf;
use std::sync::OnceLock;

pub enum Ask {
    /// The endings that fit, without a dot.
    Pick(Vec<String>),
    /// The name that is offered.
    Save(String),
}
type Host = Box<dyn Fn(Ask) -> Option<PathBuf> + Send + Sync>;
static HOST: OnceLock<Host> = OnceLock::new();
pub fn answer_with(f: impl Fn(Ask) -> Option<PathBuf> + Send + Sync + 'static) {
    let _ = HOST.set(Box::new(f));
}
fn ask(a: Ask) -> Option<FilePath> {
    HOST.get()?(a).map(FilePath)
}

pub struct FilePath(PathBuf);
impl FilePath {
    pub fn into_path(self) -> Result<PathBuf, String> {
        Ok(self.0)
    }
}

pub struct FileDialogBuilder<R> {
    fits: Vec<String>,
    name: String,
    of: PhantomData<R>,
}
impl<R> FileDialogBuilder<R> {
    pub fn add_filter(mut self, _: &str, fits: &[&str]) -> Self {
        self.fits.extend(fits.iter().map(|f| f.to_string()));
        self
    }
    pub fn set_file_name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }
    pub fn set_parent(self, _: &tauri::WebviewWindow) -> Self {
        self
    }
    pub fn blocking_pick_file(self) -> Option<FilePath> {
        ask(Ask::Pick(self.fits))
    }
    pub fn blocking_pick_folder(self) -> Option<FilePath> {
        None
    }
    pub fn blocking_save_file(self) -> Option<FilePath> {
        ask(Ask::Save(self.name))
    }
}

pub struct Dialog;
impl Dialog {
    pub fn file(&self) -> FileDialogBuilder<tauri::Wry> {
        FileDialogBuilder { fits: vec![], name: String::new(), of: PhantomData }
    }
}
pub trait DialogExt {
    fn dialog(&self) -> Dialog {
        Dialog
    }
}
impl DialogExt for tauri::AppHandle {}
