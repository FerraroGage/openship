'use strict';
// Orders that somebody types in: a call, a visit, or something to send without any sale. hand.rs keeps them. Here too:
// the address book, and changing where an order goes.
const bookList = () => { try { return JSON.parse(S.settings.book || '[]'); } catch { return []; } };
const SHIPLANDS = 'US CA MX GB IE DE FR IT ES PT NL BE LU AT CH SE NO DK FI PL CZ GR AU NZ JP KR SG HK TW TH PH IN IL AE BR CL CO CR'.split(' ');
const PLACE = ['name', 'company', 'street1', 'street2', 'city', 'state', 'zip', 'country', 'phone'];
// Whom to offer while a name is typed: the address book first, then everybody whose address is still here.
const whoFits = q => {
  const t = q.trim().toLowerCase(), seen = new Set(), out = [];
  if (t.length < 2) return out;
  for (const k of [...bookList(), ...S.orders.filter(o => o.to.street1 && o.store !== 'sample').map(o => ({ to: o.to, mail: o.mail || '' }))]) {
    const id = `${k.to.name}|${k.to.zip}`.toLowerCase();
    if (seen.has(id) || ![k.to.name, k.to.company, k.mail].some(v => (v || '').toLowerCase().includes(t))) continue;
    seen.add(id); out.push(k);
    if (out.length === 4) break;
  }
  return out;
};
// "Jo Day / 12 Main St / Apt 4 / Kent, WA 98032 / (208) 555-0100", as it comes out of a message.
const readPlace = text => {
  const l = text.split(/\n|\t/).map(s => s.trim().replace(/,$/, '')).filter(Boolean), out = {};
  const take = re => { const i = l.findIndex(s => re.test(s)); return i < 0 ? '' : l.splice(i, 1)[0]; };
  out.mail = take(/^\S+@\S+\.\S+$/); out.phone = take(/^(tel|phone)?[:.\s]*\+?[\d\s().-]{7,}$/i).replace(/^[a-z:.\s]+/i, '');
  if (/^(us|usa|united states.*)$/i.test(l.at(-1) || '')) { l.pop(); out.country = 'US'; }
  const i = l.findIndex(s => /[a-z]{2}\.?,?\s+\d{5}(-\d{4})?$/i.test(s));
  if (i > 0) {
    const m = l.splice(i, 1)[0].match(/^(.*?)[,\s]+([a-z]{2})\.?,?\s+(\d{5}(?:-\d{4})?)$/i);
    if (m) Object.assign(out, { city: m[1], state: m[2].toUpperCase(), zip: m[3] });
  }
  out.name = l.shift() || '';
  const street = l.findIndex(s => /^(\d|p\.?\s*o)/i.test(s));
  if (street > 0) out.company = l.splice(0, street).join(', ');
  out.street1 = l.shift() || ''; out.street2 = l.join(', ');
  return Object.fromEntries(Object.entries(out).filter(([, v]) => v));
};
const placeIn = (k, t, d, more = '') => `<div><label for="k-${k}">${t}</label><input id="k-${k}" data-key="${k}" maxlength="200" value="${esc(d.typed[k] || '')}" autocomplete="off" spellcheck="false"${more}></div>`;
const placeForm = d => `${placeIn('name', 'Name', d, ' placeholder="Or paste a whole address here"')}<div class="rows guesses" id="whorows">${whoRows(d)}</div>
  <div class="two2 street">${placeIn('street1', 'Street', d)}${placeIn('street2', 'Apt or unit', d)}</div>
  <div class="sizes">${placeIn('city', 'City', d)}${placeIn('state', 'State', d)}${placeIn('zip', 'ZIP code', d)}</div>
  <div class="two2">${placeIn('company', 'Company', d)}<div><label for="k-country">Country</label><select id="k-country" data-handland>${SHIPLANDS.map(c => `<option value="${c}"${c === (d.typed.country || 'US') ? ' selected' : ''}>${esc(landName(c))}</option>`).join('')}</select></div></div>
  <div class="two2">${d.kind === 'hand' ? placeIn('mail', 'Email', d) : ''}${placeIn('phone', 'Phone', d)}</div>`;
const whoRows = d => d.found ? '' : whoFits(d.typed.name || '').map((k, i) => `<button data-handwho="${i}"><span><b>${esc(k.to.name)}</b><small>${esc([k.to.street1, k.to.city, k.to.state].filter(Boolean).join(', '))}</small></span></button>`).join('');
const handRows = d => { const e = exactly(d.q), l = guesses(d.q); return (e ? [e, ...l.filter(i => i !== e)] : l).slice(0, 5).map(i => guessRow(i).replace('data-take', 'data-handadd')).join('') + (d.q.trim().length > 1 && !e ? `<button data-handother><span><b>${esc(d.q.trim())}</b><small>Not one of your parts, just this once</small></span></button>` : ''); };
const handSum = d => d.lines.reduce((n, l) => n + l.count * cents(l.paid), 0) + cents(d.typed.shipping);
D.hand = d => `${headed(d.id ? `Change ${esc(d.typed.no)}` : 'New order', 'It’s packed and shipped like the ones from your stores.', 'h2')}
  <div class="handy"><section><h3>Ship to</h3>${placeForm(d)}</section><section><h3>What goes in the box</h3>
  ${d.lines.length ? `<ul class="scanned hands">${d.lines.map((l, i) => { const p = l.item && find(l.item); return `<li>${p ? partCell(p) : `<span class="hname"><b>${esc(l.name)}</b><small>Not one of your parts</small></span>`}<label class="hfield"><small>How many</small><input data-handn="${i}" inputmode="numeric" value="${l.count}"></label><label class="hfield"><small>Price of one</small><input data-handp="${i}" inputmode="decimal" value="${esc(l.paid)}" placeholder="0.00"></label><button class="btn sq" data-handless="${i}" aria-label="Remove">${icon('close')}</button></li>`; }).join('')}</ul>` : ''}
  <input id="handq" type="search" placeholder="Add a part: name or number" value="${esc(d.q)}" aria-label="Add a part" autocomplete="off" spellcheck="false"><div class="rows guesses" id="handrows">${handRows(d)}</div>
  <div class="two2">${placeIn('shipping', 'They paid for shipping', d, ' inputmode="decimal" placeholder="0.00"')}${placeIn('no', 'Order number', d, ' placeholder="Fills itself in"')}</div>
  <div class="two2 one_">${placeIn('note', 'Note to yourself', d)}</div>
  <div class="split" style="margin-top:14px"><span class="dim">In all</span><strong id="handsum">${money(handSum(d))}</strong></div></section></div>
  <div class="ck" style="margin-top:14px"><input type="checkbox" id="handkeep" data-handkeep${d.keep ? ' checked' : ''}><label for="handkeep">Keep this address for next time</label></div>
  ${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}<div class="acts"><button class="btn go" data-handsave>${d.id ? 'Save' : 'Make the order'}</button><button class="btn" data-shut>Cancel</button></div>`;
D.sendto = d => `<h2>Where it goes</h2><p class="dim" style="margin-top:4px">${d.store ? `For this order only. ${esc(d.store)} isn’t told.` : 'For this order only.'}</p><div class="placef" style="margin-top:12px">${placeForm(d)}</div>
  ${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}<div class="acts"><button class="btn go" data-dosendto>Save</button><button class="btn" data-shut>Cancel</button></div>`;
const mayTo = o => o && !S.far && !limited() && ['ready', 'hold'].includes(o.status) && !o.label.state.startsWith('bo') && o.label.state !== 'buying' && !o.pieceOf && !o.joined;
const toLink = o => mayTo(o) && o.store !== 'hand' && o.store !== 'sample' ? `<p style="margin-top:6px"><button class="link sm" data-sendto="${o.id}">Change the address</button></p>` : '';
const handActs = o => o?.store === 'hand' && mayTo(o) ? `<button class="btn" data-handedit="${o.id}">Change it</button><button class="btn" data-handdrop="${o.id}">Delete it</button>` : '';
const handOpen = d => { S.dialog = { kind: 'hand', id: 0, typed: { country: 'US' }, lines: [], q: '', keep: false, bad: '', ...d }; draw(); };
const typedPlace = d => ({ ...Object.fromEntries(PLACE.map(k => [k, (d.typed[k] || '').trim()])), country: d.typed.country || 'US' });
Object.assign(A, {
  handnew() { handOpen({}); $('#k-name').focus(); },
  handedit(id) { const o = S.orders.find(x => x.id === +id); handOpen({ id: o.id, found: true, typed: { ...o.to, mail: o.mail || '', no: o.no, note: o.note, shipping: ((o.total - o.lines.reduce((n, l) => n + l.count * l.price, 0)) / 100 || '').toString() }, lines: o.lines.map(l => ({ item: l.item, name: l.name, count: l.count, paid: l.price ? (l.price / 100).toFixed(2) : '' })) }); },
  handdrop(id) { const o = S.orders.find(x => x.id === +id); S.dialog = { kind: 'handgone', id: o.id, no: o.no }; draw(); },
  async handgone() { const { id, no } = S.dialog; await call('hand_drop', { id }); S.dialog = null; A.none(); await again(); say(`${no} is deleted.`); },
  handwho(i) { const d = S.dialog, k = whoFits(d.typed.name)[i]; Object.assign(d.typed, k.to, k.mail ? { mail: k.mail } : {}); d.found = true; draw(); $('#handq')?.focus(); },
  handadd(id) { const d = S.dialog, i = find(+id), l = d.lines.find(l => l.item === +id); if (l) l.count++; else d.lines.push({ item: +id, name: i.name, count: 1, paid: +i.price ? (+i.price).toFixed(2) : '' }); d.q = ''; draw(); $('#handq').focus(); },
  handother() { const d = S.dialog; d.lines.push({ item: 0, name: d.q.trim(), count: 1, paid: '' }); d.q = ''; draw(); $('#handq').focus(); },
  handless(i) { S.dialog.lines.splice(i, 1); draw(); },
  handsave: () => inWindow(async d => {
    const id = await invoke('hand_make', { order: { id: d.id, no: d.typed.no || '', to: typedPlace(d), mail: (d.typed.mail || '').trim(), note: d.typed.note || '', shipping: cents(d.typed.shipping), keep: d.keep, lines: d.lines.map(l => { const p = l.item && find(l.item); return { item: l.item, name: p?.name || l.name, sku: p ? p.partNo || p.no : '', count: +l.count || 0, price: cents(l.paid) }; }) } });
    if (d.keep) S.settings.book = (await invoke('start')).settings.book;
    await getOrders(); S.dialog = null; S.view = 'orders'; S.tab = S.orders.find(o => o.id === id)?.status || 'ready'; S.picked.clear(); S.order = id; fresh(); draw(); say(d.id ? 'Saved.' : 'The order is in.');
  }),
  sendto(id) { const o = S.orders.find(x => x.id === +id); S.dialog = { kind: 'sendto', id: o.id, store: STORE[shopOf(o)] || '', found: true, typed: { ...o.to, country: o.to.country || 'US' }, bad: '' }; draw(); },
  dosendto: () => inWindow(async d => { await invoke('order_to', { id: d.id, to: typedPlace(d) }); await getOrders(); S.dialog = null; fresh(); draw(); say('It goes there now.'); }),
  async knowndrop(i) { const k = bookList()[i]; await call('known_drop', { name: k.to.name, zip: k.to.zip }); S.settings.book = JSON.stringify(bookList().filter((_, n) => n !== +i)); draw(); say('Out of the address book.'); },
});
D.handgone = d => `<h2>Delete ${esc(d.no)}?</h2><p style="margin-top:6px">It’s gone from the list for good.</p><div class="acts"><button class="btn go" data-handgone>Delete it</button><button class="btn" data-shut>Keep it</button></div>`;
const bookPanel = () => { const all = bookList(); return `${headed('Address book', 'Start typing a name in a new order, and the ones you kept come up.')}${all.length ? '' : '<p class="dim">Tick “Keep this address” in a new order, and it stands here.</p>'}
  ${all.length ? `<ul class="blist">${all.slice(0, 200).map((k, i) => `<li><div><b class="text">${esc(k.to.name)}</b><small>${esc([k.to.street1, [k.to.city, k.to.state].filter(Boolean).join(', '), k.mail].filter(Boolean).join('. '))}</small></div><button class="btn sq" data-knowndrop="${i}" aria-label="Take ${esc(k.to.name)} out">${icon('close')}</button></li>`).join('')}</ul>` : ''}`; };
// Both lists live on the Buyers page. Settings only leads there, for people who search for them.
BLOCKS.push({ group: 'Orders and packing', title: 'Buyers', more: true, words: 'customers address book contacts people saved addresses blocked blocklist blacklist fraud risky ban hold', html: () => `<div class="split">${headed('Address book and blocked buyers', 'Both stand on the Buyers page.')}<button class="btn" data-view="buyers">Open Buyers</button></div>` });
document.addEventListener('input', guard(async e => {
  const t = e.target, d = S.dialog;
  if (!d || !['hand', 'sendto'].includes(d.kind)) return;
  if (t.id === 'handq') { d.q = t.value; $('#handrows').innerHTML = handRows(d); }
  else if (t.id === 'k-name') { d.found = false; $('#whorows').innerHTML = whoRows({ ...d, typed: { ...d.typed, name: t.value } }); }
  else if (t.dataset.handn) d.lines[t.dataset.handn].count = Math.max(0, parseInt(t.value) || 0);
  else if (t.dataset.handp) d.lines[t.dataset.handp].paid = t.value;
  if (d.kind === 'hand') $('#handsum').textContent = money(handSum(t.dataset.key ? { ...d, typed: { ...d.typed, [t.dataset.key]: t.value } } : d));
}));
document.addEventListener('change', e => { const t = e.target; if ('handland' in t.dataset) S.dialog.typed.country = t.value; else if ('handkeep' in t.dataset) S.dialog.keep = t.checked; });
document.addEventListener('paste', e => {
  if (e.target.id !== 'k-name' || !['hand', 'sendto'].includes(S.dialog?.kind)) return;
  const text = e.clipboardData?.getData('text') || '';
  if (!/\n|\t/.test(text.trim())) return;
  e.preventDefault(); Object.assign(S.dialog.typed, readPlace(text)); Object.assign(S.dialog, { found: true, bad: '' }); draw(); say('Check that it’s all in the right place.');
});
document.addEventListener('keydown', e => { if (e.key === 'Enter' && e.target.id === 'handq') { e.preventDefault(); $('#handrows button')?.click(); } });
