"""Opens the web app the way a phone does, against the real app with pretend stores and pretend postage.
It goes through every screen at the sizes of a phone, a tablet and a computer, packs, and checks that nothing can be
bought from there and that no street goes over the network. Pictures go into the folder given as the first argument.
Needs what scripts/real.py needs, and playwright-core and @sparticuz/chromium in the folder NODE_MODULES.
ONLY picks sizes, for example ONLY=p390."""
import json, os, pathlib, re, subprocess, sys, time

root = pathlib.Path(__file__).resolve().parent.parent
# The app is started exactly as in real.py: everything there up to its first step, with numbers of its own.
first = (root / "scripts/real.py").read_text().split("\ntry:\n")[0]
for was, now in [("4445", "4446"), ("9911", "9912"), ('":97"', '":98"'), ('standins.py"))', 'standins.py"), "9912")')]:
    assert was in first, was
    first = first.replace(was, now)
exec(compile(first, "real.py", "exec"))
(out / "pictures").mkdir()
spent = lambda: [x for x in said() if x[0] == "POST" and "/transactions" in x[1]]
left = re.findall(r'"(\w+)"', (root / "src-tauri/src/remote.rs").read_text().split("pub const LEFT")[1].split("];")[0])


def node(what, url, **more):
    r = subprocess.run(["node", str(root / "scripts/remote.mjs"), what, url, str(out / "pictures")], env={**os.environ, "MORE": json.dumps(more)}, capture_output=True, text=True, timeout=600)
    try:
        return json.loads(r.stdout.strip().splitlines()[-1])
    except Exception:
        return {"stopped": (r.stdout + r.stderr)[-1500:]}


try:
    a = App()
    a.click("[data-skipsetup]")
    wait("the first screen", lambda: a.text(".hero"))
    a.click("nav [data-view=stores]")
    a.click("[data-connect=shopify]")
    for k, v in {"shop": "my-shop", "id": "i", "secret": "s"}.items():
        a.fill(f"#k-{k}", v)
    a.click("[data-link]")
    wait("Shopify", lambda: a.js("return S.stores.find(s=>s.id==='shopify').linked && !S.busy"))
    a.click("nav [data-view=stores]")
    a.click("[data-connect=shippo]")
    a.fill("#k-key", "shippo_live_standin")
    a.click("[data-link]")
    a.toast("Postage is ready")
    # Settings that would let the app itself buy without asking.
    keep = lambda k, v: a.js("return setting(arguments[0], arguments[1]).then(()=>1)", k, v)
    keep("from", json.dumps({"name": "Test Shop", "street1": "77 Shop Secret Way", "city": "Boise", "state": "ID", "zip": "83799", "phone": "5550177"}))
    for k, v in {"email": "secret-shop@example.com", "limitEach": "5000", "limitDay": "900000", "shipPrinter": "pdf"}.items():
        keep(k, v)

    mock = lambda on: a.js("return A.mockup(arguments[0]).then(()=>1)", on)
    mock("1")
    a.click("nav [data-view=pack]")
    if a.js("return !!document.querySelector('[data-packmenu]')"): a.click("[data-packmenu]")
    a.click("[data-phone]")
    url = wait("the code", lambda: a.js("return S.dialog?.url"))
    a.shot("phone-link")
    a.click("[data-shut]")
    again = a.js("return invoke('phone_on').then(x=>x.url)")
    eq("the link stays the same", again, url)
    secret = a.js("return [...new Set(S.orders.flatMap(o=>[o.to.street1,o.to.street2,o.to.phone]).filter(Boolean))]")
    eq("there are streets to look for", len(secret), lambda n: n > 20)
    secret += ["77 Shop Secret Way", "5550177", "secret-shop@example.com", "shippo_live_standin", "\"limitEach\"", url.split("/")[3]]

    # Every screen, at every size
    r = node("tour", url + "app/", secret=secret, only=os.environ.get("ONLY", ""))
    eq("every screen, nothing cut off", r.get("bad", r), [])
    eq("no street, phone number, key or address of the shop went out", r.get("leaks"), [])
    eq("answers were looked at", r.get("answers", 0) > 40, True)
    print("    ", r.get("answers"), "answers,", r.get("bytes"), "bytes", flush=True)

    eq("the PC says that a phone is linked", a.js("return S.met"), True)

    # Nothing can be bought from there, whatever Settings allow here
    mock("0")
    ids = a.js("return S.orders.filter(o=>o.store==='shopify'&&o.status==='ready').map(o=>o.id)")
    n = len(spent())
    eq("the tour bought nothing", n, 0)
    a.js("return invoke('pack_start',{ids:arguments[0]}).then(()=>1)", ids)
    wait("the list", lambda: a.pack()["run"])
    a.click("nav [data-view=pack]")
    a.fill("#w", "14")
    r = node("pay", url + "app/", left=left)
    eq("everything that isn't let out is refused", r.get("refused"), {c: 403 for c in left + ["nonsense"]})
    eq("neither the button, the words nor the simple page buy", r.get("buy"), [403, 403, 200])
    eq("the phone's price waits for a yes here", a.pack()["run"]["stops"][0]["labels"], "asking")
    eq("the phone says where to buy", "Buy it on the PC." in (r.get("text") or ""), True)
    eq("nothing was bought", len(spent()), n)
    a.click("[data-do=buy]")
    wait("the labels", lambda: a.pack()["run"]["stops"][0]["labels"] == "printed")
    eq("the PC can buy it", len(spent()) > n, True)
    a.click("[data-endpack]")

    # A change on one side shows on the other
    mock("1")
    a.click("nav [data-view=items]")
    first = a.js("return S.items[0].id")
    r = node("both", url + "app/", id=first)
    eq("a change on the phone is saved", r.get("saved"), "Shelf 9")
    eq("and shows on the PC", wait("the place", lambda: a.js("return S.items.find(i=>i.id===arguments[0]).place", first) == "Shelf 9"), True)

    # Streets go out only when Settings say so
    eq("no street", a.js("return 0") or node("street", url + "app/").get("streets"), 0)
    keep("phoneAddresses", "1")
    eq("streets, once they are switched on", node("street", url + "app/").get("streets", 0) > 50, True)
    keep("phoneAddresses", "0")

    # The PC is started again while a phone looks on
    watch = subprocess.Popen(["node", str(root / "scripts/remote.mjs"), "stay", url + "app/", str(out / "pictures")], stdout=subprocess.PIPE, text=True)
    eq("a phone looks on", watch.stdout.readline().strip(), "here")
    a.close()
    time.sleep(6)
    a = App()
    wait("the first screen again", lambda: a.text("nav"))
    eq("the phone says that it lost the PC, and finds it again", json.loads(watch.stdout.readline() or "{}"), {"lost": True, "back": True})
    watch.wait(30)
    eq("the link came back with the app", a.js("return invoke('pack_view').then(p=>p.phone)"), url)
    a.js("return invoke('phone_off').then(()=>1)")
    time.sleep(1)
    try:
        code = urllib.request.build_opener(urllib.request.ProxyHandler({})).open(url, timeout=3).status
    except Exception as e:
        code = getattr(e, "code", 0)
    eq("turned off is off", code, 0)
    new = a.js("return invoke('phone_on').then(x=>x.url)")
    eq("the next link has another key", new != url and new.split("/")[2] == url.split("/")[2], True)
    a.close()
finally:
    for p in reversed(procs):
        subprocess.run(["pkill", "-P", str(p.pid)])
        p.terminate()
print("ALL GOOD" if not bad else f"{len(bad)} went wrong: {bad}")
sys.exit(bool(bad))
