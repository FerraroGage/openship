"""Moving over from ShipStation in the real app: a wrong key, a look, what comes over, a second time, the way back, and the
same from files. Starts like real.py, on ports of its own."""
import pathlib, sys

src = (pathlib.Path(__file__).parent / "real.py").read_text()
for was, now in [("4445", "4473"), ("9911", "9945"), ('":97"', '":73"'), ('standins.py"))', 'standins.py"), "9945")')]:
    assert was in src, was
    src = src.replace(was, now)
exec(compile(src[:src.index("try:\n    a = App()")], "real.py", "exec"))
import urllib.request
asked = lambda: [x for x in json.load(urllib.request.urlopen("http://127.0.0.1:9945/log")) if x[1].startswith("/shipstation")]
try:
    a = App()
    a.click("[data-skipsetup]")
    wait("the first screen", lambda: a.text(".hero"))
    a.js("return invoke('store_link',{store:'shopify',typed:{shop:'my-shop',id:'i',secret:'s'}}).then(relink).then(()=>1)")
    wait("the orders", lambda: a.js("return getOrders().then(()=>S.orders.filter(o=>o.status==='ready').length>1)"))
    was = json.loads(a.js("return JSON.stringify([S.items.length,S.orders.length,S.orders.find(o=>/1001/.test(o.no)).id,S.orders.find(o=>/1002/.test(o.no)).id])"))
    items, orders, one, two = was
    a.click("nav [data-view=stores]")
    a.click("[data-switch]")
    wait("the page", lambda: a.text(".swways"))
    a.shot("move-start")
    a.fill("#k-swkey", "key"); a.fill("#k-swsecret", "wrong")
    a.click("[data-swlook]")
    eq("a wrong secret says so", wait("the words", lambda: a.text(".swpage>.warn")), lambda t: "doesn’t take that key" in t and "wrong" not in t)
    a.fill("#k-swsecret", "secret")
    a.click("[data-swlook]")
    wait("what was found", lambda: a.text(".swfound"))
    seen = json.loads(a.js("return JSON.stringify(S.sw.seen)"))
    eq("every page of products", [seen["products"]["all"], seen["products"]["bare"]], [602, 1])
    eq("the orders that wait", [seen["waiting"][k] for k in ("all", "here", "lonely")], [3, 2, 1])
    eq("the past ones", seen["past"], lambda p: p[2] == 41 and p[0] <= p[1])
    a.shot("move-found")
    a.click("[data-swrun]")
    wait("the report", lambda: a.text(".swdone"))
    a.shot("move-report")
    o = lambda i, k: a.js("return JSON.stringify(S.orders.find(o=>o.id===arguments[0])[arguments[1]]??null)", i, k)
    eq("the tags", json.loads(o(one, "tags")), ["Fragile", "Ask first"])
    eq("the note", json.loads(o(one, "note")), "Call before it ships")
    eq("on hold until its day", [json.loads(o(two, "status")), len(json.loads(o(two, "until")))], ["hold", 10])
    eq("the one that no store has stays out", a.js("return S.orders.some(o=>o.no==='M-3001')"), False)
    past = "return S.orders.filter(o=>o.label.state==='moved').length"
    n = a.js(past)
    eq("past shipments are here", n, lambda n: 15 < n < 41)
    a.js("Object.assign(S,{view:'orders',tab:'shipped',oq:'9400100000000000000001'});draw();return 1")
    eq("one is found by its tracking number", a.js("return seen().length"), 1)
    a.js("S.order=seen()[0].id;draw();return 1")
    eq("nothing about it can be bought or printed", a.js("return document.querySelectorAll('.side :is([data-price],[data-pay],[data-again],[data-sendback],[data-cancellabel],[data-lookfor])').length"), 0)
    a.shot("move-past")
    # A second time
    a.js("S.oq='';return A.switch().then(()=>A.swback()).then(()=>1)")
    a.js("return A.swlook().then(()=>1)")
    a.js("return A.swrun().then(()=>1)")
    eq("a second time brings nothing", [a.js("return S.sw.report.did.length"), a.js(past)], [0, n])
    a.click("[data-swundo]"); a.click("[data-doswundo]")
    wait("it to be taken back", lambda: a.js("return S.sw.back&&!S.sw.busy"))
    eq("everything is as it was", [a.js("return S.items.length"), a.js("return S.orders.length"), json.loads(o(one, "tags")), json.loads(o(two, "status"))], [items, orders, [], "ready"])
    eq("it only ever read", {x[0] for x in asked()}, {"GET"})
    # Files
    files = pathlib.Path(out) / "from-shipstation"; files.mkdir(exist_ok=True)
    (files / "products.csv").write_text("SKU,Name,WarehouseLocation,WeightOz,Length,Width,Height\nFILE-1,From a file,C-01,8,7,5,5\n")
    (files / "orders.csv").write_text("Order - Number,Order - Status,Tags,Notes - Internal,Market - Marketplace Name\n1001,Awaiting Shipment,Fragile,From the file,Shopify\n")
    a.js("return invoke('switch_files',{paths:arguments[0],anew:true}).then(x=>{S.x=x;return 1})", [str(files / "products.csv"), str(files / "orders.csv")])
    eq("files are known by their headings", a.js("return S.x.files.map(f=>f[1]).join()"), "products,orders")
    a.js("return invoke('switch_run',{want:{products:true,orders:true}}).then(getOrders).then(()=>1)")
    eq("a note from a file", json.loads(o(one, "note")), "From the file")
    a.js("return invoke('switch_forget').then(()=>1)")
    eq("the key is gone", a.js("return invoke('switch_now').then(x=>x.key)"), False)
    a.close()
finally:
    for p in reversed(procs):
        os.killpg(p.pid, signal.SIGTERM)
print("ALL GOOD" if not bad else f"{len(bad)} went wrong: {bad}")
sys.exit(bool(bad))
