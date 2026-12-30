'use strict';
// How the group on the table looks while packing. Every look has the same things in it: what goes in, the box, the weight
// and the buttons. Pack.js has the page around it, and cartons.js the box.
const LOOKS_ = [
  ['', 'Standard', 'A bit of everything'],
  ['big', 'Big', 'Read it from across the room'],
  ['photo', 'Photo', 'The picture first'],
  ['steps', 'Steps', 'Get, box, weigh, label'],
  ['check', 'Checklist', 'Tick off every part'],
  ['slip', 'Slip', 'Like the paper in the box'],
  ['who', 'Buyers', 'Everyone the group goes to'],
  ['small', 'Small', 'The most on one screen'],
];
const lookNow = () => LOOKS_.some(l => l[0] === pref('packLook')) ? pref('packLook') : '';
const FRAME_ = '<rect class="k" x="4" y="6" width="112" height="64" rx="5"/>';
// A small drawing of each look, with the box in color.
const LOOKART = {
  '': '<rect x="10" y="13" width="40" height="6" rx="2"/><rect class="b" x="82" y="11" width="28" height="13" rx="2"/><rect x="10" y="30" width="8" height="12" rx="1"/><rect class="s" x="22" y="28" width="16" height="16" rx="2"/><rect x="43" y="32" width="44" height="7" rx="2"/><rect class="s" x="10" y="50" width="50" height="4" rx="2"/><rect x="10" y="58" width="100" height="7" rx="2"/>',
  big: '<rect x="12" y="13" width="17" height="36" rx="2"/><rect x="36" y="15" width="70" height="14" rx="2"/><rect class="b" x="36" y="35" width="50" height="14" rx="2"/><rect x="10" y="57" width="100" height="8" rx="2"/>',
  photo: '<rect class="s" x="10" y="12" width="48" height="41" rx="3"/><rect x="64" y="14" width="42" height="8" rx="2"/><rect class="s" x="64" y="26" width="30" height="4" rx="2"/><rect class="b" x="64" y="37" width="36" height="14" rx="2"/><rect x="10" y="58" width="100" height="7" rx="2"/>',
  steps: '<rect class="s" x="10" y="13" width="22" height="39" rx="3"/><rect class="b" x="36" y="13" width="22" height="39" rx="3"/><rect class="s" x="62" y="13" width="22" height="39" rx="3"/><rect class="s" x="88" y="13" width="22" height="39" rx="3"/><rect x="10" y="58" width="100" height="7" rx="2"/>',
  check: '<rect class="b" x="10" y="12" width="100" height="8" rx="2"/>' + [26, 37, 48].map(y => `<rect class="o" x="11" y="${y}" width="7" height="7" rx="1.5"/><rect x="24" y="${y + 1}" width="50" height="5" rx="2"/><rect class="s" x="86" y="${y + 1}" width="24" height="5" rx="2"/>`).join('') + '<rect x="10" y="59" width="100" height="6" rx="2"/>',
  slip: '<rect x="10" y="13" width="32" height="4" rx="2"/><rect class="s" x="10" y="20" width="26" height="4" rx="2"/><rect class="b" x="80" y="12" width="30" height="13" rx="2"/><path d="M10 31h100M10 41h100M10 51h100"/><rect x="10" y="34" width="60" height="4" rx="2"/><rect x="10" y="44" width="46" height="4" rx="2"/><rect x="10" y="58" width="100" height="7" rx="2"/>',
  who: '<rect x="10" y="13" width="36" height="10" rx="2"/><rect class="b" x="10" y="29" width="36" height="14" rx="2"/>' + [13, 24, 35, 46].map(y => `<rect class="s" x="54" y="${y}" width="56" height="7" rx="2"/>`).join('') + '<rect x="10" y="58" width="100" height="7" rx="2"/>',
  small: '<rect x="10" y="12" width="26" height="4" rx="2"/><rect class="b" x="86" y="11" width="24" height="7" rx="2"/>' + [22, 29, 36, 43].map(y => `<rect class="s" x="10" y="${y}" width="100" height="4" rx="2"/>`).join('') + '<rect x="10" y="60" width="100" height="5" rx="2"/>',
  board: [10, 45, 80].map((x, n) => `<rect class="s" x="${x}" y="30" width="30" height="${[36, 24, 15][n]}" rx="3"/>`).join('') + '<rect x="10" y="12" width="66" height="11" rx="2"/><rect class="b" x="82" y="12" width="28" height="11" rx="2"/>',
};
const lookArt = k => `<svg class="lookart" viewBox="0 0 120 76" aria-hidden="true">${FRAME_}${LOOKART[k]}</svg>`;

// The same for the list: where it stands and how it is sorted.
const listArt = (l, s, b = []) => `<svg class="lookart" viewBox="0 0 120 76" aria-hidden="true">${FRAME_}${[['s', l], ['b', b], ['', s]].map(([c, a]) => a.map(([x, y, w, h]) => `<rect${c ? ` class="${c}"` : ''} x="${x}" y="${y}" width="${w}" height="${h}" rx="2"/>`).join('')).join('')}</svg>`;
const LISTS = [['', 'On the right', listArt([[10, 12, 66, 52]], [], [12, 22, 32, 42, 52].map(y => [83, y, 27, 6]))], ['left', 'On the left', listArt([[44, 12, 66, 52]], [], [12, 22, 32, 42, 52].map(y => [10, y, 27, 6]))], ['none', 'Hidden', listArt([[10, 12, 100, 52]], [])]];
const LISTSORTS = [['', 'Printed or not', listArt([20, 29, 48, 57].map(y => [10, y, 100, 5]), [], [[10, 12, 34, 5], [10, 40, 24, 5]])], ['one', 'One list', listArt([12, 21, 30, 39, 48, 57].map(y => [10, y, 100, 5]), [])]];

// The box, as a button that changes it.
const boxTag = (s, big = '') => {
  const c = s.carton;
  if (!hasBox(c)) return `<button class="boxis ${big}" data-boxfor="${esc(s.key)}"><span><b>Pick a box</b></span></button>`;
  return `<button class="boxis ${big}${c.why === 'big' ? ' none' : ''}" data-boxfor="${esc(s.key)}" title="Use another box">${boxArt(c)}<span><small>${esc(c.name || 'Box')}</small><b>${boxSides(c)}</b><small>${boxWhy(c)}</small></span></button>`;
};
D.carton = d => {
  const s = S.pack?.run?.stops.find(x => x.key === d.key), o = S.orders.find(o => o.key === d.key), now = s?.carton || o?.carton || {}, same = b => ['long', 'wide', 'high'].every(k => Math.abs(b[k] - now[k]) < .01), list = savedBoxes(), use = { name: 'Usual box', long: +pref('boxLong'), wide: +pref('boxWide'), high: +pref('boxHigh') };
  const all = list.some(b => ['long', 'wide', 'high'].every(k => +b[k] === use[k])) ? list : [...list, use];
  return `<h2>Which box?</h2><p class="dim" style="margin-top:4px">It’s remembered for everything with the same things in it.</p>
    <div class="boxpicks">${all.map((b, i) => `<button data-boxuse="${i}" aria-pressed="${same(b)}">${boxArt(b)}<span><b>${esc(b.name)}</b><small>${boxSides(b)}</small></span></button>`).join('')}</div>
    <h3 style="margin-top:16px">Another size</h3><div class="sizes" style="margin-top:8px">${[['long', 'Length'], ['wide', 'Width'], ['high', 'Height']].map(([k, t]) => `<div><label for="k-${k}">${t}, ${inCm() ? 'cm' : 'in'}</label><input id="k-${k}" data-key="${k}" inputmode="decimal" placeholder="${now[k] ? sizeBox(now[k]) : ''}" value="${esc(d.typed[k] || '')}"></div>`).join('')}</div>
    ${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}<div class="acts"><button class="btn go" data-boxtyped>Use this size</button><button class="btn" data-boxfree>Let the app pick</button>${S.far ? '' : '<button class="btn" data-boxes>Your boxes</button>'}<button class="btn" data-shut>Cancel</button></div>`;
};
const useBox = async b => {
  const key = S.dialog.key;
  await call('carton', { key, long: +b.long, wide: +b.wide, high: +b.high });
  S.dialog = null; fresh(); await getOrders(); draw();
};

// What is on the page for a group, whatever it looks like.
// `under` is what was written about it. For a kit that stands under the last of its parts.
const unders = html => html ? `<div class="unders">${html}</div>` : '';
const inKit = t => (t.inside || []).map(p => (careOf(p) ? careBar(`${p.name}: ${careOf(p)}`) : '') + fitLink(p.item, p.name)).join('');
// For looks with little room under a part: all of it above, by part when there are several.
const undersUp = s => unders(s.things.map((t, k) => { const u = inKit(t) + underThing(s, k); return u && s.things.length > 1 ? `<strong class="uname">${esc(t.name)}</strong>${u}` : u; }).join(''));
const theseThings = s => s.things.flatMap((t, k) => t.inside?.length ? t.inside.map((p, n) => ({ under: unders(careBar(careOf(p)) + fitLink(p.item) + (n === t.inside.length - 1 ? underThing(s, k) : '')), id: `${k}.${n}`, k, count: p.count * t.count, name: p.name, no: p.partNo, place: p.place, kit: t.name })) : [{ under: unders(underThing(s, k)), id: `${k}`, k, count: t.count, name: t.name, no: t.partNo || itemOf(s, t)?.partNo || t.sku, place: t.place, options: t.options }]);
const weighRow = s => `<div class="split wrow"><label for="w">Weight</label><input id="w" data-weigh="${esc(s.key)}" inputmode="decimal" value="${weightBox(s.parcel?.ounces)}"><span class="dim">${inGrams() ? 'grams' : 'ounces'}${s.parcel ? '' : ` for each box${partsWeigh(s)}`}</span></div>${scaleSpot()}`;
const whoRow = s => onPage('packWho') ? `<div class="boxes sm">${s.boxes.slice(0, 8).map(b => `<span class="at">${logo(shopOfBox(b))}<span>${esc(b.no)} <span class="dim">${esc(b.name)}</span></span></span>`).join('')}${s.boxes.length > 8 ? `<span class="dim">and ${s.boxes.length - 8} more</span>` : ''}</div>` : '';
const whereLine = (r, s) => `<div class="where"><span>Group ${r.at + 1} of ${r.stops.length}</span><span>${r.mode === 'paused' ? 'Paused' : LABELS[s.labels]}${r.quote?.service ? `, ${esc(r.quote.service)}` : ''}</span></div>`;
const inBoxes = s => s.boxes.length > 1 ? `<p class="each">In each of ${s.boxes.length} boxes</p>` : '';
const placeTag = p => p ? `<span class="p">${esc(p)}</span>` : '';
const SEE = {
  '': (r, s) => `<div class="titled"><h2 class="x">${title(s)}</h2>${boxTag(s)}</div>${scanLine(s)}${things(s)}${serialPack(s)}${weighRow(s)}${whoRow(s)}`,
  big: (r, s) => `${scanLine(s)}${inBoxes(s)}<ul class="hugely${s.things.length > 2 ? ' many' : ''}">${theseThings(s).map(t => `<li><b class="n${scanOf(s).right.has(t.id) ? ' ok' : ''}">${t.count}</b><div><strong class="text" style="--n:${Math.max(8, t.no ? partLen(t.no) : t.name.length)}">${t.no ? partText(t.no) : esc(t.name)}</strong>${t.no ? `<span>${esc(t.name)}</span>` : ''}${t.options ? `<span>${esc(t.options)}</span>` : ''}</div>${placeTag(t.place)}${t.under}</li>`).join('')}</ul><div class="boxrow">${boxTag(s, 'wide')}<div>${weighRow(s)}</div></div>${serialPack(s)}`,
  photo: (r, s) => { const one = s.things.length === 1, cap = (t, k) => { const no = t.partNo || itemOf(s, t)?.partNo || t.sku; return `<figcaption><b class="n${isRight(s, k) ? ' ok' : ''}">${t.count}</b><div>${no ? `<strong class="text">${partText(no)}</strong>` : ''}<span>${esc(t.name)}</span>${t.options ? `<span>${esc(t.options)}</span>` : ''}${t.inside?.length ? `<span class="dim">${t.inside.map(p => `${p.count * t.count} × ${esc(p.partNo || p.name)}`).join(', ')}</span>` : ''}${placeTag(t.place)}</div></figcaption>${one ? '' : unders(inKit(t) + underThing(s, k))}`; };
    return one ? `${scanLine(s)}${undersUp(s)}<div class="shot1">${thingPic(s, 0, 'xl')}<div>${inBoxes(s)}${cap(s.things[0], 0)}${boxTag(s)}${weighRow(s)}</div></div>${serialPack(s)}` : `${scanLine(s)}${inBoxes(s)}<div class="shots">${s.things.map((t, k) => `<figure>${thingPic(s, k, 'xl')}${cap(t, k)}</figure>`).join('')}</div><div class="boxrow">${boxTag(s)}<div>${weighRow(s)}</div></div>${serialPack(s)}`; },
  steps: (r, s) => { const got = toScan(s).every(x => scanOf(s).right.has(x.id)), out = ['printed', 'practice'].includes(s.labels), step = (n, t, done, html) => `<li${done ? ' class="done"' : ''}><header><i>${done ? icon('check') : n}</i><h3>${t}</h3></header>${html}</li>`;
    return `<h2 class="x">${title(s)}</h2>${scanLine(s)}${undersUp(s)}<ol class="steps_">${step(1, 'Get', got, `<ul>${theseThings(s).map(t => `<li><b class="n">${t.count}</b><div><strong class="text"${t.no ? ` style="--n:${Math.max(8, partLen(t.no))}"` : ''}>${t.no ? partText(t.no) : esc(t.name)}</strong>${t.no ? `<span>${esc(t.name)}</span>` : ''}${placeTag(t.place)}</div></li>`).join('')}</ul>`)}${step(2, 'Box', false, boxTag(s, 'tall'))}${step(3, 'Weigh', s.parcel?.ounces > 0, weighRow(s))}${step(4, 'Label', out, `<p class="lab_"><b>${s.boxes.length}</b> ${s.boxes.length === 1 ? 'label' : 'labels'}</p><p class="dim">${LABELS[s.labels]}</p>`)}</ol>${serialPack(s)}${whoRow(s)}`; },
  check: (r, s) => { const l = theseThings(s), have = scanOf(s).right, n = l.filter(t => have.has(t.id)).length;
    return `<div class="titled"><h2 class="x">${title(s)}</h2>${boxTag(s)}</div>${scanLine(s)}<p class="each">${n === l.length ? 'Everything is in the box' : `${n} of ${l.length} in the box`}</p><ul class="ticks">${l.map(t => `<li><button data-tick="${t.id}" aria-pressed="${have.has(t.id)}"><i>${have.has(t.id) ? icon('check') : ''}</i><b class="n">${t.count}</b><span><strong>${t.no ? partText(t.no) : esc(t.name)}</strong>${t.no ? `<small>${esc(t.name)}${t.options ? `, ${esc(t.options)}` : ''}</small>` : ''}</span>${placeTag(t.place)}</button>${t.under}</li>`).join('')}</ul>${serialPack(s)}${weighRow(s)}${whoRow(s)}`; },
  slip: (r, s) => { const b = s.boxes[0], o = S.orders.find(o => o.id === b.id), a = o?.to;
    return `<div class="titled slip_"><div><h2>${title(s)}</h2>${s.boxes.length === 1 && a ? `<p>${esc(a.name)}<br>${esc(a.street1 || '')}<br>${esc([a.city, a.state].filter(Boolean).join(', '))} ${esc(a.zip || '')}</p>` : `<p class="dim">${s.boxes.slice(0, 4).map(b => esc(b.name)).join(', ')}${s.boxes.length > 4 ? ` and ${s.boxes.length - 4} more` : ''}</p>`}</div>${boxTag(s)}</div>${scanLine(s)}
    <table class="slipt"><thead><tr><th>Count</th><th>Part number</th><th>What it is</th><th>Place</th></tr></thead><tbody>${theseThings(s).map(t => `<tr${scanOf(s).right.has(t.id) ? ' class="ok"' : ''}><td><b>${t.count}</b></td><td class="text"><b>${partText(t.no)}</b></td><td>${esc(t.name)}${t.options ? `, ${esc(t.options)}` : ''}${t.place ? `<b class="at4">${esc(t.place)}</b>` : ''}</td><td>${esc(t.place || '')}</td></tr>${t.under ? `<tr class="un"><td></td><td colspan="3">${t.under}</td></tr>` : ''}`).join('')}</tbody></table>${serialPack(s)}${weighRow(s)}`; },
  who: (r, s) => `<div class="buyers_"><div><h2 class="x">${title(s)}</h2>${scanLine(s)}${things(s)}<div class="boxrow">${boxTag(s)}<div>${weighRow(s)}</div></div>${serialPack(s)}</div><ol>${s.boxes.map((b, i) => `<li><i>${i + 1}</i><span><b>${esc(b.name || b.no)}</b><small class="nw1">${esc(b.town || b.no)}</small></span>${logo(shopOfBox(b))}</li>`).join('')}</ol></div>`,
  small: (r, s) => `<div class="titled"><h2>${title(s)}</h2>${boxTag(s, 'line')}</div>${scanLine(s)}<ul class="dense">${theseThings(s).map(t => `<li${scanOf(s).right.has(t.id) ? ' class="ok"' : ''}><b>${t.count}</b><strong class="text">${partText(t.no)}</strong><span>${esc(t.name)}${t.options ? `, ${esc(t.options)}` : ''}</span><em>${esc(t.place || '')}</em>${t.under}</li>`).join('')}</ul>${serialPack(s)}${weighRow(s)}${whoRow(s)}`,
};
const packNow = p => { const r = p.run, s = r.stops[r.at], k = lookNow(); return `<section class="now${k ? ` look-${k}` : ''}"><div class="see">${whereLine(r, s)}${r.quote ? swapPart(r.quote) : ''}${offer(p)}${SEE[k](r, s)}</div>${cmds(p)}</section>`; };

const lookTiles = () => tiles('packlook', pref('packShows') === 'board' ? 'board' : lookNow(), [...LOOKS_, ['board', 'Board', 'Every group, by how far it is']].map(([k, n, w]) => [k, n, lookArt(k), w]));
Object.assign(A, {
  async packlook(k) {
    const all = [setting('packShows', k === 'board' ? 'board' : '')];
    if (k !== 'board') all.push(setting('packLook', k));
    all.push(keepColors({ ...colors(), layout: k }));
    draw(); await Promise.all(all);
  },
  boxfor(key) { S.dialog = { kind: 'carton', key, typed: {}, bad: '' }; draw(); },
  boxuse(i) { const b = savedBoxes()[i] || { long: +pref('boxLong'), wide: +pref('boxWide'), high: +pref('boxHigh') }; return useBox(b); },
  async boxtyped() {
    const t = S.dialog.typed, b = Object.fromEntries(['long', 'wide', 'high'].map(k => [k, sizeTyped(t[k])]));
    if (!hasBox(b)) { S.dialog.bad = 'Fill in all three sides.'; draw(); return $('#k-long').focus(); }
    await useBox(b);
  },
  // Zeros take back what was picked.
  boxfree: () => useBox({ long: 0, wide: 0, high: 0 }),
  tick(id) { const s = S.pack.run.stops[S.pack.run.at], n = scanOf(s); n.right.has(id) ? n.right.delete(id) : n.right.add(id); n.bad = ''; draw(); },
});
