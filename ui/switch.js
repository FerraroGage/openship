'use strict';
// "Move from ShipStation": read what is there, tick what comes over, and see what is still missing before the switch.
// switch.rs does the work and shipstation.rs the reading. Nothing at ShipStation is ever changed.
S.sw = { at: 'start', way: 'key', key: false, undo: false, typed: {}, seen: null, want: null, busy: '', step: null, bad: '', report: null, back: false, over: false };
{
const names = l => andList(l.map(s => STORE[s] || s));
const STEPSOF = { shop: 'Reading your stores, tags and addresses', products: 'Reading products', orders: 'Reading orders that wait', buyers: 'Reading buyers', past: 'Reading past shipments', sold: 'Reading what was sold', wait: 'ShipStation asks for a short break', saving: 'Putting everything in its place' };
const stepLine = s => !s ? 'One moment…' : s.what === 'wait' ? `${STEPSOF.wait}. It goes on in ${many(s.at, 'second')}.` : `${STEPSOF[s.what] || 'Reading'}${s.of ? `, ${count(s.at)} of ${count(s.of)}` : ''}…`;
const busyPart = w => `<section class="panel swbusy" role="status"><h2>${w.busy === 'look' ? 'Looking at ShipStation' : w.busy === 'undo' ? 'Taking it back' : 'Bringing it over'}</h2><p id="swline">${stepLine(w.step)}</p><div class="bar"><i id="swbar" style="width:${w.step?.of ? w.step.at / w.step.of * 100 : 3}%"></i></div>${w.busy === 'undo' ? '' : `<p class="dim sm">You can go on with other things. ShipStation answers 40 questions a minute, so a big shop takes a few minutes.</p><div class="acts"><button class="btn" data-swstop>Stop</button></div>`}</section>`;

// First: the key, or the files
const how = l => `<ol class="how">${l.map(s => `<li><span>${s}</span></li>`).join('')}</ol>`;
const keyPart = w => `<section class="panel"><div class="split">${headed('With a key', 'OpenShip only reads with it. The key stays in this ' + HERE + '’s own password store, and you can take it out here any time.', 'h2')}</div><p class="dim">Everything at once. Needs ShipStation’s Standard plan or higher.</p>
  ${w.key ? `<p class="good">${icon('check')}<span>Your key is here.</span></p><div class="acts"><button class="btn go" data-swlook>Look at ShipStation</button><button class="btn" data-swforget>Take the key out</button></div>` : `${how(['In ShipStation, press the gear, then <b>Account Settings</b>. <button class="link" data-page="shipstation">Show me how</button>', 'Open <b>Account</b>, then <b>API Settings</b>. Pick <b>V1</b> and press <b>Generate API Key</b>.', 'Open the email that ShipStation sends you, and press it once more. Pick how long the key lasts.', 'Copy the key and the secret here. ShipStation shows them only once.'])}
  <div class="f"><label for="k-swkey">API key</label><input id="k-swkey" data-swtype="key" type="password" value="${esc(w.typed.key || '')}" autocomplete="off" spellcheck="false"></div><div class="f"><label for="k-swsecret">API secret</label><input id="k-swsecret" data-swtype="secret" type="password" value="${esc(w.typed.secret || '')}" autocomplete="off" spellcheck="false"></div>
  <div class="acts"><button class="btn go" data-swlook>Look at ShipStation</button></div>`}</section>`;
const filePart = w => `<section class="panel"><div class="split">${headed('With files', 'OpenShip knows each file by its headings, so the names don’t matter. Take only the ones you want.', 'h2')}</div><p class="dim">Works with every plan. Tags come without their colors.</p>
  ${how(['<b>Products:</b> open <b>Products</b>, pick none, and press <b>Export</b>.', `<b>Orders that wait:</b> open <b>Orders</b>, then <b>Other Actions</b>, <b>Export Orders</b>. Pick a custom format. ${tip('Put these in the format: Order - Number, Order - Status, Market - Store Name, Market - Marketplace Name, Tags, Notes - Internal, Date - Hold Until, Weight - TotalOz, the three Dimensions, and everything that starts with Ship To. To bring in orders that no linked store has, export the order line items too.')}`, '<b>Past shipments:</b> open <b>Shipments</b>, pick the days, and press <b>Export Shipments</b>. The line items are a second file, and hold the parts.'])}
  <div class="swdrop${w.over ? ' over' : ''}" id="swdrop"><p>${ALONE ? 'Pick them one after another.' : 'Drop the files here, all together.'}</p><button class="btn go" data-swfiles>Pick files</button></div></section>`;

// Then: what was found
const row = (k, on, title, lines, { why = '', off = false, more = '' } = {}) => `<li class="${off ? 'off' : ''}"><input type="checkbox" id="sw-${k}" data-swwant="${k}"${on && !off ? ' checked' : ''}${off ? ' disabled' : ''}><div><div class="headed"><label for="sw-${k}">${title}</label>${why ? tip(why) : ''}</div>${lines.filter(Boolean).map(l => `<p class="dim sm">${l}</p>`).join('')}${more}</div></li>`;
const PASTS = [[3, 'Last 3 months'], [12, 'Last 12 months'], [999, 'All of them']];
const foundPart = w => {
  const x = w.seen, p = x.products, o = x.waiting, t = x.tags, newTags = t.filter(y => !y.known), places = x.places.filter(y => !y.known), sizes = x.sizes.filter(y => !y.known), away = Object.entries(o.away), n = PASTS.findIndex(y => y[0] === +w.want.past), pasts = x.past[Math.max(0, n)];
  const missing = x.unlinked.filter(id => S.stores.some(s => s.id === id));
  return `<section class="panel swfound">${headed('This is what I found', 'What you have here already stays as it is. Only what’s blank is filled in, and counts are never changed.', 'h2')}
    ${x.files.length ? `<p class="dim sm">${many(x.files.length, 'file')}: ${x.files.map(f => esc(f[0])).join(', ')}. <button class="link" data-swfiles="more">Add another file</button></p>` : ''}
    ${missing.length ? `<div class="warn swlink"><span>${names(missing)} ${missing.length > 1 ? 'aren’t' : 'isn’t'} linked here yet. Orders come from the stores themselves, so link ${missing.length > 1 ? 'them' : 'it'} first. Then look again.</span><button class="btn" data-linkall>Link accounts</button></div>` : ''}
    <ul class="swlist">
      ${row('products', w.want.products, many(p.all, 'product'), [p.all ? `${count(p.new)} new, ${count(p.known)} here already` : 'None were found', p.boxes ? `${many(p.boxes, 'weight and box size', 'weights and box sizes')}, for one of each` : '', p.customs ? `${count(p.customs)} with customs details` : '', p.bare ? `${count(p.bare)} without a SKU stay out` : ''], { why: 'Matched by SKU. Name, shelf, weight, UPC, price and internal notes come along. New ones start with a count of 0.', off: !p.all })}
      ${row('orders', w.want.orders, `Tags, notes and days of ${many(o.all, 'waiting order')}`, [o.all ? `${count(o.here)} of them ${o.here === 1 ? 'is' : 'are'} here, and ${count(o.more)} ${o.more === 1 ? 'gets' : 'get'} something new` : 'No orders wait there', o.held ? `${count(o.held)} will be on hold, as they are there` : '', away.length ? `${away.map(([s, k]) => `${count(k)} from ${esc(STORE[s] || s)}`).join(', ')} haven’t come in here yet. Look for new orders, then look again.` : '', o.gone ? `${count(o.gone)} already ${o.gone === 1 ? 'has' : 'have'} a label or ${o.gone === 1 ? 'is' : 'are'} cancelled here. Don’t ship them again.` : ''], { why: 'Tags, internal notes, hold dates, who packs it, and the weight and box that were picked. They go onto the same order here, found by its number and its store.', off: !o.here })}
      ${row('tags', w.want.tags, many(t.length, 'tag'), [t.length ? newTags.length ? `<span class="swtags">${newTags.slice(0, 12).map(y => `<span class="tg" style="--tc:${TAGC[y.color]}">${esc(y.name)}</span>`).join('')}${newTags.length > 12 ? `<span>and ${newTags.length - 12} more</span>` : ''}</span>` : 'All of them are here already' : 'None were found'], { why: 'Each gets the color here that is closest to its own.', off: !newTags.length })}
      ${row('places', w.want.places, many(x.places.length, 'address', 'addresses') + ' that you ship from', x.places.length ? places.length ? places.slice(0, 4).map(y => `${esc(y.title)}: ${esc(y.line)}`) : ['All of them are here already'] : ['Only a key shows these'], { off: !places.length })}
      ${row('sizes', w.want.sizes, `${many(x.sizes.length, 'box size')} that you use a lot`, [x.sizes.length ? sizes.length ? `${sizes.map(y => esc(y.name)).join(', ')} in` : 'All of them are here already' : 'Only a key shows these'], { why: 'ShipStation doesn’t give out its list of saved packages. These are the sizes of the boxes that went out three times or more lately. They go under Your boxes.', off: !sizes.length })}
      ${row('past', +w.want.past, many(x.past[2], 'past shipment'), [x.past[2] ? 'For Reports, a buyer’s earlier orders, and finding an order by its tracking number' : 'None were found'], { why: 'They count as shipped at ShipStation: no label, email or message to a store comes from them. Streets and emails older than your setting for that stay out.', off: !x.past[2], more: x.past[2] ? `<div class="swpast"><select data-swpast aria-label="How far back">${PASTS.map(([m, text], i) => `<option value="${m}"${+w.want.past === m ? ' selected' : ''}>${text}, ${count(x.past[i])}</option>`).join('')}</select>${pasts > 10000 ? '<span class="dim sm">More than 10,000 can make a small computer slow.</span>' : ''}</div>` : '' })}
      ${o.lonely ? row('lonely', w.want.lonely, `${many(o.lonely, 'waiting order')} that no linked store has`, [o.some.map(y => esc(y.no)).join(', ') + (o.lonely > o.some.length ? ` and ${o.lonely - o.some.length} more` : '')], { more: `<p class="${w.want.lonely ? 'warn' : 'dim'} sm">${w.want.lonely ? 'They will wait here and there. Ship each one in only one of the two, and mark it as shipped there yourself.' : 'Off, so that nothing is shipped twice. Tick it only if you want to ship them here.'}</p>` }) : ''}
      ${x.buyers.book ? row('buyers', w.want.buyers, `${many(x.buyers.book, 'buyer')} into the address book`, [`${x.buyers.all > x.buyers.book ? `The newest ones of ${count(x.buyers.all)}. ` : ''}Only for orders that you type in yourself`], { why: 'Buyers of your stores come along with their orders, so most shops don’t need this.' }) : ''}
    </ul>
    <div class="acts"><button class="btn go" data-swrun${Object.values(w.want).some(Boolean) ? '' : ' disabled'}>Bring it over</button><button class="btn" data-swagain>Look again</button><button class="btn" data-swback>Back</button></div><p class="dim sm" style="margin-top:10px">A backup is made first, and one press takes it all back.</p></section>`;
};

// After that: what came, and what didn't
const said = l => `<ul class="swdone">${l.map(r => `<li><b class="num">${count(r.n)}</b><span>${esc(r.what)}${r.some?.length ? `<small class="dim">${r.some.map(esc).join(', ')}${r.n > r.some.length ? ` and ${count(r.n - r.some.length)} more` : ''}</small>` : ''}</span></li>`).join('')}</ul>`;
const reportPart = w => {
  const r = w.report, fresh = r.did.find(y => /^new product/.test(y.what));
  return `<section class="panel"><h2>${w.back ? 'It’s taken back' : r.did.length ? 'It’s all here' : 'Nothing new came over'}</h2>${r.did.length ? said(r.did) : w.back ? '' : '<p style="margin-top:6px">Everything that you ticked was here already.</p>'}
    ${fresh && !w.back ? `<p class="warn sm" style="margin-top:12px">New products start with a count of 0. Count them before you turn on stock counts. <button class="link" data-view="count">Count now</button></p>` : ''}
    ${r.left.length ? fold('switch/left', w.back ? 'What stays' : 'What was left out, and why', many(r.left.length, 'line'), said(r.left), r.left.length < 4 || w.back) : ''}
    <div class="acts">${w.back ? '' : '<button class="btn go" data-view="orders">See your orders</button>'}<button class="btn" data-swback>${w.back ? 'Back' : 'Move more'}</button>${w.undo ? `<button class="btn" data-swundo>${w.back ? 'Take back the move before too' : 'Take it all back'}</button>` : ''}</div></section>`;
};

// Always below: what is still missing before the switch
const readyPart = () => {
  const f = from(), linked = S.stores.filter(s => s.linked), all = [
    ['Your stores are linked', linked.length > 0, linked.length ? names(linked.map(s => s.id)) : 'Orders come from them, and tracking numbers go back', 'linkall', '', 'Link'],
    ['Postage is ready', S.postage === 'live', S.postage === 'test' ? 'A test key is in. Put in the live one when you’re ready.' : S.postage === 'live' ? 'Through Shippo' : 'Labels are bought through your own Shippo account', 'connect', 'shippo', 'Connect'],
    ['A label printer is picked', !!pref('shipPrinter') && pref('shipPrinter') !== 'pdf', pref('shipPrinter') && pref('shipPrinter') !== 'pdf' ? esc(pref('shipPrinter')) : 'For 4 × 6 in labels', 'swprinter', '', 'Pick it'],
    ['Your address is in', !!(f.street1 && f.city && f.zip && f.name), f.street1 ? esc(doorLine(f)) : 'It goes on every label', 'swaddress', '', 'Fill it in'],
    ['A test label came out right', S.settings.switchTest === '1', 'Free. Look whether it fills the label and reads well.', 'swtest', '', 'Print one'],
  ], done = all.filter(x => x[1]).length;
  return `<section class="panel"><div class="split"><h2>Ready to switch?</h2><span class="dim">${done} of ${all.length}</span></div><ul class="swready">${all.map(([t, is, note, k, v, go]) => `<li class="${is ? 'done' : ''}"><span class="swtick">${is ? icon('check') : ''}</span><div><b>${t}</b><p class="dim sm">${note}</p></div><button class="btn" data-${k}="${v}">${is ? k === 'swtest' ? 'Again' : 'Change' : go}</button></li>`).join('')}</ul>
    <p class="swtip">Run both side by side for a few days, and never print the same order in both.</p></section>`;
};

V.switch = () => {
  const w = S.sw, stop = mockup() && !window.SAMPLE;
  return `<div class="page"><div class="head"><button class="btn" data-view="stores">${icon('left')}Stores</button><h1>Move from ShipStation${tip('OpenShip only reads there. Nothing at ShipStation is changed, and it goes on working.')}</h1></div>
    <div class="swpage">${stop ? '<section class="panel"><h2>Mockup mode is on</h2><p style="margin-top:6px">Turn it off first, so that the real things don’t land in the made-up shop.</p><div class="acts"><button class="btn go" data-mockup="">Turn it off</button></div></section>'
      : `${w.bad ? `<p class="warn" role="alert">${esc(w.bad)}</p>` : ''}${w.busy ? busyPart(w) : w.at === 'found' ? foundPart(w) : w.at === 'report' ? reportPart(w)
        : `${w.undo ? '<section class="panel swlast"><p>You brought things over before. Doing it again adds only what’s new.</p><button class="btn" data-swundo>Take the last move back</button></section>' : ''}<div class="swways">${keyPart(w)}${filePart(w)}</div>`}`}
    ${w.busy || w.at === 'found' || stop ? '' : readyPart()}</div></div>`;
};

const show = () => { if (S.view === 'switch' && !S.dialog) draw(); };
const busy = async (what, f) => {
  const w = S.sw; if (w.busy) return;
  Object.assign(w, { busy: what, bad: '', step: null }); show();
  try { await f(w); } catch (e) { w.bad = String(e); }
  w.busy = ''; await know(); show();
};
const know = async () => { const n = await invoke('switch_now').catch(() => null); if (n) Object.assign(S.sw, n); };
const found = (w, x) => {
  if (!x) return;
  const p = x.past;
  Object.assign(w, { seen: x, at: 'found', want: { products: x.products.all > 0, orders: x.waiting.here > 0, tags: x.tags.some(t => !t.known), places: x.places.some(t => !t.known), sizes: x.sizes.some(t => !t.known), past: p[0] ? 3 : p[1] ? 12 : p[2] ? 999 : 0, lonely: false, buyers: false } });
};
const read = (paths, anew) => busy('look', async w => found(w, await invoke('switch_files', { paths, anew })));

Object.assign(A, {
  // From other pages, and out of a window.
  switch() { S.dialog = null; return A.view('switch'); },
  swlook: () => busy('look', async w => { found(w, await invoke('switch_look', { key: w.typed.key || '', secret: w.typed.secret || '' })); w.typed = {}; }),
  swfiles: more => read([], !more),
  swagain() { return S.sw.seen?.api ? A.swlook() : read([], true); },
  swback() { Object.assign(S.sw, { at: 'start', bad: '', back: false }); draw(); },
  swrun: () => busy('run', async w => { const r = await invoke('switch_run', { want: w.want }); await afterMove(); Object.assign(w, { report: r, at: 'report', back: false }); }),
  swundo() { S.dialog = { kind: 'swundo' }; draw(); },
  doswundo() { S.dialog = null; draw(); return busy('undo', async w => { const r = await invoke('switch_undo'); await afterMove(); Object.assign(w, { report: r, at: 'report', back: true }); }); },
  async swstop() { await invoke('switch_stop'); },
  async swforget() { await invoke('switch_forget'); await know(); draw(); say('The key is out. Delete it at ShipStation too, if you don’t need it any more.'); },
  swprinter() { S.view = 'set'; openSet('Shipping', '#ship'); },
  swaddress: () => openSet('Shipping', '#fr-street1'),
  async swtest() { say('Printing…'); await invoke('test_page'); await setting('switchTest', '1'); show(); say(pref('shipPrinter') === 'pdf' ? 'Saved in Downloads.' : 'Sent to the printer.'); },
});
const afterMove = async () => { const s = await call('start'); S.settings = s.settings; await reload(); await getOrders(); };
D.swundo = () => `<h2>Take the last move back?</h2><p style="margin-top:6px">Everything that came over goes again, and what was filled in is blank again. What you have changed or used since stays. A backup is made first.</p><div class="acts"><button class="btn go" data-doswundo>Take it back</button><button class="btn" data-shut>Keep it</button></div>`;

listen('switching', e => {
  const w = S.sw; w.step = e.payload;
  // Only the line and the bar change, so that nothing jumps.
  put('#swline', stepLine(w.step)); const b = $('#swbar'); if (b && w.step.what !== 'wait') b.style.width = `${w.step.of ? w.step.at / w.step.of * 100 : 3}%`;
});
const over = on => { S.sw.over = on; $('#swdrop')?.classList.toggle('over', on); };
listen('tauri://drag-enter', () => over(true)); listen('tauri://drag-leave', () => over(false));
listen('tauri://drag-drop', e => { over(false); if (S.view === 'switch' && !S.dialog && !S.setup && !S.sw.busy && S.sw.at !== 'report' && e.payload?.paths?.length) return read(e.payload.paths, S.sw.at !== 'found'); });
document.addEventListener('input', e => { const d = e.target.dataset; if (d?.swtype) S.sw.typed[d.swtype] = e.target.value; });
document.addEventListener('change', e => {
  const t = e.target, d = t.dataset; if (!d) return;
  if (d.swwant) { S.sw.want[d.swwant] = d.swwant === 'past' ? (t.checked ? 3 : 0) : t.checked; draw(); }
  if ('swpast' in d) { S.sw.want.past = +t.value; draw(); }
});
document.addEventListener('keydown', e => { if (e.key === 'Enter' && e.target.dataset?.swtype) { e.preventDefault(); A.swlook(); } });
const plain = A.view;
A.view = async v => { if (v === 'switch') { S.sw.bad = ''; await know(); if (!S.stores.length || !S.printers) relink().then(show).catch(() => {}); } return plain(v); };
}
// A way in, for the pages where somebody would look for it.
const fromShipStation = () => S.far || ALONE && mockup() ? '' : `<section class="panel acc">${logo('past', true)}<div>${headed('Coming from ShipStation?', 'Brings over products, weights, tags, addresses and past shipments. ShipStation goes on working.', 'h2')}<p class="dim">Move what you have there, in a few minutes</p></div><button class="btn" data-switch>Start</button></section>`;
