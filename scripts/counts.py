"""Stock counts in the real app, against the pretend stores: seeing what would change, changing it, and keeping it right.
Starts like real.py, on ports of its own."""
import pathlib, sys

src = (pathlib.Path(__file__).parent / "real.py").read_text()
for was, now in [("4445", "4449"), ("9911", "9914"), ('":97"', '":94"'), ('standins.py"))', 'standins.py"), "9914")')]:
    src = src.replace(was, now)
exec(compile(src[:src.index("try:\n    a = App()")], "real.py", "exec"))
left = lambda: ask("GET", "http://127.0.0.1:9914/left")
BIN = "WPW10321304"
try:
    a = App()
    a.click("[data-skipsetup]")
    wait("the first screen", lambda: a.text(".hero"))
    a.click("nav [data-view=stores]")
    a.click("[data-connect=shopify]")
    a.js("const d=new DataTransfer(); d.setData('text/plain',arguments[0]); document.querySelector('#k-secret').dispatchEvent(new ClipboardEvent('paste',{clipboardData:d,bubbles:true,cancelable:true}))", f"shpss_{'0123456789abcdef' * 2}\nmy-shop.myshopify.com\nClient ID: {'fedcba9876543210' * 2}")
    eq("each key is in its own box", [a.js("return document.querySelector(arguments[0]).value.slice(0, 7)", x) for x in ("#k-shop", "#k-id", "#k-secret")], ["my-shop", "fedcba9", "shpss_0"])
    time.sleep(.3)
    a.shot("link-shopify")
    a.click("[data-link]")
    wait("Shopify", lambda: a.js("return S.stores.find(s=>s.id==='shopify').linked && !S.busy"))
    wait("its orders", lambda: a.js("return S.orders.filter(o=>o.store==='shopify').length") == 3)

    # eBay: nothing is known here yet, so its listings become the parts
    a.click("nav [data-view=stores]")
    a.click("[data-stock=ebay]")
    wait("the listings", lambda: a.js("return countsOf('ebay').list.length") == 3)
    time.sleep(.3)
    a.shot("counts-first")
    eq("nothing was sent by looking", left()["ebay"], {BIN: 9, "8318084": 6})
    a.click("[data-stockparts]")
    a.toast("2 parts added")
    eq("they have eBay's counts, and what eBay sold is still here", sorted(a.js("return S.items.map(i=>[i.sku,i.count])")), [["8318084", 6], [BIN, 10]])
    # One is sold on eBay, and more on Shopify, which eBay doesn't know of.
    want = a.js("return countsOf('ebay').list.find(l=>l.sku===arguments[0]).want", BIN)
    eq("what is sold is taken off", want, 10 - a.js("return promisedOf(S.items.find(i=>i.sku===arguments[0]).id)", BIN))
    a.shot("counts-ebay")
    a.click("[data-stocksend='1']")
    a.toast("1 listing changed on eBay")
    eq("eBay shows it", left()["ebay"], {BIN: want, "8318084": 6})
    eq("and it stays on", a.js("return countsOf('ebay').on"), True)
    a.shot("counts-on")
    a.click("#dlg [data-shut]")

    # Shopify, only once
    a.click("[data-stock=shopify]")
    wait("the list", lambda: a.js("return countsOf('shopify').list.length") == 2)
    a.click("[data-stocksend='']")
    a.toast("1 listing changed on Shopify")
    once = want
    eq("Shopify shows it too, and the kit is left alone", (left()["shopify"][BIN], left()["shopify"]["279838"]), (want, 4))
    eq("that one isn't kept", a.js("return countsOf('shopify').on"), False)
    a.click("#dlg .btn:last-child")

    # Walmart, Amazon and postage by pasting: whole pages, in one window
    hexa, long = "0123456789abcdef" * 4, "aB3dE5gH7jK9mN1pQ2" * 5
    paste = lambda s: a.js("const d=new DataTransfer(); d.setData('text/plain',arguments[0]); document.activeElement.dispatchEvent(new ClipboardEvent('paste',{clipboardData:d,bubbles:true,cancelable:true}))", s)
    a.click("[data-linkall]")
    a.shot("link-empty")
    paste("Client ID a1b2c3d4-1111-2222-3333-444455556666")
    eq("it says what's missing", wait("the row", lambda: a.text(".links")), lambda s: "Walmart" in s and "Client secret" in s)
    paste(hexa[:32])
    eq("it asks when it can't know", wait("the question", lambda: a.text(".which")), lambda s: "Fish Audio" in s and "Shopify, Client ID" in s)
    paste("MyName-OpenShip-SBX-123456789-12345678")
    eq("a test key is named", wait("the reason", lambda: a.text("#dlg .warn")), lambda s: "Sandbox" in s)
    time.sleep(.3)
    a.shot("link-some")
    a.click("[data-linkis$=' ']")
    paste(f"Client Secret: {long[:80]}")
    paste(f"amzn1.application-oa2-client.{hexa[:32]}\namzn1.oa2-cs.v1.{hexa}\nAtzr|Iw{long[:60]}\nMerchant Token A2EXAMPLE12345")
    paste(f"shippo_test_{hexa[:40]}")
    wait("all three", lambda: a.js("return S.stores.filter(s=>['walmart','amazon'].includes(s.id)&&s.linked).length===2 && S.postage==='test'"), 30)
    wait("the rows say so", lambda: a.text(".links").count("Linked") == 3)
    time.sleep(.3)
    a.shot("link-done")
    a.click("#dlg [data-shut]")
    for store in ["walmart", "amazon"]:
        a.js("return invoke('stock_look',{store:arguments[0]}).then(seeStock).then(()=>1)", store)
        now = a.js("return countsOf(arguments[0]).list.find(l=>l.sku===arguments[1])", store, BIN)
        a.js("return invoke('stock_send',{store:arguments[0],always:false}).then(()=>1)", store)
        eq(f"{store} takes the count", left()[store][BIN], now["want"])
        want = now["want"]
    a.js("return seeStock().then(draw).then(()=>1)")
    a.shot("counts-stores")

    # A new count on the shelf goes to eBay by itself, and not to Shopify
    a.js("return invoke('save',{item:{...S.items.find(i=>i.sku===arguments[0]),count:20}}).then(reload)", BIN)
    t = time.time()
    wait("eBay to hear about it", lambda: left()["ebay"][BIN] == want + 10, 45)
    print(f"     after {time.time() - t:.0f} s")
    eq("Shopify stays as it was", left()["shopify"][BIN], once)

    # Everything at nothing at once stops
    a.js("return setting('stockKeep', 1).then(()=>1)")
    wait("one kept back", lambda: left()["ebay"][BIN] == want + 9, 45)
    a.close()
finally:
    for p in reversed(procs):
        os.killpg(p.pid, signal.SIGTERM)
print("ALL GOOD" if not bad else f"{len(bad)} went wrong: {bad}")
sys.exit(bool(bad))
