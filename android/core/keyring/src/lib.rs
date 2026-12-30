//! The phone's password store: one file in the app's own folder, encrypted with a key that Android's Keystore guards
//! (Core.java). It has the few calls of the keyring crate that the app uses.
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
use serde_json::{Map, Value};
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Debug)]
pub enum Error {
    NoEntry,
    /// There is no store, or it can't be read or written.
    NoStorageAccess,
}

struct Home {
    file: PathBuf,
    key: [u8; 32],
}
static HOME: Mutex<Option<Home>> = Mutex::new(None);

pub fn set_home(file: PathBuf, key: [u8; 32]) {
    *HOME.lock().unwrap_or_else(|e| e.into_inner()) = Some(Home { file, key });
}

impl Home {
    fn lock(&self) -> LessSafeKey {
        LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &self.key).expect("32 bytes"))
    }
    fn read(&self) -> Result<Map<String, Value>, Error> {
        let Ok(mut b) = std::fs::read(&self.file) else { return Ok(Map::new()) };
        if b.len() < 12 {
            return Err(Error::NoStorageAccess);
        }
        let mut rest = b.split_off(12);
        let nonce = Nonce::try_assume_unique_for_key(&b).map_err(|_| Error::NoStorageAccess)?;
        let open = self.lock().open_in_place(nonce, Aad::from(b"OpenShip"), &mut rest).map_err(|_| Error::NoStorageAccess)?.to_vec();
        serde_json::from_slice(&open).map_err(|_| Error::NoStorageAccess)
    }
    fn write(&self, all: &Map<String, Value>) -> Result<(), Error> {
        let mut nonce = [0u8; 12];
        getrandom::fill(&mut nonce).map_err(|_| Error::NoStorageAccess)?;
        let mut b = serde_json::to_vec(all).map_err(|_| Error::NoStorageAccess)?;
        self.lock().seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::from(b"OpenShip"), &mut b).map_err(|_| Error::NoStorageAccess)?;
        let half = self.file.with_extension("half");
        std::fs::write(&half, [&nonce[..], &b].concat()).and_then(|_| std::fs::rename(half, &self.file)).map_err(|_| Error::NoStorageAccess)
    }
}
fn with<T>(f: impl FnOnce(&Home) -> Result<T, Error>) -> Result<T, Error> {
    f(HOME.lock().unwrap_or_else(|e| e.into_inner()).as_ref().ok_or(Error::NoStorageAccess)?)
}

/// Everything in it, for moving to a PC, and back in again.
pub fn all() -> Result<Map<String, Value>, Error> {
    with(|h| h.read())
}
pub fn put_all(all: &Map<String, Value>) -> Result<(), Error> {
    with(|h| h.write(all))
}

pub struct Entry(String);
impl Entry {
    pub fn new(_: &str, name: &str) -> Result<Entry, Error> {
        Ok(Entry(name.into()))
    }
    pub fn get_password(&self) -> Result<String, Error> {
        with(|h| h.read()?.get(&self.0).and_then(|v| v.as_str().map(String::from)).ok_or(Error::NoEntry))
    }
    pub fn set_password(&self, v: &str) -> Result<(), Error> {
        with(|h| {
            let mut all = h.read()?;
            all.insert(self.0.clone(), v.into());
            h.write(&all)
        })
    }
    pub fn delete_credential(&self) -> Result<(), Error> {
        with(|h| {
            let mut all = h.read()?;
            all.remove(&self.0).ok_or(Error::NoEntry)?;
            h.write(&all)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_only_the_key_opens() {
        let f = std::env::temp_dir().join(format!("openship-keys-{}", std::process::id()));
        set_home(f.clone(), [7; 32]);
        let e = Entry::new("OpenShip", "shopify").unwrap();
        assert!(matches!(e.get_password(), Err(Error::NoEntry)));
        e.set_password("a secret").unwrap();
        Entry::new("OpenShip", "other").unwrap().set_password("b").unwrap();
        assert_eq!(e.get_password().unwrap(), "a secret");
        assert!(!String::from_utf8_lossy(&std::fs::read(&f).unwrap()).contains("secret"));
        set_home(f.clone(), [8; 32]);
        assert!(matches!(e.get_password(), Err(Error::NoStorageAccess)));
        set_home(f.clone(), [7; 32]);
        e.delete_credential().unwrap();
        assert_eq!(all().unwrap().len(), 1);
        std::fs::remove_file(f).unwrap();
    }
}
