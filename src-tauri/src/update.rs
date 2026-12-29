//! New versions, taken from this project's GitHub releases.
//! A download is only used when it matches the checksum GitHub lists for it.

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const REPO: &str = match option_env!("GITHUB_REPOSITORY") {
    Some(r) => r,
    None => "FerraroGage/openship",
};
const FILE: &str = if cfg!(windows) { "OpenShip-Setup.exe" } else { "OpenShip.AppImage" };

#[derive(Clone, Debug, PartialEq)]
pub struct Ready {
    pub version: String,
    pub file: PathBuf,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    digest: Option<String>,
}

fn newer(tag: &str, than: &str) -> bool {
    let v = |s: &str| semver::Version::parse(s.trim_start_matches('v')).ok();
    matches!((v(tag), v(than)), (Some(a), Some(b)) if a > b)
}

/// The newest release that is newer than `than`: its version, download address and checksum.
fn pick(all: Vec<Release>, than: &str) -> Option<(String, Option<(String, String)>)> {
    let mut best: Option<Release> = None;
    for r in all.into_iter().filter(|r| !r.draft && !r.prerelease) {
        if newer(&r.tag_name, best.as_ref().map_or(than, |b| &b.tag_name)) {
            best = Some(r);
        }
    }
    let r = best?;
    let file = r.assets.into_iter().find(|a| a.name == FILE).and_then(|a| {
        let sum = a.digest?.strip_prefix("sha256:")?.to_lowercase();
        Some((a.browser_download_url, sum))
    });
    Some((r.tag_name.trim_start_matches('v').to_string(), file))
}

/// Test builds can look somewhere else. Released ones can't.
fn api() -> String {
    #[cfg(debug_assertions)]
    if let Ok(a) = std::env::var("OPENSHIP_API") {
        return a;
    }
    "https://api.github.com".into()
}

fn agent() -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .user_agent("OpenShip")
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_global(Some(Duration::from_secs(1200)))
        .build()
        .into()
}

pub fn sum(p: &Path) -> Result<String> {
    let mut h = Sha256::new();
    std::io::copy(&mut std::fs::File::open(p)?, &mut h)?;
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Downloads a newer version if there is one. None means this is the newest.
pub fn fetch(dir: &Path, current: &str) -> Result<Option<Ready>> {
    let web = agent();
    let all: Vec<Release> = match web.get(format!("{}/repos/{REPO}/releases?per_page=20", api())).call() {
        Ok(mut r) => r.body_mut().read_json()?,
        Err(ureq::Error::StatusCode(404)) => bail!("The project is private on GitHub, so this copy can't see new versions. Get them from the releases page."),
        Err(ureq::Error::StatusCode(403 | 429)) => bail!("GitHub is busy. Try again in an hour."),
        Err(_) => bail!("Couldn't reach GitHub. Check your internet and try again."),
    };
    let dir = dir.join("update");
    let Some((version, file)) = pick(all, current) else {
        let _ = std::fs::remove_dir_all(dir);
        return Ok(None);
    };
    if cfg!(unix) && std::env::var_os("APPIMAGE").is_none() {
        bail!("Version {version} is out. This copy can't update itself, so get it from the releases page.");
    }
    let (url, want) = file.with_context(|| format!("Version {version} is out, but its download isn't ready yet."))?;
    std::fs::create_dir_all(&dir)?;
    let to = dir.join(format!("{version}-{FILE}"));
    if !sum(&to).is_ok_and(|s| s == want) {
        for old in std::fs::read_dir(&dir)?.flatten() {
            let _ = std::fs::remove_file(old.path());
        }
        let part = dir.join("part");
        let mut out = std::fs::File::create(&part)?;
        let mut body = web.get(&url).call().context("The download didn't start.")?.into_body().into_reader().take(400_000_000);
        std::io::copy(&mut body, &mut out).context("The download was cut off. Try again.")?;
        out.flush()?;
        drop(out);
        if sum(&part)? != want {
            let _ = std::fs::remove_file(&part);
            bail!("The download didn't match what GitHub lists, so it was thrown away. Try again.");
        }
        std::fs::rename(part, &to)?;
    }
    Ok(Some(Ready { version, file: to }))
}

/// Swaps in the new version. The caller closes the app right after.
#[cfg(windows)]
pub fn install(r: &Ready, reopen: bool) -> Result<()> {
    let how: &[&str] = if reopen { &["/P", "/R", "/UPDATE"] } else { &["/S", "/UPDATE"] };
    std::process::Command::new(&r.file).args(how).spawn().context("The installer didn't start.")?;
    Ok(())
}

#[cfg(not(windows))]
pub fn install(r: &Ready, reopen: bool) -> Result<()> {
    let app = PathBuf::from(std::env::var_os("APPIMAGE").context("This copy can't update itself.")?);
    swap(&r.file, &app).with_context(|| format!("Couldn't replace {}. Is its folder read-only?", app.display()))?;
    if reopen {
        // Waits for this copy to be gone, or the new one would only bring this window forward.
        crate::outside("sh")
            .args(["-c", "while kill -0 \"$1\" 2>/dev/null; do sleep 0.1; done; exec \"$0\""])
            .arg(&app)
            .arg(std::process::id().to_string())
            .spawn()?;
    }
    Ok(())
}

#[cfg(not(windows))]
fn swap(new: &Path, app: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let next = app.with_extension("new");
    std::fs::copy(new, &next)?;
    std::fs::set_permissions(&next, std::fs::Permissions::from_mode(0o755))?;
    std::fs::rename(next, app)?;
    let _ = std::fs::remove_file(new);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_newest_real_release() {
        let j = |t: &str, pre: bool, d: &str| {
            format!(r#"{{"tag_name":"{t}","draft":false,"prerelease":{pre},"assets":[{{"name":"{FILE}","browser_download_url":"u{t}","digest":{d}}}]}}"#)
        };
        let all = |v: &[String]| serde_json::from_str::<Vec<Release>>(&format!("[{}]", v.join(","))).unwrap();
        let s = r#""sha256:AB""#;
        let v = [j("v0.1.2", false, s), j("v0.1.10", false, s), j("v0.3.0", true, s), j("nightly", false, s)];
        assert_eq!(pick(all(&v), "0.1.0"), Some(("0.1.10".into(), Some(("uv0.1.10".into(), "ab".into())))));
        assert_eq!(pick(all(&v), "0.1.10"), None);
        // No checksum, no download.
        assert_eq!(pick(all(&[j("v1.0.0", false, "null")]), "0.1.0"), Some(("1.0.0".into(), None)));
    }

    #[cfg(unix)]
    #[test]
    fn swaps_the_app_file() {
        let t = tempfile::tempdir().unwrap();
        let (new, app) = (t.path().join("n"), t.path().join("My App.AppImage"));
        std::fs::write(&new, "new").unwrap();
        std::fs::write(&app, "old").unwrap();
        swap(&new, &app).unwrap();
        assert_eq!(std::fs::read_to_string(&app).unwrap(), "new");
        assert_eq!(std::fs::read_dir(t.path()).unwrap().count(), 1);
    }
}
