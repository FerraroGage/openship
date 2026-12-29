'use strict';
// The packing screens. table.html shows the same thing bigger, for the second monitor.
const LABELS = { no: 'No labels yet', pricing: 'Getting the price…', asking: 'Waiting for your yes', buying: 'Buying labels…', printed: 'Labels printed', practice: 'Practice labels printed' };
// The product behind a line on the packing list, when there is one.
const itemOf = (s, t) => find(t.item) || find(S.orders.find(o => o.id === s.boxes[0]?.id)?.lines.find(l => l.name === t.name && l.options === t.options && l.sku === t.sku)?.item);
// What was scanned for the group on the table: which parts were right, and the last one that wasn't.
S.scan = { key: '', right: new Set(), bad: '', stop: -1 };
const scanOf = s => { const k = S.pack?.run ? `${S.pack.run.at}|${s.key}` : ''; if (S.scan.key !== k) S.scan = { key: k, right: new Set(), bad: '', stop: -1 }; return S.scan; };
const isPart = (s, t, code) => { const i = itemOf(s, t); return [t.partNo, t.sku, ...(i ? numbersOf(i) : [])].some(n => n && bare(n) === bare(code)); };
const scan = async code => {
  const r = S.pack.run, s = r.stops[r.at], now = scanOf(s), hits = s.things.map((t, i) => i).filter(i => isPart(s, s.things[i], code));
  let what = 'unknown', item = 0;
  now.bad = ''; now.stop = -1;
  if (hits.length) { hits.forEach(i => now.right.add(i)); what = now.right.size === s.things.length ? 'all' : 'right'; }
  else {
    const i = exactly(code);
    now.stop = r.stops.findIndex((x, n) => n !== r.at && !x.done && x.things.some(t => isPart(x, t, code)));
    if (i || now.stop >= 0) { what = 'wrong'; item = i?.id || 0; now.bad = `That’s another part: ${i ? i.name : r.stops[now.stop].things.find(t => isPart(r.stops[now.stop], t, code)).name}. It doesn’t go in this box.`; }
    else now.bad = `No part here has the code ${code}.`;
  }
  draw();
  await invoke('pack_scan', { what, item });
};
const scanLine = s => { const n = scanOf(s); return n.bad ? `<p class="wrong" role="alert">${icon('close')}<span>${esc(n.bad)}</span>${n.stop >= 0 ? `<button class="btn" data-stop="${n.stop}">Go to its group</button>` : ''}</p>` : ''; };
const thingPic = (s, k, size) => { const t = s.things[k], o = S.orders.find(o => o.id === s.boxes[0]?.id), n = o ? o.lines.findIndex(l => l.name === t.name && l.options === t.options && l.sku === t.sku) : -1; return n >= 0 ? linePhoto(o, n, size) : photoOf(find(t.item) || { name: t.name }, size); };
const things = s => `<ul class="things${s.things.length > 2 ? ' many' : ''}">${s.things.map((t, k) => { const i = itemOf(s, t), pn = t.partNo || i?.partNo || t.sku; return `<li><span class="n${scanOf(s).right.has(k) ? ' ok' : ''}">${t.count}${scanOf(s).right.has(k) ? icon('check') : ''}</span>${thingPic(s, k, 'xl')}<div><span class="t">${esc(t.name)}</span>${pn ? `<strong class="text">${esc(pn)}</strong>` : ''}${t.options ? `<span class="t opts">${esc(t.options)}</span>` : ''}<span class="dim st">${esc([i?.brand && !t.name.toLowerCase().includes(i.brand.toLowerCase()) ? i.brand : '', i ? `${i.count.toLocaleString()} in stock` : ''].filter(Boolean).join(', '))}</span></div>${t.place ? `<span class="p">${esc(t.place)}</span>` : ''}</li>`; }).join('')}</ul>`;
const partsWeigh = s => { const o = S.orders.find(o => o.id === s.boxes[0]?.id), w = o && weighs(o).oz; return w ? `. The parts alone weigh ${weightShown(w)}` : ''; };
const shopOfBox = b => shopOf(S.orders.find(o => o.id === b.id) || b);
const title = s => s.boxes.length === 1 ? `Order ${esc(s.boxes[0].no)}` : `${s.boxes.length} orders, all the same`;
const CMDS = [['next', 'Next', '“next one”'], ['back', 'Back', '“go back”'], ['skip', 'Skip', '“skip this one”'], ['repeat', 'Say again', '“say that again”']];
const cmds = p => {
  const r = p.run, s = r.stops[r.at], paused = r.mode === 'paused';
  const main = r.quote ? `<button class="btn go" data-do="buy">Buy for ${money(r.quote.total)}<small>“pay for the labels”</small></button><button class="btn" data-do="cancel">Don’t buy<small>“cancel”</small></button>`
    : `<button class="btn go" data-do="print"${paused || ['pricing', 'buying'].includes(s.labels) ? ' disabled' : ''}>${['printed', 'practice'].includes(s.labels) ? 'Print again' : `Print label${s.boxes.length > 1 ? 's' : ''}`}<small>“print labels”</small></button>`;
  return `<div class="cmds">${main}${CMDS.map(([k, t, w]) => `<button class="btn" data-do="${k}"${paused ? ' disabled' : ''}>${t}<small>${w}</small></button>`).join('')}<button class="btn" data-do="${paused ? 'continue' : 'pause'}">${paused ? 'Continue<small>“keep going”</small>' : 'Pause<small>“pause”</small>'}</button></div>`;
};
const heard = p => p.heard.length ? p.heard.slice(0, 3).map(h => `<p class="said ${h.did}"><b>“${esc(h.text)}”</b>${h.did === 'nothing' ? '<span class="dim sm">not for me</span>' : h.did === 'helper' ? `<span class="dim sm">${p.thinking && h === p.heard[0] ? 'asking the helper…' : 'helper'}</span>` : ''}</p>`).join('') : '';

const voiceCard = () => {
  const v = S.voices, p = S.pack;
  if (!v) return '<section class="panel"><h2>Voice</h2><p class="dim">Looking…</p></section>';
  if (S.got) return `<section class="panel"><h2>Getting the voice files</h2><div class="bar"><i id="gotbar" style="width:${S.got[0] / S.got[1] * 100}%"></i></div><p class="dim sm" id="gottext">${Math.round(S.got[0] / 1e6)} of ${Math.round(S.got[1] / 1e6)} MB</p><div class="acts"><button class="btn" data-stopget>Stop</button></div></section>`;
  if (!v.ready) return `<section class="panel"><h2>Pack with your voice</h2><p class="dim" style="margin-top:4px">It reads out what goes in each box and listens for your commands. Everything runs on this computer. Get the files once, ${v.megabytes} MB.</p><div class="acts"><button class="btn go" data-getvoice>Download</button></div></section>`;
  const on = p?.voice;
  return `<section class="panel"><div class="split"><h2>Voice</h2>${on ? `<button class="btn" data-quiet>Turn off</button>` : ''}</div>
    <p class="dim" style="margin-top:4px">${p?.starting ? 'Starting…' : on ? (p.listening ? 'On, and listening.' : 'Reading out loud, not listening.') : 'Reads out what to pack and listens for commands.'}</p>${p ? woeLine(p.mic) + woeLine(p.speakers) : ''}
    ${on || p?.starting ? '' : '<div class="acts"><button class="btn go" data-listen="1">Turn on</button><button class="btn" data-listen="">Only read out loud</button></div>'}
    <p class="sm" style="margin-top:12px"><button class="link" data-view="set">More voice settings</button></p></section>`;
};
// The board, with this app's own pictures and icons.
const packBoard = p => board(p, { pic: thingPic, mark: b => logo(shopOfBox(b)) });
const extras = () => `<section class="panel"><h2>Two monitors and phone</h2><p class="dim" style="margin-top:4px">Pack on one monitor and see everything that’s ready, printed and packed on the other. Or carry the list on your phone.</p><div class="acts"><button class="btn" data-monitors>${icon('screen')}Two monitors</button><button class="btn" data-phone>${icon('phone')}Link a phone</button></div></section>`;
V.pack = () => {
  const p = S.pack, r = p?.run;
  if (!r) {
    const wait = S.orders.filter(o => o.status === 'ready' && !o.packed), n = new Set(wait.map(o => o.key)).size;
    return `<div class="page"><div class="head"><h1>Pack</h1><span class="grow"></span>${practiceBtn()}</div><div class="ready"><section class="panel hero"><div><strong>${wait.length}</strong><p>${wait.length === 1 ? 'order' : 'orders'} to pack${n && n < wait.length ? `, in ${n} groups` : ''}</p></div>${wait.length ? '<button class="btn go" data-packthese="all">Start packing</button>' : S.orders.length ? '<button class="btn" data-view="orders">See orders</button>' : '<button class="btn go" data-samples="1">Use sample orders</button>'}</section>${voiceCard()}${extras()}
      <section class="panel" style="grid-column:span 2"><div class="split"><h2>What you can say</h2><button class="btn" data-guide>See everything</button></div><div class="two2" style="margin-top:8px;gap:4px 24px">${[['Print labels', 'prints for the whole group'], ['Next one', 'marks it packed and goes on'], ['Skip this one', 'leaves it for the end'], ['Go back', 'to the one before'], ['Pause, then keep going', 'stops until you’re back'], ['Say that again', 'reads it out once more'], ['It weighs twelve ounces', 'sets the weight of the box'], ['Where are the drain pumps?', 'finds a part or an order'], ['How many are left?', 'counts what’s still to pack'], ['Or scan a part', 'checks that it’s the right one'], ['Pay for the labels', 'only works right after a price is read out']].map(([a, b]) => `<p><b>${a}</b> <span class="dim">${b}</span></p>`).join('')}</div></section></div></div>`;
  }
  const s = r.stops[r.at], left = sum(r.stops.filter(x => !x.done).map(x => x.boxes.length));
  const now = r.mode === 'finished' || !s ? `<section class="now"><div class="see"><h2 class="x">${left ? 'End of the list' : 'All packed'}</h2><p>${left ? `${many(r.stops.filter(x => !x.done).length, 'group')} left for later.` : 'Everything on this list is done.'}</p>${offer(p)}<div class="acts">${left ? '<button class="btn go" data-do="back">Go back to them</button>' : ''}<button class="btn${left ? '' : ' go'}" data-endpack>Finish</button></div></div></section>`
    : `<section class="now"><div class="see"><div class="where"><span>Group ${r.at + 1} of ${r.stops.length}</span><span>${r.mode === 'paused' ? 'Paused' : LABELS[s.labels]}${r.quote?.service ? `, ${esc(r.quote.service)}` : ''}</span></div>${offer(p)}<h2 class="x">${title(s)}</h2>${scanLine(s)}${things(s)}
      <div class="split" style="justify-content:flex-start;flex-wrap:wrap"><label for="w">Weight</label><input id="w" data-weigh="${esc(s.key)}" inputmode="decimal" style="width:90px" value="${weightBox(s.parcel?.ounces)}"><span class="dim">${inGrams() ? 'grams' : 'ounces'}${s.parcel ? `, in a ${sizeBox(s.parcel.long)} × ${sizeBox(s.parcel.wide)} × ${sizeBox(s.parcel.high)} ${inCm() ? 'cm' : 'in'} box` : ` for each box${partsWeigh(s)}`}</span></div>
      <div class="boxes sm">${s.boxes.slice(0, 8).map(b => `<span class="at">${logo(shopOfBox(b))}<span>${esc(b.no)} <span class="dim">${esc(b.name)}</span></span></span>`).join('')}${s.boxes.length > 8 ? `<span class="dim">and ${s.boxes.length - 8} more</span>` : ''}</div></div>${cmds(p)}</section>`;
  const onBoard = pref('packShows') === 'board';
  return `<div class="col"><div class="head"><h1>Pack</h1><div class="views wide" role="group" aria-label="What to show">${[['', 'Now'], ['board', 'Board']].map(([k, t]) => `<button data-packshows="${k}" aria-pressed="${onBoard === !!k}">${t}</button>`).join('')}</div><span class="dim">${left ? `${many(left, 'order')} left` : ''}</span><span class="grow"></span>${practiceBtn()}<button class="btn" data-monitors>${icon('screen')}Two monitors</button><button class="btn" data-phone>${icon('phone')}Phone</button><button class="btn" data-endpack>Stop packing</button></div>
    <div class="pack${onBoard ? ' boarded' : ''}"><div class="col" style="grid-template-rows:minmax(0,1fr) auto">${onBoard ? packBoard(p) : now}<section class="panel"><div class="voicebar"><span class="mic${p.listening ? ' on' : ''}" title="${esc(p.mic?.name || '')}">${icon('mic')}</span>${p.voice ? (p.listening ? '<div class="lvl" role="presentation"><i id="lvl"></i></div>' : '<span class="grow dim nw">Reading out loud, not listening</span>') : `<span class="grow dim nw">${p.starting ? 'Starting the voice…' : 'The voice is off'}</span>`}
      ${S.voices && !S.voices.ready ? '<button class="btn" data-endpack>Set up voice</button>' : p.starting ? '' : p.listening ? '<button class="btn" data-quiet>Turn off</button>' : '<button class="btn" data-listen="1">Turn on voice</button>'}<button class="btn" data-guide>What to say</button><form id="type" style="flex:1 1 170px"><input id="typed" placeholder="Or type it" aria-label="Type a command or a question" autocomplete="off"></form></div>
      ${woeLine(p.mic)}${woeLine(p.speakers)}${p.trouble ? `<p class="warn" style="margin-top:10px">${esc(p.trouble)}</p>` : ''}<p style="margin-top:8px;min-height:22px">${esc(p.saying)}</p>${heard(p)}</section></div>
    ${onBoard ? '' : `<aside class="pane stops">${r.stops.map((x, i) => `<button data-stop="${i}"${i === r.at && r.mode !== 'finished' ? ' aria-current="true"' : ''}><span class="n">${x.done ? `<span class="dn">${icon('check')}</span>` : x.boxes.length}</span><span>${x.things.map(t => `${t.count > 1 ? `${t.count} × ` : ''}${esc(t.name)}`).join(', ')}<small>${x.done ? 'Packed' : x.skipped ? 'Left for later' : x.boxes.length === 1 ? esc(x.boxes[0].name) : `${x.boxes.length} boxes`}</small></span></button>`).join('')}</aside>`}</div></div>`;
};
D.phone = d => `<h2>Link a phone</h2>${d.code ? `<div class="qr">${d.code}<div><p>Point your phone’s camera at the code. It has to be on the same Wi-Fi as this computer.</p><p class="dim sm" style="margin-top:8px">Windows may ask whether to allow OpenShip on your network. Pick private networks.</p></div></div><p class="dim sm" style="margin-top:12px">It opens a simple packing page, with a link to the whole app. The address works on another computer too: <span class="text">${esc(d.url)}</span></p><p class="dim sm" style="margin-top:8px">It can’t buy labels${pref('phoneAddresses') === '1' ? '' : ', and it doesn’t show buyers’ streets or phone numbers'}. The link stays the same until you turn it off, so only give it to people you trust.</p>` : `<p class="dim">${esc(d.bad || 'One moment…')}</p>`}<div class="acts"><button class="btn go" data-shut>Done</button>${d.code ? '<button class="btn" data-unphone>Turn the link off</button>' : ''}</div>`;
// Two monitors: what each one shows. The little screens are pictures of that.
D.monitors = () => {
  const m = S.monitors || {}, one = (key, mine, all) => all.map(([v, t, d]) => `<button class="mon" data-${key.toLowerCase()}="${v}" aria-pressed="${mine === v}"><span class="scr ${d}" aria-hidden="true">${d === 'b' ? '<i></i><i></i><i></i>' : '<i></i>'}</span>${t}</button>`).join('');
  return `<h2>Two monitors</h2><p class="dim">${m.count > 1 ? 'Windows shows a second monitor. The packing screen fills it.' : 'Windows shows one monitor right now. The packing screen opens as a window, and you can drag it anywhere.'}</p>
    <div class="mons"><section><h3>This monitor</h3>${one('packShows', pref('packShows'), [['', 'The group on the table', 'g'], ['board', 'The board', 'b']])}</section><section><h3>The other monitor</h3>${one('secondShows', pref('secondShows'), [['list', 'The group, in big letters', 'g'], ['board', 'The board', 'b']])}</section></div>
    <p class="dim sm">The board shows what’s ready to ship, what has its label, and what’s packed. It changes as you talk.</p>
    <div class="acts">${m.open ? '<button class="btn go" data-shut>Done</button><button class="btn" data-screen="">Close the other screen</button>' : '<button class="btn go" data-screen="1">Open the other screen</button><button class="btn" data-shut>Done</button>'}</div>`;
};
Object.assign(A, {
  do: what => invoke('pack_do', { what }),
  async packthese(ids) { S.view = 'pack'; quiet(); draw(); await invoke('pack_start', { ids: ids === 'all' ? null : nums(ids) }); if (pref('bigScreen') === '1') invoke('big_screen', { open: true }).catch(e => say(String(e))); S.voices ||= await invoke('voices'); if (S.voices.ready && !S.pack?.voice && pref('autoVoice') === '1') await A.listen('1'); },
  async endpack() { await invoke('pack_end'); await reload(); await again(); },
  stop: i => invoke('pack_jump', { to: +i }),
  async getvoice() {
    S.got = [0, 1]; draw();
    try { await invoke('voice_fetch'); say('The voice is ready.'); } finally { S.got = null; S.voices = await invoke('voices'); draw(); }
  },
  stopget: () => invoke('voice_stop'),
  async listen(on) { try { await invoke('voice_on', { listen: !!on }); } finally { S.pack = await invoke('pack_view'); draw(); } if (S.pack.run) await invoke('pack_do', { what: 'repeat' }); },
  async quiet() { await invoke('voice_off'); },
  async screen(on) { S.monitors = { ...S.monitors, open: await invoke('big_screen', { open: !!on }) }; if (S.dialog?.kind === 'monitors') draw(); },
  async packshows(v) { const done = setting('packShows', v); draw(); await done; },
  async secondshows(v) { const done = setting('secondShows', v); draw(); await done; },
  async monitors() { S.dialog = { kind: 'monitors' }; S.monitors = await invoke('monitors'); draw(); },
  async phone() { S.dialog = { kind: 'phone' }; draw(); try { Object.assign(S.dialog, await invoke('phone_on')); } catch (e) { S.dialog.bad = String(e); } draw(); },
  async unphone() { await invoke('phone_off'); A.shut(); },
});
document.addEventListener('submit', guard(async e => {
  e.preventDefault();
  if (e.target.id !== 'type') return;
  const text = $('#typed').value; $('#typed').value = '';
  if (!text.trim()) return;
  // One word with a digit in it may be a code from a scanner.
  if (/^\S*\d\S*$/.test(text.trim()) && S.pack?.run?.mode !== 'finished' && (exactly(text) || S.pack.run.stops.some(s => s.things.some(t => isPart(s, t, text))))) await scan(text.trim());
  else await invoke('pack_type', { text });
}));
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

