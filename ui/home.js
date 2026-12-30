'use strict';
// What Home needs of the orders on this computer, and the page before there are any. The widgets are in widgets.js, and reports in reports.js.
const sold = n => { const from = new Date(); from.setHours(0, 0, 0, 0); from.setDate(from.getDate() - n + 1); return FACTS().all.filter(f => f.sold && f.t >= from).map(f => f.o); };
const perDay = n => {
  const v = Array.from({ length: n }, (_, i) => { const d = new Date(); d.setHours(0, 0, 0, 0); d.setDate(d.getDate() - n + 1 + i); return { d, t: 0, by: {} }; }), from = v.map(x => +x.d);
  // A day may have 23 or 25 hours, so the first guess can be one off.
  for (const f of FACTS().all) if (f.sold && f.t >= from[0]) { let i = Math.min(n - 1, Math.floor((f.t - from[0]) / 864e5)); if (f.t < from[i]) i--; else if (f.t >= from[i + 1]) i++; const x = v[i]; x.t += f.o.total; x.by[f.shop] = (x.by[f.shop] || 0) + f.o.total; }
  return v;
};
// Bars over time, each made up of its stores, in the colors that they have everywhere. With one store the best one
// stands out instead.
const storesIn = v => Object.keys(STORE).filter(s => v.some(x => x.by[s]));
const shopColor = s => `var(--${s},var(--k1))`;
const stackBars = (v, tip) => {
  const top = Math.max(...v.map(x => x.t), 1), shops = storesIn(v), many = shops.length > 1;
  return v.map(x => `<i${x.t === top && !many ? ' class="best"' : ''} data-tip="${tip(x)}${many ? shops.filter(s => x.by[s]).map((s, n) => `${n ? ',' : '.'} ${STORE[s]} ${whole(x.by[s])}`).join('') : ''}" style="height:${x.t ? Math.max(x.t / top * 100, 1.5) : 0}%">${many ? shops.filter(s => x.by[s]).map(s => `<u style="flex-grow:${x.by[s]};background:${shopColor(s)}"></u>`).join('') : ''}</i>`).join('');
};
const barsKey = v => { const s = storesIn(v); return s.length > 1 ? `<ul class="key row">${s.map(k => `<li><i style="--c:${shopColor(k)}"></i><span>${STORE[k]}</span></li>`).join('')}</ul>` : ''; };
const chart = v => `<div class="days${storesIn(v).length > 1 ? ' shops' : ''}" role="img" aria-label="Sales for each of ${v.length} days, ${whole(sum(v.map(x => x.t)))} in all">${stackBars(v, x => `${nice(x.d)}: ${whole(x.t)}`)}</div><div class="ends"><span>${nice(v[0].d)}</span><span>Today</span></div>`;
const byStore = list => Object.keys(STORE).map(s => [s, sum(list.filter(o => shopOf(o) === s).map(o => o.total))]).filter(x => x[1]).sort((a, b) => b[1] - a[1]);
const ring = list => {
  const v = byStore(list), t = sum(v.map(x => x[1])), R = 42, L = 2 * Math.PI * R; let on = 0;
  if (!t) return '<p class="dim">Sales show up here once orders come in.</p>';
  const col = shopColor;
  return `<div class="pie"><svg class="ring" viewBox="0 0 110 110" role="img" aria-label="${v.map(([s, c]) => `${STORE[s]} ${pct(c, t)}%`).join(', ')}">${v.map(([s, c]) => { const w = c / t * L, a = on / L * 360 - 90; on += w; return `<circle data-tip="${STORE[s]}: ${whole(c)}, ${pct(c, t)}%" cx="55" cy="55" r="${R}" fill="none" stroke="${col(s)}" stroke-width="17" stroke-dasharray="${v.length > 1 ? Math.max(w - 2, .5) : L} ${L}" transform="rotate(${a} 55 55)"/>`; }).join('')}<text x="55" y="53" text-anchor="middle" font-size="16" font-weight="700" letter-spacing="-.6">${whole(t)}</text><text x="55" y="67" text-anchor="middle" font-size="9.5" class="d">in all</text></svg>
    <ul class="key">${v.map(([s, c]) => `<li><i style="--c:${col(s)}"></i><span>${STORE[s]}</span><b>${whole(c)}</b></li>`).join('')}</ul></div>`;
};
const partCell = (i, l) => `<div class="wh1">${listPhoto(i || { name: l.name }, 's')}<div><span class="nm1">${esc(i?.name || l.name)}</span><small>${[l || i ? `<b>${esc(i?.partNo || (l && partOf(l)) || i?.no || '')}</b>` : '', i?.place ? `<span>${esc(i.place)}</span>` : ''].join('')}</small></div></div>`;
const setUp = () => S.far || mockup() ? [] : [
  [!/^later/.test(pref('setup')), 'Go on with the setup', 'From where you left off', 'setup'],
  [S.stores.some(x => x.linked), 'Connect a store', 'So that orders come in by themselves', 'stores'],
  [!!from().street1, 'Fill in where you ship from', 'It goes on every label', 'set'],
  [S.postage === 'live', 'Add postage', 'To buy and print shipping labels', 'stores'],
  [S.voices?.ready, 'Get the voice files', 'For packing hands-free', 'pack'],
];
const from = () => { try { return JSON.parse(S.settings.from || '{}'); } catch { return {}; } };

// Today, next to what the same weekday usually brings by this time of day. It takes two such days to say so.
const today = () => {
  const now = new Date(), from = dayStart(now), F = FACTS(), in_ = (a, b) => F.all.filter(f => f.sold && f.t >= +a && f.t <= +b), sums = l => ({ n: l.length, t: sum(l.map(f => f.o.total)) }), was = [];
  for (let k = 7; k <= 56 && addDays(from, -k) >= F.first; k += 7) was.push(sums(in_(addDays(from, -k), addDays(now, -k))));
  return { ...sums(in_(from, now)), packed: F.all.filter(f => f.o.packedAt?.startsWith(day(now))).length, usual: was.length < 2 ? null : { n: sum(was.map(x => x.n)) / was.length, t: sum(was.map(x => x.t)) / was.length }, name: now.toLocaleDateString(undefined, { weekday: 'long' }) };
};
// What needs doing now, the most pressing first. Each one leads to its list.
const doNow = () => {
  const wait = S.orders.filter(o => o.status === 'ready' && !o.packed), n = f => wait.filter(f).length, road = S.orders.filter(onRoad), r = S.orders.length ? reorder() : { rows: [] }, low = r.few ? S.items.filter(i => i.count <= +pref('lowAt')).length : r.rows.length;
  return [[n(o => urgent(o) === 'late'), k => `${k === 1 ? 'order is' : 'orders are'} past the ship-by date`, 'data-due="late"', 1], [n(o => urgent(o) === 'today'), k => `${k === 1 ? 'order is' : 'orders are'} due within a day`, 'data-due="today"'],
    [n(isShort), k => `${k === 1 ? 'order needs' : 'orders need'} parts you don’t have`, 'data-due="short"', 1], [n(o => o.check), k => `${k === 1 ? 'address needs' : 'addresses need'} a look`, 'data-due="address"'], [n(o => o.customs === 'need' && o.store !== 'sample'), k => `${k === 1 ? 'order needs' : 'orders need'} a customs form`, 'data-due="customs"'],
    [road.filter(PARCELS.find(p => p[0] === 'problem')[2]).length, k => `${k === 1 ? 'parcel has' : 'parcels have'} a problem`, 'data-parcels="problem"', 1], [road.filter(stuck).length, k => `${k === 1 ? 'parcel hasn’t' : 'parcels haven’t'} moved for ${STILL} days`, 'data-parcels="still"'],
    [low, k => r.few ? `${k === 1 ? 'part is' : 'parts are'} running low` : `${k === 1 ? 'part' : 'parts'} to order`, r.few ? 'data-lowparts' : 'data-toreorder']].filter(x => x[0]);
};
// The page before the first order comes in. widgets.js has the one after that.
V.home = () => {
  const low = S.items.filter(i => i.count <= +pref('lowAt')).sort((a, b) => a.count - b.count).slice(0, 5), todo = setUp().filter(x => !x[0]), next = icon('right');
  const lowList = low.length ? `<div class="rows" style="margin:0">${low.map(i => `<button data-i="${i.id}">${partCell(i)}<b class="${i.count ? '' : 'back'}">${i.count || '<span class="say">None left</span>'}</b></button>`).join('')}</div>` : '<p class="dim">Nothing is running low.</p>';
  const setup = `<section class="panel span5"><div class="top" style="margin:0"><h2>To finish setting up</h2></div><div class="rows" style="margin-top:6px">${todo.map(([, t, w, go]) => `<button data-view="${go}"><span><b>${t}</b><br><span class="dim sm">${w}</span></span>${next}</button>`).join('')}</div></section>`, lows = `<section class="panel span5"><div class="top"><h2>Running low</h2></div>${lowList}</section>`;
  return `<div class="page"><div class="head"><h1>Home</h1></div><div class="home"><section class="panel hero"><div><h2 style="font-size:27px;letter-spacing:-.02em">Welcome to OpenShip</h2><p style="margin-top:6px;max-width:440px">Connect your store, and its orders come in by themselves, sorted and ready to pack.</p></div><div class="acts" style="margin:0"><button class="btn go" data-view="stores">Connect a store</button></div></section>${todo.length ? setup : lows}</div></div>`;
};
Object.assign(A, {
  go(t) { Object.assign(S, NOSIFT, { view: 'orders' }); A.tab(t); },
  toreorder: () => A.view('reorder'),
  lowparts() { S.q = ''; S.by = { brand: '', kind: '', stock: 'low' }; A.view('items'); },
  open(id) { S.dialog = null; const o = S.orders.find(o => o.id === +id); Object.assign(S, NOSIFT, { view: 'orders', tab: o.status }); A.o(id); },
  due(k) { Object.assign(S, NOSIFT, { view: 'orders', dueBy: k, oq: '' }); A.tab('ready'); },
});
document.addEventListener('mouseover', e => {
  const t = e.target.closest?.('[data-tip]'); let x = $('#tip');
  if (!t) return x?.remove();
  if (!x) { x = document.createElement('div'); x.id = 'tip'; document.body.append(x); }
  x.textContent = t.dataset.tip;
  const r = t.getBoundingClientRect();
  x.style.left = `${Math.min(innerWidth - x.offsetWidth / 2 - 6, Math.max(x.offsetWidth / 2 + 6, t.tagName === 'circle' ? e.clientX : r.left + r.width / 2))}px`;
  x.style.top = `${t.tagName === 'circle' ? e.clientY - 6 : r.top}px`;
});
