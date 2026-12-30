'use strict';
// Color schemes. Someone picks five colors, and the shades between them are worked out here, so that
// words stay readable whatever they pick.
const PARTS = [['ground', 'Background'], ['bg', 'Panels'], ['ink', 'Text'], ['mark', 'Highlight'], ['btn', 'Buttons']];
// Backgrounds and panels are always gray, in different strengths. Only the highlight and the buttons bring a color.
const SCHEMES = [
  ['paper', 'Yellow', '#eeeeee', '#ffffff', '#161616', '#ffd84d', '#161616'],
  ['harbor', 'Blue', '#ebebeb', '#ffffff', '#171717', '#a6d1ff', '#1d5fb0'],
  ['moss', 'Green', '#ebebeb', '#ffffff', '#171717', '#b4e29a', '#24703f'],
  ['clay', 'Orange', '#ebebeb', '#ffffff', '#171717', '#ffb98a', '#b34a12'],
  ['berry', 'Graphite', '#dcdcdc', '#f6f6f6', '#141414', '#c9c9c9', '#2e2e2e'],
  ['night', 'Night', '#111111', '#1c1c1c', '#f2f2f2', '#ffd84d', '#f2f2f2'],
  ['sea', 'Night blue', '#141414', '#202020', '#f2f2f2', '#6fb8ff', '#6fb8ff'],
  ['pine', 'Night green', '#141414', '#202020', '#f2f2f2', '#86d690', '#86d690'],
  ['ember', 'Night orange', '#141414', '#202020', '#f2f2f2', '#ff9c5c', '#ff9c5c'],
  ['plum', 'Charcoal', '#262626', '#333333', '#f5f5f5', '#d0d0d0', '#f5f5f5'],
].map(([id, name, ground, bg, ink, mark, btn]) => ({ id, name, ground, bg, ink, mark, btn }));

const rgb = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16));
const hex = c => '#' + c.map(v => Math.round(Math.max(0, Math.min(255, v))).toString(16).padStart(2, '0')).join('');
const blend = (a, b, t) => { const x = rgb(a), y = rgb(b); return hex(x.map((v, i) => v + (y[i] - v) * t)); };
const bright = h => { const [r, g, b] = rgb(h).map(v => (v /= 255) <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4); return .2126 * r + .7152 * g + .0722 * b; };
const apart = (a, b) => { const [x, y] = [bright(a), bright(b)].sort((p, q) => q - p); return (x + .05) / (y + .05); };
const against = c => apart('#161616', c) >= apart('#ffffff', c) ? '#161616' : '#ffffff';
// Moves a color toward black or white until it stands out enough from everything it is shown on.
const clear = (c, on, want) => { const to = bright(on[0]) > .18 ? '#000000' : '#ffffff'; for (let t = 0; t <= 1; t += .05) { const x = blend(c, to, t); if (on.every(o => apart(x, o) >= want)) return x; } return to; };

const LIGHT = { ebay: '#6a4ce2', shopify: '#00a88a', amazon: '#e6a100', walmart: '#d9488f', etsy: '#2f7fd1', wix: '#0f7f9c', godaddy: '#5a8f2e', woo: '#9a4fb0', squarespace: '#7a6a55', site: '#b5532f', sale: '#666666', ship: '#a84b00', way: '#125cb3', done: '#176a3a', back: '#b3202a' };
const DARK = { ebay: '#8d78ee', shopify: '#00a888', amazon: '#d28e05', walmart: '#e24d8b', etsy: '#3d8fe0', wix: '#2aa3c4', godaddy: '#7bb04a', woo: '#bf78d4', squarespace: '#a8977f', site: '#dd7c56', sale: '#828282', ship: '#ff9d4d', way: '#79b4ff', done: '#6fcf97', back: '#ff8a8a' };
function shades(s) {
  const dark = bright(s.bg) < .18, P = dark ? DARK : LIGHT, on = [s.bg, s.ground], mix = t => blend(s.ink, s.bg, t), soft = mix(.945);
  const v = { bg: s.bg, ground: s.ground, ink: s.ink, mark: s.mark, btn: s.btn, onmark: against(s.mark), onbtn: against(s.btn), soft, line: mix(.88), ctl: clear(mix(.52), on, 3), dim: clear(mix(.32), [...on, soft], 4.5), k1: mix(.4), k2: mix(.6), k3: mix(.79), k0: s.btn, way: P.way, sale: P.sale };
  // Each store has one color for charts and one for its letters, which has to be readable.
  for (const k of ['ebay', 'shopify', 'amazon', 'walmart', 'etsy', 'wix', 'godaddy', 'woo', 'squarespace', 'site']) { v[k] = clear(P[k], [s.bg], 2.2); v[`${k}t`] = clear(P[k], [...on, soft], 4.5); }
  for (const k of ['ship', 'way', 'done', 'back']) v[k + 't'] = clear(P[k], [...on, soft], 4.5);
  v.way = v.wayt;
  return v;
}
const inline = s => Object.entries(shades(s)).map(([k, v]) => `--${k}:${v}`).join(';');

// What is picked: { look: '' | 'light' | 'dark', light: id, dark: id, own: [changed and added schemes] }
const colors = () => { let c = {}; try { c = JSON.parse(localStorage.colors || '{}'); } catch { /* start over */ } return { look: '', light: 'paper', dark: 'night', own: [], ...c }; };
const schemes = c => [...SCHEMES.map(s => c.own.find(o => o.id === s.id) || s), ...c.own.filter(o => !SCHEMES.some(s => s.id === o.id))];
const night = matchMedia('(prefers-color-scheme:dark)');
function paint() {
  const c = colors(), mode = c.look || (night.matches ? 'dark' : 'light'), all = schemes(c), s = all.find(s => s.id === c[mode]) || all.find(s => s.id === (mode === 'dark' ? 'night' : 'paper'));
  const root = document.documentElement;
  root.style.colorScheme = bright(s.bg) < .18 ? 'dark' : 'light';
  for (const [k, v] of Object.entries(shades(s))) root.style.setProperty(`--${k}`, v);
}
night.addEventListener('change', paint);
// The other window changed it.
addEventListener('storage', paint);
paint();
