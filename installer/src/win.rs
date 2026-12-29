//! Everything that asks or tells Windows something.
use crate::{plan::*, LAST, SETUP};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
use windows::Win32::System::Environment::GetCommandLineW;
use windows::Win32::System::Registry::{RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ};
use windows::Win32::System::Threading::{CreateMutexW, OpenProcess, WaitForInputIdle, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE};
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_LocalAppData, FOLDERID_Programs, FileOpenDialog, IFileOpenDialog, IShellItem, SHCreateItemFromParsingName, SHGetKnownFolderPath,
    FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, KNOWN_FOLDER_FLAG, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, EnumWindows, FindWindowW, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, SetForegroundWindow, ShowWindow, SW_RESTORE, WM_CLOSE,
};

const APPS: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const EXE: &str = "openship.exe";
const NO_WINDOW: u32 = 0x0800_0000;

pub fn line() -> String {
    unsafe { GetCommandLineW().to_string().unwrap_or_default() }
}

// ---- Registry, always for this user only ----
fn read(key: &str, name: &str) -> Option<String> {
    let mut buf = [0u16; 2048];
    let mut n = std::mem::size_of_val(&buf) as u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut n)) };
    r.is_ok().then(|| String::from_utf16_lossy(&buf[..(n as usize / 2).saturating_sub(1)]))
}
fn write(key: &str, name: &str, value: &str) {
    let v = HSTRING::from(value);
    let _ = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name), REG_SZ.0, Some(v.as_ptr().cast()), (v.len() as u32 + 1) * 2) };
}
fn forget(key: &str, name: &str) {
    let _ = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name)) };
}
fn entry(name: &str) -> Option<Entry> {
    let k = format!(r"{APPS}\{name}");
    Some(Entry { key: name.into(), name: read(&k, "DisplayName")?, binary: read(&k, "MainBinaryName").unwrap_or_default(), uninstall: read(&k, "UninstallString").unwrap_or_default() })
}
fn old() -> Option<PathBuf> {
    old_one(&entry("Test 1").into_iter().collect::<Vec<_>>()).filter(|p| p.exists())
}

fn known(id: &windows::core::GUID) -> Option<PathBuf> {
    unsafe {
        let p: PWSTR = SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0.cast()));
        s.map(PathBuf::from)
    }
}
fn desktop() -> Option<PathBuf> {
    Some(known(&FOLDERID_Desktop)?.join("OpenShip.lnk"))
}
fn menu() -> Option<PathBuf> {
    Some(known(&FOLDERID_Programs)?.join("OpenShip.lnk"))
}

pub fn look() -> Found {
    let k = format!(r"{APPS}\OpenShip");
    let place = read(&k, "InstallLocation").map(|p| p.trim_matches('"').to_string()).filter(|p| Path::new(p).join(EXE).exists());
    let version = place.as_ref().and_then(|_| read(&k, "DisplayVersion"));
    let there = |p: Option<PathBuf>| version.is_none() || p.is_some_and(|p| p.exists());
    let folder = place.or_else(|| known(&FOLDERID_LocalAppData).map(|p| p.join("OpenShip").to_string_lossy().into_owned()));
    Found { folder: folder.unwrap_or_else(|| r"C:\OpenShip".into()), old: old().is_some(), desktop: there(desktop()), menu: there(menu()), boot: read(RUN, "OpenShip").is_some(), version }
}

/// Only one installer at a time. A second one brings the first to the front.
pub fn first() -> bool {
    unsafe {
        let made = CreateMutexW(None, false, w!("OpenShip-Setup-window"));
        let twice = windows::Win32::Foundation::GetLastError() == ERROR_ALREADY_EXISTS;
        // Kept open until this program ends.
        std::mem::forget(made);
        if twice {
            if let Ok(w) = FindWindowW(PCWSTR::null(), w!("OpenShip Setup")) {
                let _ = ShowWindow(w, SW_RESTORE);
                let _ = SetForegroundWindow(w);
            }
        }
        !twice
    }
}

pub fn has_web() -> bool {
    wry::webview_version().is_ok_and(|v| !v.is_empty() && v != "0.0.0.0")
}

/// Round corners on Windows 11. Older ones don't know this and stay square.
pub fn round(window: &tao::window::Window) {
    use tao::platform::windows::WindowExtWindows;
    let how = DWMWCP_ROUND;
    let _ = unsafe { DwmSetWindowAttribute(HWND(window.hwnd() as _), DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const how).cast(), std::mem::size_of_val(&how) as u32) };
}

// ---- The plain setup, unpacked into a folder of its own ----
fn own() -> PathBuf {
    std::env::temp_dir().join(format!("OpenShip-setup-{}", std::process::id()))
}
fn unpack() -> std::io::Result<PathBuf> {
    // Leftovers of earlier ones, when nothing uses them any more.
    for e in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
        let aged = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t > Duration::from_secs(86_400));
        if aged && e.file_name().to_string_lossy().starts_with("OpenShip-setup-") {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
    let to = own().join("OpenShip-Setup.exe");
    std::fs::create_dir_all(own())?;
    std::fs::write(&to, SETUP)?;
    Ok(to)
}
fn tidy(dir: &Path, wait: u64) {
    let until = Instant::now() + Duration::from_millis(wait);
    while std::fs::remove_dir_all(dir).is_err() && dir.exists() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(100));
    }
}
/// The page's own files go away with the window, once its browser has let go of them.
pub fn web(folder: &Path) {
    tidy(folder, 3000);
    let _ = std::fs::remove_dir(own());
}

pub fn pass_on(switches: &str) -> i32 {
    let done = unpack().and_then(|exe| Command::new(exe).raw_arg(switches).status());
    tidy(&own(), 2000);
    done.ok().and_then(|s| s.code()).unwrap_or(2)
}

pub fn plain() {
    // It has to stay on the disk while it runs, so the next installer takes it away.
    if let Ok(exe) = unpack() {
        let _ = Command::new(exe).spawn();
    }
}

// ---- A copy that is open ----
fn ids(old: bool) -> Vec<u32> {
    let mut out = vec![];
    unsafe {
        let Ok(all) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut p = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(all, &mut p).is_ok();
        while more {
            let end = p.szExeFile.iter().position(|c| *c == 0).unwrap_or(p.szExeFile.len());
            let name = String::from_utf16_lossy(&p.szExeFile[..end]);
            // Someone else's copy on the same PC is not ours to close, and it can't be opened from here.
            if name.eq_ignore_ascii_case(EXE) || old && name.eq_ignore_ascii_case("test-1.exe") {
                if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, p.th32ProcessID) {
                    let _ = CloseHandle(h);
                    out.push(p.th32ProcessID);
                }
            }
            more = Process32NextW(all, &mut p).is_ok();
        }
        let _ = CloseHandle(all);
    }
    out
}
pub fn running(old: bool) -> bool {
    !ids(old).is_empty()
}
/// Closes it the way its own X does, so it can still save. Nothing is forced.
pub fn close(old: bool) -> bool {
    unsafe extern "system" fn each(w: HWND, all: LPARAM) -> windows::core::BOOL {
        let all = &*(all.0 as *const Vec<u32>);
        let mut id = 0;
        GetWindowThreadProcessId(w, Some(&mut id));
        if all.contains(&id) && IsWindowVisible(w).as_bool() {
            let _ = PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        true.into()
    }
    let all = ids(old);
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&raw const all as isize)) };
    let until = Instant::now() + Duration::from_secs(12);
    while running(old) {
        if Instant::now() > until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    true
}

/// Whether the folder can be written to without an administrator, and whether there is room.
pub fn usable(folder: &str, whole: u64) -> Result<(), String> {
    let dir = Path::new(folder);
    let made: Vec<_> = dir.ancestors().take_while(|d| !d.exists()).map(Path::to_path_buf).collect();
    let probe = dir.join(".openship-setup");
    let ok = std::fs::create_dir_all(dir).and_then(|_| std::fs::write(&probe, "x"));
    let _ = std::fs::remove_file(&probe);
    let mut free = 0u64;
    let room = unsafe { GetDiskFreeSpaceExW(&HSTRING::from(&folder[..3]), Some(&mut free), None, None) }.is_err() || free > whole + 100_000_000;
    if ok.is_err() || !room {
        for d in made {
            let _ = std::fs::remove_dir(d);
        }
    }
    if ok.is_err() {
        return Err("Windows doesn't let you write to that folder. Pick one of your own, or keep the one that was there.".into());
    }
    if !room {
        return Err(format!("There isn't enough room on {}. It needs {} MB.", &folder[..2], (whole + 100_000_000) / 1_000_000));
    }
    Ok(())
}

pub fn pick(window: isize, start: &str) -> Option<String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.SetOptions(d.GetOptions().ok()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        let _ = d.SetTitle(w!("Where should OpenShip go?"));
        if let Some(near) = Path::new(start).ancestors().find(|d| d.is_dir()) {
            if let Ok(i) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(near), None) {
                let _ = d.SetFolder(&i);
            }
        }
        d.Show(Some(HWND(window as _))).ok()?;
        let p = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0.cast()));
        s
    }
}

/// Runs the plain setup without its window, and tells how far it is. Gives a note when something small went wrong.
pub fn install(p: &Plan, whole: u64, tell: &dyn Fn(f64, &str)) -> Result<Option<String>, Failed> {
    tell(0.0, "Getting ready");
    let exe = unpack().map_err(|e| failed(format!("The setup couldn't be unpacked. Windows says: {e}"), "Check that there is room on your drive and that no virus scanner holds it back, then try again."))?;
    // Its temporary files go where they can be counted.
    let temp = own().join("t");
    let _ = std::fs::create_dir_all(&temp);
    let to = Path::new(&p.folder);
    let mut meter = Meter::new(whole, to);
    let how = if p.desktop || p.menu { "/S" } else { "/S /NS" };
    let done = Command::new(&exe)
        // The folder has to come last, and without quotes, even with spaces in it.
        .raw_arg(format!("{how} /D={}", p.folder))
        .env("TEMP", &temp)
        .env("TMP", &temp)
        .spawn()
        .and_then(|mut c| loop {
            if let Some(s) = c.try_wait()? {
                return Ok(s);
            }
            let (at, words) = meter.look(&temp, to);
            tell(at, words);
            std::thread::sleep(Duration::from_millis(60));
        });
    tidy(&temp, 500);
    let _ = std::fs::remove_file(&exe);
    let wait = "Check that no virus scanner holds it back, then try again. Your orders are not touched.";
    match done {
        Err(e) => return Err(failed(format!("The setup didn't start. Windows says: {e}"), wait)),
        Ok(s) if !s.success() => return Err(failed(format!("The setup stopped before it was finished (code {}).", s.code().unwrap_or(-1)), wait)),
        Ok(_) if !to.join(EXE).exists() => return Err(failed("The setup ran, but OpenShip isn't in its folder.", wait)),
        Ok(_) => {}
    }
    *LAST.lock().unwrap() = Some(p.folder.clone());

    // The plain setup makes both shortcuts or none.
    for (want, link) in [(p.desktop, desktop()), (p.menu, menu())] {
        if let (false, Some(l)) = (want, link) {
            let _ = std::fs::remove_file(l);
        }
    }
    if p.boot {
        write(RUN, "OpenShip", &format!("\"{}\"", to.join(EXE).display()));
    } else {
        forget(RUN, "OpenShip");
    }
    if p.old {
        tell(0.99, "Removing Test 1");
        if !remove_old() {
            return Ok(Some("Test 1 couldn't be removed. You can do that in Windows Settings, under Apps.".into()));
        }
    }
    Ok(None)
}

/// Its own uninstaller does it, and leaves the list alone, because OpenShip takes it over when it first opens.
fn remove_old() -> bool {
    let Some(exe) = old() else { return true };
    if Command::new(exe).raw_arg("/S").creation_flags(NO_WINDOW).status().is_err() {
        return false;
    }
    // It goes on in a copy of itself, so its entry says when it is done.
    let until = Instant::now() + Duration::from_secs(45);
    while entry("Test 1").is_some() {
        if Instant::now() > until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    true
}

/// Opens the app, and waits until its window is there, so that this one doesn't leave a gap.
pub fn open(folder: &str) -> bool {
    let Ok(c) = Command::new(Path::new(folder).join(EXE)).current_dir(folder).spawn() else { return false };
    unsafe {
        let _ = AllowSetForegroundWindow(c.id());
        if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, c.id()) {
            WaitForInputIdle(HANDLE(h.0), 10_000);
            let _ = CloseHandle(h);
        }
    }
    true
}
