//! More monitors. Every screen is a window of its own with table.html in it. What each one shows, and on which monitor,
//! is one setting, "screens", a list that ui/screens.js writes. Here only the windows are opened and put in their place.
use crate::{App, Out, St};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, Monitor, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub const MOST: usize = 12;

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
struct One {
    id: u32,
    /// The monitor it belongs on, by the name that Windows gives it. Empty for the next free one.
    at: String,
    /// False for a window that can be moved about.
    full: bool,
}

#[derive(Serialize)]
pub struct Place {
    at: String,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    /// The app's own window is on this one.
    here: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Screens {
    monitors: Vec<Place>,
    /// Which screens are open.
    open: Vec<u32>,
    conf: String,
    size_unit: String,
    weight_unit: String,
    words_off: String,
}

/// How much there is to do, for a screen that shows nothing but that. Everything that waits to be packed counts, whether
/// it is on the list that is being packed or not.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Left {
    pub orders: usize,
    pub today: usize,
    pub late: usize,
    pub hold: usize,
    /// Packed since midnight.
    pub done: usize,
    /// Per store, the most first.
    pub stores: Vec<(String, usize)>,
}

impl crate::db::Db {
    /// `open` are the ones on the packing list that aren't packed. A label makes an order count as shipped, and it
    /// still has to go in its box.
    pub fn orders_left(&self, today: &str, open: &[i64]) -> anyhow::Result<Left> {
        let mine = if self.mockup() { "store='sample'" } else { "store<>'sample'" };
        let one = |what: &str| -> anyhow::Result<usize> { Ok(self.conn.query_row(&format!("SELECT COUNT(*) FROM orders WHERE joined=0 AND {mine} AND {what}"), [], |r| r.get::<_, i64>(0))? as usize) };
        let mut l = Left { hold: one("status='hold'")?, done: one(&format!("packed=1 AND substr(packed_at,1,10)='{}'", today.replace('\'', "")))?, ..Default::default() };
        let mut q = self.conn.prepare(&format!("SELECT due,CASE WHEN store='sample' THEN via ELSE store END FROM orders WHERE (status='ready' OR status='shipped' AND id IN ({})) AND packed=0 AND joined=0 AND {mine}", open.iter().map(i64::to_string).collect::<Vec<_>>().join(",")))?;
        for r in q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (due, store) = r?;
            l.orders += 1;
            // Stores say it with a time zone, and the day that counts is the one here.
            let day = chrono::DateTime::parse_from_rfc3339(&due).map_or_else(|_| due.chars().take(10).collect(), |d| d.with_timezone(&chrono::Local).format("%Y-%m-%d").to_string());
            if day.len() == 10 && day.as_str() <= today {
                if day == today { l.today += 1 } else { l.late += 1 }
            }
            let name = if store == "hand" { "Typed in" } else { crate::stores::name(&store) };
            match l.stores.iter_mut().find(|s| s.0 == name) {
                Some(s) => s.1 += 1,
                None => l.stores.push((name.to_string(), 1)),
            }
        }
        l.stores.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        Ok(l)
    }
}

/// Shows the panel for changing a screen on that screen.
#[tauri::command(async)]
pub fn screen_edit(app: AppHandle, id: u32) -> Out<()> {
    if let Some(w) = app.get_webview_window(&label(id)) {
        let _ = w.set_focus();
        let _ = app.emit("edit", id);
    }
    Ok(())
}

#[tauri::command(async)]
pub fn orders_left(s: St) -> Out<Left> {
    let open: Vec<i64> = s.station.run.lock().unwrap().as_ref().map(|r| r.stops.iter().filter(|x| !x.done).flat_map(|x| x.ids()).collect()).unwrap_or_default();
    crate::say(s.with(|d| d.orders_left(&chrono::Local::now().format("%Y-%m-%d").to_string(), &open)))
}

/// The setting as it stands. Before there were more than two monitors, it was one choice.
fn conf(s: &App) -> String {
    let all = s.with(|d| d.settings()).unwrap_or_default();
    match all.get("screens") {
        Some(v) if serde_json::from_str::<Vec<One>>(v).is_ok() => v.clone(),
        _ => {
            let shows = if all.get("secondShows").is_some_and(|v| v == "list") { "group" } else { "board" };
            format!(r#"[{{"id":1,"at":"","full":true,"shows":["{shows}"]}}]"#)
        }
    }
}
fn wanted(s: &App) -> Vec<One> {
    let mut all: Vec<One> = serde_json::from_str(&conf(s)).unwrap_or_default();
    all.retain(|o| o.id > 0);
    all.truncate(MOST);
    all
}

fn label(id: u32) -> String {
    format!("screen-{id}")
}
fn opened(app: &AppHandle) -> Vec<(u32, WebviewWindow)> {
    let mut all: Vec<_> = app.webview_windows().into_iter().filter_map(|(l, w)| Some((l.strip_prefix("screen-")?.parse().ok()?, w))).collect();
    all.sort_by_key(|(id, _)| *id);
    all
}

fn name(m: &Monitor) -> String {
    let p = m.position();
    m.name().filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| format!("{},{}", p.x, p.y))
}
fn monitors(app: &AppHandle) -> (Vec<Monitor>, String) {
    let Some(main) = app.get_webview_window("main") else { return (vec![], String::new()) };
    let mut all = main.available_monitors().unwrap_or_default();
    all.sort_by_key(|m| (m.position().x, m.position().y));
    (all, main.current_monitor().ok().flatten().map(|m| name(&m)).unwrap_or_default())
}

/// The monitor for a screen: the one it was given, or else the first that has neither the app nor another screen on it.
fn pick(want: &str, all: &[String], here: &str, taken: &[String]) -> Option<usize> {
    let free = |n: &String| n != here && !taken.contains(n);
    all.iter().position(|n| !want.is_empty() && n == want).or_else(|| all.iter().position(free))
}

/// Puts a window where it belongs. One that is there already stays as it is.
fn put(app: &AppHandle, w: &WebviewWindow, one: &One) {
    let (all, here) = monitors(app);
    let names: Vec<String> = all.iter().map(name).collect();
    let on = |w: &WebviewWindow| w.current_monitor().ok().flatten().map(|m| name(&m)).unwrap_or_default();
    let mut taken: Vec<String> = opened(app).iter().filter(|(id, _)| *id != one.id).map(|(_, w)| on(w)).collect();
    // One that isn't open yet still has its monitor.
    taken.extend(wanted(&app.state::<App>()).into_iter().filter(|o| o.id != one.id).map(|o| o.at));
    let m = pick(&one.at, &names, &here, &taken).map(|n| (&all[n], &names[n]));
    let full = w.is_fullscreen().unwrap_or(false);
    // On the monitor with the app it would cover the app, so there it only fills it when it was put there.
    match m {
        Some((m, n)) if one.full => {
            if full && on(w) == *n {
                return;
            }
            let _ = w.set_fullscreen(false);
            let _ = w.set_position(*m.position());
            let _ = w.set_fullscreen(true);
        }
        _ => {
            if full {
                let _ = w.set_fullscreen(false);
            }
            if let Some((m, _)) = m.filter(|(_, n)| full || on(w) != **n) {
                let (p, s) = (m.position(), m.size());
                let _ = w.set_size(tauri::PhysicalSize::new(s.width * 8 / 10, s.height * 8 / 10));
                let _ = w.set_position(tauri::PhysicalPosition::new(p.x + s.width as i32 / 10, p.y + s.height as i32 / 10));
            }
        }
    }
}

fn open(app: &AppHandle, one: &One) -> Result<(), String> {
    if let Some(w) = app.get_webview_window(&label(one.id)) {
        let _ = w.unminimize();
        put(app, &w, one);
        let _ = w.set_focus();
        return Ok(());
    }
    let w = WebviewWindowBuilder::new(app, label(one.id), WebviewUrl::App(format!("table.html?screen={}", one.id).into()))
        .title("OpenShip screen")
        .inner_size(1000.0, 680.0)
        .min_inner_size(260.0, 240.0)
        .build()
        .map_err(|e| e.to_string())?;
    put(app, &w, one);
    Ok(())
}

/// The setting changed: every screen draws itself again, and moves when it has to.
pub fn changed(app: &AppHandle) {
    let s = app.state::<App>();
    let _ = app.emit("screens", conf(&s));
    let all = wanted(&s);
    for (id, w) in opened(app) {
        match all.iter().find(|o| o.id == id) {
            Some(o) => put(app, &w, o),
            None => {
                let _ = w.close();
            }
        }
    }
}

#[tauri::command(async)]
pub fn screens_now(app: AppHandle, s: St) -> Screens {
    let (all, here) = monitors(&app);
    let monitors = all.iter().map(|m| Place { at: name(m), x: m.position().x, y: m.position().y, w: m.size().width, h: m.size().height, here: name(m) == here }).collect();
    let set = s.with(|d| d.settings()).unwrap_or_default();
    let unit = |k: &str| set.get(k).cloned().unwrap_or_default();
    Screens { monitors, open: opened(&app).into_iter().map(|o| o.0).collect(), conf: conf(&s), size_unit: unit("sizeUnit"), weight_unit: unit("weightUnit"), words_off: unit("wordsOff") }
}

/// Opens or closes one screen, or without a number all of them.
#[tauri::command(async)]
pub fn screen_open(app: AppHandle, s: St, id: Option<u32>, on: bool) -> Out<Vec<u32>> {
    if on {
        let main = app.get_webview_window("main");
        for one in wanted(&s).iter().filter(|o| id.is_none_or(|id| id == o.id)) {
            open(&app, one)?;
        }
        // The app keeps the keyboard, for typing and for scanners.
        if let Some(m) = main {
            let _ = m.set_focus();
        }
        Ok(opened(&app).into_iter().map(|o| o.0).collect())
    } else {
        let all = opened(&app);
        for (_, w) in all.iter().filter(|o| id.is_none_or(|id| id == o.0)) {
            let _ = w.close();
        }
        Ok(all.into_iter().map(|o| o.0).filter(|o| id.is_some_and(|id| id != *o)).collect())
    }
}

/// Shows on every monitor which one it is, for a moment.
#[tauri::command(async)]
pub fn screens_point(app: AppHandle) -> Out<()> {
    let (all, _) = monitors(&app);
    // A screen that fills its monitor may cover the little window, so it shows the number itself.
    let on = |w: &WebviewWindow| w.is_fullscreen().unwrap_or(false).then(|| w.current_monitor().ok().flatten()).flatten().map(|m| name(&m));
    let filled: Vec<(u32, String)> = opened(&app).iter().filter_map(|(id, w)| Some((*id, on(w)?))).collect();
    let _ = app.emit("point", filled.iter().filter_map(|(id, at)| Some((*id, all.iter().position(|m| name(m) == *at)? + 1))).collect::<Vec<_>>());
    for (n, m) in all.iter().enumerate() {
        if filled.iter().any(|(_, at)| *at == name(m)) {
            continue;
        }
        let side = (m.size().width.min(m.size().height) / 3) as i32;
        let at = tauri::PhysicalPosition::new(m.position().x + (m.size().width as i32 - side) / 2, m.position().y + (m.size().height as i32 - side) / 2);
        let l = format!("point-{}", n + 1);
        if app.get_webview_window(&l).is_some() {
            continue;
        }
        let w = WebviewWindowBuilder::new(&app, &l, WebviewUrl::App(format!("table.html?point={}", n + 1).into()))
            .title("OpenShip")
            .inner_size(300.0, 300.0)
            .decorations(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .focused(false)
            .build()
            .map_err(|e| e.to_string())?;
        let _ = w.set_position(at);
        let _ = w.set_size(tauri::PhysicalSize::new(side as u32, side as u32));
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(3000));
            let _ = w.close();
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_screen_finds_its_monitor() {
        let all: Vec<String> = ["A", "B", "C"].map(String::from).into();
        let some = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(pick("C", &all, "A", &[]), Some(2));
        // Without a wish, or when the wish isn't plugged in, the next free one.
        assert_eq!(pick("", &all, "A", &[]), Some(1));
        assert_eq!(pick("", &all, "A", &some(&["B"])), Some(2));
        assert_eq!(pick("gone", &all, "B", &[]), Some(0));
        assert_eq!(pick("", &all, "A", &some(&["B", "C"])), None);
        // The app's own monitor only when it was asked for.
        assert_eq!(pick("A", &all, "A", &[]), Some(0));
        assert_eq!(pick("", &all[..1], "A", &[]), None);
    }

    #[test]
    fn reads_what_the_page_writes() {
        let v: Vec<One> = serde_json::from_str(r#"[{"id":2,"at":"\\\\.\\DISPLAY2","full":true,"shows":["board","next"],"big":120,"look":"dark"},{"id":3}]"#).unwrap();
        assert_eq!(v[0], One { id: 2, at: r"\\.\DISPLAY2".into(), full: true });
        assert_eq!((v[1].id, v[1].full), (3, false));
    }
}

#[cfg(test)]
mod left {
    use super::*;
    use crate::orders::{FromStore, Line};

    #[test]
    fn counts_what_waits() {
        let t = tempfile::tempdir().unwrap();
        let mut d = crate::db::Db::open(t.path()).unwrap();
        let o = |n: &str, due: &str| FromStore { ext: n.into(), no: n.into(), due: due.into(), lines: vec![Line { name: "Belt".into(), count: 1, ..Default::default() }], ..Default::default() };
        d.take_orders("ebay", &[o("1", "2026-05-04"), o("2", "2026-05-05"), o("3", "2026-05-09"), o("4", "")]).unwrap();
        d.take_orders("shopify", &[o("5", ""), o("6", "")]).unwrap();
        d.hold(&[6], true).unwrap();
        d.conn.execute("UPDATE orders SET packed=1, packed_at='2026-05-05 09:00:00' WHERE id=4", []).unwrap();
        // Shipped with a label, and one of the two is still on the packing list.
        d.take_orders("shopify", &[o("7", ""), o("8", "")]).unwrap();
        d.conn.execute("UPDATE orders SET status='shipped' WHERE id>6", []).unwrap();
        assert_eq!(d.orders_left("2026-05-05", &[7]).unwrap().stores, vec![("eBay".into(), 3), ("Shopify".into(), 2)]);
        assert_eq!(d.orders_left("2026-05-05", &[]).unwrap(), Left { orders: 4, today: 1, late: 1, hold: 1, done: 1, stores: vec![("eBay".into(), 3), ("Shopify".into(), 1)] });
    }
}
