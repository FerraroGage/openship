// Opens the screens in Chromium at the sizes of phones, tablets and a computer, goes through all of them, takes
// pictures, and names whatever is cut off, too small to press or too small to type in.
// Usage: NODE_MODULES=<folder with playwright-core and @sparticuz/chromium> node scripts/look.mjs <address> <pictures> [only these sizes]
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import fs from 'node:fs';
const need = createRequire(`${process.env.NODE_MODULES}/x.js`);
const get = async n => { const m = await import(pathToFileURL(need.resolve(n))); return m.default?.chromium ? m.default : m.default && !m.chromium ? m.default : m; };
const { chromium } = await get('playwright-core'), chrome = await get('@sparticuz/chromium');
export const browse = () => chromium.launch({ args: [...chrome.args.filter(a => !/single-process|no-zygote/.test(a)), '--no-proxy-server'], executablePath: process.env.CHROMIUM || undefined, headless: true }).catch(async () => chromium.launch({ args: [...chrome.args, '--no-proxy-server'], executablePath: await chrome.executablePath(), headless: true }));
const ICON = fs.readFileSync(new URL('../ui/icons/180.png', import.meta.url));
export const SIZES = { p390: [390, 844, true], p360: [360, 740, true], tablet: [820, 1100, true], wide: [1280, 800, false] };

// Runs in the page.
export const wrong = touch => {
  const out = [], w = innerWidth, seen = e => { const s = getComputedStyle(e), r = e.getBoundingClientRect(); return r.width && r.height && s.visibility !== 'hidden' && s.display !== 'none' && +s.opacity > 0; };
  const name = e => `${e.tagName.toLowerCase()}${e.id ? '#' + e.id : ''}${typeof e.className === 'string' && e.className ? '.' + e.className.trim().split(/\s+/).join('.') : ''} “${(e.innerText || e.value || e.getAttribute('aria-label') || '').trim().slice(0, 40)}”`;
  const slides = e => { for (let p = e; p && p !== document.body; p = p.parentElement) if (['auto', 'scroll'].includes(getComputedStyle(p).overflowX) && p.scrollWidth > p.clientWidth + 1 && p.id !== 'main') return true; };
  if (document.scrollingElement.scrollWidth > w + 1) out.push(`the page is ${document.scrollingElement.scrollWidth} wide`);
  const m = document.querySelector('#main');
  if (m && m.scrollWidth > m.clientWidth + 1) out.push(`main is ${m.scrollWidth} wide in ${m.clientWidth}`);
  for (const e of document.querySelectorAll('#app *,#dlg *,#strip *,#toast *')) {
    if (!seen(e) || e.closest('.gone') || e.closest('svg') && e.tagName !== 'svg') continue;
    const r = e.getBoundingClientRect();
    if ((r.right > w + 1 || r.left < -1) && !slides(e) && !e.closest('.gone')) out.push(`off the screen: ${name(e)} ${Math.round(r.left)} to ${Math.round(r.right)}`);
    if (e.children.length === 0 && e.scrollWidth > e.clientWidth + 2 && e.clientWidth && !['INPUT', 'SELECT', 'TEXTAREA', 'OPTION'].includes(e.tagName) && getComputedStyle(e).overflowX !== 'visible' && getComputedStyle(e).textOverflow !== 'ellipsis') out.push(`cut off: ${name(e)}`);
    if (!touch) continue;
    if (e.matches('input[type=search]') && r.width < 100) out.push(`only ${Math.round(r.width)} wide: ${name(e)}`);
    if (e.matches('button,a,select,input:not([type=checkbox],[type=radio],[type=range],[type=color])') && r.height < 43.5 && !e.closest('p,td.c-name') && !e.matches('.nm')) out.push(`only ${Math.round(r.height)} high: ${name(e)}`);
    if (e.matches('input:not([type=checkbox],[type=radio],[type=range],[type=color]),select,textarea') && parseFloat(getComputedStyle(e).fontSize) < 16) out.push(`letters of ${getComputedStyle(e).fontSize}: ${name(e)}`);
  }
  return [...new Set(out)].slice(0, 12);
};

export async function tour(p, out, tag, touch, far) {
  const bad = [], nap = ms => p.waitForTimeout(ms), pic = async (n, full) => {
    await nap(120);
    if (full) {
      // The page scrolls inside itself, so the window is made as tall as what is in it.
      const v = p.viewportSize(), h = await p.evaluate(() => { const m = document.querySelector('#main'); return innerHeight + Math.max(0, m.scrollHeight - m.clientHeight); });
      await p.evaluate(() => { document.querySelector('#main').scrollTop = 0; });
      await p.setViewportSize({ width: v.width, height: Math.min(h, 5000) }); await nap(60);
      await p.screenshot({ path: `${out}/${tag}-${n}-full.png` });
      await p.setViewportSize(v); await nap(40);
    } else await p.screenshot({ path: `${out}/${tag}-${n}.png` });
    for (const w of await p.evaluate(wrong, touch)) bad.push(`${tag} ${n}: ${w}`);
  };
  const click = async q => { await p.locator(q).first().click({ timeout: 5000 }); await nap(120); };
  const small = await p.evaluate(() => SMALL.matches), view = async v => { const far_ = small && !['home', 'orders', 'pack', 'items'].includes(v); if (far_) await click('nav [data-view=more]'); await click(far_ ? `#main [data-view=${v}]` : `nav [data-view=${v}]`); };
  await view('home'); await pic('home'); if (small) await pic('home', true);
  await view('orders'); await pic('orders'); const shape = async k => { if (small) { await click('[data-ordermenu=""]'); await nap(120); } await click(`${small ? '#dlg' : '.head'} [data-orderview="${k}"]`); };
  await shape('full'); await pic('orders-medium'); await shape('most'); await pic('orders-most'); await shape(''); await click('[data-ordermenu=""]'); await pic('orders-menu'); await click('#dlg [data-shut]');
  if (!small) { await click('[data-columns]'); await pic('columns'); await click('#dlg [data-shut]'); }
  // The other pages with a list and what opens from it.
  await view('shipments'); await pic('shipments'); await click('.lines tr[data-o]'); await pic('shipment', small); if (small) await click('[data-goback]');
  // The USPS form and the pickup are only done on the PC.
  if (far) { if (await p.locator('[data-endday]').count()) bad.push(`${tag}: “End of the day” shows over the link`); } else { await click('[data-endday=""]'); await pic('endday'); await click('#dlg [data-shut]'); }
  await view('returns'); await pic('returns'); await click('[data-startback]'); await pic('return-new'); await click('#dlg [data-shut]');
  await view('buyers'); await pic('buyers'); await click('.lines [data-buyrow]'); await pic('buyer'); if (small) await click('[data-goback]');
  await view('orders');
  if (await p.locator('[data-handnew]').count()) { await click('[data-handnew]'); await pic('hand'); await p.fill('#handq', 'belt'); await click('#handrows button'); await pic('hand-part'); await click('#dlg .acts [data-shut]'); } await click('[data-sift]'); await pic('orders-filter'); await click('[data-sift]');
  await p.evaluate(() => { document.querySelector('#main').scrollTop = 600; });
  await click('tr[data-o] td.wh'); await pic('order'); if (small) await pic('order', true);
  if (small) { await p.goBack(); await nap(200); if (await p.evaluate(() => S.order || S.view !== 'orders')) bad.push(`${tag}: Back from an order didn't lead to the list`); } else await click('.side [data-none]');
  await click('.ords [data-pick]'); await p.locator('.ords [data-pick]').nth(2).click(); await pic('picking');
  if (small) { await click('[data-peek]'); await pic('picked'); await click('[data-goback]'); await click('.pickbar [data-none]'); } else await click('.side [data-none]');
  await view('items'); await pic('items'); await click('.parts tr[data-i] .c-partNo'); await pic('item'); if (small) await pic('item', true);
  await click('#side [data-big]'); await pic('part'); if (small) await pic('part', true);
  await click('[data-leave]'); if (small) await click('[data-goback]');
  await click('.head [data-new]'); await pic('new'); await click('[data-more-numbers]'); await click('[data-cancel]');
  if (!far) { await click('.head [data-new]'); await p.fill('#f-name', 'Dryer belt'); await click('#save'); await nap(200); if (await p.evaluate(() => S.adding || !S.items.some(i => i.name === 'Dryer belt'))) bad.push(`${tag}: Save didn't save the part and close`); await p.evaluate(() => S.toast?.undo?.()); await p.evaluate(() => A.close?.()); }
  await click('[data-view=places]'); await pic('places'); await p.locator('.tree [data-place]').nth(2).click(); await pic('place'); await click('[data-rename]'); await pic('rename'); await click('#dlg [data-shut]'); if (small) await click('[data-goback]');
  await click('.tabs [data-view=reorder]'); await pic('reorder');
  for (const v of ['arrive', 'count']) { await click(`.tabs [data-view=${v}]`); await pic(`${v}-empty`); await p.evaluate(() => { for (const i of S.items.slice(0, 3)) shelfScan(i.partNo || i.no); shelfScan('9988776655'); }); await pic(v, small); await click('[data-lostdrop]'); await click('[data-shelfclear]'); }
  if (!far) { await p.evaluate(() => A.kit(S.items[0].id)); await p.fill('#kitq', await p.evaluate(() => S.items[1].partNo)); await click('[data-kitadd]'); await pic('kit'); await click('#dlg [data-shut]'); }
  await click('.head [data-view=items]'); await click('.parts tr[data-i] .c-partNo');
  if (await p.locator('[data-sell]').count()) await click('[data-sell]'); else { if (small) await click('[data-goback]'); await click('[data-view=ebay]'); }
  await pic('ebay'); await click('[data-unsell]');
  if (small) { await click('nav [data-view=more]'); await pic('more'); }
  // An email with its answer and its order, the other two lists, and a replacement.
  if (await p.locator('nav [data-view=inbox]').count() && await p.evaluate(() => S.inbox?.on || seeInbox().then(() => S.inbox.on))) {
    await view('inbox'); await pic('inbox'); await click('[data-chat]'); await pic('inbox-email', small); if (small) await click('[data-goback]');
    for (const [n, t] of [['rest', 'Everything else'], ['news', 'Your emails']]) { await p.locator('.tabs button', { hasText: t }).first().click(); await nap(200); await pic(`inbox-${n}`, small); }
  }
  const gone = await p.evaluate(() => S.orders.find(o => mayResend(o) && o.lines.length > 1)?.id);
  if (gone) { await p.evaluate(id => A.resend(id), gone); await pic('resend'); await click('[data-againwhy=lost]'); await click('[data-againmove]'); await pic('resend-where'); await click('#dlg [data-shut]'); }
  await view('reports'); await pic('reports'); if (small) await pic('reports', true);
  await view('stores'); await pic('stores');
  await view('set'); await pic('settings'); if (small) await pic('settings', true);
  // Each page of it.
  for (const n of await p.evaluate(() => GROUPS.map((g, n) => hasPart(g) ? n : -1).filter(n => n >= 0))) { if (small && await p.locator('#sq').count() === 0) await click('[data-goback]'); await click(`[data-part="${n}"]`); if (await p.locator('.fold:not(.open)').count()) { await pic(`settings-${n}-shut`); await p.evaluate(() => document.querySelectorAll('.fold:not(.open)>.foldh').forEach(b => b.click())); await nap(300); } await pic(`settings-${n}`, true); }
  if (small && await p.locator('#sq').count() === 0) await click('[data-goback]'); await click(`[data-part="${await p.evaluate(() => GROUPS.indexOf('Look'))}"]`);
  await click('[data-scheme="own"]'); await p.locator('#hue-dark1').scrollIntoViewIfNeeded(); await pic('scheme'); await click('[data-scheme=""]');
  await view('pack'); await pic('ready');
  if (!await p.locator('[data-packthese]').count()) return bad;
  await click('[data-packthese]'); await p.waitForSelector('.now'); await pic('pack'); if (small) await pic('pack', true);
  for (const k of await p.evaluate(() => LOOKS_.map(l => l[0]).filter(Boolean))) { await p.evaluate(k => A.packlook(k), k); await nap(80); await pic(`pack-${k}`, small); }
  await p.evaluate(() => A.packlook('')); await click('.packhead [data-packset]'); await pic('packchange', small); await click('#change [data-packset]'); await click('[data-boxfor]'); await pic('box'); await click('#dlg [data-shut]');
  await click('[data-do=print]'); await nap(2200); await pic('printed'); if (await p.locator('#paper').count()) await click('#paper');
  await click('[data-do=next]'); await nap(300); if (await p.evaluate(() => S.pack.run.at === 0)) await click('[data-do=next]'); await nap(300); await pic('next');
  if (await p.evaluate(() => S.pack.run.at !== 1)) bad.push(`${tag}: Next didn't lead to the next group`);
  // Back opens it again, so the list is whole for the next size.
  await click('[data-do=back]'); await nap(300);
  if (await p.evaluate(() => S.pack.run.at !== 0 || S.pack.run.stops[0].done)) bad.push(`${tag}: Back didn't open the group again`);
  await click('[data-endpack]');
  return bad;
}

export async function open(b, address, [width, height, touch], dark, first, then) {
  const x = await b.newContext({ viewport: { width, height }, hasTouch: touch, isMobile: touch, deviceScaleFactor: touch ? 2 : 1, colorScheme: dark ? 'dark' : 'light', ...(touch ? { userAgent: 'Mozilla/5.0 (Linux; Android 14; Pixel 6) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Mobile Safari/537.36' } : {}) });
  // The stores' icons come from the internet, which a test shouldn't need.
  await x.route(/^https:\/\/www\.(shopify|ebay|walmart|amazon)\.com\//, r => r.fulfill({ body: ICON, contentType: 'image/png' }));
  const p = await x.newPage(), errors = [];
  p.setDefaultTimeout(8000);
  p.on('pageerror', e => errors.push(`error: ${e.message}`)); p.on('console', m => { if (m.type() === 'error') errors.push(`console: ${m.text()}`); });
  await first?.(p);
  await p.goto(then || address); await p.waitForSelector('nav [data-view=home],#setup h1'); await p.waitForTimeout(400);
  return { x, p, errors };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [address, out, only] = process.argv.slice(2);
  fs.mkdirSync(out, { recursive: true });
  const b = await browse(); let n = 0;
  for (const [tag, size] of Object.entries(SIZES)) for (const dark of [false, true]) {
    if (only && !`${tag}${dark ? '-dark' : ''}`.match(only)) continue;
    const { x, p, errors } = await open(b, address, size, dark);
    let bad;
    try { bad = await tour(p, out, `${tag}${dark ? '-dark' : ''}`, size[2]); } catch (e) { bad = [`${tag}: ${e.message.split('\n').slice(0, 4).join(' ')}`]; await p.screenshot({ path: `${out}/${tag}-stopped.png` }); }
    for (const w of [...bad, ...errors]) { n++; console.log('FAIL', w); }
    console.log('done', tag, dark ? 'dark' : 'light');
    await x.close();
  }
  await b.close();
  console.log(n ? `${n} things to look at` : 'ALL GOOD');
  process.exit(n ? 1 : 0);
}
