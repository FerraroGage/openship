'use strict';
// Serial and lot numbers. A part can ask for the number on each one, or one for the lot, on the Pack page and beside
// the order. serials.rs keeps them. A scanned code that isn't a part goes into the next empty box.
const serialParts = o => { const all = new Map(), put = (id, n, lot) => all.set(id, lot ? 1 : (all.get(id) || 0) + n); for (const l of o?.lines || []) if (l.inside?.length) l.inside.filter(p => p.serials).forEach(p => put(p.item, p.count * l.count, p.lot)); else if (l.serials) put(l.item, l.count, l.lot); return [...all]; };
const serialsOf = (o, item) => (o.serials || []).filter(s => s.item === item).map(s => s.no);
// One row for each number that is there or should be: which order, which part, the how manyth, and what it is.
const serialRows = orders => orders.flatMap(o => { const parts = serialParts(o), more = [...new Set((o.serials || []).map(s => s.item))].filter(i => !parts.some(p => p[0] === i)).map(i => [i, 0]); return [...parts, ...more].flatMap(([item, n]) => { const is = serialsOf(o, item); return Array.from({ length: Math.max(n, is.length) }, (_, k) => ({ o, item, k, no: is[k] || '' })); }); });
const serialInputs = (rows, who) => { const kinds = new Set(rows.map(r => r.item)).size; return rows.map((r, n) => { const i = find(r.item), label = [who ? r.o.to.name || r.o.no : '', kinds > 1 ? i?.partNo || i?.name || '' : ''].filter(Boolean).join(', ') || (rows.length > 1 ? `Number ${n + 1}` : 'Number'); return `<div class="serial"><label for="sn-${n}">${esc(label)}</label><input id="sn-${n}" data-serial="${r.o.id}|${r.item}|${r.k}" value="${esc(r.no)}" maxlength="60" placeholder="Scan or type it" autocomplete="off" autocapitalize="characters" spellcheck="false" enterkeyhint="next"></div>`; }).join(''); };
const isLot = r => find(r.item)?.serials === 'lot';
const whichNumber = rows => { const one = rows.length > 1 ? 's' : ''; return rows.every(isLot) ? `Lot number${one}` : rows.some(isLot) ? 'Serial and lot numbers' : `Serial number${one}`; };
const left_ = rows => rows.filter(r => !r.no).length;
// On the Pack page
const boxOrders = s => s.boxes.map(b => S.orders.find(o => o.id === b.id)).filter(Boolean);
const serialPack = s => { const rows = serialRows(boxOrders(s)); if (!rows.length) return ''; const n = left_(rows); return `<div class="serials"><div class="split"><b>${whichNumber(rows)}</b><span class="sm ${n ? 'dim' : 'good'}">${n ? `${rows.length - n} of ${rows.length}` : 'All noted'}</span></div>${serialInputs(rows, s.boxes.length > 1)}</div>`; };
// Beside an order
const serialPart = o => { const rows = o ? serialRows([o]) : []; return rows.length ? `<div class="sec"><h3>${whichNumber(rows)}</h3><div class="serials in">${serialInputs(rows, false)}</div></div>` : ''; };
const NOTED = { '': 'Nothing', 1: 'The serial number of each one', lot: 'One lot number for all of them' };
const serialRow = o => isKit(o) ? '' : `<div class="set" style="margin-top:12px"><label for="f-serials">Note before it ships</label><select id="f-serials" data-serialon="${o.id}">${Object.entries(NOTED).map(([k, t]) => `<option value="${k}"${k === (o.serials || '') ? ' selected' : ''}>${t}</option>`).join('')}</select></div>`;
const keepSerial = async (o, item, k, no) => {
  const is = serialsOf(o, item); is[k] = no.trim();
  await call('serial_set', { id: o.id, item, nos: [...is].map(x => x || '') });
  await getOrders();
};
// Whether a code goes into an empty box here. It says whose it is, so that it lands in the right parcel.
const serialScan = async (s, code) => {
  const r = serialRows(boxOrders(s)).find(r => !r.no); if (!r) return false;
  await keepSerial(r.o, r.item, r.k, code); draw();
  await invoke('pack_scan', { what: 'noted', item: s.boxes.length > 1 ? r.o.id : 0 });
  return true;
};
// The order that a number went out with.
const serialOrder = code => { const n = code.trim().replace(/\s+/g, ' ').toUpperCase(); return n && S.orders.find(o => o.serials?.some(s => s.no === n)); };
document.addEventListener('change', guard(async e => {
  const t = e.target;
  if (t.dataset?.serialon) { await change(+t.dataset.serialon, { serials: t.value }); await getOrders(); return draw(); }
  if (!t.dataset?.serial) return;
  const [id, item, k] = t.dataset.serial.split('|').map(Number), o = S.orders.find(o => o.id === id), at = document.activeElement?.id;
  try { await keepSerial(o, item, k, t.value); } finally { draw(); if (at?.startsWith('sn-')) $(`#${at}`)?.focus(); }
}));
// Enter goes on to the next empty box.
document.addEventListener('keydown', e => {
  if (e.key !== 'Enter' || !e.target.dataset?.serial) return;
  e.preventDefault(); e.stopPropagation();
  const all = [...document.querySelectorAll('[data-serial]')], next = all.slice(all.indexOf(e.target) + 1).find(x => !x.value);
  next ? next.focus() : e.target.blur();
}, true);
