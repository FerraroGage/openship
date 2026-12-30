"""The packing table in the real app, against the pretend stores: a USB scale (its bytes come from a file), a rule that
picks the shipping, and USPS coming for the boxes. Starts like real.py, on ports of its own."""
import os, pathlib, sys, tempfile

scale = pathlib.Path(tempfile.mkdtemp()) / "scale"
os.environ["OPENSHIP_SCALE"] = str(scale)
put = lambda tenths, state=4: scale.write_bytes(bytes([3, state, 11, 255, tenths % 256, tenths // 256]))
empty = lambda: put(0, 2)
src = (pathlib.Path(__file__).parent / "real.py").read_text()
for was, now in [("4445", "4462"), ("9911", "9934"), ('":97"', '":84"'), ('standins.py"))', 'standins.py"), "9934")')]:
    assert was in src, was
    src = src.replace(was, now)
exec(compile(src[:src.index("try:\n    a = App()")], "real.py", "exec"))
try:
    a = App()
    a.click("[data-skipsetup]")
    wait("the first screen", lambda: a.text(".hero"))
    a.js("return Promise.all([setting('from',JSON.stringify({name:'Shop & Co',street1:'1 Example St',city:'Boise',state:'ID',zip:'83702',country:'US',phone:'2085550100'})),setting('email','shop@example.com'),setting('shipPrinter','pdf'),setting('checkAddress',0),setting('rules',JSON.stringify([{name:'By UPS',when:[{what:'total',how:'over',value:'0'}],then:[{do:'by',value:'ups 2'}]}]))]).then(()=>1)")
    a.js("return invoke('postage_link',{key:'shippo_live_standin'}).then(()=>invoke('store_link',{store:'shopify',typed:{shop:'my-shop',id:'i',secret:'s'}})).then(relink).then(()=>1)")
    wait("the orders", lambda: a.js("return getOrders().then(()=>S.orders.filter(o=>o.status==='ready').length>1)"))
    show = lambda n: a.js("const o=S.orders.filter(o=>o.status==='ready')[arguments[0]];S.view='orders';S.tab='ready';S.order=o.id;S.picked=new Set([o.id]);S.quote=null;draw();return o.id", n)
    typed = lambda: a.js("return parcelNow().ounces")

    # No scale: nothing about one
    one = show(0)
    time.sleep(1)
    eq("without a scale there is no word of it", a.text("#scl"), "")
    empty()
    wait("the scale", lambda: a.text("#scl") == "The scale is empty.", 12)
    put(355, 3)
    time.sleep(1.2)
    eq("it waits while the box moves", typed(), 0)
    put(355)
    eq("the weight fills in by itself", wait("the weight", lambda: typed() == 35.5 and [a.js("return [document.querySelector('#lb').value,document.querySelector('#oz').value]")][0]), ["2", "3.5"])
    a.shot("desk-weight")

    # The rule
    eq("the panel says what a rule picked", a.text(".sec p.sm:has([data-anyway])"), lambda t: t and "UPS 2nd Day Air" in t)
    a.click("[data-price]")
    eq("and that is what it goes with", wait("a price", lambda: a.text(".bill span"), 20), "UPS 2nd Day Air")
    a.shot("desk-rule")
    a.js("return invoke('order_extra',{ids:[S.order],extra:{cover:0,sign:'',by:'dhl'}}).then(()=>{S.quote=null;return getOrders()}).then(()=>draw())")
    a.click("[data-price]")
    eq("it says when nobody offers it", wait("a price", lambda: a.text(".bill span") and a.text(".sec p.warn.sm"), 20), lambda t: "Nobody offers that" in t)
    a.shot("desk-missed")
    a.click("[data-anyway]")
    wait("the line gone", lambda: a.js("return !document.querySelector('[data-anyway]')"))
    a.click("[data-price]")
    eq("it can be left to the price", wait("a price", lambda: a.text(".bill span"), 20), lambda t: t.startswith("USPS"))

    # The box is still there when the next order opens
    other = a.js("const k=S.orders.find(o=>o.id===arguments[0]).key;return S.orders.filter(o=>o.status==='ready').findIndex(o=>o.key!==k&&!o.parcel)", one)
    show(other)
    time.sleep(2)
    eq("the box of the order before isn't taken for this one", (typed(), "Use it" in (a.text("#scl") or "")), (0, True))
    empty(); time.sleep(1.2); put(142)
    wait("the next weight", lambda: typed() == 14.2)
    put(142, 6)
    wait("too much", lambda: "off" in (a.text("#scl") or ""))
    put(142)
    a.js("document.querySelector('#oz').value='9';document.querySelector('#oz').dispatchEvent(new Event('input',{bubbles:true}))")
    time.sleep(1.5)
    eq("what was typed stays", typed(), 9)
    a.click("[data-usescale]")
    eq("until it's asked for", typed(), 14.2)

    # On the Pack page
    empty()
    a.js("S.quote=null;return A.view('pack')")
    a.click("[data-packthese=all]")
    wait("the list", lambda: a.js("return !!document.querySelector('#w')"))
    a.js("const r=S.pack.run,i=r.stops.findIndex(s=>!s.parcel);if(i>=0)return A.stop(i)")
    wait("a group without a weight", lambda: a.js("const s=S.pack.run.stops[S.pack.run.at];return !s.parcel&&document.querySelector('#w')&&document.querySelector('#w').value===''"))
    time.sleep(1.2); put(201)
    eq("the group gets its weight", wait("it", lambda: a.js("const s=S.pack.run.stops[S.pack.run.at];return s.parcel&&s.parcel.ounces")), 20.1)
    a.shot("desk-pack")
    a.js("return invoke('pack_end').then(()=>1)")

    # USPS comes
    pick = lambda q, v: a.js("const s=document.querySelector(arguments[0]);s.value=arguments[1];s.dispatchEvent(new Event('input',{bubbles:true}));s.dispatchEvent(new Event('change',{bubbles:true}))", q, v)
    buy = lambda n, what: a.js("const o=S.orders.filter(o=>o.status==='ready')[0];return invoke('parcel',{key:o.key,parcel:{ounces:20,long:10,wide:8,high:6}}).then(()=>invoke('order_extra',{ids:[o.id],extra:{cover:0,sign:'',by:arguments[1]}})).then(()=>invoke('price',{ids:[o.id],fast:false})).then(q=>invoke('buy',{quote:q.id})).then(()=>getOrders()).then(()=>S.orders.find(x=>x.id===o.id).label.service,String)", n, what)
    eq("one goes by Ground", buy(0, "usps ground"), lambda t: "Ground" in t)
    a.js("S.view='orders';A.go('shipped')")
    a.js("return A.pickup()")
    eq("USPS doesn't come for that one alone", wait("why", lambda: a.text("#dlg p.dim")), lambda t: "at least one box" in t)
    a.click("[data-shut]")
    eq("one goes by Priority", buy(0, "usps priority"), lambda t: "Priority" in t)
    a.js("draw()")
    a.js("return A.pickup()")
    wait("the window", lambda: a.js("return !!document.querySelector('#k-place')"))
    eq("both can stand there", a.text("#dlg p.dim"), lambda t: "1 box is ready" in t and "Put the other one beside it" in t)
    pick("#k-place", "Other")
    a.click("[data-dopickup]")
    eq("somewhere else needs a word", wait("why", lambda: a.text("#dlg .warn")), "Say where the boxes will be.")
    a.fill("#k-note", "On the bench")
    a.shot("desk-pickup")
    a.click("[data-dopickup]")
    a.toast("USPS comes")
    asked = [x[3] for x in said() if x[0] == "POST" and x[1] == "/shippo/pickups/"]
    where = asked[0]["location"]
    eq("what USPS hears", (len(asked), len(asked[0]["transactions"]), where["building_location_type"], where["instructions"], "&" in where["address"]["name"], where["address"]["phone"], where["address"]["email"]), (1, 1, "Other", "On the bench", False, "2085550100", "shop@example.com"))
    a.js("return A.pickup()")
    eq("the number is there afterwards", wait("it", lambda: a.text("#dlg p b") and a.text("#dlg")), lambda t: "WTC123" in t and "2 boxes" in t)
    a.shot("desk-coming")
    a.close()
finally:
    for p in reversed(procs):
        os.killpg(p.pid, signal.SIGTERM)
print("ALL GOOD" if not bad else f"{len(bad)} went wrong: {bad}")
sys.exit(bool(bad))
