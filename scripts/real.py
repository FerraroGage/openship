"""Uses the real app from end to end, on a pretend screen, with pretend stores, microphone and speaker.
Needs a debug build, xvfb and WebKitWebDriver. The voice part needs the voice files in OPENSHIP_VOICE and
recordings of the commands in CLIPS. Pictures and the log go into the folder given as the first argument."""
import base64, json, os, pathlib, shutil, signal, subprocess, sys, time, urllib.request

root = pathlib.Path(__file__).resolve().parent.parent
# The screens are inside the program, so an old build would be tested without anyone noticing.
program = pathlib.Path(os.environ.get("PROGRAM") or root / "src-tauri/target/debug/openship")
built = program.stat().st_mtime
if late := [f.name for d in ("ui", "src-tauri/src") for f in (root / d).rglob("*") if f.is_file() and f.stat().st_mtime > built]:
    raise SystemExit(f"Run cargo build first: {', '.join(late[:5])} changed since the last one.")
out = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "/tmp/real")
clips = os.environ.get("CLIPS")
shutil.rmtree(out, ignore_errors=True)
# Two microphones and two pairs of speakers. sound.rs says what the little files in a microphone's folder do.
for d in ["data", "keys", "mic/Camera", "mic/Headset", "speakers/Headset", "speakers/Monitor", "home/Downloads"]:
    (out / d).mkdir(parents=True)
MIC, CAM = out / "mic/Headset", out / "mic/Camera"
for n, t in [("Headset/level", "0.05"), ("Headset/noise", "0.00002"), ("Camera/level", "0.3"), ("Camera/noise", "0.03")]:
    (out / "mic" / n).write_text(t)
os.environ["NO_PROXY"] = os.environ["no_proxy"] = "127.0.0.1,localhost"
env = {**os.environ, "HOME": str(out / "home"), "XDG_DOWNLOAD_DIR": str(out / "home/Downloads"), "OPENSHIP_DATA": str(out / "data"), "OPENSHIP_KEYS": str(out / "keys"), "OPENSHIP_EBAY_KEYS": str(out / "keys/ebay"),
       "OPENSHIP_WEB": "http://127.0.0.1:9911", "OPENSHIP_EBAY": "http://127.0.0.1:9911/ebay", "OPENSHIP_API": "http://127.0.0.1:9911/none", "OPENSHIP_MIC": str(out / "mic"), "OPENSHIP_SPEAKER": str(out / "speakers"),
       "TAURI_AUTOMATION": "true", "TAURI_WEBVIEW_AUTOMATION": "true", "WEBKIT_DISABLE_COMPOSITING_MODE": "1", "LIBGL_ALWAYS_SOFTWARE": "1"}
(out / "home/.config").mkdir()
(out / "home/.config/user-dirs.dirs").write_text('XDG_DOWNLOAD_DIR="$HOME/Downloads"\n')
(out / "keys/ebay").write_text(json.dumps({"id": "a", "secret": "b", "ru_name": "c", "refresh": "d"}))
logs = open(out / "log.txt", "w")
run = lambda *a: subprocess.Popen(a, env=env, stdout=logs, stderr=logs, start_new_session=True)
bad = []


def eq(what, got, want):
    ok = got == want if not callable(want) else want(got)
    print("ok  " if ok else "FAIL", what, "" if ok else repr(got)[:600], flush=True)
    if not ok:
        bad.append(what)


def ask(how, url, body=None):
    r = urllib.request.Request(url, method=how, data=None if body is None else json.dumps(body).encode(), headers={"Content-Type": "application/json"})
    with urllib.request.build_opener(urllib.request.ProxyHandler({})).open(r, timeout=60) as a:
        return json.loads(a.read() or "null")


def wait(what, f, seconds=15):
    end = time.time() + seconds
    while time.time() < end:
        try:
            v = f()
            if v:
                return v
        except Exception:
            pass
        time.sleep(.05)
    eq(f"waited for {what}", "nothing", 1)


class App:
    def __init__(self):
        s = wait("the app", lambda: ask("POST", "http://127.0.0.1:4445/session", {"capabilities": {"alwaysMatch": {"webkitgtk:browserOptions": {"binary": str(program)}}}}), 40)
        self.at = f"http://127.0.0.1:4445/session/{s['value']['sessionId']}"
        self.main = ask("GET", self.at + "/window")["value"]
    def js(self, code, *args): return ask("POST", self.at + "/execute/sync", {"script": code, "args": list(args)})["value"]
    def text(self, q): return self.js("return document.querySelector(arguments[0])?.innerText ?? null", q)
    def click(self, q):
        wait(q, lambda: self.js("const b=document.querySelector(arguments[0]);if(!b||b.disabled)return false;b.click();return true", q))
        time.sleep(.15)
    def fill(self, q, v): self.js("const e=document.querySelector(arguments[0]);e.focus();e.value=arguments[1];e.dispatchEvent(new Event('input',{bubbles:true}));e.dispatchEvent(new Event('change',{bubbles:true}))", q, v); time.sleep(.08)
    def shot(self, n): (out / f"{n}.png").write_bytes(base64.b64decode(ask("GET", self.at + "/screenshot")["value"]))
    # One page of Settings. The others aren't on the screen then.
    # Every drop-down on it is open, so that what is inside can be pressed.
    def part(self, name): self.js("A.part(GROUPS.indexOf(arguments[0]));document.querySelectorAll('.fold:not(.open)>.foldh').forEach(b=>b.click())", name)
    def toast(self, has): return wait(f"“{has}”", lambda: has in (self.text("#toast") or ""))
    def pack(self): return self.js("return S.pack")
    def close(self): ask("DELETE", self.at)


said = lambda: ask("GET", "http://127.0.0.1:9911/log")
procs = [run("Xvfb", ":97", "-screen", "0", "1400x900x24")]
env["DISPLAY"] = ":97"
time.sleep(1)
procs += [run("dbus-run-session", "--", "WebKitWebDriver", "--port=4445"), run(sys.executable, str(root / "scripts/standins.py"))]
try:
    a = App()
    wait("the setup", lambda: a.text("#setup h1"))
    eq("the first time, the setup is there", a.text("#setup h1"), "Welcome to OpenShip")
    time.sleep(1.8)
    a.shot("setup")
    a.click("[data-skipsetup]")
    wait("the first screen", lambda: a.text(".hero"))
    eq("skipping it is kept", a.js("return !document.querySelector('#setup') && S.settings.setup"), "done")
    eq("welcomes", a.text(".hero h2"), "Welcome to OpenShip")
    eq("nothing made up is there", a.js("return [S.orders.length,S.items.length,!!document.querySelector('[data-practice],#mock')]"), [0, 0, False])
    a.click("nav [data-view=set]")
    a.part("Advanced")
    a.js("document.querySelector('#set-mockup').click()")
    a.toast("Mockup mode is on")
    eq("the bar says so", a.text("#mock"), lambda t: "made up" in t)
    a.click("nav [data-view=home]")
    eq("sample orders and parts", a.js("return [S.orders.filter(o=>o.store==='sample').length,S.items.length]"), [71, 14])
    a.shot("home")

    # Packing in the made-up shop: a typed “print it” prints on the screen, and nowhere else
    a.click("nav [data-view=pack]")
    a.click(".hero [data-packthese]")
    wait("the list", lambda: a.pack()["run"])
    a.fill("#typed", "print it")
    a.js("document.querySelector('#type').requestSubmit()")
    eq("a pretend label comes out", wait("the label", lambda: a.text("#paper p")), lambda t: "pretend label" in t)
    time.sleep(1.6)
    a.shot("pretend-label")
    eq("and none in Downloads", list((out / "home/Downloads").iterdir()), [])
    a.click("[data-endpack]")
    a.click("#mock button")
    a.toast("Mockup mode is off")
    eq("the made-up shop is gone", a.js("return [S.orders.filter(o=>o.store==='sample').length,S.items.length,!!document.querySelector('#mock')]"), [0, 0, False])

    # Stores
    a.click("nav [data-view=stores]")
    eq("eBay is linked", a.js("return S.stores.find(s=>s.id==='ebay').linked"), True)
    for store, keys in [("shopify", {"shop": "my-shop", "id": "i", "secret": "s"}), ("walmart", {"id": "i", "secret": "wrong"}), ("amazon", {"id": "i", "secret": "s", "refresh": "r"})]:
        a.click(f"[data-connect={store}]")
        for k, v in keys.items():
            a.fill(f"#k-{k}", v)
        a.click("[data-link]")
        if store == "walmart":
            # Walmart's keys travel in a header, so the stand-in takes any.
            pass
        wait(f"{store} to connect", lambda: a.js("return S.stores.find(s=>s.id===arguments[0]).linked && !S.busy", store))
    a.click("[data-connect=shopify]") if False else None
    a.click("nav [data-view=stores]")
    a.shot("stores")
    eq("orders from four stores", sorted(a.js("return S.orders.map(o=>o.store)")), ["amazon", "ebay", "shopify", "shopify", "shopify", "walmart"])
    eq("matching orders, whatever store", a.js("return together(S.orders).map(g=>g.length)"), [4, 1, 1])

    # Postage. The key looks like a real one, but it only ever reaches the stand-in.
    a.click("nav [data-view=stores]")
    a.click("[data-connect=shippo]")
    a.fill("#k-key", "nonsense")
    a.click("[data-link]")
    eq("a wrong key is named", wait("the reason", lambda: a.text("#dlg .warn")), lambda t: "shippo_live_" in t)
    a.fill("#k-key", "shippo_live_standin")
    a.click("[data-link]")
    a.toast("Postage is ready")
    a.click("nav [data-view=set]")
    a.part("Shipping")
    wait("the settings", lambda: a.text(".setp"))
    for k, v in {"name": "Test Shop", "street1": "1 Example Way", "city": "Boise", "state": "ID", "zip": "83702", "phone": "5550100", "email": "shop@example.com"}.items():
        a.fill(f"#fr-{k}", v)
    a.js("document.querySelector('#ship').value='pdf';document.querySelector('#ship').dispatchEvent(new Event('input',{bubbles:true}))")
    time.sleep(.3)
    a.shot("settings")

    # Buying for one order by hand
    a.click("nav [data-view=orders]")
    a.js("[...document.querySelectorAll('tr[data-o]')].find(r=>r.innerText.includes('1003')).click()")
    a.click("[data-price]")
    a.toast("weighs first")
    a.fill("#oz", "6")
    # With USPS connected and the check on, an address that it writes another way comes first
    a.click("nav [data-view=stores]")
    a.click("[data-connect=usps]")
    a.fill("#k-id", "i")
    a.fill("#k-secret", "wrong")
    a.click("[data-link]")
    eq("a wrong USPS key is named", wait("the reason", lambda: a.text("#dlg .warn")), lambda t: "USPS doesn't take that key" in t)
    a.fill("#k-secret", "s")
    a.click("[data-link]")
    a.toast("USPS is connected")
    a.shot("stores-carriers")
    a.js("return setting('checkAddress',1)")
    a.click("nav [data-view=orders]")
    # A picture for everything on every order: the stores' own, also of what isn't in the list of products
    a.click("[data-orderview=most]")
    wait("a picture of every part", lambda: a.js("const p = [...document.querySelectorAll('.mlines .pic')]; return p.length === 6 && p.every(x => x.querySelector('img')?.naturalWidth > 1)"), 40)
    a.shot("orders-most")
    a.js("window.lp = {}; for (const o of S.orders) if (['ebay', 'amazon'].includes(o.store)) call('line_photo', { id: o.id, n: 0 }).then(u => { lp[o.store] = (u || '').slice(0, 15); }, e => { lp[o.store] = String(e); })")
    eq("eBay's and Amazon's pictures of the listing", wait("both pictures", lambda: a.js("return Object.keys(lp).length === 2 && lp")), {"ebay": "data:image/jpeg", "amazon": "data:image/jpeg"})
    eq("asked for by the listing's number", (any("legacy_item_id=1100" in str(x) or "get_item_by_legacy_id" in str(x) for x in said()), any("/catalog/2022-04-01/items/B0STANDIN1" in str(x) for x in said())), (True, True))
    a.click("[data-orderview='']")
    a.js("[...document.querySelectorAll('tr[data-o]')].find(r=>r.innerText.includes('1003')).click()")
    a.fill("#oz", "6")
    a.click("[data-price]")
    a.toast("Look at the address of order #1003")
    eq("both addresses are shown", wait("the suggestion", lambda: a.text(".side .dup")), lambda t: "83702" in t and "83704-1234" in t and "1003 EXAMPLE ST" in t)
    eq("nothing changed by itself", a.js("return S.orders.find(o=>o.no==='#1003').to.zip"), "83702")
    eq("no price before that is settled", [x for x in said() if x[1] == "/shippo/shipments/"], [])
    a.shot("address")
    a.click("[data-takeaddress]")
    a.toast("The address is changed here")
    eq("the new one is in", a.js("return S.orders.find(o=>o.no==='#1003').to.zip"), "83704-1234")
    a.js("return setting('checkAddress',0)")
    a.click("[data-price]")
    eq("the price", wait("a price", lambda: a.text(".bill strong")), "$5.40")
    eq("priced for the new address", [x[3]["address_to"]["zip"] for x in said() if x[1] == "/shippo/shipments/"], ["83704-1234"])
    eq("every carrier's price", [t.replace("\n", " ").strip() for t in a.js("return [...document.querySelectorAll('.rates button')].map(b=>b.innerText)")], ["UPS Ground Saver 5 days, Cheapest $5.15", "USPS Ground Advantage 4 days $5.40", "FedEx Home Delivery 3 days $8.35", "USPS Priority Mail 2 days, Quickest $8.95", "UPS 2nd Day Air 2 days $18.10"])
    eq("USPS's own prices", wait("them", lambda: a.text(".own")), lambda t: "commercial price" in t and "$6.05" in t and "$9.10" not in t)
    a.shot("order")
    old = a.js("return S.quote.id")
    a.click("[data-rate='USPS Priority Mail']")
    eq("another one", wait("its price", lambda: a.text(".bill strong") == "$8.95" and a.text("[data-pay]")), "Buy and print for $8.95")
    eq("the old price is gone", a.js("return invoke('buy',{quote:arguments[0]}).then(()=>'bought',String)", old), lambda t: "too old" in t)
    a.click("[data-rate='USPS Ground Advantage']")
    wait("the first one again", lambda: a.text(".bill strong") == "$5.40")
    eq("nothing is bought yet", [x for x in said() if x[0] == "POST" and "/transactions" in x[1]], [])
    a.click("[data-pay]")
    a.toast("Printing 1 label")
    eq("bought and told", wait("the label", lambda: a.js("const o=S.orders.find(o=>o.no==='#1003');return o.label.told&&[o.status,o.label.state,o.label.cost]")), ["shipped", "bought", 540])
    eq("Shopify got the number", [x[3]["variables"]["f"]["trackingInfo"]["number"] for x in said() if "fulfillmentCreate" in json.dumps(x)], ["940000000000"])
    eq("the one that was picked", [x[3]["rate"] for x in said() if x[0] == "POST" and x[1] == "/shippo/transactions/"], ["rate-1003-a"])
    wait("a PDF", lambda: list((out / "home").rglob("*.pdf")))

    # Where the parcel is
    a.click("[data-tab=shipped]")
    a.js("[...document.querySelectorAll('tr[data-o]')].find(r=>r.innerText.includes('1003')).click()")
    eq("only a label so far", a.text(".place"), "Label made")
    a.click("[data-lookfor]")
    eq("on its way", wait("the scan", lambda: a.text(".place") == "On its way" and a.js("return document.querySelector('.place').parentElement.innerText")), lambda t: "departed from the origin" in t and "Spokane, WA" in t and "Expected" in t)
    a.shot("parcel")
    a.click("[data-lookfor]")
    wait("a problem", lambda: a.text(".place") == "Problem")
    eq("asked at Shippo, by its number", [x[1] for x in said() if "/tracks/" in x[1]], ["/shippo/tracks/usps/940000000000"] * 2)
    a.js("A.sift()")
    a.js("const e=document.querySelector('#parcel');e.value='problem';e.dispatchEvent(new Event('input',{bubbles:true}))")
    eq("found with the filter", wait("the list", lambda: a.js("return document.querySelectorAll('tr[data-o]').length")), 1)
    a.click("nav [data-view=home]")
    eq("counted on Home", wait("the counts", lambda: a.text("[data-parcels=problem]")), lambda t: t.startswith("1"))
    a.shot("home-parcels")

    # Microphones. The one that Windows would use hums, and the good one is quiet.
    def play(clip, *into):
        for d in into or [MIC]:
            shutil.copy(clip, d / "x.tmp")
            os.rename(d / "x.tmp", d / "x.wav")

    a.click("nav [data-view=set]")
    a.part("Listening")
    wait("the microphones", lambda: a.js("return document.querySelectorAll('#ears .dev').length") == 3)
    a.js("document.querySelector('#ears').scrollIntoView()")
    wait("a level for both", lambda: a.js("return S.ears.bars.length===2 && S.ears.bars.every(b=>!b.shut)"))
    if clips:
        a.click("[data-findmic]")
        time.sleep(.6)
        play(f"{clips}/weighs.wav", MIC, CAM)
        a.shot("finding")
        found = wait("the best one", lambda: a.js("return S.ears.found"), 15)
        eq("the quiet one without the hum is the best", (found["best"]["name"], a.js("return S.settings.micName")), ("Headset", "Headset"))
        print("     why:", [(e["name"], round(e["points"]), e["why"]) for e in found["all"]], flush=True)
        a.shot("found")
    else:
        a.click("[data-micpick='pretend:Headset']")
    a.click("#set-micLock")
    wait("the lock", lambda: a.js("return S.settings.micLock") == "1")
    if clips and a.js("return S.voices.ready"):
        before = a.js("return JSON.stringify(S.orders.map(o=>[o.status,o.packed,o.label.state]))")
        a.click("[data-bench='1']")
        wait("the bench", lambda: a.js("return S.ears.bench"), 40)
        for clip, means in [("print", "Print the labels"), ("stray", "Not a command"), ("next", "Packed, on to the next one")]:
            n = a.js("return S.ears.tries.length")
            play(f"{clips}/{clip}.wav")
            t = wait(f"“{clip}” on the bench", lambda: a.js("return S.ears.tries.length") > n and a.js("return S.ears.tries[0]"), 14)
            eq(f"the bench understands “{clip}”", t["means"], lambda m: m.startswith(means))
            print(f"     “{t['text']}”, {t['ms']} ms after the last word", flush=True)
            eq("the time is a real one", t["ms"], lambda m: 300 < m < 6000)
        a.js("document.querySelector('#benchbox').scrollIntoView({block:'center'})")
        a.shot("bench")
        a.click("[data-bench='']")
        wait("the voice to go off", lambda: not a.pack()["voice"])
        eq("no order was touched", a.js("return getOrders().then(()=>JSON.stringify(S.orders.map(o=>[o.status,o.packed,o.label.state])))"), before)

    # Packing by voice
    a.click("nav [data-view=pack]")
    wait("the packing page", lambda: a.text(".hero"))
    a.shot("ready")
    a.click(".hero [data-packthese]")
    wait("the list", lambda: a.pack()["run"])
    eq("biggest group first", a.text(".now h2.x"), "4 orders, all the same")
    if clips and a.js("return S.voices.ready"):
        # It turns on by itself.
        wait("the voice", lambda: a.pack()["listening"], 40)
        quiet = lambda: wait("quiet", lambda: not a.pack()["speaking"], 30)

        def hear(clip, what, f, seconds=12):
            quiet()
            time.sleep(.4)
            secs = float(subprocess.check_output(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", clip])) if shutil.which("ffprobe") else 0
            t = time.time()
            play(clip)
            got = wait(f"“{what}”", f, seconds)
            if not got:
                print("     it heard", a.pack()["heard"][:3], a.pack()["saying"], flush=True)
            print(f"     “{what}” acted on {time.time() - t:.2f} s after it began", flush=True)
            return got

        c = lambda n: f"{clips}/{n}.wav"
        a.shot("listening")
        hear(c("weighs"), "it weighs fourteen ounces", lambda: (a.pack()["run"]["stops"][0]["parcel"] or {}).get("ounces") == 14)
        n = len(said())
        hear(c("print"), "print labels", lambda: a.pack()["run"]["quote"])
        eq("the price for four", a.pack()["run"]["quote"]["total"], 2160)
        eq("it names the carrier", a.pack()["saying"], lambda t: "with USPS Ground Advantage" in t)
        a.shot("asking")
        quiet()
        play(c("stray"))
        time.sleep(5)
        eq("stray talk buys nothing", (a.pack()["run"]["stops"][0]["labels"], len([x for x in said() if "/transactions" in x[1]])), ("asking", 1))
        hear(c("buy"), "pay for the labels", lambda: a.pack()["run"]["stops"][0]["labels"] == "printed")
        eq("each label once", [x for x in said() if x[0] == "TWICE"], [])
        eq("five labels in all", len([x for x in said() if x[0] == "POST" and "/transactions" in x[1]]), 5)
        hear(c("pause"), "pause", lambda: a.pack()["run"]["mode"] == "paused")
        play(c("next"))
        time.sleep(3)
        eq("paused means paused", a.pack()["run"]["at"], 0)
        hear(c("continue"), "keep going", lambda: a.pack()["run"]["mode"] == "going")
        hear(c("next"), "next one", lambda: a.pack()["run"]["at"] == 1)
        a.shot("packing")
        # A scanner is a keyboard that types fast.
        scan = lambda code: a.js("document.activeElement.blur();for(const k of [...arguments[0],'Enter'])document.body.dispatchEvent(new KeyboardEvent('keydown',{key:k,bubbles:true}))", code)
        scan("NOT-1T-99")
        wait("the wrong code", lambda: "NOT-1T-99" in (a.text(".wrong") or ""))
        eq("it says so", a.pack()["saying"], "I don't know that code.")
        scan("WPW10321304")
        wait("the right part", lambda: a.js("return !!document.querySelector('.things .n.ok')"))
        eq("a scanned part is right", (a.pack()["saying"], a.text(".wrong")), ("That's everything.", None))
        quiet()

        # Pulling cables while packing. The voice stays on the whole time.
        woe = lambda k="mic": a.pack()[k]["woe"]
        eq("the locked one is in use", (a.pack()["mic"]["name"], woe()), ("Headset", ""))
        MIC.rename(out / "mic/.Headset")
        eq("a locked one is waited for", wait("it to say so", woe), lambda t: "Headset isn't plugged in" in t and "waits" in t)
        time.sleep(1)
        a.shot("unplugged")
        quiet()
        play(c("pause"), CAM)
        time.sleep(4)
        eq("nobody else listens meanwhile", a.pack()["run"]["mode"], "going")
        (out / "mic/.Headset").rename(MIC)
        wait("it to be back", lambda: a.pack()["mic"]["name"] == "Headset" and not woe())
        hear(c("pause"), "pause, after it came back", lambda: a.pack()["run"]["mode"] == "paused")
        hear(c("continue"), "keep going", lambda: a.pack()["run"]["mode"] == "going")
        a.js("return setting('micLock',0)")
        (CAM / "noise").write_text("0.0003")
        MIC.rename(out / "mic/.Headset")
        eq("without the lock another one steps in", wait("the other one", lambda: a.pack()["mic"]["name"] == "Camera" and woe()), lambda t: "Listening with Camera" in t)
        quiet()
        # It is named as soon as it is picked, and opens a moment later.
        time.sleep(1)
        play(c("pause"), CAM)
        if not wait("“pause” through the other one", lambda: a.pack()["run"]["mode"] == "paused", 12):
            print("     it heard", a.pack()["heard"][:3], a.pack()["mic"], flush=True)
        (out / "mic/.Headset").rename(MIC)
        wait("the picked one again", lambda: a.pack()["mic"]["name"] == "Headset" and not woe())
        (MIC / "mute").touch()
        eq("one that gives no sound at all is left", wait("the other one", lambda: a.pack()["mic"]["name"] == "Camera" and woe(), 20), lambda t: "Headset gives no sound" in t)
        (MIC / "mute").unlink()
        wait("the picked one once it is heard again", lambda: a.pack()["mic"]["name"] == "Headset" and not woe())
        hear(c("continue"), "keep going", lambda: a.pack()["run"]["mode"] == "going")

        # The same with speakers, and another voice in the middle of it
        size = lambda n: sum(any(b) for b in [(out / f"speakers/{n}/spoken.raw").read_bytes()] if (out / f"speakers/{n}/spoken.raw").exists())
        first = a.pack()["speakers"]["name"]
        a.js("return setting('speaker','pretend:Monitor').then(()=>setting('speakerName','Monitor'))")
        wait("the other speakers", lambda: a.pack()["speakers"]["name"] == "Monitor")
        quiet()
        a.js("A.do('repeat')")
        wait("it to be heard there", lambda: size("Monitor"))
        (out / "speakers/Monitor").rename(out / "speakers/.Monitor")
        eq("unplugged speakers are named", wait("the reason", lambda: woe("speakers")), lambda t: "Monitor isn't plugged in" in t and "Headset" in t)
        a.shot("unplugged-speakers")
        (out / "speakers/.Monitor").rename(out / "speakers/Monitor")
        wait("them to be back", lambda: a.pack()["speakers"]["name"] == "Monitor" and not woe("speakers"))
        a.js("return setting('voice','supertonic:6').then(()=>setting('speed','1.3'))")
        a.js("A.do('repeat')")
        quiet()
        eq("still listening, with nothing to say about it", (a.pack()["listening"], a.pack()["trouble"], first), (True, "", "Headset"))
        a.js("return setting('voice','supertonic:1').then(()=>setting('speed','1.05'))")
    else:
        a.fill("#w", "14")
        a.click("[data-do=print]")
        wait("the price", lambda: a.pack()["run"]["quote"])
        eq("the price for four", a.pack()["run"]["quote"]["total"], 2160)
        eq("it names the carrier", a.pack()["saying"], lambda t: "with USPS Ground Advantage" in t)
        n = len(said())
        for words, want in [("what does UPS cost", "20 dollars and 60 cents in all, with UPS Ground Saver."), ("use FedEx", "33 dollars and 40 cents in all, with FedEx Home Delivery. To buy"), ("use USPS", "21 dollars and 60 cents in all, with USPS Ground Advantage. To buy")]:
            a.fill("#typed", words)
            a.js("document.querySelector('#type').requestSubmit()")
            wait(words, lambda: want in a.pack()["saying"])
        eq("asking about carriers buys nothing", (len([x for x in said()[n:] if "/transactions" in x[1]]), a.pack()["run"]["stops"][0]["labels"]), (0, "asking"))
        a.shot("asking")
        a.click("[data-do=buy]")
        wait("the labels", lambda: a.pack()["run"]["stops"][0]["labels"] == "printed")
        a.click("[data-do=next]")
    wait("every store to know", lambda: a.js("return (async()=>{await getOrders();return S.orders.filter(o=>o.label.told).length})()") == 5 or a.js("return S.orders.filter(o=>o.label.told).length") == 5)
    told = [x[1] for x in said() if x[0] == "POST"]
    eq("Amazon and eBay know", [any(k in t for t in told) for k in ["shipmentConfirmation", "shipping_fulfillment"]], [True] * 2)

    # An online voice, here a pretend one
    if clips and a.js("return S.voices.ready"):
        a.click("nav [data-view=set]")
        a.part("Voice")
        a.click("[data-vtab=fish]")
        a.fill("#fishkey", "wrong")
        a.click("[data-fishlink]")
        eq("a wrong key for a voice is named", wait("the reason", lambda: a.text("#vtab .warn")), lambda t: "doesn't know this key" in t)
        a.fill("#fishkey", "sk-fish-mute")
        a.click("[data-fishlink]")
        wait("a key that may not speak is named too", lambda: "tts:write" in (a.text("#vtab .warn") or ""))
        # Pasting the right one connects by itself.
        a.js("const e=document.querySelector('#fishkey');e.focus();e.value='standin-key-long-enough';e.dispatchEvent(new InputEvent('input',{bubbles:true,inputType:'insertFromPaste'}))")
        found = lambda: a.js("return [...document.querySelectorAll('[data-fishpick] b')].map(b=>b.innerText)")
        eq("the first voices come by themselves", wait("the first voices", found), ["Bad reader", "Warm storyteller", "Calm reader", "Slow reader"])
        a.click("[data-fishwho=woman]")
        wait("the women", lambda: found() == ["Bad reader", "Warm storyteller"])
        a.js("const e=document.querySelector('#fishq');e.value='calm';e.dispatchEvent(new Event('input',{bubbles:true}))")
        wait("one voice", lambda: found() == ["Calm reader"])
        a.js("document.querySelector('#vtab').scrollIntoView()")
        a.shot("voice-fish")
        a.click("[data-fishpick]")
        eq("it is picked", wait("the voice", lambda: a.js("return S.voices.voice.startsWith('fish:')&&S.voices.voice")), lambda v: bool(v))
        a.shot("voices")
        # A pasted link adds that voice.
        a.js("const e=document.querySelector('#fishq');e.value='https://fish.audio/m/'+arguments[0]+'/';e.dispatchEvent(new Event('input',{bubbles:true}))", "%032x" % 4)
        wait("the pasted one", lambda: a.js("return S.voices.voice") == "fish:" + "%032x" % 4)
        eq("both are kept", a.js("return S.voices.groups.find(g=>g.id==='fish').voices.map(v=>v.name)"), ["Calm reader", "Warm storyteller"])
        # One that is slow to begin is waited for, and one that doesn't work says why.
        a.click("[data-fishwho='']")
        wait("all of them", lambda: a.js("return [...document.querySelectorAll('[data-playvoice] ~ [data-fishpick] b')].map(b=>b.innerText).join()") == "Bad reader,Slow reader")
        a.js("A.playvoice(arguments[0])", "fish:" + "%032x" % 2)
        eq("the slow one is waited for", wait("it", lambda: a.js("return S.told?.text")), lambda t: "It works" in t and "2" in t)
        a.js("A.playvoice(arguments[0])", "fish:" + "%032x" % 3)
        eq("why the bad one stays quiet", wait("the reason", lambda: a.js("return S.told && !S.told.ok && S.told.text")), lambda t: "isn't working right now (500)" in t)
        eq("it stands on the page", a.text("#vtab").count("500") + a.js("return [...document.querySelectorAll('p.warn')].filter(p=>p.innerText.includes('500')).length"), 1)
        a.shot("voice-why")
        a.js("return A.voice(arguments[0]).then(()=>1)", "fish:" + "%032x" % 1)
        sent = lambda: [x[3]["text"] for x in said() if x[1] == "/fish/v1/tts"]
        wait("it to speak", sent)
        time.sleep(1)
        a.js("A.stop(0)")
        a.click("nav [data-view=pack]")
        wait("the group", lambda: any("in all" in t or "same" in t or "box" in t for t in sent()[3:]))
        quiet()
        a.fill("#typed", "who is it for")
        a.js("document.querySelector('#type').requestSubmit()")
        wait("the names", lambda: "Shopper" in a.pack()["saying"])
        quiet()
        eq("the online voice isn't told who", [t for t in sent() if any(w in t for w in ["Shopper", "Boise", "Tulsa", "Reno", "Duluth"])], [])
        print("     sent to be read out:", sent(), flush=True)

        # Its test, another key, and starting over
        a.click("nav [data-view=set]")
        a.part("Voice")
        a.click("[data-vtab=fish]")
        steps = lambda: a.js("return S.fish.testing||!S.fish.steps?null:S.fish.steps.map(s=>s.how)")
        a.click("#fishkeys [data-fishtest]")
        eq("everything about Fish Audio is right", wait("the test", steps), ["yes"] * 7)
        eq("the text to copy has no key in it", a.js("return fishTold()"), lambda t: "OK" in t and "standin-key" not in t and "Calm reader" in t)
        a.js("document.querySelector('#fishkeys').scrollIntoView()")
        a.shot("fish-test")
        a.click("[data-fishchange]")
        a.fill("#fishkey", "wrong")
        a.click("[data-fishlink]")
        wait("the wrong one is refused", lambda: "doesn't know this key" in (a.text("#fishkeys .warn") or ""))
        eq("the old key stays", a.js("return S.voices.groups.find(g=>g.id==='fish').ending"), "ough")
        a.fill("#fishkey", "sk-fish-broke")
        a.click("[data-fishlink]")
        wait("the new key", lambda: a.js("return !S.fish.change&&S.voices.groups.find(g=>g.id==='fish').ending"))
        a.click("#fishkeys [data-fishtest]")
        eq("the test names what is wrong", wait("the test", steps), ["yes"] * 5 + ["no"])
        eq("and says why", a.text("#fishsteps .st-no"), lambda t: "credit" in t)
        a.shot("fish-test-no")
        a.click("[data-fishforget]")
        wait("the first step", lambda: a.js("return !!document.querySelector('#fishkey')&&!document.querySelector('#fishkeys')&&S.voices.voice.startsWith('supertonic:')"))
        a.fill("#fishkey", "standin-key-long-enough")
        a.click("[data-fishlink]")
        eq("the voices are back with a key", wait("them", lambda: a.js("return S.voices.groups.find(g=>g.id==='fish').linked&&S.voices.groups.find(g=>g.id==='fish').voices.length")), 2)
        a.click("[data-fishover]")
        a.click("#dlg [data-fishreset]")
        eq("nothing of it is left", wait("the start", lambda: a.js("const g=S.voices.groups.find(g=>g.id==='fish');return !g.linked&&!S.dialog&&[g.voices.length,S.settings.fishModel||'',S.voices.voice.split(':')[0]]")), [0, "", "supertonic"])

    # The helper, here one on this computer
    a.click("nav [data-view=set]")
    a.part("Advanced")
    a.click("[data-sethelper]")
    a.click("[data-helperkind=local]")
    a.fill("#k-base", "http://127.0.0.1:9911/ai")
    a.click("[data-dohelper]")
    eq("picks the small model", wait("the helper", lambda: a.js("return S.helper?.model")), "tiny-instruct:1b")
    a.click("nav [data-view=pack]")
    wait("the list", lambda: a.text(".now"))
    a.fill("#typed", "should this go in the padded envelope")
    a.js("document.querySelector('#type').requestSubmit()")
    wait("its answer", lambda: "padded one" in a.pack()["saying"])
    told = json.dumps([x[3] for x in said() if "/chat/completions" in x[1]])
    eq("it isn't told who", [w for w in ["Shopper", "Example St", "03-10001", "112-0000001"] if w in told], [])

    # The phone
    if not a.js("return !!document.querySelector('[data-phone]')"): a.click("[data-packset]")
    a.click("[data-phone]")
    url = wait("the code", lambda: a.js("return S.dialog?.url"))
    a.shot("phone-link")
    near = "http://127.0.0.1:" + url.split(":")[2]
    get = lambda p, d=None: urllib.request.build_opener(urllib.request.ProxyHandler({})).open(urllib.request.Request(near + p, data=d, headers={"Host": url.split("/")[2]}), timeout=5).read().decode()
    at = a.pack()["run"]["at"]
    state = json.loads(get("state"))
    eq("the phone sees the list", (state["at"], "Shopper" in json.dumps(state)), (at + 1, False))
    n = len([x for x in said() if "/transactions" in x[1]])
    for w in [b"buy", b"back"]:
        try:
            get("do", w)
        except urllib.error.HTTPError:
            pass
    wait("the phone's back", lambda: a.pack()["run"]["at"] == 0)
    eq("a phone can't buy", len([x for x in said() if "/transactions" in x[1]]), n)
    (out / "phone.html").write_text(get(""))
    (out / "phone.url").write_text(near)
    a.click("[data-shut]")

    # The other monitors
    if not a.js("return !!document.querySelector('[data-monitors]')"): a.click("[data-packset]")
    a.click("[data-monitors]")
    wait("the map", lambda: a.js("return document.querySelector('.mmap [data-monitor]') && 1"))
    a.shot("monitors")
    a.click("[data-screen='1']")
    other = wait("the big screen", lambda: next((w for w in ask("GET", a.at + "/window/handles")["value"] if w != a.main), None))
    ask("POST", a.at + "/window", {"handle": other})
    eq("the board is on the second monitor", wait("the board", lambda: a.js("return [...document.querySelectorAll('.bcol h3')].map(h => h.textContent).join()")), "Not printed yet,Printed,Packed")
    time.sleep(1)
    a.shot("board")
    # Two things on it, picked on the PC's own screen
    ask("POST", a.at + "/window", {"handle": a.main})
    a.click("[data-screenshow=group]")
    ask("POST", a.at + "/window", {"handle": other})
    wait("both", lambda: a.js("return document.querySelectorAll('.part').length") == 2)
    time.sleep(.5)
    a.shot("table")
    # And one of them off again, on the screen itself
    a.js("document.body.classList.add('near')")
    a.js("document.querySelector('#bar [data-edit]').click()")
    a.js("document.querySelector('#side [data-spot=\"drop:board\"]').click()")
    eq("the group is on it alone", wait("one", lambda: a.js("return document.querySelectorAll('.part').length") == 1), True)
    a.js("document.querySelector('#side [data-done]').click()")
    ask("POST", a.at + "/window", {"handle": a.main})
    eq("the PC knows", wait("the setting", lambda: a.js("return S.scr.list[0].shows.join()") == "group"), True)
    a.click("[data-screen='']")
    wait("it closed", lambda: len(ask("GET", a.at + "/window/handles")["value"]) == 1)
    a.click("[data-shut]")
    a.click("[data-endpack]")
    a.click("nav [data-view=reports]")
    time.sleep(.3)
    a.shot("reports")

    # The setup once more, left in the middle
    a.click("nav [data-view=set]")
    a.part("Updates and data")
    a.click("[data-setupagain]")
    wait("the setup", lambda: a.text("#setup h1"))
    eq("the shop is still known", a.js("return document.querySelector('#fr-name').value"), "Test Shop")
    a.click("#setup .hello [data-onstep='1']")
    for _ in range(2):
        a.click("#setup footer [data-onstep='1']")
        time.sleep(.3)
    eq("the microphones are there", wait("them", lambda: a.js("return document.querySelectorAll('#setup #ears .dev').length")), 3)
    a.shot("setup-mic")
    a.close()

    # Everything is still there the next time
    time.sleep(1)
    a = App()
    eq("the setup goes on where it was", wait("the setup", lambda: a.text("#setup h1")), "Find your microphone")
    a.click("[data-latersetup]")
    wait("the first screen again", lambda: a.text("nav"))
    eq("and can be left for later", a.text("[data-view=setup]"), lambda t: t and "Go on with the setup" in t)
    eq("still there", wait("orders", lambda: a.js("return S.orders.length&&S.stores.length&&S.postage!=='none'&&[S.orders.length,S.settings.email,S.stores.filter(s=>s.linked).length,S.postage]")), [6, "shop@example.com", 4, "live"])

    # Sent some other way, with a number typed in. USPS itself knows about it
    a.js("return (async()=>{const o=S.orders.find(o=>o.status==='ready');await call('mark_shipped',{ids:[o.id]});await getOrders();A.go('shipped');A.o(o.id)})()")
    wait("the box for a number", lambda: a.js("return !!document.querySelector('#parcelno')"))
    a.fill("#parcelno", "9400 1000 0000 0000 0000 01")
    a.click("[data-parcelno]")
    a.click("[data-lookfor]")
    eq("USPS says where it is", wait("the scan", lambda: a.text(".place") == "Out for delivery" and a.js("return document.querySelector('.place').parentElement.innerText")), lambda t: "Boise, ID" in t and "Open at USPS" in t)
    eq("asked at USPS only", [x[3] for x in said() if "/tracking/" in x[1]], [[{"trackingNumber": "9400100000000000000001"}]])

    # Practice orders, with a key in that could really buy. Nothing may reach Shippo or a store
    n, mine = len(said()), a.js("return S.orders.length")
    a.js("return A.mockup('1').then(()=>1)")
    eq("the real orders step aside", a.js("return [S.orders.length,S.orders.every(o=>o.store==='sample'),S.items.length]"), [71, True, 14])
    a.click("nav [data-view=stores]")
    a.click("[data-practice='5']")
    wait("five more orders", lambda: a.js("return S.orders.length") == 76)
    a.click(".practice [data-packthese]")
    wait("the list", lambda: a.pack()["run"])
    a.click("[data-practice='1']")
    wait("the offer", lambda: a.text(".offer"))
    eq("it is said once", a.pack()["saying"], lambda t: "One new order" in t and t.endswith("say add it."))
    a.shot("offer")
    had = a.js("return S.pack.run.stops.reduce((n,s)=>n+s.boxes.length,0)")
    a.fill("#typed", "add it")
    a.js("document.querySelector('#type').requestSubmit()")
    wait("it on the list", lambda: a.js("return S.pack.run.stops.reduce((n,s)=>n+s.boxes.length,0)") == had + 1 and not a.text(".offer"))
    for k in range(40):
        r = a.pack()["run"]
        if r["mode"] == "finished" or any(s["labels"] == "practice" and s["done"] for s in r["stops"]):
            break
        s = r["stops"][r["at"]]
        whole = a.js("return S.orders.filter(o=>arguments[0].includes(o.id)).every(o=>o.to.street1&&o.to.zip)", [b["id"] for b in s["boxes"]])
        if s["parcel"] and s["boxes"][0]["store"] == "sample" and whole:
            a.click("[data-do=print]")
            wait("a practice label", lambda: a.pack()["run"]["stops"][r["at"]]["labels"] == "practice")
            a.click("[data-do=next]")
        else:
            a.click("[data-do=skip]")
        time.sleep(.2)
    eq("the time it was packed is kept", wait("the time", lambda: a.js("return (async()=>{await getOrders();return S.orders.filter(o=>o.packedAt).map(o=>[o.store,o.packed])})()") and a.js("return S.orders.filter(o=>o.store==='sample'&&o.packed&&o.packedAt).length")), lambda k: k >= 1)
    a.click("[data-practice='1']")
    a.js("invoke('practice',{n:20})")
    wait("one to be cancelled", lambda: "was cancelled" in a.pack()["saying"] or a.js("return S.orders.some(o=>o.store==='sample'&&o.status==='cancelled')"), 20)
    a.click("nav [data-view=stores]")
    a.click("[data-flow=busy]")
    wait("orders that keep coming", lambda: a.js("return S.flow.pace") == "busy" and a.text(".practice .go"))
    a.js("return A.mockup('0').then(()=>1)")
    wait("them to stop", lambda: a.js("return S.flow.pace===''&&!S.orders.some(o=>o.store==='sample')&&!S.items.some(i=>i.sample)"))
    eq("nothing real was asked, told or changed", ([x[1] for x in said()[n:] if "/transactions" in x[1] or "/shipments" in x[1] or x[0] == "POST" and "orders" in x[1]], a.js("return S.orders.length")), ([], mine))
    a.click("nav [data-view=reports]")
    eq("reports count the real ones", a.text(".stand"), lambda t: t and "made-up" not in t)
    a.shot("reports-real")
    a.close()
finally:
    for p in reversed(procs):
        # Together with what it started, or the port stays taken for the next time.
        os.killpg(p.pid, signal.SIGTERM)
print("ALL GOOD" if not bad else f"{len(bad)} went wrong: {bad}")
sys.exit(bool(bad))
