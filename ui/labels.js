'use strict';
// Everything about a label besides buying it: cover, a signature, the way back, cancelling it, saved boxes, what a box
// would cost, and the page for the USPS driver. extras.rs does the work.
const wayName = w => w.service.startsWith(w.carrier) ? w.service : `${w.carrier} ${w.service}`;
const usualExtra = o => ({ cover: +pref('coverOver') > 0 && o.total >= pref('coverOver') * 100 ? o.total : 0, sign: +pref('signOver') > 0 && o.total >= pref('signOver') * 100 ? 'standard' : '' });
const extraOf = o => o.extra || usualExtra(o);
const SIGNS = [['', 'No signature'], ['standard', 'Someone signs for it'], ['adult', 'An adult signs for it']];
const savedBoxes = () => { try { return JSON.parse(pref('boxes') || '[]'); } catch { return []; } };
const boxName = b => `${b.name}, ${[b.long, b.wide, b.high].map(sizeBox).join(' × ')} ${inCm() ? 'cm' : 'in'}`;

// Above the size of the box: the ones that were saved.
const boxPick = () => { const all = savedBoxes(); return `<div class="split boxes1">${all.length ? `<select data-savedbox aria-label="Saved boxes"><option value="">Pick a box…</option><option value="app">Let the app pick</option>${all.map((b, i) => `<option value="${i}">${esc(boxName(b))}</option>`).join('')}</select>` : '<span class="dim sm">Use the same boxes a lot?</span>'}<button class="link" data-boxes>${all.length ? 'Change' : 'Save them'}</button></div>`; };
D.boxes = d => `<h2>Your boxes</h2><p class="dim" style="margin-top:4px">Saved ones are one press away when you make a label.</p>
  ${savedBoxes().length ? `<ul class="links tagl">${savedBoxes().map((b, i) => `<li><span>${esc(boxName(b))}</span><button class="link" data-boxgone="${i}">Remove</button></li>`).join('')}</ul>` : ''}
  <h3 style="margin-top:16px">Add one</h3><div class="f"><label for="k-name">Name</label><input id="k-name" data-key="name" maxlength="30" placeholder="Small box" value="${esc(d.typed.name || '')}" autocomplete="off"></div>
  <div class="sizes" style="margin-top:8px">${[['long', 'Length'], ['wide', 'Width'], ['high', 'Height']].map(([k, t]) => `<div><label for="k-${k}">${t}, ${inCm() ? 'cm' : 'in'}</label><input id="k-${k}" data-key="${k}" inputmode="decimal" value="${esc(d.typed[k] || '')}"></div>`).join('')}</div>
  <div class="f"><label for="k-weight">Empty, it weighs</label><input id="k-weight" data-key="weight" inputmode="decimal" placeholder="${inGrams() ? 'Grams' : 'Ounces'}, if you know" value="${esc(d.typed.weight || '')}"></div>
  ${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}<div class="acts"><button class="btn go" data-boxadd>Add it</button><button class="btn" data-shut>Done</button></div>`;

// Cover and a signature, for the orders in the panel that have no label yet.
const extraPart = open => {
  if (!open.length || S.far || S.postage === 'none' || mockup()) return '';
  const all = open.map(extraOf), one = open.length === 1, cover = all.every(e => e.cover > 0), some = all.some(e => e.cover > 0), sign = new Set(all.map(e => e.sign)).size === 1 ? all[0].sign : null, ids = open.map(o => o.id), by = open.filter(o => o.extra?.by), ways = [...new Set(by.map(o => o.extra.by))];
  return `${by.length ? `<p class="sm" style="margin-top:10px">${one ? 'Goes' : by.length === open.length ? 'All go' : `${by.length} go`} with ${esc(andList(ways.map(wayBy)))}. <button class="link" data-anyway="${by.map(o => o.id)}">Pick by price instead</button></p>` : ''}${S.quote?.missed ? '<p class="warn sm" style="margin-top:6px">Nobody offers that for this box, so this is another one.</p>' : ''}<div class="extras"><span class="ck"><input type="checkbox" id="cover" data-cover="${ids}"${cover ? ' checked' : ''}><label for="cover">Cover ${one ? `it for ${money(all[0].cover || open[0].total)}` : 'each for what was paid'}${some && !cover ? ` <span class="dim">(${all.filter(e => e.cover > 0).length} are)</span>` : ''}</label></span>
    <select data-sign="${ids}" aria-label="Signature">${sign === null ? '<option value="mixed" selected>Different ones</option>' : ''}${SIGNS.map(([k, t]) => `<option value="${k}"${k === sign ? ' selected' : ''}>${t}</option>`).join('')}</select></div>`;
};

// What can still be done about a label that was bought.
const labelMore = o => {
  if (S.far || o.status !== 'shipped') return '';
  const b = o.back, may = o.label.state === 'bought' && ['', 'label'].includes(o.track?.state || ''), real = o.label.state === 'bought' || o.store === 'sample';
  const back = !b || b.state === 'buying' ? '' : `<p class="sm" style="margin-top:10px"><b>Return label</b>${b.tracking ? `, ${esc(b.service)}, ${money(b.cost)} once it’s used` : ''}</p>${b.tracking ? `<p class="text sm">${esc(b.tracking)}</p>` : ''}`;
  if (!may && !real && !b) return '';
  return `${back}<div class="acts" style="margin-top:10px">${b && b.state !== 'buying' ? `<button class="btn" data-backout="${o.id} 1">Save as PDF</button><button class="btn" data-backout="${o.id} ">Print it</button>` : real ? `<button class="btn" data-sendback="${o.id}">Return label</button>` : ''}${may ? `<button class="btn" data-cancellabel="${o.id}">Cancel the label</button>` : ''}</div>`;
};
D.sendback = d => {
  const o = S.orders.find(x => x.id === d.id);
  return `<h2>Return label for ${esc(o.no)}</h2><p class="dim" style="margin-top:4px">From ${esc(o.to.name)} back to you. The carrier charges for it when it’s used, not now.</p>
    ${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}
    ${!d.ways ? (d.bad ? '' : '<p class="dim" style="margin-top:14px">Getting the prices…</p>') : `<div class="rates" style="margin-top:14px">${d.ways.slice(0, 6).map((w, i) => `<button data-backpick="${i}" aria-pressed="${d.pick === i}"><span><span class="svc">${esc(wayName(w))}</span><small>${w.days < 99 ? many(w.days, 'day') : 'Days not given'}</small></span><span class="num">${money(w.cents)}</span></button>`).join('')}</div>`}
    <div class="acts"><button class="btn go" data-dobacklabel${d.ways && !d.busy ? '' : ' disabled'}>${d.busy ? 'One moment…' : 'Make the label'}</button><button class="btn" data-shut>Cancel</button></div>`;
};
D.cancellabel = d => {
  const o = S.orders.find(x => x.id === d.id);
  return `<h2>Cancel the label for ${esc(o.no)}?</h2><p style="margin-top:6px">Don’t use it after this. The order waits again, and its parts are back on the shelf. You get the ${money(o.label.cost)} back at Shippo within about two weeks, if nobody scanned the label.</p>
    ${o.label.told ? `<p class="warn sm" style="margin-top:12px">${esc(STORE[o.store] || 'The store')} already has the tracking number, so the buyer does too. When you make a new label, put its number in there yourself.</p>` : ''}
    ${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}<div class="acts"><button class="btn go" data-docancel${d.busy ? ' disabled' : ''}>${d.busy ? 'One moment…' : 'Cancel the label'}</button><button class="btn" data-shut>Keep it</button></div>`;
};

// The price of a box before there is an order.
D.guess = d => `<h2>What would it cost?</h2><p class="dim" style="margin-top:4px">From where you ship to any ZIP code in the US. Nothing is bought.</p>
  <div class="sizes" style="margin-top:14px"><div><label for="k-zip">ZIP code</label><input id="k-zip" data-key="zip" inputmode="numeric" maxlength="10" value="${esc(d.typed.zip || '')}" autocomplete="off"></div><div><label for="k-w">${inGrams() ? 'Grams' : 'Ounces'}</label><input id="k-w" data-key="w" inputmode="decimal" value="${esc(d.typed.w || '')}"></div></div>
  <div class="sizes" style="margin-top:8px">${[['long', 'Length'], ['wide', 'Width'], ['high', 'Height']].map(([k, t]) => `<div><label for="k-${k}">${t}, ${inCm() ? 'cm' : 'in'}</label><input id="k-${k}" data-key="${k}" inputmode="decimal" value="${esc(d.typed[k] || '')}"></div>`).join('')}</div>
  ${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}
  ${d.ways ? `<ul class="rates plain" style="margin-top:14px">${d.ways.slice(0, 8).map(w => `<li><span><span class="svc">${esc(wayName(w))}</span><small>${w.days < 99 ? many(w.days, 'day') : 'Days not given'}</small></span><span class="num">${money(w.cents)}</span></li>`).join('')}</ul>` : ''}
  <div class="acts"><button class="btn go" data-doguess${d.busy ? ' disabled' : ''}>${d.busy ? 'Getting the prices…' : 'Get the prices'}</button><button class="btn" data-shut>Close</button></div>`;
const formDay = () => { const t = new Date(), day = `${t.getFullYear()}-${String(t.getMonth() + 1).padStart(2, '0')}-${String(t.getDate()).padStart(2, '0')}`; return S.far ? 0 : S.orders.filter(o => o.label.state === 'bought' && o.label.carrier === 'USPS' && o.label.at.startsWith(day)).length; };

// A window whose button takes a moment. What goes wrong stands in it.
const inWindow = async f => { const d = S.dialog; if (d.busy) return; d.busy = true; d.bad = ''; draw(); try { await f(d); } catch (e) { d.bad = String(e); } d.busy = false; draw(); };
const setExtra = async (ids, f) => { for (const id of ids) { const o = S.orders.find(x => x.id === id); await call('order_extra', { ids: [id], extra: f({ ...extraOf(o) }, o) }); } fresh(); await again(); };
Object.assign(A, {
  anyway: ids => setExtra(nums(ids), x => ({ ...x, by: '' })),
  boxes() { S.dialog = { kind: 'boxes', typed: {}, bad: '' }; draw(); $('#k-name').focus(); },
  async boxadd() {
    const d = S.dialog, t = d.typed, b = { name: (t.name || '').trim(), long: sizeTyped(t.long), wide: sizeTyped(t.wide), high: sizeTyped(t.high), weight: weightTyped(t.weight || '') };
    if (!b.name || !(b.long > 0 && b.wide > 0 && b.high > 0)) { d.bad = 'Give it a name and all three sizes.'; return draw(); }
    d.typed = {}; d.bad = ''; await setting('boxes', JSON.stringify([...savedBoxes().filter(x => x.name !== b.name), b])); draw(); $('#k-name').focus();
  },
  async boxgone(i) { await setting('boxes', JSON.stringify(savedBoxes().filter((_, n) => n !== +i))); draw(); },
  async sendback(id) {
    const d = S.dialog = { kind: 'sendback', id: +id, ways: null, pick: 0, bad: '' }; draw();
    try { d.ways = await invoke('back_price', { id: +id }); } catch (e) { d.bad = String(e); }
    if (S.dialog === d) draw();
  },
  backpick(i) { S.dialog.pick = +i; draw(); },
  dobacklabel: () => inWindow(async d => { await invoke('back_buy', { id: d.id, way: d.ways[d.pick] }); S.dialog = null; await getOrders(); say('The return label is ready.'); }),
  async backout(v) { const [id, save] = v.split(' '); await invoke('back_out', { id: +id, save: !!save }); if (!save) say('Printing.'); },
  cancellabel(id) { S.dialog = { kind: 'cancellabel', id: +id, bad: '' }; draw(); },
  docancel: () => inWindow(async d => { await invoke('label_cancel', { id: d.id }); S.dialog = null; S.tab = 'ready'; S.order = d.id; S.picked.clear(); fresh(); await reload(); await getOrders(); say('The label is cancelled. The order waits again.'); }),
  guess() { S.dialog = { kind: 'guess', typed: { long: sizeBox(+pref('boxLong')), wide: sizeBox(+pref('boxWide')), high: sizeBox(+pref('boxHigh')) }, bad: '' }; draw(); $('#k-zip').focus(); },
  doguess: () => inWindow(async d => { const t = d.typed; d.ways = null; d.ways = await invoke('price_guess', { zip: t.zip || '', parcel: { ounces: weightTyped(t.w || ''), long: sizeTyped(t.long), wide: sizeTyped(t.wide), high: sizeTyped(t.high) } }); }),
  async dayform() { say('Making the form…'); const n = await invoke('day_form'); say(`${many(n, 'box', 'boxes')} on one page. It’s in Downloads.`); },
});
document.addEventListener('change', guard(async e => {
  // What was picked is read now: while it is being saved the page may be drawn again, and the same box with it.
  const d = e.target.dataset, { checked, value } = e.target;
  if (e.target.value === 'app' && 'savedbox' in d) { const o = chosen()[0]; if (o) { await call('carton', { key: o.key, long: 0, wide: 0, high: 0 }); S.boxBy = ''; fresh(); await again(); } }
  else if ('savedbox' in d && e.target.value !== '') { S.boxBy = chosen()[0]?.key || ''; const b = savedBoxes()[e.target.value]; for (const k of ['long', 'wide', 'high']) $(`#b-${k}`).value = sizeBox(b[k]); fresh(); if (b.weight > 0) { const o = chosen()[0], w = o && !o.parcel && weighs(o).oz; if (w) { const all = w + b.weight; if (inGrams()) $('#oz').value = weightBox(all); else { $('#lb').value = Math.floor(all / 16) || ''; $('#oz').value = +(all % 16).toFixed(1); } } } }
  if (d.cover) await setExtra(nums(d.cover), (x, o) => ({ ...x, cover: checked ? o.total : 0 }));
  if (d.sign && value !== 'mixed') await setExtra(nums(d.sign), x => ({ ...x, sign: value }));
}));
