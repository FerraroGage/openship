'use strict';
// Who buys: everything one buyer ordered and what it came to. Worked out from the orders that are here. An address goes
// after a while (Settings, Updates and data), and then the name and the town still tell people apart.
const whoIs = o => { const n = squash(o.to.name); return n ? `${n}|${squash(o.to.city)}` : ''; };
let whoAll = { of: null, m: new Map() };
const buyersNow = () => {
  if (whoAll.of === S.orders) return whoAll.m;
  const m = new Map(), mail = new Map();
  for (const o of S.orders) {
    const id = whoIs(o); if (!id || o.store === 'sample' && !mockup()) continue;
    // The same email is the same buyer, also after a move.
    const at = (o.mail || '').trim().toLowerCase(), k = at && mail.get(at) || id; if (at && !mail.has(at)) mail.set(at, k);
    let b = m.get(k); if (!b) m.set(k, b = { k, name: o.to.name, town: [o.to.city, o.to.state].filter(Boolean).join(', '), mail: '', orders: [], paid: 0, back: 0 });
    b.mail ||= o.mail || ''; b.orders.push(o);
    if (o.refunded) b.back++; else if (o.status !== 'cancelled') b.paid += o.total;
  }
  for (const b of m.values()) b.orders.sort((x, y) => new Date(y.placed) - new Date(x.placed));
  whoAll = { of: S.orders, m };
  return m;
};
const buyerOf = o => { for (const b of buyersNow().values()) if (b.orders.includes(o)) return b; };
// Beside an order: how often they bought before.
const buyerLine = o => {
  if (!o.to.name) return '';
  // Drawn with every order, so it only looks for the same words and leaves the rest to the window behind it.
  const l = S.orders.filter(x => x.to.name === o.to.name && x.to.city === o.to.city || o.mail && x.mail === o.mail);
  return l.length < 2 ? '' : `<p style="margin-top:6px"><button class="link sm" data-buyerof="${o.id}">${many(l.length, 'order')} from this buyer, ${money(l.reduce((n, x) => n + (x.refunded || x.status === 'cancelled' ? 0 : x.total), 0))} in all</button></p>`;
};
D.buyer = d => {
  const b = buyersNow().get(d.k); if (!b) return '<h2>No orders any more</h2><div class="acts"><button class="btn go" data-shut>Done</button></div>';
  const parts = new Map(); for (const o of b.orders) if (o.status !== 'cancelled') for (const l of o.lines) { const n = find(l.item)?.name || l.name; parts.set(n, (parts.get(n) || 0) + l.count); }
  const top = [...parts].sort((x, y) => y[1] - x[1]).slice(0, 3);
  return `<h2 class="text">${esc(b.name)}</h2><p class="dim" style="margin-top:4px">${esc([b.town, b.mail].filter(Boolean).join('. '))}</p>
  <div class="stat3" style="margin-top:14px"><div><strong>${b.orders.length}</strong><span>${b.orders.length === 1 ? 'order' : 'orders'}</span></div><div><strong>${money(b.paid)}</strong><span>paid in all</span></div><div><strong>${b.back}</strong><span>refunded</span></div></div>
  ${top.length ? `<p class="sm" style="margin-top:12px"><span class="dim">Buys</span> ${top.map(([t, n]) => `${esc(t)}${n > 1 ? ` <b>${n}</b>` : ''}`).join(', ')}</p>` : ''}
  <div class="rows behind">${b.orders.slice(0, 60).map(o => `<button data-open="${o.id}"><span class="at">${logo(shopOf(o))}<span>${esc(o.no)}<br><span class="dim sm">${nice(new Date(o.placed))}, ${o.refunded ? 'refunded' : STATE[o.status][0].toLowerCase()}</span></span></span><span class="num">${money(o.total)}</span></button>`).join('')}</div>
  <div class="acts"><button class="btn go" data-shut>Done</button>${S.far || limited() ? '' : `<button class="btn" data-buyeragain="${esc(b.k)}">New order for them</button>`}</div>`;
};
D.buyers = d => {
  const q = (d.q || '').trim().toLowerCase(), all = [...buyersNow().values()].filter(b => !q || [b.name, b.town, b.mail].some(v => v.toLowerCase().includes(q))).sort((a, b) => b.paid - a.paid || b.orders.length - a.orders.length);
  return `<h2>Buyers</h2><input id="buyerq" type="search" placeholder="Name, town or email" aria-label="Search buyers" value="${esc(d.q || '')}" autocomplete="off" spellcheck="false" style="width:100%;margin-top:12px"><div id="buyerrows">${buyerRows(all)}</div><div class="acts"><button class="btn go" data-shut>Done</button><button class="btn" data-buyersfile>Save as a spreadsheet</button></div>`;
};
const buyerRows = all => all.length ? `<div class="rows behind">${all.slice(0, 80).map(b => `<button data-buyer="${esc(b.k)}"><span><b class="text">${esc(b.name)}</b><br><span class="dim sm">${esc(b.town) || 'No town'}</span></span><span class="num">${money(b.paid)}<br><span class="dim sm">${many(b.orders.length, 'order')}</span></span></button>`).join('')}</div>${all.length > 80 ? `<p class="dim sm" style="margin-top:8px">And ${(all.length - 80).toLocaleString()} more. Search to find them.</p>` : ''}` : '<p class="empty">Nobody by that name.</p>';
const dollars_ = c => (c / 100).toFixed(2);
Object.assign(A, {
  buyerof(id) { const b = buyerOf(S.orders.find(o => o.id === +id)); if (b) A.buyer(b.k); },
  buyer(k) { S.dialog = { kind: 'buyer', k }; draw(); },
  buyers() { S.dialog = { kind: 'buyers', q: '' }; draw(); $('#buyerq').focus(); },
  buyeragain(k) { const b = buyersNow().get(k), o = b.orders.find(o => o.to.street1) || b.orders[0]; handOpen({ found: true, typed: { ...o.to, country: o.to.country || 'US', mail: b.mail } }); },
  async buyersfile() {
    const rows = [['Name', 'Town', 'Email', 'Orders', 'Paid', 'Refunded', 'Last order'], ...[...buyersNow().values()].sort((a, b) => b.paid - a.paid).map(b => [b.name, b.town, b.mail, b.orders.length, dollars_(b.paid), b.back, day(new Date(b.orders[0].placed))].map(String))];
    if (await call('export_rows', { name: 'Buyers', rows })) say(`${many(rows.length - 1, 'buyer')} saved.`);
  },
  // The orders that are picked, or everything that the list shows right now.
  async ordersave() {
    const list = S.picked.size ? chosen() : seen();
    const rows = [['Order', 'Store', 'Placed', 'Ship by', 'State', 'Buyer', 'Town', 'State or region', 'ZIP code', 'Country', 'Parts', 'Total', 'Carrier', 'Service', 'Tracking number', 'Postage', 'Tags', 'Note'],
      ...list.map(o => [o.no, STORE[shopOf(o)] || shopOf(o), day(new Date(o.placed)), o.due ? day(new Date(o.due)) : '', o.refunded ? 'Refunded' : STATE[o.status][0], o.to.name, o.to.city, o.to.state, o.to.zip, o.to.country, o.lines.map(l => `${l.count} x ${partOf(l) || ''} ${l.name}`.replace(/ +/g, ' ')).join('; '), dollars_(o.total), o.label.carrier, o.label.service, o.label.tracking, o.label.cost ? dollars_(o.label.cost) : '', (o.tags || []).join(', '), o.note].map(v => String(v ?? '')))];
    if (await call('export_rows', { name: 'Orders', rows })) say(`${many(list.length, 'order')} saved.`);
  },
});
document.addEventListener('input', e => { if (e.target.id !== 'buyerq') return; S.dialog.q = e.target.value; const q = e.target.value.trim().toLowerCase(); $('#buyerrows').innerHTML = buyerRows([...buyersNow().values()].filter(b => !q || [b.name, b.town, b.mail].some(v => v.toLowerCase().includes(q))).sort((a, b) => b.paid - a.paid || b.orders.length - a.orders.length)); });
