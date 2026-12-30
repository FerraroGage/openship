'use strict';
// Stands in for the Rust half of the app, so that the screens work in a browser. Nothing is saved.
(() => {
  const now = () => { const d = new Date(), p = n => String(n).padStart(2, '0'); return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}:00`; };
  const real = what => { throw `The real app ${what} here.`; };
  let items, history, next, before;
  const keyOf = lines => lines.map(l => `${l.item}x${l.count}`).sort().join(' ');
  const settings = { auto: '0', mockup: '1', boxes: JSON.stringify([{ name: 'Small box', long: 9, wide: 6, high: 4, weight: 4 }, { name: 'Medium box', long: 14, wide: 10, high: 6, weight: 8 }, { name: 'Long box', long: 26, wide: 13, high: 7, weight: 14 }, { name: 'Flat box', long: 22, wide: 18, high: 4, weight: 12 }, { name: 'Bubble mailer', long: 9, wide: 6, high: 1, weight: 1 }]), autoVoice: window.Phone?.ownSay ? '1' : '0' };
  let orders = [], run = null, saying = '', heard = [], sure = '';
  const empty = { name: '', brand: '', kind: '', partNo: '', count: 1, place: '', notes: '', care: '', condition: '3000', price: '', cost: '', supplier: '', weight: '', category: '', upc: '', asin: '', sku: '', alt: '', replaces: '', fits: '', serials: '', photo: '', sample: false, onEbay: false };
  const add = (i, what) => {
    const id = next++;
    items.unshift({ ...empty, ...i, id, no: `WH-${1000 + id}`, deleted: null });
    history[id] = [{ at: now(), what }];
    return items[0];
  };
  const stamp = h => { const d = new Date(Date.now() - h * 36e5), p = n => String(n).padStart(2, '0'); return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}:00`; };
  const utc = h => new Date(Date.now() - h * 36e5).toISOString();
  // Where a sample parcel would be, going by how long ago it left. One is stuck and one needs a look.
  const tracked = (n, gone, city, state) => {
    const t = (state_, what, place, h, due = '') => ({ state: state_, what, place, at: h == null ? '' : utc(h), due, looked: utc(1) }), day = h => utc(h).slice(0, 10);
    if (gone < 14) return t('label', '', '', null, day(gone - 96));
    if (gone < 40) return t('moving', 'Accepted at the post office', 'Boise, ID', gone - 5, day(gone - 96));
    if (gone < 80) return n % 2 ? t('moving', 'Departed the regional facility', 'Salt Lake City, UT', 9, day(-26)) : t('out', 'Out for delivery', `${city}, ${state}`, 3, day(0));
    if (n % 19 === 7) return t('problem', 'Nobody was there to take it. A notice was left.', `${city}, ${state}`, gone - 90);
    if (n % 23 === 5) return t('moving', 'Arrived at the regional facility', 'Denver, CO', gone - 20);
    return t('delivered', 'Delivered', `${city}, ${state}`, gone - 78);
  };
  // Made-up prices that follow the weight and the box. One that is higher than 5 inches costs more, so a flat one can win.
  const PRICES = [['USPS', 'USPS Ground Advantage', 480, 7, 4], ['UPS', 'UPS Ground Saver', 462, 7, 5], ['UPS', 'UPS Ground', 830, 9, 3], ['FedEx', 'FedEx Home Delivery', 815, 10, 3], ['USPS', 'USPS Priority Mail', 790, 14, 2], ['UPS', 'UPS 2nd Day Air', 1760, 22, 2], ['FedEx', 'FedEx 2Day', 1910, 24, 2]];
  const airOf = c => { const s = sidesOf(c); return Math.round(Math.max(0, s[0] * s[1] * s[2] - 216) * .05) + (s[2] > 5 ? 240 : 0); };
  let kinds = [];
  const priced = ids => {
    // Everything with the same things in it goes in the same box: the first one, unless another costs less.
    kinds = [...new Set(ids.map(id => order(id).key))].map(key => { const l = ids.filter(id => order(id).key === key), o = order(l[0]), c = cartonOf(o); return { ids: l, boxes: [{ c, oz: o.parcel?.ounces || 16 }, ...othersFor(o, c)] }; });
    const v = PRICES.map(([c, service, base, oz, days]) => {
      const sum = (k, b) => k.ids.length * (base + Math.round(oz * b.oz) + airOf(b.c)), swaps = [];
      const total = kinds.reduce((a, k) => { const all = k.boxes.map(b => sum(k, b)), low = Math.min(...all), at = all.indexOf(low); if (at) swaps.push({ ids: k.ids, to: k.boxes[at].c, was: k.boxes[0].c, saves: all[0] - low }); return a + low; }, 0);
      return { key: service, carrier: c.toLowerCase(), service, days, cheapest: false, quickest: false, total, swaps };
    }).sort((a, b) => a.total - b.total || (b.carrier === 'usps') - (a.carrier === 'usps'));
    v[0].cheapest = true;
    v.filter(c => c.days === Math.min(...v.map(c => c.days)))[0].quickest = true;
    return v;
  };
  let quotes = 0, shown = null;
  const quoteOf = (ids, choices, key) => { const c = choices.find(c => c.key === key); quoted = ids; return shown = { id: ++quotes, practice: false, allowed: false, total: c.total, service: c.service, picked: key, rates: ids.map(id => [id, '', 0]), choices, swaps: c.swaps }; };
  // The same rule as in carriers.rs.
  const best = (v, fast) => {
    const p = settings.prefer ?? 'usps', up = +(settings.preferUpTo ?? 50), soon = Math.min(...v.map(c => c.days)), fit = v.filter(c => !fast || c.days === soon), mine = fit.find(c => c.carrier === p);
    return (mine && mine.total <= fit[0].total + up * quoted.length ? mine : fit[0]).key;
  };
  // The sample parts and orders are the ones that the real app has.
  const sampleParts = () => window.SAMPLE.parts.map(({ madeUp, ...p }) => add({ ...p, count: +p.count, sample: true }, 'Added as a sample'));
  const samples = () => {
    const { orders: made } = window.SAMPLE;
    const mine = sampleParts();
    const at = h => new Date(Date.now() - h * 36e5).toISOString();
    orders.push(...made.map((o, n) => {
      const lines = o.lines.map(([k, count], i) => { const p = mine[k]; return { ext: `${i}`, sku: p.sku, partNo: p.partNo, name: p.name, options: '', count, price: Math.round(p.price * 100), item: p.id, place: p.place, ...(i || !o.asks ? {} : { said: o.asks }), ...(i || !o.mark ? {} : { note: o.mark }) }; });
      const shipped = o.status === 'shipped', ounces = lines.reduce((a, l) => a + l.count * (+mine.find(p => p.id === l.item).weight || 0), 0);
      return { id: orders.length + n + 1, store: 'sample', via: o.via, ext: o.no, no: o.no, to: { name: o.name, company: '', street1: o.street, street2: '', city: o.city, state: o.state, zip: o.zip, country: 'US', phone: '' }, total: lines.reduce((a, l) => a + l.count * l.price, 0) + (o.shipping || 0), ...(o.shipping ? { shipPaid: o.shipping } : {}), placed: at(o.hours), due: at(o.hours - 48), service: o.service, said: o.said || '', gift: '', until: '', whose: '', status: o.status, refunded: o.refunded, why: o.why || '', packed: shipped, packedAt: '', shippedAt: shipped ? stamp(o.hours - 20) : '', note: '', key: keyOf(lines), parcel: ounces ? { ounces: ounces + 4, long: 9, wide: 6, high: 4 } : null, lines,
        label: { state: shipped ? 'bought' : '', file: '', carrier: o.carrier || (shipped ? 'USPS' : ''), service: shipped ? o.carrier === 'UPS' ? 'UPS Ground' : 'USPS Ground Advantage' : '', tracking: shipped ? `PREVIEW${1000 + n}` : '', cost: o.postage, at: shipped ? stamp(o.hours - 20) : '', told: true }, track: shipped ? tracked(n, o.hours - 20, o.city, o.state) : null, check: null };
    }));
    orders.sort((a, b) => b.placed.localeCompare(a.placed));
    // Something for the page Returns to show.
    const out = orders.filter(o => o.status === 'shipped' && !o.refunded && o.track?.state === 'delivered');
    for (const [n, why] of [[4, 'fit'], [11, 'unneeded']]) if (out[n]) Object.assign(out[n], { why, back: { state: 'bought', carrier: 'USPS', service: 'USPS Ground Advantage', tracking: `PREVIEW${3000 + n}`, cost: 640, at: stamp(30 + n) } });
    for (const [n, why, good] of [[7, 'fit', 1], [15, 'broken', 0], [21, 'wrong', 1]]) if (out[n]) Object.assign(out[n], { why, returned: { at: stamp(20 * n), shelf: out[n].lines.map((l, i) => i || !good ? 0 : 1), broken: out[n].lines.map((l, i) => i || good ? 0 : 1) } });
  };
  const fill = () => { [items, history, next, before, orders, run] = [[], {}, 1, null, [], null]; samples(); };
  fill();
  const get = id => items.find(i => i.id === id);
  // The box, the way cartons.rs picks it.
  const boxesFor = new Map(), pickedFor = new Set(), usualBox = () => ({ long: +(settings.boxLong || 9), wide: +(settings.boxWide || 6), high: +(settings.boxHigh || 4) }), sidesOf = b => [+b.long, +b.wide, +b.high].sort((a, b) => b - a), myBoxes = () => { try { return JSON.parse(settings.boxes || '[]'); } catch { return []; } };
  const namedBox = (b, why) => ({ long: +b.long, wide: +b.wide, high: +b.high, name: myBoxes().find(m => sidesOf(m).join() === sidesOf(b).join())?.name || '', why });
  const partSizes = o => { const all = o.lines.flatMap(l => { const n = (String(get(l.item)?.size || '').match(/[\d.]+/g) || []).map(Number); return Array(l.count).fill(n.length === 3 ? n.sort((a, b) => b - a) : null); }); return all.length && !all.includes(null) ? all : null; };
  const pileOf = all => [Math.max(...all.map(s => s[0])), Math.max(...all.map(s => s[1])), all.reduce((a, s) => a + s[2], 0)].sort((a, b) => b - a), vol = s => s[0] * s[1] * s[2], into = (s, r) => s.every((n, i) => n <= r[i] + .01);
  const theyFit = (all, b) => { const r = sidesOf(b); return all.every(s => into(s, r)) && (into(pileOf(all), r) || all.reduce((a, s) => a + vol(s), 0) <= vol(r) * .6); };
  // The other boxes worth asking about, as cartons.rs has them, each with its own weight.
  const othersFor = (o, c) => {
    if (settings.tryBoxes === '0' || pickedFor.has(o.key) || !o.parcel) return [];
    const now = sidesOf(c), all = partSizes(o), of = b => +myBoxes().find(m => sidesOf(m).join() === sidesOf(b).join())?.weight || 0, seen = new Set([now.join()]);
    const can = [...myBoxes(), usualBox()].filter(b => { const s = sidesOf(b), k = s.join(); if (seen.has(k) || !(all ? theyFit(all, b) : into(now, s))) return false; return seen.add(k); }).sort((a, b) => vol(sidesOf(a)) - vol(sidesOf(b)));
    return [...can.slice(0, 2), ...can.slice(2).sort((a, b) => sidesOf(a)[2] - sidesOf(b)[2]).slice(0, 1)].map(b => ({ c: namedBox(b, 'cheap'), oz: o.parcel.ounces + (of(b) ? of(b) - of(c) : 0) }));
  };
  const cartonOf = o => {
    if (o.label.state && o.boughtBox) return o.boughtBox;
    if (boxesFor.has(o.key)) return namedBox(boxesFor.get(o.key), 'kept');
    const all = partSizes(o); if (!all) return namedBox(usualBox(), 'usual');
    const pile = pileOf(all), fit = [...myBoxes(), usualBox()].filter(b => theyFit(all, b)).sort((a, b) => vol(sidesOf(a)) - vol(sidesOf(b)))[0];
    return fit ? namedBox(fit, 'fits') : { long: Math.ceil(pile[0]), wide: Math.ceil(pile[1]), high: Math.ceil(pile[2]), name: '', why: 'big' };
  };
  const withBox = o => { o.carton = cartonOf(o); if (o.parcel && o.status !== 'shipped') Object.assign(o.parcel, { long: o.carton.long, wide: o.carton.wide, high: o.carton.high }); return o; };
  const log = (id, what) => history[id].unshift({ at: now(), what });
  // A kit has as many as its parts allow, and its parts stand on the orders.
  let buys = [];
  const kits = () => {
    for (const i of items) if (i.kit?.length) i.count = Math.min(...i.kit.map(p => Math.floor((get(p.item)?.count || 0) / p.count)));
    for (const l of orders.flatMap(o => o.lines)) { const k = get(l.item)?.kit; if (k?.length) l.inside = k.map(p => { const i = get(p.item); return { item: p.item, count: p.count, name: i.name, partNo: i.partNo, place: i.place, care: i.care || '', serials: !!i.serials, lot: i.serials === 'lot' }; }); else delete l.inside; l.serials = !!get(l.item)?.serials; l.lot = get(l.item)?.serials === 'lot'; }
  };
  const keep = () => { before = structuredClone([items, history]); };
  const tidy = p => p.split(',').map(s => s.trim()).filter(Boolean).join(', ');

  // The smallest scan code there is, 21 dots wide. Enough for WH- and up to 17 more letters.
  function code(text) {
    const bits = [], put = (v, n) => { for (let i = n - 1; i >= 0; i--) bits.push(v >> i & 1); };
    const set = '0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:';
    put(2, 4); put(text.length, 9);
    for (let i = 0; i < text.length; i += 2) i + 1 < text.length ? put(set.indexOf(text[i]) * 45 + set.indexOf(text[i + 1]), 11) : put(set.indexOf(text[i]), 6);
    put(0, Math.min(4, 128 - bits.length));
    while (bits.length % 8) bits.push(0);
    const data = [];
    for (let i = 0; i < bits.length; i += 8) data.push(parseInt(bits.slice(i, i + 8).join(''), 2));
    for (let k = 0; data.length < 16; k++) data.push(k % 2 ? 17 : 236);
    const exp = [], lg = [];
    for (let i = 0, x = 1; i < 255; i++) { exp[i] = x; lg[x] = i; x = x << 1 ^ (x > 127 ? 285 : 0); }
    const mul = (a, b) => a && b ? exp[(lg[a] + lg[b]) % 255] : 0;
    let gen = [1];
    for (let i = 0; i < 10; i++) { const g = [...gen, 0]; gen.forEach((c, j) => { g[j + 1] ^= mul(c, exp[i]); }); gen = g; }
    const rest = [...data, ...Array(10).fill(0)];
    for (let i = 0; i < 16; i++) { const c = rest[i]; gen.forEach((g, j) => { rest[i + j] ^= mul(g, c); }); }
    const all = [...data, ...rest.slice(16)].flatMap(b => [...Array(8)].map((_, i) => b >> 7 - i & 1));
    const m = Array.from({ length: 21 }, () => Array(21).fill(null));
    for (const [r, c] of [[0, 0], [0, 14], [14, 0]]) for (let y = -1; y < 8; y++) for (let x = -1; x < 8; x++)
      if (m[r + y]?.[c + x] !== undefined) m[r + y][c + x] = +(x >= 0 && x < 7 && y >= 0 && y < 7 && (x % 6 === 0 || y % 6 === 0 || (x > 1 && x < 5 && y > 1 && y < 5)));
    for (let i = 8; i < 13; i++) m[6][i] = m[i][6] = +(i % 2 === 0);
    const f = [...'101010000010010'].map(Number); // Medium correction, pattern 0
    for (let i = 0; i < 15; i++) {
      const [r, c] = i < 6 ? [8, i] : i < 8 ? [8, i + 1] : i === 8 ? [7, 8] : [14 - i, 8];
      m[r][c] = f[i];
      if (i < 7) m[20 - i][8] = f[i]; else m[8][6 + i] = f[i];
    }
    m[13][8] = 1;
    let n = 0;
    for (let c = 20, up = true; c > 0; c -= 2, up = !up) {
      if (c === 6) c--;
      for (let k = 0; k < 21; k++) for (const x of [c, c - 1]) { const y = up ? 20 - k : k; if (m[y][x] === null) m[y][x] = all[n++] ^ +((x + y) % 2 === 0); }
    }
    return m;
  }
  const text = s => s.replace(/&/g, '&amp;').replace(/</g, '&lt;');
  const cut = (s, n) => s.length > n ? `${s.slice(0, n - 1).trim()}...` : s;
  function label(i, small) {
    const [w, h] = small ? [162, 90] : [189, 72], side = 58, d = side / 21, top = (h - side) / 2, big = i.partNo || i.no, room = w - 80;
    const rows = [[cut(i.name, room / 4.1 | 0), 9, "700 9px Arial,sans-serif"], [big, Math.min(14, room / big.length / .6), 'mono'], ...(i.partNo ? [[i.no, 6.5, "400 6.5px Arial,sans-serif"]] : []), ...(i.place ? [[cut(i.place, room / 3.2 | 0), 6.5, "400 6.5px Arial,sans-serif"]] : [])];
    let y = (h - rows.reduce((a, r) => a + r[1] + 3, -3)) / 2;
    const words = rows.map(([t, s, font]) => { y += s; const o = `<text x="73" y="${y - s * .2}" style="font:${font === 'mono' ? `700 ${s}px 'Courier New',monospace` : font}">${text(t)}</text>`; y += 3; return o; }).join('');
    const dots = code(i.no).flatMap((r, y) => r.map((on, x) => on ? `M${7 + x * d} ${top + y * d}h${d}v${d}h-${d}z` : '')).join('');
    return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" role="img" aria-label="Label"><path d="${dots}" shape-rendering="crispEdges"/>${words}</svg>`;
  }

  // Packing: a short version of what the real one does.
  const order = id => orders.find(o => o.id === id);
  let quoted = [], waiting = [], flow = { pace: '' }, timer = 0;
  const ears = {}, tell = e => ears.pack?.(e), news = (n, payload) => ears[n]?.({ payload: structuredClone(payload ?? (n === 'practice' ? flow : null)) });
  // Only the setup shows what a voice would do, and only when the address ends in #setup.
  const demo = location.hash === '#setup';
  let files = false, watch = 0, benched = 0;
  const MICS = [{ id: 'm1', name: 'Headset (USB Audio)', usual: false }, { id: 'm2', name: 'Webcam (HD Camera)', usual: true }, { id: 'm3', name: 'Stereo Mix (Sound card)', usual: false, own: true }].map(d => ({ own: false, call: false, ...d }));
  const OUTS = [{ id: 's1', name: 'Headset (USB Audio)', usual: false }, { id: 's2', name: 'Speakers (Sound card)', usual: true }, { id: 's3', name: 'Monitor (HDMI)', usual: false }].map(d => ({ own: false, call: false, ...d }));
  const NAMES = ['June', 'Ada', 'Mara', 'Nell', 'Rosa', 'Hank', 'Cole', 'Dean', 'Omar', 'Theo'];
  setInterval(() => { if (watch > Date.now()) { const t = Date.now() / 1000, talk = Math.max(0, Math.sin(t * 5) * Math.sin(t * 1.3)); news('mics', MICS.map((d, k) => ({ ...d, level: [.12 + talk * .7, .2 + talk * .35, 0][k], shut: false, blocked: false }))); } }, 100);
  // Practice orders, a shorter version of practice.rs, and what the packing list makes of new ones (pack.rs).
  const any = l => l[Math.random() * l.length | 0], WHO = ['Alma Ashworth', 'Dominic Carver', 'Greta Holloway', 'Farid Norwood', 'Odette Mercado', 'Wade Lindgren', 'Tamsin Oakes', 'Ulises Rutledge', 'Verna Pemberton', 'Bruno Jessup', 'Clarice Fontaine', 'Sanjay Birch'], TOWN = [['Bangor', 'ME', '04401'], ['Erie', 'PA', '16501'], ['Macon', 'GA', '31201'], ['Dayton', 'OH', '45402'], ['Fargo', 'ND', '58102'], ['Omaha', 'NE', '68102'], ['Waco', 'TX', '76701'], ['Reno', 'NV', '89501'], ['Eugene', 'OR', '97401']];
  const NO = { ebay: n => `00-00000-0${n}`, walmart: n => `200000000${n}`, amazon: n => `000-0000000-000${n}`, etsy: n => `300000${n}`, shopify: n => `#${n}` };
  let made = 0;
  const practice = n => {
    if (!items.some(i => i.sample)) sampleParts();
    const parts = items.filter(i => !i.deleted && i.sample);
    if (!parts.length) throw 'The sample parts are in the trash. Put one back first.';
    for (let k = 0; k < n; k++) {
      const no = ++made, odd = no % 6 === 4 ? ['stock', 'address', 'cancel', 'weight'][(no / 6 | 0) % 4] : '', line = (p, count, i = 0) => ({ ext: `${i}`, sku: p.sku || p.partNo || p.no, partNo: p.partNo, name: p.name, options: '', count, price: Math.round(p.price * 100), item: p.id, place: p.place });
      const like = orders.filter(o => o.store === 'sample' && o.status === 'ready' && !o.packed && o.lines.every(l => parts.some(p => p.id === l.item))), low = [...parts].sort((a, b) => a.count - b.count)[0], have = parts.filter(p => p.count > 0);
      const lines = odd === 'stock' ? [line(low, low.count + 1)] : odd === 'weight' ? [...new Set([any(parts), any(parts), any(parts)])].map((p, i) => line(p, 3, i)) : like.length && Math.random() < .5 ? structuredClone(any(like).lines).map(({ said, note, ...l }) => l) : [line(any(have.length ? have : parts), any([1, 1, 1, 1, 2]))];
      const [city, state, zip] = any(TOWN), via = any(Object.keys(NO)), oz = lines.reduce((a, l) => a + l.count * (+get(l.item).weight || 0), 0), key = lines.map(l => `${l.item}x${l.count}`).sort().join(' ');
      const o = { id: Math.max(0, ...orders.map(o => o.id)) + 1, store: 'sample', via, ext: `practice-${no}`, no: NO[via](2000 + no), to: { name: any(WHO), company: '', street1: odd === 'address' ? '' : `${100 + no * 7} Example Street`, street2: '', city, state, zip, country: 'US', phone: '' }, total: lines.reduce((a, l) => a + l.count * l.price, 0), placed: utc(0), due: utc(-any([8, 24, 48, 72])), service: 'Standard', status: 'ready', refunded: false, why: '', packed: false, packedAt: '', shippedAt: '', note: '', key, parcel: orders.find(o => o.key === key && o.parcel)?.parcel || (oz && odd !== 'weight' ? { ounces: oz + 4, long: 9, wide: 6, high: 4 } : null), lines, label: { state: '', file: '', carrier: '', service: '', tracking: '', cost: 0, at: '', told: true }, track: null, check: null };
      orders.unshift(o);
      if (run) waiting.push(o.id);
      if (odd === 'cancel') setTimeout(() => { if (o.status !== 'ready' || o.packed || !orders.includes(o)) return; o.status = 'cancelled'; leave(o); news('orders'); }, 12000);
    }
    if (run && waiting.length === n) saying = `${n === 1 ? 'One new order' : `${n} new orders`} came in. To pack ${n === 1 ? 'it' : 'them'} too, say add ${n === 1 ? 'it' : 'them'}.`;
    news('orders'); send();
  };
  const leave = (o, why) => {
    waiting = waiting.filter(i => i !== o.id);
    const at = run?.stops.findIndex(s => s.boxes.some(b => b.id === o.id)) ?? -1;
    if (at < 0) return send();
    const s = run.stops[at]; s.boxes = s.boxes.filter(b => b.id !== o.id);
    saying = why || `Order ${o.no} was cancelled, so don’t send it.`;
    if (!s.boxes.length) { const said = saying; run.stops.splice(at, 1); if (at < run.at) run.at--; else if (at === run.at) { run.at = Math.min(at, run.stops.length - 1); if (!run.stops.length || run.stops[run.at].done) onward(); else read(); saying = `${said} ${saying}`; } }
    send();
  };
  const open = s => s && !s.done && s.labels === 'no', fits = i => run.mode !== 'finished' && open(run.stops[run.at]) && run.stops[run.at].key === order(i)?.key;
  const boxOf = o => ({ id: o.id, no: o.no, name: o.to.name, town: `${o.to.city}, ${o.to.state}`, store: o.store, via: o.via });
  const put = () => {
    const over = run.mode === 'finished', was = run.stops.length; let here = 0;
    for (const o of waiting.map(order)) {
      const to = fits(o.id) ? run.stops[run.at] : run.stops.find(s => open(s) && s.key === o.key);
      if (to) { to.boxes.push(boxOf(o)); if (to === run.stops[run.at]) here++; } else run.stops.push({ key: o.key, boxes: [boxOf(o)], things: o.lines, parcel: o.parcel, carton: withBox(o).carton, labels: 'no', done: false, skipped: false });
    }
    const all = waiting.length; waiting = [];
    if (over) return go(Math.min(was, run.stops.length - 1));
    saying = here ? `Added. This group has ${run.stops[run.at].boxes.length} orders now.${all > here ? ` ${all - here} more later.` : ''}` : `Added. ${all} more later.`;
  };
  // The same words as in the real app: guide.js has them, and says what each one does.
  const words_ = t => t.toLowerCase().replace(/[’']/g, '').replace(/[^a-z0-9 ]/g, ' ').replace(/\s+/g, ' ').trim();
  const plain = t => words_(t).replace(/^((ok|okay|please|computer|and) )+/, '').replace(/( (please|now))+$/, '');
  const quiet = () => { try { return JSON.parse(settings.wordsOff || '[]').map(words_); } catch { return []; } };
  const meant = t => of_(words_(t)) || of_(plain(t)), of_ = w => { if (!w || quiet().includes(w)) return ''; for (const [, l] of GUIDE) for (const [a, , more, does] of l) if (does.endsWith(')') && [a, ...more].some(x => words_(x) === w)) return does; return ''; };
  const cmdOf = t => { const m = meant(t); if (m.startsWith('Do(')) return m.slice(3, -1).toLowerCase(); };
  // The questions, for as far as the made-up shop can answer them. Nothing when it wasn't one.
  const rawOff = () => { try { return JSON.parse(settings.wordsOff || '[]'); } catch { return []; } };
  const change = t => window.CHANGE?.(t, myBoxes().map(b => b.name), rawOff()) || '';
  // How the weight and the box were before the last one that was said, for taking it back.
  let last_ = null, undone = false;
  const noteBox = (s, what) => { last_ = { key: s.key, what, parcel: s.parcel && { ...s.parcel }, box: boxesFor.get(s.key), picked: pickedFor.has(s.key) }; undone = false; };
  const restore = () => {
    const s = run.stops[run.at], b = last_?.key === s.key && last_; undone = true; last_ = null;
    if (!b) return 'There’s no change to take back.';
    b.box ? boxesFor.set(b.key, b.box) : boxesFor.delete(b.key); b.picked ? pickedFor.add(b.key) : pickedFor.delete(b.key);
    weigh(b.key, b.parcel || null); boxed(b.key); news('orders');
    return b.what === 'weight' ? b.parcel ? `Back to ${heavyWords(b.parcel.ounces)}.` : 'Okay, no weight again.' : `Back to the ${boxWords(s.carton)}.`;
  };
  const amount = (n, w) => `${Math.round(n * 100) / 100} ${w}${n === 1 ? '' : 's'}`, heavyWords = oz => [oz >= 16 && amount(Math.floor(oz / 16), 'pound'), oz % 16 && amount(Math.round(oz % 16 * 10) / 10, 'ounce')].filter(Boolean).join(' and ');
  const sideWords = c => [c.long, c.wide, c.high].map(n => Math.round((settings.sizeUnit === 'cm' ? n * 2.54 : n) * 10) / 10).join(' by '), boxWords = c => c.name ? /box|mailer|envelope|bag|tube|carton/i.test(c.name) ? c.name.toLowerCase() : `${c.name.toLowerCase()} box` : `${sideWords(c)} box`;
  const intoBox = (s, b, say_) => {
    noteBox(s, 'box'); if (b) { boxesFor.set(s.key, { long: b.long, wide: b.wide, high: b.high }); pickedFor.add(s.key); } else { boxesFor.delete(s.key); pickedFor.delete(s.key); }
    boxed(s.key); news('orders'); const all = partSizes(order(s.boxes[0].id)), c = s.carton;
    return `The ${say_ ? `${sideWords(c)} box` : boxWords(c)}${say_ === undefined && c.name ? `, ${sideWords(c)}` : ''}.${all && !theyFit(all, c) ? ' The parts may be too big for it.' : ''}`;
  };
  // The next box up or down, by the same rule as in cartons.rs.
  const stepBox = (s, up) => {
    const all = partSizes(order(s.boxes[0].id)), now = sidesOf(s.carton), room = b => vol(sidesOf(b)), can = [...myBoxes(), usualBox()].filter(b => sidesOf(b).join() !== now.join() && (up ? room(b) > vol(now) : room(b) < vol(now))).sort((a, b) => Math.abs(room(a) - vol(now)) - Math.abs(room(b) - vol(now)));
    const b = can.find(b => all ? theyFit(all, b) : up && into(now, sidesOf(b)));
    if (b) return intoBox(s, b);
    if (up) return 'You have no bigger box. You can add one under Your boxes.';
    if (!can.length) return 'You have no smaller box.';
    const n = can.find(c => c.name); return all ? 'It doesn’t fit in a smaller box.' : `I don’t know how big the parts are. ${n ? `If it fits, say use the ${boxWords(n)}.` : 'Say the size of the box.'}`;
  };
  // Prices in here are made up, so they are only ever said.
  const rate = (s, which) => {
    if (!s.parcel) return 'I don’t know what this box weighs. Say, for example, it weighs twelve ounces.';
    const ids = s.boxes.map(b => b.id), v = priced(ids); quoted = ids;
    const c = which === 'Price' ? v.find(c => c.key === best(v, false)) : which === 'Least' ? v[0] : which === 'Soonest' ? v.find(c => c.quickest) : v.find(c => c.carrier === which);
    return c ? `$${(c.total / 100).toFixed(2)}${ids.length > 1 ? ' in all' : ''}, with ${c.service}. ${amount(c.days, 'day')}. Made up, like all prices here.` : 'Nobody has a price for that.';
  };
  const asked = (c, s) => {
    const [k, ...v] = c.split(' '), n = v.map(Number), lines = s.boxes.map(b => order(b.id));
    if (k === 'weight' || k === 'grams') {
      const oz = k === 'grams' ? n[0] / 28.349523125 : n[0];
      if (!(oz > 0)) return 'That can’t be the weight, so I left it.';
      if (oz > 1120) return 'A box can weigh 70 pounds at most, so I left it.';
      noteBox(s, 'weight'); weigh(s.key, { ...(s.parcel || s.carton), ounces: oz }); news('orders');
      return `${k === 'grams' ? n[0] >= 1000 ? amount(n[0] / 1000, 'kilogram') : amount(n[0], 'gram') : heavyWords(oz)}.`;
    }
    if (k === 'size') {
      const b = n.slice(0, 3).map(x => v[3] || settings.sizeUnit === 'cm' ? Math.round(x / 2.54 * 1000) / 1000 : x);
      return b.every(x => x > 0 && x <= 108) ? intoBox(s, { long: b[0], wide: b[1], high: b[2] }, true) : 'A side can’t be zero or longer than 108 inches, so I left it.';
    }
    if (k === 'box') { const name = v.join(' '), b = myBoxes().find(b => b.name === name); return b ? intoBox(s, b, false) : `You have no box called ${name}.`; }
    const each = (what, f) => s.things.length === 1 ? f(s.things[0]) ? `${f(s.things[0])}.` : `There’s no ${what} for this part.` : s.things.map(t => `${t.name}: ${f(t) || `no ${what}`}.`).join(' ');
    const paid = lines.reduce((a, o) => a + (o.shipPaid || 0), 0), due = lines.map(o => o.due).filter(Boolean).sort()[0], days = due && Math.round((new Date(due).setHours(0, 0, 0, 0) - new Date().setHours(0, 0, 0, 0)) / 864e5);
    return { Sides: () => 'Say all three sides, like 14 by 10 by 6.', Bigger: () => stepBox(s, true), Smaller: () => stepBox(s, false), Usual: () => intoBox(s, null), PutBack: restore,
      Price: () => rate(s, k), Least: () => rate(s, k), Soonest: () => rate(s, k), Again: () => { act('print'); return saying; },
      Weight: () => s.parcel ? `${heavyWords(s.parcel.ounces)}${s.boxes.length > 1 ? ' each' : ''}.` : 'I don’t know the weight yet. Say, for example, it weighs twelve ounces.',
      Paid: () => paid ? `$${(paid / 100).toFixed(2)}${lines.length > 1 ? ' in all' : ''}.` : 'Nothing, as far as the store says.',
      Due: () => due ? `${lines.length > 1 ? 'The first one' : 'It'} is ${new Date(due) < Date.now() ? 'late. It was ' : ''}due ${days === 0 ? 'today' : days === 1 ? 'tomorrow' : days === -1 ? 'yesterday' : `on ${new Date(due).toLocaleDateString('en-US', { weekday: 'long', month: 'long', day: 'numeric' })}`}.` : 'The store gave no day for this one.',
      Stock: () => s.things.length === 1 ? `${get(s.things[0].item)?.count ?? 'None'} in stock.` : `${s.things.map(t => `${get(t.item)?.count ?? 0} of the ${t.name}`).join(', and ')}.`,
      Sku: () => each('SKU', t => t.sku), PartNo: () => each('part number', t => t.partNo) }[k]?.() || '';
  };
  const ask = t => {
    if (!run) return '';
    const s = run.mode === 'finished' ? null : run.stops[run.at], c = change(t), m = c || meant(t).slice(4, -1), left = run.stops.filter(x => !x.done), n = left.reduce((a, x) => a + x.boxes.length, 0);
    if (c === 'off' || run.mode === 'paused') return '';
    if (s && c) { const a = asked(c, s); if (a) return a; }
    if (m === 'HowMany') return `${n} ${n === 1 ? 'order' : 'orders'} left, in ${left.length} ${left.length === 1 ? 'group' : 'groups'}.`;
    if (m === 'Help') return 'You can say print labels, next, skip this one, go back, say that again, pause, or how many are left.';
    if (s && /^(whats?|how much|the rate)\b/.test(plain(t))) { const who = /\b(usps|ups|fedex|dhl|post office)\b/.exec(plain(t)); if (who && GUIDE.some(g => g[1].some(r => r[3] === 'Ask(Costs' && [r[0], ...r[2]].some(p => words_(p).replace(/\b(usps|ups|fedex|dhl)\b/, '@') === words_(plain(t)).replace(who[1], '@'))))) return rate(s, who[1] === 'post office' ? 'usps' : who[1]); }
    if (['Cheapest', 'Fastest'].includes(m)) return 'Labels cost nothing in the made-up shop. Just say print labels.';
    const to = /^(?:where (?:is|are)|find|go to|open|show|jump to)(?: the| my)?(?: (?:order|part)(?: number)?)? (.+)$/.exec(plain(t));
    const spot = !m && to && run.stops.findIndex(x => { const k = to[1].replace(/ /g, ''), like = to[1].replace(/s$/, ''); return k.length > 2 && /\d/.test(k) ? x.boxes.some(b => words_(b.no).replace(/ /g, '').endsWith(k)) || x.things.some(i => words_(i.partNo).replace(/ /g, '').endsWith(k)) : x.things.some(i => like.length > 3 && words_(i.name).includes(like)); });
    if (to && !m) { if (spot < 0) return ''; go(spot); return saying; }
    if (!s) return '';
    if (m === 'Where') return s.things.map(i => i.place ? `${i.name}: ${i.place}.` : `I don’t know where the ${i.name} is.`).join(' ');
    if (m === 'Box') return `Use ${s.carton.name ? `the ${s.carton.name.toLowerCase()}, ` : s.carton.why === 'usual' ? 'your usual box, ' : 'the box that is '}${s.carton.long} by ${s.carton.wide} by ${s.carton.high} inches.`;
    if (m === 'Note') {
      const v = noted(run).stops[run.at], many = v.boxes.length > 1, n = hisNotes(v), all = [careful(v), ...ownNotes(v).flatMap(b => [b.note && `Note ${many ? `for order ${b.no}` : 'on the order'}: ${ended(b.note)}`, ...b.told.filter(t => t.note).map(t => `Note${v.things.length > 1 ? ` on the ${small1(v.things[t.at].name)}` : ''}${many ? ` for order ${b.no}` : ''}: ${ended(t.note)}`)]), n ? many ? `${n === 1 ? 'One buyer' : `${n} buyers`} left a message.` : 'The buyer left a message.' : ''].filter(Boolean);
      return all.join(' ') || 'There’s no note on this one.';
    }
    if (m === 'WhatsIn') return `${s.things.map(i => `${i.count} ${i.count > 1 ? plural(i.name) : i.name}`).join(', and ')}.`;
    if (m === 'Who') return s.boxes.length === 1 ? `${s.boxes[0].name}, in ${s.boxes[0].town}.` : `${s.boxes.length} people. The first is ${s.boxes[0].name}, in ${s.boxes[0].town}.`;
    if (m === 'Hold') { for (const b of [...s.boxes]) { order(b.id).status = 'hold'; leave(order(b.id), 'It’s on hold.'); } news('orders'); return saying; }
    return '';
  };
  // The voice. OWN (voice.js) is the device's own. In the setup's demo there is none.
  const own = demo ? null : window.OWN, voice = { on: false, ears: false, talking: false, woe: '', told: '' };
  const speak = () => { voice.told = saying; if (!saying) return listen_(); voice.talking = true; own.say(saying, settings.voice, +settings.speed || 1); };
  const listen_ = () => { voice.talking = false; if (voice.on && voice.ears) own.hear(); };
  const shut = why => { if (own) own.close(); Object.assign(voice, { on: false, ears: false, talking: false, woe: why || '' }); };
  const calls_ = {
    level: l => news('level', l), said: () => { listen_(); send(); }, stuck: why => { shut(why); send(); },
    heard: all => {
      if (!voice.on) return;
      const text = all.find(t => meant(t) || change(t)) || all.find(t => /^(it weighs|where|find|go to)\b/.test(plain(t))) || all[0];
      if (text) hearIt(text);
      if (!voice.talking) listen_();
    },
  };
  // A phone often writes “unpause” down as “and pause”. While it waits, that can only mean one thing.
  const wakes = t => !quiet().includes('unpause') && /^(?:(?:okay|ok|please|just|now) )*(?:un ?paus\w*|(?:un|and|an|on|in|end|the|under|undo|im|i am|a|one)(?: the)? paus\w*)(?: \w+){0,3}$/.test(words_(t));
  const hearIt = text => {
    const c = run?.mode === 'paused' && wakes(text) ? 'continue' : cmdOf(text), a = c ? '' : ask(text);
    heard.unshift({ text, did: c || a ? 'done' : 'nothing' });
    if (a) { saying = a; voice.told = ''; }
    if (c) act(c); else send();
  };
  // The notes, as pack.rs puts them on the list: on each part how to pack it, and on each box what was written for it.
  const noted = r => r && { ...r, stops: r.stops.map(s => ({ ...s, things: s.things.map(({ said, note, ...t }) => ({ ...t, care: get(t.item)?.care || '' })), boxes: s.boxes.map(b => { const o = order(b.id); return o ? { ...b, note: o.note || '', told: o.lines.map(l => ({ at: Math.max(0, s.things.findIndex(t => t.item === l.item)), said: l.said || '', note: l.note || '' })).filter(t => t.said || t.note) } : b; }) })) };
  const ended = t => /[.!?]$/.test(t.trim()) ? t.trim() : `${t.trim()}.`, small1 = t => /^[A-Z][a-z]/.test(t) ? t[0].toLowerCase() + t.slice(1) : t;
  const careful = s => s.things.flatMap(t => [t, ...(t.inside || [])]).filter(t => t.care).map((t, _, l) => `Careful${s.things.length + s.things.flatMap(x => x.inside || []).length > 1 ? ` with the ${small1(t.name)}` : ''}: ${small1(ended(t.care))}`).join(' ');
  const ownNotes = s => s.boxes.filter(b => b.note || b.told?.some(t => t.note)), hisNotes = s => s.boxes.filter(b => { const o = order(b.id); return o && (o.said || o.gift || o.lines.some(l => l.said)); }).length;
  const heed = (s, much) => {
    const c = careful(s), l = ownNotes(s), n = hisNotes(s);
    return [much < 2 ? c || l.length ? 'Note on this one.' : '' : c, much < 2 || !l.length ? '' : s.boxes.length === 1 ? 'This order has a note.' : l.length === 1 ? `The box for order ${l[0].no} has a note.` : `${l.length} of these boxes have a note.`, !n ? '' : s.boxes.length === 1 ? 'The buyer left a message.' : `${n === 1 ? 'One buyer' : `${n} buyers`} left a message.`].filter(Boolean).join(' ');
  };
  const view = () => ({ run: noted(run), fresh: run && { same: waiting.filter(fits).length, others: waiting.filter(i => !fits(i)).length }, saying, heard: heard.slice(0, 5), speaking: voice.talking, listening: voice.on && voice.ears, voice: voice.on, starting: false, thinking: false, trouble: voice.woe, phone: null });
  const send = () => { if (voice.on && run && saying !== voice.told) speak(); tell({ payload: structuredClone(view()) }); };
  const boxed = key => { orders.filter(o => o.key === key).forEach(withBox); const c = orders.find(o => o.key === key)?.carton; run?.stops.filter(s => s.key === key).forEach(s => { s.carton = c; if (s.parcel) Object.assign(s.parcel, { long: c.long, wide: c.wide, high: c.high }); }); };
  const weigh = (key, p) => { orders.filter(o => o.key === key).forEach(o => { o.parcel = p; }); run?.stops.filter(s => s.key === key).forEach(s => { s.parcel = p; }); };
  const read = () => { const s = noted(run).stops[run.at], n = s.boxes.length, more = heed(s, +(settings.words || 3)), much = +(settings.words || 3), what = s.things.map(t => `${t.count} ${t.count > 1 ? plural(t.name) : t.name}`).join(', and '), place = [...new Set(s.things.map(t => t.place).filter(Boolean))].join(' and ');
    if (much < 3) { saying = `${n > 1 ? `${n} boxes, each with ` : ''}${what}.${much > 1 && place ? ` ${place}.` : ''}${more ? ` ${more}` : ''}`; return; }
    saying = `Group ${run.at + 1}. ${n === 1 ? `Order ${s.boxes[0].no}.` : `${n} orders, all the same.`} ${s.things.map(t => `${t.count} ${t.count > 1 ? plural(t.name) : t.name}${t.place ? ` in ${t.place}` : ''}`).join(', and ')}.`;
    if (much > 3) saying += ` ${s.things.map(t => t.partNo && `Part number ${t.partNo}.`).filter(Boolean).join(' ')}${s.parcel ? ` Each box weighs ${s.parcel.ounces} ounces.` : ''}`;
    if (much > 4) saying += ` ${run.stops.filter(x => !x.done).reduce((a, x) => a + x.boxes.length, 0)} orders left, counting this one.`;
    if (more) saying += ` ${more}`;
  };
  const go = n => { last_ = null; undone = false; run.at = n; run.mode = 'going'; run.stops[n].done = run.stops[n].skipped = false; run.stops[n].boxes.forEach(b => { Object.assign(order(b.id), { packed: false, packedAt: '' }); }); read(); };
  const start = ids => {
    waiting = [];
    const g = new Map();
    for (const o of orders.filter(o => o.status === 'ready' && !o.packed && (!ids || ids.includes(o.id))).reverse()) g.set(o.key, [...(g.get(o.key) || []), o]);
    run = { at: 0, mode: 'going', quote: null, stops: [...g].map(([key, l]) => ({ key, boxes: l.map(boxOf), things: l[0].lines, parcel: l[0].parcel, carton: withBox(l[0]).carton, labels: l[0].label.state === 'practice' ? 'practice' : 'no', done: false, skipped: false })).sort((a, b) => a.things[0].place.localeCompare(b.things[0].place) || b.boxes.length - a.boxes.length) };
    { const day = (s, f) => s.boxes.map(b => order(b.id)[f]).filter(Boolean).sort()[0] || '~', paidIn = s => s.boxes.some(b => order(b.id).shipPaid > 0), how = { big: (a, b) => b.boxes.length - a.boxes.length, due: (a, b) => day(a, 'due').localeCompare(day(b, 'due')), old: (a, b) => day(a, 'placed').localeCompare(day(b, 'placed')), paid: (a, b) => paidIn(b) - paidIn(a), sku: (a, b) => a.things[0].sku.localeCompare(b.things[0].sku) }[settings.packOrder]; if (how) run.stops.sort(how); }
    run.stops.length ? read() : (run.mode = 'finished'); send();
  };
  const onward = () => { const o = s => !s.done && !s.skipped, k = [...run.stops.keys()], n = k.slice(run.at + 1).concat(k).find(n => o(run.stops[n])); if (n === undefined) { run.mode = 'finished'; saying = run.stops.some(s => !s.done) ? 'That’s the end of the list.' : 'That was the last one. Everything is packed.'; } else go(n); };
  const second = () => now().slice(0, -2) + String(new Date().getSeconds()).padStart(2, '0');
  const act = c => {
    if (!run) return;
    const s = run.stops[run.at], was = sure; let n; sure = '';
    if (c === 'add' || c === 'later') { if (waiting.length && run.mode !== 'paused') { if (c === 'add') put(); else { waiting = []; saying = 'Okay. They stay under Orders.'; } } return send(); }
    if (run.mode === 'paused') { if (c === 'continue') { run.mode = 'going'; read(); } return send(); }
    if (c === 'pause') { run.mode = 'paused'; saying = 'Paused.'; }
    else if (c === 'repeat') { if (run.mode !== 'finished') read(); voice.told = ''; }
    else if (c === 'buy') saying = 'Labels cost nothing in the made-up shop. Just say print labels.';
    else if (c === 'undo' && run.mode === 'going' && (last_ || undone)) saying = restore();
    else if (c === 'back' || c === 'undo') { const n = run.mode === 'finished' ? Math.max(0, run.stops.findIndex(s => !s.done)) : run.at - 1; if (n < 0) saying = 'This is the first one.'; else { if (run.mode === 'finished') run.stops.forEach(s => { s.skipped = false; }); go(n); } }
    else if (c === 'skip') { s.skipped = true; onward(); }
    else if (c === 'next' && was !== 'next' && ((n = left_(serialRows(s.boxes.map(b => order(b.id))))) || s.labels === 'no')) { sure = 'next'; const what = n === 1 ? 'a serial number is' : `${n} serial numbers are`; saying = s.labels !== 'no' ? `${what[0].toUpperCase()}${what.slice(1)} still missing. To go on without ${n === 1 ? 'it' : 'them'}, say next again.` : n ? `This one has no labels yet, and ${what} missing. To go on anyway, say next again.` : 'This one has no labels yet. To go on without them, say next again.'; }
    else if (c === 'next') { s.done = true; const at = second(); s.boxes.forEach(b => { Object.assign(order(b.id), { packed: true, packedAt: at }); }); onward(); }
    else if (c === 'print' && !s.parcel) saying = 'I don’t know what this box weighs. Type it in first.';
    else if (c === 'print' && settings.autoNext === '1' && !left_(serialRows(s.boxes.map(b => order(b.id))))) { const at = second(); s.labels = 'practice'; s.done = true; s.boxes.forEach(b => { const o = order(b.id); Object.assign(o.label, { state: 'practice', at }); Object.assign(o, { packed: true, packedAt: at }); }); news('pretend-print', s.boxes.map(b => b.id)); onward(); saying = `Printing. ${saying}`; }
    else if (c === 'print') { s.labels = 'practice'; s.boxes.forEach(b => { Object.assign(order(b.id).label, { state: 'practice', at: second() }); }); saying = `Printing ${s.boxes.length} practice ${s.boxes.length === 1 ? 'label' : 'labels'}.`; news('pretend-print', s.boxes.map(b => b.id)); }
    send();
  };

  // Outside the setup's demo the lists of microphones and speakers show no made-up ones.
  const HERE = [{ id: 'here', name: window.Phone?.ownSay ? 'This phone' : 'The one your browser uses', usual: true, own: false, call: false }], mics = () => demo ? MICS : HERE, outs = () => demo ? OUTS : HERE;

  // Made-up videos and pictures, drawn here. None of them is real, and neither are the names of who made them.
  const vidState = {}, drawnPic = (n, w, h, inside) => `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}"><rect width="${w}" height="${h}" fill="${['#dfe3e6', '#e6e2dc', '#dde4de', '#e4dee4'][n % 4]}"/><g fill="none" stroke="#4a5258" stroke-width="5" stroke-linejoin="round" stroke-linecap="round">${inside}</g></svg>`)}`;
  const TOOLS = ['<rect x="110" y="30" width="100" height="120" rx="8"/><path d="M110 70h100M150 50h20"/>', '<path d="M70 130l90-80M150 40a26 26 0 1130 30M60 122l18 18"/><rect x="200" y="70" width="60" height="70" rx="6"/>', '<circle cx="160" cy="90" r="48"/><circle cx="160" cy="90" r="16"/><path d="M160 42v32M160 106v32"/>'];
  const videosOf = id => {
    const i = get(id), s = vidState[id] || {}, name = i.name.toLowerCase(), card = (n, title, channel, secs, no) => ({ vid: `Preview${String(id).padStart(3, '0')}${n}`, url: '#', title, channel, secs, no, pic: drawnPic(n, 320, 180, TOOLS[n]), picked: false });
    const all = i.partNo ? [card(0, `How to replace the ${name}, ${i.partNo}`, 'Made-up Repair Videos', 252, i.partNo), card(1, `Installing a ${name} without special tools`, 'Example Appliance School', 418, ''), card(2, `${i.kind || i.name}: take the old one out and put the new one in`, 'Sample Workshop', 187, '')] : [];
    return { list: [...all.filter(c => s[c.vid] === 'use').map(c => ({ ...c, picked: true })), ...all.filter(c => !s[c.vid])], looked: true, key: true, search: '#' };
  };
  const morePics = i => [['Your listing on eBay', ''], ['For sale on eBay', `New ${i.partNo} ${i.name}`], ['For sale on eBay', `${i.name} for ${i.brand || 'many brands'}, ${i.partNo}`], ['Product list at upcitemdb.com', `${i.brand} ${i.partNo} ${i.name}`]].map(([from, title], n) => ({ from, title, pic: drawnPic(n, 320, 320, `<g transform="translate(0 70)">${TOOLS[n % 3]}</g>`) }));

  let moveKey = false, movedTo = null, moveStop = false;
  const steps = async l => { moveStop = false; for (const [what, at, of] of l) { news('switching', { what, at, of }); await new Promise(r => setTimeout(r, 450)); if (moveStop) throw 'Stopped. Nothing was changed.'; } };
  const moveFound = api => ({
    api, files: api ? [] : [['products.csv', 'products'], ['orders.csv', 'orders'], ['shipments.csv', 'past']],
    products: { all: 1180, known: 68, new: 1112, bare: 6, boxes: 1047, customs: 212 },
    tags: [['Fragile', 0], ['Ask first', 5], ['Freight', 4], ['Back order', 7]].map(([name, color]) => ({ name, color, known: false })),
    places: api ? [{ title: 'Main shop', line: '12 Example St, Boise, ID 83702', main: true, known: false }, { title: 'Garage', line: '40 Sample Rd, Nampa, ID 83651', main: false, known: false }] : [],
    sizes: api ? [['12 × 9 × 6', 212], ['7 × 5 × 5', 118], ['26 × 13 × 7', 31]].map(([name, n]) => ({ name, n, known: false })) : [],
    buyers: { all: api ? 6420 : 0, book: api ? 486 : 0 },
    waiting: { all: 74, here: 68, more: 23, held: 2, gone: 1, away: { ebay: 3 }, lonely: 2, some: [{ no: 'M-1041' }, { no: 'M-1042' }] },
    past: [1840, 7120, 21480], stores: [], unlinked: ['bigcommerce', 'ebay'],
  });
  const calls = {
    start: () => ({ items, orders: orders.map(withBox), settings, version: window.PREVIEW_VERSION, update: null }),
    items: () => { kits(); return items; },
    add: ({ item }) => { keep(); return add({ ...item, place: tidy(item.place), photo: '', sample: false }, 'Added'); },
    save: ({ item }) => {
      const old = get(item.id), place = tidy(item.place);
      if (old.count !== item.count) log(old.id, `Count changed from ${old.count} to ${item.count}`);
      if (old.place !== place) history[old.id][0].what.startsWith('Moved to') ? history[old.id][0].what = `Moved to ${place}` : log(old.id, `Moved to ${place}`);
      for (const f of ['price', 'cost']) if (old[f] !== item[f]) log(old.id, `${f === 'price' ? 'Price' : 'Cost'} changed to ${item[f] ? `$${item[f]}` : 'nothing'}`);
      Object.assign(old, item, { place });
      if (run) send();
      return old;
    },
    raise: ({ id, by }) => { keep(); const i = get(id); log(id, `Count changed from ${i.count} to ${i.count + by}`); i.count += by; },
    fronts: () => ({ list: [], auto: [], woes: [] }), front_ask: () => ({ kinds: [], wants: [] }), front_auto: () => null, front_ready: () => 0, front_put: () => { throw 'This is the preview. Nothing goes on a website from here.'; }, front_forget: () => null, front_open: () => null,
    inbox_now: () => ({ on: true, woe: '', list: [] }), letters_read: () => [], letters_seen: () => null, letters_away: () => null,
    news_now: () => ({ list: [{ id: 1, kind: 'holiday', title: 'New Year’s Day', subject: 'Happy New Year from {shop}', body: 'Hi {first},\n\nHappy New Year! Thank you for buying from us this year.\n\n{shop}', day: '2027-01-01', clock: '10:00', every: 'year', feast: 'newyear', before: 0, after: 0, word: '', live: true, since: '', last: '', woe: '', sent: 0 }, { id: 2, kind: 'reminder', title: 'Reminder: water filter', subject: 'Time for a new one?', body: 'Hi {first},\n\na while ago you bought this from us:\n\n{items}\n\n{shop}', day: '', clock: '10:00', every: '', feast: '', before: 0, after: 180, word: 'water filter', live: true, since: '', last: '2026-12-28', woe: '', sent: 31 }], people: 214, lacks: '', stands: '12 Example St, Boise, ID 83702', feasts: [['newyear', 'New Year’s Day', '2027-01-01'], ['valentine', 'Valentine’s Day', '2027-02-14'], ['easter', 'Easter', '2027-03-28'], ['christmas', 'Christmas', '2027-12-25']], a_day: 300, from: ['shopify'] }), people_now: () => [],
    mail_now: () => ({ address: '', name: '', host: '', port: 0, shipped: false, arrived: false, page: false, woe: '', words: {} }), mail_words: () => ({ subject: '', body: '' }),
    site_kind: () => real('looks at your website'), mail_link: () => real('links your email'), mail_unlink: () => {}, mail_auto: () => {}, mail_page: () => {}, mail_send: () => real('sends the email'), mail_try: () => real('sends a test'),
    programs_now: () => ({ url: '', secret: '', buyer: false, woe: '', sent: 0, ask: '', at: '' }), tell_link: () => real('tells another program'), tell_unlink: () => null, ask_key: () => real('makes a key'),
    // A made-up shop at ShipStation. Three of the orders that wait get a tag and a note, and lose them again.
    switch_now: () => ({ key: moveKey, undo: !!movedTo }), switch_forget: () => { moveKey = false; }, switch_stop: () => { moveStop = true; },
    switch_look: async ({ key }) => {
      if (key === 'wrong') throw 'ShipStation doesn’t take that key and secret. Copy both once more. A key also ends after the 3, 6 or 12 months that were picked for it, and it only works with the Standard plan or higher. Without it, use the files.';
      await steps([['shop', 0, 0], ['products', 500, 1180], ['products', 1180, 1180], ['orders', 74, 74], ['buyers', 500, 6420], ['past', 500, 7120]]);
      moveKey = true; return moveFound(true);
    },
    switch_files: async () => { await steps([['products', 0, 0]]); return moveFound(false); },
    switch_run: async ({ want }) => {
      await steps([...(want.past ? [['sold', 1000, 1840], ['past', 500, 1840], ['wait', 2, 0], ['past', 1840, 1840]] : []), ['saving', 0, 0]]);
      if (movedTo) return { run: 2, at: now(), did: [], left: [{ what: 'products that were here already, with nothing new', n: 1180 }] };
      movedTo = orders.filter(o => o.status === 'ready').slice(0, 3).map(o => ({ id: o.id, tags: o.tags || [], note: o.note }));
      if (want.orders) for (const m of movedTo) { const o = order(m.id); o.tags = [...m.tags, 'Ask first']; o.note ||= 'Call before it ships'; }
      if (want.tags) { const all = JSON.parse(settings.tags || '[]'); settings.tags = JSON.stringify([...all, ...[['Ask first', 5], ['Fragile', 0]].filter(x => !all.some(y => y[0] === x[0]))]); }
      send();
      const r = (n, what, some) => ({ what, n, ...(some ? { some } : {}) });
      return { run: 1, at: now(), did: [...(want.products ? [r(1112, 'new products'), r(68, 'products with blanks filled in'), r(1047, 'weights and box sizes remembered')] : []), ...(want.tags ? [r(4, 'tags')] : []), ...(want.places ? [r(2, 'addresses that you ship from')] : []), ...(want.orders ? [r(23, 'waiting orders with their tags, notes and days')] : []), ...(want.lonely ? [r(2, 'waiting orders that no linked store has')] : []), ...(want.past ? [r(1764, 'past shipments'), r(76, 'orders that have their tracking number now')] : [])],
        left: [...(want.products ? [r(6, 'products without a SKU')] : []), ...(want.past ? [r(31, 'cancelled labels and return labels')] : []), ...(want.lonely ? [] : [r(2, 'waiting orders that no linked store has. Link their store, or ship them at ShipStation', ['M-1041', 'M-1042'])])] };
    },
    switch_undo: async () => { await steps([['saving', 0, 0]]); for (const m of movedTo || []) Object.assign(order(m.id), { tags: m.tags, note: m.note }); movedTo = null; send(); return { run: 1, at: now(), did: [{ what: 'things are as they were before the move', n: 4096 }], left: [] }; },
    room_set: ({ item, place, count }) => { const i = get(item); i.rooms = [...(i.rooms || []).filter(r => r.place !== place), ...(count ? [{ place, count }] : [])]; },
    stock_in: ({ lines, buy }) => {
      keep(); const b = buys.find(b => b.id === buy);
      for (const l of lines) { const i = get(l.item); log(i.id, `${l.count} came in${b?.who ? ` from ${b.who}` : ''}`); i.count += l.count; const w = b?.lines.find(x => x.item === l.item); if (w) w.came += l.count; }
      if (b && b.lines.every(l => l.came >= l.count)) b.done = now();
      return lines.reduce((a, l) => a + l.count, 0);
    },
    stock_counted: ({ lines }) => { keep(); const off = lines.filter(l => get(l.item).count !== l.count); for (const l of off) { const i = get(l.item); log(i.id, `Counted ${l.count}, there should have been ${i.count}`); i.count = l.count; } return off.length; },
    buys_now: () => structuredClone(buys),
    buy_add: ({ who, lines }) => { buys.unshift({ id: buys.length + 1, who, at: now(), done: '', lines: lines.map(l => ({ ...l, came: 0 })) }); return buys.length; },
    buy_end: ({ id }) => { const b = buys.find(b => b.id === id); if (b.lines.some(l => l.came)) b.done = now(); else buys = buys.filter(x => x !== b); },
    kit_set: ({ id, parts }) => { const i = get(id); if (parts.some(p => get(p.item).kit?.length)) throw 'One of these is a kit itself. Add its parts instead.'; keep(); i.kit = parts; if (!parts.length) i.count = 0; kits(); },
    trash: ({ id, away }) => { keep(); get(id).deleted = away ? now() : null; log(id, away ? 'Moved to trash' : 'Put back'); },
    rename_place: ({ from, to }) => { keep(); for (const i of items) if (i.place === from || i.place.startsWith(`${from},`)) { i.place = to + i.place.slice(from.length); log(i.id, `Place renamed to ${i.place}`); } },
    undo: () => { if (!before) throw 'There is nothing to undo.'; [items, history] = before; before = null; },
    history: ({ id }) => history[id],
    set: ({ key, value }) => { settings[key] = value; if (key === 'screens') news('screens', value); },
    preview: ({ labels }) => label(get(labels.ids[0]), labels.size === 'small'),
    print: () => real('prints the labels'),
    save_labels: () => real('saves the labels as a PDF'),
    pick_sheet: () => real('opens your spreadsheet'),
    export: () => real('saves a spreadsheet'),
    ebay: () => real('saves the file for eBay'),
    orders_now: () => orders.map(withBox),
    practice: ({ n }) => practice(n),
    practice_now: () => flow,
    practice_flow: ({ pace }) => {
      clearInterval(timer); flow = { pace: '' };
      if (pace) { practice(1); flow.pace = pace; timer = setInterval(() => { if (orders.filter(o => o.store === 'sample' && o.status === 'ready' && !o.packed).length >= 200) { clearInterval(timer); flow.pace = ''; news('practice'); } else practice(1); }, { slow: 180, normal: 60, busy: 15 }[pace] * 1000); }
      return flow;
    },
    export_rows: () => real('saves a spreadsheet'),
    mockup: ({ on }) => { settings.mockup = on ? '1' : '0'; clearInterval(timer); flow.pace = ''; news('practice'); waiting = []; if (run && !on) run = null; items = items.filter(i => !i.sample); orders = orders.filter(o => o.store !== 'sample'); if (on) samples(); },
    // No photos in the preview, so drawings of the parts stand in for them. The companies' icons come from their own sites,
    // as in the real app. Where they can't be reached, letters stay. The Android app lets exactly these through (Main.java).
    photo: () => null, icon: ({ store }) => ({ shopify: 'https://www.shopify.com/apple-touch-icon.png', ebay: 'https://www.ebay.com/apple-touch-icon.png', walmart: 'https://www.walmart.com/apple-touch-icon.png', amazon: 'https://www.amazon.com/favicon.ico', wix: 'https://www.wix.com/favicon.ico', godaddy: 'https://www.godaddy.com/favicon.ico', woo: 'https://woocommerce.com/favicon.ico', squarespace: 'https://www.squarespace.com/favicon.ico', bigcommerce: 'https://www.bigcommerce.com/favicon.ico' })[store] || null,
    photos_more: ({ id }) => morePics(get(id)), photo_take: () => real('keeps that picture'),
    videos_now: ({ id }) => videosOf(id), video_again: ({ id }) => videosOf(id), video_find: ({ id }) => new Promise(r => setTimeout(() => r(videosOf(id)), 500)), video_add: () => real('checks the link with YouTube'), video_open: () => real('opens the video in your browser'),
    video_set: ({ id, vid, state }) => { const s = vidState[id] ||= {}; for (const k in s) if (s[k] === 'use' && state === 'use') delete s[k]; if (state) s[vid] = state; else delete s[vid]; get(id).video = Object.keys(s).find(k => s[k] === 'use') || ''; return videosOf(id); },
    video_state: () => ({ linked: false, used: 0, most: 90, woe: '' }), video_link: () => real('checks your key with Google'), video_unlink: () => ({ linked: false, used: 0, most: 90, woe: '' }),
    photo_find: () => real('looks for a photo on the web'), photo_pick: () => real('opens a picture of yours'), photo_drop: () => {},
    import_orders: () => real('opens a file of orders'),
    hold_until: ({ ids, day }) => { for (const i of ids) order(i).until = day; send(); }, order_whose: ({ ids, who }) => { for (const i of ids) order(i).whose = who; send(); },
    hold: ({ ids, hold }) => { for (const i of ids) Object.assign(order(i), { status: hold ? 'hold' : 'ready', until: '' }); if (hold) ids.map(order).forEach(o => { waiting = waiting.filter(i => i !== o.id); }); },
    order_why: ({ id, why }) => { order(id).why = why; },
    order_tag: ({ ids, tag, on }) => { for (const i of ids) { const o = order(i); o.tags = [...(o.tags || []).filter(t => t !== tag), ...(on ? [tag] : [])]; } },
    tag_gone: ({ tag }) => { for (const o of orders) o.tags = (o.tags || []).filter(t => t !== tag); },
    // Orders that go in the box of another wait in it until they are taken out again.
    box_join: ({ ids }) => {
      const [first, ...rest] = ids.map(order).sort((a, b) => a.due < b.due ? -1 : 1);
      first.inside = { own: structuredClone({ lines: first.lines, total: first.total, shipPaid: first.shipPaid || 0 }), rest: [...(first.inside?.rest || []), ...rest] };
      first.with = first.inside.rest.map(o => ({ id: o.id, no: o.no, store: o.via || o.store }));
      for (const o of rest) { orders.splice(orders.indexOf(o), 1); first.total += o.total; if ((o.pieceOf || o.id) !== (first.pieceOf || first.id)) first.shipPaid = (first.shipPaid || 0) + (o.shipPaid || 0); for (const l of o.lines) { const x = first.lines.find(y => y.item === l.item && y.name === l.name && y.options === l.options && (y.said || '') === (l.said || '') && (y.note || '') === (l.note || '')); x ? x.count += l.count : first.lines.push({ ...l }); } }
      first.key = keyOf(first.lines); send(); return first.id;
    },
    box_part: ({ id }) => { const o = order(id), { own, rest } = o.inside; Object.assign(o, own, { with: [] }); delete o.inside; o.key = keyOf(o.lines); orders.push(...rest); orders.sort((a, b) => a.placed < b.placed ? 1 : -1); send(); },
    box_split: ({ id, take }) => {
      const o = order(id), whole = o.pieceOf || o.id, n = orders.filter(x => x.pieceOf === whole).length + 2, off = o.lines.map((l, i) => ({ ...l, count: take[i] })).filter(l => l.count), paid = off.reduce((s, l) => s + l.price * l.count, 0);
      const two = { ...structuredClone(o), id: Math.max(...orders.map(x => x.id)) + 1, no: `${order(whole).no}-${n}`, lines: off, total: Math.min(paid, o.total), pieceOf: whole, pieces: false };
      o.lines = o.lines.map((l, i) => ({ ...l, count: l.count - take[i] })).filter(l => l.count); o.total -= two.total; order(whole).pieces = true;
      for (const x of [o, two]) x.key = keyOf(x.lines);
      orders.splice(orders.indexOf(o) + 1, 0, two); send(); return two.id;
    },
    box_unsplit: ({ id }) => {
      const whole = order(id).pieceOf || id, all = orders.filter(x => (x.id === whole || x.pieceOf === whole) && x.status === 'ready'), [stay, ...rest] = all;
      for (const o of rest) { orders.splice(orders.indexOf(o), 1); stay.total += o.total; for (const l of o.lines) { const x = stay.lines.find(y => y.name === l.name && y.options === l.options); x ? x.count += l.count : stay.lines.push(l); } }
      stay.pieces = orders.some(x => x.pieceOf === whole); stay.key = keyOf(stay.lines); send(); return stay.id;
    },
    resend: ({ id, take, why, to }) => {
      const o = order(id), first = o.resend ? order(o.resend.of) : o, n = orders.filter(x => x.resend?.of === first.id).length + 1;
      const x = { ...structuredClone(o), id: Math.max(...orders.map(y => y.id)) + 1, no: `${first.no}-R${n}`, lines: o.lines.map((l, i) => ({ ...l, count: take[i], price: 0 })).filter(l => l.count), total: 0, shipPaid: 0, status: 'ready', packed: false, packedAt: '', shippedAt: '', placed: new Date().toISOString(), due: new Date(Date.now() + 864e5).toISOString(), label: { state: '', file: '', carrier: '', service: '', tracking: '', cost: 0, at: '', told: false }, to: to ? { ...o.to, ...to } : o.to, resend: { of: first.id, no: first.no, why }, track: null, back: null, serials: [], mails: [], note: '', why: '', refunded: false, with: [], pieces: false, pieceOf: 0 };
      x.key = keyOf(x.lines); orders.unshift(x); send(); return x.id;
    },
    came_back: ({ id, shelf, broken, why }) => {
      const o = order(id), was = o.returned || { shelf: [] };
      o.lines.forEach((l, i) => { const n = shelf[i] - (was.shelf[i] || 0), p = n && items.find(x => x.id === l.item); if (p) p.count += n; });
      o.returned = [...shelf, ...broken].some(Boolean) ? { at: o.returned?.at || new Date().toISOString(), shelf, broken } : null; o.why = why; send();
    },
    resend_drop: ({ id }) => { const o = order(id); orders.splice(orders.indexOf(o), 1); send(); return o.resend.of; },
    order_from: ({ ids, place }) => { for (const i of ids) order(i).from = place; }, order_extra: ({ ids, extra }) => { for (const i of ids) order(i).extra = extra; }, label_cancel: () => real('cancels a label'), crew_now: () => ({ all: [], who: 0 }), crew_keep: () => real('keeps a list of your people'), customs_start: () => real('fills in a customs form'), customs_keep: () => {},
    back_price: () => [{ id: 'practice', carrier: 'USPS', service: 'Practice', cents: 0, days: 3 }], back_buy: ({ id }) => { order(id).back = { state: 'practice', carrier: 'USPS', service: 'Practice', tracking: '', cost: 0, at: '' }; }, back_out: ({ id }) => news('pretend-print', [id]),
    price_guess: ({ zip, parcel }) => { if (!/^\d{5}/.test(zip)) throw 'Type the ZIP code it goes to.'; if (!(parcel.ounces > 0)) throw 'Type what it weighs and how big the box is.'; return PRICES.map(([carrier, service, base, oz, days]) => ({ id: service, carrier, service, cents: base + Math.round(oz * parcel.ounces), days })).sort((a, b) => a.cents - b.cents); },
    hand_make: ({ order: h }) => {
      const x = h.id ? order(h.id) : { ...structuredClone(orders[0]), id: Math.max(...orders.map(o => o.id)) + 1, store: 'hand', via: '', ext: '', status: 'ready', label: { state: '', file: '', carrier: '', service: '', tracking: '', cost: 0, at: '', told: false }, tags: [], with: [], serials: [], mails: [], packed: false, due: '', shippedAt: '', packedAt: '', placed: new Date().toISOString(), refunded: false, why: '', track: null, check: null, extra: null, back: null, resend: null, pieceOf: 0, joined: 0, pieces: false, parcel: null };
      Object.assign(x, { no: h.no || (h.id ? x.no : `H${1001 + orders.filter(o => o.store === 'hand').length}`), to: h.to, mail: h.mail, note: h.note, service: '', lines: h.lines.map((l, k) => { const i = items.find(i => i.id === l.item); return { ext: String(k), options: '', image: false, kind: i?.kind || '', partNo: i?.partNo || '', place: i?.place || '', ...l }; }), total: h.lines.reduce((n, l) => n + l.count * l.price, 0) + h.shipping, shipPaid: h.shipping });
      x.key = keyOf(x.lines); if (!h.id) orders.unshift(x);
      if (h.keep) settings.book = JSON.stringify([{ to: h.to, mail: h.mail }, ...JSON.parse(settings.book || '[]')]);
      send(); return x.id;
    },
    hand_drop: ({ id }) => { orders = orders.filter(o => o.id !== id); send(); }, order_to: ({ id, to }) => { order(id).to = to; send(); },
    known_drop: ({ name, zip }) => { settings.book = JSON.stringify(JSON.parse(settings.book || '[]').filter(k => k.to.name !== name || k.to.zip !== zip)); },
    slip_logo: () => real('takes your logo'), slip_logo_there: () => false, slip_look: () => slipPicture(settings),
    block: ({ who }) => { const all = JSON.parse(settings.blocked || '[]'); settings.blocked = JSON.stringify([...all, { ...who, id: all.length + 1 }]); return 0; }, unblock: ({ id }) => { settings.blocked = JSON.stringify(JSON.parse(settings.blocked || '[]').filter(b => b.id !== id)); },
    rule_try: () => [], rules_run: () => real('runs your rules'),
    books_now: () => ({ want: { from: new Date().toISOString().slice(0, 8) + '01', monthly: false, money: 'Undeposited Funds', sales: 'Sales of Product Income', post: false, post_to: 'Shipping', post_from: '', cost: false, cost_to: 'Cost of Goods Sold', cost_from: 'Inventory Asset' }, plan: { entries: 0, orders: 0, sales: 0, fixes: 0, first: '', last: '', no_cost: 0, more: 0, file_at: '', file_orders: 0 } }), books_file: () => real('makes the file for QuickBooks'), books_undo: () => {}, scale_now: () => null, pickup_now: () => ({ good: 0, all: 0, coming: [] }), pickup_ask: () => real('asks USPS to come'), form_waits: () => 0, day_form: () => real('makes the USPS form'),
    pick_print: ({ ids }) => news('pretend-print', ids),
    serial_set: ({ id, item, nos }) => { const o = order(id), l = nos.map(n => n.trim().toUpperCase()).filter(Boolean); if (new Set(l).size < l.length) throw `${l.at(-1)} is there already.`; const x = orders.find(x => x !== o && x.status !== 'cancelled' && !x.refunded && !x.why && x.serials?.some(s => s.item === item && l.includes(s.no))); if (x) throw `That number is already on order ${x.no}.`; o.serials = [...(o.serials || []).filter(s => s.item !== item), ...l.map(no => ({ item, no }))]; },
    order_note: ({ id, note }) => { order(id).note = note; send(); }, line_note: ({ id, n, name, note }) => { const l = order(id).lines[n]; if (l?.name !== name) throw 'The order changed meanwhile. Try again.'; if (note.trim()) l.note = note.trim(); else delete l.note; send(); },
    parcel: ({ key, parcel }) => { last_ = null; const o = orders.find(o => o.key === key); if (o && sidesOf(cartonOf(o)).join() !== sidesOf(parcel).join()) pickedFor.add(key); boxesFor.set(key, parcel); weigh(key, parcel); boxed(key); send(); },
    carton: ({ key, ...b }) => { last_ = null; if (b.long) { boxesFor.set(key, b); pickedFor.add(key); } else { boxesFor.delete(key); pickedFor.delete(key); } boxed(key); send(); return orders.find(o => o.key === key)?.carton || namedBox(b, 'kept'); },
    mark_shipped: ({ ids }) => { for (const i of ids) Object.assign(order(i), { status: 'shipped', shippedAt: second() }); },
    price: ({ ids, fast }) => { quoted = ids; const v = priced(ids), key = best(v, fast), c = v.find(c => c.key === key), kept = kinds.map(k => ({ ...k, boxes: k.boxes.slice(0, 1) }));
      // What it is cheaper than is the price that would have been picked in the first box.
      if (kinds.length === 1 && c.swaps.length) { const k = kept[0], b = k.boxes[0], own = PRICES.map(([w, service, base, oz, days]) => ({ key: service, carrier: w.toLowerCase(), days, total: k.ids.length * (base + Math.round(oz * b.oz) + airOf(b.c)) })).sort((a, b) => a.total - b.total), was = own.find(x => x.key === best(own, fast)); c.swaps[0].saves = was.total - c.total; }
      return quoteOf(ids, v, key); },
    pick_rate: ({ quote, key }) => { if (quote !== shown?.id) throw 'That price is too old. Ask for it again.'; return quoteOf(quoted, shown.choices, key); },
    usps_prices: () => [], carriers_now: () => [{ id: 'usps', name: 'USPS', linked: false, woe: '' }], carrier_link: () => real('connects USPS'), address_decide: ({ id, take }) => { const o = order(id); if (take) Object.assign(o.to, o.check.other); o.check = null; },
    track_now: ({ id }) => { order(id).track.looked = utc(0); }, track_page: () => real('opens the carrier’s own page'), track_number: () => {},
    buy: () => { for (const i of quoted) { const o = order(i); o.label.state = 'practice'; o.boughtBox = shown?.swaps.find(x => x.ids.includes(i))?.to; o.carton = cartonOf(o); } news('pretend-print', quoted); return { bought: quoted.length, why: '' }; },
    reprint: ({ ids }) => news('pretend-print', ids), slips: ({ ids }) => news('pretend-print', ids),
    stores_now: () => [['shopify', 'Shopify'], ['ebay', 'eBay'], ['walmart', 'Walmart'], ['amazon', 'Amazon'], ['etsy', 'Etsy'], ['wix', 'Wix'], ['godaddy', 'GoDaddy'], ['woo', 'WooCommerce'], ['squarespace', 'Squarespace'], ['bigcommerce', 'BigCommerce'], ['magento', 'Magento'], ['site', 'Your website']].map(([id, name]) => ({ id, name, linked: false, login: id === 'woo', woe: '' })),
    stock_now: () => [], stock_look: () => real('asks your store'), stock_send: () => real('changes the counts'), stock_off: () => {}, stock_parts: () => 0,
    store_link: () => real('connects your store'), ebay_begin: () => real('connects your store'), etsy_begin: () => real('connects your store'), login_begin: () => real('connects your store'), login_stop: () => {}, postage_link: () => real('connects your postage'), helper_link: () => real('connects a helper'),
    postage: () => ({ kind: 'test' }), postage_unlink: () => real('disconnects your postage'),
    pack_view: view, pack_end: () => { run = null; waiting = []; shut(); send(); }, pack_start: ({ ids }) => start(ids), pack_do: ({ what }) => act(what), pack_jump: ({ to }) => { go(to); send(); }, pack_scan: ({ what, item }) => { saying = { right: 'Right part.', all: 'That’s everything.', wrong: `Stop. That’s another part${item ? `, ${get(item).name}` : ''}.`, unknown: 'I don’t know that code.', noted: item ? `Noted, for ${order(item).to.name}.` : 'Noted.' }[what]; send(); },
    pack_type: ({ text }) => {
      hearIt(text);
    },
    voices: () => own?.reads ? { ready: true, megabytes: 0, about: own.about, voice: settings.voice || own.voices()[0]?.id || '', groups: [['own', own.voices()], ...['supertonic', 'kokoro', 'file', 'fish', 'eleven', 'cartesia'].map(k => [k, []])].map(([id, voices]) => ({ id, linked: id === 'own', megabytes: 0, voices })), mics: mics(), speakers: outs() } : ({ ready: files, megabytes: files ? 0 : 630, voice: settings.voice || 'supertonic:1', groups: [['supertonic', NAMES.map((name, n) => ({ id: `supertonic:${n}`, name, about: '', who: n < 5 ? 'woman' : 'man' }))], ['kokoro', []], ['file', []], ['fish', []], ['eleven', []], ['cartesia', []]].map(([id, voices]) => ({ id, linked: id === 'supertonic' || id === 'file', megabytes: id === 'kokoro' ? 350 : 0, voices })), mics: mics(), speakers: outs() }),
    voice_fetch: async () => { if (!demo) real('downloads its voices'); for (let n = 0; n <= 60; n++) { news('fetched', [n * 105e5, 63e7]); await new Promise(r => setTimeout(r, 120)); } files = true; },
    sound_now: ({ watch: on }) => { watch = on && demo ? Date.now() + 8000 : 0; return { mics: mics(), speakers: outs() }; },
    mic_find: async () => { if (!demo) real('finds the best microphone'); const t = setInterval(() => { watch = Date.now() + 500; }, 200); await new Promise(r => setTimeout(r, 3500)); clearInterval(t); return { best: MICS[0], why: 'Hears you clearly, with little noise.', blocked: false, all: [{ id: 'm1', name: MICS[0].name, points: 30, why: 'Hears you clearly, with little noise' }, { id: 'm2', name: MICS[1].name, points: 14, why: 'Hears you, with some noise around' }] }; },
    speaker_test: () => calls.voice_try({}), voice_try: ({ voice: v }) => { if (own?.reads) own.say('Two drain pumps, in aisle one.', v || settings.voice, +settings.speed || 1); else if (!demo) real('reads out a sentence'); },
    voice_link: () => real('connects your voices'),
    voice_on: async ({ listen }) => {
      if (!own?.reads) real('listens');
      const why = await own.open(listen && own.hears, calls_);
      Object.assign(voice, { on: true, ears: listen && own.hears && !why, talking: false, woe: why || (listen && !own.hears ? 'This browser can’t listen, so it only reads out loud.' : ''), told: saying });
      if (!run) listen_(); send();
    },
    voice_off: () => { shut(); send(); },
    bench: async ({ on }) => {
      if (!demo) {
        if (!on) { if (benched) { benched = 0; own.close(); } return; }
        if (!own?.hears) real('listens');
        shut(); benched = 1;
        const why = await own.open(true, { level: l => news('level', l), said() {}, stuck: w => { benched = 0; news('bench', { text: '', means: w, did: false, ms: 0, secs: 0 }); }, heard: all => {
          if (!benched) return;
          const x = all.find(t => meant(t)) || all[0], m = x && meant(x);
          if (x) news('bench', { text: x, means: m ? GUIDE.flatMap(g => g[1]).find(g => g[3] === m)[1].replace(/\.$/, '') : 'Nothing', did: !!m, ms: null, secs: 0 });
          own.hear();
        } });
        if (why) { benched = 0; throw why; }
        return own.hear();
      }
      const was = benched; benched = on ? 1 : 0; if (on && !was) { await new Promise(r => setTimeout(r, 900)); setTimeout(() => benched && news('bench', { text: 'Print labels', means: 'Print the labels', did: true, ms: 640, secs: .9 }), 2600); } },
    test_page: () => new Promise(r => setTimeout(r, 700)),
    helper_now: () => null, orders_left: () => ({ orders: 0, stores: [] }), screens_now: () => ({ monitors: [['1', 0, 0, 1920, 1080, true], ['2', 1920, 0, 2560, 1440], ['3', 4480, -300, 1080, 1920]].map(([at, x, y, w, h, here = false]) => ({ at, x, y, w, h, here })), open: [], conf: settings.screens || '[{"id":1,"at":"2","full":true,"shows":["board"]},{"id":2,"at":"3","full":true,"shows":["group","next"]}]' }),
    screen_edit: () => real('opens the panel on that monitor'), screen_open: ({ on }) => { if (on) real('opens a window on that monitor'); return []; }, screens_point: () => real('shows a number on each monitor'), line_photo: () => null, phone_on: () => real('shows a code for your phone'), phone_off: () => {}, phone_now: () => ({ on: false, seen: [], asks: [] }), phone_let: () => {},
    ebay_send: () => { const l = items.filter(i => i.onEbay && !i.deleted); for (const i of l) { i.onEbay = false; log(i.id, 'Sent to eBay as a draft'); } return l.length; },
    printers: () => ['Label printer', 'Office printer'],
    backups: () => [now().slice(0, 10)],
    restore: fill,
    check_update: () => null,
    open_page: ({ page }) => { window.open({ keys: 'https://developer.ebay.com/my/keys', drafts: 'https://www.ebay.com/sh/lst/drafts', upload: 'https://www.ebay.com/sh/reports/uploads', categories: 'https://pages.ebay.com/sellerinformation/news/categorychanges.html' }[page], '_blank', 'noopener'); },
  };
  // Copies go out, as they do from the real one, so the screens can't change the list by accident.
  window.__TAURI__ = { core: { invoke: async (n, a = {}) => structuredClone(await calls[n](structuredClone(a)) ?? null) }, event: { listen: (n, f) => { ears[n] = f; } } };
})();
