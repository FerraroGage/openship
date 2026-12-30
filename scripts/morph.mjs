// Checks ui/morph.js: from any page to any other, the result has to be the same as setting innerHTML, the boxes have to
// hold what the new page says, and what is the same has to stay the very same element.
// Usage: morph.mjs <preview page>
import { browse, open, SIZES } from './look.mjs';
const b = await browse(), { p } = await open(b, process.argv[2], SIZES.wide);
const r = await p.evaluate(async () => {
  document.querySelector('[data-skipsetup]')?.click();
  const pages = [], take = n => pages.push([n, V[S.view]()]), nap = ms => new Promise(r => setTimeout(r, ms));
  await A.mockup?.('1'); await nap(600);
  for (const v of ['home', 'orders', 'items', 'reports', 'stores', 'set', 'devices', 'pack']) { S.view = v; take(v); }
  S.view = 'orders'; for (const o of S.orders.slice(0, 6)) { S.order = o.id; take(`order ${o.id}`); } S.order = null;
  for (const v of ['', 'full', 'most']) { S.settings.orderView = v; take(`orders ${v}`); }
  S.orders.splice(2, 1); take('one order less'); S.orders.reverse(); take('orders turned round');
  S.view = 'items'; for (const i of S.items.slice(0, 5)) { S.item = i.id; take(`part ${i.id}`); } S.adding = true; S.draft = blank(); take('new part'); S.adding = false; S.item = null;
  S.view = 'set'; for (let n = 0; n < GROUPS.length; n++) { S.part = n; take(`settings ${n}`); }
  await invoke('pack_start', { ids: null }); await nap(300); S.pack = await invoke('pack_view'); S.view = 'pack'; take('packing');
  for (let n = 0; n < 4; n++) { await invoke('pack_do', { what: n % 2 ? 'skip' : 'next' }); await nap(150); S.pack = await invoke('pack_view'); take(`packing ${n}`); }
  const box = document.createElement('div'), like = document.createElement('div'), bad = []; let n = 0, kept = 0, all = 0;
  document.body.append(box, like);
  const boxes = e => JSON.stringify([...e.querySelectorAll('input,select,textarea')].map(x => x.type === 'checkbox' || x.type === 'radio' ? x.checked : x.value)), plain = e => e.innerHTML.replace(/ has"/g, '"').replace(/ class=""/g, '');
  for (const [a, x] of pages) for (const [c, y] of pages) {
    box.innerHTML = x;
    // Somebody typed and ticked in the meantime.
    for (const e of box.querySelectorAll('input:not([type=checkbox]):not([type=radio]):not([type=file]):not([type=range])')) e.value += 'x';
    for (const e of box.querySelectorAll('input[type=checkbox]')) e.checked = !e.checked;
    const was = new Set(box.querySelectorAll('*'));
    morph(box, y); like.innerHTML = y; n++;
    if (plain(box) !== plain(like)) { const u = plain(box), v = plain(like); let k = 0; while (u[k] === v[k]) k++; bad.push(`${a} to ${c}${bad.length ? '' : `: ${u.slice(k - 60, k + 60)} INSTEAD OF ${v.slice(k - 60, k + 60)}`}`); } else if (boxes(box) !== boxes(like)) bad.push(`${a} to ${c}: boxes`);
    if (a === c) { const l = [...box.querySelectorAll('*')]; all += l.length; kept += l.filter(e => was.has(e)).length; }
  }
  return { n, bad: bad.slice(0, 8), many: bad.length, kept, all };
});
console.log(r.many ? 'FAIL' : 'ok  ', `${r.n} changes from one page to another`, r.bad.join('; '));
console.log(r.kept === r.all ? 'ok  ' : 'FAIL', `${r.kept} of ${r.all} elements stay when nothing changed`);
await b.close();
process.exit(r.many || r.kept !== r.all ? 1 : 0);
