'use strict';
// The shop runs on this phone itself, without a PC (alone.js, src-tauri/src/alone.rs).
const ALONE = document.documentElement.hasAttribute('data-alone'), HERE = ALONE ? 'phone' : 'computer';
// Backgrounds, panels and words are always gray. On top of that the app has two colors and no more. The first is for
// what you press, where you are and what is done. The second is for what waits for you. Charts are made of the same two.
// Red stays for what went wrong. Each layout of the Pack page has a pair of its own, which the whole app takes over.
const GRAYS = { light: { ground: '#eeeeee', bg: '#ffffff', ink: '#161616' }, dark: { ground: '#111111', bg: '#1c1c1c', ink: '#f2f2f2' } };
const PAIRS = [
  // id, the layout it belongs to, name, light mode, dark mode
  ['blue', '', 'Blue and yellow', '#2457b5', '#ffc53d', '#86b2ff', '#f5bd3a'],
  ['black', 'big', 'Black and yellow', '#1f1f1f', '#ffd21f', '#f2f2f2', '#ffd640'],
  ['plum', 'photo', 'Plum and teal', '#8c2f73', '#43b8a6', '#e8a0d6', '#4cc4b1'],
  ['teal', 'steps', 'Teal and coral', '#0b6b78', '#f58a62', '#6fd0da', '#ff9b75'],
  ['green', 'check', 'Green and gold', '#1c7046', '#ecb02e', '#83d6a0', '#ecb844'],
  ['brick', 'slip', 'Brick and sky', '#a23c1a', '#62b0dd', '#ff9f75', '#6cbbe6'],
  ['navy', 'who', 'Navy and rose', '#25407a', '#f07f8f', '#a3bcf0', '#f590a0'],
  ['gray', 'small', 'Gray and orange', '#3f454b', '#f08c2b', '#c9d0d6', '#f59a42'],
  ['sea', 'board', 'Sea and lime', '#0f6396', '#aacb3c', '#74c0ec', '#b7d64e'],
].map(([id, layout, name, l1, l2, d1, d2]) => ({ id, layout, name, light: [l1, l2], dark: [d1, d2] }));

const rgb = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16));
const hex = c => '#' + c.map(v => Math.round(Math.max(0, Math.min(255, v))).toString(16).padStart(2, '0')).join('');
const blend = (a, b, t) => { const x = rgb(a), y = rgb(b); return hex(x.map((v, i) => v + (y[i] - v) * t)); };
const bright = h => { const [r, g, b] = rgb(h).map(v => (v /= 255) <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4); return .2126 * r + .7152 * g + .0722 * b; };
const apart = (a, b) => { const [x, y] = [bright(a), bright(b)].sort((p, q) => q - p); return (x + .05) / (y + .05); };
const against = c => apart('#161616', c) >= apart('#ffffff', c) ? '#161616' : '#ffffff';
// Moves a color toward black or white until it stands out enough from everything it is shown on.
const clear = (c, on, want) => { const to = bright(on[0]) > .18 ? '#000000' : '#ffffff'; for (let t = 0; t <= 1; t += .05) { const x = blend(c, to, t); if (on.every(o => apart(x, o) >= want)) return x; } return to; };

const SHOPS = ['ebay', 'amazon', 'shopify', 'walmart', 'etsy', 'wix', 'godaddy', 'woo', 'squarespace', 'bigcommerce', 'magento', 'site'];
const RED = { light: '#b3202a', dark: '#ff8a8a' };
// Everything else is worked out from the two colors, so that words stay readable whatever is picked.
function shades([one, two], mode) {
  const g = GRAYS[mode], dark = mode === 'dark', on = [g.bg, g.ground], mix = t => blend(g.ink, g.bg, t), soft = mix(.945), read = c => clear(c, [...on, soft], 4.5);
  const v = { bg: g.bg, ground: g.ground, ink: g.ink, soft, line: mix(.88), ctl: clear(mix(.52), on, 3), dim: read(mix(.32)), k1: mix(.4), k2: mix(.6), k3: mix(.79), sale: mix(.52) };
  v.btn = clear(one, on, 3); v.onbtn = against(v.btn); v.mark = two; v.onmark = against(two);
  // Lighter shades of the two, for the bars and boxes that aren't the main thing.
  const faint = (c, t) => blend(c, g.bg, t);
  v.one = v.btn; v.two = clear(two, [g.bg], 1.6); v.one2 = faint(v.btn, .45); v.two2 = faint(v.two, .45); v.one3 = faint(v.btn, dark ? .78 : .86); v.two3 = faint(two, dark ? .72 : .72);
  v.ontwo3 = g.ink; v.k0 = v.btn; v.ch = v.btn; v.ch2 = v.one2; v.cb = v.two;
  for (const [k, c] of [['done', one], ['way', one], ['ship', two], ['back', RED[mode]]]) { v[k] = clear(c, [g.bg], 2.2); v[`${k}t`] = read(c); }
  // Stores in a chart, always in the same order. Their logos beside it have their real colors.
  const row = [v.one, v.two, v.one2, v.two2, blend(v.one, g.ink, .45), blend(v.two, g.ink, .4), v.k1, v.k2, v.k3, v.ctl, v.k1, v.k2];
  SHOPS.forEach((k, n) => { v[k] = row[n]; v[`${k}t`] = read(row[n]); });
  // Parts, postage, fees and what is left of a dollar.
  [v.two, v.two2, v.k3, v.one].forEach((c, n) => { v[`m${n + 1}`] = c; });
  return v;
}
const inline = (two, mode) => Object.entries(shades(two, mode)).map(([k, v]) => `--${k}:${v}`).join(';');

// Every hue as strong as the ready ones.
const ofHue = (h, mode) => { const s = .68, l = mode === 'dark' ? .66 : .42, f = n => { const k = (n + h / 30) % 12; return l - s * Math.min(l, 1 - l) * Math.max(-1, Math.min(k - 3, 9 - k, 1)); }; return hex([f(0), f(8), f(4)].map(v => v * 255)); };
const hueOf = c => { const [r, g, b] = rgb(c), top = Math.max(r, g, b), d = top - Math.min(r, g, b); return !d ? 0 : Math.round(60 * (top === r ? ((g - b) / d + 6) % 6 : top === g ? (b - r) / d + 2 : (r - g) / d + 4)) % 360; };

// What is picked: { look: '' | 'light' | 'dark', pair: '' | id | 'own', layout, mine: { light: [,], dark: [,] } }.
// With no pair, the colors come from the layout of the Pack page.
const OWN = () => ({ light: [ofHue(350, 'light'), '#e0a63a'], dark: [ofHue(350, 'dark'), '#e8b75a'] });
const colors = () => {
  let c = {}; try { c = JSON.parse(localStorage.colors || '{}'); } catch { /* start over */ }
  const is = v => /^#[0-9a-f]{6}$/.test(v), out = { look: ['light', 'dark'].includes(c.look) ? c.look : '', layout: PAIRS.some(p => p.layout === c.layout) ? c.layout : '', mine: OWN() };
  for (const m of ['light', 'dark']) {
    // Until 0.19 there was one color of one's own for each, and before 0.13 whole schemes.
    const old = Array.isArray(c.own) && c.own.find(o => o.id === c[m])?.btn, had = c.mine?.[m];
    if (is(old)) out.mine[m][0] = old;
    if (is(had)) out.mine[m][0] = had; else if (Array.isArray(had)) [0, 1].forEach(n => { if (is(had[n])) out.mine[m][n] = had[n]; });
  }
  const WAS = { harbor: 'blue', sea: 'blue', lagoon: 'teal', reef: 'teal', moss: 'green', pine: 'green', clay: 'brick', ember: 'brick', fig: 'plum', wine: 'plum', berry: 'gray', plum: 'gray' };
  out.pair = c.pair === undefined ? (c[c.look || 'light'] === 'own' || Array.isArray(c.own) ? 'own' : WAS[c[c.look || 'light']] || '') : c.pair === 'own' || PAIRS.some(p => p.id === c.pair) ? c.pair : '';
  return out;
};
const pairOf = (c, mode, id = c.pair) => id === 'own' ? c.mine[mode] : (PAIRS.find(p => id ? p.id === id : p.layout === c.layout) || PAIRS[0])[mode];
const modeNow = c => c.look || (night.matches ? 'dark' : 'light');
const night = matchMedia('(prefers-color-scheme:dark)');
function paintAs(mode) {
  const root = document.documentElement;
  root.style.colorScheme = mode;
  for (const [k, v] of Object.entries(shades(pairOf(colors(), mode), mode))) root.style.setProperty(`--${k}`, v);
}
const paint = () => paintAs(modeNow(colors()));
night.addEventListener('change', paint);
// The other window changed it.
addEventListener('storage', paint);
paint();
