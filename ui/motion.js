'use strict';
// How things come and go. Everything starts softly and ends softly, and is over in a quarter of a second. Only places and
// see-through-ness move, because those cost a slow computer next to nothing.
const softly = matchMedia('(prefers-reduced-motion:reduce)');
const still = () => softly.matches || pref('motion') === '0';
const EASE = { duration: 200, easing: 'ease-in-out' };
const glide = (e, from, to, ms) => !still() && e?.animate?.(from.length ? from : [from, to], { ...EASE, ...(ms ? { duration: ms } : {}) });
// Pages are drawn again whenever something new comes in. What was on its way then goes on from where it was.
let going_ = [];
const soft = (get, from, to, ms = 200, t0 = performance.now()) => {
  if (still()) return;
  const a = glide(get(), from, to, ms); if (a) a.currentTime = performance.now() - t0;
  if (!going_.some(u => u.t0 === t0 && u.get === get)) going_.push({ get, from, to, ms, t0 });
};
const goOn = () => { const now = performance.now(); going_ = going_.filter(u => now - u.t0 < u.ms); for (const u of going_) soft(u.get, u.from, u.to, u.ms, u.t0); };
const placeKey = () => [S.view, S.view === 'set' ? S.sq ? 'q' : S.part : '', S.view === 'part' ? S.item : ''].join('|');
let wasPlace = '', wasDialog = '', wasGroup = '', wasPanel = '', wasNav = null;
const farNow = () => new Map([...document.querySelectorAll('.farbar i,#gotbar')].map((e, n) => [e.id || `far${n}`, e.style.width]));
// Rows of a list keep their place in the eye. When one comes, goes or moves up, the others slide to where they now stand,
// and a new one fades in. Another list altogether comes in as a whole. Only rows in sight are looked at.
const ROWS_ = 'tr[data-o],tr[data-i]', rowId = e => e.dataset.o ? `o${e.dataset.o}` : `i${e.dataset.i}`;
const rowsNow = () => { const m = new Map(); for (const e of document.querySelectorAll(ROWS_)) { const t = e.getBoundingClientRect().top; if (t > innerHeight) break; if (t > -80) m.set(rowId(e), t); } return m; };
const listNow = () => S.view === 'orders' ? `${nowList()}|${pref('orderSort')}|${pref('orderView')}|${pref('groupOrders')}` : `${S.view}|${S.q}|${Object.values(S.by || {})}|${S.sort || ''}`;
let wasList = '';
const slideRows = had => {
  const list = listNow(), same = list === wasList; wasList = list;
  if (!had?.size) return;
  const now = [...document.querySelectorAll(ROWS_)].slice(0, 120);
  if (!same) { if (!document.activeElement?.matches('input[type=search]')) glide(now[0]?.parentElement, { opacity: .25 }, { opacity: 1 }, 180); return; }
  const first = now.slice(0, had.size).map(rowId).join(), before = [...had.keys()].join();
  if (first === before) return;
  for (const e of now) {
    const at = e.getBoundingClientRect().top; if (at > innerHeight) break;
    const from = had.get(rowId(e));
    if (from == null) { if (at > -80) glide(e, { opacity: 0 }, { opacity: 1 }, 260); } else if (Math.abs(from - at) > 1) glide(e, { transform: `translateY(${from - at}px)` }, { transform: 'none' }, 240);
  }
};
draw = (plain => () => {
  document.body.classList.toggle('still', still());
  const old = $('#dlg').firstElementChild, had = farNow(), nowDialog = S.dialog?.kind || '';
  // The window that closes stays for a moment to fade, as a picture of itself that can't be pressed.
  const hadRows = !still() && ['orders', 'items'].includes(S.view) && placeKey() === wasPlace ? rowsNow() : null, tall = nowDialog && nowDialog === wasDialog && !still() ? old?.querySelector('.dlg')?.offsetHeight : 0, bars = !!$('.otools');
  const ghost = old && !nowDialog && !still() ? old.cloneNode(true) : null;
  plain();
  slideRows(hadRows);
  // A window that gets more in it grows, and the row of filters opens.
  if (tall) { const d = $('#dlg .dlg'), now = d?.offsetHeight; if (now && Math.abs(now - tall) > 6) { const a = glide(d, { height: `${tall}px`, overflow: 'hidden' }, { height: `${now}px`, overflow: 'hidden' }, 200); if (a) d.style.boxSizing = 'border-box'; } }
  if (!bars && placeKey() === wasPlace) glide($('.otools'), { opacity: 0, transform: 'translateY(-8px)' }, { opacity: 1, transform: 'none' }, 200);
  if (!document.body.classList.contains('sizing')) applySizes();
  gripsIn();
  goOn();
  if (ghost) {
    ghost.classList.add('ghost'); ghost.inert = true; ghost.setAttribute('aria-hidden', 'true');
    for (const e of ghost.querySelectorAll('[id],[role]')) { e.removeAttribute('id'); e.removeAttribute('role'); }
    document.body.append(ghost); const gone = glide(ghost, { opacity: 1 }, { opacity: 0 }, 160); gone ? gone.onfinish = () => ghost.remove() : ghost.remove(); setTimeout(() => ghost.remove(), 400);
  }
  if (nowDialog && !wasDialog) {
    soft(() => $('#dlg .veil'), { opacity: 0 }, { opacity: 1 }, 160);
    soft(() => $('#dlg .dlg'), SMALL.matches ? { transform: 'translateY(60px)' } : { transform: 'translateY(14px) scale(.985)' }, { transform: 'none' });
  } else if (nowDialog && nowDialog !== wasDialog) soft(() => $('#dlg .dlg'), { opacity: .2 }, { opacity: 1 }, 160);
  wasDialog = nowDialog;
  const at = placeKey();
  if (at !== wasPlace) {
    const only = S.view === 'set' && wasPlace.startsWith('set|');
    going_ = [];
    soft(() => only ? $('#setlist') : $('#main').firstElementChild, { opacity: 0, transform: 'translateY(8px)' }, { opacity: 1, transform: 'none' });
    if (!still()) { document.body.classList.add('enter'); setTimeout(() => document.body.classList.remove('enter'), 600); }
    wasPlace = at;
  }
  // The next group comes from the right, and the one before from the left.
  const r = S.view === 'pack' && S.pack?.run, group = r ? `${r.at}|${r.mode === 'finished'}` : '';
  if (group && wasGroup && group !== wasGroup) soft(() => $('.see'), { opacity: 0, transform: `translateX(${parseInt(group) < parseInt(wasGroup) ? -26 : 26}px)` }, { opacity: 1, transform: 'none' }, 220);
  wasGroup = group;
  const panel = `${S.view}|${S.order || S.item || S.who || S.place || ''}|${S.adding ? 1 : 0}`;
  if (panel !== wasPanel && wasPanel.split('|')[0] === S.view && ['orders', 'items', 'places', 'shipments', 'returns', 'buyers'].includes(S.view)) soft(() => $('#main .two>:is(aside,.side):not(.grip)'), { opacity: .15, transform: 'translateX(8px)' }, { opacity: 1, transform: 'none' }, 180);
  wasPanel = panel;
  // What marks the page in the side bar slides to its new place.
  const on = !SMALL.matches && $('#nav [aria-current]');
  if (on) {
    $('#nav').insertAdjacentHTML('beforeend', `<b class="navhi" style="top:${on.offsetTop}px;height:${on.offsetHeight}px"></b>`);
    if (wasNav != null && wasNav !== on.offsetTop) soft(() => $('.navhi'), { transform: `translateY(${wasNav - on.offsetTop}px)` }, { transform: 'none' });
    wasNav = on.offsetTop;
  }
  for (const b of document.querySelectorAll('#nav>button[data-view],#nav>.barset')) b.title = document.body.classList.contains('slim') ? b.querySelector('span')?.textContent || '' : '';
  for (const [k, e] of [...document.querySelectorAll('.farbar i,#gotbar')].map((e, n) => [e.id || `far${n}`, e])) if (had.has(k) && had.get(k) !== e.style.width) glide(e, { width: had.get(k) }, { width: e.style.width }, 300);
})(draw);

// Drop-downs. What was opened or closed stays that way on this device.
const foldsKept = () => { try { return JSON.parse(localStorage.folds) || {}; } catch { return {}; } };
const fold = (id, title, note, html, open) => {
  const is = foldsKept()[id] ?? open;
  return `<section class="fold${is ? ' open' : ''}"><button class="foldh" data-fold="${esc(id)}" aria-expanded="${!!is}"><h3>${title}</h3>${note ? `<span class="dim sm">${note}</span>` : ''}${icon('fold')}</button><div class="foldb"><div>${html}</div></div></section>`;
};
A.fold = (id, ev) => {
  const b = ev.target.closest('.foldh'), e = b.closest('.fold'), on = !e.classList.contains('open');
  e.classList.toggle('open', on); b.setAttribute('aria-expanded', on);
  localStorage.folds = JSON.stringify({ ...foldsKept(), [id]: on });
};
