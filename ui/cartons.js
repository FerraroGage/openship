'use strict';
// The box that a group goes in, seen before anything is weighed. cartons.rs picks it: the one that was used for the same
// things before, the smallest saved one that they fit in, or the usual one. The other monitors use this file too.
const inMetric = () => S.settings?.sizeUnit === 'cm';
const boxSide = n => { const v = inMetric() ? n * 2.54 : +n; return String(Math.round(v * 10) / 10); };
const hasBox = c => c?.long > 0 && c.wide > 0 && c.high > 0;
const boxSides = c => `${[c.long, c.wide, c.high].map(boxSide).join(' × ')} ${inMetric() ? 'cm' : 'in'}`;
const boxWhy = c => ({ kept: 'Used for these before', fits: 'The smallest that fits', usual: 'Your usual box', big: 'None of your boxes is big enough', cheap: 'Costs less to send' }[c.why] || '');
// Drawn in its real proportions, so that a flat box looks flat.
const boxArt = c => {
  const X = .866, Y = .5, m = Math.max(c.long, c.wide, c.high), l = Math.max(c.long, m * .06), w = Math.max(c.wide, m * .06), h = Math.max(c.high, m * .05);
  const k = Math.min(92 / ((l + w) * X), 72 / ((l + w) * Y + h)), P = (a, b, z) => [a * X - b * X, (a + b) * Y - z].map(n => n * k), all = [P(0, 0, h), P(l, 0, h), P(l, w, h), P(0, w, h), P(l, 0, 0), P(l, w, 0), P(0, w, 0)];
  const x0 = Math.min(...all.map(p => p[0])), y0 = Math.min(...all.map(p => p[1])), x1 = Math.max(...all.map(p => p[0])), y1 = Math.max(...all.map(p => p[1])), dx = (96 - x1 - x0) / 2, dy = (76 - y1 - y0) / 2;
  const at = p => `${(p[0] + dx).toFixed(1)},${(p[1] + dy).toFixed(1)}`, face = (cls, ...n) => `<polygon class="${cls}" points="${n.map(i => at(all[i])).join(' ')}"/>`;
  const tape = [P(0, w * .42, h), P(l, w * .42, h), P(l, w * .58, h), P(0, w * .58, h)];
  return `<svg class="boxart" viewBox="0 0 96 76" aria-hidden="true">${face('bl', 3, 2, 5, 6)}${face('br', 1, 2, 5, 4)}${face('bt', 0, 1, 2, 3)}<polygon class="tape" points="${tape.map(at).join(' ')}"/>${face('edge', 0, 1, 2, 3)}</svg>`;
};
// Another box, because it costs less to send. carriers.rs says which one and by how much, for all of them together.
const swapBox = c => `${c.name ? `${esc(c.name)}, ` : ''}${boxSides(c).replaceAll(' ', '\u00a0')}`;
const swapLine = x => `Use the <b>${swapBox(x.to)}</b>${x.to.name ? '' : ' box'}${x.saves > 0 ? `, $${(x.saves / 100).toFixed(2)} cheaper than the ${boxSides(x.was).replaceAll(' ', '\u00a0')}` : ''}.`;
const boxName_ = c => c.name || boxWhy(c);
