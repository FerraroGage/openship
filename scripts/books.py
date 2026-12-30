"""The file for QuickBooks and the colors, in the real app against the pretend stores. Starts like real.py, on ports of
its own. Orders are made to have shipped yesterday straight in the list, because a day only counts once it is over."""
import csv, datetime, pathlib, sqlite3, sys

src = (pathlib.Path(__file__).parent / "real.py").read_text()
for was, now in [("4445", "4463"), ("9911", "9935"), ('":97"', '":83"'), ('standins.py"))', 'standins.py"), "9935")')]:
    assert was in src, was
    src = src.replace(was, now)
exec(compile(src[:src.index("try:\n    a = App()")], "real.py", "exec"))
yesterday = datetime.date.today() - datetime.timedelta(days=1)


def sql(q, *v):
    with sqlite3.connect(next((out / "data").glob("*.db")), timeout=10) as c:
        c.execute(q, v)


files = lambda: sorted(out.rglob("QuickBooks*.csv"), key=lambda p: p.stat().st_mtime)
rows = lambda: [r[2:] for r in csv.reader(files()[-1].open())]
pick = lambda q, v: a.js("const s=document.querySelector(arguments[0]);s.value=arguments[1];s.dispatchEvent(new Event('input',{bubbles:true}));s.dispatchEvent(new Event('change',{bubbles:true}))", q, v)
try:
    a = App()
    a.click("[data-skipsetup]")
    wait("the first screen", lambda: a.text(".hero"))
    a.js("return invoke('store_link',{store:'shopify',typed:{shop:'my-shop',id:'i',secret:'s'}}).then(relink).then(()=>1)")
    wait("the orders", lambda: a.js("return getOrders().then(()=>S.orders.length>2)"))
    a.click("nav [data-view=reports]")
    a.click("[data-books]")
    eq("nothing has shipped yet", wait("the window", lambda: a.text("#booksays")), lambda t: t.startswith("Nothing new"))
    eq("so there is no file to make", a.js("return document.querySelector('[data-bookfile]').disabled"), True)
    a.click("[data-shut]")

    sql("UPDATE orders SET status='shipped', shipped=?, l_state='bought', l_cost=540, l_at=? WHERE id<=2", f"{yesterday} 10:00:00", f"{yesterday} 10:00:00")
    total = a.js("return S.orders.filter(o=>o.id<=2).reduce((s,o)=>s+o.total,0)") / 100
    a.click("[data-books]")
    wait("the window", lambda: a.text("#booksays"))
    pick("#q-from", str(yesterday))
    eq("it says what goes in", wait("it", lambda: "2 orders" in a.text("#booksays") and a.text("#booksays")), lambda t: f"${total:.2f}" in t)
    a.shot("books-window")
    a.click("#q-post")
    wait("the names for postage", lambda: a.js("return !!document.querySelector('#q-post_from')"))
    a.click("[data-bookfile]")
    eq("every account needs a name", wait("why", lambda: a.text("#dlg .warn")), "Type the name of every account.")
    pick("#q-post_from", "Checking")
    a.shot("books-postage")
    a.click("[data-bookfile]")
    eq("it says how to put it in", wait("the steps", lambda: a.text("#dlg .steps")), lambda t: "Journal entries" in t)
    a.shot("books-made")
    eq("the file", rows(), [["Account Name", "Description", "Debits", "Credits"], ["Undeposited Funds", "Shopify: 2 orders sold", f"{total:.2f}", ""], ["Sales of Product Income", "Sales", "", f"{total:.2f}"], ["Shipping", "Postage", "10.80", ""], ["Checking", "Postage", "", "10.80"]])
    a.click("[data-shut]")
    a.click("[data-books]")
    eq("not twice", wait("the window", lambda: a.text("#booksays")), lambda t: t.startswith("Nothing new"))
    eq("the names are still there", a.js("return document.querySelector('#q-post_from').value"), "Checking")
    a.click("[data-shut]")
    sql("UPDATE orders SET refunded=1 WHERE id=1")
    a.click("[data-books]")
    eq("a refund goes into the next one", wait("the window", lambda: a.text("#booksays")), lambda t: "taken back" in t)
    a.click("[data-bookfile]")
    wait("the steps", lambda: a.text("#dlg .steps"))
    eq("both files are there", (len(files()), rows()[1][1]), (2, "Shopify: 1 order changed or refunded"))
    a.click("[data-bookundo]")
    eq("it can be made again", wait("the window", lambda: a.text("#booksays")), lambda t: "taken back" in t)
    a.click("[data-shut]")

    # Colors: one press, no window, a pair for each layout, and two of one's own for light and for dark
    css = lambda k: a.js("return getComputedStyle(document.documentElement).getPropertyValue('--'+arguments[0]).trim()", k)
    a.click("nav [data-view=set]")
    a.part("Look")
    a.click('[data-look="light"]')
    eq("the first ones go with the layout", (css("one"), css("mark")), ("#2457b5", "#ffc53d"))
    a.js("return A.packlook('check')")
    eq("another layout brings its own two", (wait("green", lambda: css("one") == "#1c7046"), css("mark")), (True, "#ecb02e"))
    a.click('[data-scheme="plum"]')
    eq("a pair counts right away", (wait("plum", lambda: css("btn") == "#8c2f73"), a.js("return !!document.querySelector('#dlg').innerHTML")), (True, False))
    a.js("return A.packlook('steps')")
    time.sleep(.3)
    eq("one that was picked stays with every layout", css("btn"), "#8c2f73")
    a.click('[data-scheme="own"]')
    wait("the sliders", lambda: a.js("return !!document.querySelector('#hue-dark1')"))
    pick("#hue-light0", 210)
    code = a.js("return document.querySelector('[data-hexof=\"light 0\"]').value")
    eq("the slider changes the code and the app", (code != "#b4223b", css("ch") == code), (True, True))
    pick('[data-hexof="light 0"]', "#c2185b")
    pick('[data-hexof="light 1"]', "#00a3a3")
    eq("so does a code", (css("ch"), css("mark")), ("#c2185b", "#00a3a3"))
    pick('[data-hexof="light 0"]', "nonsense")
    eq("nonsense changes nothing", (css("ch"), a.js("return document.querySelector('[data-hexof=\"light 0\"]').value")), ("#c2185b", "#c2185b"))
    time.sleep(.8)
    a.shot("books-colors")
    kept = a.js("return invoke('start').then(s=>JSON.parse(s.settings.colors))")
    eq("it is kept", (kept["pair"], kept["mine"]["light"]), ("own", ["#c2185b", "#00a3a3"]))
    # What was picked before 0.20, and a whole scheme from before 0.13
    a.js("localStorage.colors=JSON.stringify({look:'light',light:'moss',dark:'night',mine:{light:'#b4223b',dark:'#ff9aa8'}});paint()")
    eq("a color from before is still there", (css("ground"), css("btn") != ""), ("#eeeeee", True))
    a.js("localStorage.colors=JSON.stringify({look:'light',light:'own-1',dark:'night',own:[{id:'own-1',name:'My colors',ground:'#abcdef',bg:'#ffffff',ink:'#000000',mark:'#ffff00',btn:'#0a7a3c'}]});paint()")
    eq("an old scheme keeps the color of its buttons", (css("btn"), css("ground")), ("#0a7a3c", "#eeeeee"))
    a.close()
finally:
    for p in reversed(procs):
        os.killpg(p.pid, signal.SIGTERM)
print("ALL GOOD" if not bad else f"{len(bad)} went wrong: {bad}")
sys.exit(bool(bad))
