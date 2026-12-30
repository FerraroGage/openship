"""Links every kind of website in the real app, against pretend ones: orders come in, a label is bought and the tracking
number goes back, and the counts are kept the same. Starts like real.py, on ports of its own."""
import base64, json, os, pathlib, sqlite3, sys, urllib.request

# The page to log in on opens in a pretend browser, which writes down where it was sent.
web = pathlib.Path("/tmp/sites-browser")
web.mkdir(exist_ok=True)
(web / "xdg-open").write_text(f'#!/bin/sh\necho "$1" > {web}/went\n')
(web / "xdg-open").chmod(0o755)
(web / "went").unlink(missing_ok=True)
os.environ["PATH"] = f"{web}:{os.environ['PATH']}"
src = (pathlib.Path(__file__).parent / "real.py").read_text()
for was, now in [("4445", "4455"), ("9911", "9921"), ('":97"', '":88"'), ('standins.py"))', 'standins.py"), "9921")')]:
    src = src.replace(was, now)
os.environ["OPENSHIP_QUICK"] = "1"
exec(compile(src[:src.index("try:\n    a = App()")], "real.py", "exec"))
sites = lambda: json.load(urllib.request.urlopen("http://127.0.0.1:9921/sites"))
photo = base64.b64decode("/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAA0JCgsKCA0LCgsODg0PEyAVExISEyccHhcgLikxMC4pLSwzOko+MzZGNywtQFdBRkxOUlNSMj5aYVpQYEpRUk//2wBDAQ4ODhMREyYVFSZPNS01T09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT0//wAARCABIAGADASIAAhEBAxEB/8QAHwAAAQUBAQEBAQEAAAAAAAAAAAECAwQFBgcICQoL/8QAtRAAAgEDAwIEAwUFBAQAAAF9AQIDAAQRBRIhMUEGE1FhByJxFDKBkaEII0KxwRVS0fAkM2JyggkKFhcYGRolJicoKSo0NTY3ODk6Q0RFRkdISUpTVFVWV1hZWmNkZWZnaGlqc3R1dnd4eXqDhIWGh4iJipKTlJWWl5iZmqKjpKWmp6ipqrKztLW2t7i5usLDxMXGx8jJytLT1NXW19jZ2uHi4+Tl5ufo6erx8vP09fb3+Pn6/8QAHwEAAwEBAQEBAQEBAQAAAAAAAAECAwQFBgcICQoL/8QAtREAAgECBAQDBAcFBAQAAQJ3AAECAxEEBSExBhJBUQdhcRMiMoEIFEKRobHBCSMzUvAVYnLRChYkNOEl8RcYGRomJygpKjU2Nzg5OkNERUZHSElKU1RVVldYWVpjZGVmZ2hpanN0dXZ3eHl6goOEhYaHiImKkpOUlZaXmJmaoqOkpaanqKmqsrO0tba3uLm6wsPExcbHyMnK0tPU1dbX2Nna4uPk5ebn6Onq8vP09fb3+Pn6/9oADAMBAAIRAxEAPwD06iiigAooooAKKKKACiiigAooooAKKKKACmyyJDC8sh2oilmOM4A606srxP8A8gC5/wCAf+higCo99qV7iW3nS0gPMY8sOzA92zwPXj1pm7V/+gt/5LpU9FMRBu1f/oLf+S6UbtX/AOgt/wCS6UXVwYikUShp5SQgPA46k+wqBdNEqg300k7EcruwgPsBigCfdq//AEFv/JdKN2r/APQW/wDJdKg/suGPm0klt2/2HJBPbIPWpLSeXzDa3W37Qq7ty9HXpn25oAfu1f8A6C3/AJLpTkuNXgbzPtUd2B1jeMJkexHftzxzUtFAGtZ3UV7aR3MBPlyDIyMEdiPzqasfw1/qL3/r8k/kK2KQwrK8T/8AIAuf+Af+hitWsrxP/wAgC5/4B/6GKAIKKKKYijb/AD6vds3JjVEX2BGSPzq9VK5U212t4oPllds4Hp2bHfHf2q3FIk0ayRMGRhkEUAOqjqXyS2Uq8OJwgPs3UVeZgqlmIAAySe1UYyL+7jmXJtYRlCRje/rg9h6+tAF6iiigCTw1/qL3/r8k/kK2Kx/DX+ovf+vyT+QrYpDCquqWn2/Tp7XdtLr8pzjkHIz7ZAq1RQBzMd7GuYrp1guI8CRHO3B9s9R9O2Kf9ttP+fqD/v4K3p7a3udv2iCKXb03oGx+dRf2Zp//AD4Wv/flf8KAMb7baf8AP1B/38FU3h0wuXiukt3PVoZgvHp6V0v9maf/AM+Fr/35X/Cj+zNP/wCfC1/78r/hQBzKwaaWDT3ouCpyvmzhsVdW7s1UKtzAABgAOOK2f7M0/wD58LX/AL8r/hR/Zmn/APPha/8Aflf8KAMb7baf8/UH/fwU17+1UDbMsjMcKkZ3Mx7AAVt/2Zp//Pha/wDflf8ACpIbO1t3LwW0MTEYJSMKcfhQBV0Wzks7IifAnmkaWRQchSew/ACtCiigAooooAKKKKACiiigAooooAKKKKACiiigD//Z")
KEYS = {
    "wix": {"key": "IST.good", "site": "https://manage.wix.com/dashboard/a1b2c3d4-1111-2222-3333-444455556666/home"},
    "godaddy": {"key": "good", "site": "store-1"},
    "woo": {"url": "myshop.com/wp-admin/", "id": "ck_good", "secret": "cs_good"},
    "squarespace": {"key": "sq-good"},
    "bigcommerce": {"key": "bc-good", "site": "https://api.bigcommerce.com/stores/ab12cd/v3/"},
    "magento": {"url": "myshop.com/admin/", "key": "mg-good"},
    "site": {"url": "myshop.com/ship.php", "id": "ship", "secret": "pass"},
}
WANT = {
    "wix": ("#10001", 2, "White", "Wendy Wix", "10001 Wix St", "ID", 2800, "wix10001@example.com"),
    "godaddy": ("#501", 1, "Large", "Gail Dad", "20 Daddy St", "ID", 1400, "gail@example.com"),
    "woo": ("#301", 2, "White", "Woody Press", "30 Press St", "ID", 4200, "woody@example.com"),
    "squarespace": ("#601", 1, "Left", "Sue Square", "40 Space St", "NV", 1400, "sue@example.com"),
    "bigcommerce": ("#701", 2, "Right", "Bea Commerce", "60 Cart Way", "ID", 2800, "bea@example.com"),
    "magento": ("#000000801", 2, "Blue", "Mag Ento", "70 Store St", "NV", 2800, "mag@example.com"),
    "site": ("C-77", 1, "Deep", "Cara & Co", "50 Cart St", "ID", 1400, "cara@example.com"),
}
try:
    a = App()
    a.click("[data-skipsetup]")
    wait("the first screen", lambda: a.text(".hero"))
    a.js("return invoke('add',{item:{...blank(),name:'Door bin',partNo:'WPW10321304',count:40}}).then(reload).then(()=>1)")
    a.js("return setting('from', JSON.stringify({name:'Shop',street1:'1 A St',city:'Boise',state:'ID',zip:'83702',country:'US',phone:'5550100'})).then(()=>setting('email','shop@example.com')).then(()=>setting('shipPrinter','pdf')).then(()=>1)")
    a.click("nav [data-view=stores]")
    # It finds out by itself what a site is made with
    a.click("[data-website]")
    a.shot("site-pick")
    a.fill("#k-url", "www.myshop.com")
    a.click("#siteis button")
    wait("it knows that it's Wix", lambda: "made with Wix" in (a.text("#dlg") or ""))
    a.shot("site-wix")
    a.click("[data-shut]")
    for id, keys in KEYS.items():
        a.click("nav [data-view=stores]")
        a.click("[data-website]")
        a.click(f"[data-siteis={id}]")
        if id == "wix":
            a.fill("#k-key", "wrong")
            a.fill("#k-site", keys["site"])
            a.click("[data-link]")
            wait("a wrong key is explained", lambda: "Wix didn't let the app in" in (a.text("#dlg") or ""))
        for k, v in keys.items():
            a.fill(f"#k-{k}", v)
        a.click("[data-link]")
        wait(f"{id} is linked", lambda: a.js("return S.stores.find(s=>s.id===arguments[0]).linked && !S.busy && !S.dialog", id))
        got = wait("its order", lambda: a.js("const o=S.orders.find(o=>o.store===arguments[0]&&o.status==='ready');return o&&[o.no,o.lines[0].count,o.lines[0].options,o.to.name,o.to.street1,o.to.state,o.total,o.mail]", id))
        eq(f"{id}: the order is right", tuple(got), WANT[id])
        eq(f"{id}: the unpaid one waits, and a test order stays out", a.js("return S.orders.filter(o=>o.store===arguments[0]).map(o=>o.status).sort().join()", id), "ready" if id == "squarespace" else "hold,ready")
    eq("each found its part", a.js("return S.orders.every(o=>o.lines.length===1&&o.lines[0].item)"), True)
    a.click("nav [data-view=stores]")
    eq("no button lies on what a store says", a.js("return [...document.querySelectorAll('.acc')].filter(c=>{const b=c.querySelector('.two'),d=c.querySelector(':scope>div'),t=document.createRange();if(!b)return false;t.selectNodeContents(d);const x=t.getBoundingClientRect(),y=b.getBoundingClientRect();return x.right>y.left+1&&x.bottom>y.top+1}).map(c=>c.querySelector('h2').textContent)"), [])
    a.shot("site-stores")
    a.click("nav [data-view=orders]")
    a.shot("site-orders")
    # Counts, for those that let an app see them
    a.click("nav [data-view=stores]")
    eq("only those that let an app see them show counts", a.js("return [...document.querySelectorAll('[data-stock]')].map(b=>b.dataset.stock).join()"), "ebay,wix,woo,squarespace,bigcommerce,magento")
    for id in ["wix", "woo", "squarespace", "bigcommerce", "magento"]:
        a.js("return invoke('stock_look',{store:arguments[0]}).then(()=>invoke('stock_send',{store:arguments[0],always:true})).then(()=>1)", id)
    now = sites()
    left = 40 - a.js("return promisedOf(S.items[0].id)")
    eq("the counts are the same everywhere", [now["wix"]["quantity"], now["woo"]["11"], now["squarespace"]["sv1"], now["bigcommerce"]["41"], *now["magento"].values()], [left] * 5)
    eq("a part that isn't here is left alone", now["woo"]["12/21"], 4)
    # Parts go up on the sites, and change there
    a.js("return invoke('add',{item:{...blank(),name:'Pump filter',partNo:'WPW10730972',brand:'Whirlpool',count:12,condition:'1000'}}).then(reload).then(()=>1)")
    id = a.js("return S.items.find(i=>i.partNo==='WPW10730972').id")
    # As if somebody had added a photo of their own
    (out / "data/photos").mkdir(exist_ok=True)
    (out / f"data/photos/{id}.jpg").write_bytes(photo)
    with sqlite3.connect(next((out / "data").glob("*.db")), timeout=10) as d:
        d.execute("UPDATE items SET photo='m1' WHERE id=?", [id])
    a.js("return newPhoto(arguments[0]).then(()=>1)", id)
    pump = id
    a.js("S.view='items';S.item=arguments[0];S.adding=false;draw()", id)
    for st in ["wix", "woo", "squarespace"]:
        a.click(f"[data-front='{id} {st}']")
        eq(f"{st}: the words are there", a.js("return $('#front-name').value"), "Whirlpool Pump filter WPW10730972")
        if st == "wix":
            a.click("[data-frontgo]")
            eq("it asks for a price", "It needs a price" in a.text("#dlg"), True)
            a.shot("front")
        a.fill("#front-price", "24.99")
        a.click("[data-frontgo]")
        wait(f"{st} has it", lambda: a.js("return !S.dialog&&S.fronts.some(f=>f.store===arguments[0]&&f.price===2499)", st))
        up = sites()["up"][st]
        eq(f"{st}: name, price, count and that buyers see it", (up["name"],) + {
            "wix": lambda: (up["variantsInfo"]["variants"][0]["price"]["actualPrice"]["amount"], up["variantsInfo"]["variants"][0]["inventoryItem"]["quantity"], up["visible"]),
            "woo": lambda: (up["regular_price"], up["stock_quantity"], up["status"] == "publish"),
            "squarespace": lambda: (up["variants"][0]["pricing"]["basePrice"]["value"], up["variants"][0]["stock"]["quantity"], up["isVisible"]),
        }[st](), ("Whirlpool Pump filter WPW10730972", "24.99", 12, True))
    a.shot("front-side")
    eq("the photos went along", sites()["photos"], ["wix", "squarespace"])
    eq("WordPress says that a photo is missing", a.js("return S.fronts.find(f=>f.store==='woo').note"), lambda n: "photo" in n)
    for st in ["wix", "woo", "squarespace"]:
        a.click(f"[data-front='{id} {st}']")
        a.fill("#front-price", "19.50")
        a.js("$('#front-live').click()")
        a.click("[data-frontgo]")
        wait(f"{st} has the change", lambda: a.js("return !S.dialog&&S.fronts.some(f=>f.store===arguments[0]&&f.price===1950&&!f.live)", st))
    now = sites()
    eq("no photo went twice", now["photos"], ["wix", "squarespace"])
    eq("the change is there", [now["up"]["woo"]["regular_price"], now["up"]["woo"]["status"], now["up"]["wix"]["visible"], now["up"]["squarespace"]["variants"][0]["pricing"]["basePrice"]["value"]], ["19.50", "draft", False, "19.50"])
    # A part that the site has already doesn't go up a second time
    eq("what is there already is known", a.js("return invoke('front_put',{front:{item:S.items.find(i=>i.partNo==='WPW10321304').id,store:'woo',name:'x',words:'',price:100,live:true,photo:false}}).then(()=>'went',e=>String(e))"), lambda t: "already" in t)
    a.click("nav [data-view=stores]")
    a.click("[data-frontmany=wix]")
    a.shot("front-many")
    a.click("[data-shut]")
    # eBay: it asks more, and a fee waits for a yes
    def part(name, no, price, count, own=True, state="1000"):
        a.js("return invoke('add',{item:{...blank(),name:arguments[0],partNo:arguments[1],brand:'Whirlpool',price:arguments[2],count:arguments[3],condition:arguments[4]}}).then(reload).then(()=>1)", name, no, price, count, state)
        i = a.js("return S.items.find(i=>i.partNo===arguments[0]).id", no)
        if own:
            (out / f"data/photos/{i}.jpg").write_bytes(photo)
            with sqlite3.connect(next((out / "data").glob("*.db")), timeout=10) as d:
                d.execute("UPDATE items SET photo='m1' WHERE id=?", [i])
        a.js("return reload().then(()=>1)")
        return i
    costly = part("Costly drain pump", "WPW10348269", "39", 3)
    a.js("S.view='items';S.item=arguments[0];S.adding=false;draw()", costly)
    a.click(f"[data-front='{costly} ebay']")
    wait("eBay says what it is", lambda: a.js("return !!S.dialog.asked"))
    a.js("const e=$('#front-kind');e.value='159903';e.dispatchEvent(new Event('change',{bubbles:true}))")
    wait("eBay wants the color", lambda: a.js("return S.dialog.asked.wants.length===2"))
    a.shot("front-ebay")
    a.click("[data-frontgo]")
    wait("it says what is missing", lambda: "Color" in (a.text("#dlg .warn") or ""))
    a.fill("#front-a1", "White")
    a.click("[data-frontgo]")
    wait("the fee is told first", lambda: "$0.35" in (a.text("#dlg .warn") or ""))
    eq("nothing is on eBay yet", sites()["bay"], {})
    a.shot("front-fee")
    a.click("[data-frontgo]")
    wait("it is on eBay", lambda: a.js("return !S.dialog&&S.fronts.some(f=>f.store==='ebay')"))
    up = next(iter(sites()["bay"].values()))
    eq("eBay has it all", (up["title"], up["price"], up["count"], up["sku"], up["category"], up["condition"], up["more"]), ("Whirlpool Costly drain pump WPW10348269", "39.00", 3, "WPW10348269", "159903", "1000", {"Brand": "Whirlpool", "MPN": "WPW10348269", "Color": "White"}))
    a.click(f"[data-front='{costly} ebay']")
    a.fill("#front-price", "35")
    a.click("[data-frontgo]")
    wait("the change is there", lambda: next(iter(sites()["bay"].values()))["price"] == "35.00")
    eq("eBay's own details are left alone", next(iter(sites()["bay"].values()))["again"], False)
    # By themselves
    a.js("return invoke('stock_look',{store:'ebay'}).then(()=>invoke('stock_send',{store:'ebay',always:true})).then(relink).then(()=>1)")
    good, dear = part("Lid switch", "WP8318084X", "12.5", 4), part("Costly motor", "WP8528157", "90", 2)
    part("No price", "NOPRICE1", "", 2), part("Not my photo", "NOPHOTO1", "5", 2, False)
    a.click("nav [data-view=stores]")
    a.click("[data-frontmany=ebay]")
    a.js("$('#front-auto').click()")
    wait("it goes up by itself", lambda: a.js("return S.fronts.some(f=>f.store==='ebay'&&f.item===arguments[0])", good), 30)
    wait("a fee waits for the person", lambda: a.js("return (S.frontWoes.find(w=>w[0]===arguments[0])||[])[2]||''", dear).startswith("eBay wants $0.35"), 20)
    a.js("draw()")
    a.shot("front-auto")
    a.click("[data-shut]")
    eq("nothing unfinished went up", sorted(v["sku"] for v in sites()["bay"].values()), ["WP8318084X", "WPW10348269"])
    count = lambda i, n: a.js("return change(arguments[0],{count:arguments[1]}).then(()=>1)", i, n)
    count(good, 0)
    on = lambda: sorted((v["sku"], v["count"]) for v in sites()["bay"].values() if v["on"])
    wait("sold out, so it comes down", lambda: on() == [("WPW10348269", 3)], 30)
    wait("the app knows that", lambda: a.js("return S.fronts.find(f=>f.item===arguments[0]).away", good))
    count(good, 7)
    wait("there is more, so it is back", lambda: on() == [("WP8318084X", 7), ("WPW10348269", 3)], 30)
    a.js("return invoke('front_auto',{store:'ebay',on:false}).then(()=>1)")
    # Labels, and the number goes back
    a.click("nav [data-view=stores]")
    a.click("[data-connect=shippo]")
    a.fill("#k-key", "shippo_live_standin")
    a.click("[data-link]")
    a.toast("Postage is ready")
    eq("labels are bought", a.js("return (async()=>{const l=S.orders.filter(o=>o.status==='ready'), ids=l.map(o=>o.id); for(const key of new Set(l.map(o=>o.key))) await invoke('parcel',{key,parcel:{ounces:12,long:10,wide:8,high:4}}); const q=await invoke('price',{ids,fast:false}); await invoke('buy',{quote:q.id}); await getOrders()})().then(()=>1).catch(e=>String(e))"), 1)
    wait("everyone has the number", lambda: sum(len(v) for v in sites()["told"].values()) >= 8, 30)
    t = sites()["told"]
    eq("Wix", t["wix"], lambda t: len(t) == 1 and t[0][0] == "wix-10001" and t[0][2] == "usps" and t[0][3][0]["id"] == "line-10001")
    eq("GoDaddy keeps its own notes", t["godaddy"], lambda t: len(t) == 1 and t[0][1][0] == "Leave at the door" and "Tracking number" in t[0][1][1] and t[0][2] == {"fulfillmentStatus": "FULFILLED"} and t[0][3] == {"channelId": "ch-1", "storeId": "store-1"})
    eq("WordPress", t["woo"], lambda t: len(t) == 2 and t[0][2] is True and "usps.com" in t[0][1] and t[1] == ["301", "completed"])
    eq("Squarespace", t["squarespace"], lambda t: len(t) == 1 and t[0][2] is True)
    eq("BigCommerce", t["bigcommerce"], lambda t: len(t) == 1 and t[0][0] == "701" and t[0][2:] == ["usps", 91, [{"order_product_id": 81, "quantity": 2}]])
    eq("Magento", t["magento"], lambda t: len(t) == 1 and t[0][0] == "801" and t[0][2:] == ["usps", True, None])
    eq("the other cart", t["site"], lambda t: len(t) == 1 and t[0][0] == "C-77" and t[0][2] == "usps" and "<TrackingNumber>9400" in t[0][3])
    # Shopify, whose photos go another way
    a.js("return invoke('store_link',{store:'shopify',typed:{shop:'my-shop',id:'i',secret:'s'}}).then(relink).then(()=>1)")
    f = lambda more: a.js("return invoke('front_put',{front:{...frontNew(find(arguments[0]),'shopify'),price:1999,photo:true,...arguments[1]}})", pump, more)
    got = f({})
    up = sites()["up"]["shopify"]
    eq("Shopify has it, in the online store", (up["title"], up["variants"][0]["price"], up["variants"][0]["inventoryQuantities"][0]["quantity"], up["on"], up["status"], len(up["files"])), ("Whirlpool Pump filter WPW10730972", "19.99", 12, "gid://shopify/Publication/2", "ACTIVE", 1))
    eq("and says where", got["url"], "https://my-shop.myshopify.com/products/door-bin")
    f({"price": 1500, "live": False})
    eq("Shopify has the change", (sites()["up"]["shopify"]["variants"][0]["price"], sites()["up"]["shopify"]["status"]), ("15.00", "DRAFT"))
    # WordPress once more, by logging in instead of with a key
    a.js("return invoke('store_unlink',{store:'woo'}).then(relink).then(()=>{A.connect('woo');return 1})")
    eq("the log-in comes first, and the key is folded away", a.js("return [document.querySelector('#dlg [data-login]').innerText,!!document.querySelector('#dlg .fold:not(.open) #k-secret')]"), ["Log in with WordPress", True])
    a.fill("#k-url", "myshop.com")
    a.shot("site-login")
    a.click("[data-login]")
    went = wait("the browser", lambda: (web / "went").exists() and (web / "went").read_text().strip())
    eq("WordPress is asked where to send the password", went, lambda t: "authorize-application?app_name=OpenShip" in t and "success_url=http%3A%2F%2F127.0.0.1%3A" in t)
    wait("it waits", lambda: "Log in to WordPress" in (a.text("#dlg") or ""))
    a.shot("site-login-waits")
    # This one follows WordPress back to the app, as a browser does
    with urllib.request.build_opener(urllib.request.ProxyHandler({})).open(went, timeout=20) as r:
        eq("the browser may be closed", "You can close this page" in r.read().decode(), True)
    wait("WordPress is linked", lambda: a.js("return S.stores.find(s=>s.id==='woo').linked && !S.busy && !S.dialog"))
    kept = json.loads((out / "keys/woo").read_text())
    eq("with a password of its own that never stands in an address", (kept["id"], kept["secret"], kept["loose"]), ("woody", "AppPass123", False))
    a.close()
finally:
    for p in reversed(procs):
        os.killpg(p.pid, signal.SIGTERM)
print("ALL GOOD" if not bad else f"{len(bad)} went wrong: {bad}")
sys.exit(bool(bad))
