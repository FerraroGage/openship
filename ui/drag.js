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
document.addEventListener('pointerdown', e => {
  if (e.button || !e.target.closest) return;
  const h = e.target.closest('.hold'), box = e.target.closest('[data-sorts]'), item = e.target.closest('[data-sortkey]');
  if (h) { const [list, key] = h.dataset.holdof.split(' '); e.preventDefault(); h.focus(); return sortFrom(e, list, key); }
  // A heading of the table can be held anywhere, with the mouse. A finger scrolls there.
  if (box && item && SORTED[box.dataset.sorts]?.whole && e.pointerType === 'mouse' && !e.target.closest('.wgrip')) sortFrom(e, box.dataset.sorts, item.dataset.sortkey);
});
document.addEventListener('dblclick', e => { const h = e.target.closest?.('.hold'); if (!h) return; const [list, key] = h.dataset.holdof.split(' '); sortKeep(list, putBack(keysIn(list), SORTED[list].usual(), key)); });
document.addEventListener('keydown', e => {
  const h = e.target.closest?.('.hold'), by = { ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 }[e.key]; if (!h || !by) return;
  e.preventDefault(); e.stopImmediatePropagation();
  const [list, key] = h.dataset.holdof.split(' '), keys = keysIn(list), at = keys.indexOf(key), to = at + by;
  if (to < 0 || to >= keys.length) return;
  keys.splice(at, 1); keys.splice(to, 0, key); sortKeep(list, keys);
}, true);
// A window with such a list: what is ticked shows, and the rows can be dragged. Each row is [key, name, on, fixed, icon].
const sortRows = (list, rows, tick) => `<ul class="sortl" data-sorts="${list}">${rows.map(([k, t, on, fixed, i]) => `<li data-sortkey="${esc(k)}">${holdOf(list, k, t)}<label><input type="checkbox" data-${tick}="${esc(k)}"${on ? ' checked' : ''}${fixed ? ' disabled' : ''}>${i ? icon(i) : ''}<span>${t}</span>${fixed ? '<small class="dim">Always there</small>' : ''}</label></li>`).join('')}</ul>`;
