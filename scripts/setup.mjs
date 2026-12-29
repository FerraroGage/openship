// Photographs the installer's page in Chromium: every step, light and dark, and the animation moment by moment.
// Usage: NODE_MODULES=<folder with playwright-core and @sparticuz/chromium> node scripts/setup.mjs <pictures>
import fs from 'node:fs';
import http from 'node:http';
import { browse } from './look.mjs';
const top = new URL('..', import.meta.url).pathname, out = process.argv[2];
const KIND = { html: 'text/html', css: 'text/css', js: 'text/javascript', woff2: 'font/woff2' };
let bad = 0;
const wrong = (...a) => { bad++; console.log(...a); };
fs.mkdirSync(out, { recursive: true });
const server = http.createServer((q, r) => {
  const f = q.url === '/' ? 'index.html' : q.url.slice(1), p = f === 'font.woff2' ? `${top}ui/fonts/schibsted-grotesk.woff2` : `${top}installer/ui/${f}`;
  if (!fs.existsSync(p)) { r.writeHead(404); return r.end(); }
  r.writeHead(200, { 'content-type': KIND[f.split('.').pop()] });
  r.end(fs.readFileSync(p));
});
await new Promise(r => server.listen(0, r));
const b = await browse();
const FIRST = { show: 'start', version: '0.3.0', size: 142, folder: 'C:\\Users\\Pat\\AppData\\Local\\OpenShip', installed: null, old: false, desktop: true, menu: true, boot: false };

async function run(name, how, steps) {
  const x = await b.newContext({ viewport: { width: 760, height: 480 }, ...how }), p = await x.newPage();
  p.setDefaultTimeout(5000);
  p.on('pageerror', e => wrong('ERROR', name, e.message));
  p.on('console', m => m.type() === 'error' && !/favicon/.test(m.location().url) && wrong('ERROR', name, m.text()));
  await p.addInitScript(() => {
    window.said = [];
    window.ipc = { postMessage: m => said.push(m) };
    // The animation's clock stands still, and the pictures move it on.
    let clock = 0, waiting = [];
    window.requestAnimationFrame = f => waiting.push(f);
    performance.now = () => clock;
    window.on = ms => { for (let i = 0; i < ms / 10; i++) { clock += 10; const l = waiting; waiting = []; l.forEach(f => f(clock)); } };
  });
  await p.goto(`http://127.0.0.1:${server.address().port}/`);
  await p.evaluate(() => document.fonts.ready);
  await steps({
    p, show: o => p.evaluate(o => { show(o); }, o), go: ms => p.evaluate(ms => on(ms), ms), said: () => p.evaluate(() => said.map(s => JSON.parse(s))),
    async snap(s) {
      await p.waitForTimeout(450);
      const cut = await p.evaluate(() => [main.scrollHeight - main.clientHeight, main.scrollWidth - main.clientWidth]);
      if (cut.some(n => n > 0)) wrong('CUT OFF', name, s, cut);
      await p.screenshot({ path: `${out}/${name}-${s}.png` });
    },
  });
  await x.close();
}
for (const t of ['light', 'dark']) await run(t, { colorScheme: t }, async ({ p, show, go, snap, said }) => {
  await show(FIRST); await snap('1-start');
  await p.mouse.move(165, 250); await go(600); await snap('1-near');
  await p.click('#hit', { position: { x: 110, y: 120 } }); await go(260); await snap('1-hop'); await go(1800);
  await p.click('#more'); await snap('2-options');
  await p.mouse.move(700, 460); await go(900);
  await p.click('#go');
  const sent = (await said()).find(s => s.do === 'install');
  if (!sent || sent.folder !== FIRST.folder || !sent.desktop || sent.boot || sent.old) wrong('SENT', sent);
  await show({ show: 'bad', what: "Windows doesn't let you write to that folder. Pick one of your own, or keep the one that was there." }); await snap('2-bad');
  await show({ ...FIRST, installed: { version: '9.0.0', newer: true } }); await snap('3-newer');
  await show({ ...FIRST, installed: { version: '0.2.0', newer: false }, old: true }); await snap('3-update');
  await p.click('#more'); await snap('3-update-options');
  await show({ show: 'running' }); await snap('4-open'); await show({ show: 'stuck' }); await snap('4-stuck');
  await show({ show: 'work' }); await go(420); await show({ show: 'step', at: .03, doing: 'Unpacking OpenShip' });
  for (const i of [1, 2, 3, 4]) { await go(130); await snap(`5-drop${i}`); }
  for (const [i, at] of [.2, .4, .6, .75, .9].entries()) { await show({ show: 'step', at, doing: 'Unpacking OpenShip' }); await go(330); await snap(`5-part${i}`); await go(400); }
  await show({ show: 'done', desktop: true, menu: true, folder: FIRST.folder, note: '' });
  for (const i of [1, 2, 3, 4, 5, 6, 7, 8]) { await go(170); await snap(`6-close${i}`); }
  await go(2500); await snap('7-done');
  await show({ show: 'work' }); await go(600);
  await show({ show: 'failed', what: 'The setup stopped before it was finished (code 2).', todo: 'Check that no virus scanner holds it back, then try again. Your orders are not touched.' }); await go(1500); await snap('8-failed');
});
await run('still', { reducedMotion: 'reduce' }, async ({ show, snap }) => {
  await show(FIRST); await snap('1');
  await show({ show: 'work' }); await show({ show: 'step', at: .5, doing: 'Unpacking OpenShip' }); await snap('2');
  await show({ show: 'done', desktop: false, menu: false, folder: FIRST.folder }); await snap('3');
});
await b.close();
server.close();
console.log(bad ? `${bad} things are wrong` : 'ok   the installer page');
process.exit(bad ? 1 : 0);
