'use strict';
// Orders: a list on the left, and on the right everything needed to ship what is picked.
const thing = l => `${l.count > 1 ? `${l.count} × ` : ''}${l.name}${l.options ? `, ${l.options}` : ''}`;
const units = o => sum(o.lines.map(l => l.count));
const partOf = l => l.partNo || find(l.item)?.partNo || l.sku || '';
const placeOf = l => l.place || find(l.item)?.place || '';
// What an order weighs: what was typed for its box, or what the parts in it add up to.
const weighs = o => {
  if (o.parcel?.ounces) return { oz: o.parcel.ounces, sure: true };
  const each = o.lines.map(l => (parseFloat(find(l.item)?.weight) || 0) * l.count);
  return { oz: each.length && each.every(Boolean) ? sum(each) : 0, sure: false };
};
// What the parts cost, in cents, or null when that isn't known for every one of them.
const costOf = o => o.lines.length && o.lines.every(l => +find(l.item)?.cost > 0) ? sum(o.lines.map(l => cents(find(l.item).cost) * l.count)) : null;
const profitOf = o => { const c = costOf(o); return c == null ? null : o.total - c - (['bought', 'moved'].includes(o.label.state) ? o.label.cost : 0); };

// Ways to sort: name, words, what to compare, how it starts, and how to call both ways round in Settings.
const SORTS = [
  ['due', 'Ship by', o => o.due && Date.parse(o.due), '', 'Ship by, soonest first', 'Ship by, latest first'],
  ['placed', 'Order date', o => Date.parse(o.placed), 'down', 'Order date, oldest first', 'Order date, newest first'],
  ['total', 'Total', o => o.total, 'down', 'Total, smallest first', 'Total, largest first'],
  ['paid', 'Shipping paid', o => o.shipPaid || null, 'down', 'Shipping paid, least first', 'Shipping paid, most first'],
  ['buyer', 'Buyer', o => o.to.name, '', 'Buyer, A to Z', 'Buyer, Z to A'],
  ['part', 'Part number', o => partOf(o.lines[0] || {}), '', 'Part number, A to Z', 'Part number, Z to A'],
  ['place', 'Place', o => placeOf(o.lines[0] || {}), '', 'Place, A to Z', 'Place, Z to A'],
  ['store', 'Store', o => STORE[shopOf(o)] || shopOf(o), '', 'Store, A to Z', 'Store, Z to A'],
  ['weight', 'Weight', o => weighs(o).oz, '', 'Weight, lightest first', 'Weight, heaviest first'],
  ['no', 'Order number', o => o.no, '', 'Order number, lowest first', 'Order number, highest first'],
  ['name', 'Part name', o => o.lines[0]?.name, '', 'Part name, A to Z', 'Part name, Z to A'],
  ['items', 'Number of items', units, 'down', 'Items, fewest first', 'Items, most first'],
  ['state', 'State', o => landState(o), '', 'State, A to Z', 'State, Z to A'],
  ['service', 'Service', o => o.service, '', 'Service, A to Z', 'Service, Z to A'],
  ['postage', 'Postage', o => o.label.cost || null, 'down', 'Postage, least first', 'Postage, most first'],
  ['whose', 'Who packs it', o => o.whose, '', 'Who packs it, A to Z', 'Who packs it, Z to A'],
];
// Why an order came back. The same words as WHYS in orders.rs.
const WHY = { wrong: 'Wrong part sent', broken: 'Broken or not working', fit: 'Doesn’t fit the model', unneeded: 'Not needed any more', late: 'Came too late', other: 'Something else' };
const sortNow = () => { const [k, way] = pref('orderSort').split('-'); return { by: SORTS.find(s => s[0] === k) || SORTS[1], down: way === 'down' }; };
const compare = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' }).compare;
const sorted = list => {
  const { by, down } = sortNow(), v = new Map(list.map(o => [o, by[2](o)])), none = x => x == null || x === '' || Number.isNaN(x) || (by[0] === 'weight' && !x);
  // What isn't known goes last, whichever way round.
  return [...list].sort((a, b) => { const x = v.get(a), y = v.get(b); return none(x) - none(y) || (none(x) ? 0 : (typeof x === 'number' ? x - y : compare(x, y)) * (down ? -1 : 1)) || b.id - a.id; });
};

// Every filter there is, all of them empty.
const NOSIFT = { store: '', service: '', dueBy: '', tag: '', parcel: '', door: '', byWho: '', goes: '', since: '' };
Object.assign(S, NOSIFT, { sifting: false, pop: '' });
const GOES = [['us', 'In the US', o => !o.to.country || o.to.country === 'US'], ['abroad', 'Abroad', o => !!o.to.country && o.to.country !== 'US']];
const SINCE = [['1', 'Last 24 hours', d => d < 1], ['3', 'Last 3 days', d => d < 3], ['7', 'Last 7 days', d => d < 7], ['30', 'Last 30 days', d => d < 30], ['3+', 'Older than 3 days', d => d >= 3], ['7+', 'Older than 7 days', d => d >= 7]];
const hoursLeft = o => o.due ? (new Date(o.due) - Date.now()) / 36e5 : NaN;
const urgent = o => o.status !== 'ready' && o.status !== 'hold' ? '' : hoursLeft(o) < 0 ? 'late' : hoursLeft(o) < 24 ? 'today' : '';
const passes = o => parcelOk(o) && (!S.door || (doorIn(o).id || 'main') === S.door) && (!S.store || shopOf(o) === S.store) && (!S.service || o.service === S.service) && (!S.tag || o.tags?.includes(S.tag)) && (!S.goes || GOES.find(g => g[0] === S.goes)[2](o)) && (!S.since || SINCE.find(g => g[0] === S.since)[2]((Date.now() - Date.parse(o.placed)) / 864e5)) && (!S.byWho || (S.byWho === '-' ? !o.whose : o.whose === S.byWho)) && (!S.dueBy || (S.dueBy === 'late' ? urgent(o) === 'late' : S.dueBy === 'short' ? isShort(o) : S.dueBy === 'address' ? !!o.check : S.dueBy === 'customs' ? o.customs === 'need' : S.dueBy === 'said' ? wroteIn(o) : S.dueBy === 'noted' ? notedIn(o) : !!urgent(o)));
const ordersIn = tab => S.orders.filter(o => o.status === tab && passes(o));
// How many there are of each kind and at each store, counted once for each new list.
let tallied = { of: null };
const tally_ = () => { if (tallied.of !== S.orders) { const t = tallied = { of: S.orders, tab: {}, shop: {}, problem: 0, back: 0 }; for (const o of S.orders) { if (o.track?.state === 'problem' && onRoad(o)) t.problem++; if (o.back && comesBack(o)) t.back++; t.tab[o.status] = (t.tab[o.status] || 0) + 1; const k = `${o.status}|${shopOf(o)}`; t.shop[k] = (t.shop[k] || 0) + 1; } } return tallied; };
const numbers = i => i ? [i.no, i.partNo, i.sku, i.upc, i.asin, i.alt, i.replaces] : [];
const seen = () => {
  const words = S.oq.toLowerCase().split(/\s+/).filter(Boolean), whole = squash(S.oq), items = new Map(S.items.map(i => [i.id, i]));
  const list = ordersIn(S.tab).filter(o => {
    if (!words.length) return true;
    const parts = o.lines.map(l => items.get(l.item)), nos = [...(o.serials || []).map(s => s.no), ...o.lines.flatMap(l => [l.partNo, l.sku]), ...parts.flatMap(numbers)].filter(Boolean).join('\n');
    const all = [o.no, o.to.name, o.to.city, o.to.state, o.to.zip, o.label.tracking, STORE[shopOf(o)], o.service, o.note, o.said, o.gift, o.whose, o.resend ? 'replacement' : '', fromList().length > 1 ? doorIn(o).title : '', ...o.lines.flatMap(l => [l.name, l.options, l.place, l.said, l.note]), ...parts.flatMap(i => i ? [i.name, i.brand, i.kind, i.place, i.fits] : []), nos].join('\n').toLowerCase();
    const flat = nos.toLowerCase().replace(/[-. ]/g, '');
    // Numbers are found with or without their dashes, even when typed with spaces.
    return words.every(w => all.includes(w) || flat.includes(squash(w) || w)) || (whole && flat.includes(whole));
  });
  return sorted(list);
};
// Matching orders stand together, the biggest group first.
const together = list => {
  const g = new Map();
  for (const o of list) g.set(o.key, [...(g.get(o.key) || []), o]);
  return [...g.values()].sort((a, b) => b.length - a.length);
};
const chosen = () => S.picked.size ? S.orders.filter(o => S.picked.has(o.id)) : S.orders.filter(o => o.id === S.order);
const due = o => {
  if (o.status === 'cancelled' || !o.due) return '';
  const u = urgent(o);
  return u === 'late' ? '<span class="back"><span class="say">Late</span></span>' : u === 'today' ? '<span class="ship"><span class="say">Today</span></span>' : nice(new Date(o.due));
};
const lab = o => o.label.state === 'practice' ? '<span class="sale"><span class="say">Practice label</span></span>' : o.label.state === 'bought' ? `<span class="done"><span class="say">${esc(o.label.carrier || 'Label')}</span></span>` : o.label.state === 'buying' ? '<span class="ship"><span class="say">Check label</span></span>' : '';
const lineOf = l => `<span class="ln"><span class="nm1">${esc(thing(l))}</span><small>${[partOf(l) && `<b>${partText(partOf(l))}</b>`, `<span>${esc(placeOf(l)) || 'No place yet'}</span>`].filter(Boolean).join('')}</small></span>`;
const howOld = t => { const a = age(t); return a && a !== 'just now' ? `${a} ago` : a; };
const clockTime = t => dateText(new Date(t), { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit', ...hours() });
// The list comes in three views. Simple has a line for each order, Medium adds a second line of details, and Most has a
// picture of every part and everything else about the order.
const VIEWS = [['', 'Simple', 'plain'], ['full', 'Medium', 'detail'], ['most', 'Most', 'pics']];
const wideView = () => pref('orderView') !== '', mostView = () => pref('orderView') === 'most';
const WIDE = () => colsNow().length + 1;
S.unfolded = new Set();
// Where it stands: a label that was made, packed, or the day it has to go out.
const stands = o => o.status === 'shipped' ? parcelCell(o) : lab(o) || (o.packed && o.status === 'ready' ? '<span class="done"><span class="say">Packed</span></span>' : due(o)) || '';
const numberOf = o => `<b class="${o.no.length > 13 ? 'lg md' : o.no.length > 9 ? 'md' : ''}" title="${esc(o.no)}"><span class="all">${esc(o.no)}</span><span class="cut">…${esc(o.no.slice(-6))}</span></b>${o.with?.length ? `<span class="pl1" title="In one box with ${esc(o.with.map(m => m.no).join(', '))}">+${o.with.length}</span>` : ''}`;
const orow = (o, odd) => {
  const w = weighs(o), full = wideView(), most = mostView(), many_ = o.lines.length > 1, open = S.unfolded.has(o.id), first = o.lines[0];
  const each = (f, l = o.lines) => l.map(x => `<span class="ln">${f(x)}</span>`).join('');
  const small = (...t) => { const x = t.filter(Boolean).join(', '); return x ? `<small>${x}</small>` : ''; };
  const tg = colsNow().includes('tg') ? '' : most || full ? tagsOf(o) : tagsShort(o), tagRow = tg && (most || full) ? `<span class="tgs">${tg}</span>` : '';
  const name = l => `<span class="nm1" title="${esc(l.name)}">${esc(thing(l))}</span>`, pn = l => partText(partOf(l)) || '<span class="dim">None</span>';
  const all = l => { const i = find(l.item); return `<small>${[i?.brand, l.options, placeOf(l) ? `Shelf ${placeOf(l)}` : 'No place yet', `${l.count} × ${money(l.price)}`].filter(Boolean).map(t => `<span>${esc(t)}</span>`).join('')}</small>`; };
  const what = most ? `<div class="mlines">${o.lines.map((l, k) => `<div class="ln">${linePhoto(o, k, 'm')}<div>${name(l)}<b class="pn2">${esc(partOf(l))}</b>${all(l)}</div></div>`).join('') || 'Nothing'}<small class="by2"><b>${esc(o.to.name)}</b><span>${esc([o.to.city, `${o.to.state} ${o.to.zip}`.trim()].filter(Boolean).join(', '))}</span></small>${o.note ? `<small class="nt">${esc(o.note)}</small>` : ''}${tagRow}</div>`
    : full ? `<div class="wh1">${first ? listPhoto(find(first.item) || { name: first.name }, 's') : ''}<div>${each(l => `${name(l)}<small><b class="pn2">${esc(partOf(l))}</b><span>${esc(placeOf(l)) || 'No place yet'}</span></small>`) || 'Nothing'}${o.note ? `<small class="nt">${esc(o.note)}</small>` : ''}${tagRow}</div></div>`
    : !first ? 'Nothing' : !many_ ? (tg ? `<span class="one">${name(first)}${tg}</span>` : name(first)) : open ? `${each(name)}<button class="link" data-unfold="${o.id}">Show less</button>` : `<span class="one">${name(first)}<button class="link" data-unfold="${o.id}" aria-label="Show all ${o.lines.length} parts">+${o.lines.length - 1}<span class="more_">&nbsp;more</span></button>${tg}</span>`;
  const cell = {
    no: () => `<span class="at">${logo(shopOf(o))}${numberOf(o)}</span>${full ? small(esc(STORE[shopOf(o)] || shopOf(o))) : ''}`,
    wh: () => what, pn: () => full || open ? each(l => pn(l) + (full ? small(find(l.item) ? `${find(l.item).count.toLocaleString()} in stock` : 'Not in products') : '')) : first ? `${pn(first)}` : '',
    qt: () => units(o) + (full ? small(w.oz ? weightShown(w.oz) : 'No weight') : ''),
    by: () => `<span title="${esc(o.to.name)}">${esc(o.to.name)}</span>${full ? small(esc([o.to.city, `${o.to.state}${most ? ` ${o.to.zip}` : ''}`.trim()].filter(Boolean).join(', '))) : ''}${most ? small(o.parcel ? `${sizeBox(o.parcel.long)} × ${sizeBox(o.parcel.wide)} × ${sizeBox(o.parcel.high)} ${inCm() ? 'cm' : 'in'}` : 'No box size yet') : ''}`,
    pl: () => age(o.placed) + (full ? small(esc(nice(new Date(o.placed)))) : ''), du: () => stands(o) + (full && o.status !== 'shipped' ? small(esc(o.service)) : ''),
    tt: () => o.resend && !o.total ? '<span class="dim">Free</span>' : money(o.total),
  };
  return `<tr data-o="${o.id}" class="${odd ? 'odd' : ''}${S.picked.has(o.id) || (!S.picked.size && S.order === o.id) ? ' on' : ''}"><td class="ck"><input type="checkbox" data-pick="${o.id}" aria-label="Pick order ${esc(o.no)}"${S.picked.has(o.id) ? ' checked' : ''}></td>${colsNow().map(k => { const c = colBy.get(k); return `<td class="${c[3]}"${k === 'pl' ? ` title="${esc(clockTime(o.placed))}"` : ''}>${(cell[k] || c[4])(o)}</td>`; }).join('')}</tr>`;
};
// The thin line on top of a group. Pressing it picks the whole group.
const allPicked = () => { if (!S.picked.size) return false; const l = seen(); return l.length > 0 && l.length <= S.picked.size && l.every(o => S.picked.has(o.id)); };
const gline = g => { const ids = g.map(o => o.id), on = ids.every(i => S.picked.has(i)); return `<tr class="gline${on ? ' on' : ''}" data-pickgroup="${ids}"><td class="ck"></td><td colspan="${WIDE() - 1}"><div class="alike"><button class="t" data-pickgroup="${ids}" aria-pressed="${on}">${g.length} the same</button><button class="link" data-packthese="${ids}">Pack all</button></div></td></tr>`; };
// Only the first rows are drawn. The next ones are put below them while somebody scrolls down, a few at a time, so that
// neither the page nor the scrolling ever stands still.
const ROWS = { first: 40, next: 50, most: 400 };
let drawn_ = { of: '', n: ROWS.first };
const nowList = () => [S.tab, S.oq, S.store, S.service, S.dueBy, S.tag, S.parcel, S.door, S.byWho, S.goes, S.since].join('|');
const moreOrders = l => {
  if (S.view !== 'orders' || !$('#orows') || l.scrollTop + l.clientHeight * 2.5 < l.scrollHeight) return;
  const was = drawn_.of === nowList() ? drawn_.n : ROWS.first; drawn_ = { of: nowList(), n: was + ROWS.next };
  const more = orows(was); if (more) { $('#orows').insertAdjacentHTML('beforeend', more); tellParts(); }
};
document.addEventListener('scroll', e => { const l = e.target; if (l.classList?.contains('olist') || l.id === 'main') moreOrders(l); }, true);
const orows = (from = 0) => {
  const list = seen(), all = list.slice(0, ROWS.most), upto = drawn_.of === nowList() ? drawn_.n : ROWS.first;
  if (!list.length) return from ? '' : `<tr><td colspan="${WIDE()}" class="empty">${S.oq ? `Nothing matches “${esc(S.oq)}”.` : sifted() ? 'Nothing here with these filters. <button class="link" data-nofilter>Show everything</button>' : { ready: 'Nothing is waiting to ship.', hold: 'Nothing is on hold.', shipped: 'Nothing has shipped yet.', cancelled: 'Nothing was cancelled.' }[S.tab]}</td></tr>`;
  // Matching orders stand where their first one would.
  const groups = new Map();
  for (const o of all) groups.set(o.key, [...(groups.get(o.key) || []), o]);
  // Every other order is a little darker, counted across the groups.
  let n = 0;
  const rows = [], add = g => { for (const o of g) { const odd = n++ % 2; rows.push(() => orow(o, odd)); } };
  if (pref('groupOrders') === '1' && S.tab === 'ready') for (const g of groups.values()) { if (g.length > 1) rows.push(() => gline(g)); add(g); } else add(all);
  if (list.length > ROWS.most) rows.push(() => `<tr><td colspan="${WIDE()}" class="empty">And ${(list.length - ROWS.most).toLocaleString()} more. Search to narrow it down.</td></tr>`);
  return rows.slice(from, upto).map(f => f()).join('');
};
const pickOne = (id, label, all, list) => `<select id="${id}" aria-label="${label}"><option value="">${all}</option>${list.map(([k, t]) => `<option value="${esc(k)}"${k === S[id] ? ' selected' : ''}>${esc(t)}</option>`).join('')}</select>`;
const sifted = () => !!(S.store || S.service || S.dueBy || S.tag || S.door || S.byWho || S.goes || S.since || (S.parcel && S.tab === 'shipped'));
const ALLVIEWS = [['sku', 'By SKU', 'part'], ['paid', 'Shipping paid', 'paid-down'], ['old', 'Oldest first', 'placed']], readyOn = sort => pref('orderSort') === sort;
const sorter = () => { const { by, down } = sortNow(); return `<label class="sortby"><span>Sort by</span><select id="osort">${SORTS.map(([k, t]) => `<option value="${k}"${k === by[0] ? ' selected' : ''}>${t}</option>`).join('')}</select></label><button class="btn sq" data-osort="${by[0]}" aria-label="Turn the order around" title="Turn the order around">${icon(down ? 'down' : 'up')}</button>`; };
const tools = () => {
  const shops = [...new Set(S.orders.map(shopOf))], ways = [...new Set(S.orders.map(o => o.service).filter(Boolean))].sort();
  return `<div class="otools">${SMALL.matches ? sorter() : ''}${(!hasColumn() && shops.length > 1) || (S.store && !hasColumn()) ? pickOne('store', 'Store', 'All stores', shops.map(s => [s, STORE[s] || s])) : ''}${pickOne('goes', 'Destination', 'Any destination', GOES)}${people().length ? pickOne('byWho', 'Who packs it', 'Anybody', [['-', 'Nobody yet'], ...people().map(n => [n, n])]) : ''}${tagList().length ? pickOne('tag', 'Tag', 'Any tag', tagList().map(([t]) => [t, t])) : ''}${pickOne('since', 'Order date', 'Any date', SINCE)}${ways.length > 1 || S.service ? pickOne('service', 'Service', 'Any service', ways.map(w => [w, w])) : ''}${fromList().length > 1 ? pickOne('door', 'Ships from', 'Any address', fromList().map(d => [d.id || 'main', d.title])) : ''}${['ready', 'hold'].includes(S.tab) ? pickOne('dueBy', 'Which orders', 'Any order', [['today', 'Due soon or late'], ['late', 'Late'], ['short', 'Parts missing'], ['address', 'Address to check'], ['customs', 'Needs a customs form'], ['said', 'With a message'], ['noted', 'With a message or a note']]) : S.tab === 'shipped' ? pickOne('parcel', 'Parcel', 'Any parcel', PARCELS) : ''}
    ${S.tab === 'ready' ? `<span class="ck"><input type="checkbox" id="ogroup"${pref('groupOrders') === '1' ? ' checked' : ''}><label for="ogroup">Group matching</label></span>` : ''}${sifted() ? '<button class="btn" data-nofilter>Clear</button>' : ''}${!hasColumn() && maySave() ? '<button class="btn" data-saveview>Save this view</button>' : ''}</div>`;
};

// Beside a wide list: where orders stand, views and stores. Narrower windows have tabs for the first of these.
const COLUMNED = matchMedia('(min-width:1200px)'), hasColumn = () => COLUMNED.matches && !SMALL.matches;
COLUMNED.addEventListener('change', () => { if (!S.dialog) draw(); });
const sideRow = (at, on, name, n, before = '') => `<button ${at} aria-pressed="${!!on}">${before}<span>${name}</span>${n ? `<em>${count(n)}</em>` : ''}</button>`;
const ordersColumn = () => {
  const t = tally_(), shops = Object.keys(STORE).filter(s => Object.keys(STATE).some(k => t.shop[`${k}|${s}`]));
  return `<div class="ocol"><div role="group" aria-label="Orders">${Object.entries(STATE).map(([k, v]) => sideRow(`data-tab="${k}"`, S.tab === k, v[0], t.tab[k])).join('')}</div>
    <h2>Views</h2><div class="saved" role="group" aria-label="Views">${ALLVIEWS.map(([k, name, sort]) => sideRow(`data-readyview="${k}"`, readyOn(sort), name)).join('')}${ownViews()}${maySave() ? `<button class="addv" data-saveview>${icon('plus')}<span>Save this view</span></button>` : ''}</div>
    ${shops.length > 1 ? `<h2>Stores</h2><div role="group" aria-label="Stores">${sideRow('data-atstore=""', !S.store, 'All stores')}${shops.map(s => sideRow(`data-atstore="${s}"`, S.store === s, STORE[s] || s, t.shop[`${S.tab}|${s}`], logo(s))).join('')}</div>` : ''}</div>`;
};
const orderTabs = () => { const t = tally_(); return `<div class="tabs">${Object.entries(STATE).map(([k, v]) => `<button data-tab="${k}" aria-pressed="${S.tab === k}">${v[0]}<span>${t.tab[k] || ''}</span></button>`).join('')}</div>`; };

// One row above the list. With orders picked it has what can be done with them, in the same place every time.
const popAt = (k, name, items, cls = '') => `<span class="popat ${cls}"><button class="btn" data-pop="${k}" aria-haspopup="true" aria-expanded="${S.pop === k}">${name}${icon('fold')}</button>${S.pop === k ? `<span class="popm" role="group">${items()}</span>` : ''}</span>`;
const popItem = (at, t, i, on) => `<button ${at}${on == null ? '' : ` aria-pressed="${on}"`}>${i ? icon(i) : ''}<span>${t}</span>${on ? icon('check') : ''}</button>`;
const assignTo = list => people().length ? [['', 'Anybody'], ...people().map(n => [n, n])].map(([k, n]) => popItem(`data-assign="${esc(k)}"`, esc(n), '', list.every(o => (o.whose || '') === k))).join('') : popItem('data-addpeople', 'Add the people who pack', 'plus');
const pickedRow = list => {
  const ids = list.map(o => o.id), ready = list.every(o => o.status === 'ready'), held = list.every(o => o.status === 'hold'), done = list.filter(o => ['bought', 'practice'].includes(o.label.state)), tags = tagList();
  const print = S.far || limited() && !nowHere()?.may && !done.length ? '' : `<button class="btn go" data-printlabels${(ready || done.length) && !S.pricing ? '' : ' disabled'}>${ready || !done.length ? 'Print labels' : 'Print again'}</button>`, hold = held ? `<button class="btn" data-unhold="${ids}">Take off hold</button>` : `<button class="btn" data-hold="${ids}"${ready ? '' : ' disabled'}>Hold</button>`;
  return `<div class="obar picked" role="toolbar" aria-label="With the picked orders">${print}${hold}
    ${popAt('tag', 'Tag', () => tags.map(([t, c]) => `<button data-tag="${esc(t)}" class="tgb" style="--tc:${TAGC[c]}" aria-pressed="${list.every(o => o.tags?.includes(t))}"><span>${esc(t)}</span>${list.every(o => o.tags?.includes(t)) ? icon('check') : ''}</button>`).join('') + (S.far || limited() ? '' : popItem('data-newtag', 'New tag', 'plus')))}
    ${popAt('assign', 'Assign', () => assignTo(list))}
    ${popAt('more', 'More', () => [ready && [`data-packthese="${ids}"`, 'Pack these', 'box'], [`data-slips="${ids}"`, 'Print packing slips', 'file'], [`data-picks="${ids}"`, 'Pick list', 'list'], sameDoor(list) && [`data-join="${ids}"`, 'Put them in one box', 'box'], ready && [`data-sent="${ids}"`, 'Mark as shipped', 'check'], ['data-ordersave', 'Save as a spreadsheet', 'down']].filter(Boolean).map(x => popItem(...x)).join(''))}
    <span class="grow"></span><b class="npick">${count(list.length)} picked</b><button class="btn" data-none>Deselect all</button></div>`;
};
// The store that was picked shows in the column already.
const siftedHere = () => { if (!hasColumn() || !S.store) return sifted(); const was = S.store; S.store = ''; const on = sifted(); S.store = was; return on; };
const siftButton = () => `<button class="btn sift" data-sift aria-expanded="${!!(S.sifting || siftedHere())}">${icon('filter')}Filter${siftedHere() ? '<i aria-label="Some orders are hidden"></i>' : ''}</button>`;
const listRow = () => S.picked.size ? pickedRow(chosen()) : `<div class="obar">${hasColumn() ? '' : orderTabs()}<span class="grow"></span>${sorter()}${siftButton()}<button class="btn" data-columns>${icon('columns')}<span>Columns</span></button></div>`;

// What is done with the whole list, and not with one order.
const viewTabs = () => `<div class="views" role="group" aria-label="How much to show">${VIEWS.map(([k, t, i]) => `<button data-orderview="${k}" aria-pressed="${pref('orderView') === k}">${icon(i)}<span>${t}</span></button>`).join('')}</div>`;
D.ordermenu = () => `<h2>${SMALL.matches ? 'The list' : 'More for this list'}</h2>${SMALL.matches ? viewTabs() : ''}<div class="picklist">${[...(S.tab === 'ready' ? [['picks', 'list', 'Pick list', 'Everything to fetch, shelf by shelf, on paper']] : []), 
  ...(S.far ? [] : [['ordersave', 'file', 'Save as a spreadsheet', `${many(S.picked.size || seen().length, 'order')}, ${S.picked.size ? 'the picked ones' : 'as the list shows them now'}`]]),
  ...(S.far || limited() ? [] : [['ordersfile', 'next', 'Open a file from a store', 'Orders as a CSV file']])].map(([k, i, t, w]) => `<button data-ordermenu="${k}">${icon(i)}<span><b>${t}</b><small>${w}</small></span>${icon('right')}</button>`).join('')}</div><div class="acts"><button class="btn" data-shut>Close</button></div>`;

// The box that these most likely go in, before anybody says so.
const usual = o => hasBox(o?.carton) ? { ounces: '', long: o.carton.long, wide: o.carton.wide, high: o.carton.high } : { ounces: '', long: +pref('boxLong'), wide: +pref('boxWide'), high: +pref('boxHigh') };
const box = p => `${inGrams() ? `<div style="margin-bottom:8px" class="sizes"><div><label for="oz">Grams</label><input id="oz" data-w="oz" inputmode="decimal" value="${weightBox(p.ounces)}"></div></div>` : `<div class="two2"><div><label for="lb">Pounds</label><input id="lb" data-w="lb" inputmode="decimal" value="${p.ounces ? Math.floor(p.ounces / 16) || '' : ''}"></div><div><label for="oz">Ounces</label><input id="oz" data-w="oz" inputmode="decimal" value="${p.ounces ? +(p.ounces % 16).toFixed(1) || '' : ''}"></div></div>`}${scaleSpot()}
  <div class="sizes">${[['long', 'Length'], ['wide', 'Width'], ['high', 'Height']].map(([k, t]) => `<div><label for="b-${k}">${t}, ${inCm() ? 'cm' : 'in'}</label><input id="b-${k}" data-w="${k}" inputmode="decimal" value="${esc(sizeBox(p[k]))}"></div>`).join('')}</div>`;
const parcelNow = () => {
  const n = id => parseFloat($(id)?.value) || 0, size = k => sizeTyped($(`#b-${k}`).value);
  return { ounces: inGrams() ? weightTyped($('#oz').value) : +(n('#lb') * 16 + n('#oz')).toFixed(2), long: size('long'), wide: size('wide'), high: size('high') };
};
const POST = { none: 'Connect your postage account, and labels are bought and printed here.', mockup: 'These are practice labels. They cost nothing.', test: 'Your Shippo key is a test key, so these labels are for practice.', live: '' };

// Parts that these orders need more of than there are.
const needed = list => { const m = new Map(); for (const o of list) for (const l of o.lines) if (l.item) m.set(l.item, (m.get(l.item) || 0) + l.count); return m; };
// The same for everything that waits.
let allNeed = {};
const waitingNeed = () => {
  if (allNeed.orders !== S.orders) allNeed = { orders: S.orders, of: needed(S.orders.filter(o => o.status === 'ready' || o.status === 'hold')) };
  return allNeed.of;
};
// True when there isn't enough of something in it for all the orders that wait.
const isShort = o => ['ready', 'hold'].includes(o.status) && o.lines.some(l => { const i = find(l.item); return i && waitingNeed().get(l.item) > i.count; });
const lineCard = (l, need, waiting, under = '') => {
  const i = find(l.item), pn = partOf(l), left = i && i.count - (need.get(l.item) || 0), all = i && waiting && waitingNeed().get(i.id);
  const stock = !i ? 'Not in your products' : !waiting ? `${i.count.toLocaleString()} in stock` : left < 0 ? '' : `${left.toLocaleString()} left after ${need.get(l.item) > l.count ? 'these' : 'this'}`;
  // A line added up over several orders is shown with the picture from the first of them.
  const same = x => x.name === l.name && x.sku === l.sku && x.options === l.options, from = S.orders.find(o => o.lines.some(same));
  return `<li>${from ? linePhoto(from, from.lines.findIndex(same)) : photoOf(i || { name: l.name })}<div><span>${esc(thing(l))}</span>${pn ? `<b class="pn text">${partText(pn)}</b>` : ''}${i?.upc ? `<small class="text">UPC ${esc(i.upc)}</small>` : ''}<small>${[i ? esc(placeOf(l)) || 'No place yet' : '', stock].filter(Boolean).join(', ')}</small>${left >= 0 && all > i.count ? `<small class="ship"><span class="say">All waiting orders need ${all}, and there are ${i.count}</span></small>` : ''}</div><span class="num dim">${l.price ? money(l.price) : ''}</span>${unders(careBar(careOf(l)) + inKit(l) + under)}</li>`;
};
const paper = list => {
  const paid = sum(list.map(o => o.total)), costs = list.map(costOf), cost = costs.includes(null) ? null : sum(costs), posted = list.filter(o => ['bought', 'moved'].includes(o.label.state)), post = sum(posted.map(o => o.label.cost)), none = !posted.length;
  const row = (t, v, c = '') => `<div class="split${c}"><span>${t}</span><span class="num">${v}</span></div>`;
  if (!paid || limited()) return '';
  return `<div class="sums">${row('Paid', money(paid), ' tot')}${cost == null ? '' : row('Cost of the parts', money(-cost)) + (none ? row('Postage', 'Not bought yet') : row('Postage', money(-post))) + (list.some(o => o.refunded || o.status === 'cancelled') ? '' : row(none ? 'Before fees and postage' : 'Before fees', money(paid - cost - post), ' tot'))}</div>`;
};
// The panel beside the list has the same sections in the same order for one order and for many. Each folds, and stays
// that way. The price and the button stand below them and stay in sight.
const osec = (id, title, html) => html.trim() ? fold(`o/${id}`, title, '', html, true).replace('class="fold', 'class="sec osec fold') : '';
// In place of the sections, while their order is changed.
const changeOrder = () => `<section class="ochange" id="change" tabindex="-1" aria-label="Change this page"><div class="split">${headed('Change this page', 'Drag the rows into your order. It counts for every order. What you untick is hidden, and comes back when you tick it again. The price and its button always stay below.')}<button class="btn go" data-arrange>Done</button></div>${areaRows('orders')}<p class="dim sm partl">Part numbers</p>${partPanel('po')}${areaLinks('orders')}</section>`;
function shipPanel(list) {
  const post = mockup() && S.postage !== 'test' ? 'mockup' : S.postage;
  const one = list.length === 1 && list[0], keys = [...new Set(list.map(o => o.key))], waiting = list.every(o => o.status === 'ready'), labelled = list.filter(o => o.label.state === 'bought' || o.label.state === 'practice');
  const open = list.filter(o => !['bought', 'practice'].includes(o.label.state)), lacks = open.filter(o => !o.parcel), q = S.quote, ids = list.map(o => o.id), need = needed(list), toShip = list.every(o => ['ready', 'hold'].includes(o.status));
  const title = one ? `<h2 class="at">${logo(shopOf(one))}<span class="text">${esc(one.no)}</span></h2><p class="dim sm">${esc(STORE[shopOf(one)] || shopOf(one))}. ${one.resend ? 'Made' : 'Placed'} ${esc([clockTime(one.placed), howOld(one.placed)].filter(Boolean).join(', '))}</p>${one.status === 'shipped' && onRoad(one) ? `<p class="sm">${placeWord(one)}${comes(one) ? `, expected ${esc(nice(comes(one)))}` : ''}</p>` : ''}${one.packedBy && one.packedAt ? `<p class="dim sm">Packed by ${esc(one.packedBy)}</p>` : ''}` : `<h2>${list.length} orders</h2><p class="dim sm">${keys.length === 1 ? 'All with the same things. In each box:' : `${keys.length} different kinds of box`}</p>`;
  const short = toShip ? [...need].map(([id, n]) => [find(id), n]).filter(([i, n]) => i && n > i.count) : [], late = one && urgent(one);
  const buy = waiting && open.length > 0, l = one && one.label, a = one && one.to;

  const items = `<ul class="what">${keys.length === 1 ? list[0].lines.map((l, n) => lineCard(l, need, toShip, one ? lineTold(one, l, n) : '')).join('') : together(list).map(g => `<li><b class="n">${g.length}</b><div>${g[0].lines.map(lineOf).join('')}</div><span></span></li>`).join('')}</ul>${short.map(([i, n]) => `<p class="warn sm" style="margin-top:8px">Not enough ${esc(i.partNo || i.name)}. ${i.count ? `Only ${i.count}` : 'None'} in stock, and ${one ? 'this needs' : 'these need'} ${n}.</p>`).join('')}${toShip ? roomShort(list) : ''}${serialPart(one)}`;
  const notes = one ? `${saidBox(one)}<div class="notebox"><label for="note" class="dim sm">Note to yourself</label><input id="note" data-note="${one.id}" value="${esc(one.note)}" autocomplete="off"></div>` : notesOf(list);
  const buyer = one ? `<p class="text">${[a.name, a.company, a.street1, a.street2, [[a.city, a.state].filter(Boolean).join(', '), a.zip].filter(Boolean).join(' '), a.country && a.country !== 'US' ? a.country : ''].filter(Boolean).map(esc).join('<br>')}</p>${a.street1 ? '' : S.far ? '<p class="dim sm">The street and the phone number stay on the PC.</p>' : one.status === 'shipped' ? `<p class="dim sm">No address any more. It is removed ${many(+pref('keepDays'), 'day')} after shipping.</p>` : ''}${toShip && !S.far && !(a.street1 && a.city && a.zip) ? `<p class="warn sm" style="margin-top:8px">The ${a.street1 ? a.city ? 'ZIP code' : 'city' : 'street'} is missing. Ask the buyer before you ship it.</p>` : ''}<div class="plinks2">${buyerLine(one)}${toLink(one)}${blockLink(one)}</div>${mailPart(one)}`
    : `<p class="sm">${(n => `${n.slice(0, 4).map(esc).join(', ')}${n.length > 4 ? `, and ${n.length - 4} more` : ''}`)([...new Set(list.map(o => o.to.name).filter(Boolean))])}</p>`;
  const adds = weighs(open[0] || list[0]);
  const box_ = !buy ? '' : `<div class="sec">${headed('Box', keys.length === 1 ? 'Its weight and size are remembered for everything with the same things in it.' : '')}${keys.length === 1
      ? `<p class="dim sm" style="margin:2px 0 8px">${!open[0].parcel && adds.oz ? `The parts weigh ${weightShown(adds.oz)} without the box.` : ''}${hasBox(open[0].carton) && ['fits', 'big'].includes(open[0].carton.why) ? ` <span class="boxwhy">${esc(open[0].carton.name ? `${open[0].carton.name}: ` : '')}${boxWhy(open[0].carton).toLowerCase()}.</span>` : ''}</p>${boxPick()}${box(open[0].parcel || usual(open[0]))}`
      : lacks.length ? `<p class="dim sm">${lacks.length} of these still need a weight.</p><div class="acts" style="margin-top:8px"><button class="btn" data-weights="${lacks.map(o => o.id)}">Fill them in</button></div>` : '<p class="dim sm">Every box has its weight.</p>'}</div>`;
  const asked = [...new Set(list.map(o => o.service).filter(Boolean))], paid = sum(list.map(o => o.shipPaid || 0));
  const fact = (t, v) => v ? `<div><dt>${t}</dt><dd>${v}</dd></div>` : '';
  const facts_ = `<dl class="ofacts">${fact('Asked for', esc(asked.slice(0, 3).join(', ')))}${fact('Shipping paid', paid ? money(paid) : '')}${one && toShip && one.due ? fact('Ship by', late ? `${due(one)}, ${esc(nice(new Date(one.due)))}` : esc(nice(new Date(one.due)))) : ''}</dl>`;
  const label = l && l.state === 'bought' ? `<div class="sec"><h3>Label</h3><p>${esc(l.service)}, ${money(l.cost)}</p><p class="text">${esc(l.tracking)}</p><p class="dim sm">${one.resend ? `${STORE[shopOf(one)] || 'The store'} isn’t told about a replacement. ${one.mails?.some(m => m.kind === 'shipped') ? 'The buyer has the number by email.' : 'Send the buyer this number yourself, unless your emails do.'}` : l.told ? `${STORE[shopOf(one)] || 'The store'} has the tracking number.` : ['sample', 'file'].includes(one.store) ? 'Give the buyer this number on the site they bought from.' : one.again ? `${STORE[one.store]} still has the number of the label you cancelled. Put this one in there yourself.` : `Telling ${STORE[one.store]} soon.`}</p>${labelMore(one)}</div>` : one && labelMore(one) ? `<div class="sec"><h3>Label</h3>${labelMore(one)}</div>` : '';
  const shipping_ = `${facts_}${buy ? doubts(open) + customsPart(open) : ''}${boxPart(list, waiting)}${doorPart(list)}${toShip ? whosePart(list) : ''}${boughtBox(list)}${box_}${label}${one ? parcelPart(one) : ''}
    ${buy ? `<div class="sec"><h3>Label</h3>${POST[post] ? `<p class="dim sm" style="margin-top:2px">${POST[post]}</p>` : ''}${['none', 'mockup'].includes(post) ? '' : `<div class="tabs" style="margin:8px 0 0"><button data-fast="0" aria-pressed="${pref('fast') !== '1'}">Cheapest</button><button data-fast="1" aria-pressed="${pref('fast') === '1'}">Fastest</button></div>`}${presetPart(open)}${extraPart(open)}${q && !q.practice ? swapPart(q) + rateList(q) : ''}</div>` : ''}`;
  const back = `${resendPart(one)}${returnPart(one)}${one && !one.returned && (one.refunded || one.status === 'cancelled') ? `<div class="notebox"><label for="why" class="dim sm">${one.refunded ? 'Why it was refunded' : 'Why it was cancelled'}</label><select id="why" data-why="${one.id}"><option value="">Not filled in</option>${Object.entries(WHY).map(([k, t]) => `<option value="${k}"${k === one.why ? ' selected' : ''}>${t}</option>`).join('')}</select></div>` : ''}`;
  const more = `<div class="acts" style="margin:0">${waiting ? `<button class="btn" data-packthese="${ids}">Pack ${one ? 'this' : 'these'}</button>` : ''}${mayReturn(one) && !one.returned ? `<button class="btn" data-cameback="${one.id}">It came back</button>` : ''}${mayResend(one) ? `<button class="btn" data-resend="${one.id}">Send a replacement</button>` : ''}${labelled.length ? `<button class="btn" data-again="${labelled.map(o => o.id)}">Print again</button>` : ''}<button class="btn" data-slips="${ids}">Packing slip${one ? '' : 's'}</button><button class="btn" data-picks="${ids}">Pick list</button>${maySplit(one) ? `<button class="btn" data-split="${one.id}">Split into boxes</button>` : ''}${waiting ? `<button class="btn" data-hold="${ids}">Put on hold</button><button class="btn" data-sent="${ids}">Mark as shipped</button>` : ''}${handActs(one)}</div>`;
  const pay = !buy ? '' : `<div class="sec shipfoot">${q && !q.practice ? `<div class="bill"><div><span>${esc(q.service)}</span><small>For ${many(q.rates.length, 'label')}</small></div><strong>${money(q.total)}</strong></div>` : ''}
    ${limited() && !nowHere()?.may ? '<p class="dim sm">Labels are made by somebody who may buy them.</p>' : post === 'none' ? '<button class="btn go wide" data-view="stores">Connect postage</button>' : q && !q.practice ? `<button class="btn go wide" data-pay="${q.id}">Buy and print for ${money(q.total)}</button>` : `<button class="btn go wide" data-price${S.pricing || (keys.length > 1 && lacks.length) ? ' disabled' : ''}>${S.pricing ? 'One moment…' : post === 'mockup' ? `Print practice label${open.length > 1 ? 's' : ''}` : 'Get the price'}</button>`}</div>`;
  return `<div class="split otop"><div>${title}</div><span class="oacts">${S.arrange ? '' : arrangeBtn(true)}${one ? `<button class="btn sq" data-none aria-label="Close">${icon('close')}</button>` : '<button class="btn" data-none>Deselect all</button>'}</span></div>
    ${list.every(o => o.status === 'hold') ? holdPart(list) : ''}
    ${S.arrange === 'orders' ? changeOrder() : areasOn('orders').map(k => osec(k, k === 'buyer' && !one ? 'Buyers' : AREAS.orders.find(a => a[0] === k)[1], { items, notes, tags: tagPart(list), buyer, ship: shipping_, back, money: paper(list), more }[k])).join('')}${pay}`;
}

V.orders = () => {
  const list = chosen();
  if (!S.orders.length) return `<div class="col"><div class="head"><h1>Orders</h1></div><div class="pane"><div class="empty"><h2>No orders yet</h2><p>Connect a store and they come in by themselves.</p><div class="acts"><button class="btn go" data-view="stores">Connect a store</button><button class="btn" data-ordersfile>Open a file from a store</button>${S.far || limited() ? '' : '<button class="btn" data-handnew>Type one in</button>'}</div></div></div></div>`;
  const full = wideView(), beside = hasColumn(), small = SMALL.matches, search = `<input id="oq" type="search" placeholder="Search" title="Order, buyer, part, or any number on a part" aria-label="Search orders" value="${esc(S.oq)}" autocomplete="off" spellcheck="false">`;
  const head = `<div class="head"><h1>Orders</h1>${small ? '' : search}<span class="grow"></span>${viewTabs()}${S.far || limited() ? '' : `<button class="btn new_" data-handnew>${icon('plus')}<span>New order</span></button>`}<button class="btn sq" data-ordermenu="" aria-label="More" title="More">${icon('dots')}</button><button class="btn sync" data-sync aria-label="Get new orders" title="Get new orders"${S.busy ? ' disabled' : ''}>${icon('sync')}<span>${S.busy ? 'Looking…' : 'Get new orders'}</span></button></div>`;
  const above = `${small ? `<div class="head two_">${orderTabs()}${search}${siftButton()}</div>` : listRow()}${S.sifting || siftedHere() ? tools() : ''}${beside ? '' : savedViews()}${joinHint()}`;
  const widths = colStyle(colsKept().w);
  const table_ = `<div class="pane flat olist${full ? ' full' : ''}${mostView() ? ' most' : ''}${colsOwn() ? ' own' : ''}">${small ? '' : `<style id="colw">${widths}</style>`}<table class="ords"><thead><tr data-sorts="cols"><th class="ck"><input type="checkbox" id="all" aria-label="${allPicked() ? 'Deselect every order' : 'Select every order'}"${allPicked() ? ' checked' : S.picked.size ? ' data-some' : ''}></th>${orderHeads()}</tr></thead><tbody id="orows">${orows()}</tbody></table></div>`;
  const side = list.length ? `<aside class="pane side">${shipPanel(list)}</aside>` : '', alone_ = ' style="grid-template-rows:minmax(0,1fr)"';
  if (beside) return `<div class="col ohold">${head}<div class="withcol">${ordersColumn()}<div class="${side ? 'two' : 'col'}"${side ? '' : alone_}><div class="col omid"><div>${above}</div>${table_}</div>${side}</div></div></div>`;
  return `<div class="col ohold"><div>${head}${above}</div><div class="${side ? 'two' : 'col'}"${side ? '' : alone_}>${table_}${side}</div></div>`;
};

// Only what changed since the last time is asked for. Says whether anything did.
async function getOrders() {
  if (!S.ordersNo) S.orders = await call('orders_now');
  else {
    const n = await call('orders_since', { seen: S.ordersNo });
    // An answer that was overtaken by a later one says nothing new.
    if (!n.ids && !n.some.length || n.no < S.ordersNo) return false;
    const by = new Map(n.some.map(o => [o.id, o]));
    if (n.ids) for (const o of S.orders) if (!by.has(o.id)) by.set(o.id, o);
    S.orders = n.ids ? n.ids.map(id => by.get(id)) : S.orders.map(o => by.get(o.id) || o);
    S.ordersNo = n.no;
  }
  for (const id of [...S.picked]) if (!S.orders.some(o => o.id === id)) S.picked.delete(id); if (S.order && !S.orders.some(o => o.id === S.order)) S.order = 0;
  return true;
}
const again = async () => { await getOrders(); draw(); };
const fresh = () => { S.quote = null; S.allRates = false; S.pricing = false; };
const sortOrders = async (k, down) => { const done = setting('orderSort', k + (down ? '-down' : '')); draw(); await done; };
const nums = v => String(v).split(',').map(Number);
Object.assign(A, {
  tab(t) { S.tab = t; S.picked.clear(); S.order = 0; fresh(); draw(); },
  o(id) { S.picked.clear(); S.order = +id; fresh(); draw(); },
  async orderview(v) { if (S.dialog?.kind === 'ordermenu') S.dialog = null; const done = setting('orderView', v); draw(); await done; },
  unfold(id) { S.unfolded.delete(+id) || S.unfolded.add(+id); draw(); },
  ordermenu(k) { S.dialog = k ? null : { kind: 'ordermenu' }; draw(); if (k) return A[k](''); },
  sift() { S.sifting = !S.sifting; draw(); },
  pickgroup(ids) { const all = nums(ids), had = all.every(i => S.picked.has(i)); if (!S.picked.size && S.order) S.picked.add(S.order); for (const i of all) had ? S.picked.delete(i) : S.picked.add(i); S.order = 0; fresh(); draw(); },
  pickall() { for (const o of seen()) S.picked.add(o.id); S.order = 0; fresh(); draw(); },
  none() { S.picked.clear(); S.order = 0; fresh(); draw(); },
  async ordersfile() { const n = await call('import_orders'); if (n == null) return; S.view = 'orders'; S.tab = 'ready'; await again(); say(n ? `${many(n, 'new order')} to ship.` : 'Nothing new in that file.'); },
  async sync() {
    if (!S.stores.some(x => x.linked)) { S.view = 'stores'; draw(); return say('Connect a store first.'); }
    S.busy = true; draw();
    try { const n = await invoke('sync'); say(n ? `${many(n, 'new order')}.` : 'Nothing new.'); } finally { S.busy = false; S.stores = await call('stores_now'); await again(); }
  },
  async hold(ids) { await call('hold', { ids: nums(ids), hold: true }); A.none(); await again(); say('On hold.'); },
  async unhold(ids) { await call('hold', { ids: nums(ids), hold: false }); A.none(); await again(); },
  async sent(ids) { const n = nums(ids).length; await call('mark_shipped', { ids: nums(ids) }); A.none(); await reload(); await again(); say(`${many(n, 'order')} marked as shipped here. The store wasn’t told.`); },
  async again(ids) { await call('reprint', { ids: nums(ids) }); say('Printing again.'); },
  async slips(ids) { await call('slips', { ids: nums(ids) }); say('Printing.'); },
  async fast(v) { fresh(); await setting('fast', v); draw(); },
  async osort(k) { const { by, down } = sortNow(); await sortOrders(k, k === by[0] ? !down : SORTS.find(s => s[0] === k)[3] === 'down'); },
  nofilter() { Object.assign(S, NOSIFT); draw(); },
  atstore(k) { S.store = S.store === k ? '' : k; S.picked.clear(); S.order = 0; fresh(); draw(); },
  // Views that everybody has. Each is a way to sort, and a second press goes back to the newest first.
  async readyview(k) { const [sort, down] = (ALLVIEWS.find(v => v[0] === k)[2] === pref('orderSort') ? 'placed-down' : ALLVIEWS.find(v => v[0] === k)[2]).split('-'); await sortOrders(sort, down === 'down'); },
  pop(k) { S.pop = S.pop === k ? '' : k; draw(); },
  async assign(who) { S.pop = ''; await call('order_whose', { ids: chosen().map(o => o.id), who }); await again(); },
  addpeople() { S.pop = ''; openSet('People'); },
  // The button above the list. It never buys: a price is shown first, beside the list, with its own button.
  async printlabels() {
    const list = chosen(), open = list.filter(o => o.status === 'ready' && !['bought', 'practice'].includes(o.label.state)), had = list.filter(o => ['bought', 'practice'].includes(o.label.state));
    if (!open.length) return had.length ? A.again(had.map(o => o.id).join()) : 0;
    if (limited() && !nowHere()?.may) return say('Labels are made by somebody who may buy them.');
    if (S.postage === 'none' && !mockup()) { await A.view('stores'); return say('Connect postage first. Then labels are bought and printed here.'); }
    const lacks = open.filter(o => !o.parcel);
    if (lacks.length && new Set(open.map(o => o.key)).size > 1) return A.weights(lacks.map(o => o.id).join());
    if (S.quote && !S.quote.practice) { $('aside.side [data-pay]')?.focus(); return say('Look at the price on the right, then press Buy and print.'); }
    return A.price();
  },
  async price() {
    const list = chosen().filter(o => !['bought', 'practice'].includes(o.label.state));
    if (new Set(list.map(o => o.key)).size === 1) {
      const p = parcelNow(), { key } = list[0], was = list[0].parcel || usual(list[0]), other = ['long', 'wide', 'high'].some(k => Math.abs(p[k] - was[k]) > .05);
      if (!p.ounces) { $('#oz').focus(); return say('Type what the box weighs first.'); }
      await call('parcel', { key, parcel: p });
      // A box that somebody picked stays, so no other one is tried for a lower price.
      if (hasBox(p) && (other || S.boxBy === key)) await call('carton', { key, long: p.long, wide: p.wide, high: p.high });
      S.boxBy = '';
      await getOrders();
    }
    S.pricing = true; S.quote = null; quiet(); draw();
    try {
      const q = await invoke('price', { ids: list.map(o => o.id), fast: pref('fast') === '1' });
      S.pricing = false;
      if (q.practice) return await A.pay(q.id);
      S.quote = q; draw(); ownPrices(q, list.map(o => o.id));
    } catch (e) { S.pricing = false; await again(); throw e; }
  },
  async pay(id) {
    const l = S.quote?.swaps || [], box_ = l.length > 1 ? ' Some go in another box. It stands beside each order.' : l.length ? ` Use the ${l[0].to.name ? `${l[0].to.name}, ` : 'box that is '}${boxSides(l[0].to)}.` : '';
    S.quote = null; S.pricing = true; draw();
    try { const b = await invoke('buy', { quote: +id }); say(b.why || (b.bought ? `Printing ${many(b.bought, 'label')}.${box_}` : 'No labels were bought.')); }
    finally { S.pricing = false; await reload(); await again(); }
  },
});
// A small list under a button closes with a press anywhere else, or with Esc. Esc also closes the order beside the list.
document.addEventListener('click', e => { if (S.pop && (!e.target.closest('.popat') || S.pop === 'more' && e.target.closest('.popm'))) { S.pop = ''; if ($('.popm')) draw(); } });
document.addEventListener('keydown', e => {
  if (e.key !== 'Escape' || S.dialog || S.setup || S.eye || e.defaultPrevented) return;
  if (S.pop) { S.pop = ''; e.preventDefault(); return draw(); }
  if (['orders', 'shipments', 'returns'].includes(S.view) && (S.order || S.picked.size) && !e.target.matches('input:not([type=checkbox]),textarea,select')) { e.preventDefault(); A.none(); }
});
