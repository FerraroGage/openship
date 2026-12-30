'use strict';
// Rules: when something about an order is so, do this. rules.rs runs them as orders come in.
const RULE = {
  store: ['The store', [['is', 'is'], ['not', 'is not']]], total: ['The total', [['over', 'is at least'], ['under', 'is less than']], 'dollars'], part: ['A part’s name or number', [['has', 'has'], ['not', 'doesn’t have']]],
  count: ['The number of parts', [['over', 'is at least'], ['under', 'is less than']]], weight: ['The weight', [['over', 'is at least'], ['under', 'is less than']], 'ounces'], state: ['The state', [['is', 'is'], ['not', 'is not']], 'like ID, or AK, HI'],
  country: ['The country', [['is', 'is'], ['not', 'is not']], 'like US'], said: ['The buyer’s message', [['has', 'has'], ['not', 'doesn’t have']]], service: ['The shipping picked', [['has', 'has'], ['not', 'doesn’t have']]], buyer: ['The buyer’s name', [['has', 'has'], ['not', 'doesn’t have']]],
};
const DEED = { tag: 'Add the tag', hold: 'Put it on hold', cover: 'Cover what was paid', sign: 'Ask for a signature', box: 'Use the box', by: 'Send it with', from: 'Ship it from', whose: 'Give it to', note: 'Write a note' };
// carriers.rs knows what each of these fits.
const WAYS = [['usps ground', 'USPS Ground Advantage'], ['usps priority', 'USPS Priority Mail'], ['usps express', 'USPS Priority Mail Express'], ['ups ground', 'UPS Ground'], ['ups 2', 'UPS 2nd Day Air'], ['fedex ground', 'FedEx Ground'], ['usps', 'USPS, the cheapest'], ['ups', 'UPS, the cheapest'], ['fedex', 'FedEx, the cheapest'], ['dhl', 'DHL, the cheapest'], ['cheap', 'the cheapest of all'], ['fast', 'the fastest']];
const wayBy = by => WAYS.find(w => w[0] === by)?.[1] || by;
const ruleList = () => { try { return JSON.parse(pref('rules') || '[]'); } catch { return []; } };
const keepRules = all => setting('rules', JSON.stringify(all));
const saysTest = t => { const r = RULE[t.what]; return `${r[0].toLowerCase()} ${r[1].find(h => h[0] === t.how)?.[1]} ${t.what === 'store' ? STORE[t.value] || t.value : t.what === 'total' ? `$${t.value}` : t.what === 'weight' ? `${t.value} ounces` : `“${t.value}”`}`; };
const saysDeed = d => d.do === 'tag' ? `add the tag “${d.value}”` : d.do === 'box' ? `use the box “${d.value}”` : d.do === 'by' ? `send it with ${wayBy(d.value)}` : d.do === 'from' ? `ship it from ${doorTitle(d.value) ? `“${doorTitle(d.value)}”` : 'an address that is gone'}` : d.do === 'whose' ? `give it to ${d.value || 'nobody'}` : d.do === 'note' ? `write “${d.value}”` : d.do === 'sign' && d.value === 'adult' ? 'ask an adult to sign' : (DEED[d.do][0].toLowerCase() + DEED[d.do].slice(1));
const saysRule = r => `When ${r.when.map(saysTest).join(' and ')}: ${andList(r.then.map(saysDeed))}.`;
D.rules = d => {
  const all = ruleList();
  return `<h2>Rules</h2><p class="dim" style="margin-top:4px">They run by themselves on every new order, from top to bottom. A rule never buys, ships or cancels anything.</p>
    ${all.length ? `<ul class="links ruls">${all.map((r, i) => `<li><input type="checkbox" data-ruleon="${i}" aria-label="${esc(r.name)}"${r.off ? '' : ' checked'}><div><b>${esc(r.name)}</b><p class="dim sm">${esc(saysRule(r))}</p></div><button class="btn" data-rule="${i}">Change</button></li>`).join('')}</ul>` : '<p class="empty">No rules yet.</p>'}
    ${all.length ? '' : `<h3 style="margin-top:6px">Some to start with</h3><div class="chips">${READY.map((r, i) => `<button data-ruleready="${i}">${esc(r.name)}</button>`).join('')}</div>`}
    <div class="acts"><button class="btn go" data-rule="new">New rule</button>${all.some(r => !r.off) ? '<button class="btn" data-rulesnow>Run them on waiting orders</button>' : ''}<button class="btn" data-shut>Close</button></div>`;
};
const READY = [
  { name: 'Cover expensive orders', when: [{ what: 'total', how: 'over', value: '200' }], then: [{ do: 'cover', value: '' }] },
  { name: 'Hold orders over $500', when: [{ what: 'total', how: 'over', value: '500' }], then: [{ do: 'hold', value: 'Check this one first' }] },
  { name: 'Tag quick shipping', when: [{ what: 'service', how: 'has', value: 'exped' }], then: [{ do: 'tag', value: 'Quick' }] },
  { name: 'Light things go by Ground', when: [{ what: 'weight', how: 'under', value: '16' }], then: [{ do: 'by', value: 'usps ground' }] },
  { name: 'Alaska and Hawaii', when: [{ what: 'state', how: 'is', value: 'AK, HI' }], then: [{ do: 'tag', value: 'Far away' }] },
];
const opts = (list, v) => list.map(([k, t]) => `<option value="${esc(k)}"${k === v ? ' selected' : ''}>${esc(t)}</option>`).join('');
const testRow = (t, i, n) => `<div class="rrow"><select data-rf="when ${i} what" aria-label="What to look at">${opts(Object.entries(RULE).map(([k, r]) => [k, r[0]]), t.what)}</select><select data-rf="when ${i} how" aria-label="How it compares">${opts(RULE[t.what][1], t.how)}</select>${t.what === 'store' ? `<select data-rf="when ${i} value" aria-label="Store">${opts(Object.entries(STORE).filter(([k]) => !['sample', 'file'].includes(k)), t.value)}</select>` : `<input data-rf="when ${i} value" value="${esc(t.value)}" placeholder="${RULE[t.what][2] || ''}" aria-label="Value" autocomplete="off">`}${n > 1 ? `<button class="btn sq" data-rowgone="when ${i}" aria-label="Remove">${icon('close')}</button>` : '<span></span>'}</div>`;
const deedRow = (d, i, n) => `<div class="rrow short"><select data-rf="then ${i} do" aria-label="What to do">${opts(Object.entries(DEED), d.do)}</select>${d.do === 'by' ? `<select data-rf="then ${i} value" aria-label="Shipping">${opts(WAYS, d.value)}</select>` : d.do === 'from' ? fromList().length > 1 ? `<select data-rf="then ${i} value" aria-label="Address">${doorTitle(d.value) == null ? '<option value="">Pick one</option>' : ''}${opts(fromList().map(x => [x.id, x.title]), d.value)}</select>` : '<span class="dim sm">Add a second address first, under Settings, Shipping.</span>' : d.do === 'whose' ? people().length ? `<select data-rf="then ${i} value" aria-label="Who">${people().includes(d.value) ? '' : '<option value="">Pick one</option>'}${opts(people().map(n => [n, n]), d.value)}</select>` : '<span class="dim sm">Add people first, under Settings, People.</span>' : d.do === 'box' ? savedBoxes().length ? `<select data-rf="then ${i} value" aria-label="Box">${opts(savedBoxes().map(b => [b.name, b.name]), d.value)}</select>` : '<span class="dim sm">Save a box first, on an order.</span>' : d.do === 'sign' ? `<select data-rf="then ${i} value" aria-label="Who">${opts([['standard', 'Anyone'], ['adult', 'An adult']], d.value)}</select>` : d.do === 'cover' ? '<span></span>' : `<input data-rf="then ${i} value" value="${esc(d.value)}" placeholder="${{ tag: 'Tag', note: 'Note', hold: 'Why, if you like' }[d.do]}" list="${d.do === 'tag' ? 'tagnames' : ''}" aria-label="Value" autocomplete="off">`}${n > 1 ? `<button class="btn sq" data-rowgone="then ${i}" aria-label="Remove">${icon('close')}</button>` : '<span></span>'}</div>`;
D.rule = d => `<h2>${d.at === 'new' ? 'New rule' : 'Change the rule'}</h2><div class="f"><label for="k-name">Name</label><input id="k-name" data-rf="name" maxlength="40" value="${esc(d.r.name)}" autocomplete="off"></div>
  <h3 style="margin-top:16px">When</h3>${d.r.when.map((t, i) => testRow(t, i, d.r.when.length)).join('<p class="dim sm andw">and</p>')}<button class="link" data-rowmore="when" style="margin-top:8px">And something else</button>
  <h3 style="margin-top:16px">Do this</h3>${d.r.then.map((t, i) => deedRow(t, i, d.r.then.length)).join('')}<button class="link" data-rowmore="then" style="margin-top:8px">And more</button>
  <datalist id="tagnames">${tagList().map(([t]) => `<option value="${esc(t)}">`).join('')}</datalist>
  <p class="sm" style="margin-top:16px" id="fits">${d.fits == null ? '' : d.fits.length ? `Fits ${many(d.fits.length, 'waiting order')} now: ${esc(d.fits.slice(0, 5).join(', '))}${d.fits.length > 5 ? ' and more' : ''}.` : 'Fits none of the waiting orders now.'}</p>
  ${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}
  <div class="acts"><button class="btn go" data-rulekeep>Save</button><button class="btn" data-rules>Back</button>${d.at === 'new' ? '' : '<button class="btn" data-rulegone>Delete the rule</button>'}</div>`;
const tryRule = async () => { const d = S.dialog; if (d?.kind !== 'rule') return; const n = d.n = (d.n || 0) + 1, r = await invoke('rule_try', { rule: d.r }); if (S.dialog === d && d.n === n) { d.fits = r; const p = $('#fits'); if (p) p.outerHTML = D.rule(d).match(/<p class="sm"[^>]*id="fits">.*?<\/p>/)[0]; } };
Object.assign(A, {
  rules() { S.dialog = { kind: 'rules' }; draw(); },
  rule(i) { S.dialog = { kind: 'rule', at: i, bad: '', r: i === 'new' ? { name: '', when: [{ what: 'total', how: 'over', value: '' }], then: [{ do: 'tag', value: '' }] } : structuredClone(ruleList()[i]) }; draw(); if (i === 'new') $('#k-name').focus(); return tryRule(); },
  ruleready(i) { S.dialog = { kind: 'rule', at: 'new', bad: '', r: structuredClone(READY[i]) }; draw(); return tryRule(); },
  rowmore(k) { S.dialog.r[k].push(k === 'when' ? { what: 'store', how: 'is', value: 'ebay' } : { do: 'tag', value: '' }); draw(); return tryRule(); },
  rowgone(v) { const [k, i] = v.split(' '); S.dialog.r[k].splice(+i, 1); draw(); return tryRule(); },
  async rulekeep() {
    const d = S.dialog, r = d.r; r.name = r.name.trim();
    if (!r.name) { d.bad = 'Give it a name.'; return draw(); }
    if (r.when.some(t => !String(t.value).trim())) { d.bad = 'Something under “When” is empty.'; return draw(); }
    if (r.then.some(t => ['tag', 'note', 'box'].includes(t.do) && !t.value.trim())) { d.bad = 'Something under “Do this” is empty.'; return draw(); }
    const all = ruleList(); d.at === 'new' ? all.push(r) : all[d.at] = r;
    await keepRules(all); S.dialog = { kind: 'rules' }; draw();
  },
  async rulegone() { await keepRules(ruleList().filter((_, i) => i !== +S.dialog.at)); S.dialog = { kind: 'rules' }; draw(); },
  async rulesnow() { const n = await invoke('rules_run'); await getOrders(); S.dialog = null; draw(); say(n ? `${many(n, 'order')} changed.` : 'None of the waiting orders fit.'); },
});
const ruleField = guard(async e => {
  const t = e.target, d = S.dialog;
  if (e.type === 'change' && 'ruleon' in t.dataset) { const all = ruleList(); all[t.dataset.ruleon].off = !t.checked; await keepRules(all); return draw(); }
  if (!t.dataset.rf || d?.kind !== 'rule') return;
  const [k, i, f] = t.dataset.rf.split(' ');
  if (k === 'name') { d.r.name = t.value; return; }
  const row = d.r[k][i]; if (row[f] === t.value) return;
  row[f] = t.value;
  if (f === 'what') { row.how = RULE[row.what][1][0][0]; row.value = row.what === 'store' ? 'ebay' : ''; draw(); }
  if (f === 'do') { row.value = row.do === 'sign' ? 'standard' : row.do === 'by' ? WAYS[0][0] : row.do === 'from' ? fromList()[1]?.id || '' : row.do === 'whose' ? people()[0] || '' : row.do === 'box' ? savedBoxes()[0]?.name || '' : ''; draw(); }
  await tryRule();
});
document.addEventListener('input', ruleField); document.addEventListener('change', ruleField);
