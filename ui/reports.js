'use strict';
// Reports. Every number here is worked out from the orders and products on this computer, by plain rules. Where there
// isn't enough to go on, it says so and shows no number.
Object.assign(S, { spanFrom: '', spanTo: '', partBy: 'gain', shipBy: 'carrier', allReorder: false, supplier: '' });
const WINDOW = 90, LITTLE = 14;

// Orders that count.
const dayStart = d => { const x = new Date(d); x.setHours(0, 0, 0, 0); return x; };
const addDays = (d, n) => { const x = new Date(d); x.setDate(x.getDate() + n); return x; };
// What each order comes to, worked out once for each new list of orders or products.
let figured = {};
const FACTS = () => {
  if (figured.orders === S.orders && figured.items === S.items && figured.n === S.orders.length) return figured;
  const items = new Map(S.items.map(i => [i.id, i])), price = new Map(S.items.map(i => [i.id, +i.cost > 0 ? cents(i.cost) : null])), all = [], again = [];
  let first = Infinity;
  for (const o of S.orders) {
    const t = Date.parse(o.placed); if (!t) continue;
    if (t < first) first = t;
    let cost = 0; const lines = o.lines.map(l => { const i = items.get(l.item), c = price.get(l.item) ?? null; cost = cost == null || c == null ? null : cost + c * l.count; return { l, i, n: l.count, t: l.count * l.price, c: c == null ? null : c * l.count, k: i ? String(i.id) : squash(partOf(l)) || l.name }; });
    // A replacement isn't a sale. It only costs something.
    (o.resend ? again : all).push({ o, t, shop: shopOf(o), sold: o.status !== 'cancelled' && !o.refunded, lines, cost: lines.length ? cost : null, post: ['bought', 'moved'].includes(o.label.state) || o.store === 'sample' && o.status === 'shipped' ? o.label.cost : 0 });
  }
  return figured = { orders: S.orders, items: S.items, n: S.orders.length, all, again, first };
};
const counted = () => FACTS().all.map(f => f.o);

// Sales added up by part, brand or type. What isn't known about even one of them isn't shown as a sum.
const tally = (list, by) => {
  const m = new Map();
  for (const f of list) if (f.sold) for (const x of f.lines) {
    const k = by(x); let r = m.get(k); if (!r) m.set(k, r = { k, i: x.i, l: x.l, n: 0, t: 0, c: 0, orders: 0 });
    r.n += x.n; r.t += x.t; r.c = r.c == null || x.c == null ? null : r.c + x.c; r.orders++;
  }
  for (const r of m.values()) { r.gain = r.c == null ? null : r.t - r.c; r.margin = r.gain == null || !r.t ? null : r.gain / r.t; }
  return [...m.values()];
};

// "Drain pump" as "Drain pumps". The same rules as in pack.rs, for the words that types of parts are made of.
const plural = s => s.replace(/([a-z]+)(?=[^a-z]*$)/i, w => /(ss|x|z|ch|sh)$/i.test(w) ? `${w}es` : /s$|hardware$|tubing$|wiring$/i.test(w) ? w : /[^aeiou]y$/i.test(w) ? `${w.slice(0, -1)}ies` : /^(shelf|half)$/i.test(w) ? `${w.slice(0, -1)}ves` : `${w}s`);

// What to order: how fast each part sold lately, set against what is on the shelf and not promised to an order yet.
const reorder = () => {
  const F = FACTS(), now = Date.now(), days = Math.min(WINDOW, Math.floor((now - F.first) / 864e5));
  if (!(days >= LITTLE)) return { days: Math.max(0, days || 0), few: true, rows: [] };
  const n = new Map(), need = new Map(), add = (m, x) => m.set(x.i.id, (m.get(x.i.id) || 0) + x.n);
  // A kit that sells is its parts that sell.
  const each = x => isKit(x.i) ? x.i.kit.map(p => ({ i: find(p.item), n: p.count * x.n })).filter(p => p.i) : [x];
  for (const f of F.all) for (const l of f.lines) if (l.i) for (const x of each(l)) { if (f.sold && f.t >= now - days * 864e5) add(n, x); if (['ready', 'hold'].includes(f.o.status)) add(need, x); }
  const cover = +pref('coverDays') || 30, rows = [];
  for (const i of S.items) {
    if (isKit(i)) continue;
    const sold = n.get(i.id) || 0, wants = need.get(i.id) || 0, left = i.count + onWay(i.id) - wants, rate = sold / days;
    // One sale says little, so then it only counts when there is nothing left.
    if (left >= 0 && (sold < 2 && !(sold && !left))) continue;
    const order = Math.ceil(rate * cover - left); if (order <= 0) continue;
    rows.push({ i, sold, wants, left, week: rate * 7, lasts: left <= 0 ? 0 : left / rate, order, cost: +i.cost > 0 ? cents(i.cost) * order : null });
  }
  return { days, cover, rows: rows.sort((a, b) => a.lasts - b.lasts || a.left - b.left || b.week - a.week) };
};
// Only what comes from the supplier that is picked.
const theirs = x => !S.supplier || x.i.supplier === S.supplier;
// Runs out within so many days, going by the same sales.
const runOut = r => ({ out: r.rows.filter(x => x.left <= 0).length, soon: r.rows.filter(x => x.left > 0 && x.lasts <= 14).length });
const slowParts = () => {
  const F = FACTS(), since = Date.now() - WINDOW * 864e5, last = new Map();
  for (const f of F.all) if (f.o.status !== 'cancelled') for (const x of f.lines) if (x.i && f.t > (last.get(x.i.id) || 0)) last.set(x.i.id, f.t);
  const rows = S.items.filter(i => i.count > 0 && !(last.get(i.id) > since)).map(i => ({ i, tied: +i.cost > 0 ? cents(i.cost) * i.count : null, last: last.get(i.id) })).sort((a, b) => (b.tied || 0) - (a.tied || 0) || b.i.count - a.i.count);
  return { rows, tied: sum(rows.map(r => r.tied || 0)), unknown: rows.filter(r => r.tied == null).length, short: F.first > since };
};
// How long packing took. A group's time runs from the group before it, or from its own labels when it was the first
// after a break. More than 20 minutes in between is a break and not packing.
const packingOf = p => {
  const m = new Map(), BREAK = 20 * 6e4;
  let n = 0;
  for (const f of FACTS().all) { const t = localTime(f.o.packedAt); if (!(t >= p.from && t <= p.to)) continue; n++; const g = m.get(t) || { t, n: 0, label: 0 }; g.n++; g.label = Math.max(g.label, localTime(f.o.label.at) || 0); m.set(t, g); }
  let timed = 0, ms = 0, was = 0;
  for (const g of [...m.values()].sort((a, b) => a.t - b.t)) { const from = g.t - was <= BREAK ? was : g.label <= g.t && g.t - g.label <= BREAK ? g.label : 0; if (from) { timed += g.n; ms += g.t - from; } was = g.t; }
  return { n, timed, each: timed ? ms / timed : 0 };
};
// The rest is only for the page itself, so its short names stay in here.
{
// The days that are looked at, and as many days before them.
const period = () => {
  const now = new Date(), today = dayStart(now), n = S.span;
  let from, to = now, name;
  if (n === 'year') { from = new Date(now.getFullYear(), 0, 1); name = 'this year'; }
  else if (n === 'own') {
    from = S.spanFrom ? new Date(`${S.spanFrom}T00:00`) : addDays(today, -29); to = S.spanTo ? new Date(Math.min(addDays(new Date(`${S.spanTo}T00:00`), 1) - 1, now)) : now;
    if (from > to) from = dayStart(to);
    name = `from ${nice(from)} to ${nice(to)}`;
  } else { from = addDays(today, 1 - n); name = `in the last ${n} days`; }
  const days = Math.round((dayStart(to) - dayStart(from)) / 864e5) + 1, back = d => n === 'year' ? new Date(new Date(d).setFullYear(now.getFullYear() - 1)) : addDays(d, -days);
  return { from: +from, to: +to, days, name, was: [+back(from), +back(to)], than: n === 'year' ? 'the same days last year' : days === 1 ? 'the day before' : `the ${days} days before` };
};
const within = (from, to, of = 'all') => FACTS()[of].filter(f => f.t >= from && f.t <= to);
const feePart = (k, shop) => { const v = parseFloat(pref(`${k}_${shop}`)); return v >= 0 ? v : null; };
// What the store keeps of an order, in cents: a part of it, and a fixed amount. Nothing is known until one is filled in.
const feeOf = (shop, total = 0) => { const p = feePart('fee', shop), each = feePart('each', shop) || null; return p == null && each == null ? null : total * (p || 0) / 100 + (each || 0); };
// The replacements of those days are taken off too: the parts in them, and their postage.
const figuresOf = (list, again = []) => {
  const extra = again.filter(f => f.sold);
  const ok = list.filter(f => f.sold), known = ok.filter(f => f.cost != null);
  const s = { orders: ok.length, sales: 0, cost: 0, post: 0, left: 0, fees: 0, known: known.length, all: 0, sent: 0, again: extra.length, lost: sum(extra.map(f => (f.cost || 0) + f.post)) };
  for (const f of ok) { s.sales += f.o.total; s.post += f.post; }
  for (const f of known) { s.all += f.o.total; s.sent += f.post; s.cost += f.cost; s.left += f.o.total - f.cost - f.post; s.fees += feeOf(f.shop, f.o.total) || 0; }
  if (known.length) for (const f of extra) { s.sent += f.post; s.cost += f.cost || 0; s.left -= (f.cost || 0) + f.post; }
  s.post += sum(extra.map(f => f.post));
  s.average = ok.length ? s.sales / ok.length : 0; s.after = s.left - s.fees;
  return s;
};
const shipping = p => {
  const m = new Map(), all = { n: 0, paid: 0, post: 0, days: [], bad: 0 }, by = S.shipBy === 'service' ? o => o.label.service || '' : o => CARRIERS[carrierOf(o.label.carrier)] || o.label.carrier;
  let late = 0, sent = 0;
  for (const f of FACTS().all) {
    const { o } = f; if (o.status !== 'shipped') continue;
    const at = localTime(o.shippedAt) || localTime(o.label.at); if (!(at >= p.from && at <= p.to)) continue;
    if (o.due) { sent++; if (at > Date.parse(o.due)) late++; }
    const k = by(o); if (!k) continue;
    const c = m.get(k) || { k, n: 0, paid: 0, post: 0, days: [], bad: 0 }, t = o.track, there = t?.state === 'delivered' && localTime(t.at), due = t?.due && new Date(`${t.due}T23:59`);
    for (const x of [c, all]) { x.n++; if (f.post) { x.paid++; x.post += f.post; } if (there > at) x.days.push((there - at) / 864e5); if (t?.state === 'problem' || due && (there || (t.state !== 'delivered' && Date.now())) > due) x.bad++; }
    m.set(k, c);
  }
  return { rows: [...m.values()].sort((a, b) => b.n - a.n), all, late, sent };
};
const backs = list => {
  const m = new Map();
  for (const f of list) for (const x of f.lines) { const r = m.get(x.k) || { k: x.k, i: x.i, l: x.l, orders: 0, gone: 0, back: 0 }; r.orders++; if (f.o.refunded) r.back++; else if (f.o.status === 'cancelled') r.gone++; m.set(x.k, r); }
  return [...m.values()].filter(r => r.gone + r.back).sort((a, b) => b.gone + b.back - a.gone - a.back || (b.gone + b.back) / b.orders - (a.gone + a.back) / a.orders);
};

// Where a dollar goes, for the orders whose costs are all known. Nothing is drawn when they came to a loss.
const whereTo = (now, fees) => {
  const v = [['Parts', now.cost, 'm1'], ['Postage', now.sent, 'm2'], ['Store fees', fees ? now.fees : 0, 'm3'], ['Left', fees ? now.after : now.left, 'm4']].filter(x => x[1] > 0);
  if (!now.known || (fees ? now.after : now.left) <= 0 || v.length < 2) return '';
  // Whole cents that come to 100: the ones that lose the most by rounding down get what is left over.
  const all = sum(v.map(x => x[1])), share = v.map(x => Math.floor(x[1] / all * 100)), rest = v.map((x, n) => [x[1] / all * 100 - share[n], n]).sort((a, b) => b[0] - a[0]);
  for (let n = 100 - sum(share); n > 0; n--) share[rest[n - 1][1]]++;
  v.forEach((x, n) => { x[3] = share[n]; });
  return `<h3 style="margin-top:16px">Where each dollar goes</h3><div class="dollar" role="img" aria-label="${v.map(x => `${x[0]} ${x[3]} cents`).join(', ')}">${v.map(([k, x, c, n]) => `<i style="flex-grow:${x};background:var(--${c})" data-tip="${k}: ${whole(x)}, ${n} cents of each dollar"></i>`).join('')}</div><ul class="key row">${v.map(([k, x, c, n]) => `<li><i style="--c:var(--${c})"></i><span>${k}</span> <b>${n}¢</b></li>`).join('')}</ul>`;
};

// The few sentences on top. Plain rules, in this order, and only what the numbers bear out.
const standsOut = (list, now, was, p, r) => {
  const out = [], up = s => s[0].toUpperCase() + s.slice(1), kinds = tally(list, x => x.i?.kind || '').filter(x => x.k), best = kinds.filter(x => x.gain > 0).sort((a, b) => b.gain - a.gain)[0], most = kinds.sort((a, b) => b.n - a.n)[0];
  if (best) out.push(`${up(plural(best.k))} made the most ${p.name}, ${money(best.gain)} after cost.`);
  else if (most) out.push(`Frequently sold ${p.name}: ${esc(plural(most.k))}, ${most.n.toLocaleString()} of them.`);
  const { out: none, soon } = runOut(r);
  if (none) out.push(`${many(none, 'part')} that still ${none === 1 ? 'sells' : 'sell'} ${none === 1 ? 'has' : 'have'} none to spare${soon ? `, and ${soon} more will run out within 2 weeks` : ''}.`);
  else if (soon) out.push(`${many(soon, 'part')} will run out within 2 weeks.`);
  const loss = tally(list, x => x.k).filter(x => x.gain < 0).length;
  if (loss) out.push(`${many(loss, 'part')} sold for less than ${loss === 1 ? 'it' : 'they'} cost.`);
  else if (was?.orders >= 5 && Math.abs(now.sales - was.sales) >= was.sales * .05) out.push(`Sales are ${now.sales > was.sales ? 'up' : 'down'} ${money(Math.abs(now.sales - was.sales))} on ${p.than}.`);
  return out.slice(0, 3);
};

const change = (a, b, show) => { const d = Math.round(a - b); return !d ? 'the same as before' : `${d > 0 ? 'up' : 'down'} ${show(Math.abs(d))}${b > 0 && Math.abs(d) / b >= .005 ? `, ${Math.round(Math.abs(d) / b * 100)}%` : ''}`; };
const none = t => `<p class="dim">${t}</p>`;
const box = (title, body, cls, side = '', id = '') => `<section class="panel ${cls}"${id && ` id="${id}"`}><div class="top"><h2>${title}</h2>${side}</div>${body}</section>`;
const partBtn = r => `<button class="wh1 nmb" data-behind="part|${esc(r.k)}">${listPhoto(r.i || { name: r.l?.name }, 's')}<span><span class="nm1">${esc(r.i?.name || r.l?.name)}</span><small><b>${esc(r.i?.partNo || (r.l && partOf(r.l)) || r.i?.no || '')}</b>${r.i?.place && !r.short ? `<span>${esc(r.i.place)}</span>` : ''}</small></span></button>`;
const grid = (heads, rows, cls = '') => `<table class="rep ${cls}"><thead><tr>${heads.map((h, n) => `<th${n ? ' class="num"' : ''}>${h}</th>`).join('')}</tr></thead><tbody>${rows.map(([key, ...c]) => `<tr${key ? ` data-behind="${esc(key)}"` : ''}>${c.map((x, n) => `<td${n ? ' class="num"' : ''}>${x}</td>`).join('')}</tr>`).join('')}</tbody></table>`;
const unknown = '<span class="dim">No cost</span>';

// Sales over time: a bar for each day, or for each week when there are too many days to tell apart.
const salesBars = (list, p) => {
  const week = p.days > 92, step = week ? 7 : 1, n = Math.ceil(p.days / step), v = Array.from({ length: n }, (_, i) => ({ d: addDays(dayStart(p.from), i * step), t: 0, n: 0, by: {} })), from = +dayStart(p.from);
  for (const f of list) if (f.sold) { const x = v[Math.min(n - 1, Math.floor(Math.round((dayStart(f.t) - from) / 864e5) / step))]; if (x) { x.t += f.o.total; x.n++; x.by[f.shop] = (x.by[f.shop] || 0) + f.o.total; } }
  const top = Math.max(...v.map(x => x.t)), best = v.find(x => x.t === top);
  if (!top) return none('Nothing sold in these days.');
  return `<p class="dim sm most">${week ? `Each bar is a week. The best one, from ${nice(best.d)}, came to` : `The best day was ${best.d.toLocaleDateString(undefined, { weekday: 'long', month: 'short', day: 'numeric' })}, with`} ${whole(top)}.</p>${barsKey(v)}<div class="days${n > 60 ? ' thin' : ''}${storesIn(v).length > 1 ? ' shops' : ''}" role="img" aria-label="Sales for each ${week ? 'week' : 'day'}, ${whole(sum(v.map(x => x.t)))} in all">${stackBars(v, x => `${week ? 'Week from ' : ''}${nice(x.d)}: ${whole(x.t)}, ${many(x.n, 'order')}`)}</div><div class="ends"><span>${nice(v[0].d)}</span>${n > 20 ? `<span>${nice(v[n >> 1].d)}</span>` : ''}<span>${day(new Date(p.to)) === day(new Date()) ? week ? 'This week' : 'Today' : nice(new Date(p.to))}</span></div>`;
};
// When orders come in. Seven days across twelve times of two hours.
const clockAt = h => new Date(2026, 0, 1, h).toLocaleTimeString(undefined, { hour: 'numeric', ...hours() });
const heat = list => {
  if (list.length < 20) return none(`Too few orders to see a pattern. There are ${list.length} in these days, and it takes at least 20.`);
  const v = Array.from({ length: 7 }, () => Array(12).fill(0)), name = (d, s) => new Date(2026, 1, 1 + d).toLocaleDateString(undefined, { weekday: s });
  for (const f of list) { const d = new Date(f.t); v[d.getDay()][d.getHours() >> 1]++; }
  const top = Math.max(...v.flat()), busy = v.map(sum), d = busy.indexOf(Math.max(...busy)), tied = busy.filter(x => x === busy[d]).length > 1, slot = v[0].map((_, h) => sum(v.map(r => r[h]))), h = slot.indexOf(Math.max(...slot));
  return `<p class="dim sm most">${tied ? '' : `Most orders come in on ${name(d, 'long')}s. `}The busiest time is between ${clockAt(h * 2)} and ${clockAt(h * 2 + 2)}.</p><div class="heat" role="img" aria-label="Orders for each weekday and time of day">${v.map((r, d) => `<span>${name(d, 'short')}</span>${r.map((n, h) => `<i data-tip="${name(d, 'long')}, ${clockAt(h * 2)} to ${clockAt(h * 2 + 2)}: ${many(n, 'order')}"><u style="opacity:${n ? .16 + .84 * n / top : 0}"></u></i>`).join('')}`).join('')}<span></span>${v[0].map((_, h) => `<em>${h % 3 ? '' : clockAt(h * 2)}</em>`).join('')}</div>`;
};
const barList = (rows, what) => { const v = rows.filter(x => x.k).sort((a, b) => b.t - a.t).slice(0, 7), top = Math.max(...v.map(x => x.t), 1); return v.length ? `<ul class="hb${what === 'brand' ? ' b2' : ''}">${v.map(x => `<li><button data-behind="${what}|${esc(x.k)}"><span class="split"><span>${esc(x.k)}</span><b>${whole(x.t)}</b></span><u style="width:${x.t / top * 100}%"></u><span class="split dim sm"><span>${x.n.toLocaleString()} sold</span><span>${x.gain == null ? 'Some have no cost' : `${whole(x.gain)} after cost`}</span></span></button></li>`).join('')}</ul>` : none(`Fill in the ${what === 'brand' ? 'brand' : 'type of part'} under Products to see this.`); };
const tabs = (key, list, now) => `<div class="tabs small">${list.map(([k, t]) => `<button data-${key}="${k}" aria-pressed="${now === k}">${t}</button>`).join('')}</div>`;

// What to order stands with the products (products.js has its tab).
V.reorder = () => {
  const r = reorder();
  const suppliers = [...new Set(r.rows.map(x => x.i.supplier).filter(Boolean))].sort(); if (!suppliers.includes(S.supplier)) S.supplier = '';
  r.rows = r.rows.filter(theirs);
  const cover = pref('coverDays'), covers = [...new Set(['14', '30', '60', '90', cover])].sort((a, b) => a - b), rows = S.allReorder ? r.rows : r.rows.slice(0, 8), costs = r.rows.filter(x => x.cost != null);
  const order = r.few ? none(`${r.days ? `Orders here go back ${many(r.days, 'day')}` : 'Orders here started today'}. After ${LITTLE} days this shows what to order and how much.`)
    : `<div class="split wrap"><div class="headed"><p class="dim sm">Going by the last ${r.days} days</p>${tip(`Parts that waiting orders need are already taken off${coming().length ? ', and what’s on its way is counted in' : ''}.`)}</div><div class="covers">${suppliers.length ? `<label class="cover">From <select id="from-who" aria-label="Supplier"><option value="">everyone</option>${suppliers.map(v => `<option${v === S.supplier ? ' selected' : ''}>${esc(v)}</option>`).join('')}</select></label>` : ''}<label class="cover">Enough for <select id="coverDays" data-set="coverDays">${covers.map(d => `<option value="${d}"${d === cover ? ' selected' : ''}>${d} days</option>`).join('')}</select></label></div></div>
      ${r.rows.length ? grid(['Part', 'To spare', 'Sold a week', 'Lasts', 'Order', 'They cost'], rows.map(x => [`part|${x.i.id}`, partBtn({ i: x.i, k: x.i.id }), x.left < 0 ? `<span class="back"><span class="say">${-x.left} short</span></span>` : x.left.toLocaleString(), round(x.week).toLocaleString(), x.left <= 0 ? '<span class="back"><span class="say">Out</span></span>' : x.lasts <= 14 ? `<span class="ship"><span class="say">${many(Math.max(1, Math.floor(x.lasts)), 'day')}</span></span>` : many(Math.floor(x.lasts), 'day'), `<b>${x.order.toLocaleString()}</b>`, x.cost == null ? unknown : money(x.cost)]), 'order')
      + `<div class="split wrap foot"><p class="dim sm">${many(r.rows.length, 'part')} to order${costs.length ? `, ${money(sum(costs.map(x => x.cost)))} in all${costs.length < r.rows.length ? ` for the ${costs.length} with a cost` : ''}` : ''}.</p><span class="acts" style="margin:0">${r.rows.length > 8 ? `<button class="btn" data-allreorder>${S.allReorder ? 'Show fewer' : `Show all ${r.rows.length}`}</button>` : ''}<button class="btn" data-ordercopy>Copy the list</button>${S.far ? '' : '<button class="btn" data-reorderfile>Save as a spreadsheet</button><button class="btn go" data-ordered>I ordered these</button>'}</span></div>` : none(`Nothing to order. What you have lasts ${r.cover} days or longer.`)}`;
  return `<div class="col">${shelfHead('')}<div class="pane roomy" id="to-order">${headed('What to order', 'Worked out from what sold and what is on the shelf.', 'h2')}${S.orders.length ? order : none('This fills in once orders come in.')}</div></div>`;
};

V.reports = () => {
  const spans = [[7, '7 days'], [30, '30 days'], [90, '90 days'], ['year', 'This year'], ['own', 'Own dates']];
  const head = `<div class="head"><h1>Reports</h1><div class="tabs">${spans.map(([k, t]) => `<button data-span="${k}" aria-pressed="${S.span === k}">${t}</button>`).join('')}</div>${S.span === 'own' ? `<span class="own2"><input type="date" id="spanFrom" aria-label="From" value="${S.spanFrom}" max="${day(new Date())}"><span class="dim">to</span><input type="date" id="spanTo" aria-label="To" value="${S.spanTo}" max="${day(new Date())}"></span>` : ''}<span class="grow"></span>${S.far || limited() ? '' : '<button class="btn" data-books>QuickBooks</button>'}${S.orders.length && !S.arrange ? arrangeBtn() : ''}</div>`;
  if (!S.orders.length) return `<div class="page">${head}<div class="panel empty" style="margin-top:12px"><h2>Nothing to report yet</h2><p>Reports fill in once orders come in.</p></div></div>`;
  if (S.arrange && SMALL.matches) return areaPanel('reports');
  const p = period(), F = FACTS(), list = within(p.from, p.to), resent = within(p.from, p.to, 'again'), now = figuresOf(list, resent), was = F.first <= p.was[0] ? figuresOf(within(...p.was), within(...p.was, 'again')) : null, r = reorder(), out = standsOut(list, now, was, p, r);

  // Money
  const shops = [...new Set(list.filter(f => f.sold).map(f => f.shop))], fees = shops.filter(s => feeOf(s) != null), bare = shops.filter(s => feeOf(s) == null).map(s => STORE[s] || s), cmp = (k, show = money) => was ? change(now[k], was[k], show) : '';
  const tiles = [[money(now.sales), 'Sales', cmp('sales')], [now.orders.toLocaleString(), 'Orders', cmp('orders', n => n.toLocaleString())], [now.orders ? money(now.average) : 'None yet', 'Average order', cmp('average')],
    ...(now.known ? [[money(now.cost), 'Cost of the parts', cmp('cost')]] : []), [now.post ? money(now.post) : 'None bought', 'Postage bought here', cmp('post')], [now.known ? money(now.left) : 'No costs yet', 'Left before fees', now.known ? cmp('left') : ''], ...(fees.length && now.known ? [[money(now.after), 'After fees', cmp('after')]] : [])];
  const notes = [was ? `Compared with ${p.than}.` : `Orders here go back to ${nice(new Date(F.first))}, so there is nothing to compare with yet.`,
    now.known === now.orders ? '' : now.known ? `Costs and what is left count the ${now.known.toLocaleString()} of ${many(now.orders, 'order')} where every part has a cost.` : now.orders ? 'Fill in what parts cost under Products to see what is left.' : '',
    fees.length && bare.length ? `No fee is filled in for ${bare.join(', ')}, so nothing is taken off for ${bare.length === 1 ? 'it' : 'them'}.` : ''].filter(Boolean).join(' ');
  const money1 = `<div class="tiles">${tiles.map(([a, b, c]) => `<div><strong${/[a-z]/.test(a) ? ' class="txt"' : ''}>${a}</strong><span>${b}</span>${c ? `<small>${c}</small>` : ''}</div>`).join('')}</div>${whereTo(now, fees.length && !bare.length)}<p class="dim sm" style="margin-top:12px">${notes}${fees.length || S.far ? '' : ' <button class="link" data-feeset>Fill in what your stores charge</button> to see it after fees.'}</p>`;

  // Best and worst
  const parts = tally(list, x => x.k), by = S.partBy, ranked = parts.filter(x => x[by] != null).sort((a, b) => b[by] - a[by] || b.n - a.n), half = Math.min(5, Math.ceil(ranked.length / 2)), left = parts.length - ranked.length;
  const partTable = v => grid(['Part', 'Sold', 'Sales', 'After cost', 'Margin'], v.map(x => [`part|${x.k}`, partBtn({ ...x, short: true }), x.n.toLocaleString(), money(x.t), x.gain == null ? unknown : x.gain < 0 ? `<span class="back"><span class="say">${money(x.gain)}</span></span>` : money(x.gain), x.margin == null ? '' : `${Math.round(x.margin * 100)}%`]), 'four');
  const missing = left ? `<p class="dim sm" style="margin-top:10px">${many(left, 'part')} without a cost ${left === 1 ? 'isn’t' : 'aren’t'} in this.</p>` : '';
  const bestOf = ranked.length ? partTable(ranked.slice(0, half)) + (ranked.length > half ? '' : missing) : none(parts.length ? 'Fill in what parts cost under Products to see this.' : 'Nothing sold in these days.');
  const worstOf = ranked.length > half ? partTable(ranked.slice(half).slice(-5).reverse()) + missing : none('Not enough different parts sold in these days.');

  const slow = slowParts(), slowNow = slow.rows.length ? `<p class="dim sm most">${slow.tied ? `${money(slow.tied)} is tied up in ${many(slow.rows.length, 'part')}${slow.unknown ? `, not counting ${slow.unknown} without a cost` : ''}.` : `${many(slow.rows.length, 'part')} in stock.`}${slow.short ? ` Orders here only go back to ${nice(new Date(F.first))}.` : ''}</p>${grid(['Part', 'In stock', 'Tied up', 'Last sold'], slow.rows.slice(0, 6).map(({ i, tied, last }) => [`part|${i.id}`, partBtn({ i, k: i.id }), i.count.toLocaleString(), tied == null ? unknown : money(tied), last ? nice(new Date(last)) : 'Never here']), 'three')}${slow.rows.length > 6 ? `<p class="dim sm" style="margin-top:10px">And ${slow.rows.length - 6} more.</p>` : ''}` : none('Everything in stock has sold in the last 90 days.');

  const groups = g => barList(tally(list, x => x.i?.[g] || ''), g);
  const store = shops.map(s => { const l = list.filter(f => f.shop === s), n = figuresOf(l, resent.filter(f => f.shop === s)); return { s, n, off: l.length - n.orders, all: l.length }; }).sort((a, b) => b.n.sales - a.n.sales);
  const stores = store.length ? grid(['Store', 'Orders', 'Sales', 'Average', 'Left before fees', 'After fees', 'Cancelled or refunded'], store.map(({ s, n, off, all }) => [`store|${s}`, `<button class="at nmb" data-behind="store|${esc(s)}">${logo(s)}${esc(STORE[s] || s)}</button>`, n.orders.toLocaleString(), money(n.sales), money(n.average), n.known ? money(n.left) : unknown, feeOf(s) == null ? '<span class="dim">No fee filled in</span>' : n.known ? money(n.after) : unknown, off ? `${off} of ${all}` : 'None']), 'store') : none('Nothing sold in these days.');

  const pk = packingOf(p), speed = pk.timed >= 5 ? `<div class="tiles two3"><div><strong>${Math.round(36e5 / pk.each)}</strong><span>orders an hour</span></div><div><strong>${pk.each < 6e4 ? `${Math.max(1, Math.round(pk.each / 1000))} sec` : `${Math.floor(pk.each / 6e4)}:${String(Math.round(pk.each / 1000) % 60).padStart(2, '0')}`}</strong><span>${pk.each < 6e4 ? 'for each order' : 'minutes for each order'}</span></div></div><div class="headed" style="margin-top:12px"><p class="dim sm">From ${many(pk.timed, 'order')} packed ${p.name}</p>${tip('Breaks of more than 20 minutes don’t count.')}</div>` : none(`${pk.n ? `${many(pk.n, 'order')} packed here ${p.name}, and that is too few to time.` : `No orders were packed here ${p.name}.`} Pack with Start packing and press Next after each group, and your speed shows up here.`);

  const sh = shipping(p), avg = v => v.length ? round(sum(v) / v.length) : null, dayText = v => avg(v) == null ? '<span class="dim">Not known</span>' : many(avg(v), 'day');
  const ship = sh.rows.length ? `<p class="dim sm most">${[sh.all.paid && `${money(sh.all.post / sh.all.paid)} for a label on average.`, sh.all.days.length && `Parcels take ${many(avg(sh.all.days), 'day')} to arrive.`, sh.sent && (sh.late ? `${sh.late} of ${many(sh.sent, 'order')} went out after the ship-by date.` : 'Every order went out in time.')].filter(Boolean).join(' ')}</p>${grid([S.shipBy === 'service' ? 'Service' : 'Carrier', 'Parcels', 'Average label', 'To arrive', 'Problems'], sh.rows.map(c => [`carrier|${c.k}`, `<button class="nmb" data-behind="carrier|${esc(c.k)}">${esc(c.k)}</button>`, c.n.toLocaleString(), c.paid ? money(c.post / c.paid) : '<span class="dim">Not known</span>', dayText(c.days), c.bad || 'None']), 'four')}` : none('Nothing was shipped with a label in these days.');
  const bk = backs(list), returns = bk.length ? grid(['Part', 'Cancelled', 'Refunded', 'Of orders'], bk.slice(0, 6).map(x => [`back|${x.k}`, partBtn({ ...x, short: true }).replace('part|', 'back|'), x.gone || '0', x.back || '0', `${Math.round((x.gone + x.back) / x.orders * 100)}%`]), 'three') + (bk.length > 6 ? `<p class="dim sm" style="margin-top:10px">And ${many(bk.length - 6, 'other part')}.</p>` : '') : none('No order was cancelled or refunded in these days.');

  // Why they came back: what was filled in on the orders themselves.
  const gone = list.filter(f => f.o.refunded || f.o.status === 'cancelled' || f.o.why), told = Object.entries(WHY).map(([k, t]) => ({ t, n: gone.filter(f => f.o.why === k).length })).filter(x => x.n).sort((a, b) => b.n - a.n), quiet = gone.length - sum(told.map(x => x.n));
  const whys = !gone.length ? '' : told.length ? `<p class="most" style="margin-top:14px">${told.map((x, n) => `${n ? x.t[0].toLowerCase() + x.t.slice(1) : x.t} <b>${x.n}</b>`).join(', ')}${quiet ? `<span class="dim">. No reason for ${many(quiet, 'order')}</span>` : ''}.</p>` : '<p class="dim sm" style="margin-top:10px">Open an order that came back to fill in why. The reasons are counted here.</p>';

  const why2 = Object.entries(SENDWHY).map(([k, t]) => [t, resent.filter(f => f.o.resend.why === k).length]).filter(x => x[1]).sort((a, b) => b[1] - a[1]);
  const sentAgain = !now.again ? '' : `<p class="most" style="margin-top:14px">${many(now.again, 'replacement')} sent: ${why2.map(([t, n]) => `${t[0].toLowerCase()}${t.slice(1)} <b>${n}</b>`).join(', ')}. ${now.lost ? `${now.again === 1 ? 'It' : 'They'} cost ${money(now.lost)} in parts and postage, and that is taken off above.` : ''}</p>`;

  // The parts of the page in the order that was picked. A row that isn't full gives what is left to its last one.
  const parts_ = {
    stand: [12, '', `${out.length ? out.map((t, n) => `<p${n ? '' : ' class="lead"'}>${esc(t)}</p>`).join('') : `<p class="lead">${list.length ? 'Nothing stands out yet.' : 'No orders in these days.'}</p>`}${mockup() ? '<p class="dim sm">Worked out from made-up orders.</p>' : ''}`],
    money: [12, 'Money', money1], sales: [12, p.days > 92 ? 'Sales by week' : 'Sales by day', salesBars(list, p)],
    best: [6, 'Best parts', bestOf, tabs('partby', [['gain', 'Profit'], ['margin', 'Margin'], ['n', 'Sold']], by)], worst: [6, 'Worst parts', worstOf, `<span class="dim sm">By ${{ gain: 'profit', margin: 'margin', n: 'how many sold' }[by]}</span>`],
    slow: [12, 'Not sold in 90 days', slowNow], kind: [6, 'By type of part', groups('kind')], brand: [6, 'By brand', groups('brand')], stores: [12, 'Stores', stores], when: [7, 'When orders come in', heat(list)],
    speed: [5, 'Packing speed', speed + (packedBy(p).length ? `<h3 style="margin-top:16px">Who packed</h3><ul class="links">${packedBy(p).map(([who, n]) => `<li><span>${esc(who)}</span><span class="num">${many(n, 'order')}</span></li>`).join('')}</ul>` : '')],
    ship: [6, 'Shipping', ship, sh.rows.length ? tabs('shipby', [['carrier', 'Carrier'], ['service', 'Service']], S.shipBy) : ''], backs: [6, 'Cancelled and refunded', returns + whys + sentAgain],
  };
  const keys = areasOn('reports'), wide = new Map(); let full = 0, last = '';
  for (const k of keys) { const w = parts_[k][0]; if (full + w > 12) { if (full < 12) wide.set(last, wide.get(last) + 12 - full); full = 0; } wide.set(k, w); full += w; last = k; }
  if (last && full < 12) wide.set(last, wide.get(last) + 12 - full);
  const moving = S.arrange === 'reports', name = k => AREAS.reports.find(a => a[0] === k)[1];
  const piece = k => { const [, t, html, side = ''] = parts_[k]; return `<section id="rep-${k}" data-sortkey="${k}" class="panel span${wide.get(k)}${k === 'stand' ? ' stand' : ''}">${moving ? movable('on-reports', k, name(k)) : ''}${moving ? '<div inert>' : ''}${t ? `<div class="top"><h2>${t}</h2>${side}</div>` : ''}${html}${moving ? '</div>' : ''}</section>`; };
  return `<div class="packwrap rwrap${moving ? ' on' : ''}"><div class="page" id="reports">${head}<div class="home"${moving ? ' data-sorts="on-reports"' : ''}>${keys.map(piece).join('') || '<section class="panel span12"><p class="dim">Everything on this page is hidden. Press Change this page to bring it back.</p></section>'}</div></div>${moving ? areaPanel('reports') : ''}</div>`;
};

// The orders behind a number.
D.behind = d => {
  const { what, k } = d, p = period(), i = what === 'part' || what === 'back' ? find(+k) : null, inIt = f => ({ part: () => f.sold && f.lines.some(x => x.k === k), back: () => !f.sold && f.lines.some(x => x.k === k), brand: () => f.sold && f.lines.some(x => x.i?.brand === k), kind: () => f.sold && f.lines.some(x => x.i?.kind === k), store: () => f.shop === k })[what]?.();
  const all = what === 'carrier' ? FACTS().all.filter(f => { const at = localTime(f.o.shippedAt) || localTime(f.o.label.at); return f.o.status === 'shipped' && at >= p.from && at <= p.to && (CARRIERS[carrierOf(f.o.label.carrier)] || f.o.label.carrier) === k || f.o.label.service === k && S.shipBy === 'service'; }) : within(p.from, p.to).filter(inIt);
  const line = f => what === 'store' || what === 'carrier' ? { n: sum(f.lines.map(x => x.n)), t: f.o.total } : f.lines.filter(x => what === 'brand' ? x.i?.brand === k : what === 'kind' ? x.i?.kind === k : x.k === k).reduce((a, x) => ({ n: a.n + x.n, t: a.t + x.t }), { n: 0, t: 0 });
  const name = i?.name || all[0]?.lines.find(x => x.k === k)?.l.name || (what === 'store' ? STORE[k] : '') || k, t = all.map(line), shown = [...all].sort((a, b) => b.t - a.t).slice(0, 60);
  return `<h2>${esc(name)}</h2><p class="dim" style="margin-top:4px">${i?.partNo ? `${esc(i.partNo)}. ` : ''}${all.length ? `${many(all.length, 'order')} ${what === 'back' ? 'cancelled or refunded ' : ''}${esc(p.name)}, with ${many(sum(t.map(x => x.n)), 'part')} for ${money(sum(t.map(x => x.t)))}.` : `No orders ${esc(p.name)}.`}</p>
    <div class="rows behind">${shown.map(f => { const x = line(f), s = STATE[f.o.status]; return `<button data-open="${f.o.id}"><span class="at">${logo(f.shop)}<span>${esc(f.o.no)}<br><span class="dim sm">${nice(new Date(f.t))}, ${f.o.refunded ? 'refunded' : s[0].toLowerCase()}${f.o.to.name ? `, ${esc(f.o.to.name)}` : ''}</span></span></span><span class="num">${money(x.t)}<br><span class="dim sm">${x.n}</span></span></button>`; }).join('')}</div>${all.length > shown.length ? `<p class="dim sm" style="margin-top:8px">And ${(all.length - shown.length).toLocaleString()} more.</p>` : ''}
    <div class="acts"><button class="btn go" data-shut>Done</button>${i ? `<button class="btn" data-openpart="${i.id}">Open the part</button>` : what === 'brand' || what === 'kind' ? `<button class="btn" data-openlist="${what}|${esc(k)}">See the products</button>` : what === 'store' ? `<button class="btn" data-openstore="${esc(k)}">See all its orders</button>` : ''}</div>`;
};
const cutKey = v => { const n = v.indexOf('|'); return [v.slice(0, n), v.slice(n + 1)]; };
Object.assign(A, {
  span(n) { S.span = +n || n; if (n === 'own' && !S.spanFrom) { S.spanFrom = day(addDays(new Date(), -29)); S.spanTo = day(new Date()); } draw(); },
  partby(k) { S.partBy = k; draw(); },
  shipby(k) { S.shipBy = k; draw(); },
  allreorder() { S.allReorder = !S.allReorder; draw(); },
  behind(v) { const [what, k] = cutKey(v); S.dialog = { kind: 'behind', what, k }; draw(); },
  async openpart(id) { S.dialog = null; await A.big(+id); },
  openlist(v) { const [k, x] = cutKey(v); S.dialog = null; S.q = ''; S.by = { brand: '', kind: '', stock: '', [k]: x }; A.view('items'); },
  openstore(k) { S.dialog = null; Object.assign(S, NOSIFT, { store: k, oq: '' }); S.view = 'orders'; A.tab('ready'); },
  // Straight to the right place in Settings.
  feeset: () => openSet('Stores', '.fees'),
  async reorderfile() {
    const r = reorder(); r.rows = r.rows.filter(theirs); const n = v => (v / 100).toFixed(2);
    const rows = [['Part number', 'Part', 'Brand', 'Order', 'Cost each', 'Cost', 'To spare', 'Sold a week', 'Lasts, days', 'Place', 'SKU', 'Supplier'], ...r.rows.map(x => [x.i.partNo, x.i.name, x.i.brand, x.order, x.cost == null ? '' : n(cents(x.i.cost)), x.cost == null ? '' : n(x.cost), x.left, round(x.week), Math.floor(x.lasts), x.i.place, x.i.sku, x.i.supplier])].map(v => v.map(c => String(c ?? '')));
    if (await call('export_rows', { name: S.supplier ? `What to order from ${S.supplier}` : 'What to order', rows })) say(`${many(r.rows.length, 'part')} saved.`);
  },
});
document.addEventListener('change', e => { if (e.target.id === 'from-who') { S.supplier = e.target.value; draw(); } else if (['spanFrom', 'spanTo'].includes(e.target.id)) { S[e.target.id] = e.target.value; draw(); } });
}
