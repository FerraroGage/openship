'use strict';
// The customs form for a box that goes abroad. customs.rs says what is missing, and remembers each part for the next one.
const LANDS = 'US CN MX CA DE IT KR JP TW TH VN MY IN PL TR HU CZ SK SI RO ES FR GB SE AT CH PT BR ID PH SG HK'.split(' ');
const landName = c => { try { return new Intl.DisplayNames(['en'], { type: 'region' }).of(c) || c; } catch { return c; } };
// Parts of the usual appliances. The first six digits are the same in every country.
const TARIFFS = [['841899', 'Part of a fridge or freezer'], ['845090', 'Part of a washer'], ['845190', 'Part of a dryer'], ['842290', 'Part of a dishwasher'], ['851690', 'Part of an electric oven, range or microwave'], ['732190', 'Part of a gas range'], ['841370', 'Water pump'], ['841391', 'Part of a pump'], ['842199', 'Filter, or part of one'], ['841590', 'Part of an air conditioner'], ['850870', 'Part of a vacuum']];
const IN_BOX = [['MERCHANDISE', 'Something they bought'], ['RETURN_MERCHANDISE', 'A return or a repair'], ['SAMPLE', 'A sample'], ['GIFT', 'A gift']];
const goesTo = o => { const c = (o.to.country || 'US').trim(); return c === 'US' || /^usa$/i.test(c) ? `${o.to.city ? `${o.to.city}, ` : ''}${o.to.state}` : c.length === 2 ? landName(c.toUpperCase()) : c; };
const tariffShown = h => h.length > 4 ? `${h.slice(0, 4)}.${h.slice(4, 6)}${h.length > 6 ? `.${h.slice(6)}` : ''}` : h;

// In the panel of an order.
const customsPart = list => list.filter(o => o.customs && o.store !== 'sample').map(o => o.customs === 'need'
  ? `<div class="dup"><b>${list.length > 1 ? `${esc(o.no)} goes` : 'This goes'} to ${esc(goesTo(o))}, so it needs a customs form.</b><div class="acts" style="margin-top:8px">${S.far ? '<p class="dim sm">Fill it in on the PC.</p>' : `<button class="btn go" data-customs="${o.id}">Fill it in</button>`}</div></div>`
  : `<p class="sm" style="margin-bottom:10px">${list.length > 1 ? `${esc(o.no)}: the` : 'The'} customs form for ${esc(goesTo(o))} is filled in.${S.far ? '' : ` <button class="link" data-customs="${o.id}">Look at it</button>`}</p>`).join('');

const customsPick = (id, all, on, more = '') => `<select id="${id}" data-cus="${id.slice(3)}"${more}>${all.map(([k, t]) => `<option value="${k}"${k === on ? ' selected' : ''}>${esc(t)}</option>`).join('')}</select>`;
D.customs = d => {
  const f = d.form, o = S.orders.find(x => x.id === d.id);
  if (!f) return `<h2>Customs form</h2>${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : '<p class="dim" style="margin-top:4px">One moment…</p>'}<div class="acts"><button class="btn" data-shut>Close</button></div>`;
  const good = (g, i) => `<fieldset class="cusg"><legend class="text">${g.count > 1 ? `${g.count} × ` : ''}${esc(g.name)}</legend>
    <div class="f"><label for="cu-words-${i}">What it is, in plain words</label><input id="cu-words-${i}" data-cus="words-${i}" maxlength="100" placeholder="Water pump for a washing machine, plastic and metal" value="${esc(g.words)}" autocomplete="off"></div>
    <div class="cusr"><div><label for="cu-origin-${i}">Made in</label>${customsPick(`cu-origin-${i}`, [['', 'Pick a country'], ...LANDS.map(c => [c, landName(c)]), ...(g.origin && !LANDS.includes(g.origin) ? [[g.origin, landName(g.origin)]] : [])], g.origin)}</div>
    <div><label for="cu-price-${i}">Worth, each</label><input id="cu-price-${i}" data-cus="price-${i}" inputmode="decimal" value="${esc(g.typed ?? (g.price / 100).toFixed(2))}" autocomplete="off"></div></div>
    <div class="cusr"><div><label for="cu-pick-${i}">Tariff code for</label>${customsPick(`cu-pick-${i}`, [['', 'Another code'], ...TARIFFS], TARIFFS.some(t => t[0] === g.hs) ? g.hs : '')}</div>
    <div><label for="cu-hs-${i}">Tariff code</label><input id="cu-hs-${i}" data-cus="hs-${i}" inputmode="numeric" maxlength="14" placeholder="8450.90" value="${esc(g.dots ?? tariffShown(g.hs))}" autocomplete="off"></div></div></fieldset>`;
  return `<h2>Customs form for ${esc(o.no)}</h2><p class="dim" style="margin-top:4px">To ${esc(goesTo(o))}. What you fill in for a part is there again the next time.</p>
    ${f.goods.map(good).join('')}
    <div class="cusr"><div><label for="cu-kind">In the box</label>${customsPick('cu-kind', IN_BOX, f.kind)}</div><div><label for="cu-back">If it can’t be delivered</label>${customsPick('cu-back', [['RETURN', 'Send it back to me'], ['ABANDON', 'Throw it away']], f.back)}</div></div>
    <div class="cusr"><div><label for="cu-pays">Duties are paid by</label>${customsPick('cu-pays', [['DDU', 'The buyer'], ['DDP', 'Me (not with USPS)']], f.pays)}</div>${o.to.phone ? '' : `<div><label for="cu-phone">The buyer’s phone</label><input id="cu-phone" data-cus="phone" inputmode="tel" maxlength="30" value="${esc(f.phone)}" autocomplete="off"></div>`}</div>
    <div class="cusr"><div><label for="cu-tax">Tax number (IOSS or VAT), if there is one</label><input id="cu-tax" data-cus="tax" maxlength="30" value="${esc(f.tax)}" autocomplete="off"></div><div><label for="cu-who">Your name</label><input id="cu-who" data-cus="who" maxlength="60" value="${esc(f.who)}" autocomplete="off"></div></div>
    <p class="ck" style="margin-top:14px"><input type="checkbox" id="cu-yes" data-cus="yes"${f.yes ? ' checked' : ''}><label for="cu-yes">All of this is true, and nothing in the box is dangerous or not allowed in the mail.</label></p>
    <p class="dim sm" style="margin-top:10px">Not sure about a code? Look it up at hts.usitc.gov. The label comes as a PDF that opens by itself: print every page, and put the extra ones in a pouch on the box.</p>
    ${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}<div class="acts"><button class="btn go" data-customskeep${d.busy ? ' disabled' : ''}>${d.busy ? 'One moment…' : 'Save the form'}</button><button class="btn" data-shut>Cancel</button></div>`;
};
Object.assign(A, {
  async customs(id) {
    const d = S.dialog = { kind: 'customs', id: +id, form: null, bad: '' }; draw();
    try { d.form = await invoke('customs_start', { id: +id }); } catch (e) { d.bad = String(e); }
    if (S.dialog === d) draw();
  },
  customskeep: () => inWindow(async d => {
    const goods = d.form.goods.map(({ typed, dots, ...g }) => ({ ...g, hs: g.hs.replace(/\D/g, ''), price: Math.max(0, Math.round(+g.price) || 0) }));
    await invoke('customs_keep', { id: d.id, form: { ...d.form, goods } });
    S.dialog = null; fresh(); await getOrders(); say('The customs form is ready.');
  }),
});
const customsTyped = e => {
  const k = e.target.dataset.cus, d = S.dialog;
  if (!k || d?.kind !== 'customs' || !d.form) return;
  const [what, i] = k.split('-'), f = d.form, g = i === undefined ? null : f.goods[+i], v = e.target.value;
  if (what === 'yes') { f.yes = e.target.checked; return; }
  if (!g) f[what] = v;
  else if (what === 'price') { g.typed = v; g.price = Math.round(parseFloat(v.replace(/[^\d.]/g, '')) * 100) || 0; }
  else if (what === 'hs') { g.dots = v; g.hs = v.replace(/\D/g, ''); }
  else if (what === 'pick') { if (v && e.type === 'change') { g.hs = v; delete g.dots; } }
  else g[what] = v;
  // What was signed was something else.
  if (f.yes) { f.yes = false; const c = $('#cu-yes'); if (c) c.checked = false; }
  if (e.type === 'change' && what === 'pick') draw();
};
document.addEventListener('input', customsTyped);
document.addEventListener('change', customsTyped);
