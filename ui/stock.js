'use strict';
// Stock counts: what each store shows as left, next to what is on the shelf. stock.rs does the work.
S.stock = null;
// Phones don't get it: the counts are changed on the PC.
const seeStock = async () => { if (!S.far) S.stock = await invoke('stock_now'); };
const countsOf = store => S.stock?.find(c => c.store === store);
const offs = c => c.list.filter(l => l.item && l.there !== null && l.there !== l.want), strays = c => c.list.filter(l => !l.item), uncounted = c => c.list.filter(l => l.item && l.there === null);
const promisedOf = id => sum(S.orders.filter(o => o.store !== 'sample' && !['shipped', 'cancelled'].includes(o.status)).flatMap(o => o.lines).filter(l => l.item === id).map(l => l.count));
// What a store's row on the Stores page says about it.
const stockLine = id => {
  const c = countsOf(id); if (!c) return '';
  return `<button class="btn" data-stock="${id}">Stock counts</button>`;
};
const stockSays = id => { const c = countsOf(id); return c?.woe ? `<p class="warn woe">${esc(c.woe)}</p>` : c?.on ? '<p class="dim sm">Keeps the counts there the same as your shelf.</p>' : ''; };
const stockRow = l => {
  const i = find(l.item), p = i ? promisedOf(i.id) : 0;
  return `<li><div><b>${esc(l.title)}</b><small>${esc([l.sku, i ? `${i.count.toLocaleString()} on the shelf` : '', p ? `${p} sold and not shipped` : ''].filter(Boolean).join(', '))}</small>${l.woe ? `<small class="bad">${esc(l.woe)}</small>` : ''}</div><span class="was">${l.there.toLocaleString()}</span>${icon('next')}<b class="now2">${l.want.toLocaleString()}</b></li>`;
};
D.stock = d => {
  const c = countsOf(d.id), name = STORE[d.id];
  if (!c) return `<h2>Stock counts on ${name}</h2><p class="dim">Looking…</p>`;
  const off = offs(c), lone = strays(c), named = lone.filter(l => l.sku), none = uncounted(c).length, right = c.list.length - off.length - lone.length - none, gone = off.filter(l => !l.want).length;
  const busy = d.busy ? ' disabled' : '';
  return `${headed(`Stock counts on ${name}`, 'They are kept the same as your shelf by themselves, within half a minute of a change.', 'h2')}
    ${c.on ? '' : `<p class="dim" style="margin-top:4px">See what would change first. Nothing on ${name} changes until you press the button.</p>`}
    ${d.bad || c.woe ? `<p class="warn" style="margin-top:12px">${esc(d.bad || c.woe)}</p>` : ''}
    ${d.busy === 'look' && !c.list.length ? `<p class="dim" style="margin-top:14px">Asking ${name} what you sell…</p>` : !c.list.length ? `<p class="empty">Nothing for sale was found on ${name}.</p>` : `
    <div class="stat3"><div><strong>${right}</strong><span>right already</span></div><div><strong>${off.length}</strong><span>to change</span></div><div><strong>${lone.length}</strong><span>without a part here</span></div></div>
    ${off.length ? `<ul class="counts">${off.slice(0, 60).map(stockRow).join('')}</ul>${off.length > 60 ? `<p class="dim sm">And ${off.length - 60} more.</p>` : ''}` : ''}
    ${gone > 1 ? `<p class="warn" style="margin-top:12px">${gone} of these go to 0, so nobody can buy them. If you just haven’t counted them yet, fill in the counts under Products first.</p>` : ''}
    ${named.length ? `<div class="split" style="margin-top:14px"><p class="dim sm grow">${many(named.length, 'listing')} ${named.length === 1 ? 'has' : 'have'} a SKU that no part here has. Add them as parts, with the counts from ${name}.</p><button class="btn" data-stockparts${busy}>Add ${named.length === 1 ? 'it' : `all ${named.length}`}</button></div>` : ''}
    ${lone.length > named.length ? `<p class="dim sm" style="margin-top:10px">${many(lone.length - named.length, 'listing')} without a SKU ${lone.length - named.length === 1 ? 'is' : 'are'} left alone. Give ${lone.length - named.length === 1 ? 'it' : 'them'} one on ${name}, the same as your part number.</p>` : ''}
    ${none ? `<p class="dim sm" style="margin-top:10px">${name} doesn’t count ${none} of them, so they’re left alone.</p>` : ''}`}
    <div class="setrows in" style="margin-top:14px">${settingRow(setBy.get('stockKeep'))}</div>
    <div class="acts">${c.on ? `<button class="btn go" data-shut>Done</button><button class="btn" data-stockoff${busy}>Stop keeping them the same</button>` : c.list.length && (off.length || right) ? `<button class="btn go" data-stocksend="1"${busy}>${d.busy === 'send' ? 'Changing…' : off.length ? `Change ${off.length} and keep them right` : 'Keep them right from now on'}</button>${off.length ? `<button class="btn" data-stocksend=""${busy}>Only this once</button>` : ''}` : ''}<button class="btn" data-stocklook${busy}>${d.busy === 'look' ? 'Looking…' : 'Look again'}</button>${c.on ? '' : '<button class="btn" data-shut>Close</button>'}</div>`;
};
// One thing at a time in this window, and what goes wrong stands in it.
const stockDo = async (what, f) => {
  const d = S.dialog; if (d.busy) return;
  d.busy = what; d.bad = ''; draw();
  try { await f(d.id); } catch (e) { d.bad = String(e); }
  d.busy = ''; await seeStock(); draw();
};
Object.assign(A, {
  async stock(id) { S.dialog = { kind: 'stock', id, busy: '', bad: '' }; await seeStock(); draw(); if (!countsOf(id)?.on || !countsOf(id).list.length) await stockDo('look', store => invoke('stock_look', { store })); },
  stocklook: () => stockDo('look', store => invoke('stock_look', { store })),
  stocksend: on => stockDo('send', async store => { const n = await invoke('stock_send', { store, always: !!on }); await getOrders(); say(n ? `${many(n, 'listing')} changed on ${STORE[store]}.` : on ? 'They’re kept right from now on.' : 'Nothing was changed.'); }),
  stockoff: () => stockDo('off', store => invoke('stock_off', { store })),
  stockparts: () => stockDo('parts', async store => { const n = await invoke('stock_parts', { store }); await reload(); await getOrders(); say(`${many(n, 'part')} added.`); }),
});
listen('stock', async () => { if (S.view === 'stores' || S.dialog?.kind === 'stock') { await seeStock(); draw(); } });
