'use strict';
// Parts up for sale: putting one up, changing it, many at once, or all by themselves. front.rs does the work.
Object.assign(S, { fronts: [], frontAuto: [], frontWoes: [] });
const ABLE = ['ebay', 'shopify', 'wix', 'woo', 'squarespace'];
const seeFronts = async () => { if (!S.far) { const x = await invoke('fronts'); Object.assign(S, { fronts: x.list, frontAuto: x.auto, frontWoes: x.woes }); } };
const shopSites = () => S.far || mockup() ? [] : S.stores.filter(s => s.linked && ABLE.includes(s.id));
const siteName = id => id === 'woo' ? 'your website' : STORE[id];
const frontOf = (item, store) => S.fronts.find(f => f.item === item && f.store === store);
// A photo from somebody else's listing isn't ours to put on a website. One that was added here is.
const ownPhoto = i => has(i) && i.photo[0] !== 'w';
// What stands there at first: only what is known about the part.
const frontName = i => [i.brand, i.name, i.partNo].filter((w, n, all) => w && !all.some((o, m) => m !== n && o && o.toLowerCase().includes(w.toLowerCase()) && (o.length > w.length || m < n))).join(' ');
const frontWords = i => {
  const of = (label, v) => v ? `${label}: ${v}` : '', state = CONDITIONS.find(c => c[0] === i.condition)?.[1];
  return [[of('Part number', i.partNo), of('Brand', i.brand), of('Condition', state)], [of('Also known as', listOf(i.alt).join(', ')), of('Takes the place of', listOf(i.replaces).join(', '))], [of('Fits these models', listOf(i.fits).join(', '))]].map(p => p.filter(Boolean).join('\n')).filter(Boolean).join('\n\n');
};
const frontPart = o => {
  const l = shopSites(); if (!l.length || o.sample) return '';
  return `<div class="fronts"><h3>For sale online</h3>${l.map(s => {
    const f = frontOf(o.id, s.id), there = !f && (countsOf(s.id)?.list || []).find(x => x.item === o.id), woe = S.frontWoes.find(w => w[0] === o.id && w[1] === s.id);
    if (there) return `<div class="split"><b class="at grow">${logo(s.id)}${esc(STORE[s.id])}, ${there.there == null ? 'listed' : `${there.there.toLocaleString()} for sale`}</b></div>`;
    return f ? `<div class="split"><div class="grow"><b class="at">${logo(s.id)}${esc(STORE[s.id])}, ${f.away ? 'sold out' : f.live ? money(f.price) : 'hidden'}</b>${f.note ? `<small class="bad">${esc(f.note)}</small>` : ''}</div>${f.url && f.live && !f.away ? `<button class="btn" data-frontopen="${o.id} ${s.id}">Open</button>` : ''}<button class="btn" data-front="${o.id} ${s.id}">Change</button></div>`
      : `<button class="btn wide" data-front="${o.id} ${s.id}">${logo(s.id)}Put it on ${esc(siteName(s.id))}</button>${woe && S.frontAuto.includes(s.id) ? `<small class="bad">${esc(woe[2])}</small>` : ''}`;
  }).join('')}</div>`;
};
D.front = d => {
  const i = find(d.item), f = frontOf(d.item, d.store), t = d.typed, name = esc(siteName(d.store)), bay = d.store === 'ebay';
  return `<h2>${f ? `Change it on ${name}` : `Put it on ${name}`}</h2><p class="dim" style="margin-top:4px">${f ? 'Buyers see the change right away.' : `Nothing is on ${name} until you press the button.`}</p>
  <div class="mailbox"><label>Name<input id="front-name" data-key="name" maxlength="200" value="${esc(t.name)}" autocomplete="off"></label>${bay && t.name.length > 80 ? '<p class="dim sm">eBay shows the first 80 letters.</p>' : ''}
  <label>Price in dollars<input id="front-price" data-key="price" inputmode="decimal" value="${esc(t.price)}" placeholder="0.00" autocomplete="off"></label>${bay ? bayPart(d) : ''}
  <label>Description<textarea id="front-words" data-key="words" rows="6">${esc(t.words)}</textarea></label></div>
  <div class="setrows in" style="margin-top:12px"><div class="setrow switch"><div><label for="front-photo">Send the photo along</label><small>${!has(i) ? 'This part has no photo yet. Add one to it first.' : ownPhoto(i) ? 'The one you added.' : 'This one was found in somebody else’s listing. Use it only if you may, or take your own.'}</small></div><div class="ctl"><input type="checkbox" id="front-photo" data-frontset="photo"${t.photo ? ' checked' : ''}${has(i) ? '' : ' disabled'}></div></div>
  ${bay ? '' : `<div class="setrow switch"><div><label for="front-live">Buyers can see it</label><small>Switch it off to keep it hidden on the site.</small></div><div class="ctl"><input type="checkbox" id="front-live" data-frontset="live"${t.live ? ' checked' : ''}></div></div>`}</div>
  ${f ? '' : `<p class="dim sm" style="margin-top:10px">It starts with what you have now: ${i.count.toLocaleString()} on the shelf, less what is sold and not shipped yet. Stock counts, under Stores, keep it right afterwards.</p>`}
  ${d.fee ? `<p class="warn" style="margin-top:12px">eBay charges ${money(d.fee)} to list this one. Press the button again if that’s fine.</p>` : ''}${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}
  <div class="acts"><button class="btn go" data-frontgo${d.busy ? ' disabled' : ''}>${d.busy ? 'Sending…' : f ? 'Save' : d.fee ? `List it for ${money(d.fee)}` : `Put it on ${name}`}</button><button class="btn" data-shut>Cancel</button>${f ? `<button class="btn" data-frontforget>It isn’t there any more</button>` : ''}</div>`;
};
// What eBay asks besides. It names the kinds of things that fit, and says what it has to know about them.
const askBay = async d => {
  try { const a = await invoke('front_ask', { item: d.item, name: d.typed.name, category: d.more.category || '' }); if (S.dialog !== d) return; d.asked = a; d.more.category ||= a.kinds[0]?.[0] || ''; } catch (e) { if (S.dialog !== d) return; d.asked = { kinds: [], wants: [] }; d.bad = String(e); }
  draw();
};
const bayPart = d => {
  const a = d.asked, m = d.more, state = `<label>Condition<select id="front-state" data-frontmore="condition"><option value="">Pick one</option>${CONDITIONS.map(([v, t]) => `<option value="${v}"${v === m.condition ? ' selected' : ''}>${t}</option>`).join('')}</select></label>`;
  if (!a) return `${state}<p class="dim">Asking eBay what kind of thing it is…</p>`;
  const kinds = m.category && !a.kinds.some(k => k[0] === m.category) ? [[m.category, `Number ${m.category}, as you had it`], ...a.kinds] : a.kinds;
  return `${state}<label>Kind of thing<select id="front-kind" data-frontmore="category">${kinds.length ? '' : '<option value="">eBay knows none for this name</option>'}${kinds.map(([v, t]) => `<option value="${esc(v)}"${v === m.category ? ' selected' : ''}>${esc(t)}</option>`).join('')}</select></label>
  ${a.wants.map(([q, own, list], n) => `<label>${esc(q)}<input id="front-a${n}" data-frontanswer="${esc(q)}" list="front-l${n}" maxlength="65" value="${esc(m.answers[q] ?? own)}" autocomplete="off">${list.length ? `<datalist id="front-l${n}">${list.map(x => `<option value="${esc(x)}">`).join('')}</datalist>` : ''}</label>`).join('')}`;
};
const autoPart = store => {
  const on = S.frontAuto.includes(store), counts = countsOf(store)?.on, woes = S.frontWoes.filter(w => w[1] === store);
  return `<div class="setrows in" style="margin-top:12px"><div class="setrow switch"><div><label for="front-auto">New parts go up by themselves</label><small>As soon as one has a count, a price and a photo of your own${store === 'ebay' ? ', and eBay takes no fee for it' : ''}. It hides when it’s sold out, and comes back when you have more.${counts ? '' : ' Switch on Stock counts for this store first.'}</small></div><div class="ctl"><input type="checkbox" id="front-auto" data-frontauto="${store}"${on ? ' checked' : ''}${counts ? '' : ' disabled'}></div></div></div>${on && woes.length ? `<details class="sm" style="margin-top:8px"><summary>${many(woes.length, 'part')} couldn’t go up</summary><ul class="counts">${woes.slice(0, 50).map(w => `<li><div><b>${esc(find(w[0])?.name || '')}</b><small class="bad">${esc(w[2])}</small></div></li>`).join('')}</ul></details>` : ''}`;
};
// Many at once. Only parts with a price can go, and only those that aren't there yet.
const absent = store => { const there = new Set([...S.fronts.filter(f => f.store === store).map(f => f.item), ...(countsOf(store)?.list || []).map(l => l.item)]); return inOrder(S.items.filter(i => !i.sample && !i.deleted && !there.has(i.id))); };
D.frontmany = d => {
  const l = absent(d.store), ready = l.filter(i => dollars(i.price)), name = esc(siteName(d.store)), n = d.picked.size;
  if (d.run) return `<h2>Putting parts on ${name}</h2><p style="margin-top:10px" role="status">${d.run.done} of ${d.run.all}</p><div class="bar" style="margin-top:8px"><i style="width:${100 * d.run.done / d.run.all}%"></i></div>${d.run.bad.length ? `<ul class="counts">${d.run.bad.map(([i, w]) => `<li><div><b>${esc(find(i)?.name || '')}</b><small class="bad">${esc(w)}</small></div></li>`).join('')}</ul>` : ''}<div class="acts">${d.run.over ? '<button class="btn go" data-shut>Done</button>' : '<button class="btn" data-frontstop>Stop</button>'}</div>`;
  return `<h2>Put parts on ${name}</h2><p class="dim" style="margin-top:4px">Each one gets its name, numbers, price and count. Your own photos go along. Photos that were found in other listings don’t.</p>
  ${autoPart(d.store)}${!l.length ? '<p class="empty">Every part is there already.</p>' : `<div class="split" style="margin-top:12px"><span class="grow dim">${ready.length < l.length ? `${many(l.length - ready.length, 'part')} without a price can’t go yet.` : ''}</span><button class="btn" data-frontall>${n === ready.length && n ? 'Pick none' : 'Pick all'}</button></div>
  <ul class="counts fpick">${l.slice(0, 300).map(i => { const p = dollars(i.price); return `<li><label><input type="checkbox" data-frontpick="${i.id}"${d.picked.has(i.id) ? ' checked' : ''}${p ? '' : ' disabled'}><span><b>${esc(i.name)}</b><small>${esc([i.partNo, `${i.count.toLocaleString()} here`].filter(Boolean).join(', '))}</small></span></label><b>${p ? money(p) : '<span class="dim">No price</span>'}</b></li>`; }).join('')}</ul>${l.length > 300 ? `<p class="dim sm">These are the first 300. The others follow when these are up.</p>` : ''}`}
  <div class="acts">${l.length ? `<button class="btn go" data-frontmanygo${n ? '' : ' disabled'}>${n ? `Put ${many(n, 'part')} on ${name}` : 'Pick some first'}</button>` : ''}<button class="btn" data-shut>${l.length ? 'Cancel' : 'Close'}</button></div>`;
};
const frontNew = (i, store) => ({ item: i.id, store, name: frontName(i), words: frontWords(i), price: dollars(i.price) || 0, live: true, photo: ownPhoto(i), more: { category: i.category, condition: i.condition, answers: {} } });
Object.assign(A, {
  front(v) {
    const [id, store] = v.split(' '), i = find(+id), f = frontOf(+id, store), n = f || frontNew(i, store);
    S.dialog = { kind: 'front', item: +id, store, bad: '', busy: false, typed: { name: n.name, words: n.words, price: n.price ? (n.price / 100).toFixed(2) : '', live: n.live, photo: ownPhoto(i) }, more: structuredClone(n.more), asked: null, fee: 0 }; draw(); $('#front-name').focus();
    if (store === 'ebay') askBay(S.dialog);
  },
  async frontgo() {
    const d = S.dialog, t = d.typed, price = dollars(t.price); if (d.busy) return;
    if (!price) { d.bad = 'It needs a price.'; return draw(); }
    d.busy = true; d.bad = ''; draw();
    try {
      const f = await invoke('front_put', { front: { item: d.item, store: d.store, name: t.name, words: t.words, price, live: t.live, photo: t.photo, more: d.more, fee: d.fee } });
      if (!f.ext) { d.fee = f.fee; d.busy = false; return draw(); }
      await seeFronts(); if (S.dialog === d) S.dialog = null; draw(); say(f.note || (f.live ? `It’s on ${siteName(d.store)}.` : 'Saved. Buyers don’t see it yet.'));
    } catch (e) { d.bad = String(e); d.busy = false; draw(); }
  },
  async frontforget() { const d = S.dialog; await call('front_forget', { item: d.item, store: d.store }); await seeFronts(); S.dialog = null; draw(); },
  frontopen(v) { const [id, store] = v.split(' '); invoke('front_open', { item: +id, store }); },
  async frontmany(store) { S.dialog = { kind: 'frontmany', store, picked: new Set(), run: null }; await seeFronts(); draw(); },
  async frontauto(store) {
    const on = !S.frontAuto.includes(store);
    await call('front_auto', { store, on }); await seeFronts(); draw(); say(on ? `New parts go up on ${siteName(store)} by themselves now.` : 'Parts wait for you again.');
  },
  frontall() { const d = S.dialog, l = absent(d.store).slice(0, 300).filter(i => dollars(i.price)); d.picked = d.picked.size === l.length ? new Set() : new Set(l.map(i => i.id)); draw(); },
  frontstop() { S.dialog.run.stop = true; },
  async frontmanygo() {
    const d = S.dialog, ids = [...d.picked]; d.run = { done: 0, all: ids.length, bad: [], over: false, stop: false }; draw();
    for (const id of ids) {
      if (d.run.stop) break;
      const i = find(id); if (i) try { const f = await invoke('front_put', { front: frontNew(i, d.store) }); if (f.note || !f.ext) d.run.bad.push([id, f.note || `eBay charges ${money(f.fee)} for this one. Put it up from its own page if that’s fine.`]); } catch (e) { d.run.bad.push([id, String(e)]); if (d.run.bad.length >= 5 && d.run.bad.length > d.run.done / 2) d.run.stop = true; }
      d.run.done++; if (S.dialog === d) draw();
    }
    d.run.over = true; await seeFronts(); draw(); if (S.dialog !== d) say(`${many(d.run.done - d.run.bad.length, 'part')} went up on ${siteName(d.store)}.`);
  },
});
document.addEventListener('change', guard(async e => {
  const t = e.target.dataset, d = S.dialog; if (!t || !d) return;
  if (t.frontauto) return A.frontauto(t.frontauto).catch(x => { draw(); throw x; });
  if (t.frontset) d.typed[t.frontset] = e.target.checked;
  if (t.frontmore) { d.more[t.frontmore] = e.target.value; d.fee = 0; if (t.frontmore === 'category') askBay(d); }
  if (t.frontanswer) { d.more.answers[t.frontanswer] = e.target.value.trim(); d.fee = 0; }
  if (t.frontpick) { if (e.target.checked) d.picked.add(+t.frontpick); else d.picked.delete(+t.frontpick); draw(); }
}));
listen('fronts', async () => { await seeFronts(); });
