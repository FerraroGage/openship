'use strict';
// The board: every group on the list, by how far it is. The Pack page and the second monitor both show it, so it only
// uses what it is given: pic(stop, index of the thing) and mark(box) give their HTML.
const board = (p, { pic, mark = () => '' }) => {
  const e = s => String(s ?? '').replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`), many = (n, one, more = `${one}s`) => `${n.toLocaleString()} ${n === 1 ? one : more}`;
  const r = p.run, out = s => ['printed', 'practice'].includes(s.labels), parts = s => s.things.reduce((n, t) => n + t.count, 0) * s.boxes.length;
  const now = r.mode === 'finished' ? null : r.stops[r.at], rest = r.stops.filter(s => !s.done);
  // The one on the table is on top, then the others in the order they come.
  const first = l => [...l].sort((a, b) => (b === now) - (a === now));
  const columns = [
    ['ready', 'Ready to ship', 'No label yet', first(rest.filter(s => !out(s)))],
    ['label', 'Label printed', 'Box these up', first(rest.filter(out))],
    ['packed', 'Packed', 'All done', r.stops.filter(s => s.done).reverse()],
  ];
  const whose = (s, most) => `<ul class="who">${s.boxes.slice(0, most).map(b => `<li>${mark(b)}<span>${e(b.name || b.no)}</span></li>`).join('')}${s.boxes.length > most ? `<li class="dim">and ${s.boxes.length - most} more</li>` : ''}</ul>`;
  const card = (s, kind) => `<li class="bcard${s === now ? ' now_' : ''}"><div class="bthings">${s.things.map((t, k) => `<div>${pic(s, k)}<p><b>${e(t.name)}</b>${t.partNo || t.sku ? `<span class="pn_">${e(t.partNo || t.sku)}</span>` : ''}${s.things.length > 1 || t.count > 1 ? `<span class="dim">${t.count} in each box</span>` : ''}</p></div>`).join('')}</div>
    <p class="bnums">${kind === 'packed' ? `<span><b>${s.boxes.length}</b> ${s.boxes.length === 1 ? 'box' : 'boxes'} packed</span>${out(s) ? '' : '<span class="nolabel">No label yet</span>'}` : `<span><b>${s.boxes.length}</b> ${s.boxes.length === 1 ? 'label' : 'labels'}${kind === 'label' ? ' printed' : s.boxes.length > 1 ? ' in a row' : ''}</span><span><b>${parts(s)}</b> to box up</span>`}</p>${whose(s, 4)}</li>`;
  const say = !now ? '' : r.quote ? 'pay for the labels' : r.mode === 'paused' ? 'keep going' : ['pricing', 'buying'].includes(now.labels) ? '' : out(now) ? 'next one' : 'print labels';
  const does = { 'pay for the labels': `to buy ${many(r.quote?.rates.length || 0, 'label')}`, 'keep going': 'when you’re back', 'next one': now?.boxes.length === 1 ? 'when it’s boxed up' : 'when they’re boxed up', 'print labels': `to print ${now ? (now.boxes.length > 1 ? `all ${now.boxes.length}` : 'it') : ''}` }[say];
  return `<div class="board">${now ? `<section class="bnow"><div class="bpics">${now.things.slice(0, 3).map((t, k) => pic(now, k)).join('')}</div><div class="bwhat"><p class="dim">${r.mode === 'paused' ? 'Paused' : `Now, group ${r.at + 1} of ${r.stops.length}`}</p><h2>${now.things.slice(0, 2).map(t => e(t.name)).join(', ')}${now.things.length > 2 ? ` and ${now.things.length - 2} more` : ''}</h2><p class="pn_">${now.things.slice(0, 3).map(t => e(t.partNo || t.sku)).filter(Boolean).join(', ')}</p></div>
      <dl><div><dd>${now.boxes.length}</dd><dt>${now.boxes.length === 1 ? 'label' : 'labels in a row'}</dt></div><div><dd>${parts(now)}</dd><dt>to box up</dt></div></dl>${say ? `<p class="bsay">Say <b>“${say}”</b> ${does}</p>` : `<p class="bsay">${now.labels === 'buying' ? 'Buying the labels…' : 'Getting the price…'}</p>`}</section>` : `<section class="bnow"><div class="bwhat"><h2>${rest.length ? 'End of the list' : 'All packed'}</h2><p class="dim">${rest.length ? `${many(rest.length, 'group')} left for later.` : 'Everything on this list is done.'}</p></div></section>`}
    <div class="bcols">${columns.map(([k, title, none, l]) => `<section class="bcol b-${k}"><header><h3>${title}</h3><b>${l.reduce((n, s) => n + s.boxes.length, 0)}</b></header>${l.length ? `<ul>${l.map(s => card(s, k)).join('')}</ul>` : `<p class="dim bnone">${{ ready: 'Nothing left here.', label: 'Say “print labels” and they show up here.', packed: 'Say “next one” when a group is boxed up.' }[k]}</p>`}</section>`).join('')}</div></div>`;
};
