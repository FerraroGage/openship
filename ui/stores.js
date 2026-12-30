'use strict';
// Stores, postage and the helper. Settings are in settings.js.
const KEYS = {
  shopify: { what: 'Orders come in, and tracking numbers go back.', fields: [['shop', 'Shop name', 'my-shop.myshopify.com'], ['id', 'Client ID'], ['secret', 'Client secret']],
    steps: ['Open Shopify’s Dev Dashboard, signed in as the owner of the shop. <button class="link" data-page="shopify">Open it</button>', 'Press <b>Create app</b>, and give it any name.', 'Add these access scopes, then press <b>Release</b>:<br><code>read_orders, read_merchant_managed_fulfillment_orders, write_merchant_managed_fulfillment_orders, read_products, read_inventory, write_inventory, read_locations, write_products, read_publications, write_publications, read_customers</code> <button class="link" data-copyscopes>Copy them</button>', 'Press <b>Install app</b> and pick your shop.', 'Open <b>Settings</b> in the app and copy the two keys here.'] },
  walmart: { what: 'Orders come in, and tracking numbers go back.', fields: [['id', 'Client ID'], ['secret', 'Client secret']],
    steps: ['You need a seller account that Walmart has approved.', 'Open Walmart’s Developer Portal and sign in with it. <button class="link" data-page="walmart">Open it</button>', 'Copy the Client ID and Client secret of your own key, the one with the lock.'] },
  amazon: { what: 'Orders come in, and tracking numbers go back.', fields: [['id', 'Client ID'], ['secret', 'Client secret'], ['refresh', 'Refresh token'], ['seller', 'Merchant Token', 'Only for stock counts']],
    steps: ['Amazon has to approve this first, and that can take a while. Until then, use <b>Open a file from a store</b> with your unshipped orders report.', 'You need a Professional selling plan. In Seller Central, open <b>Apps and Services</b>, then <b>Develop Apps</b>. <button class="link" data-page="amazon">Open it</button>', 'Register as a private developer. Ask for the roles for orders, for shipping to customers, and Product Listing for stock counts.', 'Once approved, press <b>Add new app client</b>, then <b>Authorize</b> it for your own shop to get the refresh token.', 'Copy all three here. For stock counts, add the Merchant Token from <b>Account Info</b>.'] },
  ebay: { what: 'Orders come in, tracking numbers go back, and drafts go out.', fields: [['id', 'App ID'], ['secret', 'Cert ID'], ['ru', 'RuName']],
    steps: ['Open eBay’s developer page, signed in as the seller. <button class="link" data-page="keys">Open it</button>', 'Under <b>Production</b>, make a keyset and copy the App ID and Cert ID.', 'Under <b>User Tokens</b>, add a redirect URL. Give it this address for “accepted”, and copy the RuName: <code>https://ferrarogage.github.io/openship/signed-in.html</code> <button class="link" data-copyback>Copy it</button> <button class="link" data-page="help">Show me how</button>'] },
};
KEYS.etsy = { what: 'Orders come in, and tracking numbers go back.', fields: [['id', 'Keystring'], ['secret', 'Shared secret']],
  steps: ['Open Etsy’s page for apps, signed in as the owner of the shop, and make one for your own shop. <button class="link" data-page="etsy">Open it</button>', 'Give it this callback URL, letter for letter: <code>https://ferrarogage.github.io/openship/signed-in.html</code> <button class="link" data-copyback>Copy it</button>', 'Copy the <b>Keystring</b> and the <b>Shared secret</b> here.'] };
KEYS.usps = { what: 'Shows USPS’s own prices next to the others, and follows parcels sent with your own USPS account. It sells no labels here.', fields: [['id', 'Consumer key'], ['secret', 'Consumer secret']],
  steps: ['Make a USPS Business Account, or sign in to yours, in the USPS Business Portal. <button class="link" data-page="usps">Show me how</button>', 'Open <b>My Apps</b>, add an app, and accept its terms.', 'Open the app, and copy the Consumer Key and Consumer Secret under <b>Credentials</b> here.', 'USPS only shows parcels that were sent with your own USPS account. Labels from Shippo are followed through Shippo. <button class="link" data-page="shipping">Read more</button>'] };
// A company's own website. Each kind is a store of its own, and the Stores page shows only the ones that are linked.
const BACK = 'Orders come in, and tracking numbers go back.';
Object.assign(KEYS, {
  wix: { what: BACK, fields: [['key', 'API key'], ['site', 'Site ID', 'Or the address of your dashboard']],
    steps: ['Open Wix’s API keys, signed in as the owner of the site. <button class="link" data-page="wix">Open it</button>', 'Press <b>Generate API Key</b>. Give it your site, and the permissions for <b>Wix Stores</b>, <b>Wix eCommerce</b> and <b>Wix Media</b>. Copy the key.', 'Open your site’s dashboard and copy its address from the top of the browser. The site ID is in it. <button class="link" data-page="wixsites">Open your sites</button>'] },
  godaddy: { what: BACK, fields: [['key', 'Access token'], ['site', 'Store ID']],
    steps: ['Your store has to use GoDaddy Payments. If your site is WordPress at GoDaddy, link it as <button class="link" data-connect="woo">WordPress</button>.', 'Make a personal access token with the scopes <b>commerce.order:read</b> and <b>commerce.order:update</b>, and copy it. <button class="link" data-page="godaddy">Open it</button>', 'Copy the ID of your store, under <b>Your stores</b>. <button class="link" data-page="godaddystore">Open it</button>'] },
  woo: { what: BACK, fields: [['url', 'Website address', 'myshop.com'], ['id', 'Consumer key', 'ck_…'], ['secret', 'Consumer secret', 'cs_…']],
    steps: ['Sign in to WordPress as an administrator.', 'Open <b>WooCommerce</b>, <b>Settings</b>, <b>Advanced</b>, then <b>REST API</b>, and press <b>Add key</b>.', 'Pick <b>Read/Write</b>, press <b>Generate API key</b>, and copy both parts. WordPress shows them only once.'] },
  squarespace: { what: BACK, fields: [['key', 'API key']],
    steps: ['Squarespace gives keys only with its Commerce Advanced plan.', 'In your site, open <b>Settings</b>, <b>Advanced</b>, then <b>Developer API Keys</b>, and press <b>Generate Key</b>.', 'Give it <b>Orders</b>, <b>Inventory</b> and <b>Products</b>, all with <b>Read and Write</b>, and copy the key.'] },
  bigcommerce: { what: BACK, fields: [['key', 'Access token'], ['site', 'API path', 'https://api.bigcommerce.com/stores/…']],
    steps: ['Sign in to BigCommerce as the owner of the store.', 'Open <b>Settings</b>, then <b>Store-level API accounts</b>, and press <b>Create API account</b>. Pick a V2/V3 token.', 'Set <b>Orders</b> and <b>Products</b> to <b>modify</b>, and <b>Store Inventory</b> to <b>read-only</b>. Press <b>Save</b>, and copy the token and the API path here. They’re shown only once.'] },
  magento: { what: BACK, fields: [['url', 'Website address', 'myshop.com'], ['key', 'Access token']],
    steps: ['This is for Magento 2 and Adobe Commerce. Sign in to its admin page.', 'Open <b>System</b>, then <b>Integrations</b>, and add one. Under <b>API</b>, tick <b>Sales</b>, <b>Catalog</b> and <b>Stores</b>, <b>Inventory</b>.', 'Save it, press <b>Activate</b>, and copy the <b>Access Token</b> here.', 'Since version 2.4.4 that also needs a switch. Under <b>Stores</b>, <b>Configuration</b>, <b>Services</b>, <b>OAuth</b>, allow access tokens to be used on their own.'] },
  site: { what: BACK, fields: [['url', 'Address', 'https://myshop.com/shipstation'], ['id', 'Name'], ['secret', 'Password']],
    steps: ['Look in your cart’s plugins for one that links to <b>ShipStation</b>, and switch it on. OpenShip reads the same list of orders.', 'Copy the address, name and password that it shows, or make them up there.', 'No such plugin, or a site that was made for you? Send this page to whoever made it. <button class="link" data-page="website">Open it</button>'] },
});
const SITES = ['wix', 'godaddy', 'woo', 'squarespace', 'bigcommerce', 'magento', 'site'];
const SITENAME = { woo: 'WordPress', shopify: 'Shopify', site: 'Something else' };
D.website = d => `<h2>Connect your website</h2><p class="dim" style="margin-top:4px">Type its address, and OpenShip finds out what it’s made with.</p>
  <form id="siteis" class="f"><label for="k-url">Website address</label><div class="split"><input id="k-url" data-key="url" value="${esc(d.typed.url || '')}" placeholder="myshop.com" inputmode="url" autocomplete="off" autocapitalize="off" spellcheck="false"><button class="btn go"${d.busy ? ' disabled' : ''}>${d.busy ? 'Looking…' : 'Find out'}</button></div></form>
  ${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}
  <h3 class="how2">Or pick it yourself</h3><div class="sitepick">${[...SITES.slice(0, 4), 'shopify', 'bigcommerce', 'magento', 'site'].map(id => `<button class="btn" data-siteis="${id}">${logo(id)}${SITENAME[id] || STORE[id]}</button>`).join('')}</div>
  <div class="acts"><button class="btn" data-shut>Cancel</button></div>`;
const POSTS = { none: 'Buys and prints shipping labels. Shippo is free for your first 30 labels a month, and you only pay the postage.', test: 'A test key is in. Labels are for practice and cost nothing.', live: 'Ready to buy postage.' };
const HELPERS = { grok: 'Grok', openai: 'ChatGPT', gemini: 'Gemini', ...(ALONE ? {} : { local: 'A model on this computer' }) };
const ok = t => `<span class="done"><span class="sayi">${icon('check')}${t}</span></span>`;

V.stores = () => {
  if (mockup() && !window.SAMPLE) return `<div class="page"><div class="head"><h1>Stores</h1></div><div class="accs">${mockupPanel()}<p class="dim sm" style="padding:0 4px">Your own stores stay connected, and their orders are back when you turn Mockup mode off.</p></div></div>`;
  const count = id => { const k = S.orders.filter(o => o.store === id).length; return k ? `, ${many(k, 'order')} here` : ''; };
  return `<div class="page"><div class="head"><h1>Stores</h1><span class="grow"></span><button class="btn filebtn" data-ordersfile aria-label="Open a file from a store">${icon('file')}<span>Open a file from a store</span></button><button class="btn go" data-linkall>Link accounts</button></div><div class="accs">
    ${S.stores.filter(s => s.linked || !SITES.includes(s.id)).sort((a, b) => b.linked - a.linked).map(s => `<section class="panel acc">${logo(s.id, true)}<div><h2>${s.name}</h2>${s.linked ? ok(`Connected${count(s.id)}`) + stockSays(s.id) : `<p class="dim">${KEYS[s.id].what}</p>`}</div>${s.linked ? `<span class="two">${ABLE.includes(s.id) ? `<button class="btn" data-frontmany="${s.id}">Add parts</button>` : ''}${stockLine(s.id)}<button class="btn" data-disconnect="${s.id}">Disconnect</button></span>` : `<button class="btn" data-connect="${s.id}">Connect</button>`}${s.woe ? `<p class="warn woe">${esc(s.woe)}</p>` : ''}</section>`).join('')}
    <section class="panel acc">${logo('site', true)}<div><h2>${S.stores.some(s => s.linked && SITES.includes(s.id)) ? 'Another website' : 'Your own website'}</h2><p class="dim">Wix, GoDaddy, WordPress, Squarespace, BigCommerce, Magento and most others. ${BACK}</p></div><button class="btn" data-website>Connect</button></section>
    <section class="panel acc">${logo('shippo', true)}<div><h2>Postage, through Shippo</h2>${S.postage === 'live' ? ok(POSTS.live) : `<p class="dim">${POSTS[S.postage]}</p>`}</div>${S.postage === 'none' ? '<button class="btn" data-connect="shippo">Connect</button>' : '<button class="btn" data-disconnect="shippo">Disconnect</button>'}</section>
    ${carrierRows()}
    ${mockup() ? mockupPanel() : ''}
    <p class="dim sm" style="padding:0 4px">Your keys stay in this ${HERE}’s own password store. Buyers’ addresses stay on this ${HERE} and are removed ${many(+pref('keepDays'), 'day')} after an order ships.</p></div></div>`;
};
// Logging in on the store's own page, and what to do there.
const EASY = { woo: 'Log in on your own website and say yes. WordPress makes a password for OpenShip alone. It may do there what you may, and you can take it back any time under your profile.', ebay: 'Log in on eBay’s own page and press Agree. OpenShip never sees your password.' };
const WAITS = { woo: 'Your website is open in your browser. Log in as an administrator or shop manager if it asks, and approve OpenShip.', ebay: 'eBay is open in your browser. Sign in and press Agree.', etsy: 'Etsy is open in your browser. Sign in and allow it.' };
D.connect = d => {
  const post = d.id === 'shippo', k = post ? { fields: [['key', 'Key', 'shippo_live_… or shippo_test_…']], steps: ['Make a free account at Shippo and add a way to pay for postage.', 'Open <b>Settings</b>, then <b>API</b>, and copy a key. <button class="link" data-page="shippo">Open it</button>', 'Start with the <b>test</b> key if you like. Its labels cost nothing and can’t be mailed.'] } : KEYS[d.id];
  const name = post ? 'postage' : CARRIERS[d.id] || STORE[d.id];
  const site = SITENAME[d.id] && d.id !== 'site' ? SITENAME[d.id] : name, bad = d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : '';
  if (d.step === 2) return `<h2>Log in to ${site}</h2><p style="margin-top:6px">${WAITS[d.id]} OpenShip goes on by itself after that.</p>
    ${d.id === 'woo' ? '<p class="dim sm" style="margin-top:12px">Does WordPress say that the address isn’t secure? Then it’s older than 7.0. Update it, or press Back and use a key.</p>' : `<p class="dim sm" style="margin-top:12px">Did it stop on another page? Copy its whole address from the top of the browser and paste it here.</p><div class="f"><label for="k-address">Address</label><input id="k-address" data-key="address" value="${esc(d.typed.address || '')}" autocomplete="off" spellcheck="false"></div>${d.id === 'etsy' && !d.older ? '<p class="dim sm" style="margin-top:12px">Does Etsy not know the address? Then your app there still has the older one. <button class="link" data-oldback>Sign in with that</button></p>' : ''}`}
    ${bad}<div class="acts">${d.id === 'woo' ? '' : '<button class="btn go" data-finish>Finish</button>'}<button class="btn" data-loginback>Back</button><button class="btn" data-shut>Cancel</button></div>`;
  // The website's address counts for both ways, so it stands above them.
  const easy = S.stores?.find(s => s.id === d.id)?.login, top = k.fields.filter(f => easy && f[0] === 'url');
  const box = ([f, t, hint]) => `<div class="f"><label for="k-${f}">${t}</label><input id="k-${f}" data-key="${f}" type="${/secret|refresh|key/.test(f) ? 'password' : 'text'}" placeholder="${hint || ''}" value="${esc(d.typed[f] || '')}" autocomplete="off" spellcheck="false"></div>`;
  const away = d.back ? '<button class="btn" data-linkback>Back</button>' : '<button class="btn" data-shut>Cancel</button>', byKey = `<button class="btn${easy ? '' : ' go'}" data-link${d.busy ? ' disabled' : ''}>${d.busy ? 'Checking…' : ['ebay', 'etsy'].includes(d.id) ? `Sign in to ${STORE[d.id]}` : 'Connect'}</button>`;
  if (easy) return `<h2>Connect ${site}</h2>${d.found ? `<p style="margin-top:6px">${esc(d.found)}</p>` : ''}<p style="margin-top:6px">${EASY[d.id]}</p>${top.map(box).join('')}${bad}
    <div class="acts"><button class="btn go" data-login${d.busy ? ' disabled' : ''}>${d.busy ? 'One moment…' : `Log in with ${site}`}</button>${away}</div>
    ${fold(`connect/${d.id}`, 'Use a key instead', '', `<ol class="how">${k.steps.map(s => `<li><span>${s}</span></li>`).join('')}</ol>${k.fields.filter(f => !top.includes(f)).map(box).join('')}<div class="acts">${byKey}</div>`, !!(d.typed.id || d.typed.secret))}`;
  return `<h2>Connect ${site}</h2>${d.found ? `<p style="margin-top:6px">${esc(d.found)}</p>` : ''}<ol class="how">${k.steps.map(s => `<li><span>${s}</span></li>`).join('')}</ol>${k.fields.length > 1 ? '<p class="dim sm" style="margin-top:12px">Paste them in any order, or the whole page at once. Each one goes in its own box.</p>' : ''}${k.fields.map(box).join('')}
    ${bad}<div class="acts">${byKey}${away}</div>`;
};
D.disconnect = d => `<h2>Disconnect ${d.id === 'shippo' ? 'Shippo' : CARRIERS[d.id] || STORE[d.id]}?</h2><p style="margin-top:6px">The app forgets your keys. Orders that are already here stay.</p><div class="acts"><button class="btn go" data-dodisconnect="${d.id}">Disconnect</button><button class="btn" data-shut>Cancel</button></div>`;
D.helper = d => `<h2>Set up a helper</h2><p class="dim" style="margin-top:4px">It answers the odd question that the app doesn’t understand by itself. It’s told what you’re packing, never who for, and it can’t print or buy anything.</p>
  <div class="tabs" style="margin:12px -4px 4px">${Object.entries(HELPERS).map(([k, t]) => `<button data-helperkind="${k}" aria-pressed="${d.which === k}">${t}</button>`).join('')}</div>
  ${d.which === 'local' ? `<p class="sm">Get Ollama or LM Studio and download a small model in it, around 1 to 3 GB. It’s free, and nothing leaves this computer. <button class="link" data-page="local">Get Ollama</button></p><div class="f"><label for="k-base">Address</label><input id="k-base" data-key="base" placeholder="http://127.0.0.1:11434/v1" value="${esc(d.typed.base || '')}" autocomplete="off" spellcheck="false"></div>` : `<p class="sm">Make a key on its site and paste it here. It charges your own account a little for each question. <button class="link" data-page="${d.which}">Get a key</button></p><div class="f"><label for="k-key">Key</label><input id="k-key" data-key="key" type="password" value="${esc(d.typed.key || '')}" autocomplete="off"></div>`}
  ${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}<div class="acts"><button class="btn go" data-dohelper${d.busy ? ' disabled' : ''}>${d.busy ? 'Checking…' : 'Connect'}</button><button class="btn" data-shut>Cancel</button></div>`;

async function entered(v) {
  if (v === 'set') { S.checked = ''; [S.printers, S.voices, S.helper] = await Promise.all([invoke('printers'), invoke('voices'), invoke('helper_now')]); }
  else if (v === 'pack') { [S.voices, S.pack] = await Promise.all([invoke('voices'), invoke('pack_view')]); }
  else if (v === 'stores') { [S.flow] = await Promise.all([invoke('practice_now'), relink()]); }
  else if (v === 'orders' || v === 'home' || v === 'reports') { if (await getOrders() === false) return; }
  else return;
  if (S.view === v && !S.dialog) draw();
}
const relink = () => Promise.all([invoke('stores_now').then(x => { S.stores = x; }), seeStock(), invoke('carriers_now').then(x => { S.carriers = x; }), invoke('postage').then(x => { S.postage = x.kind; })]);
Object.assign(A, {
  website() { S.dialog = { kind: 'website', typed: {}, bad: '', busy: false }; draw(); $('#k-url').focus(); },
  siteis(id, more) { const url = S.dialog.typed.url; A.connect(id); if (url && KEYS[id].fields.some(f => f[0] === 'url')) S.dialog.typed.url = url; if (id === 'shopify' && /myshopify/.test(url)) S.dialog.typed.shop = url; S.dialog.found = typeof more === 'string' ? more : ''; draw(); $([...document.querySelectorAll('#dlg [data-key]')].filter(x => !x.closest('.fold:not(.open)')).map(x => '#' + x.id).find(q => !$(q).value) || '#dlg input').focus(); },
  connect(id) { S.dialog = { kind: 'connect', id, step: 1, typed: {}, bad: '' }; draw(); $('#dlg input').focus(); },
  disconnect(id) { S.dialog = { kind: 'disconnect', id }; draw(); },
  async dodisconnect(id) { await (id === 'shippo' ? call('postage_unlink') : CARRIERS[id] ? call('carrier_unlink', { carrier: id }) : call('store_unlink', { store: id })); S.dialog = null; await relink(); draw(); },
  async link() {
    const d = S.dialog; d.busy = true; d.bad = ''; draw();
    try {
      if (d.id === 'ebay' || d.id === 'etsy') { await invoke(`${d.id}_begin`, { id: d.typed.id || '', secret: d.typed.secret || '', ...(d.id === 'ebay' ? { ru: d.typed.ru || '' } : { older: !!d.older }) }); if (S.dialog !== d) return invoke('login_stop'); d.step = 2; d.busy = false; draw(); return $('#k-address').focus(); }
      await (d.id === 'shippo' ? invoke('postage_link', { key: d.typed.key || '' }) : CARRIERS[d.id] ? invoke('carrier_link', { carrier: d.id, typed: d.typed }) : invoke('store_link', { store: d.id, typed: d.typed }));
    } catch (e) { d.busy = false; d.bad = String(e); return draw(); }
    await linkedNow(d.id);
  },
  async copyscopes() { await navigator.clipboard.writeText(document.querySelector('#dlg code').textContent); say('Copied. Paste them into Shopify.'); },
  async copyback() { await navigator.clipboard.writeText('https://ferrarogage.github.io/openship/signed-in.html'); say('Copied.'); },
  async login() {
    const d = S.dialog; d.busy = true; d.bad = ''; draw();
    try { await invoke('login_begin', { store: d.id, typed: d.typed }); d.step = 2; } catch (e) { d.bad = String(e); }
    d.busy = false; if (S.dialog === d) draw(); else invoke('login_stop');
  },
  loginback() { invoke('login_stop'); Object.assign(S.dialog, { step: 1, bad: '', older: false }); draw(); },
  oldback() { S.dialog.older = true; return A.link(); },
  // Whoever closes the window doesn't want to be linked a minute later.
  shut: (plain => () => { const d = S.dialog; if (d?.step === 2 && d.kind === 'connect' || d?.kind === 'linkall' && d.how.ebay?.agree) invoke('login_stop').catch(() => {}); plain(); })(A.shut),
  async finish() {
    const d = S.dialog;
    try { await invoke(`${d.id}_finish`, { address: d.typed.address || '' }); } catch (e) { d.bad = String(e); return draw(); }
    await linkedNow(d.id);
  },
  sethelper() { S.dialog = { kind: 'helper', which: 'grok', typed: {}, bad: '' }; draw(); },
  helperkind(k) { Object.assign(S.dialog, { which: k, bad: '' }); draw(); },
  async dohelper() {
    const d = S.dialog; d.busy = true; d.bad = ''; draw();
    try { S.helper = await invoke('helper_link', { kind: d.which, key: d.typed.key || '', base: d.typed.base || '' }); S.dialog = null; } catch (e) { d.busy = false; d.bad = String(e); }
    draw();
  },
  async unhelper() { await call('helper_unlink'); S.helper = null; draw(); },
});
// The browser came back, or nobody logged in.
listen('login', async e => {
  const { store, bad } = e.payload, d = S.dialog;
  if (d?.kind === 'connect' && d.id === store && (d.step === 2 || d.busy)) { if (!bad) return linkedNow(store); Object.assign(d, { bad, step: store === 'woo' ? 1 : 2 }); return draw(); }
  if (d?.kind === 'linkall' && d.how[store]?.agree) { d.how[store] = bad ? { bad } : { ok: 'Linked' }; await relink(); draw(); }
  if (!bad) { await relink(); if (calm()) draw(); A.sync(); }
});
async function linkedNow(id) {
  const back = S.dialog.back;
  if (back) { back.got[id] ||= {}; back.how[id] = { ok: id === 'shippo' && !S.dialog.typed.key?.startsWith('shippo_live') ? 'Linked, for practice labels' : 'Linked' }; S.dialog = back; await relink(); draw(); if (STORE[id]) A.sync(); return; }
  S.dialog = null; await relink(); draw();
  if (id === 'shippo') return say(S.postage === 'live' ? 'Postage is ready.' : 'Your test key works. Labels are for practice.');
  if (CARRIERS[id]) return say(`${CARRIERS[id]} is connected.`);
  say(`${STORE[id]} is connected. Getting your orders…`);
  await A.sync();
}

// Boxes that keep what is typed in them. True when it was one of these.
async function typed(t) {
  const d = t.dataset;
  if (t.id === 'oq') { S.oq = t.value; $('#orows').innerHTML = orows(); }
  else if (d.w) S.quote = null;
  else if (d.hue) myColor(d.hue, ofHue(+t.value, d.hue));
  else if (d.hexof) { const v = (t.value.startsWith('#') ? t.value : `#${t.value}`).toLowerCase(); if (/^#[0-9a-f]{6}$/.test(v)) myColor(d.hexof, v); }
  else if (t.id === 'typed' || t.id === 'w') return true;
  else if (['store', 'service', 'dueBy', 'tag', 'parcel', 'door', 'byWho'].includes(t.id)) { S[t.id] = t.value; draw(); }
  else if (t.id === 'osort') await sortOrders(t.value, SORTS.find(s => s[0] === t.value)[3] === 'down');
  else if (t.id === 'ogroup') { await setting('groupOrders', t.checked ? 1 : 0); draw(); }
  else if (d.set) await keepSetting(t);
  else if (t.id === 'sq') { S.sq = t.value; $('#setlist').innerHTML = settingsList(); $('#setnav').innerHTML = settingsNav(); }
  else if (d.from === 'email') await setting('email', t.value.trim());
  else if (d.from) { const f = { country: 'US', ...from(), [d.from]: t.value.trim() }; await setting('from', JSON.stringify(f)); }
  else if (t.id === 'model') { S.helper.model = t.value; await call('helper_pick', { model: t.value }); }
  else if (d.pick || t.id === 'all') {
    if (!S.picked.size && S.order && d.pick !== String(S.order)) S.picked.add(S.order);
    for (const id of d.pick ? [+d.pick] : seen().map(o => o.id)) t.checked ? S.picked.add(id) : S.picked.delete(id);
    S.order = 0; fresh(); draw();
  } else return false;
  return true;
}
document.addEventListener('change', guard(async e => {
  const t = e.target;
  if (t.dataset.why) { await call('order_why', { id: +t.dataset.why, why: t.value }); await again(); }
  if (t.dataset.note) { await call('order_note', { id: +t.dataset.note, note: t.value }); await again(); }
  if (t.dataset.weigh && parseFloat(t.value) > 0) { const s = S.pack.run.stops.find(s => s.key === t.dataset.weigh), p = s.parcel || usual(s); await call('parcel', { key: s.key, parcel: { ...p, ounces: weightTyped(t.value) } }); await getOrders(); }
}));
document.addEventListener('submit', guard(async e => {
  if (e.target.id !== 'siteis') return; e.preventDefault();
  const d = S.dialog; if (d.busy || !d.typed.url?.trim()) return;
  d.busy = true; d.bad = ''; draw();
  try {
    const [id, url] = await invoke('site_kind', { typed: d.typed.url }); if (S.dialog !== d) return;
    d.typed.url = url; A.siteis(id, id === 'site' ? 'OpenShip doesn’t know what your website is made with, but most can be linked like this.' : `Your website is made with ${SITENAME[id] || STORE[id]}.`);
  } catch (x) { d.busy = false; d.bad = `${x} Or pick what it’s made with below.`; if (S.dialog === d) draw(); }
}));
