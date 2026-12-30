'use strict';
// One screen on another monitor. Which one it is stands in its address, and what it shows is in the setting "screens".
const { invoke } = window.__TAURI__.core, { listen } = window.__TAURI__.event;
const esc = s => String(s ?? '').replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`);
const LABELS = { no: 'No labels yet', pricing: 'Getting the price', asking: 'Waiting for your yes', buying: 'Buying labels', printed: 'Labels printed', practice: 'Practice labels printed' };
const asked = new URLSearchParams(location.search), ID = +asked.get('screen') || 1, POINT = asked.get('point');
let now = null, all = [], me = wholeScreen({ id: ID, shows: ['board'] });
// Photos and part numbers, by group and line. The list itself holds only what is read out, so each is looked up once.
const pics = new Map(), numbers = new Map();
let items = [], orders = [], left = null, editing = false;
const off = (k, id) => spotOf(me, k).hide.includes(id), head = (k, i) => esc(spotTitle(me, k, i));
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
const packedAt = b => { const t = orders.find(o => o.id === b.id)?.packedAt; return t ? Date.parse(t.replace(' ', 'T')) : 0; };
const ending = r => {
  const t = listWent(r, orders, packedAt), show = !off('last', 'sum');
  return `<p class="over">${r.stops.every(s => s.done) ? 'List done' : 'End of the list'}</p>${show && t.n ? `<div class="wentby">${t.hour ? `<p class="rate"><b>${t.hour}</b> orders an hour</p>` : ''}<p>${t.took}</p>${t.when ? `<p class="dim">${t.when}</p>` : ''}${t.label ? `<p>${t.label} a label on average</p>` : ''}</div>` : ''}`;
};
// How to pack a part, and what was noted for one of the boxes. `most` is how many of those there is room for.
const cares = t => [t.care, ...(t.inside || []).map(p => p.care && `${p.name}: ${p.care}`)].filter(Boolean).map(c => `<p class="tcare"><b>Pack it like this</b><span>${esc(c)}</span></p>`).join('');
const told = (s, k, most = 2) => { const l = s.boxes.flatMap(b => (b.told || []).filter(t => t.at === k).flatMap(t => [t.note && ['Note', esc(t.note), b], t.said && ['Buyer', `“${esc(t.said)}”`, b]].filter(Boolean))); return l.slice(0, most).map(([w, x, b]) => `<p class="ttold"><b>${w}${s.boxes.length > 1 ? `, ${esc(b.name || b.no)}` : ''}:</b> ${x}</p>`).join('') + (l.length > most ? `<p class="ttold">and ${l.length - most} more notes on the PC</p>` : ''); };
const onOrders = (s, most = 2) => { const l = s.boxes.filter(b => b.note); return l.slice(0, most).map(b => `<p class="ttold"><b>Note${s.boxes.length > 1 ? `, ${esc(b.name || b.no)}` : ''}:</b> ${esc(b.note)}</p>`).join('') + (l.length > most ? `<p class="ttold">and ${l.length - most} more notes on the PC</p>` : ''); };
const names = s => s.things.map(t => `${t.count > 1 ? `${t.count} × ` : ''}${esc(t.name)}`).join(', ');

const heavy = oz => { const g = S.settings?.weightUnit === 'g', n = Math.round(oz * 10) / 10; return g ? `${Math.round(oz * 28.349523125)} g` : n < 16 ? `${n} oz` : `${Math.floor(n / 16)} lb${Math.round(n % 16 * 10) ? ` ${Math.round(n % 16 * 10) / 10} oz` : ''}`; };
const DRAWS = {
  // Everything that waits, whether it's on the list that is being packed or not. So it's there before packing starts too.
  left() {
    if (SPOTBITS.left.every(([id]) => off('left', id))) return `<div class="mid only"><h3>${head('left', 0)}</h3><p class="total">${left ? left.orders : ''}</p></div>`;
    const l = left || { orders: 0, today: 0, late: 0, hold: 0, done: 0, stores: [] }, due = off('left', 'due') ? [] : [l.late && `<span class="late"><b>${l.late}</b> late</span>`, l.today && `<span><b>${l.today}</b> due today</span>`];
    const more = [...due, !off('left', 'hold') && l.hold && `<span><b>${l.hold}</b> on hold</span>`].filter(Boolean), by = off('left', 'stores') || l.stores.length < 2 ? [] : l.stores.slice(0, 6), top = Math.max(1, ...by.map(s => s[1]));
    return `<header><h3>${head('left', 0)}</h3>${off('left', 'done') ? '' : `<b>${l.done} packed today</b>`}</header>
      <div class="mid"><p class="total">${left ? l.orders : ''}</p>${left && !l.orders ? '<p class="allin">Nothing waits. All packed.</p>' : ''}${more.length ? `<p class="dues">${more.join('')}</p>` : ''}</div>
      ${by.length ? `<ul class="bystore">${by.map(([n, c]) => `<li><span>${esc(n)}</span><i><u style="width:${c / top * 100}%"></u></i><b>${c}</b></li>`).join('')}</ul>` : ''}`;
  },
  board: p => board(p, { pic }),
  group(p) {
    const r = p.run, s = r.mode !== 'finished' && r.stops[r.at];
    if (!s) return `<div class="mid"><h1>${r.stops.every(x => x.done) ? 'All packed' : 'End of the list'}</h1><p class="where">${esc(p.saying)}</p>${news(p)}</div>`;
    return `<div class="where"><span>Group ${r.at + 1} of ${r.stops.length}</span><span>${r.mode === 'paused' ? 'Paused' : LABELS[s.labels]}</span></div>
      <h1>${s.boxes.length === 1 ? `Order ${esc(s.boxes[0].no)}` : `${s.boxes.length} boxes, all the same`}</h1>${off('group', 'care') ? '' : onOrders(s)}
      <ul class="big${s.things.length > 2 ? ' many' : s.things.length < 2 ? ' one' : ''}">${s.things.slice(0, 6).map((t, k) => `<li><b class="n">${t.count}</b>${off('group', 'pic') ? '<span></span>' : pic(s, k)}<div><span>${esc(t.name)}</span>${numberOf(s, k) ? `<strong>${esc(numberOf(s, k))}</strong>` : ''}${t.options ? `<span class="dim">${esc(t.options)}</span>` : ''}${t.place && !off('group', 'place') ? `<span class="p">${esc(t.place)}</span>` : ''}${off('group', 'care') ? '' : cares(t) + told(s, k)}</div></li>`).join('')}${s.things.length > 6 ? `<li><b class="n"></b><div><strong>and ${s.things.length - 6} more on the PC</strong></div></li>` : ''}</ul>
      ${hasBox(s.carton) && !off('group', 'box') ? `<p class="tbox">${boxArt(s.carton)}<span><b>${boxSides(s.carton)}</b> ${esc(boxName_(s.carton))}</span></p>` : ''}
      ${r.quote ? `<p class="warn">${r.quote.rates.length} ${r.quote.rates.length === 1 ? 'label' : 'labels'} for $${(r.quote.total / 100).toFixed(2)}. ${(r.quote.swaps || []).map(swapLine).join('')} Say “pay for the labels” or “cancel”.</p>` : r.mode === 'paused' ? '<p class="warn">Say “keep going” when you’re back.</p>' : off('group', 'say') ? '' : `<p class="spoken">${esc(p.saying)}</p>`}${news(p)}`;
  },
  // What is on the table beside what was on it before, for a look from across the room.
  last(p) {
    const r = p.run, now = r.mode !== 'finished' && r.stops[r.at], was = r.stops.reduce((a, s) => s.turn > (a?.turn || 0) ? s : a, null);
    const half = (s, t, none) => {
      if (!s) return `<section><h3>${t}</h3>${none}</section>`;
      const l = s.things.slice(0, 3), n = s.boxes.length, oz = s.parcel?.ounces, facts = off('last', 'box') ? '' : [oz > 0 ? heavy(oz) : '', hasBox(s.carton) ? boxSides(s.carton) : ''].filter(Boolean).join(' · ');
      return `<section><h3>${t}</h3><ul class="nick n${l.length}">${l.map((x, k) => `<li><b>${x.count > 1 ? `<i>${x.count} ×</i> ` : ''}${esc(off('last', 'nick') ? x.name : x.nick || x.name)}</b>${off('last', 'pic') ? '' : pic(s, k)}${off('last', 'sku') ? '' : `<small>${esc([x.sku || numberOf(s, k) || x.name, x.options].filter(Boolean).join(', '))}</small>`}${off('last', 'care') || s !== now ? '' : cares(x) + told(s, k, 1)}</li>`).join('')}</ul>${s.things.length > 3 ? `<p class="dim">and ${s.things.length - 3} more</p>` : ''}
        ${facts ? `<p class="wbox">${facts}</p>` : ''}${off('last', 'who') ? '' : `<p class="whose"><b>${n > 1 ? `${n} boxes` : esc(s.boxes[0].name.split(' ')[0] || 'One box')}</b><span>${n > 1 ? 'all the same' : esc(s.boxes[0].no)}</span></p>`}</section>`;
    };
    return `<div class="pair">${half(now, r.mode === 'paused' ? 'Paused' : head('last', 0), now ? '' : ending(r))}${half(was, head('last', 1), '<p class="dim none">Nothing yet.</p>')}</div>`;
  },
  next(p) {
    const r = p.run, at = r.mode === 'finished' ? -1 : r.at, order = r.stops.map((s, i) => [s, i]), l = order.slice(at + 1).concat(order.slice(0, Math.max(at, 0))).filter(([s, i]) => !s.done && i !== at);
    return `<header><h3>${head('next', 0)}</h3><b>${l.length} ${l.length === 1 ? 'group' : 'groups'}</b></header>${l.length ? `<ol class="nexts">${l.map(([s]) => `<li><b class="n">${s.boxes.length}</b>${off('next', 'pic') ? '<span></span>' : pic(s, 0)}<div><span>${names(s)}</span><small>${off('next', 'more') ? '' : [s.things.map(t => t.place).filter(Boolean)[0], s.boxes.length === 1 ? s.boxes[0].name : '', hasBox(s.carton) ? `${s.carton.name || 'box'} ${boxSides(s.carton)}` : '', s.skipped ? 'left for later' : ''].filter(Boolean).map(esc).join(', ')}</small></div></li>`).join('')}</ol>` : '<p class="dim none">This is the last one.</p>'}`;
  },
  ready: p => boardParts(p, { pic }).cols[0], label: p => boardParts(p, { pic }).cols[1], packed: p => boardParts(p, { pic }).cols[2],
  far(p) {
    const g = progress(p.run, packedAt);
    return `<div class="mid"><p class="huge"><b>${g.done}</b><span>of ${g.all} packed</span></p><div class="track"><i style="width:${g.all ? g.done / g.all * 100 : 0}%"></i></div>
      <dl><div><dd>${g.left}</dd><dt>left</dt></div>${g.hour && g.left && !off('far', 'time') ? `<div><dd>${g.hour}</dd><dt>an hour</dt></div><div><dd>${g.mins < 60 ? g.mins : `${Math.floor(g.mins / 60)}:${String(g.mins % 60).padStart(2, '0')}`}</dd><dt>${g.mins < 60 ? 'minutes to go' : 'hours to go'}</dt></div>` : ''}</dl></div>`;
  },
  say(p) {
    const r = p.run, q = r.quote, paused = r.mode === 'paused';
    const l = q ? [['Pay for the labels', 'buys them'], ['Cancel', 'doesn’t']] : paused ? [['Keep going', 'when you’re back']] : [['Print labels', 'for the whole group'], ['Next one', 'it’s packed'], ['Skip this one', 'leaves it for the end'], ['Go back', 'to the one before'], ['Say that again', ''], ['How many are left?', ''], ['Pause', 'until you’re back']];
    return `<header><h3>${head('say', 0)}</h3></header><ul class="words">${l.map(([a, b]) => `<li><b>“${a}”</b><span class="dim">${b}</span></li>`).join('')}</ul>`;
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
  const shows = me.shows.length ? me.shows : ['board'];
  if (!r && !editing && !shows.includes('left')) { main.className = 'idle'; main.style.cssText = ''; main.innerHTML = '<div class="mid"><h1>Ready when you are</h1><p class="where">Press Start packing on the PC.</p></div>'; return size(main.firstChild, 'group'); }
  const a = areas(shows, isWide(), me.lay, me.cut), had = [...main.querySelectorAll('ul,ol')].map(u => u.scrollTop), draw = k => r || k === 'left' ? DRAWS[k](p) : `<div class="mid rest"><h1>${SHOWS.find(s => s[0] === k)[1]}</h1><p class="where">Comes up when packing starts.</p></div>`;
  main.className = shows.length > 1 ? 'some' : '';
  main.style.gridTemplateColumns = a.cols; main.style.gridTemplateRows = a.rows;
  main.innerHTML = shows.map((k, i) => `<section class="part s-${k}${r || k === 'left' ? '' : ' waits'}" data-at="${k}"${a.spots[i] ? ` style="grid-area:${a.spots[i]}"` : ''}>${draw(k)}</section>`).join('');
  [...main.children].forEach((e, i) => size(e, shows[i]));
  main.querySelectorAll('.nexts,.bcol>ul').forEach(tellRest);
  main.querySelectorAll('ul,ol').forEach((u, n) => { u.scrollTop = had[n] || 0; });
  if (editing) edges(a);
}
// A list shows only whole rows. How many didn't fit stands under it.
const tellRest = u => {
  const rest = () => { const r = u.getBoundingClientRect(); return [...u.children].filter(l => { const b = l.getBoundingClientRect(); return b.left >= r.right - 4 || b.bottom > r.bottom + 4; }).length; };
  if (!rest()) return;
  const p = Object.assign(document.createElement('p'), { className: 'andmore', textContent: 'and more' }); u.after(p);
  p.textContent = `and ${rest()} more`;
};
const isWide = () => innerWidth >= innerHeight;
// Everything in a part is sized by --u, which follows the room that the part really has. So any screen fits: wide,
// upright, small or a strip. When the words still don't fit, they get smaller until they do.
function size(e, kind) {
  const [, , , wide, tall] = SHOWS.find(s => s[0] === kind), w = e.clientWidth, h = e.clientHeight, up = w < h * .95, base = up ? tall : wide;
  e.classList.toggle('tall', up);
  let u = Math.min(4, Math.max(.5, Math.min(w / base[0], h / base[1]))) * me.big / 100 * spotOf(me, kind).big / 100;
  const set = () => e.style.setProperty('--u', u.toFixed(3));
  set();
  const over = () => e.scrollHeight > e.clientHeight + 1 || e.scrollWidth > e.clientWidth + 1 || [...e.querySelectorAll('.big')].some(b => b.scrollHeight > b.clientHeight + 1);
  for (let n = 0; n < 14 && u > .4 && over(); n++) { u *= .93; set(); }
}

// The bar at the top comes up when the mouse moves. Its first button opens the panel beside the screen, where everything
// can be changed right where it hangs: press a part, drag it onto another one, or drag the line between two.
const drawBar = () => { bar.innerHTML = POINT || editing ? '' : `<div><button data-edit class="first">Change this screen</button></div><div><button data-size="-10" aria-label="Smaller">A−</button><button data-size="10" aria-label="Bigger">A+</button><button data-full aria-pressed="${me.full}">Full screen</button><button data-close>Close</button></div>`; };
const side = document.getElementById('side');
const chip = (key, now, l) => `<div class="chips" role="group">${l.map(([k, n]) => `<button data-${key}="${k}" aria-pressed="${now === k}">${n}</button>`).join('')}</div>`;
const drawSide = () => {
  document.body.classList.toggle('edit', editing); side.hidden = !editing;
  if (!editing) { side.innerHTML = ''; return; }
  const had = side.querySelector('.pscroll')?.scrollTop || 0;
  side.innerHTML = `<div class="pscroll"><h2>Change this screen</h2><p class="dim sm">Drag a part onto another to swap them. Drag the line between two to make one bigger.</p>
    <h4>Ready-made</h4>${spotReady()}
    <h4>On this screen</h4><div class="spotlist">${me.shows.map(k => spotTools(me, k)).join('')}</div>
    <h4>Add</h4>${spotAdd(me)}
    ${me.shows.length > 1 ? `<h4>Lay out</h4>${chip('lay', me.lay, [['', 'By itself'], ['row', 'Side by side'], ['col', 'Stacked']])}` : ''}
    <h4>Everything</h4><div class="chips"><button data-size="-10">Smaller</button><button data-size="10">Bigger</button>${me.big !== 100 || Object.keys(me.cut).length || me.shows.some(k => spotOf(me, k).big !== 100) ? '<button data-even>Usual sizes</button>' : ''}</div>
    <h4>Colors</h4>${chip('look', me.look, [['', 'Like the app'], ['light', 'Light'], ['dark', 'Dark']])}</div>
    <div class="acts"><button class="btn go" data-done>Done</button></div>`;
  side.querySelector('.pscroll').scrollTop = had;
};
const edit = on => { editing = on; drawBar(); drawSide(); show(); };
let saving = Promise.resolve(), pending = 0;
const keep = async (change, quiet) => {
  Object.assign(me, change); all = all.some(o => o.id === ID) ? all.map(o => o.id === ID ? me : o) : [...all, me];
  drawBar(); if (!quiet) drawSide(); paintMe(); show();
  // One after the other, and what comes back meanwhile is older than what is on the screen.
  pending++;
  const value = JSON.stringify(all);
  await (saving = saving.then(() => invoke('set', { key: 'screens', value })).catch(() => {}));
  pending--;
};
document.addEventListener('click', e => {
  const d = e.target.closest('#bar button,#side button')?.dataset; if (!d) return;
  if (d.spot) keep(spotDone(me, d.spot));
  else if (d.size) keep({ big: Math.min(200, Math.max(50, me.big + +d.size)) });
  else if ('lay' in d) keep({ lay: d.lay, cut: {} });
  else if ('look' in d) keep({ look: d.look });
  else if ('even' in d) keep({ big: 100, cut: {}, opts: Object.fromEntries(Object.entries(me.opts).map(([k, { big, ...o }]) => [k, o])) });
  else if ('edit' in d) edit(true);
  else if ('done' in d) edit(false);
  else if ('full' in d) keep({ full: !me.full });
  else if ('close' in d) invoke('screen_open', { id: ID, on: false });
});
side.addEventListener('change', e => { if (e.target.dataset.spothead) keep(spotHead(me, e.target.dataset.spothead, e.target.value), true); });
// The lines between the parts, which can be dragged.
function edges(a) {
  const css = getComputedStyle(main), sizes = t => t.split(' ').map(parseFloat), cs = sizes(css.gridTemplateColumns), rs = sizes(css.gridTemplateRows), gap = 10, big = a.spots.some(x => x.startsWith('1/1/3'));
  const line = (up, n, at) => { const e = document.createElement('div'); e.className = `edge${up ? ' up' : ''}`; e.dataset.edge = n; e.style[up ? 'left' : 'top'] = `${at}px`; if (!up && big) e.style.left = `${10 + cs[0] + gap}px`; main.append(e); };
  let x = 10; cs.slice(0, -1).forEach((w, n) => { x += w; line(true, n, x); x += gap; });
  let y = 10; rs.slice(0, -1).forEach((h, n) => { y += h; line(false, n, y); y += gap; });
}
main.addEventListener('pointerdown', e => {
  if (!editing || e.button) return;
  const edge = e.target.closest('.edge'), from = e.target.closest('.part');
  if (edge) {
    const up = edge.classList.contains('up'), n = +edge.dataset.edge, a = areas(me.shows, isWide(), me.lay, me.cut), l = [...(up ? a.c : a.r)], px = getComputedStyle(main)[up ? 'gridTemplateColumns' : 'gridTemplateRows'].split(' ').map(parseFloat);
    const whole = l[n] + l[n + 1], room = px[n] + px[n + 1], start = up ? e.clientX : e.clientY;
    e.preventDefault(); main.setPointerCapture(e.pointerId);
    const move = m => {
      const part = Math.min(.88, Math.max(.12, (px[n] + (up ? m.clientX : m.clientY) - start) / room)); l[n] = whole * part; l[n + 1] = whole * (1 - part);
      me.cut = { ...me.cut, [isWide() ? 'w' : 't']: { ...(up ? { c: [...l], r: a.r } : { c: a.c, r: [...l] }) } }; soon();
    };
    const end = () => { main.removeEventListener('pointermove', move); keep({ cut: me.cut }); };
    main.addEventListener('pointermove', move); main.addEventListener('pointerup', end, { once: true }); main.addEventListener('pointercancel', end, { once: true });
  } else if (from) {
    const k = from.dataset.at, over = m => { const t = document.elementFromPoint(m.clientX, m.clientY)?.closest('.part'); return t && t.dataset.at !== k ? t : null; };
    const mark = t => main.querySelectorAll('.part').forEach(p => p.classList.toggle('drop', p === t));
    e.preventDefault(); from.classList.add('held');
    const move = m => mark(over(m)), end = m => {
      document.removeEventListener('pointermove', move); document.removeEventListener('pointercancel', end); document.removeEventListener('pointerup', end);
      const t = m.type === 'pointerup' && over(m); main.querySelectorAll('.held,.drop').forEach(p => p.classList.remove('held', 'drop'));
      if (t) keep(spotDone(me, `swap:${k}:${t.dataset.at}`));
      else { const tool = side.querySelector(`[data-tool="${k}"]`); tool?.scrollIntoView({ block: 'nearest', behavior: 'smooth' }); side.querySelectorAll('.spot').forEach(p => p.classList.toggle('on', p === tool)); }
    };
    document.addEventListener('pointermove', move); document.addEventListener('pointerup', end); document.addEventListener('pointercancel', end);
  }
});
let quiet = 0;
document.addEventListener('mousemove', () => { document.body.classList.add('near'); clearTimeout(quiet); quiet = setTimeout(() => { if (!bar.matches(':hover')) document.body.classList.remove('near'); }, 2500); });
document.addEventListener('keydown', e => { if (e.key === 'Escape' && editing) edit(false); else if (e.key === 'Escape' && me.full) keep({ full: false }); else if (e.key === 'F11') { e.preventDefault(); keep({ full: !me.full }); } });
const take = t => { if (pending || JSON.stringify(readScreens(t)) === JSON.stringify(all)) return; all = readScreens(t); me = all.find(o => o.id === ID) || me; drawBar(); if (!side.contains(document.activeElement) || !document.activeElement.dataset.spothead) drawSide(); paintMe(); show(); };
addEventListener('resize', soon);
addEventListener('storage', () => paintMe());
night.addEventListener('change', paintMe);
document.fonts?.ready.then(soon);
listen('pack', async e => { now = packNews(now, e.payload) || await invoke('pack_view'); if (missing(now) || me.shows.includes('far') || now?.run?.mode === 'finished') lookUp(now).catch(() => {}); show(); });
listen('screens', e => take(e.payload));
listen('units', e => { S.settings = { ...S.settings, ...e.payload }; soon(); });
listen('edit', e => { if (e.payload === ID) edit(true); });
// How many are left, asked again whenever something may have changed, and once a minute for the ones that come in by themselves.
const count = async () => { if (!me.shows.includes('left')) return; const l = await invoke('orders_left').catch(() => null); if (l && JSON.stringify(l) !== JSON.stringify(left)) { left = l; soon(); } };
let counting = 0;
const recount = () => { clearTimeout(counting); counting = setTimeout(count, 250); };
if (!POINT) { listen('pack', recount); listen('screens', recount); for (const n of ['orders', 'items', 'mockup']) listen(n, recount); setInterval(count, 60000); }
if (POINT) show();
else Promise.all([invoke('screens_now'), invoke('pack_view')]).then(([s, p]) => { now = p; S.settings = { sizeUnit: s.sizeUnit, weightUnit: s.weightUnit }; take(s.conf); if (!all.length) { drawBar(); paintMe(); } show(); count(); if (p?.run) lookUp(p).catch(() => {}); });
// Which monitor this is, for a moment.
listen('point', e => {
  const n = e.payload.find(([id]) => id === ID)?.[1];
  if (!n || POINT) return;
  const p = Object.assign(document.createElement('p'), { className: 'point over', textContent: n });
  document.body.append(p); setTimeout(() => p.remove(), 3000);
});
