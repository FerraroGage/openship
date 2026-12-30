"""Stock in two buildings, lot numbers, and other programs that are told or ask, in the real app against the pretend
stores. Starts like real.py, on ports of its own."""
import hashlib, hmac, pathlib, sys, urllib.error

src = (pathlib.Path(__file__).parent / "real.py").read_text()
for was, now in [("4445", "4472"), ("9911", "9944"), ('":97"', '":74"'), ('standins.py"))', 'standins.py"), "9944")')]:
    assert was in src, was
    src = src.replace(was, now)
src = src[:src.index("try:\n    a = App()")].replace("env = {**os.environ,", 'env = {**os.environ, "OPENSHIP_TELL_EVERY": "1", "NOTED": "1",', 1)
exec(compile(src, "real.py", "exec"))


def http(url, body=None, key=None):
    r = urllib.request.Request(url, json.dumps(body).encode() if body is not None else None, {"Authorization": f"Bearer {key}"} if key else {})
    try:
        with urllib.request.build_opener(urllib.request.ProxyHandler({})).open(r, timeout=20) as f:
            return f.status, json.loads(f.read() or b"null")
    except urllib.error.HTTPError as e:
        b = e.read()
        return e.code, json.loads(b) if b else None


try:
    a = App()
    a.click("[data-skipsetup]")
    wait("the first screen", lambda: a.text(".hero"))
    a.js("return Promise.all([setting('from',JSON.stringify({name:'Shop',street1:'1 Example St',city:'Boise',state:'ID',zip:'83702',country:'US',phone:'2085550100'})),setting('email','shop@example.com'),setting('autoVoice','0')]).then(()=>1)")
    a.js("return invoke('postage_link',{key:'shippo_live_standin'}).then(relink).then(()=>1)")
    a.js("return invoke('add',{item:{...blank(),name:'Door gasket',partNo:'DG-55',count:9,price:'12.50',weight:'8'}}).then(reload).then(()=>1)")
    item = a.js("return S.items[0].id")
    # Nothing of this shows with one address
    a.js("S.item=arguments[0];S.view='part';draw()", item)
    eq("one address, one count", a.js("return !!document.querySelector('.rooms')"), False)
    a.js("return setting('froms',JSON.stringify([{id:'2',title:'Garage',street1:'9 Side St',city:'Kent',state:'WA',zip:'98030'}])).then(()=>{draw();return 1})")
    a.fill("#room-2", "7")
    a.js("document.querySelector('#room-2').dispatchEvent(new Event('change',{bubbles:true}))")
    wait("seven there", lambda: a.js("return roomOf(find(arguments[0]),'2')===7&&roomOf(find(arguments[0]),'')===2", item))
    a.click(f"[data-roomby='{item} 2 -1']")
    eq("one goes back", wait("six there", lambda: a.js("return roomOf(find(arguments[0]),'2')===6&&roomOf(find(arguments[0]),'')===3", item)), True)
    a.shot("rooms-part")
    a.js("return setting('fromStock','1').then(()=>1)")

    # Telling
    a.js("openSet('Advanced')")
    a.js("document.querySelectorAll('.fold:not(.open)>.foldh').forEach(b=>b.click())")
    wait("the panel", lambda: a.js("return !!document.querySelector('#tell-new')"))
    a.fill("#tell-new", "http://somewhere.example.com/x")
    a.click("[data-tellon]")
    wait("an open address is refused", lambda: a.js("return (S.tellWoe||'').includes('https://')"))
    a.fill("#tell-new", "http://127.0.0.1:9944/hook/a")
    a.click("[data-tellon]")
    wait("it is on", lambda: a.js("return !!S.programs?.url"))
    a.js("document.querySelector('#tell-url').scrollIntoView({block:'center'})")
    a.shot("programs-tell")
    got = lambda down=0: http(f"http://127.0.0.1:9944/hooks?down={down}")[1]
    eq("a test went out", [g[0] for g in got()], ["test"])

    # Asking
    a.click("[data-asknew]")
    key = wait("the key", lambda: a.js("return S.programs?.ask"))
    a.js("return invoke('phone_on').then(seePrograms).then(()=>{draw();return 1})")
    at = wait("the address", lambda: a.js("return S.programs.at"))
    a.js("document.querySelector('#ask-key').scrollIntoView({block:'center'})")
    a.shot("programs-ask")
    eq("nobody gets in without the key", [http(at + "/parts")[0], http(at + "/parts", key="0" * 32)[0]], [404, 404])
    eq("the parts, for one with the key", [(p["part_number"], p["count"]) for p in http(at + "/parts", key=key)[1]["parts"]], [("DG-55", 9)])
    buyer = {"name": "Jo Day", "street1": "12 Main St", "city": "Kent", "state": "WA", "zip": "98032", "email": "jo@example.com"}
    code, made = http(at + "/orders", {"number": "WEB-1", "buyer": buyer, "lines": [{"part_number": "dg55", "count": 5, "price": "12.50"}], "shipping": "7.50"}, key)
    eq("a program puts an order in", (code, made["number"], made["total"], made["lines"][0]["part_number"]), lambda x: x[0] == 200 and x[2] == "70.00" and x[3] == "DG-55")
    eq("one without an address is turned away", http(at + "/orders", {"buyer": {"name": "Jo"}, "lines": [{"part_number": "DG-55"}]}, key), lambda x: x[0] == 400 and "street" in x[1]["error"])
    eq("it is in the list", [o["number"] for o in http(at + "/orders?status=ready", key=key)[1]["orders"]], [made["number"]])
    eq("nothing else is there", http(at + "/buy", {}, key)[0], 404)

    new = wait("it was told", lambda: [g for g in got() if g[0] == "order.new"])
    secret = a.js("return S.programs.secret")
    eq("signed, and without the buyer", (new[0][1], "buyer" in json.loads(new[0][2])["order"]), ("sha256=" + hmac.new(secret.encode(), new[0][2].encode(), hashlib.sha256).hexdigest(), False))

    # Five are only in the garage, so it goes from there
    o = made["id"]
    a.js("return getOrders().then(()=>1)")
    eq("it goes from where the parts are", a.js("return S.orders.find(o=>o.id===arguments[0]).from", o), "2")
    a.js("return invoke('order_from',{ids:[arguments[0]],place:''}).then(getOrders).then(()=>{A.view('orders');A.o(arguments[0]);return 1})", o)
    eq("an order says when its parts are elsewhere", wait("the line", lambda: a.js("return [...document.querySelectorAll('aside .warn')].map(x=>x.textContent).find(t=>t.includes('Not enough at'))")), lambda t: "DG-55, 3 there" in t and "Garage" in t)
    a.shot("rooms-order")
    a.js("return invoke('order_from',{ids:[arguments[0]],place:'2'}).then(getOrders).then(()=>1)", o)

    # One lot number for all five
    a.js("return change(arguments[0],{serials:'lot'}).then(getOrders).then(()=>1)", item)
    a.js("return invoke('pack_start',{ids:[arguments[0]]}).then(()=>{A.view('pack');return 1})", o)
    eq("one number for the lot", wait("the box", lambda: a.js("return document.querySelectorAll('[data-serial]').length")), 1)
    eq("it is called that", a.text(".serials"), lambda t: "Lot number" in t)
    a.js("return scan('lot-77').then(()=>1)")
    wait("noted", lambda: "All noted" in (a.text(".serials") or ""))
    a.shot("lot-pack")
    a.js("return invoke('pack_end').then(()=>1)")

    # A message from the buyer, a day to wait for, and somebody to pack it
    a.js("return invoke('store_link',{store:'shopify',typed:{shop:'my-shop',id:'i',secret:'s'}}).then(()=>invoke('sync',{store:null})).then(getOrders).then(()=>1)")
    n = wait("an order with a message", lambda: a.js("return S.orders.find(o=>o.said)?.id"))
    a.js("A.view('orders');A.go('ready');A.o(arguments[0])", n)
    eq("it stands on the order", a.text("aside .wrote"), lambda t: "Back door, please" in t)
    a.shot("said-order")
    a.click(f"[data-hold='{n}']")
    wait("on hold", lambda: a.js("return S.orders.find(o=>o.id===arguments[0]).status==='hold'", n))
    a.js("A.go('hold');A.o(arguments[0]);const u=document.querySelector('#until');u.value=dayAhead(2);u.dispatchEvent(new Event('change',{bubbles:true}))", n)
    wait("the day", lambda: a.js("const o=S.orders.find(o=>o.id===arguments[0]);return o.until===dayAhead(2)&&o.status==='hold'", n))
    a.js("return invoke('hold_until',{ids:[arguments[0]],day:dayAhead(0)}).then(()=>1)", n)
    eq("it comes back by itself on its day", wait("ready again", lambda: a.js("return getOrders().then(()=>S.orders.find(o=>o.id===arguments[0]).status)", n) == "ready"), True)
    a.js("return invoke('order_whose',{ids:[arguments[0]],who:'Lee'}).then(getOrders).then(()=>1)", n)
    eq("it is Lee's", a.js("return S.orders.find(o=>o.id===arguments[0]).whose", n), "Lee")
    a.js("return invoke('pack_start',{ids:[arguments[0]]}).then(()=>{A.view('pack');return 1})", n)
    eq("the message is there while packing", wait("it", lambda: a.text(".wrotes")), lambda t: "Back door, please" in t)
    eq("and the voice says that there is one", a.pack()["saying"], lambda t: "The buyer left a message" in t)
    a.shot("said-pack")

    # Notes for whoever packs: on the product, on one part of the order, and what the buyer filled in for that part
    eq("the buyer's words stand under the part", a.text(".tolds"), lambda t: "Name on it: Print labels" in t and "_app" not in t)
    p = a.js("const l=S.orders.find(o=>o.id===arguments[0]).lines[0];return invoke('add',{item:{...blank(),name:l.name,partNo:l.sku,count:9,care:'It breaks, wrap it twice'}}).then(i=>reload().then(()=>i.id))", n)
    a.js("return invoke('pack_end').then(()=>invoke('sync',{store:null})).then(getOrders).then(()=>invoke('pack_start',{ids:[arguments[0]]})).then(()=>{A.view('pack');return 1})", n)
    eq("how to pack it stands there too", wait("the strip", lambda: a.text(".carebar")), lambda t: "It breaks, wrap it twice" in t)
    eq("and is read out", a.pack()["saying"], lambda t: "Careful: it breaks, wrap it twice." in t and "Print labels" not in t)
    a.js("A.view('orders');A.o(arguments[0]);const i=document.querySelector('.linenote');i.value='Add the screws';i.dispatchEvent(new Event('change',{bubbles:true}))", n)
    wait("the note is kept", lambda: a.js("return S.orders.find(o=>o.id===arguments[0]).lines[0].note==='Add the screws'", n))
    a.shot("note-order")
    a.js("return invoke('sync',{store:null}).then(getOrders).then(()=>{A.view('pack');return 1})")
    eq("it stays when the store says the order again", a.js("return S.orders.find(o=>o.id===arguments[0]).lines[0].note", n), "Add the screws")
    eq("it's on the table right away", wait("it", lambda: "Add the screws" in (a.text(".tolds") or "")), True)
    a.js("return invoke('pack_type',{text:'what is the note'}).then(()=>1)")
    eq("asked for, all of it is read", wait("the answer", lambda: "Add the screws" in a.pack()["saying"] and a.pack()["saying"]), lambda t: "wrap it twice" in t and "Print labels" not in t)
    a.shot("note-pack")
    a.js("return change(arguments[0],{care:'Lay it flat'}).then(()=>1)", p)
    wait("a change on the product shows at once", lambda: "Lay it flat" in (a.text(".carebar") or "") or a.js("draw()"))
    a.js("return invoke('pack_end').then(()=>1)")

    # It ships while the other program is down, and that hears of it later
    got(1)
    k = a.js("return S.orders.find(o=>o.id===arguments[0]).key", o)
    a.js("return invoke('parcel',{key:arguments[0],parcel:{ounces:12,long:9,wide:6,high:4}}).then(()=>1)", k)
    a.js("return invoke('price',{ids:[arguments[0]],fast:false}).then(q=>invoke('buy',{quote:q.id})).then(getOrders).then(reload).then(()=>1)", o)
    eq("five came off the garage's shelf", a.js("const i=find(arguments[0]);return [i.count,roomOf(i,'2'),roomOf(i,'')]", item), [4, 1, 3])
    wait("the reason", lambda: a.js("return invoke('programs_now').then(p=>p.woe)"))
    got(0)
    out = wait("the news of it", lambda: [g for g in got() if g[0] == "order.shipped"])
    eq("with the tracking number", json.loads(out[0][2])["order"]["label"]["tracking"], lambda t: len(t) > 5)
    eq("a count from a program", http(at + "/count", {"part_number": "DG-55", "count": 12}, key), (200, {"part_number": "DG-55", "count": 12}))
    eq("each thing was told once", sorted({(g[0], json.loads(g[2])["order"].get("id")) for g in got()}) == sorted((g[0], json.loads(g[2])["order"].get("id")) for g in got()) and len(got()) > 3, True)
    a.js("return invoke('ask_key',{on:false}).then(()=>1)")
    eq("without a key nobody asks any more", http(at + "/parts", key=key)[0], 404)
    a.js("return invoke('phone_off').then(()=>1)")
    a.close()
finally:
    for p in reversed(procs):
        os.killpg(p.pid, signal.SIGTERM)
print("ALL GOOD" if not bad else f"{len(bad)} went wrong: {bad}")
sys.exit(bool(bad))
