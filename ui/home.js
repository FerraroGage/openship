'use strict';
// Home: everything at a glance, worked out from the orders on this computer. Reports are in reports.js.
const sold = n => { const from = new Date(); from.setHours(0, 0, 0, 0); from.setDate(from.getDate() - n + 1); return FACTS().all.filter(f => f.sold && f.t >= from).map(f => f.o); };
const perDay = n => { const v = Array.from({ length: n }, (_, i) => { const d = new Date(); d.setDate(d.getDate() - n + 1 + i); return { d, k: day(d), t: 0, by: {} }; }); const at = new Map(v.map(x => [x.k, x])); for (const o of sold(n)) { const x = at.get(day(new Date(o.placed))); if (x) { x.t += o.total; x.by[shopOf(o)] = (x.by[shopOf(o)] || 0) + o.total; } } return v; };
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
const bestTable = v => v.length ? `<table class="rep"><thead><tr><th>Part</th><th class="num">Sold</th><th class="num">Sales</th></tr></thead><tbody>${v.map(x => `<tr${x.i ? ` data-i="${x.i.id}"` : ''}><td>${partCell(x.i, x.l)}</td><td class="num">${x.n.toLocaleString()}</td><td class="num">${money(x.t)}</td></tr>`).join('')}</tbody></table>` : '<p class="dim">Nothing sold yet.</p>';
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
const todayPanel = () => {
  const t = today(), than = (a, b, show) => !t.usual ? '' : `<small>${show(b)} is usual</small>`;
  return `<div class="top"><h2>Today</h2></div><div class="tiles two3"><div><strong>${t.n.toLocaleString()}</strong><span>${t.n === 1 ? 'new order' : 'new orders'}</span>${than(t.n, t.usual?.n, n => round(n).toLocaleString())}</div><div><strong>${money(t.t)}</strong><span>in sales</span>${than(t.t, t.usual?.t, money)}</div><div><strong>${t.packed.toLocaleString()}</strong><span>packed</span></div></div><p class="dim sm" style="margin-top:12px">${t.usual ? `Usual is what a ${t.name} brings by this time of day.` : `After two ${t.name}s this also shows what is usual by now.`}</p>`;
};
// What needs doing now, the most pressing first. Each one leads to its list.
const doNow = () => {
  const wait = S.orders.filter(o => o.status === 'ready' && !o.packed), n = f => wait.filter(f).length, road = FACTS().all.map(f => f.o).filter(onRoad), r = S.orders.length ? reorder() : { rows: [] }, low = r.few ? S.items.filter(i => i.count <= +pref('lowAt')).length : r.rows.length;
  return [[n(o => urgent(o) === 'late'), k => `${k === 1 ? 'order is' : 'orders are'} past the ship-by date`, 'data-due="late"', 1], [n(o => urgent(o) === 'today'), k => `${k === 1 ? 'order is' : 'orders are'} due within a day`, 'data-due="today"'],
    [n(isShort), k => `${k === 1 ? 'order needs' : 'orders need'} parts you don’t have`, 'data-due="short"', 1], [n(o => o.check), k => `${k === 1 ? 'address needs' : 'addresses need'} a look`, 'data-due="address"'], [n(o => o.customs === 'need' && o.store !== 'sample'), k => `${k === 1 ? 'order needs' : 'orders need'} a customs form`, 'data-due="customs"'],
    [road.filter(PARCELS.find(p => p[0] === 'problem')[2]).length, k => `${k === 1 ? 'parcel has' : 'parcels have'} a problem`, 'data-parcels="problem"', 1], [road.filter(stuck).length, k => `${k === 1 ? 'parcel hasn’t' : 'parcels haven’t'} moved for ${STILL} days`, 'data-parcels="still"'],
    [low, k => r.few ? `${k === 1 ? 'part is' : 'parts are'} running low` : `${k === 1 ? 'part' : 'parts'} to order`, r.few ? 'data-lowparts' : 'data-toreorder']].filter(x => x[0]);
};
V.home = () => {
  const wait = S.orders.filter(o => o.status === 'ready' && !o.packed), groups = new Set(wait.map(o => o.key)).size;
  const list = sold(30), v = perDay(30), low = S.items.filter(i => i.count <= +pref('lowAt')).sort((a, b) => a.count - b.count).slice(0, 5), todo = setUp().filter(x => !x[0]), now = S.orders.length ? doNow() : [], next = icon('box').replace(DRAW.box, '<path d="M9 5l7 7-7 7"/>');
  const hero = S.orders.length ? `<div><strong>${wait.length}</strong><p>${wait.length === 1 ? 'order' : 'orders'} to pack${groups && groups < wait.length ? `, in ${groups} groups` : ''}</p></div>${wait.length ? `<ul>${together(wait).slice(0, 4).map(g => `<li><b>${g.length}</b><span>${g[0].lines.map(l => esc(thing(l))).join(', ')}</span><span class="dim">${esc(partOf(g[0].lines[0] || {}))}</span></li>`).join('')}</ul>` : ''}<div class="acts" style="margin:0"><button class="btn go" data-packthese="all"${wait.length ? '' : ' disabled'}>Start packing</button><button class="btn q" data-view="orders">See orders</button></div>`
    : `<div><h2 style="font-size:27px;letter-spacing:-.02em">Welcome to OpenShip</h2><p style="margin-top:6px;max-width:440px">Connect your store, and its orders come in by themselves, sorted and ready to pack.</p></div><div class="acts" style="margin:0"><button class="btn go" data-view="stores">Connect a store</button></div>`;
  const lowList = low.length ? `<div class="rows" style="margin:0">${low.map(i => `<button data-i="${i.id}">${partCell(i)}<b class="${i.count ? '' : 'back'}">${i.count || '<span class="say">None left</span>'}</b></button>`).join('')}</div>` : '<p class="dim">Nothing is running low.</p>';
  const setup = `<section class="panel span5"><div class="top" style="margin:0"><h2>To finish setting up</h2></div><div class="rows" style="margin-top:6px">${todo.map(([, t, w, go]) => `<button data-view="${go}"><span><b>${t}</b><br><span class="dim sm">${w}</span></span>${next}</button>`).join('')}</div></section>`, lows = `<section class="panel span5"><div class="top"><h2>Running low</h2></div>${lowList}</section>`;
  if (!S.orders.length) return `<div class="page"><div class="head"><h1>Home</h1></div><div class="home"><section class="panel hero">${hero}</section>${todo.length ? setup : lows}</div></div>`;
  return `<div class="page"><div class="head"><h1>Home</h1></div><div class="home"><div class="stack fill span7"><section class="panel hero">${hero}</section><section class="panel o-today">${todayPanel()}</section></div>
    <div class="stack fill span5"><section class="panel o-now"><div class="top" style="margin:0"><h2>To do now</h2></div>${now.length ? `<div class="rows donow">${now.map(([n, t, go, bad]) => `<button ${go}><span><b${bad ? ' class="back"' : ''}>${bad ? `<span class="say">${n.toLocaleString()}</span>` : n.toLocaleString()}</b> ${t(n)}</span>${next}</button>`).join('')}</div>` : `<p class="dim" style="margin-top:8px">${wait.length ? 'Nothing is late, short or in trouble.' : 'Nothing is waiting for you.'}</p>`}</section>${todo.length ? setup : lows}</div>
    <div class="flow panel span12">${Object.entries(STATE).map(([k, x]) => `<button data-go="${k}">${tile(k)}<span><strong>${S.orders.filter(o => o.status === k).length}</strong><em>${x[0]}</em></span></button>`).join('')}</div>
    ${parcelCounts()}
    <section class="panel span7"><div class="top"><h2>Sales, last 30 days</h2><b>${whole(sum(v.map(x => x.t)))}</b></div>${chart(v)}</section><section class="panel span5"><div class="top"><h2>By store</h2></div>${ring(list)}</section>
    <section class="panel span7"><div class="top"><h2>Frequently sold</h2><button class="link" data-view="reports">Reports</button></div>${bestTable(byPart(list).slice(0, 5))}</section>
    <section class="panel span5"><div class="top"><h2>Newest orders</h2><button class="link" data-view="orders">All orders</button></div><div class="rows" style="margin:0">${S.orders.slice(0, 5).map(o => `<button data-open="${o.id}"><span class="at">${logo(shopOf(o))}<span>${esc(o.to.name) || esc(o.no)}<br><span class="dim sm">${esc(o.lines[0] ? thing(o.lines[0]) : '')}</span></span></span><span class="num">${money(o.total)}</span></button>`).join('')}</div></section></div></div>`;
};
Object.assign(A, {
  go(t) { Object.assign(S, { view: 'orders', store: '', service: '', dueBy: '', parcel: '', door: '' }); A.tab(t); },
  toreorder() { A.view('reports'); const at = () => $('#to-order')?.scrollIntoView({ block: 'start' }); at(); setTimeout(at, 400); },
  lowparts() { S.q = ''; S.by = { brand: '', kind: '', stock: 'low' }; A.view('items'); },
  open(id) { S.dialog = null; const o = S.orders.find(o => o.id === +id); Object.assign(S, { view: 'orders', tab: o.status, store: '', service: '', dueBy: '', parcel: '', door: '' }); A.o(id); },
  due(k) { Object.assign(S, { view: 'orders', dueBy: k, store: '', service: '', oq: '', door: '' }); A.tab('ready'); },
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
