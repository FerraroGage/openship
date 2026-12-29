// The phone's side of scripts/remote.py. Prints what it found as one line of JSON.
import { browse, open, tour, SIZES } from './look.mjs';
const [what, url, out] = process.argv.slice(2), more = JSON.parse(process.env.MORE || '{}'), done = v => console.log(JSON.stringify(v));
const b = await browse();
const ask = (p, name, args = {}) => p.evaluate(([n, a]) => fetch(`call/${n}`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(a) }).then(r => r.status), [name, args]);
if (what === 'tour') {
  const bad = [], leaks = new Set(); let answers = 0, bytes = 0;
  for (const [tag, size] of Object.entries(SIZES)) for (const dark of [false, true]) {
    const name = `${tag}${dark ? '-dark' : ''}`;
    if (more.only && !name.match(more.only)) continue;
    const { x, p, errors } = await open(b, 'about:blank', size, dark, async p => p.on('response', async r => {
      const t = await r.text().catch(() => ''); answers++; bytes += t.length;
      for (const s of more.secret) if (t.includes(s)) leaks.add(`${s} in ${r.url().replace(/[0-9a-f]{32}/, 'KEY')}`);
    }), url);
    try { bad.push(...await tour(p, out, name, size[2], true)); } catch (e) { bad.push(`${name}: ${e.message.split('\n').slice(0, 4).join(' ')}`); await p.screenshot({ path: `${out}/${name}-stopped.png` }); }
    bad.push(...errors.map(e => `${name} ${e}`));
    await x.close();
  }
  done({ bad, leaks: [...leaks], answers, bytes });
} else {
  const { p } = await open(b, url, SIZES.p390, false);
  if (what === 'pay') {
    const refused = {};
    for (const n of [...more.left, 'nonsense']) refused[n] = await ask(p, n, { ids: [1], quote: 1, key: 'x', value: 'x' });
    await p.click('nav [data-view=pack]'); await p.waitForSelector('[data-do=print]');
    await p.click('[data-do=print]'); await p.waitForSelector('.cmds .buy', { timeout: 9000 });
    await p.screenshot({ path: `${out}/p390-asking.png` });
    const text = await p.innerText('.cmds');
    const buy = [await ask(p, 'pack_do', { what: 'buy' }), await ask(p, 'pack_type', { text: 'pay for the labels' }), await p.evaluate(() => fetch('../do', { method: 'POST', body: 'buy' }).then(r => r.status))];
    await p.goto(url.replace(/app\/$/, '')); await p.waitForSelector('main li'); await p.waitForTimeout(400); await p.screenshot({ path: `${out}/p390-simple.png` });
    done({ refused, buy, text });
  } else if (what === 'both') {
    await p.click('nav [data-view=items]'); await p.click(`tr[data-i="${more.id}"] .c-partNo`); await p.fill('#f-place', 'Shelf 9'); await p.locator('#f-place').blur(); await p.waitForTimeout(700);
    done({ saved: await p.evaluate(id => invoke('items').then(l => l.find(i => i.id === id).place), more.id) });
  } else if (what === 'street') done({ streets: await p.evaluate(() => S.orders.filter(o => o.to.street1).length) });
  else if (what === 'stay') {
    console.log('here');
    const seen = (f, ms) => p.waitForFunction(f, null, { timeout: ms }).then(() => true, () => false);
    const lost = await seen(() => !!document.querySelector('#link'), 25000);
    await p.screenshot({ path: `${out}/p390-lost.png` });
    done({ lost, back: await seen(() => !document.querySelector('#link'), 45000) });
  }
}
await b.close();
