'use strict';
// Linking accounts by pasting. Every service writes its keys in its own way, so the app can tell whose key it is and
// which one, checks it, and says what is still missing. Nothing is kept before the service has said that it works.
const ACCOUNTS = {
  shopify: { name: 'Shopify', needs: { shop: 'shop name', id: 'Client ID', secret: 'Client secret' } },
  ebay: { name: 'eBay', needs: { id: 'App ID', secret: 'Cert ID', ru: 'RuName' } },
  amazon: { name: 'Amazon', needs: { id: 'Client ID', secret: 'Client secret', refresh: 'refresh token' }, more: { seller: 'Merchant Token' } },
  walmart: { name: 'Walmart', needs: { id: 'Client ID', secret: 'Client secret' } },
  wix: { name: 'Wix', needs: { key: 'API key', site: 'site ID' } },
  godaddy: { name: 'GoDaddy', needs: { key: 'access token', site: 'store ID' } },
  woo: { name: 'WordPress', needs: { url: 'website address', id: 'Consumer key', secret: 'Consumer secret' } },
  squarespace: { name: 'Squarespace', needs: { key: 'API key' } },
  bigcommerce: { name: 'BigCommerce', needs: { key: 'access token', site: 'API path' } },
  magento: { name: 'Magento', needs: { url: 'website address', key: 'access token' } },
  shippo: { name: 'Shippo', needs: { key: 'key' } },
  usps: { name: 'USPS', needs: { id: 'Consumer key', secret: 'Consumer secret' } },
  fish: { name: 'Fish Audio', needs: { key: 'key' } }, eleven: { name: 'ElevenLabs', needs: { key: 'key' } }, cartesia: { name: 'Cartesia', needs: { key: 'key' } },
  grok: { name: 'Grok', needs: { key: 'key' } }, openai: { name: 'ChatGPT', needs: { key: 'key' } }, gemini: { name: 'Gemini', needs: { key: 'key' } },
};
// What a key looks like, whose it is, and which one. More than one answer means that the app has to ask.
const SHAPES = [
  [/^shippo_(live|test)_\w+$/, 'shippo.key'],
  [/^shpss_\w+$/, 'shopify.secret'],
  [/^amzn1\.application-oa2-client\.\w+$/, 'amazon.id'], [/^amzn1\.oa2-cs\.v\d\.\w+$/, 'amazon.secret'], [/^Atzr\|\S+$/, 'amazon.refresh'],
  [/^\w+-\w+-PRD-[\da-f]+-[\da-f]+$/i, 'ebay.id'], [/^PRD-[\da-f]{6,}-[\da-f-]+$/i, 'ebay.secret'], [/^\w+-\w+-\w+-[a-z]{5,10}$/, 'ebay.ru'],
  [/^ck_[\da-f]{40}$/, 'woo.id'], [/^cs_[\da-f]{40}$/, 'woo.secret'], [/^IST\.[\w-]+\.[\w-]+\.[\w-]+$/, 'wix.key'],
  [/^[\da-f]{8}-[\da-f]{4}-[\da-f]{4}-[\da-f]{4}-[\da-f]{12}$/i, 'walmart.id', 'wix.site', 'godaddy.site'],
  [/^xai-[\w-]{20,}$/, 'grok.key'], [/^AIza[\w-]{30,}$/, 'gemini.key'], [/^sk_car_\w+$/, 'cartesia.key'], [/^sk_[\da-f]{32,}$/, 'eleven.key'], [/^sk-(?!ant)[\w-]{20,}$/, 'openai.key'],
  [/^[\da-f]{32}$/, 'fish.key', 'shopify.id', 'shopify.secret'],
  [/^A[A-Z\d]{11,14}$/, 'amazon.seller'],
  [/^[A-Za-z\d]{32,64}$/, 'usps.id', 'usps.secret'],
  [/^[\w-]{65,}$/, 'walmart.secret'],
];
// The words that sites put in front of a key.
const NAMED = [
  [/app id/i, 'ebay.id'], [/cert id/i, 'ebay.secret'], [/ru ?name/i, 'ebay.ru'], [/refresh token/i, 'amazon.refresh'], [/merchant token/i, 'amazon.seller'],
  [/consumer key/i, 'usps.id'], [/consumer secret/i, 'usps.secret'], [/site id/i, 'wix.site'], [/store id/i, 'godaddy.site'], [/client id/i, '.id'], [/client secret/i, '.secret'],
];
// Keys that look right and don't work here, with what to get in place of them.
const WRONG = [
  [/^\w+-\w+-SBX-|^SBX-/i, 'That eBay key is for tests, under Sandbox. Copy the one under Production.'],
  [/^shp(at|ca|pa)_/, 'That Shopify key is an access token. OpenShip needs the Client ID and Client secret of the app.'],
  [/^sk-ant/, 'OpenShip can’t use Claude keys yet. Grok, ChatGPT and Gemini work.'],
];

// Sorts what was pasted. `only` is the account that is being linked, when there is one.
// Gives back what is sure as {account: {field: value}}, what to ask about as [value, ...choices], and what is wrong.
function sortKeys(text, only = '', have = {}) {
  const got = {}, ask = [], no = [], put = (where, v) => { const [a, f] = where.split('.'); (got[a] ||= {})[f] = v; };
  const has = where => { const [a, f] = where.split('.'); return got[a]?.[f] || have[a]?.[f]; };
  let label = '';
  for (const line of text.split(/[\n\r]+/)) {
    if (/dev id/i.test(line)) continue;
    const words = line.split(/[\s"'<>,;]+/).filter(Boolean), named = NAMED.find(n => n[0].test(line))?.[1] || label;
    label = NAMED.find(n => n[0].test(line))?.[1] || '';
    for (const w of words) {
      const address = w.includes('ebay') && /[?&]code=/.test(w), shop = w.match(/([\w-]+)\.myshopify\.com/i)?.[1] || w.match(/admin\.shopify\.com\/store\/([\w-]+)/i)?.[1];
      const wix = w.match(/manage\.wix\.com\/dashboard\/([\da-f-]{36})/i)?.[1], wp = w.match(/^(https?:\/\/[^/]+(?:\/[\w-]+)*?)\/wp-(?:admin|json|login)/i)?.[1];
      if (wix) { put('wix.site', wix); continue; }
      if (wp) { put('woo.url', wp); continue; }
      if (address) { put('ebay.address', w); label = ''; continue; }
      if (shop) { put('shopify.shop', `${shop.toLowerCase()}.myshopify.com`); continue; }
      const v = w.replace(/^(client|consumer|app|cert|api|id|key|secret|token)\w*[:=]/i, '').replace(/^[:=(]+|[).:]+$/g, '');
      const bad = WRONG.find(x => x[0].test(v)); if (bad) { no.push(bad[1]); label = ''; continue; }
      let may = SHAPES.find(s => s[0].test(v))?.slice(1); if (!may) continue;
      if (only && may.some(m => m.startsWith(only + '.'))) may = may.filter(m => m.startsWith(only + '.'));
      if (named && may.some(m => m.endsWith(named))) may = may.filter(m => m.endsWith(named));
      // The same key once more stays where it is.
      const again = may.find(m => { const [a, f] = m.split('.'); return (got[a]?.[f] || have[a]?.[f]) === v; }); if (again) may = [again];
      // A pair from one place is copied with the first one first.
      if (may.length > 1 && may.every(m => m.split('.')[0] === may[0].split('.')[0])) may = [may.find(m => !has(m)) || may[0]];
      // Once a part of an account is in, the rest most likely belongs to it.
      if (may.length > 1) { const near = may.filter(m => { const a = m.split('.')[0]; return (got[a] || have[a]) && !has(m); }); if (near.length) may = [near[0]]; }
      label = '';
      if (may.length === 1) put(may[0], v); else if (!ask.some(a => a[0] === v)) ask.push([v, ...may]);
    }
  }
  return { got, ask, no: [...new Set(no)] };
}
const stillNeeds = (id, got) => Object.entries(ACCOUNTS[id].needs).filter(([f]) => !got[f]).map(x => x[1]);
const andList = a => a.length < 2 ? a.join('') : `${a.slice(0, -1).join(', ')} and ${a.at(-1)}`;
const partName = where => { const [a, f] = where.split('.'); const s = ACCOUNTS[a]; return `${s.name}${s.needs[f] === 'key' ? '' : `, ${s.needs[f] || s.more?.[f]}`}`; };
const isLinked = id => STORE[id] ? S.stores.some(s => s.id === id && s.linked) : id === 'shippo' ? S.postage !== 'none' : id === 'usps' ? S.carriers.some(c => c.id === id && c.linked) : false;

const linkCard = (id, d) => {
  const a = ACCOUNTS[id], got = d.got[id], miss = stillNeeds(id, got), s = d.how[id] || {};
  const state = s.ok ? ok(s.ok) : s.bad ? `<p class="bad sm">${esc(s.bad)}</p>` : s.busy ? '<p class="dim sm">Checking…</p>' : s.agree ? '<p class="sm">eBay is open in your browser. Press <b>Agree</b> there. If it stops on a page after that, copy its address and paste it here.</p>'
    : `<p class="sm">Still needs the ${andList(miss)}.</p>`;
  return `<li>${LOGOS_FOR(id)}<div><b>${a.name}</b>${state}</div>${s.ok || s.busy ? '' : s.bad ? `<button class="btn" data-linktry="${id}">Try again</button>` : miss.length && KEYS[id] ? `<button class="btn" data-linkhow="${id}">Where is it?</button>` : ''}</li>`;
};
const LOGOS_FOR = id => STORE[id] || CARRIERS[id] || id === 'shippo' ? logo(id, true) : `<span class="lg">${icon(['fish', 'eleven', 'cartesia'].includes(id) ? 'mic' : 'link')}</span>`;
D.linkall = d => `<h2>Link your accounts</h2><p class="dim" style="margin-top:4px">Copy a key on any site and paste it here, or copy the whole page. OpenShip sees what it’s for and checks it.</p>
  <div class="f"><label for="keys">Paste here</label><textarea id="keys" rows="2" autocomplete="off" spellcheck="false" placeholder="A key, some keys, or an address"></textarea></div>
  ${d.no.map(n => `<p class="warn" style="margin-top:10px">${esc(n)}</p>`).join('')}
  ${d.ask.map(([v, ...may], n) => `<div class="which"><p>What is the key that ends in <b>${esc(v.slice(-4))}</b> for?</p><div class="chips">${may.map(m => `<button class="btn" data-linkis="${n} ${m}">${partName(m)}</button>`).join('')}<button class="btn" data-linkis="${n} ">Leave it out</button></div></div>`).join('')}
  ${Object.keys(d.got).length ? `<ul class="links">${Object.keys(d.got).map(id => linkCard(id, d)).join('')}</ul>` : ''}
  <h3 class="how2">Where do I get a key?</h3><div class="chips">${['shopify', 'ebay', 'amazon', 'walmart', 'wix', 'godaddy', 'woo', 'squarespace', 'shippo', 'usps'].map(id => `<button class="btn" data-linkhow="${id}"${isLinked(id) ? ' disabled' : ''}>${ACCOUNTS[id].name}${isLinked(id) ? ', linked' : ''}</button>`).join('')}</div>
  <div class="acts"><button class="btn${Object.values(d.how).some(h => h.ok) ? ' go' : ''}" data-shut>${Object.values(d.how).some(h => h.ok) ? 'Done' : 'Close'}</button></div>`;

// Sends one account's keys to be checked. The app keeps them only when the service takes them.
async function linkOne(d, id) {
  const got = d.got[id], how = d.how[id] = { busy: true }; draw();
  try {
    if (id === 'ebay' && !got.address) { await invoke('ebay_begin', { id: got.id, secret: got.secret, ru: got.ru }); d.how[id] = { agree: true }; return; }
    if (id === 'ebay') await invoke('ebay_finish', { address: got.address });
    else if (STORE[id]) await invoke('store_link', { store: id, typed: got });
    else if (id === 'shippo') await invoke('postage_link', { key: got.key });
    else if (id === 'usps') await invoke('carrier_link', { carrier: id, typed: got });
    else if (['grok', 'openai', 'gemini'].includes(id)) S.helper = await invoke('helper_link', { kind: id, key: got.key, base: '' });
    else await invoke('voice_link', { service: id, key: got.key });
    await relink();
    d.how[id] = { ok: id === 'shippo' && S.postage === 'test' ? 'Linked, for practice labels' : 'Linked' };
    if (STORE[id]) A.sync();
  } catch (e) { d.how[id] = { bad: String(e) }; if (got.address) delete got.address; }
  finally { if (how !== d.how[id] || !how.busy) draw(); }
}
async function takeKeys(text) {
  const d = S.dialog, { got, ask, no } = sortKeys(text, '', d.got);
  d.ask.push(...ask); d.no = no.length || Object.keys(got).length || ask.length ? no : ['That doesn’t look like a key from any of these. Copy it again, without cutting it off.'];
  for (const [id, more] of Object.entries(got)) { d.got[id] = { ...d.got[id], ...more }; if (!d.how[id]?.agree) delete d.how[id]; }
  draw(); $('#keys')?.focus();
  await Promise.all(Object.keys(got).filter(id => id === 'ebay' && got.ebay.address || !stillNeeds(id, d.got[id]).length).map(id => linkOne(d, id)));
}
Object.assign(A, {
  async linkall() { S.dialog = { kind: 'linkall', got: {}, ask: [], no: [], how: {} }; await relink(); draw(); $('#keys').focus(); },
  linkhow(id) { const back = S.dialog.kind === 'linkall' ? S.dialog : null; A.connect(id); S.dialog.back = back; if (back?.got[id]) Object.assign(S.dialog.typed, back.got[id]); draw(); },
  linkback() { S.dialog = S.dialog.back; draw(); },
  linktry: id => linkOne(S.dialog, id),
  async linkis(v) { const d = S.dialog, [n, where] = v.split(' '), [key] = d.ask.splice(+n, 1)[0]; if (!where) return draw(); const [a, f] = where.split('.'); d.got[a] = { ...d.got[a], [f]: key }; delete d.how[a]; draw(); if (!stillNeeds(a, d.got[a]).length) await linkOne(d, a); },
});
document.addEventListener('paste', guard(async e => {
  const t = e.target, text = e.clipboardData?.getData('text') || '';
  if (S.dialog?.kind === 'linkall') { if (!text.trim()) return; e.preventDefault(); return takeKeys(text); }
  // In the window of one store a key goes to its own box, whichever box it is pasted in.
  if (S.dialog?.kind !== 'connect' || !t.dataset?.key || S.dialog.step === 2) return;
  const d = S.dialog, got = sortKeys(text, d.id, { [d.id]: d.typed }), mine = got.got[d.id];
  if (got.no.length) { e.preventDefault(); d.bad = got.no[0]; return draw(); }
  if (!mine || !Object.keys(mine).length) return;
  e.preventDefault(); Object.assign(d.typed, mine); d.bad = ''; draw();
  $([...document.querySelectorAll('#dlg [data-key]')].find(x => !x.value) ? `#${[...document.querySelectorAll('#dlg [data-key]')].find(x => !x.value).id}` : '#dlg .go').focus();
}));
// Typed or dropped in, it counts once the line is finished.
document.addEventListener('input', guard(async e => { const t = e.target; if (t.id === 'keys' && t.value.trim() && (t.value.endsWith('\n') || e.inputType === 'insertFromDrop')) { const v = t.value; t.value = ''; await takeKeys(v); } }));
