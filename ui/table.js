'use strict';
// One screen on another monitor. Which one it is stands in its address, and what it shows is in the setting "screens".
const { invoke } = window.__TAURI__.core, { listen } = window.__TAURI__.event;
const esc = s => String(s ?? '').replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`);
const LABELS = { no: 'No labels yet', pricing: 'Getting the price', asking: 'Waiting for your yes', buying: 'Buying labels', printed: 'Labels printed', practice: 'Practice labels printed' };
const asked = new URLSearchParams(location.search), ID = +asked.get('screen') || 1, POINT = asked.get('point');
let now = null, all = [], me = wholeScreen({ id: ID, shows: ['board'] });
// Photos and part numbers, by group and line. The list itself holds only what is read out, so each is looked up once.
const pics = new Map(), numbers = new Map();
let items = [], orders = [];
// Only the groups that are close by, because a long list would ask for thousands of pictures.
const near = r => r.stops.slice(Math.max(0, r.at - 4), r.at + 40);
const missing = p => p?.run && near(p.run).some(s => s.things.some((_, k) => !pics.has(`${s.key}|${k}`)));
async function lookUp(p) {
  [items, orders] = await Promise.all([invoke('items'), invoke('orders_now')]);
  for (const s of near(p.run)) {
    const o = orders.find(o => o.id === s.boxes[0]?.id);
    s.things.forEach(async (t, k) => {
      const key = `${s.key}|${k}`, n = o ? o.lines.findIndex(l => l.name === t.name && l.options === t.options && l.sku === t.sku) : -1, i = items.find(i => i.id === (t.item || o?.lines[n]?.item));
      if (pics.has(key)) return;
      pics.set(key, ''); numbers.set(key, i?.partNo || '');
      const own = i?.photo && i.photo !== 'none' ? await invoke('photo', { id: i.id }).catch(() => null) : null, url = own || (n >= 0 ? await invoke('line_photo', { id: o.id, n }).catch(() => null) : null);
      if (url) { pics.set(key, url); soon(); }
    });
  }
  soon();
}
const pic = (s, k) => { const u = pics.get(`${s.key}|${k}`), t = s.things[k]; return `<span class="pic${u ? ' has' : ''}" aria-hidden="true">${u ? `<img src="${esc(u)}" alt="">` : partArt({ name: t.name, kind: t.kind })}</span>`; };
const numberOf = (s, k) => s.things[k].partNo || numbers.get(`${s.key}|${k}`) || s.things[k].sku;
// New orders that could be added, in the words that add them.
const news = p => { const { same = 0, others = 0 } = p.fresh || {}, n = same + others; return !n || p.run.quote || p.run.mode === 'paused' ? '' : `<p class="warn">${n} new ${n === 1 ? 'order' : 'orders'}${same ? `, ${same} for this group` : ''}. Say “add ${n === 1 ? 'it' : 'them'}”.</p>`; };
const packedAt = b => { const t = orders.find(o => o.id === b.id)?.packedAt; return t ? new Date(/Z|[+-]\d\d:?\d\d$/.test(t) ? t : `${t.replace(' ', 'T')}Z`).getTime() : 0; };
const names = s => s.things.map(t => `${t.count > 1 ? `${t.count} × ` : ''}${esc(t.name)}`).join(', ');

const heavy = oz => { const g = S.settings?.weightUnit === 'g', n = Math.round(oz * 10) / 10; return g ? `${Math.round(oz * 28.349523125)} g` : n < 16 ? `${n} oz` : `${Math.floor(n / 16)} lb${Math.round(n % 16 * 10) ? ` ${Math.round(n % 16 * 10) / 10} oz` : ''}`; };
const DRAWS = {
  board: p => board(p, { pic }),
  group(p) {
    const r = p.run, s = r.mode !== 'finished' && r.stops[r.at];
    if (!s) return `<div class="mid"><h1>${r.stops.every(x => x.done) ? 'All packed' : 'End of the list'}</h1><p class="where">${esc(p.saying)}</p>${news(p)}</div>`;
    return `<div class="where"><span>Group ${r.at + 1} of ${r.stops.length}</span><span>${r.mode === 'paused' ? 'Paused' : LABELS[s.labels]}</span></div>
      <h1>${s.boxes.length === 1 ? `Order ${esc(s.boxes[0].no)}` : `${s.boxes.length} boxes, all the same`}</h1>
      <ul class="big${s.things.length > 2 ? ' many' : s.things.length < 2 ? ' one' : ''}">${s.things.slice(0, 6).map((t, k) => `<li><b class="n">${t.count}</b>${pic(s, k)}<div><span>${esc(t.name)}</span>${numberOf(s, k) ? `<strong>${esc(numberOf(s, k))}</strong>` : ''}${t.options ? `<span class="dim">${esc(t.options)}</span>` : ''}${t.place ? `<span class="p">${esc(t.place)}</span>` : ''}</div></li>`).join('')}${s.things.length > 6 ? `<li><b class="n"></b><div><strong>and ${s.things.length - 6} more on the PC</strong></div></li>` : ''}</ul>
      ${hasBox(s.carton) ? `<p class="tbox">${boxArt(s.carton)}<span><b>${boxSides(s.carton)}</b> ${esc(boxName_(s.carton))}</span></p>` : ''}
      ${r.quote ? `<p class="warn">${r.quote.rates.length} ${r.quote.rates.length === 1 ? 'label' : 'labels'} for $${(r.quote.total / 100).toFixed(2)}. Say “pay for the labels” or “cancel”.</p>` : r.mode === 'paused' ? '<p class="warn">Say “keep going” when you’re back.</p>' : `<p class="spoken">${esc(p.saying)}</p>`}${news(p)}`;
  },
  // What is on the table beside what was on it before, for a look from across the room.
  last(p) {
    const r = p.run, now = r.mode !== 'finished' && r.stops[r.at], was = r.stops.reduce((a, s) => s.turn > (a?.turn || 0) ? s : a, null);
    const half = (s, t, none) => {
      if (!s) return `<section><h3>${t}</h3><p class="dim none">${none}</p></section>`;
      const l = s.things.slice(0, 3), n = s.boxes.length, oz = s.parcel?.ounces, facts = [oz > 0 ? heavy(oz) : '', hasBox(s.carton) ? boxSides(s.carton) : ''].filter(Boolean).join(' · ');
      return `<section><h3>${t}</h3><ul class="nick n${l.length}">${l.map((x, k) => `<li><b>${x.count > 1 ? `<i>${x.count} ×</i> ` : ''}${esc(x.nick || x.name)}</b>${pic(s, k)}<small>${esc(x.sku || numberOf(s, k) || x.name)}</small></li>`).join('')}</ul>${s.things.length > 3 ? `<p class="dim">and ${s.things.length - 3} more</p>` : ''}
        ${facts ? `<p class="wbox">${facts}</p>` : ''}<p class="whose"><b>${n > 1 ? `${n} boxes` : esc(s.boxes[0].name.split(' ')[0] || 'One box')}</b><span>${n > 1 ? 'all the same' : esc(s.boxes[0].no)}</span></p></section>`;
    };
    return `<div class="pair">${half(now, r.mode === 'paused' ? 'Paused' : 'Now', r.stops.every(s => s.done) ? 'All packed.' : 'That’s the end of the list.')}${half(was, 'Just packed', 'Nothing yet.')}</div>`;
  },
  next(p) {
    const r = p.run, at = r.mode === 'finished' ? -1 : r.at, order = r.stops.map((s, i) => [s, i]), l = order.slice(at + 1).concat(order.slice(0, Math.max(at, 0))).filter(([s, i]) => !s.done && i !== at);
    return `<header><h3>Up next</h3><b>${l.length} ${l.length === 1 ? 'group' : 'groups'}</b></header>${l.length ? `<ol class="nexts">${l.map(([s]) => `<li><b class="n">${s.boxes.length}</b>${pic(s, 0)}<div><span>${names(s)}</span><small>${[s.things.map(t => t.place).filter(Boolean)[0], s.boxes.length === 1 ? s.boxes[0].name : '', hasBox(s.carton) ? `${s.carton.name || 'box'} ${boxSides(s.carton)}` : '', s.skipped ? 'left for later' : ''].filter(Boolean).map(esc).join(', ')}</small></div></li>`).join('')}</ol>` : '<p class="dim none">This is the last one.</p>'}`;
  },
  ready: p => boardParts(p, { pic }).cols[0], label: p => boardParts(p, { pic }).cols[1], packed: p => boardParts(p, { pic }).cols[2],
  far(p) {
    const g = progress(p.run, packedAt);
    return `<div class="mid"><p class="huge"><b>${g.done}</b><span>of ${g.all} packed</span></p><div class="track"><i style="width:${g.all ? g.done / g.all * 100 : 0}%"></i></div>
      <dl><div><dd>${g.left}</dd><dt>left</dt></div>${g.hour && g.left ? `<div><dd>${g.hour}</dd><dt>an hour</dt></div><div><dd>${g.mins < 60 ? g.mins : `${Math.floor(g.mins / 60)}:${String(g.mins % 60).padStart(2, '0')}`}</dd><dt>${g.mins < 60 ? 'minutes to go' : 'hours to go'}</dt></div>` : ''}</dl></div>`;
  },
  say(p) {
    const r = p.run, q = r.quote, paused = r.mode === 'paused';
    const l = q ? [['Pay for the labels', 'buys them'], ['Cancel', 'doesn’t']] : paused ? [['Keep going', 'when you’re back']] : [['Print labels', 'for the whole group'], ['Next one', 'it’s packed'], ['Skip this one', 'leaves it for the end'], ['Go back', 'to the one before'], ['Say that again', ''], ['How many are left?', ''], ['Pause', 'until you’re back']];
    return `<header><h3>What to say</h3></header><ul class="words">${l.map(([a, b]) => `<li><b>“${a}”</b><span class="dim">${b}</span></li>`).join('')}</ul>`;
  },
};

const main = document.getElementById('main'), bar = document.getElementById('bar');
let due = 0;
const soon = () => { cancelAnimationFrame(due); due = requestAnimationFrame(show); };
function paintMe() {
  // Its own light or dark, when it has one. Otherwise it goes along with the app.
  if (!me.look) return paint();
  paintAs(me.look);
}
function show() {
  if (POINT) { main.innerHTML = `<p class="point">${esc(POINT)}</p>`; return; }
  const p = now, r = p?.run;
  if (missing(p)) lookUp(p).catch(() => {});
  if (!r) { main.className = 'idle'; main.style.cssText = ''; main.innerHTML = '<div class="mid"><h1>Ready when you are</h1><p class="where">Press Start packing on the PC.</p></div>'; return size(main.firstChild, 'group'); }
  const a = areas(me.shows.length ? me.shows : ['board'], innerWidth >= innerHeight, me.lay), had = [...main.querySelectorAll('ul,ol')].map(u => u.scrollTop);
  main.className = me.shows.length > 1 ? 'some' : '';
  main.style.gridTemplateColumns = a.cols; main.style.gridTemplateRows = a.rows;
  main.innerHTML = (me.shows.length ? me.shows : ['board']).map((k, i) => `<section class="part s-${k}"${a.spots[i] ? ` style="grid-area:${a.spots[i]}"` : ''}>${DRAWS[k](p)}</section>`).join('');
  [...main.children].forEach((e, i) => size(e, me.shows[i] || 'board'));
  main.querySelectorAll('ul,ol').forEach((u, n) => { u.scrollTop = had[n] || 0; });
}
// Everything in a part is sized by --u, which follows the room that the part really has. So any screen fits: wide,
// upright, small or a strip. When the words still don't fit, they get smaller until they do.
function size(e, kind) {
  const [, , , wide, tall] = SHOWS.find(s => s[0] === kind), w = e.clientWidth, h = e.clientHeight, up = w < h * .95, base = up ? tall : wide;
  e.classList.toggle('tall', up);
  let u = Math.min(4, Math.max(.5, Math.min(w / base[0], h / base[1]))) * me.big / 100;
  const set = () => e.style.setProperty('--u', u.toFixed(3));
  set();
  const over = () => e.scrollHeight > e.clientHeight + 1 || e.scrollWidth > e.clientWidth + 1 || [...e.querySelectorAll('.big')].some(b => b.scrollHeight > b.clientHeight + 1);
  for (let n = 0; n < 14 && u > .4 && over(); n++) { u *= .93; set(); }
}

// The bar at the top comes up when the mouse moves, so a screen can be set up right where it is.
const ICONS = { less: 'A−', more: 'A+' };
const drawBar = () => { bar.innerHTML = POINT ? '' : `<div>${SHOWS.map(([k, n]) => `<button data-shows="${k}" aria-pressed="${me.shows.includes(k)}">${n}</button>`).join('')}</div><div><button data-size="-10" aria-label="Smaller">${ICONS.less}</button><button data-size="10" aria-label="Bigger">${ICONS.more}</button><button data-full aria-pressed="${me.full}">Full screen</button><button data-close>Close</button></div>`; };
const keep = async change => {
  Object.assign(me, change); all = all.some(o => o.id === ID) ? all.map(o => o.id === ID ? me : o) : [...all, me];
  drawBar(); show();
  await invoke('set', { key: 'screens', value: JSON.stringify(all) });
};
bar.addEventListener('click', e => {
  const d = e.target.closest('button')?.dataset; if (!d) return;
  if (d.shows) { const on = me.shows.includes(d.shows), l = on ? me.shows.filter(k => k !== d.shows) : [...me.shows, d.shows].slice(-MOSTPARTS); if (l.length) keep({ shows: l }); }
  else if (d.size) keep({ big: Math.min(200, Math.max(50, me.big + +d.size)) });
  else if ('full' in d) keep({ full: !me.full });
  else if ('close' in d) invoke('screen_open', { id: ID, on: false });
});
let quiet = 0;
document.addEventListener('mousemove', () => { document.body.classList.add('near'); clearTimeout(quiet); quiet = setTimeout(() => { if (!bar.matches(':hover')) document.body.classList.remove('near'); }, 2500); });
document.addEventListener('keydown', e => { if (e.key === 'Escape' && me.full) keep({ full: false }); else if (e.key === 'F11') { e.preventDefault(); keep({ full: !me.full }); } });
const take = t => { all = readScreens(t); me = all.find(o => o.id === ID) || me; drawBar(); paintMe(); show(); };
addEventListener('resize', soon);
addEventListener('storage', () => paintMe());
night.addEventListener('change', paintMe);
document.fonts?.ready.then(soon);
listen('pack', async e => { now = packNews(now, e.payload) || await invoke('pack_view'); if (missing(now) || me.shows.includes('far')) lookUp(now).catch(() => {}); show(); });
listen('screens', e => take(e.payload));
if (POINT) show();
else Promise.all([invoke('screens_now'), invoke('pack_view')]).then(([s, p]) => { now = p; S.settings = { sizeUnit: s.sizeUnit, weightUnit: s.weightUnit }; take(s.conf); if (p?.run) lookUp(p).catch(() => {}); });
// Which monitor this is, for a moment.
listen('point', e => {
  const n = e.payload.find(([id]) => id === ID)?.[1];
  if (!n || POINT) return;
  const p = Object.assign(document.createElement('p'), { className: 'point over', textContent: n });
  document.body.append(p); setTimeout(() => p.remove(), 3000);
});
