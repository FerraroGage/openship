// The phone's side of scripts/alone.py: a shop that runs on the phone itself. Android's part (Phone in Main.java) is
// pretended here. Prints what it found as one line of JSON.
import fs from 'node:fs';
import { browse, open, SIZES, wrong } from './look.mjs';
const [what, url, out, more] = process.argv.slice(2), done = v => console.log(JSON.stringify(v)), found = { errors: [], cut: [] };
const b = await browse();
const { p, errors } = await open(b, url, SIZES.p390, process.env.DARK === '1', async p => {
  p.on('response', r => { if (r.status() >= 400) found.errors.push(`${r.status()} ${r.url().split('/').slice(4).join('/')}`); });
  // The phone's voice takes a moment for each sentence, and hears what the test puts in `ears`.
  await p.addInitScript(() => {
    const did = window.did = { said: [], kept: [], printed: [], opened: [], moved: '' }; window.ears = [];
    let at = 0, hears = false;
    setInterval(() => { if (hears && window.ears.length) { hears = false; const w = window.ears.shift(); ownTalk({ level: .6 }); ownTalk({ heard: w }); } }, 60);
    window.Phone = {
      ownMic: () => setTimeout(() => ownTalk({ mic: true, why: '' })), ownSay: (t, speed) => { hears = false; did.said.push([t, speed]); const n = ++at; setTimeout(() => n === at && ownTalk({ said: true }), 250); },
      ownHear: () => { hears = true; }, ownHush: () => { hears = false; at++; }, hush: () => { hears = false; at++; }, ownPrint: n => did.printed.push(n), ownKeep: n => did.kept.push(n), ownOpen: u => did.opened.push(u), ownVoices() {},
      ownMoved: u => { did.moved = u; }, home() {}, eyeOn() {}, eyeOff() {}, eyeLight() {}, eyeZoom() {}, buzz() {},
    };
  });
});
const nap = ms => p.waitForTimeout(ms), pic = async n => { await nap(200); await p.screenshot({ path: `${out}/${n}.png` }); found.cut.push(...(await p.evaluate(wrong, true)).map(x => `${n}: ${x}`)); };
const till = (f, a, ms = 12000) => p.waitForFunction(f, a, { timeout: ms }).then(() => true, () => { found.errors.push(`waited for ${f}`); return false; });
const view = async v => { await p.evaluate(v => A.view(v), v); await nap(250); }, set = async n => { await view('set'); await p.evaluate(n => A.setpart(n), n); };
try {
  if (what === 'shop') {
    await till(() => document.querySelector('#setup')); await nap(1700); await pic('1-setup');
    await p.fill('#fr-name', 'Garage Parts'); await p.locator('#fr-name').blur();
    await p.click('[data-onstep="1"]'); await pic('2-colors'); await p.click('[data-onstep="1"]');
    await till(() => document.querySelector('#benchbox')); await p.evaluate(() => ears.push(['paint labels', 'print labels'])); await till(() => document.querySelector('#benchbox .yes')); await pic('3-voice');
    await p.click('[data-onstep="1"]'); await pic('4-address'); await p.click('[data-onstep="1"]'); await nap(300); await pic('5-start');
    found.steps = await p.innerText('#setup .count'); await p.click('[data-allset=""]:not(.go)'); await pic('6-home');
    // Pages that a PC has more on
    await view('more'); await pic('7-more');
    for (const n of await p.evaluate(() => GROUPS)) { await set(n); await pic(`set-${n.toLowerCase().replace(/ /g, '-')}`); }
    found.groups = await p.evaluate(() => GROUPS.length); found.pc = await p.evaluate(() => GROUPS.map((g, n) => { A.part(n); return document.querySelector('#main').innerText; }).join(' ').match(/this (PC|computer)|monitor/gi) || []);
    // A spreadsheet, picked on the phone
    await view('items'); fs.writeFileSync(`${out}/parts.csv`, 'Name,Part #,Quantity,Location\nWasher belt,WB-100,7,Aisle 4\nDryer fuse,DF-200,12,Aisle 5\n');
    const [chooser] = await Promise.all([p.waitForEvent('filechooser'), p.evaluate(() => { document.body.insertAdjacentHTML('beforeend', '<button id="tryit" style="position:fixed;top:0;left:0;z-index:99">x</button>'); document.querySelector('#tryit').onclick = () => A.import(); }).then(() => p.click('#tryit'))]);
    await p.evaluate(() => document.querySelector('#tryit').remove());
    await chooser.setFiles(`${out}/parts.csv`); await till(() => S.dialog?.kind === 'import'); await pic('8-import');
    await p.click('[data-doimport]').catch(() => {}); await till(() => S.items.length === 2); found.items = await p.evaluate(() => S.items.map(i => [i.partNo, i.count, i.place]).sort());
    await p.evaluate(() => A.shut?.()); await pic('9-items');
    // What the app makes is handed to the phone
    await p.evaluate(() => A.export()); await till(() => did.kept.length); found.kept = await p.evaluate(() => did.kept);
    found.file = await p.evaluate(n => fetch(`file/${encodeURIComponent(n)}`).then(r => r.text()).then(t => t.includes('WB-100')), found.kept[0]);
    // A store, its orders, and packing with the voice
    await p.evaluate(() => invoke('store_link', { store: 'shopify', typed: { shop: 'my-shop', id: 'i', secret: 's' } }).then(relink).then(() => A.sync())); await p.evaluate(async () => { for (let n = 0; n < 60 && S.orders.length < 3; n++) { await getOrders(); await new Promise(r => setTimeout(r, 400)); } });
    await view('orders'); await pic('10-orders');
    await p.evaluate(() => invoke('postage_link', { key: 'shippo_live_standin' }).then(relink));
    await view('pack'); await pic('11-pack'); await p.click('[data-packthese=all]').catch(e => found.errors.push(String(e).slice(0, 200)));
    await till(() => S.pack?.run && did.said.length); await till(() => S.pack.listening); await pic('12-packing'); found.said = await p.evaluate(() => did.said.slice(-1)[0]);
    const at = () => p.evaluate(() => S.pack.run.at); const was = await at(); await p.evaluate(() => ears.push(['skip this one'])); await till(w => S.pack.run.at !== w, was); found.moved = [was, await at()];
    await p.evaluate(() => ears.push(['how many are left'])); await till(() => /left/.test(did.said.slice(-1)[0][0])); found.left = await p.evaluate(() => did.said.slice(-1)[0][0]);
    await p.evaluate(() => ears.push(['and pause', 'pause'])); await till(() => S.pack.run.mode === 'paused'); await p.evaluate(() => ears.push(['and pause'])); await till(() => S.pack.run.mode !== 'paused');
    await p.evaluate(() => invoke('slips', { ids: S.orders.slice(0, 1).map(o => o.id) })); await till(() => did.printed.length); found.printed = await p.evaluate(() => did.printed);
    await p.evaluate(() => A.endpack()); await till(() => !S.pack.run && !S.pack.voice);
    found.orders = await p.evaluate(() => S.orders.length);
    // Eyes for the PC's code only take that one
    await p.evaluate(() => A.move()); await pic('13-move'); await p.click('[data-movescan]'); await p.evaluate(() => phoneCode('045901893924')); await nap(200); await pic('14-scan'); found.other = await p.innerText('.eyecard b'); await p.evaluate(() => A.eyeshut());
  } else if (what === 'move') {
    await till(() => S.orders.length > 2); await p.evaluate(() => A.move()); await p.click('[data-movescan]');
    await p.evaluate(c => { phoneCode(c); }, more); await nap(120); await pic('15-moving');
    await till(() => did.moved || S.dialog?.bad || S.moving?.ask, null, 30000); await pic('16-moved');
    if (await p.evaluate(() => !!S.moving?.ask)) { console.log('asks'); await till(() => did.moved || S.dialog?.bad, null, 30000); }
    Object.assign(found, await p.evaluate(() => ({ to: did.moved, bad: S.dialog?.bad || '', rests: !!document.querySelector('#moved') }))); await pic('17-after');
  }
} catch (e) { found.errors.push(String(e).slice(0, 400)); await p.screenshot({ path: `${out}/stopped.png` }); }
found.errors.push(...errors); done(found); await b.close();
