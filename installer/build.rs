//! Takes the finished plain setup (OPENSHIP_SETUP), how much it writes in KB (OPENSHIP_SIZE) and the version
//! (OPENSHIP_VERSION). Test builds do without: they get a tiny stand-in.
use std::path::PathBuf;

fn main() {
    for v in ["OPENSHIP_SETUP", "OPENSHIP_SIZE", "OPENSHIP_VERSION"] {
        println!("cargo:rerun-if-env-changed={v}");
    }
    let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let release = std::env::var("PROFILE").as_deref() == Ok("release");
    let setup = match get("OPENSHIP_SETUP") {
        Some(f) => {
            let f = std::fs::canonicalize(&f).unwrap_or_else(|e| panic!("OPENSHIP_SETUP is {f}: {e}"));
            println!("cargo:rerun-if-changed={}", f.display());
            let b = std::fs::read(&f).unwrap();
            assert!(b.starts_with(b"MZ") && b.len() > 50_000, "{} is not a Windows program", f.display());
            f
        }
        None if release => panic!("Set OPENSHIP_SETUP to the finished setup from Tauri. scripts/installer.py does that."),
        None => {
            let f = out.join("stand-in.exe");
            std::fs::write(&f, "stand-in").unwrap();
            f
        }
    };
    let version = get("OPENSHIP_VERSION").unwrap_or("0.0.0".into());
    let parts: Vec<u64> = version.split('.').map(|p| p.parse().expect("OPENSHIP_VERSION needs three numbers")).collect();
    assert_eq!(parts.len(), 3, "OPENSHIP_VERSION needs three numbers");
    let size: u64 = get("OPENSHIP_SIZE").map_or(140_000, |s| s.parse().expect("OPENSHIP_SIZE is a number of KB"));
    assert!(!release || size > 1000, "OPENSHIP_SIZE is too small to be right");
    println!("cargo:rustc-env=SETUP_FILE={}", setup.display());
    println!("cargo:rustc-env=SETUP_VERSION={version}");
    println!("cargo:rustc-env=SETUP_KB={size}");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=setup.manifest");
        println!("cargo:rerun-if-changed=../src-tauri/icons/icon.ico");
        let mut r = tauri_winres::WindowsResource::new();
        let number = parts[0] << 48 | parts[1] << 32 | parts[2] << 16;
        r.set_icon("../src-tauri/icons/icon.ico")
            .set_manifest_file("setup.manifest")
            .set("ProductName", "OpenShip")
            .set("FileDescription", "OpenShip Setup")
            .set("CompanyName", "OpenShip")
            .set("InternalName", "OpenShip-Setup")
            .set("OriginalFilename", "OpenShip-Setup.exe")
            .set("LegalCopyright", "")
            .set("FileVersion", &version)
            .set("ProductVersion", &version)
            .set_version_info(tauri_winres::VersionInfo::FILEVERSION, number)
            .set_version_info(tauri_winres::VersionInfo::PRODUCTVERSION, number);
        r.compile().expect("the icon and version couldn't be added");
    }
}
