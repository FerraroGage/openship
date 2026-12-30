"""The real app with three pretend monitors, one of them upright: does each screen land on its own, and fill it?
Needs a debug build, Xorg with its dummy driver, openbox, xrandr, ImageMagick and WebKitWebDriver. The picture goes into the folder given as the first argument."""
import json, os, pathlib, shutil, signal, subprocess, sys, time, urllib.request

root = pathlib.Path(__file__).resolve().parent.parent
out = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "/tmp/monitors")
shutil.rmtree(out, ignore_errors=True)
for d in ["data", "keys", "home/.config"]:
    (out / d).mkdir(parents=True)
env = {**os.environ, "DISPLAY": ":96", "HOME": str(out / "home"), "OPENSHIP_DATA": str(out / "data"), "OPENSHIP_KEYS": str(out / "keys"), "OPENSHIP_WEB": "http://127.0.0.1:9", "OPENSHIP_API": "http://127.0.0.1:9",
       "TAURI_AUTOMATION": "true", "TAURI_WEBVIEW_AUTOMATION": "true", "WEBKIT_DISABLE_COMPOSITING_MODE": "1", "LIBGL_ALWAYS_SOFTWARE": "1", "NO_PROXY": "127.0.0.1", "no_proxy": "127.0.0.1"}
logs, bad, at = open(out / "log.txt", "w"), [], "http://127.0.0.1:4447/session"
run = lambda *a: subprocess.Popen(a, env=env, stdout=logs, stderr=logs, start_new_session=True)
MONITORS = {"left": (1920, 1080, 0, 420), "middle": (2560, 1440, 1920, 240), "tall": (1080, 1920, 4480, 0)}


def eq(what, got, want):
    print("ok  " if got == want else "FAIL", what, "" if got == want else f"{got!r}, not {want!r}", flush=True)
    if got != want:
        bad.append(what)


def ask(how, url, body=None):
    r = urllib.request.Request(url, method=how, data=None if body is None else json.dumps(body).encode(), headers={"Content-Type": "application/json"})
    with urllib.request.build_opener(urllib.request.ProxyHandler({})).open(r, timeout=30) as a:
        return json.loads(a.read() or "null")["value"]


def wait(what, f, seconds=20):
    end, why = time.time() + seconds, None
    while time.time() < end:
        try:
            if v := f():
                return v
        except Exception as e:
            why = why or f"{e} {e.read() if hasattr(e, 'read') else ''}"
        time.sleep(.1)
    eq(f"waited for {what}", why, 1)


(out / "screen.conf").write_text("""Section "Device"
 Identifier "d"
 Driver "dummy"
 VideoRam 256000
EndSection
Section "Monitor"
 Identifier "m"
 HorizSync 5-1000
 VertRefresh 5-200
EndSection
Section "Screen"
 Identifier "s"
 Device "d"
 Monitor "m"
 DefaultDepth 24
EndSection
""")
procs = [run("Xorg", ":96", "-config", str(out / "screen.conf"), "-logfile", str(out / "screen.txt"), "-noreset", "-novtswitch", "-sharevts")]
try:
    time.sleep(2)
    xrandr, place = lambda *a: subprocess.run(["xrandr", *map(str, a)], env=env, stdout=logs, stderr=logs), []
    for i, (n, (w, h, x, y)) in enumerate(MONITORS.items()):
        xrandr("--newmode", n, (w + 160) * (h + 40) * 60 / 1e6, w, w + 40, w + 80, w + 160, h, h + 3, h + 8, h + 40)
        xrandr("--addmode", f"DUMMY{i}", n)
        place += ["--output", f"DUMMY{i}", "--mode", n, "--pos", f"{x}x{y}"]
    xrandr("--fb", "5560x1920", *place)
    # Asking once more is what makes the driver say that the other two are plugged in.
    xrandr("-q")
    procs += [run("openbox"), run("dbus-run-session", "--", "WebKitWebDriver", "--port=4447")]
    s = wait("the app", lambda: ask("POST", at, {"capabilities": {"alwaysMatch": {"webkitgtk:browserOptions": {"binary": str(root / "src-tauri/target/debug/openship")}}}}), 15)
    at += "/" + s["sessionId"]
    js = lambda code, *a: ask("POST", at + "/execute/sync", {"script": code, "args": list(a)})
    click = lambda q: wait(q, lambda: js("const b=document.querySelector(arguments[0]);if(!b)return false;b.click();return true", q))
    main = ask("GET", at + "/window")
    click("[data-skipsetup]")
    wait("the page", lambda: js("return !!document.querySelector('nav [data-view=pack]')"))
    js("invoke('mockup',{on:true}).then(reload).then(()=>A.packthese('all'))")
    wait("packing", lambda: js("return !!S.pack?.run"))
    js("A.monitors()")
    eq("all three are on the map", wait("the map", lambda: js("return S.scr.monitors.map(m=>[m.w,m.h,m.x,m.y])")), [list(m) for m in MONITORS.values()])
    here = js("return S.scr.monitors.findIndex(m=>m.here)")
    others = [n for n in range(3) if n != here]
    # Something on each of the other two: two things on the first, two on the second
    for n in others:
        if not js("return !!onMonitors().get(S.scr.monitors[arguments[0]].at)", n):
            js("A.monitor(S.scr.monitors[arguments[0]].at)", n)
        js("A.monitor(S.scr.monitors[arguments[0]].at)", n)
        time.sleep(.3)
        js("A.screenshow('next')")
        time.sleep(.3)
    js("A.allscreens('1')")
    want = sorted([list(MONITORS.values())[n][0], list(MONITORS.values())[n][1]] for n in others)

    def sizes():
        got = []
        for w in ask("GET", at + "/window/handles"):
            if w != main:
                ask("POST", at + "/window", {"handle": w})
                got.append(js("return [innerWidth,innerHeight]"))
        ask("POST", at + "/window", {"handle": main})
        return sorted(got)
    wait("them to fill their monitors", lambda: sizes() == want, 10)
    eq("each fills its own monitor", sizes(), want)
    time.sleep(1)
    subprocess.run(["import", "-window", "root", str(out / "all.png")], env=env, stdout=logs, stderr=logs)
    js("invoke('screens_point').catch(e => { window.pointWhy = String(e); })")
    # The little window only where the app is. The two others show the number themselves.
    eq("the app's monitor gets its number", wait("the number", lambda: len(ask("GET", at + "/window/handles")) == 4, 6), True)
    eq("without an error", js("return window.pointWhy ?? null"), None)
    time.sleep(.8)
    subprocess.run(["import", "-window", "root", str(out / "numbers.png")], env=env, stdout=logs, stderr=logs)
    time.sleep(3)
    eq("the numbers go away again", len(ask("GET", at + "/window/handles")), 3)
    # This one beside the one just packed, for a look from across the room
    for n in others:
        js("A.monitor(S.scr.monitors[arguments[0]].at)", n)
        time.sleep(.3)
        js("const o=picked();o.shows=['last'];keepScreens()")
        time.sleep(.3)
    js("A.shut()")
    first = js("return S.pack.run.stops[0].things.map(t=>t.nick)")
    for _ in range(2):
        js("invoke('pack_do',{what:'next'}).catch(()=>0)")
        time.sleep(.5)
    wait("the next group", lambda: js("return S.pack.run.at") == 1)
    eq("the first one was the last to be packed", js("return S.pack.run.stops[0].turn"), 1)
    time.sleep(1)
    pages = []
    for w in ask("GET", at + "/window/handles"):
        if w != main:
            ask("POST", at + "/window", {"handle": w})
            pages.append(js("return [...document.querySelectorAll('.pair section')].map(e=>e.innerText)"))
            eq("nothing is cut off", js("return [...document.querySelectorAll('.part,.pair section,.nick b,.wbox')].filter(e=>e.scrollWidth>e.clientWidth+2||e.scrollHeight>e.clientHeight+6).map(e=>e.className||e.tagName)"), [])
    ask("POST", at + "/window", {"handle": main})
    eq("both show two halves", [len(p) for p in pages], [2, 2])
    eq("with its short name under Just packed", all(first[0] in p[1] and "Just packed" in p[1] for p in pages), True)
    subprocess.run(["import", "-window", "root", str(out / "pair.png")], env=env, stdout=logs, stderr=logs)
    # Everything that waits as one number, and changing a screen where it hangs
    js("A.monitors()")
    time.sleep(.5)
    js("A.monitor(S.scr.monitors[arguments[0]].at)", others[0])
    time.sleep(.3)
    js("A.spot('ready:1')")
    time.sleep(.6)
    left, screen = js("return S.orders.filter(o=>o.status==='ready'&&!o.packed&&!o.joined).length"), None
    js("A.screenedit()")
    time.sleep(1)
    for w in ask("GET", at + "/window/handles"):
        if w != main:
            ask("POST", at + "/window", {"handle": w})
            if js("return !!document.querySelector('.total')"):
                screen = w
                break
    eq("the total stands on it", wait("the number", lambda: js("return document.querySelector('.total').textContent")), str(left))
    eq("the panel opened there", js("return !document.getElementById('side').hidden"), True)
    panels = 0
    for w in ask("GET", at + "/window/handles"):
        ask("POST", at + "/window", {"handle": w})
        panels += js("const s=document.getElementById('side');return s&&!s.hidden?1:0")
    eq("and on no other screen", panels, 1)
    ask("POST", at + "/window", {"handle": screen})
    js("document.querySelector('[data-spot=\"add:next\"]').click()")
    js("const i=document.querySelector('[data-spothead=\"left:0\"]');i.value='Still to pack';i.dispatchEvent(new Event('change',{bubbles:true}))")
    time.sleep(.6)
    eq("its new heading", js("return document.querySelector('.s-left h3').textContent"), "Still to pack")
    subprocess.run(["import", "-window", "root", str(out / "edit.png")], env=env, stdout=logs, stderr=logs)
    js("document.querySelector('[data-done]').click()")
    ask("POST", at + "/window", {"handle": main})
    eq("the app knows it too", js("const o=picked();return [o.shows,o.opts.left.heads]"), [["left", "next"], ["Still to pack"]])
    for _ in range(2):
        js("invoke('pack_do',{what:'next'}).catch(()=>0)")
        time.sleep(.5)
    ask("POST", at + "/window", {"handle": screen})
    now = js("return invoke('orders_left').then(l=>l.orders)")
    eq("it goes down while packing", now < left and wait("the new number", lambda: js("return document.querySelector('.total').textContent") == str(now), 6), True)
    ask("POST", at + "/window", {"handle": main})
    # After the label the next one comes by itself, and the end says how it went
    js("setting('autoNext','1')")
    time.sleep(.4)
    # A group that lacks a serial number stays, so back to one that has all it needs
    js("invoke('pack_jump',{to:S.pack.run.stops.findIndex(s=>s.parcel&&s.boxes.every(b=>!b.lacks))})")
    time.sleep(.6)
    was = js("return S.pack.run.at")
    js("invoke('pack_do',{what:'print'}).catch(()=>0)")
    eq("on to the next after the label", wait("the next one", lambda: js("return S.pack.run.at") != was, 8), True)
    eq("and that one is packed", js("return S.pack.run.stops[arguments[0]].done", was), True)
    js("A.view('orders')")
    for want in ["all", "none", "all"]:
        click("#all")
        time.sleep(.3)
        eq(f"pressing the top box picks {want}", js("return [S.picked.size===(arguments[0]?seen().length:0),document.getElementById('all').checked]", want == "all"), [True, want == "all"])
    click(".split [data-none]")
    time.sleep(.3)
    eq("Deselect all lets go of them", js("return S.picked.size"), 0)
    js("A.view('pack')")
    js("A.monitors()")
    time.sleep(.5)
    js("A.allscreens('')")
    wait("only the app", lambda: len(ask("GET", at + "/window/handles")) == 1)
    ask("DELETE", at)
finally:
    for p in reversed(procs):
        try:
            os.killpg(p.pid, signal.SIGTERM)
        except ProcessLookupError:
            pass
print("ALL GOOD" if not bad else f"{len(bad)} WRONG: {bad}")
sys.exit(bool(bad))
