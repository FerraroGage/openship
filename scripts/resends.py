"""Sending a replacement, in the real app against the pretend stores and Shippo: a part goes out again for free, the
store never hears of it, the shelf and the reports do. Starts like real.py, on ports of its own."""
import pathlib, sys

src = (pathlib.Path(__file__).parent / "real.py").read_text()
for was, now in [("4445", "4469"), ("9911", "9941"), ('":97"', '":77"'), ('standins.py"))', 'standins.py"), "9941")')]:
    assert was in src, was
    src = src.replace(was, now)
exec(compile(src[:src.index("try:\n    a = App()")], "real.py", "exec"))
try:
    a = App()
    a.click("[data-skipsetup]")
    wait("the first screen", lambda: a.text(".hero"))
    a.js("return invoke('postage_link',{key:'shippo_live_standin'}).then(()=>invoke('store_link',{store:'shopify',typed:{shop:'my-shop',id:'i',secret:'s'}})).then(relink).then(()=>1)")
    wait("the orders", lambda: a.js("return getOrders().then(()=>S.orders.filter(o=>o.status==='ready').length>1)"))
    a.js("return setting('autoVoice','0').then(()=>1)")
    one = a.js("const o=S.orders.find(o=>o.status==='ready'&&o.lines.length===1);return [o.id,o.no,o.lines[0].name,o.lines[0].sku,o.lines[0].count,o.key,o.total]")
    a.js("return invoke('add',{item:{...blank(),name:arguments[0],sku:arguments[1],partNo:'AGAIN-1',count:50,cost:'4.00'}}).then(reload).then(()=>invoke('sync')).then(getOrders).then(()=>1)", one[2], one[3])
    left = lambda: a.js("return reload().then(()=>S.items.find(i=>i.partNo==='AGAIN-1').count)")
    a.js("return invoke('parcel',{key:arguments[0],parcel:{ounces:12,long:9,wide:6,high:4}}).then(()=>1)", one[5])
    buy = lambda i: a.js("return invoke('price',{ids:[arguments[0]],fast:false}).then(q=>invoke('buy',{quote:q.id})).then(getOrders).then(()=>S.orders.find(o=>o.id===arguments[0]).status)", i)
    eq("the order goes out", buy(one[0]), "shipped")
    told = lambda: len([x for x in said() if x[1].startswith("/shopify") and "fulfillmentCreate" in str(x[3])])
    wait("the store knows", lambda: told() == 1)
    shelf = left()

    # From the order itself, with the mouse
    a.js("A.view('orders');A.go('shipped');A.o(arguments[0])", one[0])
    a.click(f"[data-resend='{one[0]}']")
    a.shot("resend-dialog")
    eq("nothing goes before a reason is picked", a.js("return document.querySelector('[data-doresend]').disabled"), True)
    a.click("[data-againwhy=broken]")
    if a.js("return S.dialog.take[0]") < 1:
        a.click("[data-againby='0 1']")
    n = a.js("return S.dialog.take[0]")
    a.shot("resend-ready")
    a.click("[data-doresend]")
    new = wait("the replacement", lambda: a.js("const o=S.orders.find(o=>o.resend);return !S.dialog&&o&&[o.id,o.no,o.status,o.total,o.lines[0].count,o.resend.why,o.resend.of]"))
    eq("it waits to ship, for free", new[1:], [f"{one[1]}-R1", "ready", 0, n, "broken", one[0]])
    eq("it is open, and says what it is for", a.js("return [S.tab,S.order,document.querySelector('#side,.side')?.innerText.includes('Replacement')]"), [["ready", new[0], True]][0])
    eq("the list calls it free", a.js("return document.querySelector(`tr[data-o='${arguments[0]}']`).innerText", new[0]), lambda t: "Free" in t and "Replacement" in t)
    a.shot("resend-order")

    # Not after all, and then once more
    a.click(f"[data-dropagain='{new[0]}']")
    eq("it can be taken back", wait("the first order", lambda: a.js("return S.order===arguments[0]&&!S.orders.some(o=>o.resend)", one[0])), True)
    new = a.js("return invoke('resend',{id:arguments[0],take:[1],why:'lost',to:{name:'Ann Doe',street1:'9 New Rd',city:'Boise',state:'ID',zip:'83702'}})", one[0])
    a.js("return getOrders().then(()=>invoke('parcel',{key:S.orders.find(o=>o.id===arguments[0]).key,parcel:{ounces:12,long:9,wide:6,high:4}})).then(getOrders).then(()=>1)", new)
    eq("it ships like any other", buy(new), "shipped")
    eq("to the new address", [x[3]["address_to"]["street1"] for x in said() if x[0] == "POST" and x[1] == "/shippo/shipments/"][-1], "9 New Rd")
    eq("the shelf has one less", left(), shelf - 1)
    a.js("return invoke('sync').then(getOrders).then(()=>1)")
    time.sleep(3)
    eq("no store heard of it", told(), 1)
    a.js("A.view('orders');A.go('shipped');A.o(arguments[0])", one[0])
    eq("the first order knows", a.js("return document.querySelector('#main').innerText"), lambda t: "Sent again" in t and f"{one[1]}-R1" in t and "lost on the way" in t)
    a.shot("resend-first")
    f = a.js("const p=within(0,Date.now()),x=within(0,Date.now(),'again');const s=figuresOf(p,x),w=figuresOf(p);return [s.again,s.sales-w.sales,s.orders-w.orders,w.left-s.left,s.lost,S.orders.find(o=>o.id===arguments[0]).label.cost]", new)
    eq("the reports take off what it cost, and sell nothing", f[:3] + [f[3] == f[4] == 400 + f[5]], [1, 0, 0, True])
    a.js("A.view('reports')")
    eq("and say so", a.js("return document.querySelector('#reports').innerText"), lambda t: "1 replacement sent: lost on the way 1" in t)
    a.shot("resend-reports")
    a.close()
finally:
    for p in reversed(procs):
        os.killpg(p.pid, signal.SIGTERM)
print("ALL GOOD" if not bad else f"{len(bad)} went wrong: {bad}")
sys.exit(bool(bad))
