// The packing slip as slips.rs draws it, for the preview without the app behind it.
const slipPicture = settings => {
  const on = (k, d) => (settings[k] ?? d) === '1', sheet = settings.slipPaper === 'letter', [w, h] = sheet ? [612, 792] : [288, 432], p = sheet ? 48 : 18, out = [];
  const safe = s => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;');
  const t = (x, y, s, bold, v, end) => out.push(`<text x="${x}" y="${y}" font-size="${s}" font-weight="${bold ? 700 : 400}" font-family="Arial,sans-serif"${end ? ' text-anchor="end"' : ''}>${safe(v)}</text>`);
  const rule = at => out.push(`<rect x="${p}" y="${at}" width="${w - 2 * p}" height=".8"/>`), side = sheet ? 72 : 58;
  if (on('slipCode', '1')) {
    let d = ''; const c = side / 21;
    // The three corners of such a code, and something between them.
    const eye = (i, j) => i < 0 || j < 0 || i > 7 || j > 7 ? -1 : i < 7 && j < 7 && (i % 6 === 0 || j % 6 === 0 || i > 1 && i < 5 && j > 1 && j < 5) ? 1 : 0;
    for (let y = 0; y < 21; y++) for (let x = 0; x < 21; x++) { const e = Math.max(eye(x, y), eye(20 - x, y), eye(x, 20 - y)); if (e === 1 || e < 0 && (x * 7 + y * 13 + x * y) % 5 < 2) d += `M${(w - p - side + x * c).toFixed(2)} ${(p + y * c).toFixed(2)}h${c.toFixed(2)}v${c.toFixed(2)}h-${c.toFixed(2)}z`; }
    out.push(`<path d="${d}"/>`);
  }
  let y = p + 15; t(p, y, 15, true, settings.slipShop || 'Garage Parts'); y += 18; t(p, y, 12, true, 'Order 1042'); y += 14; t(p, y, 11, false, 'For Sam Taylor');
  if (sheet) for (const l of ['12 Example Street', 'Springfield, IL 62701']) { y += 14; t(p, y, 11, false, l); }
  y = Math.max(y, p + side) + 12; rule(y);
  for (const [n, name, no, place, c] of [[2, 'Dryer Drum Belt', 'DB-1012', 'Aisle 2, bin 4', 1250], [1, 'Refrigerator Water Filter', 'WF-330', 'Aisle 1, bin 9', 3895]]) {
    y += 18; t(p, y, 12, true, n); t(p + 32, y, 12, true, name); if (on('slipPrices', '0')) t(w - p, y, 11, false, `$${(n * c / 100).toFixed(2)}`, true);
    const sub = [on('slipNumbers', '1') && no, on('slipPlaces', '0') && place].filter(Boolean).join(', '); if (sub) { y += 13; t(p + 32, y, 9.5, false, sub); }
  }
  if (on('slipPrices', '0')) { y += 10; rule(y); for (const [k, v] of [['Parts', '$63.95'], ['Shipping and tax', '$9.48'], ['Total', '$73.43']]) { y += 15; t(p + 32, y, 11, k === 'Total', k); t(w - p, y, 11, k === 'Total', v, true); } }
  if (on('slipVideo', '0')) { y += 10; rule(y); const q = y + 9, c = 54 / 21; let d = ''; for (let j = 0; j < 21; j++) for (let i = 0; i < 21; i++) { const f = (a, b) => a > -1 && b > -1 && a < 7 && b < 7 ? (a % 6 === 0 || b % 6 === 0 || a > 1 && a < 5 && b > 1 && b < 5) : null, e = f(i, j) ?? f(20 - i, j) ?? f(i, 20 - j) ?? (i * 5 + j * 11 + i * j) % 5 < 2; if (e) d += `M${(p + i * c).toFixed(2)} ${(q + j * c).toFixed(2)}h${c.toFixed(2)}v${c.toFixed(2)}h-${c.toFixed(2)}z`; } out.push(`<path d="${d}"/>`); t(p + 68, q + 18, 12, true, 'How to install it'); t(p + 68, q + 33, 10.5, false, 'Dryer Drum Belt'); t(p + 68, q + 47, 10.5, false, 'Scan this with your phone’s camera.'); y = q + 54; }
  const room = sheet ? 95 : 46, lines = [];
  for (const l of (settings.slipNote || '').split('\n')) { let now = ''; for (const word of l.split(' ')) { if ((now + ' ' + word).length > room) { lines.push(now); now = word; } else now = now ? `${now} ${word}` : word; } if (now) lines.push(now); }
  if (lines.length) { y = h - p - 14 - 14 * Math.min(8, lines.length); rule(y); y += 4; for (const l of lines.slice(0, 8)) { y += 14; t(p, y, 10.5, false, l); } }
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" fill="#000">${out.join('')}</svg>`;
};
