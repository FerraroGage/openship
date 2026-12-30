'use strict';
// Several orders in one box, one order in two boxes, tags, saved filters, and the list of parts to fetch.
// boxes.rs keeps the first three. Saved filters and the colors of tags are settings.
const TAGC = ['#c2410c', '#b45309', '#4d7c0f', '#0f766e', '#1d4ed8', '#7e22ce', '#be185d', '#52525b'];
const savedList = key => { try { return JSON.parse(pref(key) || '[]'); } catch { return []; } };
let tagsRead = { of: null };
const tagList = () => { const k = pref('tags'); if (tagsRead.of !== S.orders || tagsRead.k !== k) tagsRead = { of: S.orders, k, v: tagsAll() }; return tagsRead.v; };
const tagsAll = () => { const known = savedList('tags'), names = new Set(known.map(t => t[0])); return [...known, ...[...new Set(S.orders.flatMap(o => o.tags || []))].filter(t => !names.has(t)).map(t => [t, 7])]; };
const tagChip = t => `<span class="tg" title="${esc(t)}" style="--tc:${TAGC[tagList().find(x => x[0] === t)?.[1] ?? 7]}">${esc(t)}</span>`;
const tagsOf = o => marksOf(o).map(tagChip).join('');
// In a list with one line for each order there is room for one name. More than that are dots.
const tagsShort = o => { const t = marksOf(o); return t.length === 1 && o.lines.length === 1 ? tagsOf(o) : t.length ? `<span class="tgd" title="${esc(t.join(', '))}">${t.map(x => tagChip(x).replace(/>.*</, ` role="img" aria-label="${esc(x)}"><`)).join('')}</span>` : ''; };
S.tag = '';

// The same person at the same door. The PC checks it again before it puts anything together.
const doorOf = o => o.to.street1 ? [o.to.name, o.to.street1 + o.to.street2, o.to.zip.slice(0, 5)].map(squash).join('|') : '';
const mayJoin = o => o.status === 'ready' && ['', 'practice'].includes(o.label.state) && !o.pieceOf && !o.pieces && !!doorOf(o);
const doors = () => { const g = new Map(); for (const o of S.orders.filter(mayJoin)) g.set(doorOf(o), [...(g.get(doorOf(o)) || []), o]); return [...g.values()].filter(x => x.length > 1); };
const sameDoor = list => list.length > 1 && list.every(mayJoin) && new Set(list.map(doorOf)).size === 1;
const joinHint = () => {
  if (S.tab !== 'ready' || S.oq || sifted()) return '';
  const d = doors(); if (!d.length) return '';
  return `<div class="hint1"><span>${d.length === 1 ? `<b>${esc(d[0][0].to.name)}</b> has ${d[0].length} orders to the same address.` : `${d.length} buyers have more than one order waiting.`}</span><button class="btn" data-joins>${d.length === 1 ? 'Put them in one box' : 'See them'}</button></div>`;
};
D.joins = () => {
  const d = doors();
  return `${headed('More than one order to the same address', 'In one box you pay for one label. Every store still gets the tracking number for its own order.', 'h2')}
    ${d.length ? `<ul class="links joins">${d.map(g => `<li><div><b>${esc(g[0].to.name)}</b><p class="sm">${g.map(o => esc(o.no)).join(', ')}</p><p class="dim sm">${esc([g[0].to.city, g[0].to.state].filter(Boolean).join(', '))}, ${many(sum(g.map(units)), 'part')}</p></div><button class="btn" data-join="${g.map(o => o.id)}">One box</button></li>`).join('')}</ul>` : '<p class="empty">Everything is put together.</p>'}
    <div class="acts">${d.length > 1 ? `<button class="btn go" data-joinall>One box for each buyer</button>` : ''}<button class="btn${d.length ? '' : ' go'}" data-shut>${d.length ? 'Close' : 'Done'}</button></div>`;
};
D.split = d => {
  const o = S.orders.find(x => x.id === d.id), go = sum(d.take), all = units(o);
  return `<h2>Send ${esc(o.no)} in two boxes</h2><p class="dim" style="margin-top:4px">Say how many of each go in the second box. Each box gets its own label.</p>
    <ul class="halves"><li class="hh"><span></span><span>First box</span><span>Second box</span></li>${o.lines.map((l, i) => `<li><div><b>${esc(l.name)}</b><small>${esc([l.options, partOf(l)].filter(Boolean).join(', '))}</small></div><b class="num">${l.count - d.take[i]}</b><span class="step"><button data-splitby="${i} -1" aria-label="One less in the second box"${d.take[i] ? '' : ' disabled'}>−</button><b class="num">${d.take[i]}</b><button data-splitby="${i} 1" aria-label="One more in the second box"${d.take[i] < l.count ? '' : ' disabled'}>+</button></span></li>`).join('')}</ul>
    <div class="acts"><button class="btn go" data-dosplit${go && go < all ? '' : ' disabled'}>Make two boxes</button><button class="btn" data-shut>Cancel</button></div>`;
};
// What the side panel says about the box that these orders go in.
const boxPart = (list, waiting) => {
  const one = list.length === 1 && list[0], free = one && ['', 'practice'].includes(one.label.state);
  if (!one) return sameDoor(list) ? `<div class="sec"><p class="sm">These go to the same address.</p><div class="acts" style="margin-top:8px"><button class="btn" data-join="${list.map(o => o.id)}">Put them in one box</button></div></div>` : '';
  if (one.with?.length) return `<div class="sec"><h3>In this box</h3><p class="sm">${[{ no: one.no, store: shopOf(one) }, ...one.with].map(m => `<span class="at mate">${logo(m.store)}<span class="text">${esc(m.no)}</span></span>`).join('')}</p>${free && waiting ? `<div class="acts" style="margin-top:8px"><button class="btn" data-boxpart="${one.id}">Take them apart</button></div>` : ''}</div>`;
  if (one.pieceOf || one.pieces) {
    const all = S.orders.filter(o => o.id === (one.pieceOf || one.id) || o.pieceOf === (one.pieceOf || one.id)), left = all.filter(o => o.status === 'ready' && ['', 'practice'].includes(o.label.state));
    return `<div class="sec"><h3>One of ${all.length} boxes</h3><p class="sm">${all.filter(o => o !== one).map(o => `<button class="link" data-o="${o.id}">${esc(o.no)}</button>, ${o.status === 'shipped' ? 'on its way' : 'waiting'}`).join('<br>')}</p>${left.length > 1 && waiting ? `<div class="acts" style="margin-top:8px"><button class="btn" data-unsplit="${one.id}">Put back in one box</button></div>` : ''}</div>`;
  }
  const more = waiting && mayJoin(one) ? S.orders.filter(o => o !== one && mayJoin(o) && doorOf(o) === doorOf(one)) : [];
  return more.length ? `<div class="sec"><p class="sm">${esc(one.to.name)} has ${many(more.length, 'more order')} to this address.</p><div class="acts" style="margin-top:8px"><button class="btn" data-join="${[one, ...more].map(o => o.id)}">Put them in one box</button></div></div>` : '';
};
const maySplit = o => o && o.status === 'ready' && ['', 'practice'].includes(o.label.state) && !o.with?.length && units(o) > 1;

// Tags, for one order or for all that are picked.
const tagPart = list => `<div class="chips">${tagList().map(([t, c]) => `<button data-tag="${esc(t)}" class="tgb" style="--tc:${TAGC[c]}" aria-pressed="${list.every(o => o.tags?.includes(t))}">${esc(t)}</button>`).join('')}${S.far ? '' : '<button class="link" data-newtag>New tag</button>'}</div>`;
D.newtag = d => `<h2>New tag</h2><div class="f"><label for="k-name">Name</label><input id="k-name" data-key="name" maxlength="30" value="${esc(d.typed.name || '')}" placeholder="Fragile, gift, ask first" autocomplete="off"></div>
  <div class="dots" role="group" aria-label="Color">${TAGC.map((c, i) => `<button data-tagcolor="${i}" style="--tc:${c}" aria-label="Color ${i + 1}" aria-pressed="${d.color === i}"></button>`).join('')}</div>
  ${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}
  ${tagList().length ? `<h3 style="margin-top:16px">Tags you have</h3><ul class="links tagl">${tagList().map(([t]) => `<li>${tagChip(t)}<button class="link" data-taggone="${esc(t)}">Remove</button></li>`).join('')}</ul>` : ''}
  <div class="acts"><button class="btn go" data-savetag>Add it</button><button class="btn" data-shut>Close</button></div>`;

// Filters under a name. What is being searched for belongs to it too.
const VIEWKEYS = ['tab', 'store', 'service', 'dueBy', 'tag', 'oq', 'door', 'byWho', 'goes', 'since'];
const viewNow = () => JSON.stringify(VIEWKEYS.map(k => S[k] || ''));
const viewIs = v => JSON.stringify(VIEWKEYS.map((_, i) => v.is[i] || ''));
// Counting goes through every order, so it is done once for each new list and again after a minute.
let viewsRead = { of: null };
const inView = v => {
  const now = Math.floor(Date.now() / 6e4), k = viewIs(v);
  if (viewsRead.of !== S.orders || viewsRead.items !== S.items || viewsRead.now !== now) viewsRead = { of: S.orders, items: S.items, now, n: new Map() };
  if (!viewsRead.n.has(k)) { const was = VIEWKEYS.map(k => S[k]); VIEWKEYS.forEach((k, i) => { S[k] = v.is[i] || ''; }); viewsRead.n.set(k, seen().length); VIEWKEYS.forEach((k, i) => { S[k] = was[i]; }); }
  return viewsRead.n.get(k);
};
// Beside the list, below the ones that everybody has
const ownViews = () => savedList('views').map((v, i) => { const on = viewIs(v) === viewNow(); return `<span class="ownv">${sideRow(`data-saved="${i}"`, on, esc(v.name), inView(v))}${on ? `<button class="btn sq" data-unsave="${i}" aria-label="Remove ${esc(v.name)}" title="Remove this view">${icon('close')}</button>` : ''}</span>`; }).join('');
// Above the list, where there is no room beside it
const savedViews = () => `<div class="saved" role="group" aria-label="Views">${ALLVIEWS.map(([k, name, sort]) => `<button data-readyview="${k}" aria-pressed="${readyOn(sort)}">${name}</button>`).join('')}${savedList('views').map((v, i) => { const on = viewIs(v) === viewNow(); return `<button data-saved="${i}" aria-pressed="${on}">${esc(v.name)}<span>${inView(v)}</span></button>${on ? `<button class="link" data-unsave="${i}">Remove</button>` : ''}`; }).join('')}</div>`;
const maySave = () => (sifted() || S.oq) && !savedList('views').some(v => viewIs(v) === viewNow());
D.saveview = d => `${headed('Save this view', 'What is filtered and searched for now, one press away. It stands with the other views.', 'h2')}<div class="f"><label for="k-name">Name</label><input id="k-name" data-key="name" maxlength="30" value="${esc(d.typed.name || '')}" autocomplete="off"></div><div class="acts"><button class="btn go" data-dosave>Save</button><button class="btn" data-shut>Cancel</button></div>`;

// Everything to fetch for these orders, in the order of the shelves.
S.fetched = new Set();
const picksFor = list => {
  const all = new Map();
  for (const l of list.flatMap(o => o.lines)) {
    const k = l.item ? `i${l.item}` : `${squash(l.sku)}|${l.name}|${l.options}`, was = all.get(k);
    if (was) was.count += l.count; else all.set(k, { ...l, k });
  }
  return [...all.values()].sort((a, b) => !placeOf(a) - !placeOf(b) || compare(placeOf(a), placeOf(b)) || compare(a.name, b.name));
};
D.picks = d => {
  const rows = picksFor(S.orders.filter(o => d.ids.includes(o.id))), left = rows.filter(r => !S.fetched.has(r.k)).length;
  return `<h2>Pick list</h2><p class="dim" style="margin-top:4px">${many(sum(rows.map(r => r.count)), 'part')} for ${many(d.ids.length, 'order')}, shelf by shelf. ${left ? 'Press a line once you have it.' : 'You have everything.'}</p>
    <ul class="picks">${rows.map((r, i) => `${i && placeOf(r) === placeOf(rows[i - 1]) ? '' : `<li class="ph">${esc(placeOf(r)) || 'No place yet'}</li>`}<li><button data-fetched="${esc(r.k)}" aria-pressed="${S.fetched.has(r.k)}"><b class="n">${r.count}</b><span><b>${esc(r.name)}</b><small>${esc([r.options, partOf(r)].filter(Boolean).join(', '))}</small></span>${icon('check')}</button></li>`).join('')}</ul>
    <div class="acts"><button class="btn go" data-packthese="${d.ids}">Start packing</button>${S.far ? '' : '<button class="btn" data-pickprint>Print</button>'}<button class="btn" data-shut>Close</button></div>`;
};
// The weight of every kind of box that has none yet, in one go.
D.weights = d => `${headed('What do these weigh?', 'It’s remembered for everything with the same things in it.', 'h2')}<p class="dim">With the box, in ${inGrams() ? 'grams' : 'ounces'}</p>
  <ul class="links">${d.keys.map((k, i) => { const g = S.orders.filter(o => o.key === k), o = g[0], w = weighs(o).oz; return `<li class="ww"><div><b>${o.lines.map(l => esc(thing(l))).join('<br>')}</b><p class="dim sm">${many(g.filter(x => d.ids.includes(x.id)).length, 'box', 'boxes')}${w ? `, the parts weigh ${weightShown(w)}` : ''}</p></div><input id="k-w${i}" data-key="w${i}" inputmode="decimal" aria-label="Weight" value="${esc(d.typed[`w${i}`] || '')}"></li>`; }).join('')}</ul>
  <div class="acts"><button class="btn go" data-saveweights>Save</button><button class="btn" data-shut>Cancel</button></div>`;

const reboxed = async (f, t) => { const v = await f(); S.picked.clear(); fresh(); await getOrders(); if (typeof v === 'number') S.order = v; if (S.dialog?.kind !== 'joins') S.dialog = null; draw(); if (t) say(t); };
Object.assign(A, {
  joins() { const d = doors(); if (d.length === 1) return A.join(d[0].map(o => o.id).join()); S.dialog = { kind: 'joins' }; draw(); },
  join: ids => reboxed(() => call('box_join', { ids: nums(ids) }), 'They go in one box now.'),
  async joinall() { const d = doors(); for (const g of d) await call('box_join', { ids: g.map(o => o.id) }); S.dialog = null; await reboxed(async () => {}, `${many(d.length, 'buyer')} with one box each.`); },
  boxpart: id => reboxed(() => call('box_part', { id: +id }), 'Each order has its own box again.'),
  split(id) { S.dialog = { kind: 'split', id: +id, take: S.orders.find(o => o.id === +id).lines.map(() => 0) }; draw(); },
  splitby(v) { const [i, n] = v.split(' ').map(Number); S.dialog.take[i] += n; draw(); },
  dosplit: () => { const { id, take } = S.dialog; return reboxed(async () => { await call('box_split', { id, take }); return id; }, 'Two boxes now, each with its own label.'); },
  unsplit: id => reboxed(() => call('box_unsplit', { id: +id }), 'Back in one box.'),
  async tag(t) { const list = chosen(), on = !list.every(o => o.tags?.includes(t)); await call('order_tag', { ids: list.map(o => o.id), tag: t, on }); await again(); },
  newtag() { S.pop = ''; S.dialog = { kind: 'newtag', typed: {}, color: savedList('tags').length % TAGC.length, bad: '' }; draw(); $('#k-name').focus(); },
  tagcolor(i) { S.dialog.color = +i; draw(); },
  async savetag() {
    const d = S.dialog, name = (d.typed.name || '').trim(); if (!name) { d.bad = 'Give it a name.'; return draw(); }
    await setting('tags', JSON.stringify([...savedList('tags').filter(t => t[0] !== name), [name, d.color]]));
    const list = chosen(); if (list.length) await call('order_tag', { ids: list.map(o => o.id), tag: name, on: true });
    S.dialog = null; await again();
  },
  async taggone(t) { await call('tag_gone', { tag: t }); if (S.tag === t) S.tag = ''; await setting('tags', JSON.stringify(savedList('tags').filter(x => x[0] !== t))); await again(); },
  saveview() { S.dialog = { kind: 'saveview', typed: {} }; draw(); $('#k-name').focus(); },
  async dosave() { const name = (S.dialog.typed.name || '').trim(); if (!name) return $('#k-name').focus(); const is = JSON.parse(viewNow()); S.dialog = null; await setting('views', JSON.stringify([...savedList('views').filter(v => v.name !== name), { name, is }])); draw(); },
  saved(i) { const v = savedList('views')[i], on = viewIs(v) === viewNow(); VIEWKEYS.forEach((k, n) => { S[k] = on && k !== 'tab' ? '' : v.is[n] || ''; }); S.picked.clear(); S.order = 0; fresh(); draw(); },
  async unsave(i) { await setting('views', JSON.stringify(savedList('views').filter((_, n) => n !== +i))); draw(); },
  picks(ids) { S.dialog = { kind: 'picks', ids: ids ? nums(ids) : seen().map(o => o.id) }; S.fetched = new Set(); draw(); },
  fetched(k) { S.fetched.delete(k) || S.fetched.add(k); draw(); },
  async pickprint() { await call('pick_print', { ids: S.dialog.ids }); say('Printing.'); },
  weights(ids) { const list = S.orders.filter(o => nums(ids).includes(o.id) && !o.parcel); S.dialog = { kind: 'weights', ids: list.map(o => o.id), keys: [...new Set(list.map(o => o.key))].slice(0, 40), typed: {} }; draw(); $('#k-w0')?.focus(); },
  async saveweights() {
    const d = S.dialog; let n = 0;
    for (const [i, key] of d.keys.entries()) { const oz = weightTyped(d.typed[`w${i}`] || ''); if (!(oz > 0)) continue; await call('parcel', { key, parcel: { ...usual(S.orders.find(o => o.key === key)), ounces: oz } }); n++; }
    S.dialog = null; fresh(); await again(); say(n ? `${many(n, 'weight')} saved.` : 'Nothing was filled in.');
  },
});
