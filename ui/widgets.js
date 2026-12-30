'use strict';
// Home is made of widgets on a grid. The setting "homeBoard" is a list of { k: which one, i: its number when there are
// two of a kind, s: its size, o: its own choices }, and empty for the usual page. What isn't known is left out. Every
// widget is one entry in WIDGETS, and only works out and draws what fits into its size. home.js does the sums.
Object.assign(S, { wgOpen: '', wgAt: {} });
// Its name, how many of four columns it takes, and how many rows.
const WSIZES = { small: ['Small', 1, 1], flat: ['Flat', 2, 1], medium: ['Medium', 2, 2], tall: ['Tall', 2, 4], wide: ['Wide', 4, 2] }, WROW = 140, WMOST = 24;
const WIDGETS = {};
const WREADY = [
  ['Usual', [['pack', 'medium'], ['now', 'medium'], ['new', 'wide'], ['today', 'flat'], ['low', 'medium'], ['packed', 'small'], ['spend', 'small'], ['sales', 'medium'], ['bystore', 'medium']]],
  ['Packing bench', [['left', 'small'], ['due', 'small'], ['packed', 'small'], ['clock', 'small'], ['new', 'wide'], ['pack', 'medium'], ['most', 'medium'], ['noted', 'medium'], ['low', 'medium']]],
  ['Owner', [['sales', 'wide'], ['today', 'flat'], ['spend', 'small'], ['packed', 'small'], ['bystore', 'medium'], ['sold', 'medium'], ['now', 'medium'], ['mail', 'medium']]],
  ['Just the numbers', [['left', 'small'], ['due', 'small'], ['hold', 'small'], ['packed', 'small'], ['today', 'flat'], ['sales', 'flat'], ['mail', 'small'], ['trouble', 'small'], ['backs', 'small'], ['noted', 'small'], ['spend', 'small'], ['low', 'small'], ['shops', 'small'], ['clock', 'small']]],
];
const homeSet = l => l.map(([k, s]) => ({ k, id: k, s, o: {} })), homeUsual = () => homeSet(WREADY[0][1]);
let homeRead = { of: null };
const homeKept = () => {
  const of = pref('homeBoard'); if (homeRead.of === of) return homeRead.v;
  let l = null; try { l = JSON.parse(of || 'null'); } catch { /* the usual one */ }
  const had = new Set(), v = [];
  for (const x of Array.isArray(l) ? l.slice(0, 200) : []) {
    const W = x && typeof x === 'object' && Object.hasOwn(WIDGETS, x.k) && WIDGETS[x.k]; if (!W || v.length >= WMOST) continue;
    let n = Number.isInteger(x.i) && x.i > 1 && x.i < 100 ? x.i : 1; while (had.has(`${x.k}${n}`)) n++;
    if (n > 1 && !W.many) continue;
    had.add(`${x.k}${n}`);
    const o = {}, typed = x.o && typeof x.o === 'object' ? x.o : {};
    for (const [key, , , , several] of W.opts || []) { const t = typed[key]; if (typeof t === 'string') o[key] = several ? t.split(',').filter(c => /^\w+$/.test(c)).join() : t.replace(/\W/g, ''); }
    if (x.k === 'note' && typeof typed.text === 'string') o.text = typed.text.slice(0, 4000);
    v.push({ k: x.k, id: n > 1 ? `${x.k}${n}` : x.k, n, s: Object.hasOwn(WSIZES, x.s) ? x.s : W.size, o });
  }
  // An empty list is somebody's own choice. One with nothing known in it isn't.
  homeRead = { of, v: v.length || Array.isArray(l) && !l.length ? v : homeUsual() };
  return homeRead.v;
};
const homeText = l => { const t = v => JSON.stringify(v.map(x => ({ k: x.k, ...(x.n > 1 ? { i: x.n } : {}), s: x.s, ...(Object.keys(x.o).length ? { o: x.o } : {}) }))), v = t(l); return v === t(homeUsual()) ? '' : v; };
const optOf = (x, key) => x.o[key] ?? WIDGETS[x.k].opts.find(o => o[0] === key)[3];

{
// What several widgets need of the orders, in one go for each new list, and again after a while because orders get late.
const seen_ = everyFew(() => {
  const r = { wait: [], due: [], late: 0, hold: [], noted: [], shops: new Map(), all: new Set(), groups: new Set() };
  for (const o of S.orders) {
    const shop = shopOf(o); r.all.add(shop);
    if (o.status === 'hold') r.hold.push(o);
    if (o.status !== 'ready' || o.packed) continue;
    r.wait.push(o); r.groups.add(o.key); r.shops.set(shop, (r.shops.get(shop) || 0) + 1);
    const u = urgent(o); if (u) { r.due.push(o); if (u === 'late') r.late++; }
    if (notedIn(o)) r.noted.push(o);
  }
  const at = new Map(r.wait.map(o => [o, Date.parse(o.placed) || 0])); r.wait.sort((a, b) => at.get(b) - at.get(a) || b.id - a.id);
  r.due.sort((a, b) => Date.parse(a.due) - Date.parse(b.due));
  return r;
});
const kept = new Map(), once = (k, f) => { const t = Math.floor(Date.now() / 6e4), c = kept.get(k); if (c && c.o === S.orders && c.i === S.items && c.t === t) return c.v; const v = f(); kept.set(k, { o: S.orders, i: S.items, t, v }); return v; };
const DAYS = [['7', '7 days'], ['30', '30 days'], ['90', '90 days']], days = def => ['days', 'How far back', DAYS, def], lastDays = x => `last ${optOf(x, 'days')} days`;
const ago = t => { const m = Math.floor((Date.now() - Date.parse(t)) / 6e4); return m >= 1 && m < 60 ? `${many(m, 'minute')} ago` : howOld(t); };
const agoOf = o => `<em data-ago="${esc(o.placed)}">${ago(o.placed)}</em>`;

// How many rows of a list there is room for. A heading takes 35 pixels, and the panel's own edge 32.
const fits = (z, px) => z.s === 'flat' ? Math.floor(108 / px) : Math.floor((WSIZES[z.s][2] * (WROW + 12) - 12 - 67) / px) * (z.s === 'wide' ? 2 : 1);
const top_ = (t, right = '') => `<div class="top whead"><h2>${t}</h2>${right}</div>`, none = t => `<p class="dim wnone">${t}</p>`;
const num = (t, n, sub, go = '', bad) => `<button class="wnum"${go ? ` ${go}` : ' tabindex="-1"'}><span class="wt">${t}</span><strong class="${bad ? 'bad' : ''}">${n}</strong><small>${sub}</small></button>`;
const rows_ = (l, px) => `<div class="wrows${px > 50 ? ' two_r' : ''}">${l.join('')}</div>`;
// A number when it is small, a number and the first ones when it is flat, and a list otherwise.
const listed = (z, { title, n, sub, go = '', bad, empty, rows, px = 53, all = 'See all' }) => {
  if (z.s === 'small') return num(title, count(n), n ? sub : empty, go, bad);
  const l = n ? rows(fits(z, px)) : [];
  if (z.s === 'flat') return `<div class="wflat">${num(title, count(n), n ? sub : '', go, bad)}${l.length ? rows_(l, px) : none(empty)}</div>`;
  return top_(title, n && go && all ? `<button class="link" ${go}>${all}${all === 'See all' ? ` ${count(n)}` : ''}</button>` : '') + (l.length ? rows_(l, px) : none(empty));
};
const small_ = (o, l) => pref('showImages') !== '1' ? '' : l ? linePhoto(o, 0, 's') : photoOf({ name: '' }, 's');
const orderRow = (o, end, second) => { const l = o.lines[0]; return `<button data-open="${o.id}" class="wr">${small_(o, l) || '<i></i>'}<span><b class="wno">${l ? partText(partOf(l)) || esc(l.name) : esc(o.no)}</b><small>${second ?? `${esc(l ? thing(l) : 'Nothing')}${o.lines.length > 1 ? `, and ${o.lines.length - 1} more` : ''}`}</small></span><span class="wend">${end}</span></button>`; };
const partRow = (i, l, end) => `<button class="wr"${i ? ` data-big="${i.id}"` : ' tabindex="-1"'}>${listPhoto(i || { name: l?.name }, 's') || '<i></i>'}<span><b class="wno">${partText(i?.partNo || (l && partOf(l)) || i?.no)}</b><small>${esc(i?.name || l?.name)}</small></span><span class="wend">${end}</span></button>`;
const plainRow = (go, a, b, i = icon('right')) => `<button ${go} class="wr plain">${a}<span class="wend">${b}${i}</span></button>`;

// New orders
const newest = (shop, n) => { const l = []; for (const o of seen_().wait) { if (l.length >= n) break; if (!shop || shopOf(o) === shop) l.push(o); } return l; };
const card = (o, cls = '') => {
  const l = o.lines[0], no = l && partOf(l), n = l ? l.count : 0;
  return `<button data-open="${o.id}" data-nw="${o.id}" class="nwo ${cls}"><span class="nwpic">${l ? linePhoto(o, 0, 'full') : photoOf({ name: '' }, 'full')}${n > 1 ? `<i class="nwq">${count(n)} ×</i>` : ''}</span><span class="nwt"><b class="wno" style="--n:${Math.max(6, no ? partLen(no) : 14)}">${no ? partText(no) : esc(l?.name || o.no)}</b><span class="nwn">${n > 1 ? '' : `${n} × `}${esc(l?.name || 'Nothing')}${o.lines.length > 1 ? ` <span class="dim">and ${o.lines.length - 1} more</span>` : ''}</span><small>${logo(shopOf(o))}<span>${esc(o.to.name || STORE[shopOf(o)] || '')}</span>${agoOf(o)}</small></span></button>`;
};
const PHONE_ = matchMedia('(max-width:600px)'), MOSTNEW = { small: 1, flat: 3, medium: 4, tall: 6, wide: 8 }, FITNEW = { small: 1, flat: 2, medium: 3, tall: 4, wide: 5 };
WIDGETS.new = {
  name: 'New orders', what: 'The latest ones, with a big photo and the part number', size: 'wide', icon: 'tag', many: true,
  opts: [['as', 'Show them', [['cards', 'Big cards'], ['list', 'As a list'], ['one', 'One at a time']], 'cards'], ['n', 'How many', [['', 'What fits'], ...'234568'.split('').map(n => [n, n])], '', false, 'More than fit are left out. Fewer are bigger.'],
    ['shop', 'Store', () => { const l = [...seen_().all]; return l.length < 2 ? [] : [['', 'All'], ...l.map(k => [k, STORE[k] || k])]; }, '']],
  draw(x) {
    const shop = optOf(x, 'shop'), as = optOf(x, 'as'), typed = +optOf(x, 'n') || 0, z = x.s, all = shop ? seen_().shops.get(shop) || 0 : seen_().wait.length, title = `New orders${shop ? `, ${STORE[shop] || shop}` : ''}`;
    const go = shop ? `data-openstore="${esc(shop)}"` : 'data-go="ready"', head = top_(title, all ? `<button class="link" ${go}>See all ${count(all)}</button>` : '');
    if (!all) return top_(title) + none('No new order is waiting.');
    if (as === 'one' && z !== 'small') {
      const n = Math.min(all, 50), l = newest(shop, n), at = Math.min(S.wgAt[x.id] || 0, n - 1), turn = `<span class="wturn"><button class="btn sq" data-wgturn="${x.id}|-1" aria-label="The one before"${at < 1 ? ' disabled' : ''}>${icon('left')}</button><span>${at + 1} of ${count(all)}</span><button class="btn sq" data-wgturn="${x.id}|1" aria-label="The next one"${at >= n - 1 ? ' disabled' : ''}>${icon('right')}</button></span>`;
      return z === 'flat' ? `<div class="wone">${card(l[at], 'flat_')}${turn}</div>` : top_(title, turn) + card(l[at], z === 'tall' ? 'up_' : 'side_');
    }
    if (as === 'list' && z !== 'small') {
      const px = z === 'flat' ? 54 : 74, can = fits({ s: z }, px), l = newest(shop, Math.min(typed || can, can)).map(o => card(o, 'line_'));
      return z === 'flat' ? `<div class="wnews aslist">${l.join('')}</div>` : `${head}<div class="wnews aslist">${l.join('')}</div>`;
    }
    const n = Math.min(typed || (z === 'medium' && PHONE_.matches ? 4 : FITNEW[z]), MOSTNEW[z]), l = newest(shop, n);
    return `${['small', 'flat'].includes(z) ? '' : head}<div class="wnews" style="--c:${z === 'tall' ? Math.min(2, l.length) : Math.min(n, Math.max(l.length, 2))}">${l.map(o => card(o, ['small', 'flat'].includes(z) ? 'flat_' : '')).join('')}</div>`;
  },
};

WIDGETS.pack = {
  name: 'To pack', what: 'How many wait, the biggest groups, and Start packing', size: 'medium', cls: 'hero', icon: 'box',
  draw({ s }) {
    const r = seen_(), n = r.wait.length, start = `<button class="btn go" data-packthese="all"${n ? '' : ' disabled'}>Start packing</button>`, see = '<button class="btn q" data-view="orders">See orders</button>';
    const how = `<div class="whow"><strong>${count(n)}</strong><p>${n === 1 ? 'order' : 'orders'} to pack${r.groups.size && r.groups.size < n && s !== 'small' ? `, in ${many(r.groups.size, 'group')}` : ''}</p></div>`;
    if (s === 'small') return how + start;
    if (s === 'flat') return `<div class="wflat packf">${how}<div class="acts">${start}${see}</div></div>`;
    const l = once('groups', () => together(r.wait)).slice(0, { medium: 3, wide: 6, tall: 11 }[s]).map(g => `<li><b>${g.length}</b><span>${g[0].lines.map(l => esc(thing(l))).join(', ') || 'Nothing'}</span><span class="dim wno">${partText(partOf(g[0].lines[0] || {}))}</span></li>`).join('');
    return `<div class="wpack">${how}${l ? `<ul>${l}</ul>` : ''}<div class="acts">${start}${see}</div></div>`;
  },
};
WIDGETS.left = {
  name: 'Orders left', what: 'One big number: everything still to pack', size: 'small', icon: 'list',
  draw({ s }) { const r = seen_(), n = r.wait.length, soon = r.due.length, sub = !n ? 'All packed' : `${n === 1 ? 'order' : 'orders'}, in ${many(r.groups.size, 'group')}`; return `<button class="wnum${s === 'small' || s === 'flat' ? '' : ' huge_'}" data-go="ready"><span class="wt">Orders left</span><strong>${count(n)}</strong><small>${sub}${s !== 'small' && soon ? `. ${soon} due by tomorrow` : ''}</small></button>`; },
};
WIDGETS.due = {
  name: 'Due today and late', what: 'What has to go out first', size: 'small', icon: 'up',
  draw(z) {
    const r = seen_(), a = r.late, b = r.due.length - a, two = `<div class="wtwo">${[['late', a, 'late', a], ['today', b, z.s === 'flat' ? 'soon' : 'due by tomorrow', 0]].map(([k, n, t, bad]) => `<button data-due="${k}"><strong class="${bad ? 'bad' : ''}">${count(n)}</strong><small>${t}</small></button>`).join('')}</div>`;
    const l = k => rows_(r.due.slice(0, k).map(o => orderRow(o, due(o))), 53);
    if (z.s === 'small') return `<span class="wt">Due</span>${two}`;
    if (z.s === 'flat') return `<div class="wflat"><div class="wnum"><span class="wt">Due</span>${two}</div>${r.due.length ? l(2) : none('Nothing is late or due by tomorrow.')}</div>`;
    return top_('Due today and late', r.due.length ? `<button class="link" data-due="today">See all ${count(r.due.length)}</button>` : '') + (r.due.length ? l(fits(z, 53)) : none('Nothing is late or due by tomorrow.'));
  },
};
WIDGETS.shops = {
  name: 'Each store’s orders', what: 'How many wait at each store', size: 'medium', icon: 'link',
  draw(z) {
    const l = [...seen_().shops].sort((a, b) => b[1] - a[1]), head = 'Orders by store';
    if (!l.length) return top_(head) + none('Nothing is waiting to ship.');
    if (z.s === 'small' || z.s === 'flat') return `<span class="wt">${head}</span><div class="wshops">${l.slice(0, z.s === 'small' ? 4 : 8).map(([k, n]) => `<button data-openstore="${esc(k)}" title="${esc(STORE[k] || k)}">${logo(k)}<b>${count(n)}</b></button>`).join('')}</div>`;
    return top_(head) + rows_(l.slice(0, fits(z, 41)).map(([k, n]) => plainRow(`data-openstore="${esc(k)}"`, `<span class="at">${logo(k)}${esc(STORE[k] || k)}</span>`, `<b>${count(n)}</b>`)), 41);
  },
};
WIDGETS.hold = {
  name: 'On hold', what: 'Orders that wait for something', size: 'medium', icon: 'hold',
  draw: z => { const l = seen_().hold; return listed(z, { title: 'On hold', n: l.length, sub: l.length === 1 ? 'order waits' : 'orders wait', go: 'data-go="hold"', empty: 'Nothing is on hold.', rows: k => l.slice(0, k).map(o => orderRow(o, o.until ? `until ${esc(nice(new Date(`${o.until}T12:00`)))}` : agoOf(o))) }); },
};
WIDGETS.mail = {
  name: 'Messages waiting', what: 'Emails from buyers that nobody has read', size: 'medium', icon: 'mail',
  draw(z) {
    if (!inboxShown()) return top_('Messages') + none(S.far ? 'The inbox is on the PC.' : 'Connect your email, and buyers’ messages show up here.');
    const l = chats().filter(t => t.unread && t.order);
    return listed(z, { title: 'Messages', n: l.length, sub: 'not read yet', go: 'data-view="inbox"', empty: 'Everything is read.', all: 'Inbox', rows: k => l.slice(0, k).map(t => `<button data-wgchat="${esc(t.key)}" class="wr nop"><span><b>${esc(t.got.name || t.got.who)}</b><small>${esc(plainSubject(t.last.subject) || 'No subject')}</small></span><span class="wend">${esc(mailWhen(t.last.at))}</span></button>`) });
  },
};
WIDGETS.noted = {
  name: 'Notes to read', what: 'Orders with a buyer’s message or a note of yours', size: 'medium', icon: 'file',
  draw(z) {
    const l = seen_().noted, said = o => { const n = o.note || o.lines.find(l => l.note)?.note; return n ? esc(n) : `“${esc(o.said || o.gift || o.lines.find(l => l.said)?.said)}”`; };
    return listed(z, { title: 'Notes to read', n: l.length, sub: l.length === 1 ? 'order has a note' : 'orders have a note', go: 'data-due="noted"', empty: 'No order has a note.', rows: k => l.slice(0, k).map(o => orderRow(o, logo(shopOf(o)), said(o))) });
  },
};
WIDGETS.trouble = {
  name: 'Parcels with a problem', what: 'What the carrier says went wrong', size: 'medium', icon: 'truck',
  draw(z) { const l = once('trouble', () => roadNow().all.filter(o => onRoad(o) && placeNow(o) === 'problem')); return listed(z, { title: 'Parcel problems', n: l.length, bad: l.length, sub: l.length === 1 ? 'parcel has one' : 'parcels have one', go: 'data-parcels="problem"', empty: 'No parcel has a problem.', rows: k => l.slice(0, k).map(o => orderRow(o, esc(nice(new Date(whenSent(o)))), `${esc(o.no)}, ${esc(o.to.name)}`)) }); },
};
WIDGETS.backs = {
  name: 'Returns waiting', what: 'What is on its way back to you', size: 'medium', icon: 'back',
  draw: z => { const l = backNow().l.waiting; return listed(z, { title: 'Returns waiting', n: l.length, sub: 'on the way back', go: 'data-backtab="waiting"', empty: 'Nothing is on its way back.', rows: k => l.slice(0, k).map(o => orderRow(o, esc(nice(new Date(backAt(o)))), `${esc(o.no)}, ${esc(o.to.name)}`)) }); },
};
WIDGETS.low = {
  name: 'Running low', what: 'Parts that are nearly gone', size: 'medium', icon: 'down',
  draw: z => { const at = +pref('lowAt'), l = S.items.filter(i => i.count <= at).sort((a, b) => a.count - b.count); return listed(z, { title: 'Running low', n: l.length, sub: l.length === 1 ? 'part' : 'parts', go: 'data-lowparts', empty: 'Nothing is running low.', rows: k => l.slice(0, k).map(i => partRow(i, null, i.count > 0 ? `<b>${count(i.count)} left</b>` : '<span class="back"><span class="say">None left</span></span>')) }); },
};
WIDGETS.now = {
  name: 'To do now', what: 'What is late, short or in trouble, the most pressing first', size: 'medium', cls: 'o-now', icon: 'check',
  draw(z) {
    const l = once('now', doNow), say_ = ([n, t, , bad]) => `<span><b class="${bad ? 'back' : ''}">${bad ? `<span class="say">${count(n)}</span>` : count(n)}</b> ${t(n)}</span>`, quiet = seen_().wait.length ? 'Nothing is late, short or in trouble.' : 'Nothing is waiting for you.';
    if (z.s === 'small') return l.length ? `<span class="wt">To do now</span><button class="wfirst" ${l[0][2]}>${say_(l[0])}</button>${l.length > 1 ? `<small class="dim">and ${many(l.length - 1, 'more thing')}</small>` : ''}` : `<span class="wt">To do now</span>${none(quiet)}`;
    return (z.s === 'flat' ? '<span class="wt">To do now</span>' : top_('To do now')) + (l.length ? rows_(l.slice(0, z.s === 'flat' ? 2 : fits(z, 41)).map(x => plainRow(x[2], say_(x), '')), 41) : none(quiet));
  },
};
WIDGETS.today = {
  name: 'Today', what: 'New orders, sales and what is packed, next to the usual', size: 'flat', cls: 'o-today', icon: 'chart',
  draw({ s }) {
    const t = once('today', today), one = (n, w, usual) => `<div><strong>${n}</strong><span>${w}</span>${usual ? `<small>${usual} is usual</small>` : ''}</div>`;
    const why = tip(t.usual ? `Usual is what a ${t.name} brings by this time of day.` : `After two ${t.name}s this also shows what is usual by now.`), l = [one(count(t.n), t.n === 1 ? 'new order' : 'new orders', t.usual && round(t.usual.n).toLocaleString()), one(money(t.t), 'in sales', t.usual && money(t.usual.t)), one(count(t.packed), 'packed')];
    if (s === 'small') return `<span class="wt">Today</span><div class="wtwo sum_"><div><strong>${count(t.n)}</strong><small>${t.n === 1 ? 'order' : 'orders'}</small></div><div><strong>${whole(t.t)}</strong><small>in sales</small></div></div>`;
    const by = s === 'tall' ? once('todayby', () => byStore(sold(1))) : [];
    return `${top_('Today', why)}<div class="wtoday">${l.join('')}</div>${s === 'tall' ? `<h3 class="wsub">Sales by store</h3>${by.length ? rows_(by.slice(0, 6).map(([k, c]) => plainRow(`data-openstore="${esc(k)}"`, `<span class="at">${logo(k)}${esc(STORE[k])}</span>`, `<b>${money(c)}</b>`)), 41) : none('Nothing sold yet today.')}` : ''}`;
  },
};
const barsFor = n => once(`bars${n}`, () => perDay(n)), chartOf = (v, n) => `<div class="wchart">${chart(v).replace('class="days', `class="days${n > 60 ? ' thin' : ''}`)}</div>`;
WIDGETS.sales = {
  name: 'Sales', what: 'A bar for each day', size: 'medium', icon: 'chart', opts: [days('30')],
  draw(x) {
    const n = +optOf(x, 'days'), v = barsFor(n), all = whole(sum(v.map(d => d.t)));
    if (x.s === 'small') return `<span class="wt">Sales, ${n} days</span><strong class="wsum">${all}</strong>${chartOf(v.slice(-30), 0).replace(/<div class="ends".*$/, '</div>')}`;
    if (x.s === 'flat') return `<div class="wflat">${num(`Sales, ${n} days`, all, 'in all', 'data-view="reports"')}${chartOf(v, n)}</div>`;
    return `${top_(`Sales, ${lastDays(x)}`, `<b>${all}</b>`)}${x.s === 'medium' ? '' : barsKey(v)}${chartOf(v, n)}`;
  },
};
WIDGETS.bystore = {
  name: 'Sales by store', what: 'Which store brings how much', size: 'medium', icon: 'link', opts: [days('30')],
  draw(x) {
    const n = +optOf(x, 'days'), list = once(`sold${n}`, () => sold(n)), v = once(`by${n}`, () => byStore(list)), t = sum(v.map(a => a[1]));
    const title = `Sales by store, ${n} days`, bar = `<div class="dollar" role="img" aria-label="${v.map(([s, c]) => `${STORE[s]} ${pct(c, t)}%`).join(', ')}">${v.map(([s, c]) => `<i style="flex-grow:${c};background:${shopColor(s)}" data-tip="${STORE[s]}: ${whole(c)}"></i>`).join('')}</div>`;
    if (!t) return top_('Sales by store') + none('Sales show up here once orders come in.');
    if (x.s === 'small') return `<span class="wt">Sales by store</span>${bar}<small class="wbest"><b>${STORE[v[0][0]]}</b> ${pct(v[0][1], t)}% of ${n} days</small>`;
    if (x.s === 'flat') return `<span class="wt">${title}</span>${bar}<ul class="key row">${v.slice(0, 4).map(([s, c]) => `<li><i style="--c:${shopColor(s)}"></i><span>${STORE[s]}</span> <b>${whole(c)}</b></li>`).join('')}</ul>`;
    return top_('Sales by store', `<span class="dim">${lastDays(x)}</span>`) + `<div class="wring">${ring(list)}</div>`;
  },
};
WIDGETS.spend = {
  name: 'Spent on labels', what: 'The last 7 days, and what a label costs', size: 'small', icon: 'label',
  draw(z) {
    const r = once('spend', () => { const F = FACTS(), from = +addDays(dayStart(new Date()), -6), l = []; for (const f of [...F.all, ...F.again]) if (f.post) { const t = localTime(f.o.label.at) || localTime(f.o.shippedAt) || f.t; if (t >= from) l.push([f.o, t, f.post]); } return { l: l.sort((a, b) => b[1] - a[1]), t: sum(l.map(a => a[2])) }; }), n = r.l.length;
    const sub = n ? `${many(n, 'label')}, ${money(r.t / n)} each` : 'No label in 7 days';
    if (z.s === 'small') return num('Labels, 7 days', money(r.t), sub, 'data-view="shipments"');
    const l = k => r.l.slice(0, k).map(([o, t, c]) => `<button data-open="${o.id}" class="wr nop"><span><b>${esc(o.label.service || o.label.carrier || 'Label')}</b><small>${esc(o.no)}, ${esc(nice(new Date(t)))}</small></span><span class="wend"><b>${money(c)}</b></span></button>`);
    if (z.s === 'flat') return `<div class="wflat">${num('Labels, 7 days', money(r.t), sub, 'data-view="shipments"')}${n ? rows_(l(2), 53) : none('What you buy shows up here.')}</div>`;
    return top_('Spent on labels, last 7 days', `<b>${money(r.t)}</b>`) + (n ? `<p class="dim wline">${sub} on average</p>${rows_(l(fits({ s: z.s }, 53) - (z.s === 'wide' ? 2 : 1)), 53)}` : none('No label was bought in the last 7 days.'));
  },
};
WIDGETS.packed = {
  name: 'Packed today', what: 'How many, and how many an hour', size: 'small', icon: 'check',
  draw(z) {
    const r = once('packed', () => { const now = new Date(), k = day(now); return { l: S.orders.filter(o => o.packedAt?.startsWith(k)).sort((a, b) => a.packedAt < b.packedAt ? 1 : -1), p: packingOf({ from: +dayStart(now), to: +now }) }; });
    const speed = r.p.timed >= 5 ? `${Math.round(36e5 / r.p.each)} orders an hour` : r.l.length ? 'too few to time yet' : 'Nothing packed yet today';
    return listed(z, { title: 'Packed today', n: r.l.length, sub: speed, go: 'data-view="reports"', all: r.p.timed >= 5 ? speed : 'Reports', empty: 'Nothing packed yet today.', rows: k => r.l.slice(0, k).map(o => orderRow(o, esc(new Date(localTime(o.packedAt)).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit', ...hours() })))) });
  },
};
WIDGETS.sold = {
  name: 'Frequently sold', what: 'The parts that sell the most', size: 'medium', icon: 'tag', opts: [days('30')],
  draw(x) {
    const n = +optOf(x, 'days'), l = once(`parts${n}`, () => { const from = +addDays(dayStart(new Date()), 1 - n); return tally(FACTS().all.filter(f => f.t >= from), a => a.k).sort((a, b) => b.n - a.n || b.t - a.t); });
    const row = r => partRow(r.i, r.l, `<b>${count(r.n)} sold</b>`);
    if (!l.length) return top_('Frequently sold') + none(`Nothing sold in the ${lastDays(x)}.`);
    if (x.s === 'small') return `<span class="wt">Frequently sold</span>${row(l[0])}<small class="dim">${lastDays(x)[0].toUpperCase()}${lastDays(x).slice(1)}</small>`;
    if (x.s === 'flat') return `<div class="wflat"><div class="wnum"><span class="wt">Frequently sold</span><small>${lastDays(x)[0].toUpperCase()}${lastDays(x).slice(1)}</small></div>${rows_(l.slice(0, 2).map(row), 53)}</div>`;
    return top_('Frequently sold', `<span class="dim">${lastDays(x)}</span>`) + rows_(l.slice(0, fits(x, 53)).map(row), 53);
  },
};
WIDGETS.most = {
  name: 'Needed most', what: 'A big photo of the part that the most orders wait for', size: 'medium', icon: 'pics',
  draw({ s }) {
    const b = once('most', () => { const m = new Map(); for (const o of seen_().wait) o.lines.forEach((l, k) => { const key = l.item || squash(partOf(l)) || l.name, r = m.get(key) || { o, k, l, n: 0, orders: 0 }; r.n += l.count; r.orders++; m.set(key, r); }); return [...m.values()].sort((a, b) => b.n - a.n)[0]; });
    if (!b) return top_('Needed most') + none('Nothing is waiting to ship.');
    const i = find(b.l.item), no = partOf(b.l), short = i && i.count < b.n, left = i ? `${short ? '<span class="back"><span class="say">' : ''}${count(i.count)} in stock${short ? '</span></span>' : ''}` : '';
    return `${['small', 'flat'].includes(s) ? '' : top_('Needed most')}<button class="nwo ${{ small: 'flat_', flat: 'flat_', tall: 'up_' }[s] || 'side_'}"${i ? ` data-big="${i.id}"` : ' tabindex="-1"'}><span class="nwpic">${linePhoto(b.o, b.k, 'full')}</span><span class="nwt">${['small', 'flat'].includes(s) ? '<span class="wt">Needed most</span>' : ''}<b class="wno" style="--n:${Math.max(6, no ? partLen(no) : 14)}">${partText(no) || esc(b.l.name)}</b>${s === 'small' ? '' : `<span class="nwn">${esc(b.l.name)}</span>`}<small><b>${count(b.n)} needed</b>${s === 'small' ? '' : `<span>${left}</span>${i?.place ? `<span>${esc(i.place)}</span>` : ''}`}</small></span></button>`;
  },
};
WIDGETS.note = {
  name: 'Notes of your own', what: 'Write down what you want to see here', size: 'medium', icon: 'file', many: true,
  draw: x => `<label class="wt" for="wgnote-${x.id}">Notes</label><textarea id="wgnote-${x.id}" data-wgnote="${x.id}" maxlength="4000" placeholder="Write something down">${esc(x.o.text || '')}</textarea>`,
};
const clockNow = () => new Date().toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit', ...hours() });
WIDGETS.clock = {
  name: 'Clock', what: 'The time and the date', size: 'small', icon: 'home',
  draw({ s }) {
    const now = new Date(), date = now.toLocaleDateString(undefined, { weekday: 'long', month: s === 'small' ? 'short' : 'long', day: 'numeric' }), face = `<div class="wclock"><time>${clockNow()}</time><span>${esc(date)}</span></div>`;
    if (s !== 'tall') return face;
    // The month, with today in it. Weeks start on Sunday, as the reports have it.
    const first = new Date(now.getFullYear(), now.getMonth(), 1), n = new Date(now.getFullYear(), now.getMonth() + 1, 0).getDate(), names = Array.from({ length: 7 }, (_, d) => new Date(2026, 1, 1 + d).toLocaleDateString(undefined, { weekday: 'short' }));
    return `${face}<div class="wmonth" role="img" aria-label="${esc(now.toLocaleDateString(undefined, { month: 'long', year: 'numeric' }))}">${names.map(t => `<span>${t}</span>`).join('')}${'<i></i>'.repeat(first.getDay())}${Array.from({ length: n }, (_, d) => `<b${d + 1 === now.getDate() ? ' class="on"' : ''}>${d + 1}</b>`).join('')}</div>`;
  },
};
const QUICK = [['start', 'Start packing', 'box', 'data-packthese="all"'], ['new', 'New order', 'plus', 'data-handnew', 1], ['scan', 'Scan a part', 'scan', 'data-wgscan'], ['sync', 'Get new orders', 'sync', 'data-sync', 1], ['slips', 'Print slips', 'file', 'data-wgslips', 1]];
WIDGETS.quick = {
  name: 'Quick buttons', what: 'What you press all day, one tap away', size: 'flat', icon: 'looks', opts: [['b', 'Which ones', QUICK.map(q => [q[0], q[1]]), QUICK.map(q => q[0]).join(), true]],
  draw(x) {
    const on = optOf(x, 'b').split(','), l = QUICK.filter(q => on.includes(q[0]) && !(S.far && q[4])), bare = x.s === 'small' && l.length > 2, wait = seen_().wait.length;
    return l.length ? `<div class="wquick${bare ? ' bare' : ''}" style="--c:${{ small: bare ? 3 : 1, flat: l.length, wide: l.length, medium: Math.min(l.length, 2), tall: 1 }[x.s]}">${l.map(([k, t, i, go], n) => `<button class="btn${n ? '' : ' go'}" ${go}${k === 'start' && !wait || k === 'sync' && S.busy ? ' disabled' : ''}${bare ? ` aria-label="${t}" title="${t}"` : ''}>${icon(i)}${bare ? '' : `<span>${t}</span>`}</button>`).join('')}</div>` : none('Pick some buttons with the sign on top.');
  },
};

// The page
const drawOne = x => { try { return WIDGETS[x.k].draw(x); } catch (e) { console.error(e); return top_(WIDGETS[x.k].name) + none('This one can’t be shown right now.'); } };
const wgName = x => `${WIDGETS[x.k].name}${x.n > 1 ? ` ${x.n}` : ''}`;
const wgCard = (x, on) => `<section id="wg-${x.id}" data-sortkey="${x.id}" class="panel wg s-${x.s} w-${x.k} ${WIDGETS[x.k].cls || ''}${on && S.wgOpen === x.id ? ' picked_' : ''}">${on ? movable('home', x.id, wgName(x), `<button data-wgopen="${x.id}" aria-label="Choices for ${esc(wgName(x))}" title="Size and choices">${icon('gear')}</button><button data-wgoff="${x.id}" aria-label="Remove ${esc(wgName(x))}" title="Remove">${icon('close')}</button>`) + `<span class="wsize" id="size-${x.id}" data-wgsize="${x.id}" role="button" tabindex="0" aria-label="Size of ${esc(wgName(x))}, ${WSIZES[x.s][0]}. Change it with the arrow keys" title="Drag to change the size. Press twice to put it back."></span>` : ''}<div class="wbody"${on ? ' inert' : ''}>${drawOne(x)}</div></section>`;
const shape = s => { const [, w, h] = WSIZES[s]; return `<svg class="wshape" viewBox="0 0 28 28" aria-hidden="true"><rect x="2" y="${h > 2 ? 2 : h > 1 ? 7 : 10.5}" width="${w * 6}" height="${h > 2 ? 24 : h > 1 ? 14 : 7}" rx="2"/></svg>`; };
// A small picture of a ready-made page: the same places as on the grid.
const homeArt = l => {
  const full = new Set(), out = []; let end = 0;
  for (const [, s] of l) { const [, w, h] = WSIZES[s]; for (let n = 0; ; n++) { const c = n % 4, r = n >> 2; if (c + w > 4) continue; const cells = Array.from({ length: w * h }, (_, i) => `${c + i % w},${r + (i / w | 0)}`); if (cells.some(k => full.has(k))) continue; cells.forEach(k => full.add(k)); end = Math.max(end, r + h); out.push([c, r, w, h, s]); break; } }
  const u = 58 / Math.max(end, 6); return `<svg class="lookart" viewBox="0 0 120 76" aria-hidden="true">${FRAME_}${out.map(([c, r, w, h, s]) => `<rect class="${s === 'wide' ? 'b' : s === 'small' ? '' : 's'}" x="${9 + c * 25.5}" y="${(10 + r * u).toFixed(1)}" width="${w * 25.5 - 2.5}" height="${(h * u - 2).toFixed(1)}" rx="1.5"/>`).join('')}</svg>`;
};
const optPart = (x, [key, label, l, , several, why]) => {
  const all = typeof l === 'function' ? l() : l, now = optOf(x, key); if (!all.length) return '';
  return `<div class="wopt">${headed(label, why, 'h4')}<div class="chips" role="group" aria-label="${label}">${all.map(([k, t]) => `<button data-wgopt="${x.id}|${key}|${k}" aria-pressed="${several ? now.split(',').includes(k) : now === k}">${esc(t)}</button>`).join('')}</div></div>`;
};
const homePanel = () => {
  const l = homeKept(), small = SMALL.matches, now = homeText(l), free = Object.entries(WIDGETS).filter(([k, W]) => W.many || !l.some(x => x.k === k)), ready = WREADY.findIndex(r => homeText(homeSet(r[1])) === now);
  const row = (x, n) => { const open = S.wgOpen === x.id, W = WIDGETS[x.k]; return `<li data-sortkey="${x.id}" class="${open ? 'open_' : ''}">${small ? `<span class="wud"><button data-wgmove="${x.id}|-1" aria-label="Move ${esc(wgName(x))} up"${n ? '' : ' disabled'}>${icon('up')}</button><button data-wgmove="${x.id}|1" aria-label="Move ${esc(wgName(x))} down"${n < l.length - 1 ? '' : ' disabled'}>${icon('down')}</button></span>` : holdOf('homel', x.id, wgName(x))}<button class="wname" data-wgopen="${x.id}" aria-expanded="${open}"><span>${esc(wgName(x))}</span><small>${WSIZES[x.s][0]}</small>${icon('fold')}</button><button class="wx" data-wgoff="${x.id}" aria-label="Remove ${esc(wgName(x))}" title="Remove">${icon('close')}</button>
    ${open ? `<div class="wmore"><div class="wopt"><h4>Size</h4><div class="wshapes" role="group" aria-label="Size">${Object.entries(WSIZES).map(([s, [t]]) => `<button data-wgfit="${x.id}|${s}" aria-pressed="${x.s === s}">${shape(s)}<small>${t}</small></button>`).join('')}</div></div>${(W.opts || []).map(o => optPart(x, o)).join('')}</div>` : ''}</li>`; };
  return `<aside class="change" id="change" tabindex="-1" aria-label="Change this page"><header><h2>Change this page</h2><button class="btn go" data-arrange>Done</button></header><div class="chin">
    <section><h3>Ready-made</h3><div class="looks four">${WREADY.map(([t, r], n) => `<button data-wgready="${n}" aria-pressed="${ready === n}">${homeArt(r)}<b>${t}</b></button>`).join('')}</div></section>
    <section>${headed('On this page', small ? 'The arrows move a widget up or down. Press its name for its size and its choices.' : 'Drag a widget on the page to move it, and its corner to change its size. Press its name here for its choices. With the keyboard, the arrows move it and Shift with the arrows changes its size.')}<ul class="sortl homel" data-sorts="homel">${l.map(row).join('')}</ul>${l.length ? '' : '<p class="dim">Nothing yet. Add a widget below.</p>'}</section>
    <section><h3>Add a widget</h3>${l.length >= WMOST ? `<p class="dim">${WMOST} is the most for one page.</p>` : `<div class="wadd">${free.map(([k, W]) => `<button data-wgadd="${k}">${icon('plus')}<span><b>${W.name}</b><small>${W.what}</small></span></button>`).join('')}</div>`}</section>
    <section>${headed('Part numbers', PARTWHY)}${partPanel('ph')}</section>
    <div class="chlinks"><button class="link" data-wgplain${now ? '' : ' disabled'}>Put it back to normal</button></div></div></aside>`;
};
const welcome = V.home;
V.home = () => {
  if (!S.orders.length) return welcome();
  const on = S.arrange === 'home'; if (on && SMALL.matches) return homePanel();
  const todo = on ? [] : setUp().filter(x => !x[0]); let l = homeKept();
  // What is left to set up takes the place of what runs low until it is done.
  const finish = `<section class="panel wg s-medium" id="wg-setup"><div class="wbody">${top_('To finish setting up')}${rows_(todo.slice(0, 4).map(([, t, w, go]) => `<button data-view="${go}" class="wr nop"><span><b>${t}</b><small>${w}</small></span><span class="wend">${icon('right')}</span></button>`), 53)}</div></section>`;
  const cards = l.map(x => todo.length && x.k === 'low' ? finish : wgCard(x, on)); if (todo.length && !l.some(x => x.k === 'low')) cards.push(finish);
  return `<div class="col"><div class="head"><h1>Home</h1>${on ? '<span class="dim left_">Drag a widget to move it, or its corner to size it</span>' : ''}<span class="grow"></span>${on ? '' : arrangeBtn()}</div><div class="packwrap hwrap${on ? ' on' : ''}"><div class="page hpage">${cards.length ? `<div class="hgrid"${on ? ' data-sorts="home"' : ''}>${cards.join('')}</div>` : '<div class="panel empty"><h2>Nothing on this page</h2><p>Press Change this page and add what you want to see.</p></div>'}</div>${on ? homePanel() : ''}</div></div>`;
};

// Changing it. Everything goes softly from where it was, and what takes something away can be undone.
let wasHome = null;
const keepHome = async (l, said) => { const had = pref('homeBoard'), done = setting('homeBoard', homeText(l)); drawSlid('home'); if (said) { wasHome = had; say(said, { act: 'wgundo' }); } await done; };
const withOne = (id, f) => homeKept().map(x => x.id === id ? { ...x, ...f(x) } : x), byIds = keys => { const l = homeKept(); return mergeKeys(l.map(x => x.id), keys).map(k => l.find(x => x.id === k)); };
const usualIds = () => { const l = homeKept().map(x => x.id), u = homeUsual().map(x => x.id).filter(k => l.includes(k)); return mergeKeys(l, u); };
const fit = (id, s) => homeKept().find(x => x.id === id).s === s ? undefined : keepHome(withOne(id, () => ({ s })));
// The size beside it in each direction, for the keyboard.
const NEXT = { ArrowRight: { small: 'flat', flat: 'medium', medium: 'wide', tall: 'wide' }, ArrowLeft: { wide: 'medium', medium: 'flat', flat: 'small', tall: 'medium' }, ArrowDown: { small: 'medium', flat: 'medium', medium: 'tall', wide: 'tall' }, ArrowUp: { tall: 'medium', medium: 'flat', wide: 'flat', flat: 'small' } };
const sizeBy = (id, key) => { const s = NEXT[key]?.[homeKept().find(x => x.id === id)?.s]; return s && fit(id, s); };
SORTED.home = { way: 'y', usual: usualIds, keep: keys => keepHome(byIds(keys)), whole: true, from: boxFrom, size: guard(sizeBy) };
SORTED.homel = { way: 'y', usual: usualIds, keep: keys => keepHome(byIds(keys)) };
document.addEventListener('pointerdown', e => {
  const g = e.target.closest?.('.wsize'); if (!g || e.button) return;
  const id = g.dataset.wgsize, x = homeKept().find(x => x.id === id), el = $(`#wg-${id}`), grid = $('.hgrid'), r = el.getBoundingClientRect(), cols = getComputedStyle(grid).gridTemplateColumns.split(' ').length, one = (grid.clientWidth - 12 * (cols - 1)) / cols; let s = x.s, frame = null;
  const px = k => { const [, w, h] = WSIZES[k], n = Math.min(w, cols); return [n * (one + 12) - 12, h * (WROW + 12) - 12]; };
  const wear = k => { const had = boxRects('home'); el.className = el.className.replace(`s-${s}`, `s-${k}`); s = k; el.querySelector('.wbody').innerHTML = drawOne({ ...x, s: k }); tellParts(); slideFrom('home', had, id); };
  e.preventDefault(); e.stopPropagation(); g.focus();
  const gone = () => { frame?.remove(); el.classList.remove('sizing_'); };
  pull(e, {
    look: 'pullsize',
    begin() { frame = Object.assign(document.createElement('i'), { id: 'wframe' }); document.body.append(frame); el.classList.add('sizing_'); },
    move(dx, dy) {
      const w = Math.max(80, r.width + dx), h = Math.max(60, r.height + dy), far = k => { const [a, b] = px(k); return Math.hypot((a - w) / one, (b - h) / WROW); }, k = Object.keys(WSIZES).reduce((a, b) => far(b) < far(a) - .01 ? b : a), at = el.getBoundingClientRect();
      if (k !== s) wear(k);
      Object.assign(frame.style, { left: `${at.left}px`, top: `${at.top}px`, width: `${w}px`, height: `${h}px` });
    },
    drop() { gone(); return fit(id, s); }, off() { gone(); if (s !== x.s) wear(x.s); },
  });
}, true);
document.addEventListener('dblclick', guard(async e => { const id = e.target.closest?.('.wsize')?.dataset.wgsize; if (id) await fit(id, WIDGETS[homeKept().find(x => x.id === id).k].size); }));
document.addEventListener('keydown', guard(async e => { const id = e.target.dataset?.wgsize; if (!id || !NEXT[e.key]) return; e.preventDefault(); e.stopImmediatePropagation(); await sizeBy(id, e.key); }), true);
// A press on a widget, and not on one of its signs, opens its row in the panel.
document.addEventListener('click', e => { if (S.arrange !== 'home') return; const w = e.target.closest?.('.wg'); if (w && !e.target.closest('button,.hold,.wsize') && S.wgOpen !== w.dataset.sortkey) A.wgopen(w.dataset.sortkey); });
let typing = 0;
document.addEventListener('input', e => { const id = e.target.dataset?.wgnote; if (!id) return; const v = S.settings.homeBoard = homeText(withOne(id, x => ({ o: { ...x.o, text: e.target.value } }))); clearTimeout(typing); typing = setTimeout(() => call('set', { key: 'homeBoard', value: v }).catch(e => say(String(e))), 500); });
D.wgslips = () => { const n = seen_().wait.length; return `<h2>Print ${many(n, 'packing slip')}?</h2><p class="dim" style="margin-top:4px">One for every order that waits to be packed.</p><div class="acts"><button class="btn go" data-wgslipsgo${n ? '' : ' disabled'}>Print</button><button class="btn" data-shut>Cancel</button></div>`; };
const two = v => v.split('|');
Object.assign(A, {
  wgopen(id) { S.wgOpen = S.wgOpen === id ? '' : id; draw(); if (S.wgOpen) $('.homel .open_')?.scrollIntoView({ block: 'nearest', behavior: still() ? 'auto' : 'smooth' }); },
  async wgoff(id) { const x = homeKept().find(x => x.id === id); await keepHome(homeKept().filter(x => x.id !== id), `${wgName(x)} is gone from this page.`); },
  async wgadd(k) {
    const l = homeKept(); let n = 1; while (l.some(x => x.id === (n > 1 ? `${k}${n}` : k))) n++;
    const id = n > 1 ? `${k}${n}` : k; S.wgOpen = id; const done = keepHome([...l, { k, n, id, s: WIDGETS[k].size, o: {} }]);
    $(`#wg-${id}`)?.scrollIntoView({ block: 'nearest', behavior: still() ? 'auto' : 'smooth' }); await done;
  },
  wgfit(v) { const [id, s] = two(v); return fit(id, s); },
  wgmove(v) { const [id, by] = two(v), l = [...homeKept()], n = l.findIndex(x => x.id === id), [x] = l.splice(n, 1); l.splice(Math.max(0, n + +by), 0, x); return keepHome(l); },
  wgopt(v) {
    const [id, key, val] = two(v), o = WIDGETS[homeKept().find(x => x.id === id).k].opts.find(o => o[0] === key);
    return keepHome(withOne(id, x => { const now = optOf(x, key).split(','), to = o[4] ? o[2].map(c => c[0]).filter(c => c === val ? !now.includes(c) : now.includes(c)).join() : val, { [key]: _, ...rest } = x.o; return { o: to === o[3] ? rest : { ...rest, [key]: to } }; }));
  },
  wgready(n) { S.wgOpen = ''; return keepHome(homeSet(WREADY[+n][1]), `This is “${WREADY[+n][0]}” now.`); },
  wgplain() { S.wgOpen = ''; return keepHome(homeUsual(), 'Home is back to normal.'); },
  async wgundo() { if (wasHome == null) return; const done = setting('homeBoard', wasHome); wasHome = null; quiet(); drawSlid('home'); await done; },
  wgturn(v) { const [id, by] = two(v); S.wgAt[id] = Math.max(0, (S.wgAt[id] || 0) + +by); draw(); },
  async wgchat(k) { await A.view('inbox'); await A.chat(k); },
  async wgscan() { if (canEye() && SMALL.matches) return A.eyes(''); await A.view('items'); $('#q')?.focus(); },
  wgslips() { S.dialog = { kind: 'wgslips' }; draw(); },
  async wgslipsgo() { S.dialog = null; draw(); await A.slips(seen_().wait.map(o => o.id).join()); },
});

// A new order slides in, and the ones that were there make room.
draw = (plain => () => {
  const was = S.view === 'home' && !S.arrange && document.body.dataset.view === 'home' && !still() ? new Map([...document.querySelectorAll('.nwo[data-nw]')].map(c => [c.closest('.wg')?.id + c.dataset.nw, c.getBoundingClientRect()])) : null;
  plain();
  if (was?.size) for (const c of document.querySelectorAll('.nwo[data-nw]')) {
    const a = was.get(c.closest('.wg')?.id + c.dataset.nw); if (!a) { glide(c, { opacity: 0, transform: 'translateX(-24px)' }, { opacity: 1, transform: 'none' }, 320); continue; }
    const b = c.getBoundingClientRect(); if (Math.abs(a.left - b.left) + Math.abs(a.top - b.top) > 1) glide(c, { transform: `translate(${a.left - b.left}px,${a.top - b.top}px)` }, { transform: 'none' }, 320);
  }
})(draw);
// The clock, and how long ago each order came.
setInterval(() => {
  if (S.view !== 'home' || document.hidden) return;
  const c = clockNow(); for (const e of document.querySelectorAll('.wclock time')) if (e.textContent !== c) e.textContent = c;
  for (const e of document.querySelectorAll('.hgrid [data-ago]')) { const t = ago(e.dataset.ago); if (e.textContent !== t) e.textContent = t; }
}, 1000);
}
