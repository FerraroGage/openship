"""Serial numbers in the real app: ticked at a part, scanned while packing, asked for once, found again by a search.
Starts like real.py, on ports of its own."""
import pathlib, sys

src = (pathlib.Path(__file__).parent / "real.py").read_text()
for was, now in [("4445", "4466"), ("9911", "9938"), ('":97"', '":80"'), ('standins.py"))', 'standins.py"), "9938")')]:
    assert was in src, was
    src = src.replace(was, now)
exec(compile(src[:src.index("try:\n    a = App()")], "real.py", "exec"))
try:
    a = App()
    a.click("[data-skipsetup]")
    wait("the first screen", lambda: a.text(".hero"))
    a.js("return invoke('store_link',{store:'shopify',typed:{shop:'my-shop',id:'i',secret:'s'}}).then(relink).then(()=>1)")
    wait("the orders", lambda: a.js("return getOrders().then(()=>S.orders.filter(o=>o.status==='ready').length>1)"))
    a.js("return setting('autoVoice','0').then(()=>1)")
    # The biggest group of the same thing
    key = a.js("const m={};S.orders.filter(o=>o.status==='ready').forEach(o=>(m[o.key]||=[]).push(o));const l=Object.values(m).sort((a,b)=>b.length-a.length)[0];return JSON.stringify([l.map(o=>o.id),l[0].lines[0],l[0].lines.length])")
    ids, line, n = json.loads(key)
    print("     group", ids, line["name"], line["count"], "of", n, "lines", flush=True)
    if not line["item"]:
        a.js("return invoke('add',{item:{...blank(),name:arguments[0],sku:arguments[1],partNo:'SN-PART',count:50}}).then(()=>invoke('sync',{store:null}).catch(()=>1)).then(reload).then(getOrders).then(()=>1)", line["name"], line["sku"])
    item = wait("the part on the order", lambda: a.js("return getOrders().then(()=>S.orders.find(o=>o.id===arguments[0]).lines[0].item)", ids[0]))
    a.js("return reload().then(()=>past()).then(()=>{S.item=arguments[0];S.view='part';draw();return 1})", item)
    print("     what stops it:", a.js("try{const i=find(arguments[0]);return i?'':'no part '+arguments[0]+' in '+S.items.map(i=>i.id)}catch(e){return String(e)}", item))
    a.js("document.querySelector('#f-serials').scrollIntoView({block:'center'})")
    a.js("const s=document.querySelector('#f-serials');s.value='1';s.dispatchEvent(new Event('change',{bubbles:true}));return 1")
    wait("the tick", lambda: a.js("return S.orders.find(o=>o.id===arguments[0]).lines[0].serials", ids[0]))
    a.shot("serials-part")
    a.js("return invoke('pack_start',{ids:arguments[0]}).then(()=>1)", ids)
    a.click("nav [data-view=pack]")
    want = line["count"] * len(ids)
    eq("a box for each one", wait("the boxes", lambda: a.js("return document.querySelectorAll('[data-serial]').length")), want)
    a.shot("serials-pack")
    a.js("return invoke('pack_do',{what:'next'}).then(()=>1)")
    eq("it says what is missing", wait("the words", lambda: "missing" in a.pack()["saying"] and a.pack()["saying"]), lambda t: "to note" in t)
    eq("and stays there", a.pack()["run"]["at"], 0)
    # A scanner types it and presses Enter
    a.js("return scan('  sn 0001 ').then(()=>1)")
    eq("a scanned code goes into the first one", a.js("return document.querySelector('[data-serial]').value"), "SN 0001")
    eq("it says whose it is", a.pack()["saying"], lambda t: t.startswith("Noted"))
    a.js("window.E='';scan('sn 0001').then(()=>0,e=>{E=String(e)+(e?.stack||'')})")
    time.sleep(.5); print("    ", a.js("return E"))
    eq("the same number again is turned away", a.js("return S.orders.flatMap(o=>o.serials).length"), 1)
    for k in range(1, want):
        a.js("return scan(arguments[0]).then(()=>1)", f"SN{k + 1:04}")
    wait("all of them", lambda: a.text(".serials") and "All noted" in a.text(".serials"))
    a.shot("serials-done")
    a.js("return invoke('pack_do',{what:'next'}).then(()=>1)")
    a.js("return invoke('pack_do',{what:'next'}).then(()=>1)")
    eq("then it goes on", wait("the next one", lambda: a.pack()["run"]["stops"][0]["done"]), True)
    a.js("return invoke('pack_end').then(()=>getOrders()).then(()=>1)")
    a.click("nav [data-view=orders]")
    a.fill("#oq", "sn 0001")
    eq("a search finds the order it went with", wait("one", lambda: a.js("return S.orders.filter(o=>o.serials.some(s=>s.no==='SN 0001')).length===1&&document.querySelectorAll('.otable tbody tr,[data-pick]').length")), lambda n: n >= 1)
    a.js("const o=S.orders.find(o=>o.serials.length);S.picked=new Set([o.id]);draw()")
    eq("the order shows it", wait("the panel", lambda: a.js("return document.querySelector('.side [data-serial]')?.value")), lambda v: v.startswith("SN"))
    a.shot("serials-order")
    a.close()
finally:
    for p in reversed(procs):
        os.killpg(p.pid, signal.SIGTERM)
print("ALL GOOD" if not bad else f"{len(bad)} went wrong: {bad}")
sys.exit(bool(bad))
