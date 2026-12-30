"""A shop that runs on a phone without a PC, and then moves to one. The phone is android/core's program `phone` with its
page in Chromium at the size of a phone, and Android's part is pretended (alone.mjs). The PC is the real app.
Needs what real.py needs, `cargo build` in android/core, zbarimg, and playwright-core in the folder NODE_MODULES."""
import os, pathlib, sqlite3, sys, tempfile

src = (pathlib.Path(__file__).parent / "real.py").read_text()
for was, now in [("4445", "4467"), ("9911", "9939"), ('":97"', '":79"'), ('standins.py"))', 'standins.py"), "9939")')]:
    assert was in src, was
    src = src.replace(was, now)
exec(compile(src[:src.index("try:\n    a = App()")], "real.py", "exec"))
phone = root / "android/core/target/debug/phone"
if late := [f.name for d in ("ui", "src-tauri/src", "android/core/src", "android/core/tauri/src") for f in (root / d).rglob("*") if f.is_file() and f.stat().st_mtime > phone.stat().st_mtime]:
    raise SystemExit(f"Run cargo build in android/core first: {', '.join(late[:5])} changed.")
pics = out / "pictures"
pics.mkdir()
(out / "phone").mkdir()
# The phone has a store for keys of its own.
own = {k: v for k, v in env.items() if k not in ("OPENSHIP_KEYS", "OPENSHIP_EBAY_KEYS", "OPENSHIP_DATA")}
own["OPENSHIP_QUICK"] = "1"


def begin():
    p = subprocess.Popen([str(phone), str(out / "phone")], env=own, stdout=subprocess.PIPE, stderr=logs, text=True, start_new_session=True)
    procs.append(p)
    return p, p.stdout.readline().strip()


def page(what, url, more=""):
    return subprocess.Popen(["node", str(root / "scripts/alone.mjs"), what, url, str(pics), more], env=os.environ, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)


def result(p):
    t = p.communicate(timeout=120)[0].strip().splitlines()
    try:
        return json.loads(t[-1])
    except Exception:
        return {"errors": t[-12:]}


def code(a, again=True):
    """Reads the code on the PC's screen the way a camera does."""
    if again:
        a.js("A.phone()")
    svg = wait("the code", lambda: a.js("return document.querySelector('.qr svg')?.outerHTML"))
    import cv2, numpy
    n = int(re.search(r'viewBox="0 0 (\d+)', svg)[1])
    im = numpy.full((n, n), 255, "uint8")
    for x, y in re.findall(r"M(\d+) (\d+)h1v1h-1z", svg):
        im[int(y), int(x)] = 0
    f = out / "code.png"
    cv2.imwrite(str(f), cv2.resize(im, None, fx=8, fy=8, interpolation=cv2.INTER_NEAREST))
    return subprocess.run(["zbarimg", "-q", "--raw", str(f)], capture_output=True, text=True).stdout.strip()


rows = lambda q: sqlite3.connect(out / "data/inventory.db").execute(q).fetchall()
try:
    import re
    p, url = begin()
    r = result(page("shop", url))
    eq("no errors on the phone", r.get("errors"), [])
    eq("nothing is cut off", r.get("cut"), [])
    eq("the setup leaves out what a phone has already", r.get("steps"), "Step 5 of 5")
    eq("nothing speaks of a PC's things", r.get("pc"), [])
    eq("a spreadsheet picked on the phone", r.get("items"), [["DF-200", 12, "Aisle 5"], ["WB-100", 7, "Aisle 4"]])
    eq("a file that was made is handed over", (r.get("kept", [""])[0].endswith(".csv"), r.get("file")), (True, True))
    eq("it reads out the group", r.get("said", [""]), lambda s: "Group one of" in s[0] and s[1] > 1)
    eq("it goes on by voice", r.get("moved"), lambda m: m and m[1] != m[0])
    eq("it answers", r.get("left"), lambda t: "left" in (t or ""))
    eq("paper goes to the phone's printing window", len(r.get("printed", [])), 1)
    eq("another code isn't the PC's", r.get("other"), "That is another code")
    keys = (out / "phone/keys").read_bytes()
    eq("keys lie encrypted on the phone", b"shippo" not in keys and b"shopify" not in keys, True)

    # An empty PC takes the shop right away
    a = App()
    wait("the setup", lambda: a.text("#setup h1"))
    a.click("[data-phonefirst]")
    c = code(a, False)
    a.shot("pc-code")
    eq("the code holds a secret after the #", c, lambda t: re.fullmatch(r"http://[\d.:]+/[0-9a-f]{32}/app/#m=[\w-]{43}", t))
    r = result(page("move", url, c))
    eq("it moves without errors", (r.get("errors"), r.get("bad")), ([], ""))
    eq("the phone then shows the PC", r.get("to"), c.split("#")[0])
    eq("its own shop rests", r.get("rests"), True)
    wait("the shop on the PC", lambda: a.js("return S.items.length===2&&S.orders.length>2&&!S.setup"), 20)
    eq("parts, orders and the shop's name are there", a.js("return [S.items.map(i=>i.partNo).sort().join(),S.orders.length>2,from().name]"), ["DF-200,WB-100", True, "Garage Parts"])
    a.js("return relink().then(()=>1)")
    eq("the stores are connected", a.js("return [S.stores.find(s=>s.id==='shopify').linked,S.postage]"), [True, "live"])
    a.click("nav [data-view=home]")
    a.shot("pc-after")
    eq("the PC keeps its own link", rows("SELECT count(*) FROM settings WHERE k='movedTo'"), [(0,)])
    eq("nothing is left lying around", [f.name for f in (out / "data").iterdir() if f.name.startswith("coming")], [])

    # The phone's shop is wanted again, gets another part, and moves a second time. Now the PC asks.
    a.js("return invoke('add',{item:{...blank(),name:'Only on the PC'}}).then(reload).then(()=>1)") if a.js("return typeof blank==='function'") else a.js("return invoke('add',{item:{name:'Only on the PC',count:1}}).then(reload).then(()=>1)")
    n = a.js("return S.items.length")
    eq("a part that only the PC has", n, 3)
    c = code(a)
    m = page("move", url, c)
    wait("the question", lambda: a.js("return S.dialog?.kind==='coming'"), 30)
    a.shot("pc-asks")
    a.click('[data-moveyes=""]')
    r = result(m)
    eq("a no leaves both as they are", (r.get("bad"), r.get("rests"), a.js("return S.items.length")), ("The PC said no. Your shop stays on this phone.", True, 3))
    c = code(a)
    m = page("move", url, c)
    wait("the question", lambda: a.js("return S.dialog?.kind==='coming'"), 30)
    a.click('[data-moveyes="1"]')
    r = result(m)
    eq("a yes takes it", (r.get("bad"), r.get("to") != ""), ("", True))
    wait("the shop on the PC", lambda: a.js("return S.items.length===2"), 20)
    eq("what the PC had is in a backup", len(a.js("return invoke('backups')")), lambda n: n >= 2)
    r = result(page("move", url, c.split("#")[0] + "#m=" + "A" * 43))
    eq("a wrong secret gets nowhere", r.get("bad"), lambda t: "doesn't know this code" in (t or ""))
    a.close()
finally:
    for p in reversed(procs):
        try:
            os.killpg(p.pid, signal.SIGTERM)
        except ProcessLookupError:
            pass
print("ALL GOOD" if not bad else f"{len(bad)} went wrong: {bad}")
sys.exit(bool(bad))
