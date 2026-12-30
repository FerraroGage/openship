'use strict';
// The Pack page. What stands on it is picked in the panel beside it (changePanel), and other monitors are in screens.js.
const LABELS = { no: 'No labels yet', pricing: 'Getting the price…', asking: 'Waiting for your yes', buying: 'Buying labels…', printed: 'Labels printed', practice: 'Practice labels printed' };
// The product behind a line on the packing list, when there is one.
const itemOf = (s, t) => find(t.item) || find(S.orders.find(o => o.id === s.boxes[0]?.id)?.lines.find(l => l.name === t.name && l.options === t.options && l.sku === t.sku)?.item);
// What was scanned for the group on the table: which parts were right, and the last one that wasn't.
S.scan = { key: '', right: new Set(), bad: '', stop: -1 };
const scanOf = s => { const k = S.pack?.run ? `${S.pack.run.at}|${s.key}` : ''; if (S.scan.key !== k) S.scan = { key: k, right: new Set(), bad: '', stop: -1 }; return S.scan; };
const isPart = (s, t, code) => { const i = itemOf(s, t); return [t.partNo, t.sku, ...(i ? numbersOf(i) : [])].some(n => n && bare(n) === bare(code)); };
// What has to be scanned: each thing, and for a kit each part in it. `k` is where the thing stands.
const toScan = s => s.things.flatMap((t, k) => t.inside?.length ? t.inside.map((p, n) => ({ k, id: `${k}.${n}`, p })) : [{ k, id: `${k}`, t }]);
const isIt = (s, x, code) => x.t ? isPart(s, x.t, code) : [x.p.partNo, ...(find(x.p.item) ? numbersOf(find(x.p.item)) : [])].some(n => n && bare(n) === bare(code));
const isRight = (s, k) => { const n = scanOf(s), l = toScan(s).filter(x => x.k === k); return l.length > 0 && l.every(x => n.right.has(x.id)); };
const scan = async code => {
  const r = S.pack.run, s = r.stops[r.at], now = scanOf(s), all = toScan(s), hits = all.filter(x => isIt(s, x, code));
  // Not a part that is known anywhere here, and a serial number is still missing.
  if (!hits.length && !exactly(code) && !r.stops.some(x => !x.done && toScan(x).some(t => isIt(x, t, code))) && await serialScan(s, code).catch(e => { say(String(e)); return true; })) return;
  let what = 'unknown', item = 0;
  now.bad = ''; now.stop = -1;
  if (hits.length) { hits.forEach(x => now.right.add(x.id)); what = now.right.size === all.length ? 'all' : 'right'; }
  else {
    const i = exactly(code), theirs_ = x => toScan(x).find(t => isIt(x, t, code));
    now.stop = r.stops.findIndex((x, n) => n !== r.at && !x.done && theirs_(x));
    const it = now.stop >= 0 && theirs_(r.stops[now.stop]);
    if (i || it) { what = 'wrong'; item = i?.id || 0; now.bad = `That’s another part: ${i ? i.name : (it.t || it.p).name}. It doesn’t go in this box.`; }
    else {
      // A packing slip or a label takes them to the group that its order is in.
      const o = orderOf(code), at = o ? r.stops.findIndex(x => x.boxes.some(b => b.id === o.id)) : -1;
      if (at >= 0) { say(at === r.at ? `Order ${o.no} is in this group.` : `Order ${o.no}.`); if (at !== r.at) await A.stop(at); return; }
      now.bad = o ? `Order ${o.no} isn’t part of what you’re packing.` : `No part here has the code ${code}.`;
    }
  }
  draw();
  await invoke('pack_scan', { what, item });
};
const scanLine = s => { const n = scanOf(s); return saidPack(s) + (n.bad ? `<p class="wrong" role="alert">${icon('close')}<span>${esc(n.bad)}</span>${n.stop >= 0 ? `<button class="btn" data-stop="${n.stop}">Go to its group</button>` : ''}</p>` : ''); };
const thingPic = (s, k, size) => { const t = s.things[k], o = S.orders.find(o => o.id === s.boxes[0]?.id), n = o ? o.lines.findIndex(l => l.name === t.name && l.options === t.options && l.sku === t.sku) : -1; return n >= 0 ? linePhoto(o, n, size) : photoOf(find(t.item) || { name: t.name }, size); };
const things = s => `<ul class="things${s.things.length > 2 ? ' many' : ''}">${s.things.map((t, k) => { const i = itemOf(s, t), pn = t.partNo || i?.partNo || t.sku; return `<li><span class="n${isRight(s, k) ? ' ok' : ''}">${t.count}${isRight(s, k) ? icon('check') : ''}</span>${onPage('packPics') ? thingPic(s, k, 'xl') : '<i></i>'}<div><span class="t">${esc(t.name)}</span>${pn ? `<strong class="text">${partText(pn)}</strong>` : ''}${t.options ? `<span class="t opts">${esc(t.options)}</span>` : ''}<span class="dim st">${esc([i?.brand && !t.name.toLowerCase().includes(i.brand.toLowerCase()) ? i.brand : '', i ? `${i.count.toLocaleString()} in stock` : ''].filter(Boolean).join(', '))} ${t.inside?.length ? '' : fitLink(t.item)}</span>${t.inside?.length ? `<ul class="inkit">${t.inside.map((p, n) => `<li class="${scanOf(s).right.has(`${k}.${n}`) ? 'ok' : ''}"><b>${p.count * t.count}</b><span>${esc(p.name)}${p.partNo ? ` <strong class="text">${esc(p.partNo)}</strong>` : ''}</span>${p.place ? `<em>${esc(p.place)}</em>` : ''}</li>${careOf(p) || fitLink(p.item) ? `<li class="un">${careBar(careOf(p))}${fitLink(p.item)}</li>` : ''}`).join('')}</ul>` : ''}</div>${t.place && !t.inside?.length ? `<span class="p">${esc(t.place)}</span>` : ''}${unders(underThing(s, k, !!t.inside?.length))}</li>`; }).join('')}</ul>`;
const partsWeigh = s => { const o = S.orders.find(o => o.id === s.boxes[0]?.id), w = o && weighs(o).oz; return w ? `. The parts alone weigh ${weightShown(w)}` : ''; };
const shopOfBox = b => shopOf(S.orders.find(o => o.id === b.id) || b);
const title = s => s.boxes.length === 1 ? `Order ${esc(s.boxes[0].no)}` : `${s.boxes.length} orders, all the same`;
const onPage = key => pref(key) === '1';
// The buttons beside the big one. All but the first five have to be picked. `say` is for those that are asked for in words.
const CMDS = [['next', 'Next', '“next one”'], ['back', 'Back', '“go back”'], ['skip', 'Skip', '“skip this one”'], ['repeat', 'Say again', '“say that again”'], ['pause', 'Pause', '“pause”'],
  ['hold', 'Hold', '“hold this order”', 'hold this order'], ['who', 'Who is it for', '“who is it for”', 'who is it for'], ['left', 'How many left', '“how many are left”', 'how many are left'], ['slip', 'Packing slip', 'one for each box']];
const USUALCMDS = 'next,back,skip,repeat,pause';
const myCmds = () => { const l = (S.settings.packButtons ?? USUALCMDS).split(','); return CMDS.filter(([k]) => l.includes(k)); };
const cmds = p => {
  const r = p.run, s = r.stops[r.at], paused = r.mode === 'paused', hint = t => onPage('packWords') ? `<small>${t}</small>` : '';
  const main = r.quote ? `<button class="btn go" data-do="buy">Buy for ${money(r.quote.total)}<small>“pay for the labels”</small></button><button class="btn" data-do="cancel">Don’t buy<small>“cancel”</small></button>`
    : `<button class="btn go" data-do="print"${paused || ['pricing', 'buying'].includes(s.labels) ? ' disabled' : ''}>${['printed', 'practice'].includes(s.labels) ? 'Print again' : `Print label${s.boxes.length > 1 ? 's' : ''}`}${hint('“print labels”')}</button>`;
  // Paused has to have a way out, whatever was picked.
  const l = myCmds().filter(([k]) => k !== 'pause' || !paused).map(([k, t, w, say_]) => `<button class="btn" ${k === 'slip' ? `data-slips="${s.boxes.map(b => b.id)}"` : say_ ? `data-packsay="${say_}"` : `data-do="${k}"`}${paused ? ' disabled' : ''}>${t}${hint(w)}</button>`);
  if (paused) l.push(`<button class="btn" data-do="continue">Continue${hint('“keep going”')}</button>`);
  return `<div class="cmds${onPage('packWords') ? '' : ' bare'}">${main}${l.join('')}</div>`;
};
// On a phone the panel with the voice is far down, so whether it listens stands at the top too, and can be changed there.
const micChip = p => {
  const far = talks(), on = far ? S.talk.on : p.listening, busy = far ? S.talk.busy : p.starting;
  if (S.far && !far || !S.far && !S.voices?.ready) return '';
  return `<button class="btn micchip${on ? ' on' : ''}" ${far ? `data-talk="${on ? '' : 1}"` : on ? 'data-quiet' : 'data-listen="1"'} aria-pressed="${on}" aria-label="${on ? 'Listening. Turn it off' : 'Turn on the voice'}"${busy ? ' disabled' : ''}>${icon('mic')}<span>${busy ? 'Starting…' : on ? 'Listening' : 'Voice'}</span></button>`;
};
// What to say now, in one line. A press does it, and only the weight has to be typed.
const sayStrip = p => { const l = sayNow(p).filter(x => !(S.far && !ALONE && x[2] === 'do="buy"')); return `<div class="saynow"><b>You can say</b><div class="sayones">${l.map(([t, w, does]) => `<button data-${does}${w ? ` title="${esc(w)}"` : ''}>${t}</button>`).join('')}</div><button class="link" data-guide aria-label="Everything you can say"><span>All of them</span><span>You can say</span></button></div>`; };
const heard = p => p.heard.length ? p.heard.slice(0, 3).map(h => `<p class="said ${h.did}"><b>“${esc(h.text)}”</b>${h.did === 'nothing' ? `<span class="dim sm">not for me</span>` : h.did === 'helper' ? `<span class="dim sm">${p.thinking && h === p.heard[0] ? 'asking the helper…' : 'helper'}</span>` : ''}</p>`).join('') : '';

// Before packing starts, everything that isn't the list itself stands in one row: the voice, monitors, a phone, and this page.
const voicePick = () => {
  const v = S.voices, p = S.pack;
  if (!v) return '<span class="dim">Looking…</span>';
  if (S.got) return '<button class="btn" data-stopget>Stop the download</button>';
  if (!v.ready) return `<button class="btn" data-getvoice>${icon('mic')}Get the voice, ${v.megabytes} MB</button>`;
  if (p?.starting) return '<span class="dim">Starting…</span>';
  const now = !p?.voice ? 'off' : p.listening ? 'on' : 'reads';
  return `<div class="views" role="group" aria-label="Voice">${[['off', 'data-quiet', 'Off'], ['reads', 'data-listen=""', 'Only reads'], ['on', 'data-listen="1"', 'Listens too']].map(([k, d, n]) => `<button ${d} aria-pressed="${now === k}">${n}</button>`).join('')}</div>`;
};
const quickRow = () => {
  const v = S.voices, p = S.pack, change = `<button class="btn" data-packset>${icon('gear')}Change this page</button>`;
  if (S.far) return `<section class="panel quick keep"><div class="qrow">${change}</div></section>`;
  return `<section class="panel quick"><div class="qrow"><b>Voice</b>${voicePick()}<span class="grow"></span>${ALONE ? '' : `<button class="btn" data-monitors>${icon('screen')}Monitors</button><button class="btn" data-phone>${icon('phone')}Link a phone</button>`}${change}</div>
    ${S.got ? `<div class="bar"><i id="gotbar" style="width:${S.got[0] / S.got[1] * 100}%"></i></div><p class="dim sm" id="gottext">${Math.round(S.got[0] / 1e6)} of ${Math.round(S.got[1] / 1e6)} MB</p>` : ''}${p ? woeLine(p.mic) + woeLine(p.speakers) : ''}${p && !p.voice && p.trouble ? `<p class="warn">${esc(p.trouble)}</p>` : ''}
    ${v ? `<p class="dim sm">${v.ready ? esc(v.about || '') : 'The voice reads out what goes in each box and listens for your commands. It all runs on this computer.'} <button class="link" data-setpart="Voice">Voice settings</button></p>` : ''}</section>`;
};
// The board, with this app's own pictures and icons.
const packBoard = p => board(p, { pic: thingPic, mark: b => logo(shopOfBox(b)) });
// What can be packed by itself: what is due, and each store.
const packSets = wait => {
  const soon = wait.filter(o => o.due && hoursLeft(o) < 24), shops = [...new Set(wait.map(shopOf))], one = wait.filter(o => o.lines.length === 1 && o.lines[0].count === 1), homes = [...new Set(wait.map(o => doorIn(o).id))], mine = wait.filter(o => o.whose && o.whose === nowHere()?.name);
  const l = [mine.length && mine.length < wait.length && ['Yours', mine], soon.length && soon.length < wait.length && ['Due by tomorrow', soon], one.length && one.length < wait.length && ['One part each', one], one.length && one.length < wait.length && ['More than one part', wait.filter(o => !one.includes(o))], ...(shops.length > 1 ? shops.map(k => [STORE[k] || k, wait.filter(o => shopOf(o) === k)]) : []), ...(homes.length > 1 ? homes.map(k => [`From ${doorTitle(k)}`, wait.filter(o => doorIn(o).id === k)]) : [])].filter(Boolean);
  return l.length ? `<div class="sets"><span class="dim">Or only</span>${l.map(([n, o]) => `<button class="btn" data-packthese="${o.map(o => o.id)}">${esc(n)} <b>${o.length}</b></button>`).join('')}</div>` : '';
};
const whenPacked = b => { const t = S.orders.find(o => o.id === b.id)?.packedAt; return t ? Date.parse(t.replace(' ', 'T')) : 0; };
const howWent = r => { const t = listWent(r, S.orders, whenPacked); return t.n ? `<dl class="went">${[[t.hour, 'orders an hour'], [t.took.split(' ')[0], t.took.split(' ').slice(1).join(' ')], [t.label, 'a label on average']].filter(x => x[0]).map(([a, b]) => `<div><dd>${a}</dd><dt>${b}</dt></div>`).join('')}</dl>` : ''; };
const farBar = r => {
  const g = progress(r, whenPacked);
  return `<div class="farbar"><div class="track"><i style="width:${g.all ? g.done / g.all * 100 : 0}%"></i></div><span><b>${g.done}</b> of ${g.all} packed${g.hour && g.left ? `<span class="dim">, ${g.hour} an hour, about ${g.mins < 60 ? many(g.mins, 'minute') : `${round(g.mins / 60, 1)} hours`} to go</span>` : ''}</span></div>`;
};
const toPack = () => S.orders.filter(o => o.status === 'ready' && !o.packed);
const startPage = () => {
  const wait = toPack(), n = new Set(wait.map(o => o.key)).size;
  return `<div class="page"><div class="head"><h1>Pack</h1><span class="grow"></span>${practiceBtn()}</div><div class="ready"><section class="panel hero"><div><strong>${wait.length}</strong><p>${wait.length === 1 ? 'order' : 'orders'} to pack${n && n < wait.length ? `, in ${n} groups` : ''}</p></div>${wait.length ? '<button class="btn go" data-packthese="all">Start packing</button>' : S.orders.length ? '<button class="btn" data-view="orders">See orders</button>' : '<button class="btn go" data-view="stores">Connect a store</button>'}${wait.length ? packSets(wait) : ''}</section>${quickRow()}${talkPanel()}
      <section class="panel cansay">${fold('cansay', 'What you can say', '', `<div class="two2">${[['Print labels', 'prints for the whole group'], ['Next one', 'marks it packed and goes on'], ['Skip this one', 'leaves it for the end'], ['Go back', 'to the one before'], ['Pause, then keep going', 'stops until you’re back'], ['Say that again', 'reads it out once more'], ['Change weight to 2 pounds', 'also after “that’s wrong”'], ['Use a bigger box', 'takes the next one of yours'], ['What’s the rate?', 'says it and buys nothing'], ['Where are the drain pumps?', 'finds a part or an order'], ['How many are left?', 'counts what’s still to pack'], ['Or scan a part', 'checks that it’s the right one'], ['Pay for the labels', 'only works right after a price is read out']].map(([a, b]) => `<p><b>${a}</b> <span class="dim">${b}</span></p>`).join('')}</div><button class="btn" data-guide>See everything</button>`)}</section></div></div>`;
};
// The list beside the group. What still needs a label comes first, then what only has to be packed. What is packed is
// one line, which opens. Or all of it as one list, in the order it is packed.
const hasLabel = x => ['printed', 'practice'].includes(x.labels);
const stopRow = (r, i) => {
  const x = r.stops[i], at = [...new Set(theseThings(x).map(t => t.place).filter(Boolean))];
  return `<button data-stop="${i}"${i === r.at && r.mode !== 'finished' ? ' aria-current="true"' : ''}><span class="n">${x.done ? `<span class="dn">${icon('check')}</span>` : x.boxes.length}</span><span>${x.things.map(t => `${t.count > 1 ? `${t.count} × ` : ''}${esc(t.name)}`).join(', ')}<small>${at.length && !x.done ? `<b>${esc(at[0])}${at.length > 1 ? ` and ${at.length - 1} more` : ''}</b>` : ''}<span>${x.boxes.length === 1 ? esc(x.boxes[0].name || x.boxes[0].no) : `${x.boxes.length} boxes`}</span>${x.skipped && !x.done ? '<span>Left for later</span>' : ''}</small></span></button>`;
};
const stopList = r => {
  const all = r.stops.map((_, i) => i), rows = l => l.map(i => stopRow(r, i)).join('');
  if (pref('packSort') === 'one') return `<aside class="pane stops plain">${rows(all)}</aside>`;
  const of = f => all.filter(i => f(r.stops[i])), n = l => sum(l.map(i => r.stops[i].boxes.length)), done = of(x => x.done);
  const part = (k, t, l) => `<section class="st-${k}"><header><h3>${t}</h3><b>${n(l)}</b></header>${rows(l)}</section>`;
  return `<aside class="pane stops">${part('ready', 'Not printed yet', of(x => !x.done && !hasLabel(x)))}${part('label', 'Printed', of(x => !x.done && hasLabel(x)))}${done.length ? fold('packdone', 'Packed', `<b>${n(done)}</b>`, rows(done)) : part('packed', 'Packed', [])}</aside>`;
};
// A low window, a narrow one or big letters leave less room, and what isn't the group itself gets smaller then.
const roomFor = size => { const h = innerHeight / size; return `${h < 860 ? ' tight' : ''}${h < 640 || h < 820 && innerWidth <= 1180 ? ' snug' : ''}`; };
let wasRoom = '';
addEventListener('resize', () => { const now = S.view === 'pack' ? roomFor(+pref('packSize') || 1) : ''; if (now !== wasRoom) { wasRoom = now; if (S.view === 'pack') draw(); } });
// Before packing starts there is nothing to see a change on, so the orders that wait stand in, and nothing can be pressed.
const asIf = wait => {
  const g = new Map(); for (const o of wait) g.get(o.key)?.push(o) || g.set(o.key, [o]);
  return { heard: [], saying: '', ...S.pack, fresh: null, run: { at: 0, mode: 'going', quote: null, stops: [...g].map(([key, l]) => ({ key, boxes: l.map(o => ({ id: o.id, no: o.no, name: o.to.name, town: [o.to.city, o.to.state].filter(Boolean).join(', '), store: o.store, via: o.via })), things: l[0].lines, parcel: l[0].parcel, carton: l[0].carton || {}, labels: 'no', done: false, skipped: false })) } };
};
V.pack = () => {
  const real = S.pack?.run, wait = real ? [] : toPack();
  if (S.change && SMALL.matches) return changePanel();
  if (!real && !(S.change && wait.length)) return S.change ? `<div class="packwrap on">${startPage()}${changePanel()}</div>` : startPage();
  const p = real ? S.pack : asIf(wait), r = p.run;
  const s = r.stops[r.at], left = sum(r.stops.filter(x => !x.done).map(x => x.boxes.length));
  const now = r.mode === 'finished' || !s ? `<section class="now"><div class="see"><h2 class="x">${left ? 'End of the list' : 'All packed'}</h2><p>${left ? `${many(r.stops.filter(x => !x.done).length, 'group')} left for later.` : 'Everything on this list is done.'}</p>${howWent(r)}${offer(p)}<div class="acts">${left ? '<button class="btn go" data-do="back">Go back to them</button>' : ''}<button class="btn${left ? '' : ' go'}" data-endpack>Finish</button></div></div></section>`
    : packNow(p);
  const onBoard = pref('packShows') === 'board';
  const size = +pref('packSize') || 1, strip = onPage('packSay') ? sayStrip(p) : '', list = !onBoard && pref('packList') !== 'none', end = real ? '<button class="btn" data-endpack>Stop<span>packing</span></button>' : '<button class="btn go" data-packthese="all">Start packing</button>';
  return `<div class="col"><div class="head packhead"><h1>Pack</h1><div class="views wide" role="group" aria-label="What to show">${[['', 'Now'], ['board', 'Board']].map(([k, t]) => `<button data-packshows="${k}" aria-pressed="${onBoard === !!k}">${t}</button>`).join('')}</div><span class="dim left_">${!real ? 'This is how it will look' : left ? `${many(left, 'order')} left` : ''}</span><span class="grow"></span>${real ? micChip(p) + eyeBtn() + practiceBtn() : ''}<button class="btn" data-packset aria-label="Change this page" aria-expanded="${!!S.change}">${icon('gear')}<span>Change this page</span></button>${end}${strip}${onPage('packFar') ? farBar(r) : ''}</div>
    <div class="packwrap${S.change ? ' on' : ''}"><div class="packbox${roomFor(size)}" style="zoom:${size}"${real ? '' : ' inert'}><div class="pack${!list ? ' boarded' : pref('packList') === 'left' ? ' left' : ''}"><div class="col voiced">${onBoard ? packBoard(p) : now}${onPage('packVoice') ? `<section class="panel">${talkBar()}<div class="voicebar"><span class="mic${p.listening ? ' on' : ''}" title="${esc(p.mic?.name || '')}">${icon('mic')}</span>${p.voice ? (p.listening ? '<div class="lvl" role="presentation"><i id="lvl"></i></div>' : '<span class="grow dim nw">Reading out loud, not listening</span>') : `<span class="grow dim nw">${p.starting ? 'Starting the voice…' : 'The voice is off'}</span>`}
      ${S.voices && !S.voices.ready ? (S.got ? '<button class="btn" data-stopget>Stop the download</button>' : `<button class="btn go" data-getvoice>Get the voice, ${S.voices.megabytes} MB</button>`) : p.starting ? '' : p.listening ? '<button class="btn" data-quiet>Turn off</button>' : '<button class="btn" data-listen="1">Turn on voice</button>'}${strip ? '' : '<button class="btn" data-guide>What to say</button>'}<form id="type" class="saytype" style="flex:1 1 170px"><input id="typed" placeholder="Or type it" aria-label="Type a command or a question" autocomplete="off"></form></div>
      ${woeLine(p.mic)}${woeLine(p.speakers)}${p.trouble ? `<p class="warn" style="margin-top:10px">${esc(p.trouble)}</p>` : ''}<p class="saying" style="margin-top:8px;min-height:22px">${esc(p.saying)}</p>${heard(p)}</section>` : p.trouble || p.mic?.woe || p.speakers?.woe ? `<section class="panel">${woeLine(p.mic)}${woeLine(p.speakers)}${p.trouble ? `<p class="warn">${esc(p.trouble)}</p>` : ''}</section>` : ''}</div>
    ${list ? stopList(r) : ''}</div></div>${S.change ? changePanel() : ''}</div></div>`;
};
// Everything that changes how packing looks, in a panel where the list stands. The page beside it changes along.
const tiles = (key, now, l) => `<div class="looks">${l.map(([k, n, art, w]) => `<button data-${key}="${k}" aria-pressed="${now === k}"${w ? ` title="${w}"` : ''}>${art}<b>${n}</b></button>`).join('')}</div>`;
const changePanel = () => {
  const on = myCmds().map(c => c[0]), size = +pref('packSize') || 1, part = (t, html, why) => `<section>${headed(t, why)}${html}</section>`, ticks = l => `<div class="chips">${l.map(([d, n, is]) => `<button ${d} aria-pressed="${is}">${n}</button>`).join('')}</div>`;
  // A phone has the list below the group, or not at all.
  const spots = SMALL.matches ? [['', 'Below the group', listArt([[10, 12, 100, 24]], [], [42, 50, 58].map(y => [10, y, 100, 5]))], LISTS[2]] : LISTS, spot = SMALL.matches && pref('packList') !== 'none' ? '' : pref('packList');
  const links = [...(ALONE || S.far ? [] : [['monitors', 'Other monitors'], ['phone', 'Phone']]), ...(SMALL.matches && !S.far && mockup() ? [['practice="1"', 'New practice order']] : []), ['packplain', 'Put it back to normal']];
  return `<aside class="change" id="change" tabindex="-1" aria-label="Change this page"><header><h2>Change this page</h2><button class="btn go" data-packset>Done</button></header><div class="chin">
    ${part('Layout', lookTiles())}
    ${part('Size', `<div class="sizer"><button class="btn" data-packsize="-.1"${size <= .8 ? ' disabled' : ''}>Smaller</button><b aria-live="polite">${Math.round(size * 100)}%</b><button class="btn" data-packsize=".1"${size >= 1.5 ? ' disabled' : ''}>Bigger</button></div>`)}
    ${part('Show', ticks(['packFar', 'packPics', 'packWho', 'packSay', 'packWords', 'packVoice'].map(k => [`data-packtoggle="${k}"`, setBy.get(k).label, onPage(k)])))}
    ${part('Buttons', `${ticks(CMDS.map(([k, n]) => [`data-packbutton="${k}"`, n, on.includes(k)]))}`, 'Without its button, a command still works by voice.')}
    ${part('List', `${tiles('packlist', spot, spots)}${pref('packList') === 'none' ? '' : tiles('packsort', pref('packSort'), LISTSORTS)}${SETTINGS.includes(setBy.get('packOrder')) ? `<label for="set-packOrder">What comes first</label>${control(setBy.get('packOrder'))}` : ''}`, 'What comes first counts from the next time you start packing.')}
    ${part('Part numbers', partPanel('pp'), PARTWHY)}
    <div class="chlinks">${links.map(([k, t]) => `<button class="link" data-${k}>${t}</button>`).join('')}</div></div></aside>`;
};
// Packing starts with the sound on: the PC's own, or the phone's where the phone is what someone packs with.
const soundOn = async () => {
  if (!S.far) { S.voices ||= await invoke('voices'); if (S.voices.ready && !S.pack?.voice && !S.pack?.starting) await A.listen('1'); }
  else if (talks()) { if (!S.talk.on && !S.talk.busy && !S.pack?.listening) A.talk('1'); }
  else if (reads() && !S.aloud && !S.pack?.voice) { S.aloud = true; speakOut(S.pack?.saying); draw(); }
};
const PACKKEYS = ['packLook', 'packShows', 'packSize', 'packList', 'packSort', 'packFar', 'packPics', 'packWho', 'packSay', 'packWords', 'packVoice'];
Object.assign(A, {
  do: what => invoke('pack_do', { what }),
  async packthese(ids) { S.view = 'pack'; S.change = false; quiet(); draw(); await invoke('pack_start', { ids: ids === 'all' ? null : nums(ids) }); if (pref('bigScreen') === '1') invoke('screen_open', { id: null, on: true }).catch(e => say(String(e))); if (pref('autoVoice') === '1') await soundOn(); },
  // What turned on by itself turns off by itself, so that nothing keeps listening afterwards.
  async endpack() { S.change = false; await invoke('pack_end'); if (!S.far && pref('autoVoice') === '1' && (S.pack?.voice || S.pack?.starting)) await invoke('voice_off'); await reload(); await again(); },
  stop: i => invoke('pack_jump', { to: +i }),
  async getvoice() {
    S.got = [0, 1]; draw();
    try { await invoke('voice_fetch'); say('The voice is ready.'); } finally { S.got = null; S.voices = await invoke('voices'); draw(); }
    if (S.pack?.run && S.view === 'pack' && pref('autoVoice') === '1') await soundOn();
  },
  stopget: () => invoke('voice_stop'),
  async listen(on) { try { await invoke('voice_on', { listen: !!on }); } finally { S.pack = await invoke('pack_view'); draw(); } if (S.pack.run) await invoke('pack_do', { what: 'repeat' }); },
  async quiet() { await invoke('voice_off'); },
  async packshows(v) { const done = setting('packShows', v); draw(); await done; },
  // Opens the panel, or closes it.
  packset() {
    S.change = !S.change; draw();
    if (SMALL.matches) $('#main').scrollTop = 0;
    if (S.change) { $('#change')?.focus({ preventScroll: true }); soft(() => $('#change'), { opacity: 0, transform: 'translateX(14px)' }, { opacity: 1, transform: 'none' }); }
    else { document.querySelector('#main [data-packset]')?.focus({ preventScroll: true }); if (!SMALL.matches) soft(() => $('.stops'), { opacity: 0 }, { opacity: 1 }); }
  },
  async packsize(by) { const n = Math.round(Math.max(.8, Math.min(1.5, (+pref('packSize') || 1) + +by)) * 100) / 100, done = setting('packSize', `${n}`); draw(); await done; },
  // On a phone "below" is both of the sides, so the side that was picked for a big screen stays.
  async packlist(k) { if (SMALL.matches && !k && pref('packList') !== 'none') return; const done = setting('packList', k); draw(); await done; },
  async packsort(k) { const done = setting('packSort', k); draw(); await done; },
  async packtoggle(k) { const done = setting(k, onPage(k) ? '0' : '1'); draw(); await done; },
  async packbutton(k) { const l = myCmds().map(c => c[0]), done = setting('packButtons', CMDS.map(c => c[0]).filter(c => c === k ? !l.includes(k) : l.includes(c)).join()); draw(); await done; },
  async packplain() { for (const k of PACKKEYS) if (pref(k) !== setBy.get(k).start) await setting(k, setBy.get(k).start); await setting('packButtons', USUALCMDS); await keepColors({ ...colors(), layout: '' }); draw(); },
  packsay: text => invoke('pack_type', { text }),
  // The weight that is shown there is only an example.
  sayweight() { const w = $('#w'), t = $('#typed'); if (w) { w.scrollIntoView({ block: 'center' }); w.focus(); w.select(); } else if (t) { t.value = 'Change weight to '; t.focus(); } },
});
document.addEventListener('submit', guard(async e => {
  e.preventDefault();
  if (e.target.id !== 'type') return;
  const text = $('#typed').value; $('#typed').value = '';
  if (!text.trim()) return;
  // One word with a digit in it may be a code from a scanner.
  if (/^\S*\d\S*$/.test(text.trim()) && S.pack?.run?.mode !== 'finished' && (exactly(text) || orderOf(text) || S.pack.run.stops.some(s => toScan(s).some(t => isIt(s, t, text))))) await scan(text.trim());
  else await invoke('pack_type', { text });
}));
// Leaving the page closes the panel, and the group on the table stays in sight in the list.
let wasStop = '';
draw = (plain => () => {
  if (S.view !== 'pack') S.change = false;
  plain();
  const l = $('.stops'), b = l?.querySelector('[aria-current]'), key = b && !SMALL.matches ? `${b.dataset.stop}|${b.parentElement.className}` : '';
  if (key && key !== wasStop) { const a = b.getBoundingClientRect(), c = l.getBoundingClientRect(); if (a.top < c.top + 44 || a.bottom > c.bottom) l.scrollTop += a.top - c.top - 60; }
  wasStop = key;
})(draw);
document.addEventListener('keydown', e => { if (e.key === 'Escape' && S.change && S.view === 'pack' && !S.dialog) { e.preventDefault(); e.stopPropagation(); A.packset(); } }, true);
{
  // A scanner types a code much faster than a person does, and ends it with Enter.
  let got = '', last = 0;
  document.addEventListener('keydown', guard(async e => {
    if (S.view !== 'pack' || !S.pack?.run || S.pack.run.mode === 'finished' || S.dialog || e.ctrlKey || e.metaKey || e.altKey || e.target.matches('input,textarea,select')) return;
    if (e.timeStamp - last > 80) got = '';
    last = e.timeStamp;
    if (e.key.length === 1) { got += e.key; if (got.length > 1) e.preventDefault(); }
    else if (e.key === 'Enter' && got.length > 3) { e.preventDefault(); e.stopPropagation(); const code = got.trim(); got = ''; await scan(code); }
  }), true);
}

