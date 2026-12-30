"""Work at the shelves, in the real app against the pretend stores: a delivery is scanned in for an order at a supplier,
a shelf is counted, and a kit ships as its parts. Starts like real.py, on ports of its own."""
import pathlib, sys

src = (pathlib.Path(__file__).parent / "real.py").read_text()
for was, now in [("4445", "4452"), ("9911", "9917"), ('":97"', '":91"'), ('standins.py"))', 'standins.py"), "9917")')]:
    src = src.replace(was, now)
exec(compile(src[:src.index("try:\n    a = App()")], "real.py", "exec"))
typed = lambda a, code: a.js("const q=document.querySelector('#shelfq');q.focus();q.value=arguments[0];q.dispatchEvent(new Event('input',{bubbles:true}));q.dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',bubbles:true,cancelable:true}))", code)
count = lambda a, no: a.js("return S.items.find(i=>i.partNo===arguments[0])?.count", no)
try:
    a = App()
    a.click("[data-skipsetup]")
    wait("the first screen", lambda: a.text(".hero"))
    a.js("return (async()=>{for(const [name,partNo,count,place,upc] of [['Drain pump','WP100',5,'Shelf A','045901893924'],['Hose clamp','HC-20',9,'Shelf B',''],['Pump kit','279838',2,'','']]) await invoke('add',{item:{...blank(),name,partNo,count,place,upc,supplier:'Marcone'}}); await reload(); const i=n=>S.items.find(i=>i.partNo===n).id; await invoke('buy_add',{who:'Marcone',lines:[{item:i('WP100'),count:4},{item:i('HC-20'),count:2}]}); await getBuys(); A.view('arrive')})()")
    wait("the order at the supplier", lambda: "Marcone" in (a.text(".shelfwork") or ""))
    # Scanned in for that order: the bar code, the part number without its dash, and one that nobody knows
    a.click("[data-buypick]")
    for code in ["045901893924", "045901893924", "hc20", "990011"]:
        typed(a, code)
        time.sleep(.2)
    eq("two pumps and a clamp", a.js("return SHELF.came.map(l=>l.count)"), [1, 2])
    eq("the odd one is asked about", a.text(".dup"), lambda t: "990011" in t)
    a.fill("#lostq", "clamp")
    a.click("[data-lostis]")
    wait("the code to be remembered", lambda: a.js("return S.items.find(i=>i.partNo==='HC-20').alt") == "990011")
    a.shot("shelf-in")
    a.click("[data-shelfin]")
    a.toast("4 parts on the shelf")
    eq("they are on the shelf", [count(a, "WP100"), count(a, "HC-20")], [7, 11])
    eq("two pumps are still to come", a.js("return S.buys[0].lines.map(l=>[l.count,l.came])"), [[4, 2], [2, 2]])
    # Counting
    a.click("[data-view=count]")
    a.js("const s=document.querySelector('#where');s.value='Shelf A';s.dispatchEvent(new Event('input',{bubbles:true}))")
    for _ in range(6):
        typed(a, "WP100")
    a.shot("shelf-count")
    a.click("[data-shelfcounted]")
    a.toast("1 count was different")
    eq("the count is what was counted", count(a, "WP100"), 6)
    a.js("return call('undo').then(reload)")
    eq("and can be taken back", count(a, "WP100"), 7)
    # A kit: one pump and two clamps
    a.js("A.kit(S.items.find(i=>i.partNo==='279838').id)")
    for q, times in [("WP100", 1), ("HC-20", 2)]:
        for _ in range(times):
            a.fill("#kitq", q)
            a.click("[data-kitadd]")
    a.shot("shelf-kit")
    a.click("[data-kitkeep]")
    wait("the kit", lambda: count(a, "279838") == 5)
    eq("five kits can be made", count(a, "279838"), 5)
    a.js("return invoke('store_link',{store:'shopify',typed:{shop:'my-shop',id:'i',secret:'s'}}).then(relink).then(()=>invoke('sync')).then(getOrders)")
    wait("the order for a kit", lambda: a.js("return S.orders.find(o=>o.no==='#1003')?.lines[0].inside?.map(i=>[i.name,i.count])"))
    eq("the order says what goes in", a.js("return S.orders.find(o=>o.no==='#1003').lines[0].inside.map(i=>[i.name,i.count,i.place])"), [["Drain pump", 1, "Shelf A"], ["Hose clamp", 2, "Shelf B"]])
    n = a.js("return S.orders.find(o=>o.no==='#1003').lines[0].count")
    a.js("A.view('pack');return A.packthese(String(S.orders.find(o=>o.no==='#1003').id))")
    wait("the pack page", lambda: a.text(".inkit"))
    a.shot("shelf-pack")
    eq("it reads out the parts", a.js("return S.pack.saying||S.pack.said||''"), lambda t: "made of" in t.lower() and "clamps" in t.lower())
    a.js("return (async()=>{await scan('WP100')})()")
    eq("one part isn't the whole kit", a.js("return [isRight(S.pack.run.stops[S.pack.run.at],0), S.scan.right.size]"), [False, 1])
    a.js("return (async()=>{await scan('990011')})()")
    eq("both are", a.js("return isRight(S.pack.run.stops[S.pack.run.at],0)"), True)
    a.js("return invoke('mark_shipped',{ids:[S.orders.find(o=>o.no==='#1003').id]}).then(reload)")
    eq("its parts are off the shelf", [count(a, "WP100"), count(a, "HC-20"), count(a, "279838")], [7 - n, 11 - 2 * n, 5 - n])
    a.close()
finally:
    for p in reversed(procs):
        os.killpg(p.pid, signal.SIGTERM)
print("ALL GOOD" if not bad else f"{len(bad)} went wrong: {bad}")
sys.exit(bool(bad))
