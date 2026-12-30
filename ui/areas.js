'use strict';
// “Change this page” outside the Pack page: which page is being changed (S.arrange), and the parts of a page that can be
// put into an order of one's own or left out. The setting "pageParts" keeps { page: { o: [ids in order], h: [hidden] } },
// and only for pages where something was changed. Home has widgets instead, in widgets.js.
S.arrange = '';
// Each part: its id, its name, and whether it always stays.
const AREAS = {
  orders: [['items', 'Items', 1], ['notes', 'Notes'], ['tags', 'Tags'], ['buyer', 'Buyer'], ['ship', 'Shipping', 1], ['back', 'Returns and replacements'], ['money', 'Money'], ['more', 'More']],
  reports: [['stand', 'What stands out'], ['money', 'Money'], ['sales', 'Sales over time'], ['best', 'Best parts'], ['worst', 'Worst parts'], ['slow', 'Not sold in 90 days'], ['kind', 'By type of part'], ['brand', 'By brand'], ['stores', 'Stores'], ['when', 'When orders come in'], ['speed', 'Packing speed'], ['ship', 'Shipping'], ['backs', 'Cancelled and refunded']],
  part: [['nums', 'Numbers', 1], ['stock', 'Stock and price', 1], ['how', 'How to install it'], ['kit', 'Kit'], ['fits', 'Fits these models'], ['sold', 'Sold lately'], ['orders', 'Last orders'], ['about', 'About this part', 1], ['past', 'History']],
};
const areaIds = page => AREAS[page].map(a => a[0]);
const areasAll = () => { try { const v = JSON.parse(pref('pageParts') || '{}'); return v && typeof v === 'object' && !Array.isArray(v) ? v : {}; } catch { return {}; } };
// The ones that aren't on the screen right now stay behind the one that they stood behind.
const mergeKeys = (was, keys) => was.reduce((l, k) => l.includes(k) ? l : putBack([...l, k], was, k), keys);
const areasKept = page => {
  const v = areasAll()[page] || {}, ids = areaIds(page), fixed = AREAS[page].filter(a => a[2]).map(a => a[0]);
  return { order: Array.isArray(v.o) ? mergeKeys(ids, [...new Set(v.o.filter(k => ids.includes(k)))]) : ids, off: Array.isArray(v.h) ? v.h.filter(k => ids.includes(k) && !fixed.includes(k)) : [] };
};
const keepAreas = async (page, { order, off }) => {
  const all = areasAll(), c = { ...(order.join() !== areaIds(page).join() ? { o: order } : {}), ...(off.length ? { h: off } : {}) };
  delete all[page]; if (Object.keys(c).length) all[page] = c;
  const done = setting('pageParts', Object.keys(all).length ? JSON.stringify(all) : ''); drawSlid(`on-${page}`); await done;
};
const areasOn = page => { const { order, off } = areasKept(page); return order.filter(k => !off.includes(k)); };
// Two lists for each page: the rows in the panel, and the parts on the page itself.
for (const page of Object.keys(AREAS)) {
  const keep = keys => { const was = areasKept(page); return keepAreas(page, { order: mergeKeys(was.order, keys), off: was.off }); };
  SORTED[`in-${page}`] = { way: 'y', usual: () => areaIds(page), keep };
  SORTED[`on-${page}`] = { way: 'y', usual: () => areaIds(page), keep, whole: true, from: boxFrom };
}
const areaRows = page => { const { order, off } = areasKept(page), by = new Map(AREAS[page].map(a => [a[0], a])); return sortRows(`in-${page}`, order.map(k => [k, by.get(k)[1], !off.includes(k), !!by.get(k)[2]]), 'areashow'); };
const areaLinks = page => `<div class="chlinks"><button class="link" data-areaplain="${page}"${areasAll()[page] ? '' : ' disabled'}>Put it back to normal</button></div>`;
const areaPanel = page => `<aside class="change" id="change" tabindex="-1" aria-label="Change this page"><header><h2>Change this page</h2><button class="btn go" data-arrange>Done</button></header><div class="chin"><section>${headed('On this page', `Drag ${page === 'reports' ? 'a panel on the page, or ' : ''}a row here, to put it somewhere else. What you untick is hidden, and comes back when you tick it again.`)}${areaRows(page)}</section>${areaLinks(page)}</div></aside>`;
// What a thing on the page gets while the page is changed: a grip, and more where there is more to do.
const movable = (list, key, name, more = '') => `<div class="wtools">${holdOf(list, key, name)}${more}</div>`;
// The button that opens it, the same as on the Pack page.
const arrangeBtn = sign => `<button class="btn${sign ? ' sq' : ''} arrb" data-arrange aria-expanded="${!!S.arrange}"${sign ? ' aria-label="Change this page"' : ''} title="Change this page">${icon('gear')}${sign ? '' : '<span>Change this page</span>'}</button>`;
const arrangeHere = () => S.view === 'home' ? S.orders.length ? 'home' : '' : S.view === 'reports' ? S.orders.length ? 'reports' : '' : S.view === 'part' ? 'part' : ['orders', 'shipments', 'returns'].includes(S.view) && chosen().length ? 'orders' : '';
Object.assign(A, {
  arrange() {
    S.arrange = S.arrange ? '' : arrangeHere(); S.wgOpen = ''; draw();
    if (SMALL.matches && S.arrange !== 'orders') $('#main').scrollTop = 0;
    if (S.arrange) { $('#change')?.focus({ preventScroll: true }); soft(() => $('#change'), { opacity: 0, transform: 'translateX(14px)' }, { opacity: 1, transform: 'none' }); }
    else $('#main .arrb')?.focus({ preventScroll: true });
  },
  areaplain: page => keepAreas(page, { order: areaIds(page), off: [] }),
});
document.addEventListener('change', guard(async e => {
  const k = e.target.dataset?.areashow; if (!k) return;
  const page = S.arrange, { order, off } = areasKept(page);
  await keepAreas(page, { order, off: e.target.checked ? off.filter(x => x !== k) : [...off, k] });
}));
// Leaving the page ends it.
draw = (plain => () => { if (S.arrange && arrangeHere() !== S.arrange) S.arrange = ''; document.body.classList.toggle('arranging', !!S.arrange); plain(); tellParts(); })(draw);
document.addEventListener('keydown', e => { if (e.key === 'Escape' && S.arrange && !S.dialog && !pulled) { e.preventDefault(); e.stopPropagation(); A.arrange(); } }, true);
