"""Emails to buyers, in the real app against a pretend mail server on this computer: linked, tested, sent by themselves
once and only from then on, written by hand, and with a return label. Starts like real.py, on ports of its own."""
import base64, email, email.policy, os, pathlib, socketserver, sys, threading

box = []
class Smtp(socketserver.StreamRequestHandler):
    """As little of a mail server as the app needs."""
    def handle(self):
        say = lambda s: self.wfile.write(f"{s}\r\n".encode())
        say("220 pretend"); to = []
        while line := self.rfile.readline().decode().strip():
            word = line.split()[0].upper()
            if word == "EHLO": say("250-pretend\r\n250 AUTH PLAIN LOGIN")
            elif word == "AUTH":
                ok = base64.b64decode(line.split()[2]).split(b"\0")[1:] == [b"shop@example.com", b"abcdefghijklmnop"]
                say("235 in" if ok else "535 5.7.8 Username and Password not accepted")
            elif word == "RCPT": to.append(line.split("<")[1].split(">")[0]); say("250 ok")
            elif word == "DATA":
                say("354 go"); got = b""
                while (l := self.rfile.readline()) != b".\r\n": got += l
                box.append((to, email.message_from_bytes(got, policy=email.policy.default))); to = []; say("250 ok")
            elif word == "QUIT": return say("221 bye")
            else: say("250 ok")
class Server(socketserver.ThreadingTCPServer): allow_reuse_address = daemon_threads = True
threading.Thread(target=Server(("127.0.0.1", 9919), Smtp).serve_forever, daemon=True).start()

src = (pathlib.Path(__file__).parent / "real.py").read_text()
for was, now in [("4445", "4453"), ("9911", "9918"), ('":97"', '":90"'), ('standins.py"))', 'standins.py"), "9918")')]:
    src = src.replace(was, now)
os.environ["OPENSHIP_MAIL_EVERY"] = "1"
exec(compile(src[:src.index("try:\n    a = App()")], "real.py", "exec"))
words = lambda m: (m.get_body(("plain",)) or m).get_content()
try:
    a = App()
    a.click("[data-skipsetup]")
    wait("the first screen", lambda: a.text(".hero"))
    a.js("return invoke('store_link',{store:'shopify',typed:{shop:'my-shop',id:'i',secret:'s'}}).then(relink).then(()=>invoke('sync')).then(getOrders)")
    wait("the orders", lambda: a.js("return S.orders.length") >= 3)
    eq("the buyer's address came along", a.js("return S.orders.find(o=>o.no==='#1001').mail"), "shopper1001@example.com")
    a.js("A.mailset()")
    wait("the settings", lambda: a.text("#mailhint"))
    a.fill("#mail-address", "shop@example.com")
    a.fill("#mail-pass", "wrong")
    a.fill("#mail-host", "127.0.0.1")
    a.fill("#mail-port", "9919")
    a.click("[data-maillink]")
    eq("a wrong password is explained", wait("the answer", lambda: a.text("#setlist .warn")), lambda t: "app password" in t)
    a.shot("mail-link")
    a.fill("#mail-pass", "abcd efgh ijkl mnop")
    a.click("[data-maillink]")
    a.toast("It works")
    # What left before stays quiet
    a.js("return invoke('mark_shipped',{ids:[S.orders.find(o=>o.no==='#1003').id]})")
    time.sleep(1.2)
    a.click("[data-mailauto=shipped]")
    wait("the switch", lambda: a.js("return S.mail.shipped"))
    a.shot("mail-on")
    a.click("[data-mailtest]")
    a.toast("Sent to shop@example.com")
    eq("a test to the seller", (box[0][0], box[0][1]["subject"]), (["shop@example.com"], "Test: Your order 1001 is on its way"))
    a.click("[data-mailedit=shipped]")
    a.js("const b=document.querySelector('#mail-body');b.value='Hi {first}, it left: {items} {link}';b.dispatchEvent(new Event('input',{bubbles:true}))")
    a.shot("mail-words")
    a.click("[data-mailkeep]")
    time.sleep(.5)
    # A label, and the ten minutes after it
    a.js("return invoke('mark_shipped',{ids:[S.orders.find(o=>o.no==='#1001').id]}).then(()=>invoke('track_number',{id:S.orders.find(o=>o.no==='#1001').id,number:'9400111899223856928499'})).then(getOrders)")
    time.sleep(3)
    eq("nothing right away", len(box), 1)
    import sqlite3
    db = out / "data/inventory.db"
    with sqlite3.connect(db, timeout=5) as c:
        c.execute("UPDATE orders SET shipped=datetime('now','localtime','-11 minutes') WHERE no='#1001'")
        c.execute("UPDATE settings SET v=datetime('now','localtime','-20 minutes') WHERE k='mailSince_shipped'")
        c.execute("UPDATE orders SET shipped=datetime('now','localtime','-2 days') WHERE no='#1003'")
    wait("the email", lambda: len(box) > 1)
    time.sleep(3)
    eq("one email, and only one", [b[0] for b in box[1:]], [["shopper1001@example.com"]])
    eq("in the seller's words", words(box[1][1]).strip(), lambda t: t.startswith("Hi Shopper, it left: 1 x ") and t.endswith("tLabels=9400111899223856928499"))
    # By hand
    a.js("return getOrders().then(()=>{S.tab='shipped';A.view('orders');S.tab='shipped';S.order=S.orders.find(o=>o.no==='#1001').id;draw()})")
    a.shot("mail-order")
    a.click("[data-mailto$=note]")
    wait("the window", lambda: a.text("#dlg h2"))
    a.js("const b=document.querySelector('#mail-body');b.value='Hello. Line two is ünusual.';b.dispatchEvent(new Event('input',{bubbles:true}))")
    a.shot("mail-write")
    a.click("[data-mailgo]")
    a.toast("Sent.")
    eq("exactly those words", (box[2][0], words(box[2][1]).strip()), (["shopper1001@example.com"], "Hello. Line two is ünusual."))
    eq("the order remembers both", a.js("return S.orders.find(o=>o.no==='#1001').mails.map(m=>[m.kind,m.sent])"), [["shipped", True], ["note", True]])
    a.close()
finally:
    for p in reversed(procs):
        os.killpg(p.pid, signal.SIGTERM)
print("ALL GOOD" if not bad else f"{len(bad)} went wrong: {bad}")
sys.exit(bool(bad))
