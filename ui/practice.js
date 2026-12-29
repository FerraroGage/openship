'use strict';
// Practice orders: made-up ones that come in like real ones, to try packing with. practice.rs makes them.
Object.assign(S, { flow: { pace: '', mine: false }, own: false });
const PACES = { slow: ['Slow', 'one about every 3 minutes'], normal: ['Normal', 'one about every minute'], busy: ['Busy', 'four or so a minute'] };
const practicing = () => S.orders.some(o => o.store === 'sample') || !!S.flow.pace;
const practicePanel = () => {
  const n = S.orders.filter(o => o.store === 'sample').length, m = S.items.filter(i => i.sample).length, own = S.items.some(i => !i.sample), wait = S.orders.filter(o => o.store === 'sample' && o.status === 'ready' && !o.packed).length, f = S.flow;
  return `<section class="panel practice"><div class="acc">${logo('sample', true)}<div><h2>Sample orders</h2><p class="dim">${n || m ? `${[n && many(n, 'made-up order'), m && many(m, 'sample part')].filter(Boolean).join(' and ')} to try things with. They never cost anything, and no store is told.` : 'Appliance parts and a month of made-up orders to try things with. They never cost anything.'}</p></div>${n || m ? '<button class="btn" data-samples="0">Take them out</button>' : '<button class="btn" data-samples="1">Put them in</button>'}</div>
    <div class="sec" style="margin-top:16px;padding-top:14px;border-top:1px solid var(--line)"><h3>Practice</h3><p class="dim sm">New made-up orders that come in like real ones, also while you pack. Now and then one has something wrong with it: a part that is out, a missing address, no weight, or the buyer cancels.</p>
      ${own ? `<div class="rowp"><span>Made from</span><div class="tabs small">${[[0, 'Sample parts'], [1, 'My own products']].map(([k, t]) => `<button data-practicefrom="${k}" aria-pressed="${+S.own === k}">${t}</button>`).join('')}</div></div>${S.own ? '<p class="dim sm">Your counts stay as they are.</p>' : ''}` : ''}
      <div class="rowp"><span>Send me</span><button class="btn" data-practice="1">1 order</button><button class="btn" data-practice="5">5 orders</button><button class="btn" data-practice="20">A rush of 20</button></div>
      <div class="rowp"><span>Keep coming</span>${Object.entries(PACES).map(([k, [t, w]]) => `<button class="btn" data-flow="${k}" title="${w[0].toUpperCase() + w.slice(1)}" aria-pressed="${f.pace === k}"${f.pace === k ? ' disabled' : ''}>${t}</button>`).join('')}${f.pace ? '<button class="btn go" data-flow="">Stop</button>' : ''}</div>
      <p class="dim sm" style="margin-top:8px">${f.pace ? `Orders keep coming, ${PACES[f.pace][1]}. They stop when you press Stop, close the app, or have 200 waiting.` : wait ? `${many(wait, 'made-up order')} to pack.` : ''}</p>
      ${wait ? '<div class="acts"><button class="btn" data-packthese="all">Start packing</button></div>' : ''}</div></section>`;
};
// On the Pack page, only while made-up orders are in.
const practiceBtn = () => S.far || !practicing() ? '' : S.flow.pace ? '<button class="btn" data-flow="">Stop practice orders</button>' : '<button class="btn" data-practice="1">New practice order</button>';
// New orders that came in while packing. The same offer is read out once.
const offer = p => {
  const { same = 0, others = 0 } = p.fresh || {}, n = same + others; if (!n || p.run.mode === 'paused') return '';
  return `<div class="warn offer"><span>${same && others ? `${many(n, 'new order')} came in, and ${same} ${same === 1 ? 'matches' : 'match'} this group.` : same ? `${many(n, 'new order')} ${same === 1 ? 'matches' : 'match'} this group.` : `${many(n, 'new order')} came in.`}</span><button class="btn go" data-do="add">Add ${n === 1 ? 'it' : 'them'}</button><button class="btn" data-do="later">Not now</button></div>`;
};
Object.assign(A, {
  practicefrom(k) { S.own = k === '1'; draw(); },
  async practice(n) { await call('practice', { n: +n, mine: S.own }); await reload(); await again(); if (!S.pack?.run) say(`${many(+n, 'practice order')} came in.`); },
  async flow(pace) { S.flow = await call('practice_flow', { pace, mine: S.own }); await reload(); await again(); say(pace ? 'Practice orders keep coming until you press Stop.' : 'No more practice orders.'); },
});
listen('practice', e => { S.flow = e.payload; if (calm() && ['stores', 'pack'].includes(S.view)) draw(); });
