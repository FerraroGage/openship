'use strict';
// Shipments: every parcel that went out, by where it is. Returns: what is on its way back, what came back, and what went
// out again for free. Both are lists of orders. An order opens beside them, the same as on the Orders page.
const whenSent = o => localTime(o.shippedAt) || localTime(o.label.at) || Date.parse(o.placed) || 0;
// Worked out once for each new list of orders, and again after a few minutes, because parcels get stuck by standing still.
const everyFew = f => { let was = { of: null }; return () => { const t = Math.floor(Date.now() / 3e5); if (was.of !== S.orders || was.t !== t) was = { of: S.orders, t, v: f() }; return was.v; }; };
const WHERES = [['', 'All', () => true], ...PARCELS.map(p => [p[0], p[0] === 'going' ? 'On its way' : p[0] === 'still' ? 'Not moving' : p[1], p[2]]), ['none', 'No tracking', o => !onRoad(o)]];
const roadNow = everyFew(() => {
  const all = S.orders.filter(o => o.status === 'shipped'), n = {}, by = {}, at = new Map(all.map(o => [o, whenSent(o)]));
  all.sort((a, b) => at.get(b) - at.get(a));
  for (const o of all) { for (const [k, , f] of WHERES) if (k && f(o)) n[k] = (n[k] || 0) + 1; const c = o.label.carrier; if (c && onRoad(o)) by[c] = (by[c] || 0) + 1; }
  return { all, n, by };
});
Object.assign(S, { where: '', byCarrier: '', backTab: 'waiting' });
const hitOrder = words => o => words.every(w => [o.no, o.to.name, o.to.city, o.to.zip, o.label.tracking, o.back?.tracking, ...o.lines.flatMap(l => [l.name, partOf(l)])].some(v => String(v || '').toLowerCase().includes(w)));
const wordsNow = () => S.lq.toLowerCase().split(/\s+/).filter(Boolean);
const partsLine = o => `${esc(o.lines[0] ? thing(o.lines[0]) : 'Nothing')}${o.lines.length > 1 ? ` <span class="dim">+${o.lines.length - 1} more</span>` : ''}`;
const beside_ = () => { const o = S.orders.find(o => o.id === S.order); return o ? shipPanel([o]) : ''; };
const orderLine = (o, cells) => `<tr data-o="${o.id}" class="${S.order === o.id ? 'on' : ''}"><td class="l-no"><span class="at">${logo(shopOf(o))}<b>${esc(o.no)}</b></span></td>${cells}</tr>`;
const endOfDay = () => S.far ? '' : `<button class="btn" data-endday="">${icon('check')}<span>End of the day</span></button>`;

V.shipments = () => {
  const r = roadNow(), words = wordsNow(), f = WHERES.find(w => w[0] === S.where) || WHERES[0], list = r.all.filter(o => f[2](o) && (!S.byCarrier || o.label.carrier === S.byCarrier)).filter(words.length ? hitOrder(words) : () => true), by = Object.entries(r.by).sort((a, b) => b[1] - a[1]);
  return listPage({
    title: 'Shipments', states: WHERES.map(([k, t]) => [`data-where="${k}"`, S.where === k, t, k ? r.n[k] : r.all.length]),
    more: by.length > 1 ? `<h2>Carriers</h2><div role="group" aria-label="Carriers">${sideRow('data-bycarrier=""', !S.byCarrier, 'Any carrier')}${by.map(([c, n]) => sideRow(`data-bycarrier="${esc(c)}"`, S.byCarrier === c, esc(c), n)).join('')}</div>` : '',
    head: `${listSearch('Order, buyer, part or tracking number')}<span class="grow"></span>${S.far || S.postage === 'none' ? '' : '<button class="btn" data-guess>Price of a box</button>'}${endOfDay()}`,
    table: `<div class="pane flat slist"><table class="lines"><thead><tr><th>Order</th><th>Part</th><th class="l-by">Buyer</th><th class="l-when">Shipped</th><th class="l-track">Tracking number</th><th>Where it is</th><th class="num l-cost">Postage</th></tr></thead><tbody id="lrows">${listRows(list, o => orderLine(o, `<td class="l-main">${partsLine(o)}</td><td class="l-by">${esc(o.to.name)}</td><td class="l-when">${esc(nice(new Date(whenSent(o))))}</td><td class="l-track"><span>${esc(o.label.carrier)}</span><small class="text">${esc(o.label.tracking)}</small></td><td class="l-end">${parcelCell(o)}</td><td class="num l-cost">${o.label.state === 'bought' && o.label.cost ? money(o.label.cost) : ''}</td>`), !r.all.length ? 'What you ship shows up here, with where each parcel is.' : words.length || S.byCarrier ? 'Nothing found.' : { problem: 'No parcel has a problem.', still: 'Every parcel is moving.' }[S.where] || 'Nothing here right now.')}</tbody></table></div>`,
    side: beside_(),
  });
};
D.endday = () => {
  const n = formDay(), may = mayPickup();
  return `${headed('End of the day', 'What is left to do once the boxes are packed.', 'h2')}<div class="picklist">${[['dayform', 'file', 'USPS form for today', n ? `One page to scan in place of ${many(n, 'box', 'boxes')}` : 'No USPS label was bought here today', n], ['pickup', 'truck', 'USPS pickup', may ? 'Ask them to come for the boxes' : 'Once a USPS label was bought here and nobody has scanned it', may]].map(([k, i, t, w, on]) => `<button data-endday="${k}"${on ? '' : ' disabled'}>${icon(i)}<span><b>${t}</b><small>${w}</small></span>${icon('right')}</button>`).join('')}</div><div class="acts"><button class="btn" data-shut>Close</button></div>`;
};

// A return label was made, or it was said to come back, and it isn't here yet.
const comesBack = o => !o.returned && !!o.back && o.back.state !== 'buying';
const BACKS = [
  ['waiting', 'On the way back', comesBack, 'Nothing is on its way back.'], ['here', 'Came back', o => !!o.returned, 'Nothing came back yet.'],
  ['refunded', 'Refunded', o => o.refunded && !o.returned && !comesBack(o), 'No other order was refunded.'], ['again', 'Replacements', o => !!o.resend, 'No replacement was sent yet.'],
];
const backAt = o => localTime(o.returned?.at) || localTime(o.back?.at) || Date.parse(o.placed) || 0;
const backNow = everyFew(() => { const l = Object.fromEntries(BACKS.map(b => [b[0], []])); for (const o of S.orders) for (const [k, , f] of BACKS) if (f(o)) l[k].push(o); for (const k in l) l[k].sort((a, b) => backAt(b) - backAt(a)); return { l, n: Object.fromEntries(Object.entries(l).map(([k, v]) => [k, v.length])) }; });
const backWord = (k, o) => {
  if (k === 'waiting') return `Label made<small class="text">${esc(o.back.tracking || o.back.service)}</small>`;
  if (k === 'here') { const a = sum(o.returned.shelf || []), b = sum(o.returned.broken || []); return [a && `<span class="done"><span class="say">${a} on the shelf</span></span>`, b && `<small>${b} no good</small>`].filter(Boolean).join('') || 'Nothing came back'; }
  if (k === 'again') return o.status === 'shipped' ? parcelCell(o) : STATE[o.status][0];
  return o.status === 'shipped' ? 'Not back yet' : 'Never went out';
};
V.returns = () => {
  const r = backNow(), words = wordsNow(), k = S.backTab, tab = BACKS.find(b => b[0] === k), list = r.l[k].filter(words.length ? hitOrder(words) : () => true), why = o => k === 'again' ? SENDWHY[o.resend.why] : WHY[o.why];
  return listPage({
    title: 'Returns', states: BACKS.map(([k, t]) => [`data-backtab="${k}"`, S.backTab === k, t, r.n[k]]),
    head: `${listSearch('Order, buyer, part or tracking number')}<span class="grow"></span><button class="btn go" data-startback>Start a return</button>`,
    table: `<div class="pane flat slist"><table class="lines"><thead><tr><th>Order</th><th>Part</th><th class="l-by">Buyer</th><th class="l-track">Why</th><th class="l-when">${k === 'here' ? 'Came back' : k === 'waiting' ? 'Label made' : 'Ordered'}</th><th>${k === 'again' ? 'Where it is' : 'How it stands'}</th>${k === 'waiting' ? '<th class="l-do"></th>' : ''}</tr></thead><tbody id="lrows">${listRows(list, o => orderLine(o, `<td class="l-main">${partsLine(o)}</td><td class="l-by">${esc(o.to.name)}</td><td class="l-track">${why(o) || '<span class="dim">Not filled in</span>'}</td><td class="l-when">${esc(nice(new Date(k === 'again' || k === 'refunded' ? o.placed : backAt(o))))}</td><td class="l-end">${backWord(k, o)}</td>${k === 'waiting' ? `<td class="l-do"><button class="btn" data-cameback="${o.id}">It came back</button></td>` : ''}`), words.length ? 'Nothing found.' : `${tab[3]}${k === 'waiting' ? '<div class="acts"><button class="btn" data-startback>Start a return</button></div>' : ''}`)}</tbody></table></div>`,
    side: beside_(),
  });
};
// Any order that went out can start one. It opens beside the list, where the three buttons are.
const backFinds = q => { const w = q.toLowerCase().split(/\s+/).filter(Boolean); return S.orders.filter(o => mayReturn(o) && !o.returned && (!w.length || hitOrder(w)(o))).slice(0, 6); };
const backFound = d => backFinds(d.q).map(o => `<li><button data-backpickone="${o.id}" aria-expanded="${d.id === o.id}"><b class="text">${esc(o.no)}</b><span class="num">${esc(nice(new Date(whenSent(o))))}</span><small>${esc(o.to.name)}. ${partsLine(o)}</small></button>${d.id !== o.id ? '' : `<div class="acts">${S.far || o.label.state !== 'bought' && o.store !== 'sample' ? '' : `<button class="btn" data-sendback="${o.id}">Return label</button>`}<button class="btn" data-cameback="${o.id}">It came back</button>${mayResend(o) ? `<button class="btn" data-resend="${o.id}">Send a replacement</button>` : ''}</div>`}</li>`).join('') || '<li><p class="dim" style="padding:12px">No order that went out has that.</p></li>';
D.startback = d => `${headed('Start a return', 'A return label goes to the buyer. “It came back” puts the good parts on the shelf again. A replacement goes out for free.', 'h2')}<p class="dim" style="margin-top:4px">Pick the order first.</p><input id="backq" type="search" placeholder="Order number, buyer or tracking number" aria-label="Which order" value="${esc(d.q)}" autocomplete="off" spellcheck="false" style="width:100%;margin-top:12px"><ul class="links backf" id="backrows">${backFound(d)}</ul><div class="acts"><button class="btn" data-shut>Close</button></div>`;
document.addEventListener('input', e => { if (e.target.id !== 'backq') return; S.dialog.q = e.target.value; S.dialog.id = 0; $('#backrows').innerHTML = backFound(S.dialog); });
Object.assign(A, {
  where(k) { S.where = k; S.order = 0; topOfList(); draw(); },
  bycarrier(k) { S.byCarrier = k; S.order = 0; topOfList(); draw(); },
  backtab(k) { S.backTab = k; S.order = 0; topOfList(); draw(); },
  startback() { S.dialog = { kind: 'startback', q: '', id: 0 }; draw(); $('#backq').focus(); },
  backpickone(id) { S.dialog.id = S.dialog.id === +id ? 0 : +id; draw(); },
  endday(k) { S.dialog = k ? null : { kind: 'endday' }; draw(); if (k) return A[k](''); },
});
