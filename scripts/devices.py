"""The Devices page, the box that puts it in the side bar, and connecting a phone with and without its code, in the real
app. Starts like real.py, on ports of its own."""
import pathlib, sys

src = (pathlib.Path(__file__).parent / "real.py").read_text()
for was, now in [("4445", "4470"), ("9911", "9942"), ('":97"', '":76"'), ('standins.py"))', 'standins.py"), "9942")')]:
    assert was in src, was
    src = src.replace(was, now)
# The app gets its surroundings when its driver starts, so the pretend scale has to be known by then.
import os
os.environ["OPENSHIP_SCALE"] = str(pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "/tmp/real") / "scale")
exec(compile(src[:src.index("try:\n    a = App()")], "real.py", "exec"))
import re, socket, urllib.error

(out / "scale").write_bytes(bytes([3, 4, 11, 255, 142, 0]))
PHONE = "Mozilla/5.0 (Linux; Android 14; Pixel 8 Build/UQ1A; wv) AppleWebKit/537.36 Chrome/120 Mobile Safari/537.36 OpenShipApp/0.19.0"


def http(url, body=None, **head):
    """What comes back, as the number and the text."""
    r = urllib.request.Request(url, data=None if body is None else json.dumps(body).encode(), headers={"User-Agent": PHONE, **({"Content-Type": "application/json"} if body is not None else {}), **{k.replace("_", "-"): v for k, v in head.items()}})
    try:
        with urllib.request.build_opener(urllib.request.ProxyHandler({})).open(r, timeout=10) as a:
            return a.status, a.read().decode()
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode()


ear = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
ear.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
ear.bind(("", 8718))
ear.settimeout(8)
try:
    a = App()
    # The setup shows the code too
    wait("the setup", lambda: a.text("#setup h1"))
    a.js("return toStep(8).then(()=>1)")
    eq("the setup shows a code", wait("the code", lambda: a.js("return !!document.querySelector('#setup .qr svg')")), True)
    a.shot("setup-phone")
    a.js("return endSetup('done').then(()=>1)")

    # The box in Settings adds the page to the side bar
    a.click("nav [data-view=set]")
    a.part("Devices")
    eq("no page of its own yet", a.js("return !!document.querySelector('nav [data-view=devices]')"), False)
    eq("the code is in Settings", wait("the code", lambda: a.js("return !!document.querySelector('.qr svg')")), True)
    a.shot("settings")
    a.click("#set-devicesTab")
    a.click("nav [data-view=devices]")
    eq("the page has all of it", a.js("return [...document.querySelectorAll('.devgrid h2')].map(h=>h.textContent)"), ["Connect a phone", "Printers", "Scale", "Monitors", "Microphone and speakers", "Bar code scanner"])
    eq("what is on the scale", wait("the scale", lambda: (lambda t: t if "oz" in t else "")(a.text("#devscale") or "")), lambda t: "Connected" in t and "14.2" in t)
    eq("the microphone's name", wait("it", lambda: (lambda t: t if "Headset" in t else "")(a.text(".devcol") or "")) is not None, True)
    a.js("const e=document.querySelector('#devscan');e.value='ABC-123';e.dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',bubbles:true}))")
    eq("the scanner says what it read", a.text("#devscansays"), "It works It read ABC-123.")
    a.shot("devices")
    url, short = a.js("return [S.link.url,S.link.short]")
    base = f"http://{short}"

    # The PC calls out, and the call doesn't hold the key
    # (another OpenShip on this computer may call too, so this one's own call is waited for)
    got = wait("its own call", lambda: (lambda g: g if g["at"] == short else None)(json.loads(ear.recvfrom(2000)[0])))
    eq("phones hear where it is", (got["openship"], got["at"], len(got["mark"])), (1, short, 16))
    key = url.split("/")[3]
    eq("the key isn't in it", key in json.dumps(got), False)

    # A phone with only the short address asks, and gets in after a yes
    eq("the short address opens a page", http(base + "/"), lambda r: r[0] == 200 and "Asking your PC" in r[1] and key not in r[1])
    eq("another website can't ask", http(base + "/knock", {}, Origin="http://evil.example")[0], 404)
    eq("nor by another name", http(base + "/knock", {}, Host="evil.example")[0], 404)
    q = json.loads(http(base + "/knock", {"who": "Shop phone"})[1])
    look = lambda: http(f"{base}/knock/{q['id']}")
    eq("it waits", look(), (200, "{}"))
    eq("the question stands on the page", wait("it", lambda: a.text(".asks")), lambda t: "Shop phone" in t and q["digits"] in t)
    a.shot("asks")
    a.click(".asks [data-letin]")
    eq("a yes gives the way in", json.loads(look()[1]), {"go": f"/{key}/app/"})
    eq("and it opens", http(f"{base}/{key}/app/")[0], 200)
    eq("the phone is on the list", wait("it", lambda: (lambda t: t if "Pixel 8" in t else "")(a.text("#devphones"))), lambda t: "In the OpenShip app" in t and "Connected" in t)
    a.shot("connected")

    # Somewhere else in the app a window comes up. A no is a no for a while.
    a.click("nav [data-view=home]")
    q = json.loads(http(base + "/knock", {"who": "Stranger"})[1])
    eq("a window asks", wait("it", lambda: a.text("#dlg .dlg")), lambda t: "Stranger" in t and q["digits"] in t)
    a.shot("window")
    a.click("#dlg [data-letout]")
    eq("a no is told", json.loads(look()[1]), {"no": True})
    eq("and it can't ask again right away", http(base + "/knock", {"who": "Stranger"})[0], 429)

    # A phone that knows the key can tell whether this is its PC
    import hashlib, hmac
    n = "ab" * 16
    eq("it proves that it has the key", json.loads(http(f"{base}/hello/{n}")[1])["proof"], hmac.new(key.encode(), f"{n} {short}".encode(), hashlib.sha256).hexdigest())

    # Only the code works once that is turned off
    a.js("return setting('phoneFind','0').then(()=>1)")
    eq("nobody can ask any more", (http(base + "/")[0], http(base + "/knock", {})[0], http(f"{base}/{key}/app/")[0]), (404, 404, 200))
    a.js("return setting('phoneFind','1').then(()=>1)")

    # Off is off, also after coming back to the page, until the code is wanted again
    a.click("nav [data-view=devices]")
    a.click("[data-unphone]")
    eq("the link is off", wait("it", lambda: a.text(".phonep")), lambda t: "The link is off" in t)
    a.click("nav [data-view=home]")
    a.click("nav [data-view=devices]")
    time.sleep(1)
    eq("and stays off", a.js("return [S.link.on,!!document.querySelector('.qr svg')]"), [False, False])
    a.click("[data-linkon]")
    eq("a new code has a new key", wait("the code", lambda: a.js("return S.link.url")), lambda u: u and u.split("/")[3] != key)

    # The window on the Pack page shows the same
    a.click("nav [data-view=pack]")
    a.click("[data-phone]")
    eq("the window shows the code", wait("it", lambda: a.js("return !!document.querySelector('#dlg .qr svg')")), True)
    a.shot("pack-window")
    a.click("[data-shut]")
    a.click("nav [data-view=devices]")
    a.js("S.printers=['Label Maker'];draw()")
    eq("printers can be picked", a.js("return [...document.querySelectorAll('#dev-ship option')].map(o=>o.value)"), ["", "Label Maker", "pdf"])
    a.shot("printers")
    a.close()
finally:
    for p in reversed(procs):
        os.killpg(p.pid, signal.SIGTERM)
print("ALL GOOD" if not bad else f"{len(bad)} went wrong")
