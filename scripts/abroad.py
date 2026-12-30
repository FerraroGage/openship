"""An order that goes to Canada, in the real app against the pretend stores: its customs form, the price, the label with
its papers, and that the next form is filled in already. Starts like real.py, on ports of its own."""
import pathlib, sys

src = (pathlib.Path(__file__).parent / "real.py").read_text()
for was, now in [("4445", "4459"), ("9911", "9931"), ('":97"', '":87"'), ('standins.py"))', 'standins.py"), "9931", "abroad")')]:
    src = src.replace(was, now)
exec(compile(src[:src.index("try:\n    a = App()")], "real.py", "exec"))
try:
    a = App()
    a.click("[data-skipsetup]")
    wait("the first screen", lambda: a.text(".hero"))
    a.js("return Promise.all([setting('from',JSON.stringify({name:'Shop',street1:'1 Example St',city:'Boise',state:'ID',zip:'83702',country:'US',phone:'2085550100'})),setting('shipPrinter','pdf'),setting('checkAddress',0),setting('email','shop@example.com')]).then(()=>1)")
    a.js("return invoke('store_unlink',{store:'ebay'}).then(()=>invoke('postage_link',{key:'shippo_live_standin'})).then(()=>invoke('store_link',{store:'shopify',typed:{shop:'my-shop',id:'i',secret:'s'}})).then(relink).then(()=>invoke('sync')).then(getOrders).then(()=>{S.view='home';draw();return 1})")
    eq("Home says that a form is missing", wait("the line", lambda: a.text("[data-due=customs]") or a.js("return document.querySelector('#main').innerText.includes('customs form')&&'customs form'")), lambda t: "customs form" in t)
    a.js("S.view='orders';S.order=S.orders.find(o=>o.no==='#1003').id;S.picked=new Set([S.order]);draw()")
    eq("so does the order", wait("the panel", lambda: a.text("aside.pane.side .dup")), lambda t: "Canada" in t and "customs form" in t)
    time.sleep(.3)
    a.shot("abroad-need")

    # Without the form there is no price, and nobody is asked
    n = len(said())
    why = a.js("const o=S.orders.find(o=>o.no==='#1003');return invoke('parcel',{key:o.key,parcel:{ounces:20,long:10,wide:8,high:6}}).then(()=>invoke('price',{ids:[o.id],fast:false})).then(()=>'',String)")
    eq("no price before that", why, lambda t: "needs a customs form" in t)
    eq("and nothing was asked", [x[1] for x in said()[n:] if x[1].startswith("/shippo")], [])

    a.click("[data-customs]")
    wait("the form", lambda: a.text("#dlg .cusg"))
    a.shot("abroad-empty")
    a.click("[data-customskeep]")
    eq("it says what is missing", wait("why", lambda: a.text("#dlg .warn")), lambda t: "plain words" in t)
    a.fill("#cu-words-0", "Heating element for a clothes dryer, metal")
    pick = lambda q, v: a.js("const s=document.querySelector(arguments[0]);s.value=arguments[1];s.dispatchEvent(new Event('input',{bubbles:true}));s.dispatchEvent(new Event('change',{bubbles:true}))", q, v)
    pick("#cu-origin-0", "MX")
    pick("#cu-pick-0", "845190")
    eq("the code is filled in", a.js("return document.querySelector('#cu-hs-0').value"), "8451.90")
    a.fill("#cu-phone", "613 555 0100")
    a.fill("#cu-who", "Sam Seller")
    a.click("[data-customskeep]")
    eq("it wants the tick", wait("why", lambda: a.text("#dlg .warn")), lambda t: "Tick" in t)
    a.click("#cu-yes")
    time.sleep(.3)
    a.shot("abroad-form")
    a.click("[data-customskeep]")
    a.toast("The customs form is ready")
    eq("the order says so", wait("it", lambda: a.text("aside.pane.side")), lambda t: "is filled in" in t)

    a.click("[data-price]")
    wait("a price", lambda: a.text(".bill strong"), 20)
    form = [x[3] for x in said() if x[1] == "/shippo/customs/declarations/"][-1]
    thing = form["items"][0]
    eq("what customs hears", (form["contents_type"], form["certify"], form["certify_signer"], form["eel_pfc"], form["incoterm"], thing["description"], thing["quantity"], thing["value_amount"], thing["origin_country"], thing["tariff_number"], thing["net_weight"]),
       ("MERCHANDISE", True, "Sam Seller", "NOEEI_30_36", "DDU", "Heating element for a clothes dryer, metal", 2, "19.00", "MX", "845190", "20"))
    sent = [x[3] for x in said() if x[1] == "/shippo/shipments/"][-1]
    eq("and the carrier", (sent["address_to"]["country"], sent["address_to"]["phone"], sent["customs_declaration"]), ("CA", "613 555 0100", "customs-1"))
    a.click("[data-pay]")
    wait("it on its way", lambda: a.js("return S.orders.find(o=>o.no==='#1003').status==='shipped'"), 30)
    eq("bought as pages", [x[3]["label_file_type"] for x in said() if x[0] == "POST" and x[1] == "/shippo/transactions/"], ["PDF_4x6"])
    saved = lambda: sorted(p.name for p in out.rglob("*1003.pdf"))
    eq("the label and the papers are in Downloads", wait("them", lambda: len(saved()) >= 2 and saved()), ["Customs papers 1003.pdf", "Label 1003.pdf"])
    for p in out.rglob("Label 1003.pdf"):
        p.unlink()
    a.js("return invoke('reprint',{ids:[S.orders.find(o=>o.no==='#1003').id]}).then(()=>1)")
    eq("it can be had again", wait("it", lambda: "Label 1003.pdf" in saved()), True)

    # One that stays in the country is as before
    a.js("const o=S.orders.find(o=>o.no==='#1001');S.tab='ready';S.order=o.id;S.picked=new Set([o.id]);S.quote=null;return invoke('parcel',{key:o.key,parcel:{ounces:20,long:10,wide:8,high:6}}).then(getOrders).then(()=>{draw();return 1})")
    a.click("[data-price]")
    wait("a price", lambda: a.text(".bill strong"), 20)
    a.click("[data-pay]")
    wait("it on its way", lambda: a.js("return S.orders.find(o=>o.no==='#1001').status==='shipped'"), 30)
    eq("a picture, and no form", ([x[3]["label_file_type"] for x in said() if x[0] == "POST" and x[1] == "/shippo/transactions/"][-1], len([x for x in said() if x[1] == "/shippo/customs/declarations/"])), ("PNG", 1))
    a.close()
finally:
    for p in reversed(procs):
        os.killpg(p.pid, signal.SIGTERM)
print("ALL GOOD" if not bad else f"{len(bad)} went wrong: {bad}")
sys.exit(bool(bad))
