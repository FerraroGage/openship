'use strict';
// Work at the shelves: scanning a delivery in, counting a shelf, what is on its way from suppliers, and kits. shelf.rs keeps it.
Object.assign(S, { buys: [], ways: '' });
// What was scanned stays when the app is closed halfway.
const KEEPS = 'openship-shelf';
const SHELF = { came: [], buy: 0, place: '', got: {}, lost: '', found: '', zero: false, q: '' };
try { Object.assign(SHELF, JSON.parse(localStorage.getItem(KEEPS) || '{}'), { lost: '', found: '', q: '' }); } catch { /* nothing kept */ }
const keepShelf = () => { try { localStorage.setItem(KEEPS, JSON.stringify({ came: SHELF.came, buy: SHELF.buy, place: SHELF.place, got: SHELF.got, zero: SHELF.zero })); } catch { /* no room for it */ } };
const getBuys = async () => { S.buys = await invoke('buys_now'); if (!S.buys.some(b => b.id === SHELF.buy && !b.done)) SHELF.buy = 0; };
const coming = () => S.buys.filter(b => !b.done), buyOf = id => coming().find(b => b.id === id), lacking = l => Math.max(0, l.count - l.came);
const onWay = id => sum(coming().flatMap(b => b.lines).filter(l => l.item === id).map(lacking));
const isKit = i => !!i?.kit?.length;
const whoFrom = b => b.who || 'No supplier named';

// A short sound, so that nobody has to look up after each scan.
const beep = good => {
  if (pref('scanBeep') !== '1') return;
  try {
    const c = beep.c ||= new AudioContext(), o = c.createOscillator(), g = c.createGain(), t = c.currentTime;
    o.frequency.value = good ? 1320 : 220; o.type = good ? 'sine' : 'square'; g.gain.setValueAtTime(good ? .18 : .1, t); g.gain.exponentialRampToValueAtTime(.001, t + (good ? .12 : .35));
    o.connect(g).connect(c.destination); o.start(t); o.stop(t + .4);
  } catch { /* no sound here */ }
};

// What a code or a few letters mean. A code is one part; letters can be several.
const guesses = q => { const t = q.trim().toLowerCase(), n = squash(q); return t.length < 2 ? [] : S.items.filter(i => !isKit(i) && (i.name.toLowerCase().includes(t) || n && indexOf(i).tight.includes(n))).slice(0, 6); };
const counting = () => S.view === 'count';
const takeIn = (i, by = 1) => {
  SHELF.lost = ''; SHELF.q = ''; SHELF.found = i.id;
  if (counting()) SHELF.got[i.id] = Math.max(0, (SHELF.got[i.id] || 0) + by);
  else { const l = SHELF.came.find(l => l.item === i.id); if (l) l.count += by; else SHELF.came.unshift({ item: i.id, count: by }); }
  keepShelf(); beep(true); draw();
};
const shelfScan = code => {
  const i = exactly(code);
  if (isKit(i)) { beep(false); SHELF.lost = ''; draw(); return say(`${i.name} is a kit. Scan the parts in it.`); }
  if (i) return takeIn(i);
  const l = guesses(code);
  if (l.length === 1 && !/\d{8}/.test(code)) return takeIn(l[0]);
  Object.assign(SHELF, { lost: code.trim(), found: '', q: '' }); beep(false); draw();
};
const guessRow = i => `<button data-take="${i.id}">${partCell(i)}<span class="dim num">${i.count.toLocaleString()} there</span></button>`;
const guessList = () => { const l = guesses(SHELF.q); return SHELF.q.trim().length < 2 ? '' : l.length ? `<div class="rows guesses">${l.map(guessRow).join('')}</div>` : '<p class="dim sm" style="margin-top:8px">Press Enter to look it up.</p>'; };
const lostBox = () => !SHELF.lost ? '' : `<div class="dup" role="alert"><b>No part here has the code ${esc(SHELF.lost)}.</b><p class="sm">Pick the part it belongs to, and the code is remembered.</p><input id="lostq" type="search" placeholder="Name or number of the part" aria-label="The part it belongs to" autocomplete="off" spellcheck="false"><div class="rows guesses" id="lostrows"></div><div class="acts"><button class="btn" data-lostnew>Add as a new part</button><button class="btn" data-lostdrop>Leave it</button></div></div>`;
const scanBox = () => `<div class="scanbox"><input id="shelfq" type="search" placeholder="Scan a bar code, or type a name or number" value="${esc(SHELF.q)}" aria-label="Scan or type" autocomplete="off" spellcheck="false" enterkeyhint="done">${eyes()}</div><div id="guesses">${guessList()}</div>${lostBox()}`;
const numBox = (id, n, blank = '') => `<div class="step"><button data-less="${id}" aria-label="One less">−</button><input data-shelfn="${id}" inputmode="numeric" value="${n ?? ''}" placeholder="${blank}" aria-label="How many"><button data-moreof="${id}" aria-label="One more">+</button></div>`;
const shelfHead = more => `<div class="head"><h1>Products</h1>${ptabs()}<span class="grow"></span>${more}</div>`;

V.arrive = () => {
  const b = buyOf(SHELF.buy), l = SHELF.came.filter(x => find(x.item)), n = sum(l.map(x => x.count)), open = coming();
  const row = x => { const i = find(x.item), w = b?.lines.find(y => y.item === x.item); return `<li class="${SHELF.found === x.item ? 'fresh' : ''}">${partCell({ ...i, place: '' })}<div class="goes"><small>Goes to</small><b class="${i.place ? '' : 'dim'}">${esc(i.place || 'No place yet')}</b></div>${b ? `<span class="sm ${!w || x.count > lacking(w) ? 'back' : 'dim'}">${w ? `${lacking(w)} still to come` : 'Not on this order'}</span>` : `<span class="dim sm num">${i.count.toLocaleString()} there now</span>`}${numBox(x.item, x.count)}<button class="btn sq" data-shelfdrop="${x.item}" aria-label="Remove ${esc(i.name)}">${icon('close')}</button></li>`; };
  const side = open.length ? open.map(o => { const all = sum(o.lines.map(l => l.count)), came = sum(o.lines.map(l => Math.min(l.came, l.count))); return `<div class="buyrow${o.id === SHELF.buy ? ' on' : ''}"><div class="split"><div><b>${esc(whoFrom(o))}</b><p class="dim sm">Ordered ${esc(when(o.at))}, ${came} of ${all} here</p></div></div><div class="bar"><i style="width:${all ? came / all * 100 : 0}%"></i></div><ul class="hist text">${o.lines.filter(lacking).slice(0, 5).map(l => `<li>${lacking(l)} × ${esc(find(l.item)?.name || 'a part that is gone')}</li>`).join('')}${o.lines.filter(lacking).length > 5 ? `<li class="dim">And ${many(o.lines.filter(lacking).length - 5, 'more part')}.</li>` : ''}</ul><div class="acts">${o.id === SHELF.buy ? '<button class="btn" data-buypick="0">Not this one</button>' : `<button class="btn go" data-buypick="${o.id}">This is it</button>`}<button class="btn" data-buyall="${o.id}">All of it came</button><button class="btn" data-buyend="${o.id}">${came ? 'The rest isn’t coming' : 'It isn’t coming'}</button></div></div>`; }).join('')
    : `<p class="dim" style="margin-top:4px">Nothing is on its way. Under Reports, “What to order” makes the list for each supplier, and what you order there waits here.</p><div class="acts"><button class="btn" data-toreorder>What to order</button></div>`;
  return `<div class="col">${shelfHead('')}<div class="two shelfwork"><div class="pane">${headed('Scan a delivery in', 'Each scan is one more. Nothing changes until you press the button at the end.', 'h2')}<p class="dim" style="margin:0 0 10px">${b ? `From ${esc(whoFrom(b))}` : ''}</p>${scanBox()}
    ${l.length ? `<ul class="scanned">${l.map(row).join('')}</ul>${roomPick()}<div class="acts shelfend"><button class="btn go" data-shelfin>Put ${many(n, 'part')} on the shelf</button><button class="btn" data-shelfclear>Start over</button></div>` : '<p class="empty">Nothing scanned yet.</p>'}</div>
    <div class="pane"><h2>On its way</h2>${side}</div></div></div>`;
};
V.count = () => {
  const p = SHELF.place, here = S.items.filter(i => !isKit(i) && (p ? p === '-' ? !i.place : within(i, p) : i.id in SHELF.got)), extra = p ? S.items.filter(i => i.id in SHELF.got && !here.includes(i)) : [];
  const list = [...here, ...extra].sort((a, b) => (b.id === SHELF.found) - (a.id === SHELF.found) || abc(a.place, b.place) || abc(a.name, b.name)), done = list.filter(i => i.id in SHELF.got), off = done.filter(i => SHELF.got[i.id] !== i.count), rest = here.filter(i => !(i.id in SHELF.got));
  const ps = [...new Set(places().flatMap(p => p.split(', ').map((_, n, l) => l.slice(0, n + 1).join(', '))))].sort(abc);
  const row = i => { const n = SHELF.got[i.id], is = i.id in SHELF.got; return `<li class="${SHELF.found === i.id ? 'fresh' : ''}">${partCell(i)}<span class="sm num ${!is ? 'dim' : n === i.count ? 'good' : 'back'}">${!is ? 'Not counted' : n === i.count ? 'Right' : `${i.count.toLocaleString()} expected`}</span>${numBox(i.id, n, '0')}${is ? `<button class="btn sq" data-shelfdrop="${i.id}" aria-label="Forget the count of ${esc(i.name)}">${icon('close')}</button>` : '<span></span>'}</li>`; };
  const zero = SHELF.zero && p ? rest.filter(i => i.count) : [];
  return `<div class="col">${shelfHead('')}<div class="two shelfwork"><div class="pane"><div style="margin-bottom:10px">${headed('Count a shelf', 'Scan each part as often as it’s there, or scan it once and type how many. Nothing changes until you save. What ships in between is already off the count that’s expected.', 'h2')}</div>
    <div class="f"><label for="where">Where</label><select id="where"><option value="">Anywhere, just what I scan</option>${ps.map(x => `<option value="${esc(x)}"${x === p ? ' selected' : ''}>${esc(shown(x))}</option>`).join('')}${S.items.some(i => !i.place) ? `<option value="-"${p === '-' ? ' selected' : ''}>Without a place</option>` : ''}</select></div><div style="height:12px"></div>${scanBox()}
    ${list.length ? `<ul class="scanned">${list.slice(0, 300).map(row).join('')}</ul>${list.length > 300 ? `<p class="dim sm">And ${list.length - 300} more. Pick a smaller place to see them.</p>` : ''}` : '<p class="empty">Nothing counted yet.</p>'}</div>
    <div class="pane"><h2>So far</h2><div class="stat3"><div><strong>${done.length}</strong><span>counted</span></div><div><strong>${off.length}</strong><span>different</span></div><div><strong>${p ? rest.length : 0}</strong><span>still to count</span></div></div>
    ${p && rest.some(i => i.count) ? `<div class="ck" style="margin-top:14px"><input type="checkbox" id="shelfzero"${SHELF.zero ? ' checked' : ''}><label for="shelfzero">What I didn’t count isn’t there: set ${rest.filter(i => i.count).length} to 0</label></div>` : ''}
    <div class="acts"><button class="btn go" data-shelfcounted${done.length || zero.length ? '' : ' disabled'}>Save ${many(done.length + zero.length, 'count')}</button>${done.length ? '<button class="btn" data-shelfclear>Start over</button>' : ''}</div><p class="dim sm" style="margin-top:10px">Take a shelf while nobody packs from it.</p></div></div></div>`;
};

// Kits
const kitRoom = o => isKit(o) ? `<ul class="kitlist">${o.kit.map(p => { const i = find(p.item); return `<li><b class="num">${p.count}</b>${i ? `<button class="nmb" data-big="${i.id}">${esc(i.name)}</button><span class="dim sm num">${i.count.toLocaleString()} there</span>` : '<span class="back">This part is in the trash</span><span></span>'}</li>`; }).join('')}</ul><div class="acts"><button class="btn" data-kit="${o.id}">Change what’s in it</button></div>`
  : `<div class="acts" style="align-items:center"><button class="btn" data-kit="${o.id}">Make it a kit</button>${tip('Sell several parts as one product. When it ships, its parts come off the shelf.')}</div>`;
const kitCan = p => Math.min(...p.map(x => Math.floor((find(x.item)?.count || 0) / Math.max(1, x.count))));
D.kit = d => { const o = find(d.id), l = d.parts; return `<h2>What’s in ${esc(o.name)}</h2><p class="dim" style="margin-top:4px">${l.length ? `You can make ${kitCan(l).toLocaleString()} with what’s on the shelf.` : `Pick the parts that go into one.${o.count && !isKit(o) ? ` Its own count of ${o.count.toLocaleString()} goes away, because a kit goes by its parts.` : ''}`}</p>
  ${l.length ? `<ul class="scanned">${l.map(p => { const i = find(p.item); return `<li>${partCell(i || { name: 'This part is in the trash' })}<span></span>${numBox(p.item, p.count)}<button class="btn sq" data-shelfdrop="${p.item}" aria-label="Remove">${icon('close')}</button></li>`; }).join('')}</ul>` : ''}
  <input id="kitq" type="search" placeholder="Add a part: name or number" value="${esc(d.q)}" aria-label="Add a part" autocomplete="off" spellcheck="false" style="width:100%;margin-top:12px"><div class="rows guesses" id="kitrows">${kitRows(d)}</div>
  ${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}<div class="acts"><button class="btn go" data-kitkeep${l.length || isKit(o) ? '' : ' disabled'}>${l.length ? 'Save' : isKit(o) ? 'Not a kit any more' : 'Save'}</button><button class="btn" data-shut>Cancel</button></div>`; };
const kitRows = d => { const e = exactly(d.q), l = guesses(d.q).filter(i => i.id !== d.id); return (e && !isKit(e) && e.id !== d.id ? [e, ...l.filter(i => i !== e)] : l).slice(0, 5).map(i => guessRow(i).replace('data-take', 'data-kitadd')).join(''); };

// The boxes with a number work for a delivery, a count and a kit alike.
const setCount = (id, n) => {
  id = +id; n = Math.max(0, Math.min(1e6, n || 0));
  if (S.dialog?.kind === 'kit') { const p = S.dialog.parts.find(p => p.item === id); if (p) p.count = Math.max(1, Math.min(1000, n)); return; }
  if (counting()) SHELF.got[id] = n; else { const l = SHELF.came.find(l => l.item === id); if (l) l.count = Math.max(1, n); }
  keepShelf();
};
const countNow = id => S.dialog?.kind === 'kit' ? S.dialog.parts.find(p => p.item === +id)?.count || 0 : counting() ? SHELF.got[id] || 0 : SHELF.came.find(l => l.item === +id)?.count || 0;
const copyText = async t => { try { await navigator.clipboard.writeText(t); } catch { const e = Object.assign(document.createElement('textarea'), { value: t }); document.body.append(e); e.select(); document.execCommand('copy'); e.remove(); } };
const orderRows = () => { const r = reorder(); return r.rows.filter(theirs); };
Object.assign(A, {
  take: id => takeIn(find(+id)),
  less(id) { setCount(id, countNow(id) - 1); draw(); },
  moreof(id) { setCount(id, countNow(id) + 1); draw(); },
  shelfdrop(id) { if (S.dialog?.kind === 'kit') S.dialog.parts = S.dialog.parts.filter(p => p.item !== +id); else if (counting()) delete SHELF.got[id]; else SHELF.came = SHELF.came.filter(l => l.item !== +id); keepShelf(); draw(); },
  shelfclear() { if (counting()) SHELF.got = {}; else SHELF.came = []; SHELF.found = SHELF.lost = ''; keepShelf(); draw(); },
  lostdrop() { SHELF.lost = ''; draw(); },
  lostnew() { const code = SHELF.lost; SHELF.lost = ''; S.draft = { ...blank(), ...(/^\d{11,14}$/.test(code) ? { upc: code } : { partNo: code }), count: counting() ? 1 : 0 }; A.new(); say(counting() ? 'Fill in its name and save it.' : 'Fill in its name and save it. Then scan it again.'); },
  async lostis(id) { const i = find(+id), code = SHELF.lost, upc = /^\d{11,14}$/.test(code) && !i.upc; await change(i.id, upc ? { upc: code } : { alt: [...listOf(i.alt), code].join(', ') }); takeIn(i); say(`${code} is ${i.name} from now on.`); },
  async shelfin() {
    const lines = SHELF.came.filter(l => find(l.item)), n = await call('stock_in', { lines, buy: SHELF.buy || null, at: roomsOn() ? S.roomTo || '' : '' }), undo = !SHELF.buy;
    Object.assign(SHELF, { came: [], buy: 0, found: '' }); keepShelf(); await reload(); await getBuys(); draw(); say(`${many(n, 'part')} on the shelf.`, undo ? { undo: true } : undefined);
  },
  async shelfcounted() {
    const p = SHELF.place, got = Object.entries(SHELF.got).filter(([id]) => find(+id)).map(([id, count]) => ({ item: +id, count }));
    const rest = p && SHELF.zero ? S.items.filter(i => !isKit(i) && i.count && (p === '-' ? !i.place : within(i, p)) && !(i.id in SHELF.got)).map(i => ({ item: i.id, count: 0 })) : [];
    const n = await call('stock_counted', { lines: [...got, ...rest] });
    Object.assign(SHELF, { got: {}, found: '', zero: false }); keepShelf(); await reload(); draw(); say(n ? `Saved. ${many(n, 'count was', 'counts were')} different.` : 'Saved. All of them were right.', n ? { undo: true } : undefined);
  },
  buypick(id) { SHELF.buy = +id; keepShelf(); draw(); },
  buyall(id) { const b = buyOf(+id); SHELF.buy = b.id; for (const l of b.lines) if (lacking(l) && find(l.item)) { const x = SHELF.came.find(c => c.item === l.item); if (x) x.count = Math.max(x.count, lacking(l)); else SHELF.came.push({ item: l.item, count: lacking(l) }); } keepShelf(); draw(); },
  async buyend(id) { await call('buy_end', { id: +id }); await getBuys(); keepShelf(); draw(); say('It’s off the list.'); },
  // What to order, for one supplier or for each of them
  async ordercopy() { const l = orderRows(); await copyText(l.map(x => `${x.order} x ${[x.i.partNo, x.i.name].filter(Boolean).join(' ')}`).join('\n')); say(`${many(l.length, 'line')} copied. Paste ${l.length === 1 ? 'it' : 'them'} into an email or the supplier’s page.`); },
  async ordered() {
    const l = orderRows(), whos = [...new Set(l.map(x => x.i.supplier))];
    for (const who of whos) await call('buy_add', { who, lines: l.filter(x => x.i.supplier === who).map(x => ({ item: x.i.id, count: x.order })) });
    await getBuys(); draw(); say(`${whos.length > 1 ? `${whos.length} orders are` : 'The order is'} on the way. Scan it in under Products, Deliveries.`);
  },
  kit(id) { S.dialog = { kind: 'kit', id: +id, parts: (find(+id).kit || []).map(p => ({ ...p })), q: '', bad: '' }; draw(); $('#kitq').focus(); },
  kitadd(id) { const d = S.dialog, p = d.parts.find(p => p.item === +id); if (p) p.count++; else d.parts.push({ item: +id, count: 1 }); d.q = ''; draw(); $('#kitq').focus(); },
  async kitkeep() { const d = S.dialog; try { await call('kit_set', { id: d.id, parts: d.parts }); } catch (e) { d.bad = String(e); return draw(); } S.dialog = null; await reload(); await getOrders(); draw(); say(d.parts.length ? 'The kit is saved.' : 'It’s a part by itself again.'); },
});
document.addEventListener('input', guard(async e => {
  const t = e.target;
  if (t.id === 'shelfq') { SHELF.q = t.value; $('#guesses').innerHTML = guessList(); }
  else if (t.id === 'lostq') $('#lostrows').innerHTML = guesses(t.value).map(i => guessRow(i).replace('data-take', 'data-lostis')).join('');
  else if (t.id === 'kitq') { S.dialog.q = t.value; $('#kitrows').innerHTML = kitRows(S.dialog); }
  else if (t.id === 'where') { SHELF.place = t.value; keepShelf(); draw(); }
  else if (t.id === 'shelfzero') { SHELF.zero = t.checked; keepShelf(); draw(); }
  else if (t.dataset.shelfn) { t.value = t.value.replace(/\D/g, '').slice(0, 7); if (t.value) setCount(t.dataset.shelfn, +t.value); }
}));
document.addEventListener('change', e => { if (e.target.dataset?.shelfn) draw(); });
{
  // A scanner types a code and presses Enter, wherever the cursor is.
  let got = '', last = 0;
  document.addEventListener('keydown', guard(async e => {
    if (e.key === 'Enter' && e.target.id === 'shelfq') { e.preventDefault(); e.stopPropagation(); if (e.target.value.trim()) shelfScan(e.target.value); return; }
    if (e.key === 'Enter' && e.target.id === 'kitq') { e.preventDefault(); $('#kitrows button')?.click(); return; }
    if (!['arrive', 'count'].includes(S.view) || S.dialog || e.ctrlKey || e.metaKey || e.altKey || e.target.matches('#shelfq,#lostq,select,textarea')) return;
    if (e.timeStamp - last > 80) got = '';
    last = e.timeStamp;
    if (e.key.length === 1) got += e.key;
    else if (e.key === 'Enter' && got.length > 5) { e.preventDefault(); e.stopPropagation(); const code = got; got = ''; shelfScan(code); }
  }), true);
}
