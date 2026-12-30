"""Shipping from more than one address, in the real app against the pretend stores. Starts like real.py, on ports of its own."""
import pathlib, sys

src = (pathlib.Path(__file__).parent / "real.py").read_text()
for was, now in [("4445", "4464"), ("9911", "9936"), ('":97"', '":82"'), ('standins.py"))', 'standins.py"), "9936")')]:
    assert was in src, was
    src = src.replace(was, now)
exec(compile(src[:src.index("try:\n    a = App()")], "real.py", "exec"))
try:
    a = App()
    a.click("[data-skipsetup]")
    wait("the first screen", lambda: a.text(".hero"))
    a.js("return Promise.all([setting('from',JSON.stringify({name:'Shop',street1:'1 Example St',city:'Boise',state:'ID',zip:'83702',country:'US',phone:'2085550100'})),setting('email','shop@example.com'),setting('shipPrinter','pdf'),setting('checkAddress',0)]).then(()=>1)")
    a.js("return invoke('postage_link',{key:'shippo_live_standin'}).then(()=>invoke('store_link',{store:'shopify',typed:{shop:'my-shop',id:'i',secret:'s'}})).then(relink).then(()=>1)")
    wait("the orders", lambda: a.js("return getOrders().then(()=>S.orders.filter(o=>o.status==='ready').length>1)"))
    pick = lambda q, v: a.js("const s=document.querySelector(arguments[0]);s.value=arguments[1];s.dispatchEvent(new Event('input',{bubbles:true}));s.dispatchEvent(new Event('change',{bubbles:true}))", q, v)
    show = lambda i: a.js("const o=S.orders.find(o=>o.id===arguments[0]);S.view='orders';S.tab=o.status;S.order=o.id;S.picked=new Set();S.quote=null;draw();return o.id", i)
    one, two = a.js("return S.orders.filter(o=>o.status==='ready').map(o=>o.id).slice(0,2)")
    show(one)
    eq("with one address there is nothing to pick", a.js("return !!document.querySelector('#doorof')"), False)

    # Another address
    a.click("nav [data-view=set]")
    a.part("Shipping")
    a.click('[data-door="new"]')
    a.click("[data-doorkeep]")
    eq("it says what is missing", wait("why", lambda: a.text("#dlg .warn")), lambda t: "the street" in t and "the ZIP code" in t)
    for k, v in [("title", "Garage"), ("street1", "9 Side St"), ("city", "Kent"), ("state", "WA"), ("zip", "98030")]:
        a.fill(f"#k-{k}", v)
    a.shot("places-new")
    a.click("[data-doorkeep]")
    eq("it stands in the settings", wait("it", lambda: a.text(".links.whol")), lambda t: "Garage" in t and "9 Side St, Kent, WA 98030" in t)
    a.js("document.querySelector('.links.whol').scrollIntoView({block:'center'})")
    a.shot("places-settings")

    # One order goes from there
    a.js("return invoke('parcel',{key:S.orders.find(o=>o.id===arguments[0]).key,parcel:{ounces:20,long:10,wide:8,high:6}}).then(()=>getOrders()).then(()=>1)", one)
    a.js("return invoke('parcel',{key:S.orders.find(o=>o.id===arguments[0]).key,parcel:{ounces:22,long:10,wide:8,high:6}}).then(()=>getOrders()).then(()=>1)", two)
    show(one)
    a.click("[data-price]")
    wait("a price", lambda: a.text(".bill span"), 20)
    old = a.js("return S.quote.id")
    pick("#doorof", a.js("return moreDoors()[0].id"))
    eq("the price for the old address is gone", (wait("no price", lambda: not a.text(".bill span")), a.js("return invoke('buy',{quote:arguments[0]}).then(()=>'bought',String)", old)), (True, "That price is too old. Ask for it again."))
    a.js("document.querySelector('#doorof').scrollIntoView({block:'center'})")
    a.shot("places-order")
    a.click("[data-price]")
    wait("a price", lambda: a.text(".bill span"), 20)
    asked = [x[3]["address_from"] for x in said() if x[0] == "POST" and x[1] == "/shippo/shipments/"]
    eq("the carrier hears the new one", [(x["name"], x["street1"], x["zip"], x["phone"], x["email"]) for x in asked], [("Shop", "1 Example St", "83702", "2085550100", "shop@example.com"), ("Shop", "9 Side St", "98030", "2085550100", "shop@example.com")])
    by = lambda i, how: a.js("return invoke('order_extra',{ids:[arguments[0]],extra:{cover:0,sign:'',by:arguments[1]}}).then(()=>invoke('price',{ids:[arguments[0]],fast:false})).then(q=>invoke('buy',{quote:q.id})).then(()=>getOrders()).then(()=>S.orders.find(x=>x.id===arguments[0]).label.service,String)", i, how)

    # Two orders at once, each from its own
    a.js("return invoke('order_extra',{ids:[arguments[0],arguments[1]],extra:{cover:0,sign:'',by:'usps priority'}}).then(()=>invoke('price',{ids:[arguments[0],arguments[1]],fast:false})).then(q=>invoke('buy',{quote:q.id})).then(()=>getOrders()).then(()=>1)", one, two)
    both = [x[3]["address_from"]["zip"] for x in said() if x[0] == "POST" and x[1] == "/shippo/shipments/"][-2:]
    eq("a group can go from two addresses", sorted(both), ["83702", "98030"])
    eq("both have a label", a.js("return S.orders.filter(o=>[arguments[0],arguments[1]].includes(o.id)).map(o=>o.label.state)", one, two), ["bought", "bought"])
    show(one)
    eq("afterwards it says where it went from", a.js("return [...document.querySelectorAll('.sec')].map(x=>x.innerText).find(t=>t.startsWith('Shipped from'))"), lambda t: t and "Garage" in t)
    a.shot("places-shipped")

    # The page for the driver, and the driver
    n = a.js("return invoke('day_form').catch(String)")
    froms = [x[3]["address_from"]["zip"] for x in said() if x[0] == "POST" and x[1] == "/shippo/manifests/"]
    eq("each address gets its own page", (n, sorted(froms), len(list(out.rglob("USPS form*.pdf")))), (2, ["83702", "98030"], 2))
    a.js("return A.pickup()")
    wait("the window", lambda: a.js("return !!document.querySelector('#k-from')"))
    pick("#k-from", a.js("return moreDoors()[0].id"))
    a.shot("places-pickup")
    a.click("[data-dopickup]")
    a.toast("USPS comes")
    where = [x[3]["location"]["address"]["zip"] for x in said() if x[0] == "POST" and x[1] == "/shippo/pickups/"]
    eq("USPS comes to that one", where, ["98030"])
    a.js("return A.pickup()")
    eq("the other one still waits", wait("it", lambda: a.text("#dlg p b") and a.text("#dlg")), lambda t: "to Garage" in t and "1 box is ready" in t)
    a.shot("places-coming")
    a.click("[data-shut]")

    # A rule, the filter, and taking it away
    left = a.js("return S.orders.filter(o=>o.status==='ready').map(o=>o.id)")
    a.js("return A.rule('new')")
    pick('[data-rf="then 0 do"]', "from")
    eq("a rule can pick it", a.js("return document.querySelector('[data-rf=\"then 0 value\"]').selectedOptions[0].text"), "Garage")
    a.fill("#k-name", "From the garage")
    pick('[data-rf="when 0 value"]', "0")
    a.shot("places-rule")
    a.click("[data-rulekeep]")
    eq("and says it in words", wait("it", lambda: a.text(".ruls")), lambda t: "ship it from “Garage”" in t)
    a.click("[data-rulesnow]")
    wait("the rule", lambda: a.js("return getOrders().then(()=>S.orders.filter(o=>o.status==='ready').every(o=>o.from))"))
    a.js("S.view='orders';S.tab='ready';S.door='main';S.sifting=true;draw()")
    eq("the filter tells them apart", (a.js("return seen().length"), a.js("S.door=moreDoors()[0].id;draw();return seen().length")), (0, len(left)))
    a.shot("places-filter")
    a.click("nav [data-view=set]")
    a.part("Shipping")
    a.js("document.querySelector('[data-door]:not([data-door=new])').click()")
    a.click("[data-doorgone]")
    eq("it asks first", wait("it", lambda: a.text("#dlg p.sm:last-child")), lambda t: "would go from the main address" in t)
    a.click("[data-doorgone]")
    wait("it is gone", lambda: a.js("return moreDoors().length===0&&!S.dialog"))
    show(left[0]) if left else None
    a.js("return invoke('price',{ids:[arguments[0]],fast:false}).then(()=>1,String)", left[0]) if a.js("return !!S.orders.find(o=>o.id===arguments[0]).parcel", left[0]) else a.js("return invoke('parcel',{key:S.orders.find(o=>o.id===arguments[0]).key,parcel:{ounces:20,long:10,wide:8,high:6}}).then(()=>invoke('price',{ids:[arguments[0]],fast:false})).then(()=>1,String)", left[0])
    eq("then it goes from the main one", [x[3]["address_from"]["zip"] for x in said() if x[0] == "POST" and x[1] == "/shippo/shipments/"][-1], "83702")
    a.close()
finally:
    for p in reversed(procs):
        os.killpg(p.pid, signal.SIGTERM)
print("ALL GOOD" if not bad else f"{len(bad)} went wrong: {bad}")
sys.exit(bool(bad))
