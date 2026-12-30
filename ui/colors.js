'use strict';
// The shop runs on this phone itself, without a PC (alone.js, src-tauri/src/alone.rs).
const ALONE = document.documentElement.hasAttribute('data-alone'), HERE = ALONE ? 'phone' : 'computer';
// Color schemes. Backgrounds, panels and words are always gray. A scheme brings a color for buttons, one for highlights
// and two for charts. The shades between them are worked out here, so that words stay readable whatever is picked.
const GRAYS = { light: { ground: '#eeeeee', bg: '#ffffff', ink: '#161616' }, dark: { ground: '#111111', bg: '#1c1c1c', ink: '#f2f2f2' } };
const SCHEMES = [
  ['light', 'paper', 'Yellow', '#161616', '#ffd84d', '#d18f00', '#3b7dc4'],
  ['light', 'harbor', 'Blue', '#1f57c3', '#c9dcff', '#2f6fe0', '#e08a1e'],
  ['light', 'lagoon', 'Teal', '#0a6b78', '#bfe8ec', '#1090a0', '#e07a3c'],
  ['light', 'moss', 'Green', '#1b7044', '#c5ebcf', '#279159', '#d99a1f'],
  ['light', 'clay', 'Orange', '#b9490c', '#ffd5b5', '#e2691a', '#2f7fa8'],
  ['light', 'fig', 'Plum', '#86306f', '#f3d1e9', '#ad4793', '#3f9a86'],
  ['light', 'berry', 'Graphite', '#2e2e2e', '#d6d6d6', '#5f5f5f', '#a3a3a3'],
  ['dark', 'night', 'Yellow', '#ffd84d', '#5a4a12', '#f0c22e', '#5fa3ea'],
  ['dark', 'sea', 'Blue', '#8ab8ff', '#234273', '#5c9bff', '#f0a448'],
  ['dark', 'reef', 'Teal', '#74d3dc', '#164b52', '#37b5c2', '#f0935c'],
  ['dark', 'pine', 'Green', '#86d9a3', '#1f5034', '#4cbb79', '#e8b84a'],
  ['dark', 'ember', 'Orange', '#ffa670', '#5f3418', '#f2843f', '#5db0d8'],
  ['dark', 'wine', 'Plum', '#eba3dc', '#582c4f', '#cf79ba', '#5fc2ab'],
  ['dark', 'plum', 'Graphite', '#e8e8e8', '#4b4b4b', '#b4b4b4', '#777777'],
].map(([mode, id, name, btn, mark, chart, chart2]) => ({ mode, id, name, ...GRAYS[mode], btn, mark, chart, chart2 }));

const rgb = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16));
const hex = c => '#' + c.map(v => Math.round(Math.max(0, Math.min(255, v))).toString(16).padStart(2, '0')).join('');
const blend = (a, b, t) => { const x = rgb(a), y = rgb(b); return hex(x.map((v, i) => v + (y[i] - v) * t)); };
const bright = h => { const [r, g, b] = rgb(h).map(v => (v /= 255) <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4); return .2126 * r + .7152 * g + .0722 * b; };
const apart = (a, b) => { const [x, y] = [bright(a), bright(b)].sort((p, q) => q - p); return (x + .05) / (y + .05); };
const against = c => apart('#161616', c) >= apart('#ffffff', c) ? '#161616' : '#ffffff';
// Moves a color toward black or white until it stands out enough from everything it is shown on.
const clear = (c, on, want) => { const to = bright(on[0]) > .18 ? '#000000' : '#ffffff'; for (let t = 0; t <= 1; t += .05) { const x = blend(c, to, t); if (on.every(o => apart(x, o) >= want)) return x; } return to; };

const LIGHT = { ebay: '#6a4ce2', shopify: '#00a88a', amazon: '#e6a100', walmart: '#d9488f', etsy: '#2f7fd1', wix: '#0f7f9c', godaddy: '#5a8f2e', woo: '#9a4fb0', squarespace: '#7a6a55', site: '#b5532f', sale: '#666666', ship: '#a84b00', way: '#125cb3', done: '#176a3a', back: '#b3202a' };
// Parts, postage, fees and what is left of a dollar.
const DOLLAR = { light: ['#2f7fd1', '#e6a100', '#d9488f', '#00a88a'], dark: ['#3d8fe0', '#d28e05', '#e24d8b', '#00a888'] };
const DARK = { ebay: '#8d78ee', shopify: '#00a888', amazon: '#d28e05', walmart: '#e24d8b', etsy: '#3d8fe0', wix: '#2aa3c4', godaddy: '#7bb04a', woo: '#bf78d4', squarespace: '#a8977f', site: '#dd7c56', sale: '#828282', ship: '#ff9d4d', way: '#79b4ff', done: '#6fcf97', back: '#ff8a8a' };
function shades(s) {
  const dark = bright(s.bg) < .18, P = dark ? DARK : LIGHT, on = [s.bg, s.ground], mix = t => blend(s.ink, s.bg, t), soft = mix(.945);
  const v = { bg: s.bg, ground: s.ground, ink: s.ink, mark: s.mark, btn: s.btn, onmark: against(s.mark), onbtn: against(s.btn), soft, line: mix(.88), ctl: clear(mix(.52), on, 3), dim: clear(mix(.32), [...on, soft], 4.5), k1: mix(.4), k2: mix(.6), k3: mix(.79), k0: s.btn, way: P.way, sale: P.sale };
  // Bars: the one that stands out, the others, and a second color for another kind of thing.
  v.ch = clear(s.chart || s.btn, [s.bg], 2.2); v.ch2 = blend(v.ch, s.bg, .42); v.cb = clear(s.chart2 || '#3b7dc4', [s.bg], 2.2);
  // Each store has one color for charts and one for its letters, which has to be readable.
  for (const k of ['ebay', 'shopify', 'amazon', 'walmart', 'etsy', 'wix', 'godaddy', 'woo', 'squarespace', 'site']) { v[k] = clear(P[k], [s.bg], 2.2); v[`${k}t`] = clear(P[k], [...on, soft], 4.5); }
  for (const k of ['ship', 'way', 'done', 'back']) v[k + 't'] = clear(P[k], [...on, soft], 4.5);
  DOLLAR[dark ? 'dark' : 'light'].forEach((c, n) => { v[`m${n + 1}`] = c; });
  v.way = v.wayt;
  return v;
}
const inline = s => Object.entries(shades(s)).map(([k, v]) => `--${k}:${v}`).join(';');

// One color of somebody's own, and the rest of a scheme around it.
const ownScheme = (mode, color) => {
  const g = GRAYS[mode], warm = (([r, , b]) => r > b)(rgb(color));
  return { mode, id: 'own', name: 'Your own', ...g, btn: clear(color, [g.bg, g.ground], 3), mark: blend(color, g.bg, mode === 'dark' ? .62 : .72), chart: color, chart2: warm ? (mode === 'dark' ? '#5fa3ea' : '#3b7dc4') : (mode === 'dark' ? '#f0a448' : '#e08a1e') };
};
// Every hue as strong as the ready ones.
const ofHue = (h, mode) => { const s = .68, l = mode === 'dark' ? .66 : .42, f = n => { const k = (n + h / 30) % 12; return l - s * Math.min(l, 1 - l) * Math.max(-1, Math.min(k - 3, 9 - k, 1)); }; return hex([f(0), f(8), f(4)].map(v => v * 255)); };
const hueOf = c => { const [r, g, b] = rgb(c), top = Math.max(r, g, b), d = top - Math.min(r, g, b); return !d ? 0 : Math.round(60 * (top === r ? ((g - b) / d + 6) % 6 : top === g ? (b - r) / d + 2 : (r - g) / d + 4)) % 360; };

// What is picked: { look: '' | 'light' | 'dark', light: id, dark: id, mine: { light, dark } }, with 'own' for one's own.
const MAIN = { light: 'paper', dark: 'night' };
const colors = () => {
  let c = {}; try { c = JSON.parse(localStorage.colors || '{}'); } catch { /* start over */ }
  const out = { look: ['light', 'dark'].includes(c.look) ? c.look : '', mine: {} };
  for (const m of ['light', 'dark']) {
    // Before 0.13 whole schemes could be made. What is left of one is the color of its buttons.
    const old = Array.isArray(c.own) && c.own.find(o => o.id === c[m] && !SCHEMES.some(s => s.id === o.id)), is = v => /^#[0-9a-f]{6}$/.test(v);
    out.mine[m] = is(c.mine?.[m]) ? c.mine[m] : is(old?.btn) ? old.btn : ofHue(350, m);
    out[m] = c[m] === 'own' || old ? 'own' : SCHEMES.some(s => s.id === c[m] && s.mode === m) ? c[m] : MAIN[m];
  }
  return out;
};
const schemesOf = (c, mode) => [...SCHEMES.filter(s => s.mode === mode), ownScheme(mode, c.mine[mode])];
const schemeOf = (c, mode) => schemesOf(c, mode).find(s => s.id === c[mode]);
const modeNow = c => c.look || (night.matches ? 'dark' : 'light');
const night = matchMedia('(prefers-color-scheme:dark)');
function paint() {
  const c = colors(), s = schemeOf(c, modeNow(c));
  const root = document.documentElement;
  root.style.colorScheme = bright(s.bg) < .18 ? 'dark' : 'light';
  for (const [k, v] of Object.entries(shades(s))) root.style.setProperty(`--${k}`, v);
}
night.addEventListener('change', paint);
// The other window changed it.
addEventListener('storage', paint);
paint();
