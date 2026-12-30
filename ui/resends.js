'use strict';
// Replacements: something was lost, broken, wrong or missing, so it goes out once more for free. resends.rs makes them.
// The same words as WHYS there.
const SENDWHY = { lost: 'Lost on the way', broken: 'Arrived broken', wrong: 'Wrong part sent', missing: 'Something was missing', other: 'Something else' };
const resentFor = o => S.orders.filter(x => x.resend?.of === o.id).sort((a, b) => a.id - b.id);
const mayResend = o => o && o.status === 'shipped' && !(o.resend && S.orders.some(x => x.resend?.of === o.resend.of && ['ready', 'hold'].includes(x.status)));
// What is written on an order besides its own tags.
const marksOf = o => [...(o.resend ? ['Replacement'] : []), ...(o.said || o.gift ? ['Message'] : []), ...(o.status === 'hold' && o.until ? [`Until ${untilDay(o.until)}`] : []), ...(o.whose && ['ready', 'hold'].includes(o.status) ? [o.whose] : []), ...(o.tags || [])];

// In the side panel: what this one makes good, or what went out again for it.
const resendPart = o => {
  if (!o) return '';
  if (o.resend) {
    const free = ['ready', 'hold'].includes(o.status) && ['', 'practice'].includes(o.label.state) && !o.pieceOf;
    return `<div class="sec"><h3>Replacement</h3><p class="sm">For order <button class="link" data-openagain="${o.resend.of}">${esc(o.resend.no)}</button>. ${SENDWHY[o.resend.why] || ''}. The buyer pays nothing.</p>${free ? `<div class="acts" style="margin-top:8px"><button class="btn" data-dropagain="${o.id}">Don’t send it after all</button></div>` : ''}</div>`;
  }
  const all = resentFor(o);
  return all.length ? `<div class="sec"><h3>Sent again</h3><p class="sm">${all.map(x => `<button class="link" data-openagain="${x.id}">${esc(x.no)}</button>, ${(SENDWHY[x.resend.why] || '').toLowerCase()}, ${x.status === 'shipped' ? 'on its way' : 'waiting to ship'}`).join('<br>')}</p></div>` : '';
};
const WHERETO = [['name', 'Name'], ['company', 'Company'], ['street1', 'Street'], ['street2', 'Apt or suite'], ['city', 'City'], ['state', 'State'], ['zip', 'ZIP code'], ['phone', 'Phone']];
D.resend = d => {
  const o = S.orders.find(x => x.id === d.id), n = sum(d.take), a = o.to, store = STORE[shopOf(o)] || 'The store';
  const short = o.lines.map((l, i) => [find(l.item), d.take[i]]).filter(([i, n]) => i && !isKit(i) && n > i.count);
  return `<h2>Send a replacement for ${esc(o.no)}</h2><p class="dim" style="margin-top:4px">It goes out for free, as an order of its own. ${esc(store)} isn’t told about it.</p>
    <h3 style="margin-top:16px">What went wrong?</h3><div class="chips" style="margin-top:8px" role="group">${Object.entries(SENDWHY).map(([k, t]) => `<button data-againwhy="${k}" aria-pressed="${d.why === k}">${t}</button>`).join('')}</div>
    <ul class="halves"><li class="hh"><span>What goes out again</span><span>Had</span><span>Send</span></li>${o.lines.map((l, i) => `<li><div><b>${esc(thing(l))}</b><small>${esc([l.options, partOf(l)].filter(Boolean).join(', '))}</small></div><b class="num">${l.count}</b><span class="step"><button data-againby="${i} -1" aria-label="One less"${d.take[i] ? '' : ' disabled'}>−</button><b class="num">${d.take[i]}</b><button data-againby="${i} 1" aria-label="One more"${d.take[i] < l.count ? '' : ' disabled'}>+</button></span></li>`).join('')}</ul>
    ${short.map(([i]) => `<p class="warn sm" style="margin-top:8px">${i.count ? `Only ${i.count}` : 'No'} ${esc(i.partNo || i.name)} in stock.</p>`).join('')}
    <h3 style="margin-top:16px">Where to</h3>${d.moved ? `<div class="two2" style="margin-top:8px">${WHERETO.map(([k, t]) => `<div><label for="k-${k}">${t}</label><input id="k-${k}" data-key="${k}" maxlength="100" value="${esc(d.typed[k] || '')}" autocomplete="off"></div>`).join('')}</div>` : `<p class="text sm" style="margin-top:4px">${esc(a.name)}, ${esc([a.street1, a.city, `${a.state} ${a.zip}`.trim()].filter(Boolean).join(', '))}</p><button class="link sm" data-againmove>Send it somewhere else</button>`}
    ${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}
    <div class="acts"><button class="btn go" data-doresend${n && d.why && !d.busy ? '' : ' disabled'}>${d.busy ? 'One moment…' : 'Make the replacement'}</button><button class="btn" data-shut>Cancel</button></div>`;
};
const openOrder = id => { const o = S.orders.find(x => x.id === +id); if (!o) return; S.view = 'orders'; S.tab = o.status; S.picked.clear(); fresh(); S.order = o.id; draw(); };
Object.assign(A, {
  // One thing in the box means that this is what goes out again. Otherwise they say so, unless all of it got lost.
  resend(id) { const o = S.orders.find(x => x.id === +id), a = o.to; S.dialog = { kind: 'resend', id: +id, why: '', take: o.lines.map(l => units(o) === 1 ? l.count : 0), moved: !a.street1 && !S.far, typed: { ...a }, bad: '' }; draw(); },
  againwhy(k) { const d = S.dialog, o = S.orders.find(x => x.id === d.id), all = o.lines.map(l => l.count); if (k === 'lost') d.take = all; else if (d.why === 'lost' && units(o) > 1) d.take = all.map(() => 0); d.why = k; draw(); },
  againby(v) { const [i, n] = v.split(' ').map(Number); S.dialog.take[i] += n; draw(); },
  againmove() { S.dialog.moved = true; draw(); $('#k-street1').focus(); },
  doresend: () => inWindow(async d => {
    let to = null;
    if (d.moved) {
      to = Object.fromEntries(WHERETO.map(([k]) => [k, (d.typed[k] || '').trim()]));
      const lacks = [['name', 'the name'], ['street1', 'the street'], ['city', 'the city'], ['zip', 'the ZIP code']].filter(([k]) => !to[k]).map(x => x[1]);
      if (lacks.length) throw `Fill in ${andList(lacks)}.`;
    }
    let id; try { id = await invoke('resend', { id: d.id, take: d.take, why: d.why, to }); } catch (e) { if (/Type it in/.test(String(e))) d.moved = true; throw e; }
    await getOrders(); S.dialog = null;
    // From an email, the answer to the buyer is written too. It goes out when they press Send.
    if (S.view === 'inbox' && S.talk) {
      if (!S.answer[S.talk]) S.answer[S.talk] = answers(S.orders.find(o => o.id === d.id)).find(a => a[0] === 'A new one')?.[1] || '';
      draw(); return say('The replacement is ready to pack, and your answer is written. Read it, then press Send.');
    }
    openOrder(id); say(`${S.orders.find(o => o.id === id)?.no || 'The replacement'} is ready to pack.`);
  }),
  openagain: id => openOrder(id),
  async dropagain(id) { const of = await call('resend_drop', { id: +id }); await getOrders(); openOrder(of); say('It won’t go out.'); },
});
