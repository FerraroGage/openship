'use strict';
// The columns of the list of orders: which ones, in what order, and how wide. The setting "orderCols" has only what
// differs from the usual: { on: [ids], w: { id: pixels } }. Nothing is worked out for rows that aren't drawn.
// Its id, its heading, what it sorts by, its class, and what stands in it for one order.
const landState = o => o.to.country && o.to.country !== 'US' ? landName(o.to.country) : o.to.state;
const OCOLS = [
  ['no', 'Order', 'no', 'no'], ['wh', 'Part', 'name', 'wh'], ['pn', 'Part number', 'part', 'pn'], ['qt', 'Qty', 'items', 'qt num'], ['by', 'Buyer', 'buyer', 'by'], ['pl', 'Age', 'placed', 'pl'], ['du', 'Ship by', 'due', 'du'], ['tt', 'Total', 'total', 'tt num'],
  ['dt', 'Order date', 'placed', 'k-dt', o => `<span title="${esc(clockTime(o.placed))}">${esc(nice(new Date(o.placed)))}</span>`],
  ['st', 'State', 'state', 'k-st', o => esc(landState(o))],
  ['nt', 'Notes', '', 'k-nt', o => { const t = [o.note, o.said && `“${o.said}”`, ...o.lines.flatMap(l => [l.note, l.said && `“${l.said}”`])].filter(Boolean).join('. '); return t ? `<span title="${esc(t)}">${esc(t)}</span>` : ''; }],
  ['sp', 'Shipping paid', 'paid', 'k-sp num', o => o.shipPaid ? money(o.shipPaid) : ''],
  ['tg', 'Tags', '', 'k-tg', o => tagsOf(o)],
  ['sv', 'Service', 'service', 'k-sv', o => esc(o.service)],
  ['wt', 'Weight', 'weight', 'k-wt num', o => { const w = weighs(o); return w.oz ? weightShown(w.oz) : ''; }],
  ['pc', 'Place', 'place', 'k-pc', o => esc(placeOf(o.lines[0] || {}))],
  ['rt', 'Postage', 'postage', 'k-rt num', o => o.label.cost && o.label.state === 'bought' ? money(o.label.cost) : ''],
  ['wo', 'Packs it', 'whose', 'k-wo', o => esc(o.whose || '')],
];
const colBy = new Map(OCOLS.map(c => [c[0], c]));
const USUAL = ['no', 'wh', 'pn', 'qt', 'by', 'pl', 'du', 'tt'], FIXED = ['no', 'wh'];
let colsRead = { of: null, v: null };
const colsKept = () => {
  const of = pref('orderCols'); if (colsRead.of === of) return colsRead.v;
  let v = {}; try { v = JSON.parse(of || '{}') || {}; } catch { /* the usual ones */ }
  const on = Array.isArray(v.on) ? [...new Set(v.on.filter(k => colBy.has(k)))] : null;
  if (on) for (const k of FIXED) if (!on.includes(k)) on.unshift(k);
  colsRead = { of, v: { on, w: v.w && typeof v.w === 'object' ? v.w : {} } };
  return colsRead.v;
};
// A phone has cards, and those need the usual ones.
const colsNow = () => (SMALL.matches ? USUAL : colsKept().on || USUAL).filter(k => (k !== 'pn' || !mostView()) && (k !== 'wo' || people().length));
// With columns that aren't among the usual ones, none is left out when it gets narrow. The list scrolls sideways then.
const colsOwn = () => !SMALL.matches && !!colsKept().on?.some(k => !USUAL.includes(k));
const COLW = [44, 420];
const colStyle = w => SMALL.matches ? '' : Object.entries(w).filter(([k]) => colBy.has(k) && k !== 'wh').map(([k, n]) => { const c = colBy.get(k)[3].split(' ')[0], px = Math.max(COLW[0], Math.min(COLW[1], +n || 0)); return `.ords.ords.ords :is(th,td).${c}{width:${px}px;min-width:${px}px;max-width:${px}px;overflow:hidden;text-overflow:ellipsis}`; }).join('');
const keepCols = async v => { const x = { ...(v.on && v.on.join() !== USUAL.join() ? { on: v.on } : {}), ...(Object.keys(v.w).length ? { w: v.w } : {}) }, done = setting('orderCols', Object.keys(x).length ? JSON.stringify(x) : ''); draw(); await done; };
// The gap before a column that stands right of the parts, and the one behind a column left of them, change that column.
// The parts themselves get the room that is left.
const wideGrip = k => `<span class="wgrip" id="wide-${k}" data-wide="${k}" role="separator" aria-orientation="vertical" tabindex="0" aria-label="How wide ${esc(colBy.get(k)[1])} is" title="Drag to change how wide it is. Press twice to put it back."></span>`;
const orderHeads = () => {
  const cols = colsNow(), wh = cols.indexOf('wh'), { by, down } = sortNow();
  return cols.map((k, n) => {
    const [, t, sort, cls] = colBy.get(k), on = sort && sort === by[0], shipped = k === 'du' && S.tab === 'shipped', name = shipped ? 'Parcel' : t;
    return `<th class="${cls}${n < wh ? ' lft' : ''}" data-sortkey="${k}"${on && !shipped ? ` aria-sort="${down ? 'descending' : 'ascending'}"` : ''}>${SMALL.matches ? '' : holdOf('cols', k, name)}${sort && !shipped ? `<button data-osort="${sort}"${on ? ' class="on"' : ''}>${name}${on ? (down ? ' ↓' : ' ↑') : ''}</button>` : `<span>${name}</span>`}${k === 'wh' || SMALL.matches ? '' : wideGrip(k)}</th>`;
  }).join('');
};
SORTED.cols = {
  way: 'x', whole: true, usual: () => USUAL,
  // Some may be left out right now because it is narrow, or by the view. They stay behind the one that they stood behind.
  keep(keys) { const was = colsKept().on || USUAL; let on = [...keys]; for (const k of was) if (!on.includes(k)) on = putBack([...on, k], was, k); return keepCols({ on, w: colsKept().w }); },
};
{
  const was = k => $(`.ords th[data-sortkey="${k}"]`)?.offsetWidth || 90, show = w => { const s = $('#colw'); if (s) s.textContent = colStyle(w); };
  const fits = n => Math.round(Math.max(COLW[0], Math.min(COLW[1], n)));
  document.addEventListener('pointerdown', e => {
    const g = e.target.closest?.('.wgrip'); if (!g || e.button) return;
    e.preventDefault(); g.focus();
    const k = g.dataset.wide, from = was(k), sign = g.parentElement.classList.contains('lft') ? 1 : -1; let w = { ...colsKept().w };
    pull(e, { look: 'pullx', begin: () => g.classList.add('on'), move(dx) { w[k] = fits(from + dx * sign); show(w); }, drop() { g.classList.remove('on'); return keepCols({ on: colsKept().on, w }); }, off() { g.classList.remove('on'); show(colsKept().w); } });
  });
  document.addEventListener('dblclick', guard(async e => { const k = e.target.closest?.('.wgrip')?.dataset.wide; if (k) { const { [k]: _, ...w } = colsKept().w; await keepCols({ on: colsKept().on, w }); } }));
  document.addEventListener('keydown', guard(async e => {
    const g = e.target.closest?.('.wgrip'), way = { ArrowLeft: -1, ArrowRight: 1 }[e.key]; if (!g || !way) return;
    e.preventDefault(); e.stopImmediatePropagation();
    const k = g.dataset.wide, sign = g.parentElement.classList.contains('lft') ? way : -way;
    await keepCols({ on: colsKept().on, w: { ...colsKept().w, [k]: fits(was(k) + sign * 12) } });
  }), true);
}
SORTED.colw = { way: 'y', usual: () => OCOLS.map(c => c[0]), keep(keys) { const on = colsKept().on || USUAL; return keepCols({ on: keys.filter(k => on.includes(k)), w: colsKept().w }); } };
D.columns = () => {
  const on = colsKept().on || USUAL, rest = OCOLS.map(c => c[0]).filter(k => !on.includes(k) && (k !== 'wo' || people().length));
  return `${headed('Columns', 'Tick what you want to see, and drag the rows into your order. In the list itself you can drag a heading, or the line between two headings to change how wide they are.', 'h2')}
    ${sortRows('colw', [...on, ...rest].map(k => [k, colBy.get(k)[1], on.includes(k), FIXED.includes(k)]), 'colshow')}
    <div class="acts"><button class="btn go" data-shut>Done</button><button class="btn" data-usualcols${pref('orderCols') ? '' : ' disabled'}>Usual columns</button></div>`;
};
Object.assign(A, {
  columns() { S.pop = ''; S.dialog = { kind: 'columns' }; draw(); },
  usualcols: () => keepCols({ on: null, w: {} }),
});
document.addEventListener('change', guard(async e => {
  const k = e.target.dataset?.colshow; if (!k) return;
  const on = colsKept().on || USUAL;
  await keepCols({ on: e.target.checked ? [...on, k] : on.filter(x => x !== k), w: colsKept().w });
}));
