"""The real app with a real sound system: PulseAudio with a cable instead of a microphone and one instead of speakers.
Everything else pretends below sound.rs or above it, so this is the only test that opens devices the way a PC does.
It says recordings of the commands into the cable and records what comes out of the speakers.
Needs what the voice part of scripts/real.py needs, and pulseaudio, pulseaudio-utils and libasound2-plugins."""
import pathlib, wave
import numpy as np

root = pathlib.Path(__file__).resolve().parent.parent
first = (root / "scripts/real.py").read_text().split("\ntry:\n")[0]
for was, now in [("4445", "4449"), ("9911", "9915"), ('":97"', '":101"'), ('standins.py"))', 'standins.py"), "9915")'),
                 ('"OPENSHIP_MIC": str(out / "mic"), "OPENSHIP_SPEAKER": str(out / "speakers"),', '"PULSE_SERVER": f"unix:{out}/pulse", "PULSE_RUNTIME_PATH": str(out / "keys"),'),
                 ("logs = open(", '(out / "home/.asoundrc").write_text("pcm.!default { type pulse }\\nctl.!default { type pulse }\\n")\nlogs = open(')]:
    assert was in first, was
    first = first.replace(was, now)
# The sound system has to be there before the app is.
at = first.index("procs")
start = first.rindex("\n", 0, at) + 1
exec(compile(first[:start], "real.py", "exec"))
pulse = run("pulseaudio", "-n", "--daemonize=no", "--exit-idle-time=-1", "--use-pid-file=no", "--disallow-exit", "-L", f"module-native-protocol-unix socket={out}/pulse auth-anonymous=1",
            "-L", "module-null-sink sink_name=cable rate=48000 channels=2", "-L", "module-null-sink sink_name=speakers rate=44100 channels=2", "-L", "module-remap-source source_name=headset master=cable.monitor")
ctl = lambda *a: subprocess.run(["pactl", *a], env=env, capture_output=True, text=True)
wait("the sound system", lambda: "headset" in ctl("list", "short", "sources").stdout)
ctl("set-default-sink", "speakers"); ctl("set-default-source", "headset")
exec(compile(first[start:], "real.py", "exec"))
procs.append(pulse)


def tell(name):
    w = wave.open(f"{clips}/{name}.wav")
    subprocess.run(["paplay", "--device=cable", f"{clips}/{name}.wav"], env=env, check=True)
    return time.time()


raw = open(out / "heard.raw", "wb")
tape = subprocess.Popen(["parec", "--device=speakers.monitor", "--rate=16000", "--channels=1", "--format=s16le", "--latency-msec=20"], env=env, stdout=raw, start_new_session=True)
procs.append(tape)
def loud():
    s = np.fromfile(out / "heard.raw", np.int16)
    s = s[:len(s) // 1600 * 1600].reshape(-1, 1600)
    return int((np.abs(s).max(1) > 300).sum()) / 10

try:
    a = App()
    a.click("[data-skipsetup]")
    wait("the first screen", lambda: a.text(".hero"))
    v = a.js("return invoke('voices')")
    print("     microphones:", [d["name"] for d in v["mics"]], "speakers:", [d["name"] for d in v["speakers"]])
    eq("it finds a microphone and speakers", [len(v["mics"]) > 0, len(v["speakers"]) > 0], [True, True])
    # ALSA lists things that aren't microphones too, and the first of them records silence. Windows has no such list.
    for k, l in ("mic", "mics"), ("speaker", "speakers"):
        d = next(d for d in v[l] if d["name"] == "PulseAudio Sound Server")
        a.js("return setting(arguments[0],arguments[1]).then(()=>setting(arguments[0]+'Name',arguments[2])).then(()=>1)", k, d["id"], d["name"])
    a.js("return A.mockup('1').then(()=>1)")
    a.click("nav [data-view=pack]")
    a.click(".hero [data-packthese]")
    wait("the list", lambda: a.pack()["run"])
    a.js("A.listen('1');return 1")
    wait("the voice to be on", lambda: a.pack()["listening"], 30)
    eq("nothing is wrong with the sound", [a.pack()["mic"]["woe"], a.pack()["speakers"]["woe"], a.pack()["trouble"]], ["", "", ""])
    wait("something out of the speakers", lambda: loud() > 1.5)
    wait("the end of it", lambda: not a.pack()["speaking"], 30)
    print("     seconds of talk so far:", loud())
    time.sleep(1.2)
    for name, what, f in [("print", "“print labels”", lambda: a.pack()["run"]["stops"][0]["labels"] == "practice"), ("next", "“next one”", lambda: a.pack()["run"]["at"] == 1),
                          ("pause", "“pause”", lambda: a.pack()["run"]["mode"] == "paused"), ("continue", "“keep going”", lambda: a.pack()["run"]["mode"] == "going")]:
        t = tell(name)
        wait(what, f, 8)
        if bad: print("     heard:", a.pack()["heard"][:2], a.pack()["mic"], a.pack()["saying"][:60])
        print(f"ok   {what}, {time.time() - t:.2f} s after the recording ended")
        wait("quiet", lambda: not a.pack()["speaking"], 30)
        time.sleep(1.2)
    n = a.pack()["run"]
    tell("stray")
    time.sleep(2)
    eq("other talk does nothing", a.pack()["run"], n)
    a.click("[data-quiet]")
    wait("it to be off", lambda: not a.pack()["voice"])
    wait("the microphone to be let go", lambda: ctl("list", "short", "source-outputs").stdout.count("protocol-native") == 1)
    print("ok   turned off, nobody listens any more")
    a.close()
finally:
    for x in reversed(procs):
        try: os.killpg(x.pid, signal.SIGTERM)
        except ProcessLookupError: pass
print("ALL GOOD" if not bad else f"{len(bad)} went wrong: {bad}")
sys.exit(bool(bad))
