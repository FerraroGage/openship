'use strict';
// One way of dragging for the whole app. It starts after five pixels, so that a press stays a press. Esc calls it off,
// two presses on a grip put things back, and the arrow keys do the same on a grip that has the focus.
// pull() is one drag: columns, rows and gaps between panels all use it.
let pulled = null;
const pull = (e, does) => { pulled = { x: e.clientX, y: e.clientY, on: false, ...does }; };
const pullStop = drop => {
  const p = pulled; pulled = null; if (!p) return;
  if (p.on) document.body.classList.remove('pulling', p.look || '-');
  if (drop && p.on) {
    // The press that ends a drag is no press on what lies under it.
    const eat = e => { e.stopPropagation(); e.preventDefault(); };
    addEventListener('click', eat, { capture: true, once: true }); setTimeout(() => removeEventListener('click', eat, true), 60);
    guard(p.drop)();
  } else p.off?.(p.on);
};
document.addEventListener('pointermove', e => {
  const p = pulled; if (!p) return;
  // Let go outside the window.
  if (!e.buttons) return pullStop(false);
  const dx = e.clientX - p.x, dy = e.clientY - p.y;
  if (!p.on) { if (Math.hypot(dx, dy) < 5) return; p.on = true; document.body.classList.add('pulling', p.look || '-'); p.begin?.(); }
  p.move(dx, dy, e);
});
document.addEventListener('pointerup', () => pullStop(true));
document.addEventListener('pointercancel', () => pullStop(false));
addEventListener('keydown', e => { if (e.key === 'Escape' && pulled) { e.preventDefault(); e.stopImmediatePropagation(); pullStop(false); } }, true);

// Lists in an order of one's own. The list has data-sorts with its name, each thing in it data-sortkey, and the grip
// comes from holdOf(). SORTED says for each name how it lies, what to keep, and the usual order.
const SORTED = {};
const DOTS = '<svg viewBox="0 0 10 16" aria-hidden="true"><path d="M3 3h.01M7 3h.01M3 8h.01M7 8h.01M3 13h.01M7 13h.01"/></svg>';
const holdOf = (list, key, name) => `<span class="hold" id="hold-${list}-${esc(key)}" data-holdof="${list} ${esc(key)}" role="button" tabindex="0" aria-label="Move ${esc(name)} with the arrow keys" title="Drag to move. Press twice to put it back.">${DOTS}</span>`;
const sortBox = list => document.querySelector(`[data-sorts="${list}"]`);
const sortItems = list => [...(sortBox(list)?.children || [])].filter(c => c.dataset.sortkey && c.offsetWidth);
const keysIn = list => sortItems(list).map(c => c.dataset.sortkey);
const sortKeep = guard(async (list, keys) => { if (keys.join() !== keysIn(list).join()) await SORTED[list].keep(keys); });
// Back beside the one that usually stands before it.
const putBack = (keys, usual, key) => {
  const rest = keys.filter(k => k !== key), at = usual.indexOf(key), before = usual.slice(0, at).reverse().find(k => rest.includes(k));
  rest.splice(before == null ? 0 : rest.indexOf(before) + 1, 0, key); return rest;
};
const landLine = r => { let l = $('#landing'); if (!r) return l?.remove(); if (!l) { l = document.createElement('i'); l.id = 'landing'; document.body.append(l); } Object.assign(l.style, { left: `${r.x}px`, top: `${r.y}px`, width: `${r.w}px`, height: `${r.h}px` }); };
const sortFrom = (e, list, key) => {
  const across = SORTED[list].way === 'x'; let to = null;
  const lift = on => sortItems(list).forEach(c => c.classList.toggle('lifted', on && c.dataset.sortkey === key));
  pull(e, {
    look: across ? 'pullx' : 'pully',
    begin: () => lift(true),
    move(dx, dy, now) {
      const all = sortItems(list), b = sortBox(list).getBoundingClientRect(); if (!all.length) return;
      const rects = all.map(c => c.getBoundingClientRect()), at = across ? now.clientX : now.clientY, mid = r => across ? r.left + r.width / 2 : r.top + r.height / 2;
      let n = rects.findIndex(r => at < mid(r)); if (n < 0) n = all.length;
      to = n < all.length ? all[n].dataset.sortkey : '';
      const last = rects.at(-1), edge = n < all.length ? (across ? rects[n].left : rects[n].top) : across ? last.right : last.bottom, whole = sortBox(list).closest('.olist')?.getBoundingClientRect();
      landLine(across ? { x: edge - 1.5, y: b.top, w: 3, h: (whole ? Math.min(whole.bottom, innerHeight) : b.bottom) - b.top } : { x: b.left, y: edge - 1.5, w: b.width, h: 3 });
      lift(true);
    },
    drop() { landLine(); lift(false); if (to === null || to === key) return; const keys = keysIn(list).filter(k => k !== key); keys.splice(to ? keys.indexOf(to) : keys.length, 0, key); return sortKeep(list, keys); },
    off() { landLine(); lift(false); },
  });
};
// Things of any size that lie beside and below each other, like the widgets on Home. The one that is dragged follows the
// mouse, and the others make room. Where it would land is worked out for every place in the row before it starts, so that
// it only depends on where it is held, and nothing jumps back and forth.
const boxRects = list => new Map(sortItems(list).map(c => [c.dataset.sortkey, c.getBoundingClientRect()]));
const slideFrom = (list, had, but) => {
  for (const c of sortItems(list)) {
    if (c.dataset.sortkey === but) continue;
    for (const a of c.getAnimations()) a.cancel();
    const a = had.get(c.dataset.sortkey), b = c.getBoundingClientRect();
    if (!a) glide(c, { opacity: 0, transform: 'scale(.97)' }, { opacity: 1, transform: 'none' }, 220);
    else if (Math.abs(a.left - b.left) + Math.abs(a.top - b.top) > 1) glide(c, { transform: `translate(${a.left - b.left}px,${a.top - b.top}px)` }, { transform: 'none' }, 220);
  }
};
// Draws the page after a change, and everything goes softly from where it was.
let slid = null;
const drawSlid = list => { const had = slid || boxRects(list); slid = null; draw(); slideFrom(list, had); };
const slotsOf = (list, key) => {
  const all = sortItems(list), el = all.find(c => c.dataset.sortkey === key), keys = all.map(c => c.dataset.sortkey), rest = keys.filter(k => k !== key), at = n => [...rest.slice(0, n), key, ...rest.slice(n)];
  const lay = l => { for (const c of all) c.style.order = l.indexOf(c.dataset.sortkey); }, slots = keys.map((_, n) => { lay(at(n)); return { x: el.offsetLeft, y: el.offsetTop }; });
  for (const c of all) c.style.order = '';
  return { el, all, at, lay, slots, now: keys.indexOf(key) };
};
const boxFrom = (e, list, key) => {
  let s, to, y0 = 0, last = null, going = 0; const page = sortBox(list).closest('.page');
  const put = () => { const dx = last.clientX - e.clientX, dy = last.clientY - e.clientY + (page?.scrollTop || 0) - y0, x = s.slots[s.now].x + dx, y = s.slots[s.now].y + dy;
    let best = to; const far = n => Math.hypot(s.slots[n].x - x, s.slots[n].y - y);
    for (let n = 0; n < s.slots.length; n++) if (far(n) < far(best) - 1) best = n;
    if (best !== to) { const had = boxRects(list); to = best; s.lay(s.at(to)); slideFrom(list, had, key); }
    s.el.style.transform = `translate(${x - s.el.offsetLeft}px,${y - s.el.offsetTop}px)`; };
  // Near the edge the page goes along.
  const roll = () => { if (!s) return; const r = page?.getBoundingClientRect(), up = r && last.clientY < r.top + 40, down = r && last.clientY > Math.min(r.bottom, innerHeight) - 40; if (up || down) { page.scrollTop += up ? -9 : 9; put(); } going = requestAnimationFrame(roll); };
  const done = back => { cancelAnimationFrame(going); if (!s) return; const had = boxRects(list), l = s.at(to); s.el.classList.remove('lifting'); s.el.style.transform = ''; for (const c of s.all) c.style.order = ''; const moved = to !== s.now; s = null; if (back || !moved) return slideFrom(list, had); slid = had; return sortKeep(list, l); };
  pull(e, {
    look: 'pullall',
    begin() { s = slotsOf(list, key); to = s.now; y0 = page?.scrollTop || 0; s.lay(s.at(to)); s.el.classList.add('lifting'); last = e; roll(); },
    move(dx, dy, now) { last = now; put(); }, drop: () => done(false), off: () => done(true),
  });
};
document.addEventListener('pointerdown', e => {
  if (e.button || !e.target.closest) return;
  const h = e.target.closest('.hold'), box = e.target.closest('[data-sorts]'), item = e.target.closest('[data-sortkey]');
  if (h) { const [list, key] = h.dataset.holdof.split(' '); e.preventDefault(); h.focus(); return (SORTED[list].from || sortFrom)(e, list, key); }
  // A heading of the table can be held anywhere, with the mouse. A finger scrolls there.
  if (box && item && SORTED[box.dataset.sorts]?.whole && e.pointerType === 'mouse' && !e.target.closest('.wgrip,.wtools,.wsize')) (SORTED[box.dataset.sorts].from || sortFrom)(e, box.dataset.sorts, item.dataset.sortkey);
});
document.addEventListener('dblclick', e => { const h = e.target.closest?.('.hold'); if (!h) return; const [list, key] = h.dataset.holdof.split(' '); sortKeep(list, putBack(keysIn(list), SORTED[list].usual(), key)); });
document.addEventListener('keydown', e => {
  const h = e.target.closest?.('.hold'), by = { ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 }[e.key]; if (!h || !by) return;
  e.preventDefault(); e.stopImmediatePropagation();
  const [list, key] = h.dataset.holdof.split(' '), keys = keysIn(list), at = keys.indexOf(key); let to = at + by;
  if (e.shiftKey && SORTED[list].size) return SORTED[list].size(key, e.key);
  // Up and down go to the row above or below, where things lie beside each other.
  if (SORTED[list].from && e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') { const { slots } = slotsOf(list, key), me = slots[at], far = s => Math.hypot(s.x - me.x, s.y - me.y); to = slots.reduce((b, s, n) => (by < 0 ? s.y < me.y - 1 : s.y > me.y + 1) && (b < 0 || far(s) < far(slots[b])) ? n : b, -1); }
  if (to < 0 || to >= keys.length) return;
  keys.splice(at, 1); keys.splice(to, 0, key); sortKeep(list, keys);
}, true);
// A window with such a list: what is ticked shows, and the rows can be dragged. Each row is [key, name, on, fixed, icon].
const sortRows = (list, rows, tick) => `<ul class="sortl" data-sorts="${list}">${rows.map(([k, t, on, fixed, i]) => `<li data-sortkey="${esc(k)}">${holdOf(list, k, t)}<label><input type="checkbox" data-${tick}="${esc(k)}"${on ? ' checked' : ''}${fixed ? ' disabled' : ''}>${i ? icon(i) : ''}<span>${t}</span>${fixed ? '<small class="dim">Always there</small>' : ''}</label></li>`).join('')}</ul>`;
