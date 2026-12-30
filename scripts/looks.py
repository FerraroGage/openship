"""The box for every group, the looks of the Pack page, dragging and drop-downs, in the real app against the pretend
stores. Starts like real.py, on ports of its own."""
import pathlib, sys

src = (pathlib.Path(__file__).parent / "real.py").read_text()
for was, now in [("4445", "4468"), ("9911", "9940"), ('":97"', '":78"'), ('standins.py"))', 'standins.py"), "9940")')]:
    assert was in src, was
    src = src.replace(was, now)
exec(compile(src[:src.index("try:\n    a = App()")], "real.py", "exec"))
try:
    a = App()
    a.click("[data-skipsetup]")
    wait("the first screen", lambda: a.text(".hero"))
    a.js("return invoke('store_link',{store:'shopify',typed:{shop:'my-shop',id:'i',secret:'s'}}).then(relink).then(()=>1)")
    wait("the orders", lambda: a.js("return getOrders().then(()=>S.orders.filter(o=>o.status==='ready').length>1)"))

    # The box is there before anything was weighed or typed
    a.js("return setting('autoVoice','0').then(()=>1)")
    a.js("A.packthese('all')")
    box = lambda: a.text(".now .boxis")
    eq("every group shows a box", wait("the box", box), lambda t: "9 × 6 × 4 in" in t and "Your usual box" in t)
    a.click(".now [data-boxfor]")
    a.click("#dlg [data-boxes]")
    for k, v in [("name", "Long box"), ("long", "26"), ("wide", "12"), ("high", "7")]:
        a.fill(f"#k-{k}", v)
    a.js("document.querySelector('#dlg [data-boxadd]').click()")
    wait("it is saved", lambda: a.js("return savedBoxes().length"))
    a.js("A.shut()")
    a.click(".now [data-boxfor]")
    a.shot("looks-box")
    a.click('#dlg [data-boxuse="0"]')
    eq("a picked box is remembered", wait("the other box", lambda: "26 × 12 × 7" in (box() or "") and box()), lambda t: "Long box" in t and "Used for these before" in t)
    key = a.js("return S.pack.run.stops[S.pack.run.at].key")
    a.js("return invoke('pack_type',{text:'what box'}).then(()=>1)")
    eq("asked for, it is said", wait("the answer", lambda: (lambda t: t if "box" in t.lower() else "")(a.js("return S.pack.saying"))), "Use the long box, 26 by 12 by 7 inches.")
    # The weight said by voice goes with that box.
    a.js("return invoke('pack_type',{text:'it weighs twelve ounces'}).then(()=>1)")
    eq("the weight keeps the box", wait("the weight", lambda: a.js("return getOrders().then(()=>S.orders.find(o=>o.key===arguments[0])?.parcel)", key)), lambda p: (p["ounces"], p["long"], p["wide"], p["high"]) == (12, 26, 12, 7))

    # A part with a size picks the smallest box by itself
    a.js("return invoke('pack_end').then(()=>1)")
    other = a.js("const o=S.orders.find(o=>o.status==='ready'&&o.key!==arguments[0]&&o.lines.length===1);return o&&[o.id,o.key,o.lines[0].name,o.lines[0].sku]", key)
    a.js("return invoke('add',{item:{...blank(),name:arguments[0],sku:arguments[1],partNo:arguments[1],count:9,size:sidesTyped('20 × 11 × 3')}}).then(reload).then(()=>invoke('sync')).then(getOrders).then(()=>1)", other[2], other[3])
    eq("the smallest box that fits", a.js("return invoke('orders_now').then(l=>{const c=l.find(o=>o.id===arguments[0]).carton;return [c.name,c.why]})", other[0]), ["Long box", "fits"])

    # Every look has the box, the weight and the buttons
    a.js("A.packthese('all')")
    wait("the group", box)
    for k in a.js("return LOOKS_.map(l=>l[0])"):
        a.js("A.packlook(arguments[0])", k)
        eq(f"the look “{k or 'standard'}” has everything", a.js("return [!!document.querySelector('.now .boxis b'),!!document.querySelector('.now #w'),!!document.querySelector('.now [data-do=print]'),document.querySelector('.see').scrollWidth<=document.querySelector('.see').clientWidth+1]"), [True] * 4)
        # Words that stick out of what they stand in lie on top of something else.
        eq("and no words stick out", a.js("""const out=[],see=document.querySelector('.now .see');for(const e of see.querySelectorAll('*')){if(e.children.length||!e.textContent.trim()||e.closest('svg'))continue;
          const g=document.createRange();g.selectNodeContents(e);const r=g.getBoundingClientRect();for(let p=e;p!==see;p=p.parentElement){const b=p.getBoundingClientRect();if(b.width&&getComputedStyle(p).display!=='inline'&&getComputedStyle(p).textOverflow!=='ellipsis'&&r.right>b.right+1.5){out.push(e.textContent);break}}}return out"""), [])
        a.shot(f"look-{k or 'standard'}")
    a.js("A.packlook('check')")
    a.click("[data-tick]")
    eq("a tick puts it in the box", a.js("return document.querySelector('[data-tick]').getAttribute('aria-pressed')"), "true")
    a.js("A.packlook('')")

    # The list says what has a label and what hasn't, and one panel changes the page
    eq("the list is in three parts", a.js("return [...document.querySelectorAll('.stops h3')].map(h=>h.textContent)"), ["Not printed yet", "Printed", "Packed"])
    a.click("[data-packset]")
    eq("the panel stands beside the page, not over it", a.js("return [!!document.querySelector('#change'),!!document.querySelector('#dlg .dlg'),document.querySelectorAll('#change [data-packlook]').length]"), [True, False, 9])
    a.shot("change")
    a.click("[data-packsize='.1']")
    eq("the size changes right away", wait("the size", lambda: a.js("return document.querySelector('.packbox').style.zoom")), "1.1")
    a.click("[data-packsort=one]")
    a.js("document.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true}))")
    eq("Esc closes it, and the list is one", a.js("return [!!document.querySelector('#change'),document.querySelectorAll('.stops h3').length]"), [False, 0])
    a.js("return A.packplain().then(()=>1)")

    # Home is made of widgets, and part numbers show the way they were picked
    a.js("A.view('home')")
    first = wait("the widgets", lambda: a.js("return [...document.querySelectorAll('.wg')].map(w=>w.id)"))
    a.click("[data-arrange]")
    a.click("[data-wgadd=note]")
    a.click("[data-wgadd=clock]")
    now = wait("the two new ones", lambda: (lambda l: l if len(l) == len(first) + 2 else 0)(a.js("return [...document.querySelectorAll('.wg')].map(w=>w.id)")))
    a.js("return A.wgmove(arguments[0]+'|-20').then(()=>1)", now[-1][3:])
    eq("the clock was moved to the front", a.js("return document.querySelector('.wg').className.includes('w-clock')"), True)
    time.sleep(.6)
    a.shot("home-change")
    a.js("document.body.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true}))")
    a.js("return A.partshow('last4').then(()=>1)")
    short = wait("short part numbers", lambda: a.js("return [...document.querySelectorAll('.w-new .pno')].map(e=>[e.dataset.no,e.querySelector('b').textContent])"))
    eq("a new order shows the end of its part number, and no two parts look the same", short,
       lambda l: all(len(b) >= 4 and a_.upper().replace("-", "").endswith(b) for a_, b in l) and len({b for _, b in l}) == len({n for n, _ in l}))
    time.sleep(.6)
    a.shot("home")
    a.js("A.view('pack')")

    # Sizes and drop-downs are still there after a start
    a.js("return keepSizes({nav:240,side:420}).then(()=>1)")
    eq("the parts are as wide as they were made", a.js("return [document.querySelector('#nav').offsetWidth,document.querySelector('.stops').offsetWidth]"), [240, 420])
    a.js("A.view('set');A.setpart('Orders and packing')")
    a.click(".fold .foldh")
    shut = lambda: a.js("return [...document.querySelectorAll('.fold')].map(f=>f.classList.contains('open'))")
    was = shut()
    a.js("return invoke('pack_end').then(()=>1)")
    a.js("location.reload()")
    wait("it is back", lambda: a.js("return !!document.querySelector('#nav button') && document.readyState==='complete'"))
    eq("the side bar kept its size", wait("the width", lambda: a.js("return document.querySelector('#nav').offsetWidth===240")), True)
    a.js("A.view('home')")
    eq("Home is as it was made", wait("Home", lambda: a.js("return [...document.querySelectorAll('.wg')].map(w=>w.className.match(/w-(\\w+)/)[1])")), lambda l: len(l) == len(now) and l[0] == "clock" and "note" in l)
    eq("and part numbers are still short", a.js("return pref('partShow')"), "last4")
    a.js("A.view('set');A.setpart('Orders and packing')")
    eq("and the drop-downs stayed as they were", shut(), was)
    a.shot("looks-folds")
    a.close()
finally:
    for p in reversed(procs):
        os.killpg(p.pid, signal.SIGTERM)
print("ALL GOOD" if not bad else f"{len(bad)} went wrong: {bad}")
sys.exit(bool(bad))
