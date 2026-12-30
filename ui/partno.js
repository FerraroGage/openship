'use strict';
// How a part number stands where it is big: whole, or only the end or the start that somebody looks for, with the whole
// number small beside it. The setting "partShow" is empty for the whole number, or last4, first3, own-last5, and so on,
// with -alone behind it when the whole number is left out. The other monitors read it from this computer's own store.
const PARTSHOWS = [['', 'Whole number'], ['last4', 'Last 4'], ['last3', 'Last 3'], ['first3', 'First 3'], ['first4', 'First 4'], ['own', 'Own']], PARTMOST = 12;
const partKept = () => typeof pref === 'function' ? pref('partShow') : localStorage.partShow || '';
const partRule = (v = partKept()) => { const m = /^(own-)?(last|first)(\d{1,2})(-alone)?$/.exec(v); return m && +m[3] > 0 ? { own: !!m[1], last: m[2] === 'last', n: Math.min(PARTMOST, +m[3]), both: !m[4] } : null; };
const partWord = r => r ? `${r.own ? 'own-' : ''}${r.last ? 'last' : 'first'}${r.n}${r.both ? '' : '-alone'}` : '';
// What is counted: letters and digits in capitals, without "2PK" and the like. When there is a real number in it, words
// that stand apart, like WP- in front or -NEW behind, don't count either. The same idea as nick() in pack.rs.
const partCore = no => {
  const all = String(no ?? '').toUpperCase().split(/[^\p{L}\p{N}]+/u).filter(Boolean), one = all.filter(t => !/^\d{1,3}(PK|PACK|PC|PCS)$/.test(t)), l = one.length ? one : all;
  return (l.some(t => (t.match(/\d/g) || []).length >= 4) ? l.filter(t => /\d/.test(t)) : l).join('');
};
const partCut = (core, r, n = r.n) => r.last ? core.slice(-n) : core.slice(0, n);
/** A part number for the screen, ready to go into html. */
const partText = no => {
  const t = String(no ?? '').trim(), r = partRule(), core = r && partCore(t);
  if (!r || !core || core.length <= r.n) return esc(t);
  return `<span class="pno${r.both ? '' : ' alone'}" data-no="${esc(t)}" title="${esc(t)}"><b>${esc(partCut(core, r))}</b>${r.both ? `<small>${esc(t)}</small>` : ''}</span>`;
};
// How many letters stand big, for a size that goes by it.
const partLen = no => { const r = partRule(), n = String(no ?? '').trim().length; return r ? Math.min(n, r.n) : n; };
// Two different parts on one screen never look the same: both get more letters until they differ. Goes after drawing.
const tellParts = (root = document) => {
  const r = partRule(), all = r ? [...root.querySelectorAll('.pno')] : []; if (!all.length) return;
  const cores = new Map(all.map(e => [e.dataset.no, partCore(e.dataset.no)])), long = new Map([...new Set(cores.values())].map(c => [c, r.n]));
  for (let more = true; more;) {
    more = false; const same = new Map();
    for (const [c, n] of long) { const s = partCut(c, r, n); same.set(s, [...(same.get(s) || []), c]); }
    for (const l of same.values()) if (l.length > 1) for (const c of l) if (long.get(c) < c.length) { long.set(c, long.get(c) + 1); more = true; }
  }
  for (const e of all) { const c = cores.get(e.dataset.no), s = partCut(c, r, long.get(c)), b = e.firstElementChild; if (b.textContent !== s) b.textContent = s; }
};
// Where it is picked: in Settings under Products, and in the panels that change a page.
const partPanel = (id = 'ps') => {
  const r = partRule(), at = !r ? '' : r.own ? 'own' : `${r.last ? 'last' : 'first'}${r.n}`, l = S.orders.find(o => o.status === 'ready' && partOf(o.lines[0] || {}))?.lines[0], ex = l ? partOf(l) : S.items.find(i => i.partNo)?.partNo || 'WPW10321304';
  return `<div class="partset"><div class="chips" role="group" aria-label="Part numbers">${PARTSHOWS.map(([k, t]) => `<button data-partshow="${k}" aria-pressed="${at === k}">${t}</button>`).join('')}</div>
    ${r?.own ? `<div class="partown"><div class="chips" role="group" aria-label="Which end">${[['last', 'Last'], ['first', 'First']].map(([k, t]) => `<button data-partend="${k}" aria-pressed="${r.last === (k === 'last')}">${t}</button>`).join('')}</div><div class="step"><button data-partn="-1" aria-label="One less"${r.n < 2 ? ' disabled' : ''}>−</button><b aria-live="polite">${r.n}</b><button data-partn="1" aria-label="One more"${r.n >= PARTMOST ? ' disabled' : ''}>+</button></div></div>` : ''}
    ${r ? `<label class="ck"><input type="checkbox" id="${id}-both" data-partboth${r.both ? ' checked' : ''}> Whole number small beside it</label>` : ''}
    <p class="partex"><span class="dim sm">Like this</span><strong>${partText(ex)}</strong></p></div>`;
};
const PARTWHY = 'Counts letters and digits, not dashes. Two parts that would look the same get more of their number.';
{
  const keep = async v => { const done = setting('partShow', v); localStorage.partShow = v; draw(); await done; }, now = c => keep(partWord({ ...partRule(), ...c }));
  document.addEventListener('change', e => { if ('partboth' in (e.target.dataset || {})) now({ both: e.target.checked }); });
Object.assign(A, {
  partshow: k => keep(k === 'own' ? partWord({ last: true, n: 5, both: true, ...partRule(), own: true }) : k && partRule()?.both === false ? `${k}-alone` : k),
  partend: k => now({ last: k === 'last' }),
  partn: by => now({ n: Math.max(1, Math.min(PARTMOST, partRule().n + +by)) }),
});
}
