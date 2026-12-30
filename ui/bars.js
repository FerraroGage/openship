'use strict';
// Reads a bar code from a photo, for phones whose browser won't show live pictures from the camera: UPC and EAN, Code 128
// and Code 39. It goes over the photo line by line and only believes a code that two lines agree on.
const BARS = (() => {
  const EAN = ['3211', '2221', '2122', '1411', '1132', '1231', '1114', '1312', '1213', '3112'], FIRST = ['LLLLLL', 'LLGLGG', 'LLGGLG', 'LLGGGL', 'LGLLGG', 'LGGLLG', 'LGGGLL', 'LGLGLG', 'LGLGGL', 'LGGLGL'];
  const C128 = '212222 222122 222221 121223 121322 131222 122213 122312 132212 221213 221312 231212 112232 122132 122231 113222 123122 123221 223211 221132 221231 213212 223112 312131 311222 321122 321221 312212 322112 322211 212123 212321 232121 111323 131123 131321 112313 132113 132311 211313 231113 231311 112133 112331 132131 113123 113321 133121 313121 211331 231131 213113 213311 213131 311123 311321 331121 312113 312311 332111 314111 221411 431111 111224 111422 121124 121421 141122 141221 112214 112412 122114 122411 142112 142211 241211 221114 413111 241112 134111 111242 121142 121241 114212 124112 124211 411212 421112 421211 212141 214121 412121 111143 111341 131141 114113 114311 411113 411311 113141 114131 311141 411131 211412 211214 211232'.split(' ');
  const C39 = '0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ-. $/+%*', W39 = [0x34, 0x121, 0x61, 0x160, 0x31, 0x130, 0x70, 0x25, 0x124, 0x64, 0x109, 0x49, 0x148, 0x19, 0x118, 0x58, 0xD, 0x10C, 0x4C, 0x1C, 0x103, 0x43, 0x142, 0x13, 0x112, 0x52, 0x7, 0x106, 0x46, 0x16, 0x181, 0xC1, 0x1C0, 0x91, 0x190, 0xD0, 0x85, 0x184, 0xC4, 0xA8, 0xA2, 0x8A, 0x2A, 0x94];
  // How far some widths are from a pattern, as a part of its whole width.
  const off = (r, at, p, wide) => { let all = 0, worst = 0; for (let i = 0; i < p.length; i++) all += r[at + i]; const u = all / wide; for (let i = 0, s = 0; i < p.length; i++) { const d = Math.abs(r[at + i] - p[i] * u) / u; if (d > .75) return 9; s += d; worst = s; } return worst / p.length; };
  const best = (r, at, list, wide) => { let b = -1, d = .4; list.forEach((p, i) => { const x = off(r, at, p, wide); if (x < d) { d = x; b = i; } }); return b; };
  const nums = s => [...s].map(Number), L = EAN.map(nums), G = EAN.map(s => nums(s).reverse()), LG = [...L, ...G], P128 = C128.map(nums);
  const ean = (r, i) => {
    if (r.length < i + 59 || off(r, i, [1, 1, 1], 3) > .4) return;
    let at = i + 3, out = '', way = '';
    for (let n = 0; n < 6; n++, at += 4) { const d = best(r, at, LG, 7); if (d < 0) return; out += d % 10; way += d > 9 ? 'G' : 'L'; }
    if (off(r, at, [1, 1, 1, 1, 1], 5) > .45) return; at += 5;
    for (let n = 0; n < 6; n++, at += 4) { const d = best(r, at, L, 7); if (d < 0) return; out += d; }
    if (off(r, at, [1, 1, 1], 3) > .45) return;
    const f = FIRST.indexOf(way); if (f < 0) return;
    const all = f + out, sum = [...all].reduce((a, d, k) => a + d * (k % 2 ? 3 : 1), 0);
    return sum % 10 ? undefined : f ? all : out;
  };
  const c128 = (r, i) => {
    const s = best(r, i, P128, 11); if (s < 103) return;
    let set = s - 103, sum = s, at = i + 6, out = '', codes = [];
    for (; at + 6 < r.length; at += 6) { if (at + 7 <= r.length && off(r, at, [2, 3, 3, 1, 1, 1, 2], 13) < .3) break; const c = best(r, at, P128, 11); if (c < 0 || c > 102) return; codes.push(c); }
    if (codes.length < 3 || at + 7 > r.length || off(r, at, [2, 3, 3, 1, 1, 1, 2], 13) >= .3) return;
    const check = codes.pop(); codes.forEach((c, k) => { sum += c * (k + 1); }); if (sum % 103 !== check) return;
    let once = -1;
    for (const c of codes) { const now = once >= 0 ? once : set; once = -1; if (now === 2) { if (c < 100) { out += String(c).padStart(2, '0'); continue; } if (c === 100) set = 1; if (c === 101) set = 0; continue; } if (c < 96) { out += String.fromCharCode(now === 0 && c > 63 ? c - 64 : c + 32); continue; } if (c === 98) once = 1 - now; if (c === 99) set = 2; if (c === 100 && now === 0) set = 1; if (c === 101 && now === 1) set = 0; }
    return out;
  };
  const one39 = (r, at) => { const w = r.slice(at, at + 9); if (w.length < 9) return -1; const s = [...w].sort((a, b) => a - b), cut = (s[5] + s[6]) / 2; if (s[6] < s[5] * 1.5 || s[8] > s[0] * 6) return -1; return W39.indexOf(w.reduce((a, x) => a << 1 | (x > cut), 0)); };
  const c39 = (r, i) => { if (one39(r, i) !== 43) return; let out = ''; for (let at = i + 10; at + 9 <= r.length; at += 10) { const c = one39(r, at); if (c < 0) return; if (c === 43) return out.length > 2 ? out : undefined; out += C39[c]; } };
  // One line as the widths of what is light and dark in turn, starting with light. An edge is halfway between the
  // lightest and the darkest beside it, and between two dots it guesses where exactly. Thin bars in a dull photo need that.
  const runs = (g, from, step, n, least) => {
    const ends = []; let lo = 0, hi = 0, up = null; const at = i => g[from + i * step];
    for (let i = 1; i < n; i++) {
      const x = at(i);
      if (x < at(lo)) lo = i; if (x > at(hi)) hi = i;
      if (up !== false && at(hi) - x > least) { ends.push(hi); lo = i; up = false; } else if (up !== true && x - at(lo) > least) { if (up === false) ends.push(lo); hi = i; up = true; }
    }
    const out = []; let was = 0;
    for (let k = 1; k < ends.length; k++) {
      const a = ends[k - 1], b = ends[k], mid = (at(a) + at(b)) / 2, down = at(a) > at(b); let i = a; while (i < b && (down ? at(i) > mid : at(i) < mid)) i++;
      const p = at(i - 1), q = at(i), e = i - 1 + (p === q ? .5 : (p - mid) / (p - q)); out.push(Math.max(.1, e - was)); was = e;
    }
    out.push(n - was); return out;
  };
  const line = r => { for (const w of [r, [...(r.length % 2 ? r : [...r, 0])].reverse()]) for (let i = 1; i < w.length - 20; i += 2) { const quiet = w[i - 1], unit = (w[i] + w[i + 1] + w[i + 2]) / 3; if (quiet < unit * 3.5) continue; const c = ean(w, i) || c128(w, i) || c39(w, i); if (c) return c; } };
  const read = (g, wide, high) => {
    const seen = new Map(), look = (from, step, n) => { const c = line(runs(g, from, step, n, 28)) || line(runs(g, from, step, n, 12)); if (!c) return; const k = (seen.get(c) || 0) + 1; seen.set(c, k); return k > 1 ? c : undefined; };
    for (const every of [16, 5]) for (let k = 0; k < Math.max(wide, high); k += every) { // From the middle outwards
      const s = k & 1 ? 1 : -1, y = (high >> 1) + s * (k >> 1), x = (wide >> 1) + s * (k >> 1), c = y >= 0 && y < high && look(y * wide, 1, wide) || x >= 0 && x < wide && look(x, wide, high); if (c) return c; }
    return null;
  };
  // From a photo of any size. Small ones are read as they are.
  const photo = async file => {
    const b = await createImageBitmap(file);
    for (const most of [1400, 2400, 800]) {
      const by = Math.min(1, most / Math.max(b.width, b.height)), c = Object.assign(document.createElement('canvas'), { width: Math.round(b.width * by), height: Math.round(b.height * by) }), x = c.getContext('2d', { willReadFrequently: true });
      x.drawImage(b, 0, 0, c.width, c.height);
      const d = x.getImageData(0, 0, c.width, c.height).data, g = new Uint8Array(c.width * c.height); for (let i = 0; i < g.length; i++) g[i] = (d[i * 4] * 3 + d[i * 4 + 1] * 6 + d[i * 4 + 2]) / 10;
      const got = read(g, c.width, c.height); if (got) return got;
      if (by === 1 && most > 1000) break;
    }
    return null;
  };
  return { read, photo };
})();
// The button that opens the camera: the app's own on Android, and otherwise a photo.
const eyes = () => window.Phone?.code ? `<button class="btn" data-eyes>${icon('scan')}Camera</button>` : S.far || matchMedia('(pointer:coarse)').matches ? `<label class="btn" for="shelfpic">${icon('scan')}Photo</label><input id="shelfpic" type="file" accept="image/*" capture="environment" class="gone">` : '';
DRAW.scan = '<path d="M4 8V5a1 1 0 0 1 1-1h3M16 4h3a1 1 0 0 1 1 1v3M20 16v3a1 1 0 0 1-1 1h-3M8 20H5a1 1 0 0 1-1-1v-3M8 9v6M12 9v6M16 9v6"/>';
Object.assign(A, { eyes: () => window.Phone.code() });
// The Android app gives what it read to this.
window.phoneCode = code => { shelfScan(String(code)); const i = find(SHELF.found); return SHELF.lost ? `No part here has ${SHELF.lost}. Press Done to say which one it is.` : i ? `${i.name}, ${countNow(i.id)}. Show the next one.` : ''; };
document.addEventListener('change', guard(async e => {
  if (e.target.id !== 'shelfpic' || !e.target.files[0]) return;
  const file = e.target.files[0]; e.target.value = '';
  const code = await BARS.photo(file);
  if (code) shelfScan(code); else say('No bar code found in that photo. Hold the phone closer and straight, or type the number.');
}));
