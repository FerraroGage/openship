"""The inbox page, in the real app against a pretend mail server on this computer: letters come in next to their orders,
are read, answered, archived and searched, and pictures and files are fetched. Starts like real.py, on ports of its own."""
import base64, email, email.policy, email.utils, os, pathlib, re, socketserver, sqlite3, sys, threading, time
from email.message import EmailMessage

sent, flags, boxes, lock, asked = [], {}, {"INBOX": {}, "Archive": {}, "Trash": {}, "Sent": {}}, threading.Lock(), []
class Smtp(socketserver.StreamRequestHandler):
    def handle(self):
        say = lambda s: self.wfile.write(f"{s}\r\n".encode())
        say("220 pretend"); to = []
        while line := self.rfile.readline().decode().strip():
            word = line.split()[0].upper()
            if word == "EHLO": say("250-pretend\r\n250 AUTH PLAIN LOGIN")
            elif word == "AUTH": say("235 in")
            elif word == "RCPT": to.append(line.split("<")[1].split(">")[0]); say("250 ok")
            elif word == "DATA":
                say("354 go"); got = b""
                while (l := self.rfile.readline()) != b".\r\n": got += l
                sent.append((to, email.message_from_bytes(got, policy=email.policy.default))); to = []; say("250 ok")
            elif word == "QUIT": return say("221 bye")
            else: say("250 ok")
class Imap(socketserver.StreamRequestHandler):
    """As little of a mail server for reading as the app needs."""
    def handle(self):
        out = lambda b: self.wfile.write(b if isinstance(b, bytes) else f"{b}\r\n".encode())
        out("* OK pretend"); here = None
        while line := self.rfile.readline().decode().rstrip("\r\n"):
            tag, _, rest = line.partition(" ")
            word = rest.upper(); asked.append(rest)
            with lock:
                uids = [int(u) for u in (re.search(r"(?:FETCH|STORE|MOVE|COPY|EXPUNGE) ([\d,]+)", rest) or [0, "0"])[1].split(",")]
                if word.startswith("LOGIN"):
                    if '"abcdefghijklmnop"' not in rest: out(f"{tag} NO [AUTHENTICATIONFAILED] no"); continue
                elif word.startswith("SELECT"): here = rest.split('"')[1]; out(f"* {len(boxes[here])} EXISTS\r\n* OK [UIDVALIDITY 77] UIDs valid")
                elif word.startswith("UID SEARCH SINCE"): assert re.search(r"SINCE \d+-[A-Z][a-z]{2}-\d{4}$", rest), rest; out("* SEARCH " + " ".join(map(str, sorted(boxes[here]))))
                elif word.startswith("UID FETCH"):
                    most = re.search(r"BODY\.PEEK\[\]<0\.(\d+)>", rest)
                    for n, u in enumerate(sorted(boxes[here]), 1):
                        if u not in uids: continue
                        f = " ".join(sorted(flags.get(u, ())))
                        if most:
                            b = boxes[here][u][:int(most[1])]
                            out(f"* {n} FETCH (UID {u} FLAGS ({f}) BODY[]<0> {{{len(b)}}}\r\n".encode() + b + b")\r\n")
                        else: out(f"* {n} FETCH (UID {u} FLAGS ({f}))")
                elif word.startswith("UID STORE"):
                    for u in uids: (flags.setdefault(u, set()).update if "+FLAGS" in rest else flags.setdefault(u, set()).difference_update)(re.findall(r"\\\w+", rest))
                elif word.startswith("LIST"): out('* LIST (\\HasNoChildren) "/" INBOX\r\n* LIST (\\Archive) "/" "Archive"\r\n* LIST (\\Trash) "/" Trash\r\n* LIST (\\HasNoChildren) "/" "Sent"')
                elif word.startswith("UID MOVE"):
                    to = rest.split('"')[1]
                    for u in uids: boxes[to][u] = boxes[here].pop(u)
                elif word.startswith("APPEND"):
                    n = int(rest.split("{")[1][:-1]); out("+ go"); boxes[rest.split('"')[1]][len(sent) + 900] = self.rfile.read(n); self.rfile.readline()
                elif word.startswith("LOGOUT"): return
                out(f"{tag} OK done")
class Server(socketserver.ThreadingTCPServer): allow_reuse_address = daemon_threads = True
for port, kind in [(9929, Smtp), (9930, Imap)]:
    threading.Thread(target=Server(("127.0.0.1", port), kind).serve_forever, daemon=True).start()

photo = base64.b64decode("/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAA0JCgsKCA0LCgsODg0PEyAVExISEyccHhcgLikxMC4pLSwzOko+MzZGNywtQFdBRkxOUlNSMj5aYVpQYEpRUk//2wBDAQ4ODhMREyYVFSZPNS01T09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT0//wAARCABIAGADASIAAhEBAxEB/8QAHwAAAQUBAQEBAQEAAAAAAAAAAAECAwQFBgcICQoL/8QAtRAAAgEDAwIEAwUFBAQAAAF9AQIDAAQRBRIhMUEGE1FhByJxFDKBkaEII0KxwRVS0fAkM2JyggkKFhcYGRolJicoKSo0NTY3ODk6Q0RFRkdISUpTVFVWV1hZWmNkZWZnaGlqc3R1dnd4eXqDhIWGh4iJipKTlJWWl5iZmqKjpKWmp6ipqrKztLW2t7i5usLDxMXGx8jJytLT1NXW19jZ2uHi4+Tl5ufo6erx8vP09fb3+Pn6/8QAHwEAAwEBAQEBAQEBAQAAAAAAAAECAwQFBgcICQoL/8QAtREAAgECBAQDBAcFBAQAAQJ3AAECAxEEBSExBhJBUQdhcRMiMoEIFEKRobHBCSMzUvAVYnLRChYkNOEl8RcYGRomJygpKjU2Nzg5OkNERUZHSElKU1RVVldYWVpjZGVmZ2hpanN0dXZ3eHl6goOEhYaHiImKkpOUlZaXmJmaoqOkpaanqKmqsrO0tba3uLm6wsPExcbHyMnK0tPU1dbX2Nna4uPk5ebn6Onq8vP09fb3+Pn6/9oADAMBAAIRAxEAPwD06iiigAooooAKKKKACiiigAooooAKKKKACmyyJDC8sh2oilmOM4A606srxP8A8gC5/wCAf+higCo99qV7iW3nS0gPMY8sOzA92zwPXj1pm7V/+gt/5LpU9FMRBu1f/oLf+S6UbtX/AOgt/wCS6UXVwYikUShp5SQgPA46k+wqBdNEqg300k7EcruwgPsBigCfdq//AEFv/JdKN2r/APQW/wDJdKg/suGPm0klt2/2HJBPbIPWpLSeXzDa3W37Qq7ty9HXpn25oAfu1f8A6C3/AJLpTkuNXgbzPtUd2B1jeMJkexHftzxzUtFAGtZ3UV7aR3MBPlyDIyMEdiPzqasfw1/qL3/r8k/kK2KQwrK8T/8AIAuf+Af+hitWsrxP/wAgC5/4B/6GKAIKKKKYijb/AD6vds3JjVEX2BGSPzq9VK5U212t4oPllds4Hp2bHfHf2q3FIk0ayRMGRhkEUAOqjqXyS2Uq8OJwgPs3UVeZgqlmIAAySe1UYyL+7jmXJtYRlCRje/rg9h6+tAF6iiigCTw1/qL3/r8k/kK2Kx/DX+ovf+vyT+QrYpDCquqWn2/Tp7XdtLr8pzjkHIz7ZAq1RQBzMd7GuYrp1guI8CRHO3B9s9R9O2Kf9ttP+fqD/v4K3p7a3udv2iCKXb03oGx+dRf2Zp//AD4Wv/flf8KAMb7baf8AP1B/38FU3h0wuXiukt3PVoZgvHp6V0v9maf/AM+Fr/35X/Cj+zNP/wCfC1/78r/hQBzKwaaWDT3ouCpyvmzhsVdW7s1UKtzAABgAOOK2f7M0/wD58LX/AL8r/hR/Zmn/APPha/8Aflf8KAMb7baf8/UH/fwU17+1UDbMsjMcKkZ3Mx7AAVt/2Zp//Pha/wDflf8ACpIbO1t3LwW0MTEYJSMKcfhQBV0Wzks7IifAnmkaWRQchSew/ACtCiigAooooAKKKKACiiigAooooAKKKKACiiigD//Z")
def letter(uid, who, subject, text, hours, picture=False, page=False, seen=False, old=""):
    m = EmailMessage(); m["From"], m["To"], m["Subject"], m["Message-ID"] = who, "shop@example.com", subject, f"<m{uid}@example.com>"
    m["Date"] = email.utils.formatdate(time.time() - hours * 3600)
    m.set_content(text + old)
    if page: m.clear_content(); m.set_content(f"<html><style>p{{color:red}}</style><p>{text}</p><script>alert(1)</script></html>", subtype="html")
    if picture:
        m.add_attachment(photo, maintype="image", subtype="jpeg", filename="broken clip.jpg")
        m.add_attachment(b"%PDF-1.4 pretend", maintype="application", subtype="pdf", filename="../../receipt.pdf")
    with lock: boxes["INBOX"][uid] = m.as_bytes(policy=email.policy.SMTP); flags[uid] = {"\\Seen"} if seen else set()

letter(11, "Ann Doe <shopper1001@example.com>", "My order", "Hi, the clip is broken. See the picture.", 5, picture=True)
letter(12, '"Bob" <bob@other.example>', "Question about #1003", "When does it leave? <b>Thanks</b> & bye", 3)
letter(13, "News <news@spam.example>", "Big sale", "Buy now", 2, page=True)
letter(14, "Old <old@example.com>", "Read already", "Nothing new", 30, seen=True)

src = (pathlib.Path(__file__).parent / "real.py").read_text()
for was, now in [("4445", "4457"), ("9911", "9928"), ('":97"', '":91"'), ('standins.py"))', 'standins.py"), "9928")')]:
    src = src.replace(was, now)
os.environ.update(OPENSHIP_MAIL_EVERY="1", OPENSHIP_QUICK="1")
exec(compile(src[:src.index("try:\n    a = App()")], "real.py", "exec"))
words = lambda m: (m.get_body(("plain",)) or m).get_content().replace("\r\n", "\n").strip()
try:
    a = App()
    a.click("[data-skipsetup]")
    wait("the first screen", lambda: a.text(".hero"))
    eq("no inbox before there is an email", a.js("return !document.querySelector('nav [data-view=inbox]')"), True)
    a.js("return invoke('store_link',{store:'shopify',typed:{shop:'my-shop',id:'i',secret:'s'}}).then(relink).then(()=>invoke('sync')).then(getOrders)")
    a.js("return invoke('mail_link',{post:{address:'shop@example.com',pass:'abcdefghijklmnop',host:'127.0.0.1',port:9929}}).then(seeMail).then(()=>{draw();return 1})")
    a.click("nav [data-view=inbox]")
    wait("the offer", lambda: a.text(".empty h2"))
    a.click("[data-inboxon]")
    wait("it asks where to read", lambda: a.js("return !!$('#inbox-host')"), 40)
    a.fill("#inbox-host", "127.0.0.1")
    a.fill("#inbox-port", "9930")
    a.shot("inbox-on")
    a.click("[data-inboxon]")
    wait("the letters", lambda: a.js("return document.querySelectorAll('.ibrow').length===2"), 15)
    eq("two from buyers, newest first", a.js("return [...document.querySelectorAll('.ibrow b')].map(b=>b.textContent)"), ["Bob", "Ann Doe"])
    eq("the page shows how many are new", a.text("nav [data-view=inbox] i"), "2")
    eq("nothing was marked as read by looking", [sorted(flags[u]) for u in (11, 12)], [[], []])
    # Reading one
    a.js("document.querySelectorAll('.ibrow')[1].click()")
    wait("the order beside it", lambda: a.text(".mside h2") == "#1001")
    wait("it is read there too", lambda: "\\Seen" in flags[11])
    eq("its files", a.js("return [...document.querySelectorAll('[data-mailfile]')].map(b=>b.textContent)"), ["broken clip.jpg", "../../receipt.pdf"])
    a.click("[data-mailpics]")
    wait("the picture", lambda: a.js("return document.querySelectorAll('.mpic img').length===1"))
    a.click("[data-mailfile='11 1'],[data-mailfile$=' 1']")
    a.toast("Saved in Downloads as receipt.pdf")
    eq("the file is there, and only there", [p.name for p in (out / "home").rglob("*.pdf")], ["receipt.pdf"])
    # Answering
    a.js("document.querySelectorAll('[data-answer]')[0].click()")
    time.sleep(.3)
    a.shot("inbox-answer")
    eq("the answer knows the order", a.js("return $('#answer').value"), lambda t: t.startswith("Hi Shopper,") and "#1001" in t)
    a.js("const b=$('#answer');b.value='Sorry about that. Can you send it back?';b.dispatchEvent(new Event('input',{bubbles:true}))")
    a.click("[data-answergo]")
    a.toast("Sent to shopper1001@example.com")
    to, m = sent[-1]
    eq("it went out as an answer", (to, m["subject"], m["in-reply-to"], m["references"], words(m)), (["shopper1001@example.com"], "Re: My order", "<m11@example.com>", "<m11@example.com>", "Sorry about that. Can you send it back?"))
    wait("a copy is with the sent ones, and it is marked", lambda: len(boxes["Sent"]) == 1 and "\\Answered" in flags[11])
    eq("both stand together", a.js("return [...document.querySelectorAll('.letter')].map(l=>l.classList.contains('mine'))"), [False, True])
    # Their answer to that comes in by itself
    letter(15, "Ann Doe <shopper1001@example.com>", "Re: My order", "Yes, I can.", 0, old="\n\nOn Tue, Dec 29, 2026 at 3:00 PM Shop <shop@example.com> wrote:\n> Sorry about that.")
    wait("the new one", lambda: a.js("return [...document.querySelectorAll('.letter')].length===3"), 15)
    eq("what was written before is folded away", a.js("return [...document.querySelectorAll('.letter')].at(-1).querySelector('.ibwords').textContent"), "Yes, I can.")
    a.shot("inbox-talk")
    # The others
    a.click("[data-mailtab=rest]")
    eq("the rest is apart", a.js("return [...document.querySelectorAll('.ibrow b')].map(b=>b.textContent)"), ["News", "Old"])
    a.js("document.querySelectorAll('.ibrow')[0].click()")
    wait("a page is only words", lambda: a.text(".letter .ibwords") == "Buy now")
    a.click("[data-mailaway=trash]")
    wait("it is in the trash", lambda: 13 in boxes["Trash"] and 13 not in boxes["INBOX"])
    a.click("[data-mailtab=buyers]")
    a.js("[...document.querySelectorAll('.ibrow')].find(t=>t.textContent.includes('Bob')).click()")
    wait("by its number", lambda: a.text(".mside h2") == "#1003")
    eq("marks of a page stay text", a.text(".letter .ibwords"), "When does it leave? <b>Thanks</b> & bye")
    a.click("[data-mailaway=archive]")
    wait("it is archived", lambda: 12 in boxes["Archive"])
    # Taken away somewhere else
    with lock: boxes["INBOX"].pop(14)
    wait("it goes here too", lambda: a.js("return !S.inbox.list.some(l=>l.name==='Old')"), 15)
    a.click("[data-newletter]")
    a.fill("#new-to", "supplier@example.com"); a.fill("#new-subject", "Belts"); a.fill("#new-body", "Do you have 20?")
    a.click("[data-newgo]")
    a.toast("Sent.")
    eq("a new one", (sent[-1][0], sent[-1][1]["subject"], words(sent[-1][1])), (["supplier@example.com"], "Belts", "Do you have 20?"))
    eq("nothing was asked that marks a letter by itself", [s for s in asked if "BODY[" in s.upper()], [])
    # The seller's own emails: only to who said yes, once each, and whoever wants out is out
    a.click("[data-view=news]")
    wait("the page", lambda: "Fill in your address" in (a.text(".newsw") or ""))
    a.js("return setting('from', JSON.stringify({name:'Parts & Co',street1:'1 A St',city:'Boise',state:'ID',zip:'83702',country:'US'})).then(seeNews).then(()=>{draw();return 1})")
    a.click("[data-folk]")
    wait("the list", lambda: a.js("return !!$('#folk-new')"))
    a.fill("#folk-new", "Ann Doe, shopper1001@example.com\nBob <bob@other.example>\nGone, nobody@example.com\nnot an address")
    a.click("[data-folkadd]")
    wait("it asks whether they agreed", lambda: "said yes" in (a.text("#dlg .warn") or ""))
    a.js("$('#folk-yes').click()")
    a.click("[data-folkadd]")
    a.toast("3 people added")
    a.click("[data-folkfrom=shopify]")
    a.toast("1 person added")
    a.shot("news-people")
    a.click("[data-shut]")
    a.js("A.newnews('sale')")
    a.fill("#news-subject", "Belts at {shop}")
    a.fill("#news-body", "Hi {first},\n\n20% off all belts.")
    before = len(sent)
    a.click("[data-newstest]")
    a.toast("Sent to shop@example.com")
    eq("a test first", (len(sent) - before, sent[-1][0], sent[-1][1]["subject"]), (1, ["shop@example.com"], "Test: Belts at Parts & Co"))
    a.js("const d=S.dialog.typed;d.day=isoDay(new Date());d.clock='00:00'")
    a.click("[data-newskeep]")
    wait("the last look", lambda: "4 people" in (a.text("#dlg") or ""))
    a.shot("news-yes")
    time.sleep(2)
    eq("nothing goes before the yes", len(sent) - before, 1)
    a.click("[data-newsgo]")
    wait("everybody has it", lambda: len(sent) - before == 5, 20)
    time.sleep(2.5)
    got = sent[before + 1:]
    eq("one each", sorted(t[0] for t, _ in got), ["bob@other.example", "nobody@example.com", "shopper1001@example.com", "yes@example.com"])
    ann = next(m for t, m in got if t == ["shopper1001@example.com"])
    eq("the words, the address and the way out", (ann["subject"], ann["list-unsubscribe"], words(ann)), lambda x: x[0] == "Belts at Parts & Co" and x[1] == "<mailto:shop@example.com?subject=unsubscribe>" and x[2].startswith("Hi Ann,\n\n20% off all belts.\n\n--\nParts & Co\n1 A St, Boise, ID 83702\n") and x[2].endswith("answer with the word unsubscribe."))
    letter(21, "bob@other.example", "Re: Belts at Parts & Co", "Unsubscribe", 0, old="\n\n> 20% off all belts.")
    letter(22, "Mail Delivery <mailer-daemon@example.com>", "Undelivered", "<nobody@example.com>: 550 5.1.1 user unknown", 0)
    wait("both are off the list", lambda: a.js("return seeNews().then(()=>S.news.people)") == 2, 15)
    a.js("return invoke('people_add',{text:'bob@other.example',agreed:true}).then(()=>1)")
    eq("adding them again doesn't bring them back", a.js("return seeNews().then(()=>S.news.people)"), 2)
    eq("it is done and off", a.js("return S.news.list.map(n=>[n.live,n.sent])"), [[False, 4]])
    # New parts, and a holiday that is only set
    with sqlite3.connect(out / "data/inventory.db", timeout=5) as c:
        c.execute("INSERT INTO fronts(item,store,ext,url,name,words,price,live,at,born) VALUES(1,'wix','x','https://shop.example.com/belt','Dryer belt 341241','',1450,1,datetime('now','localtime'),datetime('now','localtime'))")
    a.js("return invoke('news_save',{news:{kind:'parts',title:'New',subject:'New parts',body:'{parts}',day:isoDay(new Date()),clock:'00:00',every:'month'}}).then(id=>invoke('news_live',{id,on:true})).then(()=>1)")
    before = len(sent)
    wait("the new parts are told", lambda: len(sent) - before == 2, 15)
    eq("with price and link", words(sent[-1][1]), lambda t: t.startswith("Dryer belt 341241, $14.50\nhttps://shop.example.com/belt\n\n--"))
    wait("it is set for next month", lambda: a.js("return seeNews().then(()=>{const n=S.news.list.find(n=>n.kind==='parts');return n.live&&n.day>isoDay(new Date())})"))
    a.js("return invoke('news_save',{news:{kind:'holiday',title:'Christmas',...feastWords('christmas'),feast:'christmas',before:3,clock:'09:00',every:'year'}}).then(id=>invoke('news_live',{id,on:true})).then(seeNews).then(()=>{draw();return 1})")
    eq("three days before Christmas", a.js("return S.news.list.find(n=>n.kind==='holiday').day"), lambda d: d.endswith("-12-22"))
    a.shot("news")
    a.js("return invoke('inbox_off').then(()=>1)")
    with sqlite3.connect(out / "data/inventory.db", timeout=5) as c:
        eq("switched off, it forgets", c.execute("SELECT COUNT(*) FROM letters").fetchone()[0], 0)
    a.close()
finally:
    for p in reversed(procs):
        os.killpg(p.pid, signal.SIGTERM)
print("ALL GOOD" if not bad else f"{len(bad)} went wrong: {bad}")
sys.exit(bool(bad))
