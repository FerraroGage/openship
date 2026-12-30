"""How much memory and processor time the real app takes with 3,000 parts and 10,000 orders, first quiet, then packing
with the voice on. Needs an optimized build in PROGRAM (cargo build --config profile.dev.opt-level=2), the voice files in
OPENSHIP_VOICE and the recordings in CLIPS. Memory is what belongs to the app alone. The pages of the voice files that
the computer lends it, and takes back whenever something else needs the room, are shown apart."""
import os, pathlib, sys, time

ROOM, WORK = 512, 10  # megabytes, and percent of a small processor with two cores
src = (pathlib.Path(__file__).parent / "speed.py").read_text().replace("4454", "4456").replace("9920", "9922").replace('":89"', '":87"')
top = src[:src.index('    took = lambda code')].replace("pathlib.Path(__file__).parent", f"pathlib.Path({str(pathlib.Path(__file__).parent)!r})")
# Linux keeps freed memory for each thread apart and hardly gives it back. Windows does, so this makes it do the same.
os.environ.update(MALLOC_ARENA_MAX="1", MALLOC_TRIM_THRESHOLD_="131072")
exec(compile(top + '''
    # Photos of 3,000 parts are looked up once, at a pace of their own.
    a.js("return setting('photos','0').then(()=>1)")
    time.sleep(12)

    def tree():
        up = {}
        for p in pathlib.Path("/proc").iterdir():
            if p.name.isdigit():
                try:
                    up[int(p.name)] = (int((p / "stat").read_text().rsplit(")", 1)[1].split()[1]), os.readlink(p / "exe"))
                except OSError:
                    pass
        own = {p for p, (_, x) in up.items() if x.split(" ")[0] == str(program.resolve()) and (out.name in pathlib.Path(f"/proc/{p}/environ").read_text(errors="replace"))}
        while more := {p for p, (u, _) in up.items() if u in own} - own:
            own |= more
        return {p: up[p][1].rsplit("/", 1)[-1] for p in own}

    def held():
        own = lent = 0
        each = {}
        for p, name in tree().items():
            m = {l.split(":")[0]: int(l.split()[1]) / 1024 for l in pathlib.Path(f"/proc/{p}/smaps_rollup").read_text().splitlines()[1:]}
            own += m["Pss_Anon"] + m["Pss_Shmem"]
            lent += m["Pss_File"]
            each[name] = each.get(name, 0) + round(m["Pss_Anon"] + m["Pss_Shmem"])
        return round(own), round(lent), each

    def work(secs, doing=lambda: time.sleep(1)):
        used = lambda: sum(sum(map(int, pathlib.Path(f"/proc/{p}/stat").read_text().rsplit(")", 1)[1].split()[11:13])) for p in tree()) / os.sysconf("SC_CLK_TCK")
        a_, t, most = used(), time.time(), 0
        while time.time() - t < secs:
            doing()
            most = max(most, held()[0])
        return round(100 * (used() - a_) / (time.time() - t) / 2, 1), most

    def threads():
        got = {}
        for p, name in tree().items():
            for t in pathlib.Path(f"/proc/{p}/task").iterdir():
                try:
                    a, b = (t / "stat").read_text().rsplit(")", 1)
                    got[t.name] = (name + "/" + a.split("(", 1)[1], sum(map(int, b.split()[11:13])))
                except OSError:
                    pass
        return got

    def play(clip):
        for d in [MIC, CAM]:
            shutil.copy(clip, d / "x.tmp")
            os.rename(d / "x.tmp", d / "x.wav")

    def show(what, secs=8, doing=lambda: time.sleep(1), room=ROOM):
        was, t = threads(), time.time()
        cpu, most = work(secs, doing)
        n = {}
        for k, (name, c) in threads().items():
            n[name] = n.get(name, 0) + c - was.get(k, (0, 0))[1]
        own, lent, each = held()
        eq(f"{what}: {most} MB of its own at most, {lent} MB lent by files, {cpu}% of two cores {each}", most <= room and cpu <= WORK, True)
        # Which threads did the work, in percent of one core.
        print("     ", {k: round(v / (time.time() - t)) for k, v in sorted(n.items(), key=lambda x: -x[1])[:6] if v > 10}, flush=True)
        if os.environ.get("LOOK"):
            subprocess.run([os.environ["LOOK"], str(next(p for p, n in tree().items() if n == program.name))])

    show("looking at Home, quiet", room=300)
    a.click("nav [data-view=orders]")
    time.sleep(2)
    show("the list of orders", room=300)
    a.js("return setting('voiceAhead','').catch(()=>0)")
    a.click("nav [data-view=pack]")
    a.click("[data-packthese]")
    wait("the list", lambda: a.pack()["run"], 30)
    wait("listening", lambda: a.pack()["listening"], 40)
    time.sleep(12)
    show("packing, nobody talks", 10)
    # What it says for every group is made once and kept, so this goes on a little before anything is counted.
    for _ in range(2):
        play(f"{clips}/next.wav")
        time.sleep(5)
    at = a.pack()["run"]["at"]
    show("packing, people talk and it answers", 20, lambda: (play(f"{clips}/stray.wav"), time.sleep(3), play(f"{clips}/next.wav"), time.sleep(6)))
    eq("it went on to the next group each time", a.pack()["run"]["at"] - at, lambda n: n >= 1)
    a.click("[data-packstop]") if a.js("return !!document.querySelector('[data-packstop]')") else None
finally:
    for p in reversed(procs):
        os.killpg(p.pid, signal.SIGTERM)
print("ALL GOOD" if not bad else f"{len(bad)} went wrong")
''', "weight.py", "exec"))
