'use strict';
// How wide the parts of the app are. The gaps between them can be dragged, moved with the arrow keys, and pressed twice
// to go back. One width counts for every page, so that the same line stays where it is from page to page.
// Its name, the least and the most, what it starts at when nobody dragged it, and which side of the gap it is on.
const PARTS_ = { nav: ['Side bar', 64, 330, 'left'], side: ['Panel on the right', 260, 640, 'right'], tree: ['Panel on the left', 170, 480, 'left'], split: ['Left half', 30, 70, 'left', '%'] };
const sizesNow = () => { try { const v = JSON.parse(pref('sizes') || '{}'); return v && typeof v === 'object' ? v : {}; } catch { return {}; } };
const SLIM = 130;
const fitSize = (k, n) => { const [, least, most] = PARTS_[k]; const v = Math.round(Math.max(least, Math.min(most, n))); return k === 'nav' && v < SLIM ? 64 : k === 'nav' ? Math.max(v, 150) : v; };
const applySizes = (all = sizesNow()) => {
  const e = document.documentElement.style;
  for (const [k, p] of Object.entries(PARTS_)) all[k] ? e.setProperty(`--${k}`, `${fitSize(k, +all[k])}${p[4] || 'px'}`) : e.removeProperty(`--${k}`);
  document.body.classList.toggle('slim', !!all.nav && fitSize('nav', +all.nav) < SLIM);
};
const keepSizes = async all => { applySizes(all); for (const g of document.querySelectorAll('.grip')) g.setAttribute('aria-valuenow', Math.round(sizeOf(g.dataset.grip, g))); await setting('sizes', Object.keys(all).length ? JSON.stringify(all) : ''); };
const grip = k => `<div class="grip" data-grip="${k}" role="separator" aria-orientation="vertical" tabindex="0" aria-label="${PARTS_[k][0]}, drag to change its size" title="Drag to change the size. Press twice to put it back."></div>`;
// How big it really is right now, whatever decides that.
const sizeOf = (k, g) => {
  if (k === 'nav') return $('#nav').offsetWidth;
  const box = g.parentElement;
  if (k === 'split') { const w = box.closest('.home,.pv'); return box.offsetWidth / w.offsetWidth * 100; }
  const all = [...box.children].filter(c => !c.classList.contains('grip') && c.offsetWidth);
  return (PARTS_[k][3] === 'left' ? all.reduce((a, b) => b.offsetLeft < a.offsetLeft ? b : a) : all.reduce((a, b) => b.offsetLeft > a.offsetLeft ? b : a)).offsetWidth;
};
// Which gaps a page has.
const gripsIn = () => {
  if (!$('#app>.grip')) $('#app').insertAdjacentHTML('beforeend', grip('nav'));
  if (SMALL.matches) return;
  const put_ = (e, k) => e && !e.querySelector(':scope>.grip') && e.insertAdjacentHTML('beforeend', grip(k));
  for (const e of document.querySelectorAll('#main :is(.two:not(span),.pack:not(.boarded))')) put_(e, e.matches('.tree2,.left') ? 'tree' : 'side');
  put_($('#main .setp'), 'tree');
  const m = $('#main .mgrid'); if (m?.children.length > 1) { put_(m, 'tree'); if (m.children.length > 3) m.insertAdjacentHTML('beforeend', grip('side')); }
  put_($('#main .pv>*'), 'split');
  if (S.view === 'home') document.querySelectorAll('.home>.span7').forEach(e => put_(e, 'split'));
};
{
  let on = null;
  const move = e => {
    if (!on) return;
    const by = (e.clientX - on.x) * (PARTS_[on.k][3] === 'left' ? 1 : -1) / on.zoom, v = fitSize(on.k, on.from + (on.k === 'split' ? by / on.whole * 100 : by));
    if (v !== on.all[on.k]) { on.moved = true; on.all[on.k] = v; applySizes(on.all); }
  };
  const end = guard(async () => { if (!on) return; const o = on; on = null; document.body.classList.remove('sizing'); document.querySelectorAll('.grip.on').forEach(g => { g.classList.remove('on'); g.blur(); }); if (o.moved) await keepSizes(o.all); });
  document.addEventListener('pointerdown', e => {
    const g = e.target.closest?.('.grip'); if (!g || e.button) return;
    const k = g.dataset.grip; e.preventDefault(); g.focus(); g.classList.add('on');
    on = { k, x: e.clientX, from: sizeOf(k, g), all: sizesNow(), whole: g.closest('.home,.pv')?.offsetWidth || 1, zoom: k !== 'nav' && g.closest('.packbox') ? +pref('packSize') || 1 : 1 };
    document.body.classList.add('sizing');
  });
  document.addEventListener('pointermove', move);
  document.addEventListener('pointerup', end); document.addEventListener('pointercancel', end);
  document.addEventListener('dblclick', guard(async e => { const g = e.target.closest?.('.grip'); if (g) { const { [g.dataset.grip]: _, ...rest } = sizesNow(); await keepSizes(rest); } }));
  document.addEventListener('keydown', guard(async e => {
    const g = e.target.closest?.('.grip'), way = { ArrowLeft: -1, ArrowRight: 1 }[e.key]; if (!g || !way) return;
    e.preventDefault(); e.stopPropagation();
    const k = g.dataset.grip, sign = PARTS_[k][3] === 'left' ? way : -way, step = k === 'split' ? 2 : 16, was = sizeOf(k, g);
    // Out of the narrow side bar in one step.
    await keepSizes({ ...sizesNow(), [k]: k === 'nav' && was < SLIM && sign > 0 ? 160 : fitSize(k, was + sign * step) });
  }), true);
}
A.evensizes = async () => { await keepSizes({}); draw(); say('Every part has its first size again.'); };
