"""A pretend phone lends the real app its microphone and speaker, the way android/src/Talk.java does: every tenth of a
second it sends sound and plays what comes back. It says recordings of the commands and listens to the answers.
Needs what the voice part of scripts/real.py needs."""
import http.client, pathlib, threading, urllib.parse, wave
import numpy as np

root = pathlib.Path(__file__).resolve().parent.parent
first = (root / "scripts/real.py").read_text().split("\ntry:\n")[0]
for was, now in [("4445", "4447"), ("9911", "9913"), ('":97"', '":99"'), ('standins.py"))', 'standins.py"), "9913")')]:
    assert was in first, was
    first = first.replace(was, now)
exec(compile(first, "real.py", "exec"))


def clip(name):
    w = wave.open(f"{clips}/{name}.wav")
    s, r = np.frombuffer(w.readframes(w.getnframes()), np.int16).astype(np.float32), w.getframerate()
    return np.interp(np.arange(0, len(s), r / 16000), np.arange(len(s)), s).astype(np.int16)


class Phone(threading.Thread):
    def __init__(self, url, who="0123456789abcdef"):
        super().__init__(daemon=True)
        u = urllib.parse.urlparse(url)
        self.at, self.path, self.who = u.netloc, u.path + "app/voice", who
        self.line = http.client.HTTPConnection(self.at, timeout=5)
        self.next, self.got, self.trips, self.code, self.on = np.zeros(0, np.int16), [], [], 200, True

    def say(self, name):
        self.next = np.concatenate([clip(name), np.zeros(8000, np.int16)])
        return time.time() + len(self.next) / 16000 - .5

    def run(self):
        due = time.time()
        while self.on:
            due += .1
            time.sleep(max(0, due - time.time()))
            part, self.next = self.next[:1600], self.next[1600:]
            # Complete silence in between, as from a phone that takes the noise out.
            part = np.pad(part, (0, 1600 - len(part)))
            t = time.time()
            self.line.request("POST", self.path, part.tobytes(), {"X-Phone": self.who, "Content-Type": "application/octet-stream"})
            r = self.line.getresponse()
            b, self.code = r.read(), r.status
            self.trips.append(time.time() - t)
            if r.status != 200:
                return
            if b:
                self.got.append((time.time(), np.frombuffer(b, np.int16)))

    def loud(self, since=0): return sum(len(s) for t, s in self.got if t > since and np.abs(s).max() > 300) / 24000


try:
    a = App()
    a.click("[data-skipsetup]")
    wait("the first screen", lambda: a.text(".hero"))
    a.js("return A.mockup('1').then(()=>1)")
    a.click("nav [data-view=pack]")
    a.click(".hero [data-packthese]")
    wait("the list", lambda: a.pack()["run"])
    url = a.js("return invoke('phone_on').then(x=>x.url)")
    link = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    def tell(command, **args):
        r = urllib.request.Request(url + "app/call/" + command, json.dumps(args).encode(), {"Content-Type": "application/json"})
        with link.open(r, timeout=30) as x:
            return json.loads(x.read())
    me = "0123456789abcdef"
    tell("phone_voice", who=me, name="Test phone", on=True)
    p = Phone(url)
    p.start()
    wait("the phone to be the microphone", lambda: a.pack()["mic"]["id"] == "phone" and a.pack()["speakers"]["id"] == "phone")
    eq("by its name, with nothing wrong", [a.pack()["mic"]["name"], a.pack()["mic"]["woe"], a.pack()["speakers"]["woe"]], ["Test phone", "", ""])
    t = time.time()
    tell("pack_do", what="repeat")
    wait("the voice in the phone", lambda: p.loud(t) > 2)
    at = next(x for x, s in p.got if x > t and np.abs(s).max() > 300)
    print(f"     the voice began after {at - t:.2f} s")
    wait("the end of it", lambda: not a.pack()["speaking"], 30)
    time.sleep(1.2)
    said_ = p.say("print")
    wait("“print labels”", lambda: a.pack()["run"]["stops"][0]["labels"] == "practice")
    print(f"     “print labels” was done {time.time() - said_:.2f} s after the last word")
    wait("quiet", lambda: not a.pack()["speaking"], 30)
    time.sleep(1.2)
    p.say("next")
    wait("“next one”", lambda: a.pack()["run"]["at"] == 1)
    # In the middle of what is read out, which the phone's microphone hears as well.
    time.sleep(1.5)
    p.say("pause")
    wait("“pause” while it talks", lambda: a.pack()["run"]["mode"] == "paused")
    # A pause of eight seconds of nothing isn't a broken microphone.
    time.sleep(9)
    eq("still the phone after a silence", a.pack()["mic"]["id"], "phone")
    p.say("continue")
    wait("“keep going”", lambda: a.pack()["run"]["mode"] == "going")
    gaps = np.diff([x for x, _ in p.got])
    eq("no answer took long", [round(max(p.trips), 3), round(float(np.median(p.trips)), 4)], lambda v: v[0] < .6 and v[1] < .05)
    # Another phone takes over, and the first one is told.
    tell("phone_voice", who="ffffffffffffffff", name="Second", on=True)
    wait("the first one to be out", lambda: p.code == 410)
    # It is gone without a word. The voice was turned on for the phone, so it goes off again.
    wait("the voice to go off", lambda: not a.pack()["voice"], 20)
    eq("the PC's own microphone wasn't turned on for it", a.pack()["listening"], False)
    a.close()
finally:
    for x in reversed(procs):
        os.killpg(x.pid, signal.SIGTERM)
print("ALL GOOD" if not bad else f"{len(bad)} went wrong: {bad}")
sys.exit(bool(bad))
