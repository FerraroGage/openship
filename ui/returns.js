'use strict';
// What came back from a buyer: how many go on the shelf again, how many are no good, and why. returns.rs keeps it and
// puts the counts right.
const mayReturn = o => o && (o.status === 'shipped' || o.label.state === 'bought');
const returnPart = o => {
  const r = o?.returned; if (!r) return '';
  const rows = o.lines.map((l, i) => { const a = r.shelf[i] || 0, b = r.broken[i] || 0; return a + b ? `<b>${esc(find(l.item)?.name || l.name)}</b>: ${[a && `${a} on the shelf again`, b && `${b} no good`].filter(Boolean).join(', ')}` : ''; }).filter(Boolean);
  return `<div class="sec"><h3>Came back</h3><p class="sm">${nice(new Date(r.at.replace(' ', 'T')))}${o.why ? `. ${WHY[o.why]}` : ''}</p><p class="sm" style="margin-top:4px">${rows.join('<br>')}</p><p style="margin-top:6px"><button class="link sm" data-cameback="${o.id}">Change it</button></p></div>`;
};
const backStep = (d, i, k, t, most) => `<div class="hfield"><span class="sm">${t}</span><span class="step"><button data-backby="${i} ${k} -1" aria-label="One less"${d[k][i] ? '' : ' disabled'}>−</button><b class="num">${d[k][i]}</b><button data-backby="${i} ${k} 1" aria-label="One more"${d.shelf[i] + d.broken[i] < most ? '' : ' disabled'}>+</button></span></div>`;
D.cameback = d => {
  const o = S.orders.find(x => x.id === d.id), store = STORE[shopOf(o)] || 'the store', n = sum(d.shelf) + sum(d.broken);
  return `<h2>What came back of ${esc(o.no)}?</h2><p class="dim" style="margin-top:4px">${units(o) > 1 ? `${units(o)} parts went out. ` : ''}What’s still good is counted on the shelf again.${o.store === 'hand' ? '' : ` Give the money back in ${esc(store)}.`}</p>
    <ul class="halves backs">${o.lines.map((l, i) => `<li>${partCell(find(l.item) || { name: l.name }, l)}${backStep(d, i, 'shelf', 'Still good', l.count)}${backStep(d, i, 'broken', 'No good', l.count)}</li>`).join('')}</ul>
    <h3 style="margin-top:16px">Why?</h3><div class="chips" style="margin-top:8px" role="group">${Object.entries(WHY).map(([k, t]) => `<button data-backwhy="${k}" aria-pressed="${d.why === k}">${t}</button>`).join('')}</div>
    ${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}<div class="acts"><button class="btn go" data-docameback${n || o.returned ? '' : ' disabled'}>${n || !o.returned ? 'Save' : 'Nothing came back'}</button><button class="btn" data-shut>Cancel</button></div>`;
};
Object.assign(A, {
  // One thing in the box means that this is what came back.
  cameback(id) { const o = S.orders.find(x => x.id === +id), r = o.returned, none = o.lines.map(() => 0); S.dialog = { kind: 'cameback', id: +id, why: o.why || '', shelf: r ? none.map((_, i) => r.shelf[i] || 0) : units(o) === 1 ? [1] : none, broken: r ? none.map((_, i) => r.broken[i] || 0) : [...none], bad: '' }; draw(); },
  backby(v) { const [i, k, n] = v.split(' '); S.dialog[k][i] += +n; draw(); },
  backwhy(k) { const d = S.dialog; d.why = d.why === k ? '' : k; if (k === 'broken' && d.why) { d.broken = d.broken.map((n, i) => n + d.shelf[i]); d.shelf = d.shelf.map(() => 0); } draw(); },
  docameback: () => inWindow(async d => {
    await invoke('came_back', { id: d.id, shelf: d.shelf, broken: d.broken, why: d.why });
    const good = sum(d.shelf); await Promise.all([getOrders(), reload()]); S.dialog = null; draw(); say(good ? `${many(good, 'part')} on the shelf again.` : 'Saved.');
  }),
});
