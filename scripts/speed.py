"""How long everything takes with a big shop: 3,000 parts, 2,000 orders to ship and 8,000 that went out. Runs the real
app like real.py, on numbers of its own, and prints milliseconds. A step over its limit counts as a failure."""
import pathlib, sqlite3, sys, time

src = (pathlib.Path(__file__).parent / "real.py").read_text()
for was, now in [("4445", "4454"), ("9911", "9920"), ('":97"', '":89"'), ('standins.py"))', 'standins.py"), "9920")')]:
    src = src.replace(was, now)
exec(compile(src[:src.index("try:\n    a = App()")], "real.py", "exec"))
LIMITS = {"start": 400, "orders_now": 300, "items": 150, "pack_view": 100, "stores_now": 150, "carriers_now": 150, "postage": 150, "stock_now": 150}
try:
    a = App()
    a.click("[data-skipsetup]")
    wait("the first screen", lambda: a.text(".hero"))
    a.js("return invoke('add',{item:{...blank(),name:'Pump',partNo:'P0',count:5}}).then(()=>1)")
    a.click("nav [data-view=stores]")
    a.click("[data-connect=shopify]")
    for k, v in {"shop": "my-shop", "id": "i", "secret": "s"}.items():
        a.fill(f"#k-{k}", v)
    a.click("[data-link]")
    wait("orders", lambda: a.js("return S.orders.length>2 && !S.busy"))
    a.close()
    d = sqlite3.connect(out / "data/inventory.db")
    names = lambda t: [c[1] for c in d.execute(f"PRAGMA table_info({t})")]
    def many(table, n, change):
        cols = names(table)
        row = dict(zip(cols, d.execute(f"SELECT * FROM {table} ORDER BY id LIMIT 1").fetchone()))
        d.executemany(f"INSERT INTO {table}({','.join(cols)}) VALUES({','.join('?' * len(cols))})", ([{**row, **change(k)}[c] for c in cols] for k in range(1, n + 1)))
    many("items", 3000, lambda k: {"id": 10000 + k, "name": f"Pump {k}", "part_no": f"P{k}", "sample": 0, "brand": f"Brand {k % 30}", "place": f"Shelf {k % 90}"})
    at = lambda days: time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(time.time() - days * 86400))
    many("orders", 10000, lambda k: {"id": 20000 + k, "store": "shopify", "ext": f"x{k}", "no": f"#{k}", "via": "", "status": "ready" if k <= 2000 else "shipped", "placed": at(k / 100), "shipped": "" if k <= 2000 else at(k / 100 - 1), "refunded": 0, "joined": 0, "piece_of": 0})
    many("lines", 10000, lambda k: {"id": 50000 + k, "ord": 20000 + k, "ext": f"l{k}", "sku": f"P{k % 700}", "name": f"Pump {k % 700}", "item": 10000 + k % 700 + 1})
    d.commit()
    d.close()
    began = time.time()
    a = App()
    wait("the first screen again", lambda: a.text(".hero") or a.text(".tiles"), 30)
    print(f"open to first screen {1000 * (time.time() - began):.0f}")
    wait("everything", lambda: a.js("return !!S.voices"), 30)
    print("orders", a.js("return S.orders.length"), "parts", a.js("return S.items.length"))
    took = lambda code: a.js("return (async()=>{let best=1e9;for(let k=0;k<3;k++){const t=performance.now();" + code + ";best=Math.min(best,performance.now()-t)}return Math.round(best)})()")
    for name in LIMITS:
        ms = took(f"await invoke('{name}')")
        eq(f"{name} {ms} ms", ms <= LIMITS[name], True)
    for v in ["home", "orders", "pack", "items", "arrive", "reports", "stores", "set"]:
        ms = took(f"S.view='{v}';draw();document.body.offsetHeight")
        eq(f"page {v} {ms} ms", ms <= 150, True)
    ms = took("S.view='pack';await invoke('pack_start',{ids:null})")
    eq(f"start packing {ms} ms", ms <= 500, True)
    ms = took("await invoke('pack_do',{what:'next'})")
    eq(f"next one {ms} ms", ms <= 200, True)
    a.close()
finally:
    for p in reversed(procs):
        os.killpg(p.pid, signal.SIGTERM)
print("ALL GOOD" if not bad else f"{len(bad)} went wrong: {bad}")
sys.exit(bool(bad))
