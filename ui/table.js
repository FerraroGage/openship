'use strict';
const { invoke } = window.__TAURI__.core, { listen } = window.__TAURI__.event;
const esc = s => String(s ?? '').replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`);
const LABELS = { no: 'No labels yet', pricing: 'Getting the price', asking: 'Waiting for your yes', buying: 'Buying labels', printed: 'Labels printed', practice: 'Practice labels printed' };
// The list itself holds only what is read out. Part numbers are looked up once for each group.
let now = null, more = { at: '', things: [] };
// Photos for the board, by order and line. Each is asked for once.
const pics = new Map();
let items = [], orders = [];
async function boardPics(p) {
  [items, orders] = await Promise.all([invoke('items'), invoke('orders_now')]);
  for (const s of p.run.stops) {
    const o = orders.find(o => o.id === s.boxes[0]?.id);
    s.things.forEach(async (t, k) => {
      const key = `${s.key}|${k}`, n = o ? o.lines.findIndex(l => l.name === t.name && l.options === t.options && l.sku === t.sku) : -1, i = items.find(i => i.id === (t.item || o?.lines[n]?.item));
      if (pics.has(key)) return;
      pics.set(key, '');
      const own = i?.photo && i.photo !== 'none' ? await invoke('photo', { id: i.id }).catch(() => null) : null, url = own || (n >= 0 ? await invoke('line_photo', { id: o.id, n }).catch(() => null) : null);
      if (url) { pics.set(key, url); if (now) show(now); }
    });
  }
}
const pic = (s, k) => { const u = pics.get(`${s.key}|${k}`), t = s.things[k]; return `<span class="pic${u ? ' has' : ''}" aria-hidden="true">${u ? `<img src="${esc(u)}" alt="">` : partArt({ name: t.name, kind: t.kind })}</span>`; };
// What this screen shows can be changed here too.
const tabs = p => `<nav class="tnav">${[['board', 'Board'], ['list', 'Big list']].map(([k, t]) => `<button data-show="${k}" aria-pressed="${(p?.second || 'board') === k}">${t}</button>`).join('')}</nav>`;
document.addEventListener('click', e => { const b = e.target.closest('[data-show]'); if (b) invoke('set', { key: 'secondShows', value: b.dataset.show }); });
async function lookUp(s) {
  const at = s.key, id = s.boxes[0]?.id;
  more = { at, things: [] };
  const [items, orders] = await Promise.all([invoke('items'), invoke('orders_now')]), lines = orders.find(o => o.id === id)?.lines || [];
  const things = s.things.slice(0, 6).map(t => {
    const l = lines.find(l => l.name === t.name && l.options === t.options && l.sku === t.sku), i = items.find(i => i.id === (t.item || l?.item));
    return { partNo: i?.partNo || '' };
  });
  if (more.at === at) { more = { at, things }; show(now); }
}
// New orders that could be added, in the words that add them.
const news = p => { const { same = 0, others = 0 } = p.fresh || {}, n = same + others; return !n || p.run.quote || p.run.mode === 'paused' ? '' : `<p class="warn">${n} new ${n === 1 ? 'order' : 'orders'}${same ? `, ${same} for this group` : ''}. Say “add ${n === 1 ? 'it' : 'them'}”.</p>`; };
function show(p) {
  now = p;
  const r = p?.run, s = r && r.mode !== 'finished' && r.stops[r.at], m = document.getElementById('main');
  if (r && r.stops.some(s => s.things.some((_, k) => !pics.has(`${s.key}|${k}`)))) boardPics(p).catch(() => {});
  if (r && (p.second || 'board') === 'board') {
    const had = [...m.querySelectorAll('.bcol>ul')].map(u => u.scrollTop);
    m.className = 'boards';
    m.innerHTML = tabs(p) + board(p, { pic }) + `<p class="say">${esc(p.saying)}</p>`;
    m.querySelectorAll('.bcol>ul').forEach((u, n) => { u.scrollTop = had[n] || 0; });
    return;
  }
  m.className = '';
  if (!s) { m.innerHTML = `<div class="things"><h1>${r ? (r.stops.every(x => x.done) ? 'All packed' : 'End of the list') : 'Ready when you are'}</h1><p class="where" style="margin-top:2vh">${r ? esc(p.saying) + news(p) : 'Press Start packing on the other screen.'}</p></div>`; return; }
  if (more.at !== s.key) lookUp(s).catch(() => {});
  m.innerHTML = `${tabs(p)}<div class="where"><span>Group ${r.at + 1} of ${r.stops.length}</span><span>${r.mode === 'paused' ? 'Paused' : LABELS[s.labels]}</span></div>
    <h1>${s.boxes.length === 1 ? `Order ${esc(s.boxes[0].no)}` : `${s.boxes.length} boxes, all the same`}</h1>
    <ul class="things${s.things.length > 2 ? ' many' : ''}${s.things.some((_, k) => pics.get(`${s.key}|${k}`)) ? ' pics' : ''}">${s.things.slice(0, 6).map((t, n) => { const x = more.things[n], photo = pics.get(`${s.key}|${n}`), pn = t.partNo || x?.partNo || t.sku; return `<li><span class="n">${t.count}</span>${photo ? `<img src="${esc(photo)}" alt="">` : '<i></i>'}<div><span class="t">${esc(t.name)}</span>${pn ? `<strong>${esc(pn)}</strong>` : ''}${t.options ? `<span class="dim">${esc(t.options)}</span>` : ''}</div>${t.place ? `<span class="p">${esc(t.place)}</span>` : ''}</li>`; }).join('')}${s.things.length > 6 ? `<li><span></span><i></i><strong>and ${s.things.length - 6} more on the other screen</strong></li>` : ''}</ul>
    ${r.quote ? `<p class="warn">${r.quote.rates.length} ${r.quote.rates.length === 1 ? 'label' : 'labels'} for $${(r.quote.total / 100).toFixed(2)}. Say “pay for the labels” or “cancel”.</p>` : r.mode === 'paused' ? '<p class="warn">Say “keep going” when you’re back.</p>' : `<p class="say">${esc(p.saying)}</p>`}${news(p)}
    <p class="hint">${['print labels', 'next one', 'skip this one', 'go back', 'say that again', 'pause'].map(w => `<span>“${w}”</span>`).join('')}</p>`;
}
listen('pack', e => show(e.payload));
invoke('pack_view').then(show);
