//! The installer: a window of our own around the plain setup that Tauri makes. That one does the installing,
//! silently and only for this user. With switches (/S, /P, /R, /UPDATE) there is no window at all.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod plan;
#[cfg(not(windows))]
#[path = "pretend.rs"]
mod os;
#[cfg(windows)]
#[path = "win.rs"]
mod os;

use plan::{Found, Plan};
use serde::Deserialize;
use serde_json::{json, Value};
use std::borrow::Cow;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::{Theme, Window, WindowBuilder},
};
use wry::{http::Response, WebContext, WebView, WebViewBuilder};

const VERSION: &str = env!("SETUP_VERSION");
#[cfg_attr(not(windows), allow(dead_code))]
static SETUP: &[u8] = include_bytes!(env!("SETUP_FILE"));
const SIZE: (f64, f64) = (760.0, 480.0);
static WORKING: AtomicBool = AtomicBool::new(false);

fn whole() -> u64 {
    env!("SETUP_KB").parse::<u64>().unwrap_or(1) * 1024
}

enum Do {
    Say(String),
    Show,
    Hide,
    Drag,
    Quit,
}

#[derive(Deserialize)]
struct Asked {
    r#do: String,
    #[serde(flatten)]
    plan: Plan,
}

#[derive(Clone)]
struct Line(EventLoopProxy<Do>);
impl Line {
    fn send(&self, d: Do) {
        let _ = self.0.send_event(d);
    }
    /// Calls `show(...)` on the page.
    fn say(&self, what: &str, mut more: Value) {
        more["show"] = what.into();
        self.send(Do::Say(format!("show({more})")));
    }
}

fn start(f: &Found) -> Value {
    json!({
        "version": VERSION, "size": whole().div_ceil(1_000_000), "folder": f.folder, "old": f.old,
        "installed": f.version.as_ref().map(|v| json!({ "version": v, "newer": plan::newer(v, VERSION) })),
        "desktop": f.desktop, "menu": f.menu, "boot": f.boot,
    })
}

fn install(line: &Line, mut p: Plan, update: bool) {
    p.folder = match plan::folder(&p.folder).and_then(|f| os::usable(&f, whole()).map(|_| f)) {
        Ok(f) => f,
        Err(e) => return line.say("bad", json!({ "what": e })),
    };
    if os::running(p.old) {
        return line.say("running", json!({}));
    }
    WORKING.store(true, Ordering::Relaxed);
    line.say("work", json!({ "update": update }));
    // A message only when something changed, so that a screen reader isn't flooded.
    let last = std::cell::RefCell::new((-1.0, String::new()));
    let tell = |at: f64, doing: &str| {
        let mut l = last.borrow_mut();
        if at - l.0 >= 0.004 || l.1 != doing {
            *l = (at, doing.into());
            line.say("step", json!({ "at": at, "doing": doing }));
        }
    };
    let done = os::install(&p, whole(), &tell);
    WORKING.store(false, Ordering::Relaxed);
    match done {
        Ok(note) => line.say("done", json!({ "folder": p.folder, "desktop": p.desktop, "menu": p.menu, "note": note })),
        Err(f) => line.say("failed", json!(f)),
    }
}

/// Something was pressed. What can take a moment gets its own thread, so the window never stands still.
fn heard(line: &Line, body: &str, found: &Found, window: isize) {
    let Ok(a) = serde_json::from_str::<Asked>(body) else { return };
    let (l, p, update) = (line.clone(), a.plan, found.version.is_some());
    if WORKING.load(Ordering::Relaxed) && !matches!(a.r#do.as_str(), "min" | "drag") {
        return;
    }
    let old = p.old;
    match a.r#do.as_str() {
        "ready" => {
            line.say("start", start(found));
            line.send(Do::Show);
        }
        "min" => line.send(Do::Hide),
        "drag" => line.send(Do::Drag),
        "quit" => line.send(Do::Quit),
        "install" => drop(std::thread::spawn(move || install(&l, p, update))),
        "close" => drop(std::thread::spawn(move || if os::close(old) { install(&l, p, update) } else { l.say("stuck", json!({})) })),
        "browse" => drop(std::thread::spawn(move || {
            if let Some(f) = os::pick(window, &p.folder) {
                l.say("folder", json!({ "folder": plan::folder(&f).unwrap_or(f) }));
            }
        })),
        "open" => {
            let to = LAST.lock().unwrap().clone().unwrap_or(found.folder.clone());
            std::thread::spawn(move || {
                os::open(&to);
                l.send(Do::Quit);
            });
        }
        "plain" => {
            os::plain();
            line.send(Do::Quit);
        }
        _ => {}
    }
}
/// Where it was installed last, for the button that opens it.
static LAST: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

fn page(path: &str) -> Response<Cow<'static, [u8]>> {
    let (kind, body): (&str, &'static [u8]) = match path {
        "/" => ("text/html", include_bytes!("../ui/index.html")),
        "/style.css" => ("text/css", include_bytes!("../ui/style.css")),
        "/box.js" => ("text/javascript", include_bytes!("../ui/box.js")),
        "/app.js" => ("text/javascript", include_bytes!("../ui/app.js")),
        "/font.woff2" => ("font/woff2", include_bytes!("../../ui/fonts/schibsted-grotesk.woff2")),
        _ => return Response::builder().status(404).body(Cow::Borrowed(&[][..])).unwrap(),
    };
    Response::builder()
        .header("Content-Type", kind)
        .header("Content-Security-Policy", "default-src 'self'; style-src 'self' 'unsafe-inline'")
        .body(Cow::Borrowed(body))
        .unwrap()
}

#[cfg(windows)]
fn handle(w: &Window) -> isize {
    use tao::platform::windows::WindowExtWindows;
    w.hwnd()
}
#[cfg(not(windows))]
fn handle(_: &Window) -> isize {
    0
}

fn view(window: &Window, keep: &mut WebContext, line: Line, found: Found) -> wry::Result<WebView> {
    let hwnd = handle(window);
    let dark = window.theme() == Theme::Dark;
    let b = WebViewBuilder::new_with_web_context(keep)
        .with_background_color(if dark { (28, 28, 27, 255) } else { (255, 255, 255, 255) })
        .with_custom_protocol("setup".into(), |_, r| page(r.uri().path()))
        .with_navigation_handler(|to| to.starts_with("setup://") || to.starts_with("http://setup."))
        .with_ipc_handler(move |r| heard(&line, r.body(), &found, hwnd))
        .with_url("setup://localhost/");
    #[cfg(windows)]
    {
        use wry::WebViewBuilderExtWindows;
        b.with_browser_accelerator_keys(false).with_default_context_menus(true).build(window)
    }
    #[cfg(not(windows))]
    {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        b.build_gtk(window.default_vbox().unwrap())
    }
}

fn main() {
    let typed = os::line();
    if let Some(s) = plan::switches(&typed) {
        std::process::exit(os::pass_on(s));
    }
    if !os::first() {
        return;
    }
    // The plain setup gets what is missing here, and it needs no page to be shown.
    if !os::has_web() {
        return os::plain();
    }

    let events = EventLoopBuilder::<Do>::with_user_event().build();
    let line = Line(events.create_proxy());
    #[allow(unused_mut)]
    let mut b = WindowBuilder::new()
        .with_title("OpenShip Setup")
        .with_inner_size(LogicalSize::new(SIZE.0, SIZE.1))
        .with_resizable(false)
        .with_maximizable(false)
        .with_decorations(false)
        .with_visible(false);
    #[cfg(windows)]
    {
        use tao::platform::windows::{IconExtWindows, WindowBuilderExtWindows};
        b = b.with_undecorated_shadow(true).with_window_icon(tao::window::Icon::from_resource(1, None).ok());
    }
    let Ok(window) = b.build(&events) else { return os::plain() };
    if let Some(m) = window.current_monitor().or(window.primary_monitor()) {
        let (s, p, k) = (m.size(), m.position(), m.scale_factor());
        let mid = |from: i32, whole: u32, own: f64| from + ((whole as f64 - own * k) / 2.0) as i32;
        window.set_outer_position(tao::dpi::PhysicalPosition::new(mid(p.x, s.width, SIZE.0), mid(p.y, s.height, SIZE.1)));
    }
    os::round(&window);

    let folder = std::env::temp_dir().join(format!("OpenShip-setup-{}", std::process::id())).join("page");
    let mut keep = WebContext::new(Some(folder.clone()));
    let Ok(view) = view(&window, &mut keep, line.clone(), os::look()) else { return os::plain() };
    // It shows once the page is drawn, so nothing flashes. If the page never answers, the plain setup takes over.
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(20));
        if !READY.load(Ordering::Relaxed) {
            os::plain();
            line.send(Do::Quit);
        }
    });

    let mut view = Some(view);
    events.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(Do::Say(js)) => {
                if let Some(v) = &view {
                    let _ = v.evaluate_script(&js);
                }
            }
            Event::UserEvent(Do::Show) => {
                READY.store(true, Ordering::Relaxed);
                window.set_visible(true);
                window.set_focus();
                if let Some(v) = &view {
                    let _ = v.focus();
                }
            }
            Event::UserEvent(Do::Hide) => window.set_minimized(true),
            Event::UserEvent(Do::Drag) => drop(window.drag_window()),
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } if WORKING.load(Ordering::Relaxed) => {}
            Event::UserEvent(Do::Quit) | Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                window.set_visible(false);
                view = None;
                os::web(&folder);
                *flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}
static READY: AtomicBool = AtomicBool::new(false);
