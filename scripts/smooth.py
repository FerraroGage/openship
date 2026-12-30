"""How smooth it looks with a big shop: the longest that the picture stands still, in milliseconds, after each press.
A screen shows a new picture every 17 ms, and people see it as a jump from about 100. Starts like speed.py, on numbers of
its own. Needs an optimized build in PROGRAM to say anything about the real app."""
import pathlib, sys

LIMIT = 100
src = (pathlib.Path(__file__).parent / "speed.py").read_text().replace("4454", "4457").replace("9920", "9923").replace('":89"', '":86"')
top = src[:src.index('    took = lambda code')].replace("pathlib.Path(__file__).parent", f"pathlib.Path({str(pathlib.Path(__file__).parent)!r})")
exec(compile(top + '''
    # Each press is done a few times and the middle one counts, since other programs get in between.
    def still(what, press, times=5, limit=LIMIT, before="0"):
        got = []
        for _ in range(times):
            a.js(before + ";return new Promise(r=>setTimeout(()=>r(1),500))")
            got.append(a.js("return new Promise(done=>{const at=[performance.now()],end=at[0]+700;" + press + ";const f=t=>{at.push(performance.now());at[at.length-1]<end?requestAnimationFrame(f):done(Math.round(Math.max(...at.slice(1).map((x,n)=>x-at[n]))))};requestAnimationFrame(f)})"))
        got.sort()
        eq(f"{what}: {got[len(got) // 2]} ms, at worst {got[-1]}", got[len(got) // 2] <= limit, True)

    a.js("return setting('photos','0').then(()=>1)")
    time.sleep(8)
    go = lambda v: f"document.querySelector('nav [data-view={v}]').click()"
    for v in ["orders", "items", "reports", "stores", "set", "home"]:
        still(f"open {v}", go(v), before=go("pack"))
    still("open an order", "S.k_=(S.k_||0)+1;document.querySelectorAll('.ords tr[data-o]')[S.k_%9].click()", before="S.view!='orders'&&(" + go("orders") + ")")
    still("scroll the orders", "const p=document.querySelector('.ords').closest('.pane')||document.querySelector('.ords').parentElement;const t0=performance.now(),s=()=>{p.scrollTop+=60;performance.now()-t0<600&&requestAnimationFrame(s)};s()")
    still("type in the search", "const q=document.querySelector('.search input,input[type=search],#q');q.value+='1';q.dispatchEvent(new Event('input',{bubbles:true}))")
    a.js("return invoke('pack_start',{ids:null}).then(()=>1)")
    a.click("nav [data-view=pack]")
    time.sleep(1)
    still("next group", "invoke('pack_do',{what:'next'})")
    still("pause and go on", "invoke('pack_do',{what:'pause'}).then(()=>invoke('pack_do',{what:'continue'}))")
    a.close()
finally:
    for p in reversed(procs):
        os.killpg(p.pid, signal.SIGTERM)
print("ALL GOOD" if not bad else f"{len(bad)} went wrong")
''', "smooth.py", "exec"))
