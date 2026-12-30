'use strict';
const { invoke } = window.__TAURI__.core;
// While nobody has said who they are, news from the app waits.
const listen = (what, f) => window.__TAURI__.event.listen(what, e => what !== 'crew' && locked() ? undefined : f(e));
const $ = q => document.querySelector(q);
const esc = s => String(s ?? '').replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`);
const squash = s => String(s).toLowerCase().replace(/[-.\s]/g, '');
// Setting up how a date or a number is written takes the browser longer than writing it, so each way is set up once.
const ways = new Map();
const wayOf = (kind, o) => { const k = kind.name + JSON.stringify(o); return ways.get(k) || ways.set(k, new kind(undefined, o)).get(k); };
const dateText = (d, o) => isNaN(d) ? String(d) : wayOf(Intl.DateTimeFormat, o).format(d), count = n => wayOf(Intl.NumberFormat, {}).format(n);
const many = (n, one, more = one + 's') => `${count(n)} ${n === 1 ? one : more}`;

const S = {
  view: 'home', q: '', item: 0, place: '', adding: false, draft: null, by: { brand: '', kind: '', stock: '' }, came: 'items', models: '', editing: false, looking: 0, more: false,
  items: [], trash: [], history: [], settings: {}, version: '', update: null, checked: '', checking: false,
  dialog: null, printers: null, busy: false,
  orders: [], tab: 'ready', store: '', oq: '', order: 0, picked: new Set(), group: true, quote: null, pricing: false, stores: [], postage: 'none', pack: null, voices: null, helper: null, span: 30, got: null,
};
let byId = {};
const find = id => { if (byId.of !== S.items || byId.n !== S.items.length) byId = { of: S.items, n: S.items.length, all: new Map(S.items.map(i => [i.id, i])) }; return byId.all.get(id); };
const blank = () => ({ id: 0, name: '', brand: '', kind: '', partNo: '', count: 1, place: '', notes: '', care: '', price: '', cost: '', weight: '', size: '', supplier: '', upc: '', asin: '', sku: '', alt: '', replaces: '', fits: '' });
const places = but => [...new Set(S.items.filter(i => i !== but).map(i => i.place).filter(Boolean))].sort((a, b) => a.localeCompare(b));
const shown = at => at ? at[0].toUpperCase() + at.slice(1) : at;

// Times come as 2026-12-28 15:12:00, already in this computer's time.
const when = (t, clock) => {
  const d = new Date(t.replace(' ', 'T'));
  const o = { month: 'short', day: 'numeric' };
  if (d.getFullYear() !== new Date().getFullYear()) o.year = 'numeric';
  return dateText(d, clock ? { ...o, hour: 'numeric', minute: '2-digit', ...hours() } : o);
};

// Calls run one after another, so quick typing can never be saved in the wrong order.
let line = Promise.resolve();
const call = (name, args) => {
  const run = line.then(() => invoke(name, args));
  line = run.catch(() => {});
  return run;
};
const guard = f => async (...a) => { try { return await f(...a); } catch (e) { say(String(e)); } };

let timer;
function say(text, o = {}) {
  $('#toast').innerHTML = `<div class="toast"><span>${esc(text)}</span>${o.label ? `<button data-label="${o.label}">Print label</button>` : ''}${o.view ? `<button data-view="${o.view}">${esc(o.go)}</button>` : ''}${o.page ? `<button data-page="${o.page}">${esc(o.go)}</button>` : ''}${o.undo ? '<button data-undo>Undo</button>' : ''}</div>`;
  clearTimeout(timer);
  timer = setTimeout(quiet, 9000);
}
const quiet = () => { $('#toast').innerHTML = ''; };

function take(all) {
  S.items = all.filter(i => !i.deleted);
  S.trash = all.filter(i => i.deleted);
}
async function reload() {
  take(await call('items'));
  if (S.item && !find(S.item)) { S.item = 0; if (S.view === 'part') S.view = S.came; }
  await past();
}
async function past() {
  S.history = S.item ? await call('history', { id: S.item }) : [];
}
function setting(key, value) {
  S.settings[key] = String(value);
  return call('set', { key, value: String(value) });
}

// Parts

// What stands in a box. Weights are kept in ounces, whatever they are typed in.
const boxed = (o, f) => f === 'weight' ? weightBox(+o.weight) : f === 'size' ? sidesBox(o.size) : o[f] ?? '';
const kept = (f, v) => f === 'count' ? v.replace(/\D/g, '').slice(0, 9) : f === 'price' || f === 'cost' ? v.replace(/[$,\s]/g, '') : f === 'weight' ? String(weightTyped(v) || '') : f === 'size' ? sidesTyped(v) : ['alt', 'replaces', 'fits'].includes(f) ? v.replace(/\s*\n\s*/g, ', ') : v;
const field = (o, f, label, cls = '', more = '') =>
  `<div class="f"><label for="f-${f}">${label}</label><input id="f-${f}" class="${cls}" data-f="${f}" value="${esc(boxed(o, f))}" autocomplete="off" spellcheck="false" ${more}></div>`;
const stepper = (id, value, attr, label) =>
  `<div class="step"><button data-${attr}="-1" aria-label="One less">−</button><input id="${id}" inputmode="numeric" value="${esc(value)}" aria-label="${label}"><button data-${attr}="1" aria-label="One more">+</button></div>`;
const known = f => [...new Set(S.items.map(i => i[f]).filter(Boolean))].sort(abc);
const suggest = (id, list) => `<datalist id="${id}">${list.map(p => `<option value="${esc(p)}">`).join('')}</datalist>`;
const F = {
  name: o => field(o, 'name', 'Name'),
  brand: o => field(o, 'brand', 'Brand', '', 'list="brands"') + suggest('brands', known('brand')),
  kind: o => field(o, 'kind', 'Type', '', 'list="kinds" placeholder="Drain pump"') + suggest('kinds', known('kind')),
  partNo: o => field(o, 'partNo', 'Part number', 'mono'),
  count: o => isKit(o) ? `<div class="f"><span class="dim lab">Count</span><span><b>${o.count.toLocaleString()}</b> <span class="dim sm">from the parts in the kit</span></span></div>` : `<div class="f"><label for="f-count">Count</label>${stepper('f-count', o.count, 'n', 'Count')}</div>`,
  place: o => field(o, 'place', 'Place', '', 'list="places" placeholder="Garage, workbench"') + suggest('places', places(o)),
  price: o => field(o, 'price', 'Price, $', '', 'inputmode="decimal" placeholder="0.00"'),
  supplier: o => field(o, 'supplier', 'Supplier', '', 'placeholder="Who you buy it from" list="suppliers"') + suggest('suppliers', known('supplier')),
  cost: o => field(o, 'cost', 'Cost, $', '', 'inputmode="decimal" placeholder="What you paid"'),
  size: o => field(o, 'size', inCm() ? 'Size, cm' : 'Size, in', '', 'placeholder="Length x width x height"'),
  weight: o => field(o, 'weight', inGrams() ? 'Weight, g' : 'Weight, oz', '', 'inputmode="decimal"'),
  notes: o => `<div class="f"><label for="f-notes" class="tall">Notes</label><textarea id="f-notes" data-f="notes" rows="3">${esc(o.notes)}</textarea></div>`,
  care: o => `<div class="f"><label for="f-care" class="tall">How to pack it</label><textarea id="f-care" data-f="care" rows="2" maxlength="1000" placeholder="It breaks, wrap it twice">${esc(o.care)}</textarea></div>`,
};
// Every number a part can go by. The first word is the field, then its name on the screen.
const NUMBERS = [['partNo', 'Part number'], ['alt', 'Other numbers', 'AP5650269, PS5136124'], ['replaces', 'Replaces', 'Older numbers'], ['upc', 'UPC', 'Under the bar code'], ['asin', 'ASIN', 'Amazon’s number'], ['sku', 'Your SKU']];
const listOf = v => String(v || '').split(',').map(x => x.trim()).filter(Boolean);
const under = o => [o.brand, o.kind].filter(Boolean).join(', ');

const dollars = v => v === '' || v == null || !(+v >= 0) ? null : Math.round(v * 100);
const gain = o => { const p = dollars(o.price), c = dollars(o.cost); return p == null || c == null ? null : p - c; };
const stockOf = o => +o.count <= 0 ? 'out' : +o.count <= +pref('lowAt') ? 'low' : '';
const stockWord = o => ({ out: '<small class="back"><span class="say">Out</span></small>', low: '<small class="ship"><span class="say">Low</span></small>' })[stockOf(o)] || '';

// How many of each part went out in the last 30 days, counted once for each new list of orders.
let soldCount = {};
const soldOf = id => {
  const today = day(new Date());
  if (soldCount.from !== S.orders || soldCount.today !== today) {
    soldCount = { from: S.orders, today, n: new Map() };
    const since = new Date(); since.setHours(0, 0, 0, 0); since.setDate(since.getDate() - 29);
    for (const o of S.orders) if (o.status !== 'cancelled' && !o.refunded && !o.resend && new Date(o.placed) >= since) for (const l of o.lines) if (l.item) soldCount.n.set(l.item, (soldCount.n.get(l.item) || 0) + l.count);
  }
  return soldCount.n.get(id) || 0;
};

const repeated = () => ['partNo', 'upc'].map(f => S.draft?.[f].trim() && S.items.find(i => [i.partNo, i.upc, ...listOf(i.alt)].some(n => n && bare(n) === bare(S.draft[f])))).find(Boolean);
const repeat = () => {
  const d = repeated();
  return d ? `<div class="dup"><b>You already have ${esc(d.partNo || d.upc)}.</b><p class="sm">${esc(d.name)}, ${d.count}${d.place ? ` in ${esc(d.place)}` : ''}.</p><button class="btn" data-more="${d.id}">Add ${+S.draft.count || 1} to that one</button></div>` : '';
};
const adder = () => `<div class="pane" id="side"><h2>Add item</h2><div id="dup">${repeat()}</div>${['name', 'brand', 'kind', 'partNo', 'count', 'place', 'price'].map(f => F[f](S.draft)).join('')}
  ${S.more ? NUMBERS.slice(1).map(([f, t, hint = '']) => field(S.draft, f, t, '', `placeholder="${hint}"`)).join('') + field(S.draft, 'fits', 'Fits models', '', 'placeholder="Model numbers"') + F.cost(S.draft) + F.supplier(S.draft) + F.weight(S.draft) + F.size(S.draft) : `<div class="f"><span></span><button class="btn" data-more-numbers="1">More numbers</button></div>`}${F.care(S.draft)}${F.notes(S.draft)}
  <div class="acts"><button class="btn go" id="save" data-save${S.draft.name.trim() ? '' : ' disabled'}>Save</button><button class="btn" id="next" data-next${S.draft.name.trim() ? '' : ' disabled'}>Save and add another</button><button class="btn" data-cancel>Cancel</button></div>
  <p class="dim sm" style="margin-top:10px">Only a name is needed. Fill in the rest any time.</p></div>`;
const past_ = () => S.history.map(h => `<li><span class="dim">${esc(when(h.at))}</span> ${esc(h.what)}</li>`).join('');
const facts = o => {
  const g = gain(o), fits = listOf(o.fits).length;
  return [['UPC', esc(o.upc)], ['Other numbers', esc(o.alt)], ['Your SKU', esc(o.sku)], ['Supplier', esc(o.supplier)], ['On its way', onWay(o.id) || ''], ['Kit of', isKit(o) ? many(sum(o.kit.map(p => p.count)), 'part') : ''], ['Profit', g == null ? '' : `${money(g)} each`], ['Sold in 30 days', soldOf(o.id)], ['Fits', fits ? many(fits, 'model') : '']].filter(([, v]) => v !== '').map(([k, v]) => `<div><dt>${k}</dt><dd class="text">${v}</dd></div>`).join('');
};
const doings = o => `<button class="btn" data-label="${o.id}">Print label</button>${o.onEbay ? '<button class="btn" data-view="ebay">On the eBay list</button>' : shopSites().some(s => s.id === 'ebay') ? '' : `<button class="btn" data-sell="${o.id}">Sell on eBay</button>`}<button class="btn" data-trash="${o.id}">Move to trash</button>`;
const detail = o => `<div class="pane" id="side"><div class="ptop"><button data-big="${o.id}" title="Bigger view" aria-label="Bigger view of ${esc(o.name)}">${photoOf(o, 'm')}</button><div><h2 id="title">${esc(o.name)}</h2><p class="dim sm" id="under">${esc(under(o))}</p><p class="dim sm mono text">${o.no}</p></div><button class="btn sq" data-close aria-label="Close" title="Close">${icon('close')}</button></div>
  <button class="btn wide" data-big="${o.id}">${icon('grow')}Bigger view</button>
  ${['count', 'place', 'partNo', 'price'].map(f => F[f](o)).join('')}<dl class="facts" id="facts">${facts(o)}</dl>${F.care(o)}${F.notes(o)}
  <div class="acts">${doings(o)}</div>${frontPart(o)}
  <h3 style="margin-top:20px">History</h3><ul class="hist" id="hist">${past_()}</ul></div>`;

// Looking for parts. A number is found with or without its dashes, spaces and leading zeros.
const abc = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' }).compare;
const bare = v => { const n = squash(v); return /^\d{11,14}$/.test(n) ? n.replace(/^0+/, '') : n; };
const numbersOf = i => [i.partNo, i.no, i.upc, i.asin, i.sku, ...listOf(i.alt), ...listOf(i.replaces), ...listOf(i.fits)].filter(Boolean);
// Worked out once for each part, and again after it was changed.
const index = new WeakMap();
const indexOf = i => { let x = index.get(i); if (!x) index.set(i, x = { all: [i.name, i.brand, i.kind, i.place, i.notes, i.care, ...numbersOf(i)].join('\n').toLowerCase(), tight: numbersOf(i).map(squash).join('\n') }); return x; };
// The part that goes by exactly this number: its own first, then the ones it is also known by.
const exactly = q => { const n = bare(q); if (n) for (const f of [i => [i.no], i => [i.partNo], i => [i.upc, i.asin, i.sku], i => listOf(i.alt), i => listOf(i.replaces)]) { const i = S.items.find(i => f(i).some(v => v && bare(v) === n)); if (i) return i; } };

const PART_SORTS = { name: 'name', brand: 'brand', kind: 'type', partNo: 'part number', place: 'place', count: 'count', price: 'price', profit: 'profit', sold: 'sold lately', new: 'newest', upc: 'UPC', sku: 'your SKU', asin: 'ASIN', fits: 'models it fits', weight: 'weight', cost: 'cost', supplier: 'supplier' };
const VALUE = { count: i => i.count, price: i => dollars(i.price), cost: i => dollars(i.cost), profit: gain, sold: i => soldOf(i.id), new: i => i.id, fits: i => listOf(i.fits).length || null, weight: i => +i.weight || null };
const sorting = () => { const [k, d] = (S.settings.itemSort || 'new-down').split('-'); return PART_SORTS[k] ? { by: k, down: d === 'down' } : { by: 'new', down: true }; };
const inOrder = list => {
  const { by, down } = sorting(), get = VALUE[by] || (i => i[by] || null), way = down ? -1 : 1, name = new Map(list.map(i => [i, get(i)]));
  // Whatever has nothing filled in goes last, both ways round.
  return [...list].sort((a, b) => { const x = name.get(a), y = name.get(b); return x == null || y == null ? (x == null) - (y == null) || abc(a.name, b.name) : (typeof x === 'number' ? x - y : abc(x, y)) * way || abc(a.name, b.name); });
};
const matches = () => {
  const words = S.q.toLowerCase().split(/\s+/).filter(Boolean).map(w => [w, bare(w) || w]), whole = bare(S.q), { brand, kind, stock } = S.by;
  return inOrder(S.items.filter(i => {
    if ((brand && i.brand !== brand) || (kind && i.kind !== kind) || (stock && stockOf(i) !== stock)) return false;
    if (!words.length) return true;
    const { all, tight } = indexOf(i);
    return words.every(([w, n]) => all.includes(w) || tight.includes(n)) || (whole && tight.includes(whole));
  }));
};
const COLUMNS = [
  ['name', 'Name', '', i => `<button class="nm">${esc(i.name)}</button><small>${esc(under(i))}</small>`],
  ['partNo', 'Part number', 'no', i => esc(i.partNo)],
  ['alt', 'Other numbers', 'no', i => listOf(i.alt).slice(0, 2).map(esc).join('<br>'), 1],
  ['upc', 'UPC', 'no', i => esc(i.upc)],
  ['asin', 'ASIN', 'no', i => esc(i.asin)],
  ['sku', 'Your SKU', 'no', i => esc(i.sku)],
  ['place', 'Place', '', i => esc(i.place)],
  ['fits', 'Fits', 'num', i => { const n = listOf(i.fits).length; return n ? many(n, 'model') : ''; }],
  ['weight', 'Weight', 'num', i => weightShown(+i.weight)],
  ['count', 'Count', 'num', i => i.count.toLocaleString() + stockWord(i)],
  ['price', 'Price', 'num', i => { const p = dollars(i.price); return p == null ? '' : money(p); }],
  ['profit', 'Profit', 'num', i => { const g = gain(i); return g == null ? '' : money(g); }],
  ['sold', 'Sold lately', 'num', i => soldOf(i.id) || '<span class="dim">0</span>'],
];
const heading = ([key, text, cls, , still]) => { const { by, down } = sorting(), on = by === key; return `<th class="c-${key} ${cls}"${on ? ` aria-sort="${down ? 'descending' : 'ascending'}"` : ''}${key === 'sold' ? ' title="In the last 30 days"' : key === 'profit' ? ' title="Price less cost, before postage and store fees"' : ''}>${still ? text : `<button data-sort="${key}">${text}${on ? (down ? ' ↓' : ' ↑') : ''}</button>`}</th>`; };
const filtered = () => S.by.brand || S.by.kind || S.by.stock;
// Only the first rows are drawn until someone scrolls down to the rest, so that searching stays quick.
const FIRST = 120;
let drawn = FIRST, foundNow = '';
const reach = id => { if (matches().findIndex(i => i.id === id) >= drawn) drawn = 500; };
const table = () => {
  const list = matches(), pics = pref('showImages') === '1';
  // A few hundred rows are plenty to look through. Searching reaches the rest.
  const more = drawn < 500 ? 0 : list.length - 500, count = $('#found');
  foundNow = list.length === S.items.length ? '' : `${list.length.toLocaleString()} of ${S.items.length.toLocaleString()}`;
  if (count) count.textContent = foundNow;
  return list.slice(0, drawn).map(i => `<tr data-i="${i.id}" class="${i.id === S.item && !S.adding ? 'on' : ''}">${pics ? `<td class="c-pic"><button data-big="${i.id}" tabindex="-1" title="Bigger view" aria-label="Bigger view of ${esc(i.name)}">${photoOf(i, '')}</button></td>` : ''}${COLUMNS.map(([k, , cls, show]) => `<td class="c-${k} ${cls}">${show(i)}</td>`).join('')}</tr>`).join('') +
    (more > 0 ? `<tr><td colspan="14" class="empty">And ${more.toLocaleString()} more. Search to narrow it down.</td></tr>` : '') ||
    `<tr><td colspan="14" class="empty">${S.q.trim() ? `Nothing matches “${esc(S.q)}”.` : 'Nothing here with these choices.'}${filtered() || S.q.trim() ? '<div class="acts"><button class="btn" data-everything>Show everything</button></div>' : ''}</td></tr>`;
};
const partTools = () => {
  const { by, down } = sorting(), pick = (key, none, list) => `<select data-by="${key}" id="by-${key}" aria-label="${none}"${S.by[key] ? ' class="set-on"' : ''}><option value="">${none}</option>${list.map(([v, t]) => `<option value="${esc(v)}"${v === S.by[key] ? ' selected' : ''}>${esc(t)}</option>`).join('')}</select>`;
  const same = f => known(f).map(v => [v, v]);
  return `<div class="ptools"><input id="q" type="search" placeholder="Search parts" value="${esc(S.q)}" aria-label="Search items" autocomplete="off" spellcheck="false">
    ${pick('brand', 'All brands', same('brand'))}${pick('kind', 'All types', same('kind'))}${pick('stock', 'Any count', [['low', 'Low'], ['out', 'Out']])}<span class="dim num" id="found">${foundNow}</span><span class="grow"></span>
    <select data-by="sort" id="by-sort" aria-label="Sort by">${Object.entries(PART_SORTS).filter(([k], n) => n < 10 || k === by).map(([k, t]) => `<option value="${k}"${k === by ? ' selected' : ''}>Sort by ${t}</option>`).join('')}</select><button class="btn sq" data-turn-sort="1" aria-label="${down ? 'Sorted from high to low. Turn around' : 'Sorted from low to high. Turn around'}" title="Turn the order around">${icon(down ? 'down' : 'up')}</button></div>`;
};

const CONDITIONS = [['1000', 'New'], ['1500', 'Open box'], ['3000', 'Used'], ['7000', 'For parts']];
const lacks = i => {
  const p = Number(i.price);
  return !(i.price && p >= 0.99 && p < 1e7) ? 'price' : !/^\d{1,10}$/.test(i.category) ? 'category number' : i.count < 1 ? 'count' : '';
};
const linked = id => S.stores.some(x => x.id === id && x.linked);
const selling = () => S.items.filter(i => i.onEbay);
const ebayNote = () => {
  const l = selling(), bad = l.filter(lacks);
  return !l.length ? '' : !bad.length ? `${many(l.length, 'item')} ready.` : bad.length === 1 ? `${bad[0].name} still needs a ${lacks(bad[0])}.` : `${bad.length} items still need something filled in.`;
};

const within = (i, p) => !p || i.place === p || i.place.startsWith(p + ',');

// Screens

const ptabs = () => `<div class="tabs">${[['items', 'List', S.items.length], ['places', 'Places'], ['arrive', 'Deliveries', coming().length || ''], ['count', 'Count'], ['ebay', 'eBay drafts', selling().length || '']].map(([k, t, n]) => `<button data-view="${k}" aria-pressed="${S.view === k}">${t}${n ? `<span>${n.toLocaleString()}</span>` : ''}</button>`).join('')}</div>`;

// The bigger view

// The order that the arrow keys go through: the list as it is now, or everything when this part isn't in it.
const turns = () => { const l = matches(), o = find(S.item); return l.includes(o) ? l : inOrder(S.items); };
const has = o => o.photo && o.photo !== 'none';
const shot = o => `<button class="pv-pic${has(o) ? ' real' : ''}" data-zoom${has(o) ? ' aria-label="Zoom in or out" title="Click to zoom in"' : ' tabindex="-1" aria-hidden="true"'}>${photoOf(o, 'full')}</button>${has(o) ? '' : `<p class="dim sm">${o.photo === 'none' ? 'No photo, so this is a drawing.' : 'No photo yet, so this is a drawing.'}</p>`}
  <div class="acts"><button class="btn" data-seek="${o.id}"${S.looking ? ' disabled' : ''}>${S.looking === o.id ? 'Looking…' : has(o) ? 'Find another photo' : 'Find a photo'}</button><button class="btn" data-mine="${o.id}">Use my own</button>${has(o) ? `<button class="btn" data-bare="${o.id}">Remove photo</button>` : ''}</div>`;
const gained = o => { const g = gain(o), p = dollars(o.price); return g == null ? '<span class="dim">Fill in price and cost</span>' : `<b>${money(g)}</b>${p ? ` <span class="dim sm">${pct(g, p)}% of the price, before postage and fees</span>` : ''}`; };
const modelRows = o => { const q = squash(S.models), l = listOf(o.fits).filter(m => !q || squash(m).includes(q)); return l.map(m => `<li>${esc(m)}</li>`).join('') || `<li class="dim">No model like that.</li>`; };
const models = o => {
  const n = listOf(o.fits).length;
  return S.editing ? `<textarea id="f-fits" data-f="fits" rows="6" aria-label="Model numbers">${esc(o.fits)}</textarea><p class="dim sm" style="margin-top:6px">Put a comma between the model numbers.</p>`
    : !n ? '<p class="dim">No models yet.</p>'
    : `${n > 12 ? `<input id="fq" type="search" placeholder="Find one of ${n.toLocaleString()} models" value="${esc(S.models)}" aria-label="Find a model" autocomplete="off" spellcheck="false">` : ''}<ul class="models text" id="mrows">${modelRows(o)}</ul>`;
};
// Eight weeks, the last one ending today.
const weeks = id => {
  const v = Array.from({ length: 8 }, (_, w) => { const from = new Date(); from.setHours(0, 0, 0, 0); from.setDate(from.getDate() - 7 * (8 - w) + 1); return { from, n: 0 }; });
  for (const o of S.orders) if (o.status !== 'cancelled' && !o.refunded && !o.resend) for (const l of o.lines) if (l.item === id) { const at = new Date(o.placed), w = v.findLast(x => at >= x.from); if (w) w.n += l.count; }
  const top = Math.max(...v.map(x => x.n));
  return top ? `<div class="weeks" role="img" aria-label="${v.map(x => `Week from ${nice(x.from)}: ${x.n}`).join(', ')}">${v.map(x => `<div data-tip="${x.n} sold in the week from ${nice(x.from)}"><b>${x.n || ''}</b><i style="height:${x.n / top * 76}px"></i><span>${nice(x.from)}</span></div>`).join('')}</div><p class="dim sm" style="margin-top:6px">Each bar is one week, from the day under it.</p>` : '<p class="dim" style="margin-top:4px">None sold in the last eight weeks.</p>';
};
const lastOrders = id => {
  const l = S.orders.filter(o => o.lines.some(l => l.item === id)).sort((a, b) => new Date(b.placed) - new Date(a.placed)), row = o => { const n = o.lines.filter(l => l.item === id); return `<button data-open="${o.id}"><span class="at">${logo(shopOf(o))}<span>${esc(o.no)}<br><span class="dim sm">${nice(new Date(o.placed))}, ${STATE[o.status][0].toLowerCase()}</span></span></span><span class="num">${money(sum(n.map(l => l.count * l.price)))}<br><span class="dim sm">${sum(n.map(l => l.count))} sold</span></span></button>`; };
  return l.length ? `<div class="rows">${l.slice(0, 6).map(row).join('')}</div>${l.length > 6 ? `<p class="dim sm">And ${many(l.length - 6, 'older order')}.</p>` : ''}` : '<p class="dim" style="margin-top:4px">No orders with this part yet.</p>';
};

const V = {
  items() {
    const side = S.adding ? adder() : S.item ? detail(find(S.item)) : '', n = COLUMNS.length;
    const list = S.items.length
      ? `<table class="parts"><thead><tr>${pref('showImages') === '1' ? '<th class="c-pic"><span class="gone">Picture</span></th>' : ''}${COLUMNS.map(heading).join('')}</tr></thead><tbody id="rows">${table()}</tbody></table>`
      : `<div class="empty"><p>Nothing here yet. Add your first item, or bring in a spreadsheet you already have.</p><div class="acts"><button class="btn go" data-new>Add item</button><button class="btn" data-import>Import spreadsheet</button>${S.far ? '' : '<button class="btn" data-switch>Move from ShipStation</button>'}</div></div>`;
    return `<div class="col${S.items.length ? ' three' : ''}"><div class="head"><h1>Products</h1>${ptabs()}<span class="grow"></span><button class="btn" data-import>Import spreadsheet</button><button class="btn go" data-new>Add item</button></div>${S.items.length ? partTools() : ''}
      <div class="${side ? 'two' : 'col'}" ${side ? '' : 'style="grid-template-rows:minmax(0,1fr)"'}><div class="pane flat partlist">${list}</div>${side}</div></div>`;
  },
  // Everything about one part, over the whole window.
  part() {
    const o = find(S.item), l = turns(), at = l.indexOf(o), own = (f, t, hint = '') => field(o, f, t, '', `placeholder="${hint}"`).replace('</div>', `<button class="btn sq" data-copy="${f}" aria-label="Copy ${esc(t)}" title="Copy">${icon('copy')}</button></div>`);
    const sec = (name, title, body, right = '') => `<section class="panel pv-${name}"><div class="split"><h2>${title}</h2>${right}</div>${body}</section>`;
    return `<div class="col"><div class="head pv-head"><button class="btn" data-leave>${icon('left')}Back</button><h1 id="title">${esc(o.name)}</h1><span class="grow"></span><span class="dim num">${at + 1} of ${l.length.toLocaleString()}</span><button class="btn sq" data-turn="-1" aria-label="The one before" title="The one before"${at < 1 ? ' disabled' : ''}>${icon('left')}</button><button class="btn sq" data-turn="1" aria-label="The next one" title="The next one"${at > l.length - 2 ? ' disabled' : ''}>${icon('right')}</button></div>
      <div class="pv"><div class="pv-left"><section class="panel" id="shot">${shot(o)}</section><section class="panel"><div class="acts" style="margin:0">${doings(o)}</div>${frontPart(o)}${o.sample ? '<p class="dim sm" style="margin-top:10px">This is a sample part. Some of its numbers are made up.</p>' : ''}</section></div>
      <div class="pv-right"><div class="pv-in"><div>
        ${sec('nums', 'Numbers', NUMBERS.map(n => own(...n)).join('') + `<div class="f"><span class="dim lab">OpenShip no.</span><span class="mono text">${o.no}</span><button class="btn sq" data-copy="no" aria-label="Copy the OpenShip number" title="Copy">${icon('copy')}</button></div>`)}
        ${sec('fits', 'Fits these models', `<div id="models">${models(o)}</div>`, `<button class="link" data-editing="1">${S.editing ? 'Done' : 'Change'}</button>`)}
        ${sec('about', 'About this part', F.name(o) + F.brand(o) + F.kind(o) + `<div class="f"><label for="f-condition">Condition</label><select id="f-condition" data-f="condition">${CONDITIONS.map(([v, t]) => `<option value="${v}"${v === (o.condition || '3000') ? ' selected' : ''}>${t}</option>`).join('')}</select></div>` + F.care(o) + F.notes(o))}
      </div><div>
        ${sec('stock', 'Stock and price', `<div class="pair">${['count', 'place', 'price', 'cost', 'weight', 'size', 'supplier'].map(f => F[f](o)).join('')}<div class="f"><span class="dim lab">Profit</span><span id="gain">${gained(o)}</span></div></div>${roomPart(o)}${serialRow(o)}`, `<span id="stock">${stockWord(o)}</span>`)}
        ${S.far && !isKit(o) ? '' : sec('kit', isKit(o) ? 'What’s in this kit' : 'Kit', kitRoom(o))}
        ${sec('sold', 'Sold lately', weeks(o.id), `<span class="dim num">${soldOf(o.id)} in 30 days</span>`)}
        ${sec('orders', 'Last orders', lastOrders(o.id))}
        ${sec('past', 'History', `<ul class="hist text" id="hist">${past_()}</ul>`)}
      </div></div></div></div></div>`;
  },
  places() {
    const count = p => S.items.filter(i => within(i, p)).length, none = S.items.filter(i => !i.place).length;
    // "Garage, shelf, top" is inside "Garage, shelf", which is inside "Garage", and each gets its own line.
    const all = [...new Set(places().flatMap(p => p.split(', ').map((_, n, l) => l.slice(0, n + 1).join(', '))))].sort((a, b) => {
      const [x, y] = [a.split(', '), b.split(', ')], n = x.findIndex((v, k) => v !== y[k]);
      return n < 0 ? -1 : n >= y.length ? 1 : x[n].localeCompare(y[n], undefined, { numeric: true, sensitivity: 'base' }) || (x[n] < y[n] ? -1 : 1);
    });
    const list = S.place === '-' ? S.items.filter(i => !i.place) : S.items.filter(i => within(i, S.place));
    const row = (p, text, n, deep) => `<button data-place="${esc(p)}" aria-pressed="${S.place === p}"${deep ? ` style="padding-left:${10 + deep * 18}px"` : ''}><span>${esc(text)}</span><span class="dim">${n}</span></button>`;
    return `<div class="col"><div class="head"><h1>Products</h1>${ptabs()}<span class="grow"></span><button class="btn go" data-new>Add item</button></div><div class="two tree2"><div class="pane tree">${row('', 'Everything', S.items.length)}${all.map(p => { const l = p.split(', '); return row(p, shown(l.at(-1)), count(p), l.length - 1); }).join('')}${none && all.length ? row('-', 'No place yet', none) : ''}</div>
      <div class="pane"><div class="split"><h2>${S.place === '-' ? 'No place yet' : esc(shown(S.place)) || 'Everything'}</h2><span class="acts" style="margin:0">${S.place && S.place !== '-' ? '<button class="btn" data-rename>Rename</button>' : ''}${list.length ? '<button class="btn" data-labels>Print these labels</button>' : ''}</span></div>
      <div class="rows">${list.slice(0, 500).map(i => `<button data-i="${i.id}"><span class="at">${pref('showImages') === '1' ? photoOf(i, '') : ''}<span>${esc(i.name)}<br><span class="dim sm">${esc([i.partNo, i.brand].filter(Boolean).join(', '))}</span></span></span><span class="num">${i.count.toLocaleString()}${stockWord(i)}</span></button>`).join('')}</div>${list.length ? '' : '<p class="empty">Nothing here yet.</p>'}${list.length > 500 ? `<p class="empty">And ${(list.length - 500).toLocaleString()} more.</p>` : ''}</div></div></div>`;
  },
  ebay() {
    const l = selling(), used = [...new Set(S.items.map(i => i.category).filter(Boolean))], off = l.length && !l.some(lacks) && !S.busy ? '' : ' disabled';
    return `<div class="col"><div class="head"><h1>Products</h1>${ptabs()}<span class="dim" id="note">${esc(ebayNote())}</span><span class="grow"></span><button class="btn${linked('ebay') ? '' : ' go'}" data-make data-ready${off}>Save file</button>${linked('ebay') ? `<button class="btn go" data-send data-ready${off}>${S.busy ? 'Sending…' : 'Send to eBay'}</button>` : ''}</div><div class="pane">
      ${linked('ebay') ? `<p class="dim linkbar">Your eBay account is linked. <button class="link" data-page="drafts">Open my drafts</button></p>`
        : '<div class="dup linkbar split"><span>Link your eBay account to send drafts straight there.</span><button class="btn" data-connect="ebay">Link eBay</button></div>'}
      <p style="max-width:680px">${linked('ebay') ? 'Fill in each row and press Send to eBay.' : 'Fill in each row, save the file, then upload it on eBay under Seller Hub, Reports.'} Everything arrives as a draft. Nothing is for sale until you publish it there.</p>
      ${l.length ? `<p class="dim" style="max-width:680px;margin-top:6px">eBay wants a category number for each item. <button class="link" data-page="categories">Look up category numbers</button></p>
      <table style="margin-top:12px"><thead><tr><th>Name</th><th class="num">Count</th><th style="width:128px">Condition</th><th style="width:128px">Category no.</th><th style="width:108px">Price, $</th><th style="width:100px"></th></tr></thead><tbody>${l.map(i => `<tr><td><b>${esc(i.name)}</b><div class="mono sm dim">${esc(i.partNo)}</div></td><td class="num">${i.count.toLocaleString()}</td>
        <td><select data-e="condition" data-id="${i.id}" aria-label="Condition of ${esc(i.name)}">${CONDITIONS.map(([v, t]) => `<option value="${v}"${v === (i.condition || '3000') ? ' selected' : ''}>${t}</option>`).join('')}</select></td>
        <td><input id="c-${i.id}" data-e="category" data-id="${i.id}" inputmode="numeric" list="used" value="${esc(i.category)}" autocomplete="off" aria-label="Category number for ${esc(i.name)}"></td>
        <td><input id="p-${i.id}" data-e="price" data-id="${i.id}" inputmode="decimal" placeholder="0.00" value="${esc(i.price)}" autocomplete="off" aria-label="Price for ${esc(i.name)}"></td>
        <td class="num"><button class="btn" data-unsell="${i.id}">Remove</button></td></tr>`).join('')}</tbody></table><datalist id="used">${used.map(c => `<option value="${esc(c)}">`).join('')}</datalist>` : '<p class="empty">Open an item and press Sell on eBay.</p>'}</div></div>`;
  },
};
const sizes = size => `<select id="size"><option value="small"${size === 'small' ? ' selected' : ''}>Label printer, 2¼ × 1¼ in</option><option value="sheet"${size === 'sheet' ? ' selected' : ''}>Sheet of 30, 2⅝ × 1 in</option></select>`;
const printers = () => !S.printers ? '<span class="dim">Looking…</span>' : !S.printers.length ? '<span class="dim">No printer found. You can still save labels as a PDF.</span>'
  : `<select id="printer">${S.printers.map(p => `<option${p === printer() ? ' selected' : ''}>${esc(p)}</option>`).join('')}</select>`;
const printer = () => S.printers?.includes(S.settings.printer) ? S.settings.printer : S.printers?.[0];

// Windows over the screen

const D = {
  label(d) {
    const o = find(d.ids[0]), all = d.ids.length > 1, size = S.settings.size || 'small';
    return `<h2>${all ? `Print ${many(d.ids.length, 'label')}` : 'Print label'}</h2><div class="stage ${size}">${d.svg || ''}</div>${all ? `<p class="dim sm">This is the first one, ${esc(o.name)}.</p>` : ''}
      <div class="set" style="grid-template-columns:130px minmax(0,1fr)"><label for="size">Label</label>${sizes(size)}<label for="each">${all ? 'Of each' : 'How many'}</label>${stepper('each', d.each, 'each', 'How many')}
      ${size === 'sheet' ? `<label for="first">First empty spot</label><input id="first" inputmode="numeric" value="${d.start}">` : ''}<label for="printer">Printer</label>${printers()}</div>
      <div class="acts"><button class="btn go" data-print${S.printers?.length ? '' : ' disabled'}>Print</button><button class="btn" data-pdf>Save as PDF</button><button class="btn" data-shut>Cancel</button></div>`;
  },
  import(d) {
    const names = ['Name', 'Brand', 'Part number', 'Count', 'Place', 'Notes', 'Type', 'UPC', 'Replaces', 'Fits models', 'Other numbers', 'Price', 'Cost', 'Supplier', 'SKU', 'Weight', 'Box length', 'Box width', 'Box height', 'Size', 'ASIN', 'How to pack it'];
    const one = f => `<div class="map"><label for="m-${f}">${names[f]}</label><select id="m-${f}" data-map="${f}"><option value="">Leave empty</option>${d.headers.map((h, c) => `<option value="${c}"${d.guess[f] === c ? ' selected' : ''}>${esc(h || `Column ${c + 1}`)}</option>`).join('')}</select><span class="dim sm">${esc(d.guess[f] == null ? '' : d.sample.map(r => r[d.guess[f]]).filter(Boolean).join(' / '))}</span></div>`;
    const rest = [...names.keys()].filter(f => !d.first.includes(f)), counted = d.guess[3] != null || d.guess[14] == null;
    return `<h2>Import spreadsheet</h2><p class="dim">${many(d.rows, 'row')}. Check that each line shows the right column.</p>${d.headers.some(h => /^(warehouselocation|fillsku|useproductname)$/i.test(h)) ? '<p class="warn sm swhint">This file is from ShipStation. Tags, addresses and past shipments can come along too. <button class="link" data-switch>Move everything at once</button></p>' : ''}
      ${d.first.map(one).join('')}
      ${rest.length ? fold('import/rest', 'Not in this file', many(rest.length, 'column'), rest.map(one).join('')) : ''}
      ${!counted ? '<p class="dim sm" style="margin-top:12px">This file has no counts, so what you have stays as it is and new parts start at 0. Weights and boxes come along.</p>' : S.items.length ? `<h3 style="margin-top:18px">If an item is already in your list</h3>${[['skip', 'Leave mine as it is'], ['replace', 'Use the count from the spreadsheet'], ['add', 'Add the counts together']].map(([v, t]) => `<div class="ck"><input type="radio" name="rep" id="r-${v}" value="${v}"${d.repeat === v ? ' checked' : ''}><label for="r-${v}">${t}</label></div>`).join('')}` : ''}
      <div class="acts"><button class="btn go" data-doimport${d.guess[0] == null && d.guess[2] == null ? ' disabled' : ''}>Import</button><button class="btn" data-shut>Cancel</button></div>`;
  },
  skipped: d => `<h2>${esc(d.text)}</h2><p style="margin-top:8px">${many(d.bad.length, 'row was', 'rows were')} left out:</p><ul class="hist text">${d.bad.slice(0, 200).map(b => `<li>${esc(b)}</li>`).join('')}</ul><div class="acts"><button class="btn go" data-shut>OK</button></div>`,
  backups: d => `<h2>Restore a backup</h2><p class="dim">Your list goes back to how it was then. How it is now is backed up first.</p><div class="rows">${d.list.map(b => {
    const [day, clock, ...why] = b.split(' ');
    const t = clock ? `${day} ${clock.slice(0, 2)}:${clock.slice(2, 4)}:00` : `${day} 00:00:00`;
    return `<div><span>${esc(when(t, clock))}${why.length ? `, ${esc(why.join(' '))}` : ''}</span><button class="btn" data-restore="${esc(b)}">Restore</button></div>`;
  }).join('')}</div><div class="acts"><button class="btn" data-shut>Cancel</button></div>`,
  rename: d => `<h2>Rename ${esc(shown(S.place))}</h2><div class="f" style="margin-top:14px"><label for="to">New name</label><input id="to" value="${esc(d.to)}" autocomplete="off" spellcheck="false"></div>
    <p class="dim sm" style="margin-top:10px">${many(S.items.filter(i => within(i, S.place)).length, 'item')} will show the new name. Labels you already printed keep the old one.</p>
    <div class="acts"><button class="btn go" data-dorename>Rename</button><button class="btn" data-shut>Cancel</button></div>`,
  bin: () => `<h2>Trash</h2><p class="dim">Things stay here for 30 days.</p>${S.trash.length ? `<div class="rows">${S.trash.map(i => `<div><span>${esc(i.name)} <span class="dim sm">${esc(when(i.deleted))}</span></span><button class="btn" data-back="${i.id}">Put back</button></div>`).join('')}</div>` : '<p class="empty">The trash is empty.</p>'}<div class="acts"><button class="btn" data-shut>Close</button></div>`,
};

let drawnAt = '', drawnFor = '';
function draw() {
  const a = document.activeElement?.id, at = a && 'selectionStart' in document.activeElement ? [document.activeElement.selectionStart, document.activeElement.selectionEnd] : null;
  const from = document.body.dataset.view, tops = [...document.querySelectorAll('.pane,.page,.side,.pv-right')].map(p => p.scrollTop);
  const wait = S.orders.filter(o => o.status === 'ready').length, few = document.body.classList.toggle('few', limited()), bad = [...S.stores, ...S.carriers].filter(x => x.woe).length, own = v => ['items', 'places', 'arrive', 'count', 'ebay', 'part'].includes(v) ? 'items' : v === 'news' ? 'inbox' : v === 'switch' ? 'stores' : v;
  if (hopping && $('#nav').firstChild) $('#nav').replaceChildren($('#nav').firstChild); else $('#nav').innerHTML = `<button class="name" data-hop>${LOGO}OpenShip</button>`;
  if (!hopping) pose(0);
  $('#nav').insertAdjacentHTML('beforeend', [['home', 'Home', 'home'], ['orders', 'Orders', 'list'], ['pack', 'Pack', 'box'], ...(inboxShown() ? [['inbox', 'Inbox', 'mail']] : []), ['items', 'Products', 'tag'], ['reports', 'Reports', 'chart'], ['stores', 'Stores', 'link'], ...(devicesTab() ? [['devices', 'Devices', 'phone']] : []), ['set', 'Settings', 'gear'], ['more', 'More', 'more']].filter(x => !few || !CLOSED.includes(x[0]))
      .map(([k, t, i]) => `<button data-view="${k}"${own(S.view) === k || k === 'more' && ['reports', 'stores', 'switch', 'devices', 'set'].includes(S.view) ? ' aria-current="page"' : ''}>${icon(i)}<span>${t}</span>${k === 'orders' && wait ? `<i aria-label="${wait} to ship">${wait}</i>` : k === 'inbox' && unread() ? `<i aria-label="${unread()} not read">${unread()}</i>` : k === 'stores' && bad ? `<i class="bad" aria-label="${bad} needs you">${bad}</i>` : ''}</button>`).join('') +
    crewButton() + (S.update ? `<div class="up"><p class="sm">Version ${esc(S.update)} is ready.</p><button class="btn" data-install>Restart now</button></div>` : ''));
  // What draw's helpers have added since goes first, because it isn't in the new page.
  const same = placeKey() === drawnAt; drawnAt = placeKey();
  if (same) { for (const x of $('#main').querySelectorAll('.grip,.backbar,.goback,.pickbar')) x.remove(); morph($('#main'), V[S.view]()); }
  else $('#main').innerHTML = V[S.view]();
  if (from === S.view) document.querySelectorAll('.pane,.page,.side,.pv-right').forEach((p, i) => { p.scrollTop = tops[i] || 0; });
  document.body.dataset.view = S.view;
  const inside = S.dialog ? `<div class="veil"><div class="dlg${['import', 'books', 'connect', 'guide', 'monitors', 'stock', 'linkall', 'joins', 'split', 'resend', 'picks', 'weights', 'sendback', 'customs', 'guess', 'boxes', 'rules', 'rule', 'kit', 'mail', 'mailedit', 'front', 'frontmany', 'newletter', 'mailpic', 'news', 'newnews', 'newsyes', 'folk', 'hand'].includes(S.dialog.kind) ? ' big' : ''}" role="dialog" aria-modal="true">${D[S.dialog.kind](S.dialog)}</div></div>` : '';
  if (inside && S.dialog.kind === drawnFor) morph($('#dlg'), inside); else $('#dlg').innerHTML = inside;
  drawnFor = S.dialog?.kind;
  $('#app').inert = !!S.dialog;
  const el = a && document.getElementById(a);
  if (el && !el.closest('[inert]')) {
    el.focus();
    if (at?.[0] != null) try { el.setSelectionRange(...at); } catch { /* not a text box */ }
  }
}

// Labels

const job = () => {
  const d = S.dialog;
  return { labels: { ids: d.ids, each: Math.max(1, Math.min(500, parseInt(d.each) || 1)), size: S.settings.size || 'small', start: Math.max(1, Math.min(30, parseInt(d.start) || 1)) } };
};
async function openLabels(ids) {
  S.dialog = { kind: 'label', ids, each: 1, start: S.settings.nextSpot || 1, svg: '' };
  S.dialog.svg = await call('preview', job());
  draw();
  $('#each').focus();
  await findPrinters();
}
async function findPrinters() {
  S.printers = await invoke('printers');
  draw();
}
async function printed(j) {
  const n = j.ids.length * j.each;
  if (j.size === 'sheet') await setting('nextSpot', (j.start - 1 + n) % 30 + 1);
  S.dialog = null;
  draw();
  return n;
}
async function printNow() {
  const { labels } = job();
  await call('print', { labels, printer: printer() });
  if (S.settings.printer !== printer()) await setting('printer', printer());
  const n = await printed(labels);
  say(`${many(n, 'label')} sent to the printer.`);
}

// Clicks

const change = async (id, values) => {
  const i = find(id);
  Object.assign(i, values);
  index.delete(i);
  // A copy, taken now: more may be typed before this one's turn comes. For the same reason the answer isn't put back.
  if (i.name.trim() && i.count !== '') await call('save', { item: { ...i }, only: Object.keys(values) });
};
const open = async id => { S.item = id; S.adding = false; S.view = 'items'; reach(id); await past(); draw(); $('#side')?.scrollTo(0, 0); };

// Shows what changed around the boxes, and leaves the boxes themselves alone while someone types.
function freshen() {
  const o = find(S.item), put = (q, html) => { const e = $(q); if (e) e.innerHTML = html; };
  if (S.view === 'items') put('#rows', table());
  if (!o || S.adding) return;
  put('#title', esc(o.name)); put('#under', esc(under(o))); put('#facts', facts(o)); put('#gain', gained(o)); put('#stock', stockWord(o)); put('#hist', past_());
}
// A photo came, changed or went.
const photoIs = async id => { await newPhoto(id); if (S.view === 'part' && S.item === id) $('#shot').innerHTML = shot(find(id)); };
listen('photo', guard(e => photoIs(e.payload)));

const A = {
  new() { S.draft ||= blank(); S.view = 'items'; S.adding = true; quiet(); draw(); $('#f-name').focus(); },
  cancel() { S.draft = null; S.adding = false; draw(); },
  // A press hands over its event as well, so only a plain yes means that another one follows.
  async save(_, more) {
    const again = more === true;
    if (!S.draft?.name.trim()) return;
    const i = await call('add', { item: { ...S.draft, count: +S.draft.count || 0 } });
    // Things put away together usually go in the same place, so the next one starts there.
    Object.assign(S, { draft: again ? { ...blank(), place: i.place } : null, adding: !!again, item: i.id, q: '', by: { brand: '', kind: '', stock: '' } });
    await reload(); draw();
    if (again) { $('#side').scrollTo(0, 0); $('#f-name').focus(); }
    say(`${i.name} is saved.`, { label: i.id, undo: true });
  },
  next: () => A.save(0, true),
  async more(id) {
    const by = +S.draft.count || 1;
    await call('raise', { id: +id, by });
    Object.assign(S, { draft: null, adding: false, item: +id });
    await reload(); draw();
    say(`${find(+id).name}: you now have ${find(+id).count.toLocaleString()}.`, { undo: true });
  },
  async view(v) { S.view = v; quiet(); draw(); $('#main').scrollTop = 0; if (later) freshOrders(); await entered(v); },
  i: id => open(+id),
  close() { S.item = 0; draw(); },
  async sort(k) {
    const { by, down } = sorting(), flip = by === k ? !down : ['sold', 'profit', 'new'].includes(k);
    const kept = setting('itemSort', k === 'new' && flip ? '' : k + (flip ? '-down' : ''));
    draw(); await kept;
  },
  turnSort: () => A.sort(sorting().by),
  everything() { S.q = ''; S.by = { brand: '', kind: '', stock: '' }; draw(); $('#q').focus(); },
  moreNumbers() { S.more = true; draw(); $('#f-alt').focus(); },
  async big(id) {
    if (S.view !== 'part') S.came = S.view;
    Object.assign(S, { item: +id, adding: false, view: 'part', models: '', editing: false });
    quiet(); await past(); draw(); scrollTo(0, 0);
  },
  leave() { S.view = S.came; reach(S.item); draw(); $('#rows .on')?.scrollIntoView({ block: 'nearest' }); },
  async turn(by) {
    const l = turns(), to = l[l.findIndex(i => i.id === S.item) + +by];
    if (to) { await A.big(to.id); $('.pv-right').scrollTop = 0; }
  },
  zoom(_, e) { const p = $('.pv-pic.real'); if (p?.querySelector('img')) { p.classList.toggle('near'); aim(e); } },
  async seek(id) {
    const o = find(S.looking = +id), here = () => { if (S.view === 'part' && S.item === +id) $('#shot').innerHTML = shot(find(+id)); };
    here();
    // Not in line with the rest, since it looks on the web.
    try {
      await line;
      const got = await invoke('photo_find', { id: +id });
      if (got) await newPhoto(+id);
      say(got ? `Found a photo for ${o.name}.` : `No photo found for ${o.partNo || o.name}. You can use your own.`);
    } finally { S.looking = 0; here(); }
  },
  async mine(id) { if (await call('photo_pick', { id: +id })) await photoIs(+id); },
  async bare(id) { await call('photo_drop', { id: +id }); await photoIs(+id); },
  async copy(f) {
    const v = find(S.item)[f];
    if (!v) return say('There is no number to copy yet.');
    try { await navigator.clipboard.writeText(v); }
    catch { const t = Object.assign(document.createElement('textarea'), { value: v }); document.body.append(t); t.select(); document.execCommand('copy'); t.remove(); }
    say(`Copied ${v}.`);
  },
  editing() { S.editing = !S.editing; S.models = ''; draw(); if (S.editing) $('#f-fits').focus(); },
  place(p) { S.place = p; draw(); },
  async n(by) {
    const o = S.adding ? S.draft : find(S.item), count = Math.max(0, (+o.count || 0) + +by);
    $('#f-count').value = count;
    if (S.adding) { o.count = count; $('#dup').innerHTML = repeat(); return; }
    await change(o.id, { count });
    await past(); freshen();
  },
  async trash(id) {
    const { name } = find(+id);
    await call('trash', { id: +id, away: true });
    await reload(); draw();
    say(`${name} is in the trash.`, { undo: true });
  },
  async back(id) { await call('trash', { id: +id, away: false }); await reload(); draw(); },
  bin() { S.dialog = { kind: 'bin' }; draw(); },
  async undo() {
    quiet(); await call('undo'); await reload();
    if (S.place && S.place !== '-' && !S.items.some(i => within(i, S.place))) S.place = '';
    draw();
  },
  async sell(id) { const i = find(+id); await change(+id, { onEbay: true, condition: i.condition || '3000' }); S.view = 'ebay'; quiet(); draw(); document.getElementById(`${i.category ? 'p' : 'c'}-${id}`).focus(); },
  async unsell(id) { await change(+id, { onEbay: false }); draw(); },
  async make() { const n = await call('ebay'); if (n != null) say(`Saved ${many(n, 'item')}. Next, upload the file on eBay.`, { page: 'upload', go: 'Open eBay' }); },
  async send() {
    S.busy = true; quiet(); draw();
    try {
      // Not in line with the rest, since eBay can take most of a minute.
      await line;
      const n = await invoke('ebay_send');
      say(n == null ? 'eBay has your drafts and is still working on them.' : `${many(n, 'draft')} on eBay. Add photos and shipping there, then publish.`, { page: 'drafts', go: 'Open my drafts' });
    } finally { S.busy = false; await reload(); draw(); }
  },
  page: page => call('open_page', { page }),
  label: id => { quiet(); return openLabels([+id]); },
  labels: () => openLabels(S.items.filter(i => S.place === '-' ? !i.place : within(i, S.place)).map(i => i.id)),
  rename() { S.dialog = { kind: 'rename', to: S.place }; draw(); $('#to').focus(); $('#to').select(); },
  async dorename() {
    const to = S.dialog.to.split(',').map(p => p.trim()).filter(Boolean).join(', '), from = S.place;
    if (!to) return $('#to').focus();
    S.dialog = null;
    if (to === from) return draw();
    await call('rename_place', { from, to });
    S.place = to;
    await reload(); draw();
    say(`${shown(from)} is now ${shown(to)}.`, { undo: true });
  },
  each(by) { S.dialog.each = Math.max(1, (parseInt(S.dialog.each) || 1) + +by); $('#each').value = S.dialog.each; },
  print: printNow,
  async pdf() { const { labels } = job(); if (await call('save_labels', { labels })) { await printed(labels); say('Labels saved. Print the PDF at actual size.'); } },
  shut() { S.dialog = null; draw(); },
  hop,
  async import() { const s = await call('pick_sheet'); if (s) { S.dialog = { kind: 'import', repeat: 'skip', ...s, guess: Array.from({ length: 21 }, (_, n) => s.guess[n] ?? null) }; S.dialog.first = [...new Set([0, 2, 3, ...S.dialog.guess.keys()])].filter(f => [0, 2, 3].includes(f) || S.dialog.guess[f] != null).sort((a, b) => a - b); draw(); } },
  async doimport() {
    const d = S.dialog, r = await call('import', { cols: d.guess, repeat: d.repeat });
    const text = [`${many(r.added, 'item')} added`, r.changed && `${r.changed.toLocaleString()} updated`, r.skipped && `${r.skipped.toLocaleString()} already there`, r.boxes && `${many(r.boxes, 'box', 'boxes')} remembered`].filter(Boolean).join(', ') + '.';
    S.dialog = r.bad.length ? { kind: 'skipped', text, bad: r.bad } : null;
    S.view = 'items';
    await reload(); draw();
    if (r.added + r.changed) say(text, { undo: true }); else if (!r.bad.length) say(text);
  },
  async export() { const n = await call('export'); if (n != null) say(`Saved ${many(n, 'item')}.`); },
  async backups() { S.dialog = { kind: 'backups', list: await call('backups') }; draw(); },
  async restore(name) { await call('restore', { name }); Object.assign(S, { dialog: null, item: 0, draft: null, adding: false, order: 0 }); S.picked.clear(); await start(); say('Your backup is back.'); },
  async check() {
    S.checking = true; S.checked = 'Checking…'; draw();
    // Not in line with the rest, since a download can take a while.
    try { S.update = await invoke('check_update'); S.checked = S.update ? '' : 'You have the newest version.'; } catch (e) { S.checked = String(e); }
    S.checking = false; draw();
  },
  async install() { say('Updating…'); await call('install_update'); },
};
document.addEventListener('click', guard(async e => {
  if (e.target.closest('td.ck')) return;
  const t = e.target.closest('button:not(.nm),tr[data-i],tr[data-o],tr[data-pickgroup],tr[data-behind]');
  if (!t || t.disabled) return;
  const [k, v] = Object.entries(t.dataset)[0] || [];
  if (A[k]) await A[k](v, e);
}));

document.addEventListener('input', guard(async e => {
  const t = e.target, f = t.dataset.f || (t.id === 'f-count' && 'count');
  if (t.id === 'q') { S.q = t.value; if (S.items.length) { drawn = FIRST; $('.partlist').scrollTop = 0; $('#rows').innerHTML = table(); } }
  else if (t.id === 'fq') { S.models = t.value; $('#mrows').innerHTML = modelRows(find(S.item)); }
  else if (t.dataset.by === 'sort') await A.sort(t.value);
  else if (t.dataset.by) { S.by[t.dataset.by] = t.value; drawn = FIRST; draw(); }
  else if (t.id === 'each') S.dialog.each = t.value;
  else if (t.id === 'first') S.dialog.start = t.value;
  else if (t.id === 'to') S.dialog.to = t.value;
  else if (t.dataset.key) S.dialog.typed[t.dataset.key] = t.value;
  else if (await typed(t)) return;
  else if (t.id === 'printer') await setting('printer', t.value);
  else if (t.id === 'size') { await setting('size', t.value); if (S.dialog) S.dialog.svg = await call('preview', job()); draw(); }
  else if (t.name === 'rep') S.dialog.repeat = t.value;
  else if (t.dataset.map) { S.dialog.guess[t.dataset.map] = t.value === '' ? null : +t.value; draw(); }
  else if (t.dataset.e) {
    const { e: key, id } = t.dataset;
    await change(+id, { [key]: key === 'price' ? t.value.replace(/[$,\s]/g, '') : t.value.trim() });
    $('#note').textContent = ebayNote();
    document.querySelectorAll('[data-ready]').forEach(b => { b.disabled = selling().some(lacks); });
  } else if (f) {
    const v = kept(f, t.value);
    if (f === 'count' && v !== t.value) t.value = v;
    if (S.adding) {
      S.draft[f] = v;
      $('#save').disabled = $('#next').disabled = !S.draft.name.trim();
      $('#dup').innerHTML = repeat();
    } else if (!(f === 'count' && v === '') && !(f === 'name' && !v.trim())) {
      await change(S.item, { [f]: f === 'count' ? +v : v });
      freshen();
    }
  }
}));
// Leaving a box: show what was really kept, and its line in the history.
document.addEventListener('change', guard(async e => {
  const t = e.target, f = t.dataset.f || (t.id === 'f-count' && 'count'), id = S.item;
  if (!f || S.adding || !id) return;
  await line;
  const now = (await call('items')).find(i => i.id === id);
  if (!now || S.item !== id) return;
  if (!t.isConnected || document.activeElement !== t) {
    find(id)[f] = now[f];
    index.delete(find(id));
    if (t.isConnected) t.value = boxed(now, f);
  }
  // Another part number can mean another photo.
  if (find(id)?.photo !== now.photo) await photoIs(id);
  await past();
  if (S.item === id && !S.adding) freshen();
}));
document.addEventListener('keydown', guard(async e => {
  const cmd = e.ctrlKey || e.metaKey;
  if (e.key === 'Escape') { if (S.dialog) A.shut(); else if (S.view === 'part') { if ($('.pv-pic.near')) A.zoom(); else A.leave(); } else if (S.adding && S.view === 'items') A.cancel(); else if (S.item && S.view === 'items') A.close(); }
  else if (cmd && e.key === 'f' && !S.dialog) { e.preventDefault(); if (S.view !== 'items' && !$('#oq')) { S.view = 'items'; draw(); } const q = $('#oq') || $('#q'); q.focus(); q.select(); }
  else if (cmd && e.key === 'n' && !S.dialog) { e.preventDefault(); A.new(); }
  else if (e.key === 'Enter' && S.adding && e.target.matches('#side input')) { e.preventDefault(); await A.save(); }
  else if (e.key === 'Enter' && e.target.id === 'to') await A.dorename();
  else if (e.key === 'Enter' && e.target.dataset.key) { e.preventDefault(); $('#dlg .go')?.click(); }
  else if (e.key === 'Enter' && e.target.id === 'q') {
    // A scanner types the number on a label and presses Enter. The text stays picked, ready for the next scan.
    const l = matches(), i = exactly(S.q) || (l.length === 1 && l[0]);
    if (i) { await open(i.id); $('#q').select(); }
  } else if (e.key === 'Enter' && S.view === 'items' && S.item && !S.adding && !S.dialog && e.target === document.body) await A.big(S.item);
  else if (e.key.startsWith('Arrow') && S.view === 'part' && !S.dialog && !cmd && !e.altKey && !e.target.matches('input,select,textarea')) {
    e.preventDefault();
    if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') await A.turn(e.key === 'ArrowRight' ? 1 : -1);
    else $('.pv-right').scrollBy(0, e.key === 'ArrowDown' ? 90 : -90);
  } else if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && S.view === 'items' && !S.dialog && (e.target.id === 'q' || e.target.matches('body,.nm'))) {
    const l = matches().slice(0, 500), at = l.findIndex(i => i.id === S.item && !S.adding), to = at < 0 ? 0 : at + (e.key === 'ArrowDown' ? 1 : -1);
    e.preventDefault();
    if (l[to]) { await open(l[to].id); $('#rows .on')?.scrollIntoView({ block: 'nearest' }); }
  }
}));
document.addEventListener('scroll', e => { const l = e.target; if (drawn < 500 && l.classList?.contains('partlist') && l.scrollTop + l.clientHeight * 2 > l.scrollHeight) { drawn = 500; $('#rows').innerHTML = table(); } }, true);
// Zoomed in, the photo follows the mouse.
const aim = e => { const p = $('.pv-pic.near'), i = p?.querySelector('img'); if (!i || !e?.clientX) return; const r = p.getBoundingClientRect(); i.style.transformOrigin = `${(e.clientX - r.left) / r.width * 100}% ${(e.clientY - r.top) / r.height * 100}%`; };
document.addEventListener('mousemove', aim);
// The browser underneath has its own menu and reload, which make no sense in an app.
document.addEventListener('contextmenu', e => { if (!e.target.matches('input,textarea,.text,.text *')) e.preventDefault(); });
