"""Links every kind of website in the real app, against pretend ones: orders come in, a label is bought and the tracking
number goes back, and the counts are kept the same. Starts like real.py, on ports of its own."""
import json, pathlib, sys, urllib.request

src = (pathlib.Path(__file__).parent / "real.py").read_text()
for was, now in [("4445", "4455"), ("9911", "9921"), ('":97"', '":88"'), ('standins.py"))', 'standins.py"), "9921")')]:
    src = src.replace(was, now)
exec(compile(src[:src.index("try:\n    a = App()")], "real.py", "exec"))
sites = lambda: json.load(urllib.request.urlopen("http://127.0.0.1:9921/sites"))
KEYS = {
    "wix": {"key": "IST.good", "site": "https://manage.wix.com/dashboard/a1b2c3d4-1111-2222-3333-444455556666/home"},
    "godaddy": {"key": "good", "site": "store-1"},
    "woo": {"url": "myshop.com/wp-admin/", "id": "ck_good", "secret": "cs_good"},
    "squarespace": {"key": "sq-good"},
    "site": {"url": "myshop.com/ship.php", "id": "ship", "secret": "pass"},
}
WANT = {
    "wix": ("#10001", 2, "White", "Wendy Wix", "10001 Wix St", "ID", 2800, "wix10001@example.com"),
    "godaddy": ("#501", 1, "Large", "Gail Dad", "20 Daddy St", "ID", 1400, "gail@example.com"),
    "woo": ("#301", 2, "White", "Woody Press", "30 Press St", "ID", 4200, "woody@example.com"),
    "squarespace": ("#601", 1, "Left", "Sue Square", "40 Space St", "NV", 1400, "sue@example.com"),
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
    a.shot("site-stores")
    a.click("nav [data-view=orders]")
    a.shot("site-orders")
    # Counts, for those that let an app see them
    a.click("nav [data-view=stores]")
    eq("only those that let an app see them show counts", a.js("return [...document.querySelectorAll('[data-stock]')].map(b=>b.dataset.stock).join()"), "ebay,wix,woo,squarespace")
    for id in ["wix", "woo", "squarespace"]:
        a.js("return invoke('stock_look',{store:arguments[0]}).then(()=>invoke('stock_send',{store:arguments[0],always:true})).then(()=>1)", id)
    now = sites()
    left = 40 - a.js("return promisedOf(S.items[0].id)")
    eq("the counts are the same everywhere", [now["wix"]["quantity"], now["woo"]["11"], now["squarespace"]["sv1"]], [left] * 3)
    eq("a part that isn't here is left alone", now["woo"]["12/21"], 4)
    # Labels, and the number goes back
    a.click("nav [data-view=stores]")
    a.click("[data-connect=shippo]")
    a.fill("#k-key", "shippo_live_standin")
    a.click("[data-link]")
    a.toast("Postage is ready")
    eq("labels are bought", a.js("return (async()=>{const l=S.orders.filter(o=>o.status==='ready'), ids=l.map(o=>o.id); for(const key of new Set(l.map(o=>o.key))) await invoke('parcel',{key,parcel:{ounces:12,long:10,wide:8,high:4}}); const q=await invoke('price',{ids,fast:false}); await invoke('buy',{quote:q.id}); await getOrders()})().then(()=>1).catch(e=>String(e))"), 1)
    wait("everyone has the number", lambda: sum(len(v) for v in sites()["told"].values()) >= 6, 30)
    t = sites()["told"]
    eq("Wix", t["wix"], lambda t: len(t) == 1 and t[0][0] == "wix-10001" and t[0][2] == "usps" and t[0][3][0]["id"] == "line-10001")
    eq("GoDaddy keeps its own notes", t["godaddy"], lambda t: len(t) == 1 and t[0][1][0] == "Leave at the door" and "Tracking number" in t[0][1][1] and t[0][2] == {"fulfillmentStatus": "FULFILLED"} and t[0][3] == {"channelId": "ch-1", "storeId": "store-1"})
    eq("WordPress", t["woo"], lambda t: len(t) == 2 and t[0][2] is True and "usps.com" in t[0][1] and t[1] == ["301", "completed"])
    eq("Squarespace", t["squarespace"], lambda t: len(t) == 1 and t[0][2] is True)
    eq("the other cart", t["site"], lambda t: len(t) == 1 and t[0][0] == "C-77" and t[0][2] == "usps" and "<TrackingNumber>9400" in t[0][3])
    a.close()
finally:
    for p in reversed(procs):
        os.killpg(p.pid, signal.SIGTERM)
print("ALL GOOD" if not bad else f"{len(bad)} went wrong: {bad}")
sys.exit(bool(bad))
