'use strict';
// Mockup mode: a made-up shop to try everything with. It is switched on under Settings, Advanced. While it is on, only
// made-up things are shown and only made-up orders come in. practice.rs makes those, and the PC keeps the two apart.
S.flow = { pace: '' };
const PACES = { slow: ['Slow', 'one about every 3 minutes'], normal: ['Normal', 'one about every minute'], busy: ['Busy', 'four or so a minute'] };
const mockup = () => S.settings.mockup === '1';
const mockupPanel = () => {
  const wait = S.orders.filter(o => o.status === 'ready' && !o.packed).length, f = S.flow;
  return `<section class="panel practice"><h2>Made-up orders</h2><p class="dim">They come in like real ones, also while you pack. Now and then one has something wrong with it: a part that is out, a missing address, no weight, or the buyer cancels.</p>
      <div class="rowp"><span>Send me</span><button class="btn" data-practice="1">1 order</button><button class="btn" data-practice="5">5 orders</button><button class="btn" data-practice="20">A rush of 20</button></div>
      <div class="rowp"><span>Keep coming</span>${Object.entries(PACES).map(([k, [t, w]]) => `<button class="btn" data-flow="${k}" title="${w[0].toUpperCase() + w.slice(1)}" aria-pressed="${f.pace === k}"${f.pace === k ? ' disabled' : ''}>${t}</button>`).join('')}${f.pace ? '<button class="btn go" data-flow="">Stop</button>' : ''}</div>
      <p class="dim sm" style="margin-top:8px">${f.pace ? `Orders keep coming, ${PACES[f.pace][1]}. They stop when you press Stop, close the app, or have 200 waiting.` : wait ? `${many(wait, 'order')} to pack.` : ''}</p>
      ${wait ? '<div class="acts"><button class="btn" data-packthese="all">Start packing</button></div>' : ''}</section>`;
};
// On the Pack page.
const practiceBtn = () => S.far || !mockup() ? '' : S.flow.pace ? '<button class="btn" data-flow="">Stop new orders</button>' : '<button class="btn" data-practice="1">New order</button>';
// The bar on top, so that nobody takes the made-up shop for their own. The preview has its own.
const mockBar = () => {
  if (window.SAMPLE) return;
  const b = $('#mock');
  if (!mockup()) return b?.remove();
  if (!b) document.body.insertAdjacentHTML('afterbegin', `<div id="mock"><span><b>Mockup mode.</b> Everything here is made up.</span>${S.far ? '' : '<button data-mockup="0">Turn it off</button>'}</div>`);
};
draw = (plain => () => { mockBar(); plain(); })(draw);
// New orders that came in while packing. The same offer is read out once.
const offer = p => {
  const { same = 0, others = 0 } = p.fresh || {}, n = same + others; if (!n || p.run.mode === 'paused') return '';
  return `<div class="warn offer"><span>${same && others ? `${many(n, 'new order')} came in, and ${same} ${same === 1 ? 'matches' : 'match'} this group.` : same ? `${many(n, 'new order')} ${same === 1 ? 'matches' : 'match'} this group.` : `${many(n, 'new order')} came in.`}</span><button class="btn go" data-do="add">Add ${n === 1 ? 'it' : 'them'}</button><button class="btn" data-do="later">Not now</button></div>`;
};
// A pretend printer: the labels come out on the screen, one behind the other, and nothing reaches a real one.
let slot = 0;
const bars = no => { let x = 0, d = ''; for (const c of String(no).padEnd(14, '7')) { const n = c.charCodeAt(0); for (const w of [1 + n % 3, 1 + (n >> 1) % 2, 2 + (n >> 2) % 2]) { d += `M${x} 0h${w}v34h-${w}z`; x += w + 1 + (n >> 3) % 2; } } return `<svg viewBox="0 0 ${x} 34" preserveAspectRatio="none" aria-hidden="true"><path d="${d}"/></svg>`; };
const pretendPrint = ids => {
  const all = ids.map(id => S.orders.find(o => o.id === id)).filter(Boolean), o = all[0]; if (!o) return;
  $('#paper')?.remove(); clearTimeout(slot);
  document.body.insertAdjacentHTML('beforeend', `<div id="paper" role="status"><p>${all.length === 1 ? '1 pretend label' : `${all.length} pretend labels`}</p><div class="slot"></div><div class="out"><div class="feed${all.length > 1 ? ' more' : ''}"><header><b>P</b><span>Practice label<small>${esc(o.no)}</small></span></header><div class="to"><small>Ship to</small><strong>${esc(o.to.name)}</strong><span>${esc(o.to.street1)}</span><span>${esc([o.to.city, o.to.state].filter(Boolean).join(', '))} ${esc(o.to.zip)}</span></div>${bars(o.no)}<footer>${esc(o.lines.map(l => `${l.count} × ${partOf(l) || l.name}`).join(', '))}</footer></div></div></div>`);
  slot = setTimeout(() => $('#paper')?.remove(), 5500);
};
document.addEventListener('click', e => { if (e.target.closest('#paper')) $('#paper').remove(); });
listen('pretend-print', e => pretendPrint(e.payload));
Object.assign(A, {
  async mockup(on) {
    await call('mockup', { on: on === '1' });
    await A.mocked(on === '1');
    say(on === '1' ? 'Mockup mode is on. Nothing here is real, and nothing costs money.' : 'Mockup mode is off. This is your own shop again.');
  },
  async mocked(on) {
    S.settings.mockup = on ? '1' : '0'; S.tab = 'ready'; S.item = 0; S.picked.clear(); S.order = 0; if (S.view === 'part') S.view = 'items';
    await reload(); await getOrders(); S.pack = await invoke('pack_view'); draw();
  },
  async practice(n) { await call('practice', { n: +n }); await reload(); await again(); if (!S.pack?.run) say(`${many(+n, 'order')} came in.`); },
  async flow(pace) { S.flow = await call('practice_flow', { pace }); await reload(); await again(); say(pace ? 'Orders keep coming until you press Stop.' : 'No more new orders.'); },
});
listen('practice', e => { S.flow = e.payload; if (calm() && ['stores', 'pack'].includes(S.view)) draw(); });
// Switched on the PC while this is open somewhere else.
listen('mockup', e => { if (S.far) A.mocked(e.payload); });
