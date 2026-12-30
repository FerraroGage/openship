"""Two orders in one box, one order in two boxes, tags, saved filters and the pick list, in the real app against the
pretend stores. Starts like real.py, on ports of its own."""
import pathlib, sys

src = (pathlib.Path(__file__).parent / "real.py").read_text()
for was, now in [("4445", "4450"), ("9911", "9915"), ('":97"', '":93"'), ('standins.py"))', 'standins.py"), "9915", "door")')]:
    src = src.replace(was, now)
exec(compile(src[:src.index("try:\n    a = App()")], "real.py", "exec"))
rows = lambda a: a.js("return S.orders.filter(o=>o.status==='ready').map(o=>[o.no,o.lines.map(l=>l.count),(o.with||[]).length]).sort()")
try:
    a = App()
    a.click("[data-skipsetup]")
    wait("the first screen", lambda: a.text(".hero"))
    a.js("return Promise.all([setting('from',JSON.stringify({name:'Shop',street1:'1 Example St',city:'Boise',state:'ID',zip:'83702',country:'US',phone:'2085550100'})),setting('shipPrinter','pdf'),setting('checkAddress',0),setting('email','shop@example.com')]).then(()=>1)")
    a.js("return invoke('store_unlink',{store:'ebay'}).then(()=>invoke('postage_link',{key:'shippo_live_standin'})).then(()=>invoke('store_link',{store:'shopify',typed:{shop:'my-shop',id:'i',secret:'s'}})).then(relink).then(()=>invoke('sync')).then(getOrders).then(()=>{A.view('orders')})")
    wait("the orders", lambda: len(rows(a)) == 3)

    eq("it sees two for the same door", wait("the line", lambda: a.text(".hint1")), lambda t: "Shopper 1001 has 2 orders" in t)
    time.sleep(.4)
    a.shot("box-hint")
    a.click(".hint1 [data-joins]")
    a.toast("one box now")
    eq("they are one", rows(a), [["#1001", [2], 1], ["#1003", [2], 0]] if rows(a)[0][0] == "#1001" else [["#1002", [2], 1], ["#1003", [2], 0]])
    eq("the panel says which", wait("it", lambda: a.text("aside.pane.side")), lambda t: "In this box" in t and "#1001" in t and "#1002" in t)
    time.sleep(.3)
    a.shot("box-joined")
    a.js("return invoke('sync').then(getOrders).then(()=>{draw()})")
    eq("news from the store leaves them together", len(rows(a)), 2)
    a.click("[data-boxpart]")
    a.toast("its own box again")
    eq("apart", len(rows(a)), 3)
    a.click(".hint1 [data-joins]")
    a.toast("one box now")

    # A tag, a filter by it, and that under a name
    a.click("aside.pane.side [data-newtag]")
    a.fill("#k-name", "Fragile")
    a.click("[data-tagcolor='4']")
    a.shot("box-tag")
    a.click("[data-savetag]")
    wait("the tag in the row", lambda: a.text(".ords .tg") == "Fragile")
    a.click("[data-sift]")
    a.js("const s=document.querySelector('#tag');s.value='Fragile';s.dispatchEvent(new Event('input',{bubbles:true}));s.dispatchEvent(new Event('change',{bubbles:true}))")
    wait("only that one", lambda: a.js("return document.querySelectorAll('tr[data-o]').length") == 1)
    a.click("[data-saveview]")
    a.fill("#k-name", "Careful ones")
    a.click("[data-dosave]")
    eq("the filter has a name", wait("it", lambda: a.text(".saved [aria-pressed=true]")), lambda t: "Careful ones" in t and "1" in t)
    time.sleep(.3)
    a.shot("box-saved")
    a.click(".saved [data-saved='0']")
    wait("everything again", lambda: a.js("return document.querySelectorAll('tr[data-o]').length") == 2)

    # The list of parts to fetch
    a.click(".otools [data-picks]" if a.js("return !!document.querySelector('.otools')") else "[data-sift]")
    if not a.text("#dlg .picks"):
        a.click(".otools [data-picks]")
    eq("what to fetch", wait("the list", lambda: a.text("#dlg")), lambda t: "4 parts for 2 orders" in t)
    a.click(".picks [data-fetched]")
    a.shot("box-picks")
    a.click("[data-pickprint]")
    wait("the paper", lambda: list((out / "home/Downloads").glob("Pick list*.pdf")))
    a.click("#dlg [data-shut]")

    # One order in two boxes
    a.js("[...document.querySelectorAll('tr[data-o]')].find(r=>r.innerText.includes('1003')).click()")
    a.click("aside.pane.side [data-split]")
    eq("not before something is in each", a.js("return document.querySelector('[data-dosplit]').disabled"), True)
    a.click("[data-splitby='0 1']")
    time.sleep(.3)
    a.shot("box-split")
    a.click("[data-dosplit]")
    a.toast("Two boxes now")
    eq("two boxes", [r[:2] for r in rows(a)][1:], [["#1003", [1]], ["#1003-2", [1]]])
    a.js("return invoke('sync').then(getOrders).then(()=>{draw()})")
    eq("news from the store leaves them split", [r[:2] for r in rows(a)][1:], [["#1003", [1]], ["#1003-2", [1]]])

    # Weights for all of them at once, then all labels
    a.js("S.order=0; for(const o of S.orders) S.picked.add(o.id); draw()")
    a.click("aside.pane.side [data-weights]")
    a.fill("#k-w0", "12")
    a.fill("#k-w1", "20")
    a.shot("box-weights")
    a.click("[data-saveweights]")
    a.toast("2 weights saved")
    a.click("[data-price]")
    wait("a price", lambda: a.text(".bill strong"), 20)
    eq("three labels for four orders", a.js("return S.quote.rates.length"), 3)
    a.shot("box-price")
    a.click("[data-pay]")
    wait("all of it on its way", lambda: a.js("return S.orders.every(o=>o.status==='shipped')"), 30)
    told = lambda: [x[3]["variables"]["f"] for x in said() if x[1].startswith("/shopify") and "fulfillmentCreate" in str(x[3])]
    wait("Shopify to hear of each", lambda: len(told()) == 4, 20)
    part = [f["lineItemsByFulfillmentOrder"][0].get("fulfillmentOrderLineItems") for f in told()]
    eq("whole orders whole, and boxes by what is in them", sorted(map(str, part)), sorted(map(str, [None, None] + [[{"id": "gid://shopify/FulfillmentOrderLineItem/9", "quantity": 1}]] * 2)))
    a.close()
finally:
    for p in reversed(procs):
        os.killpg(p.pid, signal.SIGTERM)
print("ALL GOOD" if not bad else f"{len(bad)} went wrong: {bad}")
sys.exit(bool(bad))
