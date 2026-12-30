'use strict';
// Shipping companies: the prices to pick from, addresses in doubt, and where parcels are.
const CARRIERS = { usps: 'USPS', ups: 'UPS', fedex: 'FedEx', dhl: 'DHL' };
const PLACES = { label: ['Label made', ''], moving: ['On its way', 'way'], out: ['Out for delivery', 'way'], delivered: ['Delivered', 'done'], problem: ['Problem', 'back'] };
const STILL = 5, GIVEUP = 45, DAY = 864e5;
Object.assign(S, { parcel: '', carriers: [], allRates: false });

const localTime = t => Date.parse(String(t || '').replace(' ', 'T'));
// A shipped order with a number that a carrier knows. Practice labels have none.
const onRoad = o => o.status === 'shipped' && !!o.label.tracking && !['practice', 'moved'].includes(o.label.state);
const placeNow = o => onRoad(o) ? o.track?.state || 'label' : '';
// The last scan, or the day of the label when nobody has scanned it.
const stoodFor = o => Math.floor((Date.now() - (localTime(o.track?.at) || localTime(o.label.at))) / DAY);
const stuck = o => ['label', 'moving', 'out'].includes(placeNow(o)) && stoodFor(o) >= STILL && Date.now() - localTime(o.label.at) < GIVEUP * DAY;
const PARCELS = [['going', 'Not there yet', o => ['label', 'moving', 'out'].includes(placeNow(o))], ['out', 'Out for delivery', o => placeNow(o) === 'out'], ['still', `Not moving for ${STILL} days`, stuck], ['problem', 'Problem', o => placeNow(o) === 'problem'], ['delivered', 'Delivered', o => placeNow(o) === 'delivered']];
const parcelOk = o => !S.parcel || o.status !== 'shipped' || PARCELS.find(p => p[0] === S.parcel)[2](o);
const placeWord = o => { const [t, c] = PLACES[placeNow(o)] || []; return !t ? '' : c ? `<span class="${c}"><span class="say">${t}</span></span>` : t; };
const comes = o => o.track?.due && !['delivered', 'problem'].includes(placeNow(o)) ? new Date(`${o.track.due}T12:00`) : null;
const parcelCell = o => o.label.state === 'moved' ? `<span class="dim">${esc(o.label.carrier) || 'Shipped'}</span><small>From ShipStation</small>` : !onRoad(o) ? '<span class="dim">No tracking</span>' : `${placeWord(o)}<small>${stuck(o) ? `Stuck ${many(stoodFor(o), 'day')}` : comes(o) ? `Expected <span>${nice(comes(o))}</span>` : o.track?.at ? nice(new Date(localTime(o.track.at))) : ''}</small>`;

const parcelPart = o => {
  if (o.status !== 'shipped' || o.label.state === 'practice') return '';
  // Bought at ShipStation. Whether it arrived is told there, or by the carrier.
  if (o.label.state === 'moved') return `<div class="sec"><h3>Parcel</h3><p>${esc(o.label.service || o.label.carrier) || 'Shipped'}${o.label.cost ? `, ${money(o.label.cost)}` : ''}</p>${o.label.tracking ? `<p class="text">${esc(o.label.tracking)}</p>` : ''}<p class="dim sm">Went out ${nice(new Date(localTime(o.shippedAt)))} at ShipStation. Its label and any return label are there.</p>${o.label.tracking && CARRIERS[carrierOf(o.label.carrier)] && !S.far ? `<div class="acts" style="margin-top:10px"><button class="btn" data-carrierpage="${o.id}">Open at ${CARRIERS[carrierOf(o.label.carrier)]}</button></div>` : ''}</div>`;
  const l = o.label, t = o.track, at = t && localTime(t.at), looked = t && age(t.looked);
  const box = `<div class="acts parcelno"><input id="parcelno" aria-label="Tracking number" placeholder="Tracking number" value="${l.state ? '' : esc(l.tracking)}" autocomplete="off" spellcheck="false"><button class="btn" data-parcelno="${o.id}">Save</button></div>`;
  if (!l.tracking) return o.store === 'sample' ? '' : `<div class="sec"><h3>Parcel</h3><p class="dim sm">Sent it some other way? Put its number in to follow it.</p>${box}</div>`;
  const known = CARRIERS[carrierOf(l.carrier)];
  return `<div class="sec"><h3>Parcel</h3><p class="place">${placeWord(o)}</p>${t?.what && t.what !== PLACES[placeNow(o)][0] ? `<p>${esc(t.what)}</p>` : placeNow(o) === 'label' ? '<p class="dim sm">Nobody has scanned it yet.</p>' : ''}
    ${at || t?.place ? `<p class="dim sm">${[esc(t.place), at ? esc(clockTime(at)) : ''].filter(Boolean).join(', ')}</p>` : ''}${comes(o) ? `<p class="sm">Expected ${comes(o).toLocaleDateString(undefined, { weekday: 'long', month: 'short', day: 'numeric' })}</p>` : ''}
    ${stuck(o) ? `<p class="warn sm" style="margin-top:8px">Not moving for ${many(stoodFor(o), 'day')}.</p>` : ''}
    <div class="acts" style="margin-top:10px"><button class="btn" data-lookfor="${o.id}"${S.seeking === o.id ? ' disabled' : ''}>${S.seeking === o.id ? 'Looking…' : 'Where is it'}</button>${known ? `<button class="btn" data-carrierpage="${o.id}">Open at ${known}</button>` : ''}</div>
    ${looked ? `<p class="dim sm" style="margin-top:8px">Looked ${looked === 'just now' ? looked : `${looked} ago`}.</p>` : ''}${l.state ? '' : box}</div>`;
};
const carrierOf = n => { const w = String(n || '').toLowerCase().split(/[ _-]/)[0]; return Object.keys(CARRIERS).find(k => k === w); };

// Home
const parcelCounts = () => {
  const all = S.orders.filter(onRoad); if (!all.length) return '';
  return `<section class="panel span12"><div class="top"><h2>Parcels</h2></div><div class="pcount">${PARCELS.slice(0, 4).map(([k, t, f]) => { const n = all.filter(f).length; return `<button data-parcels="${k}"><strong class="${n && k === 'problem' ? 'back' : ''}">${n && k === 'problem' ? `<span class="say">${n}</span>` : n}</strong><em>${t}</em></button>`; }).join('')}</div></section>`;
};

// The prices from every carrier, for the panel on the right of the orders.
const daysWord = c => c.days ? many(c.days, 'day') : 'Days not given';
const rateRow = (c, q) => `<button data-rate="${esc(c.key)}" aria-pressed="${c.key === q.picked}"><span><span class="svc">${esc(c.service)}</span><small>${[daysWord(c), c.cheapest && '<b>Cheapest</b>', c.quickest && '<b>Quickest</b>', c.swaps?.length && (c.swaps.length > 1 ? 'in other boxes' : `in the ${esc(c.swaps[0].to.name) || `${boxSides(c.swaps[0].to)} box`}`)].filter(Boolean).join(', ')}</small></span><span class="num">${money(c.total)}</span></button>`;
const ownList = q => q.own?.length ? `<div class="own"><p class="dim sm">USPS’s own prices, to compare</p>${q.own.map(c => `<div class="split sm"><span>${esc(c.service)}</span><span class="num">${money(c.total)}</span></div>`).join('')}</div>` : '';
const rateList = q => {
  const all = q.choices || []; if (all.length < 2) return '';
  // The first few, and always the marked ones and the picked one.
  const shown = S.allRates || all.length <= 6 ? all : all.filter((c, i) => i < 4 || c.quickest || c.key === q.picked);
  return `<div class="rates" role="group" aria-label="Prices">${shown.map(c => rateRow(c, q)).join('')}</div>${shown.length < all.length ? `<button class="link sm" data-allrates>Show all ${all.length} prices</button>` : ''}<div id="own">${ownList(q)}</div>`;
};
// The other box that a price is for, with the way back to the one that it was.
const swapPart = q => (q.swaps || []).map(x => `<div class="swap">${boxArt(x.to)}<p>${q.swaps.length > 1 ? `<small>${esc((S.orders.find(o => o.id === x.ids[0])?.lines || []).map(l => l.name).join(', '))}</small>` : ''}${swapLine(x)} <button class="link sm" data-keepbox="${x.ids}">Keep the ${boxSides(x.was)}</button></p></div>`).join('');
// For an order whose label is there already, so that it isn't packed in another box.
const boughtBox = list => { const c = list[0].carton; return c?.why === 'cheap' && list.every(o => o.label.state && o.key === list[0].key && o.carton?.why === 'cheap' && boxSides(o.carton) === boxSides(c)) ? `<div class="swap">${boxArt(c)}<p>${list.length > 1 ? 'These labels are' : 'The label is'} for the <b>${swapBox(c)}</b>${c.name ? '' : ' box'}.</p></div>` : ''; };
// Never waited for, and only when USPS is connected.
async function ownPrices(q, ids) {
  // They are for the box from before, so beside a price for another one they would only mislead.
  if (q.swaps?.length || !S.carriers.some(c => c.id === 'usps' && c.linked)) return;
  try { const own = await invoke('usps_prices', { ids }); if (S.quote?.id === q.id && own.length) { S.quote.own = own; const at = $('#own'); if (at) at.innerHTML = ownList(S.quote); } } catch { /* it is only to compare */ }
}

// An address that USPS would write another way, or doesn't know.
const addressText = a => [a.street1, a.street2, [[a.city, a.state].filter(Boolean).join(', '), a.zip].filter(Boolean).join(' ')].filter(Boolean).map(esc).join('<br>');
const doubts = list => list.filter(o => o.check).map(o => `<div class="dup"><b>${esc(o.check.why)}</b>${list.length > 1 ? `<p class="sm">Order ${esc(o.no)}</p>` : ''}
  <div class="two2" style="margin:8px 0 0">${`<div><small class="dim">From the store</small><p class="sm text">${addressText(o.to)}</p></div>`}${o.check.other ? `<div><small class="dim">From USPS</small><p class="sm text">${addressText(o.check.other)}</p></div>` : ''}</div>
  <div class="acts" style="margin-top:4px">${o.check.other ? `<button class="btn" data-takeaddress="${o.id}">Use the one from USPS</button>` : ''}<button class="btn" data-keepaddress="${o.id}">Keep the store’s</button></div></div>`).join('');

// Stores page
const carrierRows = () => S.carriers.map(c => `<section class="panel acc">${logo(c.id, true)}<div>${headed(`${c.name}, directly`, KEYS[c.id].what, 'h2')}${c.linked ? ok('Connected') : ''}</div>${c.linked ? `<button class="btn" data-disconnect="${c.id}">Disconnect</button>` : `<button class="btn" data-connect="${c.id}">Connect</button>`}${c.woe ? `<p class="warn woe">${esc(c.woe)}</p>` : ''}</section>`).join('');

Object.assign(A, {
  async rate(key) { const own = S.quote.own, q = await invoke('pick_rate', { quote: S.quote.id, key }); S.quote = { ...q, own }; draw(); },
  // The box from before. It counts as picked from then on, so no other one is tried for these things.
  async keepbox(ids) {
    const here = S.view === 'pack', x = ((here ? S.pack?.run?.quote : S.quote)?.swaps || []).find(x => String(x.ids) === ids), key = S.orders.find(o => o.id === x?.ids[0])?.key;
    if (!key) return;
    await call('carton', { key, long: x.was.long, wide: x.was.wide, high: x.was.high });
    if (here) return invoke('pack_do', { what: 'print' });
    fresh(); await getOrders(); await A.price();
  },
  allrates() { S.allRates = true; draw(); },
  async takeaddress(id) { await call('address_decide', { id: +id, take: true }); fresh(); await again(); say('The address is changed here. The store still has the old one.'); },
  async keepaddress(id) { await call('address_decide', { id: +id, take: false }); await again(); },
  async lookfor(id) {
    S.seeking = +id; draw();
    try { await invoke('track_now', { id: +id }); } finally { S.seeking = 0; await again(); }
  },
  async carrierpage(id) { await call('track_page', { id: +id }); },
  async parcelno(id) { await call('track_number', { id: +id, number: $('#parcelno').value }); await again(); if (S.orders.find(o => o.id === +id)?.label.tracking) say('Saved. Press Where is it to look for it.'); },
  parcels(k) { Object.assign(S, { view: 'orders', store: '', service: '', dueBy: '', oq: '', door: '', parcel: k }); A.tab('shipped'); },
});
