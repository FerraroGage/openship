"""Etsy in the real app, against a pretend one: signing in with the browser coming back by itself and by pasting, orders, counts, a listing that sells out and comes back, and
the tracking number. Starts like real.py, on ports of its own."""
import os, pathlib, sys, urllib.error, urllib.request
from urllib.parse import parse_qs, urlparse

# The page to sign in on opens in a pretend browser, which writes down where it was sent.
web = pathlib.Path("/tmp/etsy-browser")
web.mkdir(exist_ok=True)
(web / "xdg-open").write_text(f'#!/bin/sh\necho "$1" > {web}/went\n')
(web / "xdg-open").chmod(0o755)
(web / "went").unlink(missing_ok=True)
os.environ["PATH"] = f"{web}:{os.environ['PATH']}"

src = (pathlib.Path(__file__).parent / "real.py").read_text()
for was, now in [("4445", "4460"), ("9911", "9932"), ('":97"', '":86"'), ('standins.py"))', 'standins.py"), "9932")')]:
    src = src.replace(was, now)
exec(compile(src[:src.index("try:\n    a = App()")], "real.py", "exec"))
shop = lambda: ask("GET", "http://127.0.0.1:9932/etsys")
BIN = "WPW10321304"
try:
    a = App()
    a.click("[data-skipsetup]")
    wait("the first screen", lambda: a.text(".hero"))
    a.js("return Promise.all([setting('from',JSON.stringify({name:'Shop',street1:'1 Example St',city:'Boise',state:'ID',zip:'83702',country:'US',phone:'2085550100'})),setting('shipPrinter','pdf'),setting('checkAddress',0),setting('email','shop@example.com')]).then(()=>invoke('store_unlink',{store:'ebay'})).then(()=>invoke('postage_link',{key:'shippo_live_standin'})).then(relink).then(()=>1)")
    a.click("nav [data-view=stores]")
    a.click("[data-connect=etsy]")
    a.fill("#k-id", "keystring1")
    a.fill("#k-secret", "shared1")
    time.sleep(.3)
    a.shot("etsy-keys")
    a.click("[data-link]")
    wait("the address box", lambda: a.js("return !!document.querySelector('#k-address')"))
    went = wait("the browser", lambda: (web / "went").exists() and (web / "went").read_text().strip())
    q = {k: v[0] for k, v in parse_qs(urlparse(went).query).items()}
    eq("what Etsy is asked for", (q["client_id"], q["redirect_uri"], q["scope"].split()[0], q["code_challenge_method"]), ("keystring1", "https://ferrarogage.github.io/openship/signed-in.html", "transactions_r", "S256"))
    # What signed-in.html does with an answer: it sends the browser on to the port in front of the word
    door = q["state"].split("-")[0]
    def back(what):
        try:
            with urllib.request.build_opener(urllib.request.ProxyHandler({})).open(f"http://127.0.0.1:{door}/signed-in?{what}", timeout=10) as r:
                return r.status
        except urllib.error.HTTPError as e:
            return e.code
        except OSError:
            return "nobody"
    eq("another word is turned away", back(f"code=C0DE&state={door}-{'0' * 32}"), 400)
    eq("the right one is taken", back(f"code=C0DE&state={q['state']}"), 200)
    wait("Etsy by itself", lambda: a.js("return S.stores.find(s=>s.id==='etsy').linked && !S.busy && !S.dialog"))
    wait("its order, the first time", lambda: a.js("return S.orders.filter(o=>o.store==='etsy').length===1 && !S.busy"))
    eq("nobody waits any more", back(f"code=C0DE&state={q['state']}"), "nobody")

    # Once more, for an app at Etsy that has the older address, where the answer is pasted
    a.js("return invoke('store_unlink',{store:'etsy'}).then(relink).then(()=>{A.connect('etsy');return 1})")
    a.fill("#k-id", "keystring1")
    a.fill("#k-secret", "shared1")
    a.click("[data-link]")
    wait("the address box", lambda: a.js("return !!document.querySelector('#k-address')"))
    a.click("[data-oldback]")
    went = wait("the browser", lambda: "localhost" in (t := (web / "went").read_text().strip()) and t)
    q = {k: v[0] for k, v in parse_qs(urlparse(went).query).items()}
    eq("the older address", q["redirect_uri"], "https://localhost/openship")
    a.fill("#k-address", "https://localhost/openship")
    a.click("[data-finish]")
    eq("half an address is no answer", wait("why", lambda: a.text("#dlg .warn")), lambda t: "whole address" in t)
    a.fill("#k-address", f"https://localhost/openship?code=C0DE&state={q['state']}")
    a.shot("etsy-address")
    a.click("[data-finish]")
    wait("Etsy", lambda: a.js("return S.stores.find(s=>s.id==='etsy').linked && !S.busy"))
    wait("its order", lambda: a.js("return S.orders.filter(o=>o.store==='etsy').length") == 1)
    eq("as it was sold", a.js("const o=S.orders.find(o=>o.store==='etsy');return [o.no,o.to.name,o.total,o.lines[0].sku,o.status]"), ["3000000001", "Etsy Shopper", 1400, BIN, "ready"])

    # The listings become the parts, and a count from here goes there
    a.click("nav [data-view=stores]")
    a.click("[data-stock=etsy]")
    wait("the listings", lambda: a.js("return countsOf('etsy').list.length") == 3)
    a.click("[data-stockparts]")
    a.toast("3 parts added")
    a.js("return setting('stock_etsy','1').then(()=>1)")
    look = lambda: a.js("return invoke('stock_look',{store:'etsy'}).then(()=>invoke('stock_send',{store:'etsy',always:true})).then(seeStock).then(()=>1).catch(String)")
    look()
    first = shop()["counts"]
    to = lambda sku, n: a.js("return invoke('save',{item:{...S.items.find(i=>i.sku===arguments[0]),count:arguments[1]}}).then(reload).then(()=>1).catch(String)", sku, n)
    to("BELT-S", 3); look()
    wait("one size changed", lambda: shop()["counts"]["BELT-S"] == 3, 15)
    eq("the other as it was", shop()["counts"]["BELT-L"], first["BELT-L"])

    # Sold out: Etsy doesn't take a 0, so it goes off, and comes back with the next delivery
    to(BIN, 0); look()
    wait("it off Etsy", lambda: shop()["state"]["501"] == "inactive", 15)
    look()
    eq("it is still in the list here", a.js("return countsOf('etsy').list.length"), 3)
    to(BIN, 6); look()
    wait("it back", lambda: shop()["state"]["501"] == "active", 15)
    eq("with what may be sold", shop()["counts"][BIN], 5)

    # The tracking number
    a.js("const o=S.orders.find(o=>o.store==='etsy');S.view='orders';S.order=o.id;S.picked=new Set([o.id]);return invoke('parcel',{key:o.key,parcel:{ounces:20,long:10,wide:8,high:6}}).then(getOrders).then(()=>{draw();return 1})")
    a.click("[data-price]")
    wait("a price", lambda: a.text(".bill strong"), 20)
    a.click("[data-pay]")
    told = wait("Etsy to hear of it", lambda: shop()["told"], 30)
    eq("the number and who has it", told, [["/shops/88/receipts/3000000001/tracking", {"tracking_code": "940000000000", "carrier_name": "usps"}]])
    eq("each pass for signing in was used once", shop()["turn"] >= 2, True)
    a.click("nav [data-view=stores]")
    time.sleep(.4)
    a.shot("etsy-linked")
    a.close()
finally:
    for p in reversed(procs):
        os.killpg(p.pid, signal.SIGTERM)
print("ALL GOOD" if not bad else f"{len(bad)} went wrong: {bad}")
sys.exit(bool(bad))
