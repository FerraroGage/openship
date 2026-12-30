'use strict';
// Scanning with the phone. The camera fills the screen and what was read slides up from the bottom. In the Android app
// the picture comes from Eye.java, behind these pages. In a browser it is a live picture where the browser allows one,
// and otherwise a photo. What a code means is decided here, the same for all three.
S.eye = null;
DRAW.light = '<path d="M13 3L6 13.500h5L10.500 21 18 10.500h-5.500z"/>';
DRAW.keys = '<rect x="3" y="6" width="18" height="12" rx="2"/><path d="M7 10h.01M10.500 10h.01M14 10h.01M17 10h.01M8 14h8"/>';
const LIVE = () => !window.Phone && window.isSecureContext && !!navigator.mediaDevices?.getUserMedia;
const canEye = () => !!window.Phone?.eyeOn || matchMedia('(pointer:coarse)').matches || !!S.far;
const EYES = [['look', 'Look up', 'Point at the bar code on a part, a serial number or a shipping label.'], ['in', 'Delivery', 'Show it each part that came. Each one counts as one more.'], ['count', 'Count', 'Show it each part on the shelf. Each one counts as one more.'], ['pack', 'Pack', 'Show it each part before it goes in the box.'], ['pc', 'PC', 'Point the camera at the square code on the PC.']];
const eyeModes = () => S.eye?.mode === 'pc' ? [] : EYES.filter(m => m[0] !== 'pc' && (m[0] !== 'pack' || S.pack?.run && S.pack.run.mode !== 'finished' && S.pack.run.stops[S.pack.run.at]));
// The button that opens it. An app from before 0.16 has a camera page of its own.
const eyes = (mode = '') => window.Phone && !window.Phone.eyeOn ? window.Phone.code ? `<button class="btn" data-eyesold>${icon('scan')}Camera</button>` : '' : canEye() ? `<button class="btn" data-eyes="${mode}" aria-label="Scan with the camera">${icon('scan')}<span>Scan</span></button>` : '';
// While packing it stands at the top instead, where it covers no command.
const eyeBtn = () => canEye() && SMALL.matches ? `<button class="btn eyebtn" data-eyes="" aria-label="Scan">${icon('scan')}</button>` : '';
const eyeFab = () => canEye() && SMALL.matches && !eyes().includes('eyesold') ? `<button class="fab" data-eyes="" aria-label="Scan">${icon('scan')}</button>` : '';

const digitsOf = s => String(s).replace(/\D/g, '');
// A bar code on a shipping label holds more than the tracking number, so the end of it counts.
const labelOrder = code => { const c = squash(code), d = digitsOf(code); return S.orders.find(o => { const t = squash(o.label.tracking || ''); return t.length > 9 && (c === t || c.endsWith(t) || digitsOf(t).length > 11 && d.endsWith(digitsOf(t))); }) || S.orders.find(o => squash(o.no) === c && c.length > 3); };
const orderCard = (o, why) => ({ good: true, pic: `<span class="pic">${logo(shopOf(o), true)}</span>`, title: `Order ${o.no}`, sub: `${why}${o.to.name}, ${STATE[o.status][0].toLowerCase()}`, order: o.id });
const partCard = (i, more) => ({ good: true, item: i.id, ...more });
async function eyeTakes(code) {
  const e = S.eye; if (!e || e.busy) return;
  if (e.mode === 'pc') { if (/#m=/.test(code)) { window.Phone?.buzz?.(true); eyeStop(); return moveTo(code); } e.last = { title: 'That is another code', sub: 'On the PC, press Pack, then Phone.' }; return drawEye(true); }
  e.busy = true;
  try {
    const i = exactly(code); let r;
    if (e.mode === 'pack') {
      const s = S.pack.run.stops[S.pack.run.at], had = left_(serialRows(boxOrders(s))); await scan(code);
      const now = scanOf(s), noted = left_(serialRows(boxOrders(s))) < had, all = toScan(s), k = s.things.findIndex((t, k) => isRight(s, k));
      r = noted ? { good: true, title: 'Number noted', sub: code } : now.bad ? { title: now.stop >= 0 ? 'Not for this box' : i ? 'Wrong part' : 'Not known here', sub: now.bad } : i ? partCard(i, { said: now.right.size === all.length ? 'That’s everything for this box' : 'Right part' }) : { good: true, title: s.things[Math.max(0, k)].name, sub: now.right.size === all.length ? 'That’s everything for this box' : 'Right part' };
      beep(r.good);
    } else if (e.mode === 'look') {
      const o = i ? null : serialOrder(code), l = i || o ? null : labelOrder(code);
      r = i ? partCard(i) : o ? orderCard(o, 'Went to ') : l ? orderCard(l, 'For ') : null; beep(!!r);
    } else { shelfScan(code); const f = find(SHELF.found); r = !SHELF.lost && f ? partCard(f, { counted: true }) : isKit(i) ? { title: i.name, sub: 'This is a kit. Scan the parts in it.' } : null; }
    e.last = r || { title: 'Not known here', sub: `No part has the code ${code}.`, code };
    e.last.at = Date.now();
    if (r?.item && !e.strip.includes(r.item)) e.strip = [r.item, ...e.strip].slice(0, 8);
    window.Phone?.buzz?.(!!r?.good);
  } finally { e.busy = false; }
  drawEye(true);
}
const eyeCard = e => {
  const r = e.last, i = r?.item && find(r.item), m = EYES.find(m => m[0] === e.mode);
  if (e.typing) return `<form id="eyeform" class="eyetype"><input id="eyeq" placeholder="Bar code, part number or serial number" aria-label="Type the number" autocomplete="off" autocapitalize="characters" spellcheck="false" enterkeyhint="search"><button class="btn go">Find</button></form>`;
  if (!r) return `<p class="eyehint">${e.why ? esc(e.why) : e.how === 'photo' ? 'Take a photo of the bar code, close and straight.' : m[2]}</p>`;
  if (!i) return `<div class="eyecard${r.good ? '' : ' no'}">${r.pic || `<span class="pic mark">${icon(r.good ? 'check' : 'close')}</span>`}<div><b>${esc(r.title)}</b><small>${esc(r.sub)}</small></div></div>${r.order ? `<div class="acts"><button class="btn go" data-eyeorder="${r.order}">Open the order</button></div>` : r.code && e.mode !== 'pack' ? `<div class="acts"><button class="btn go" data-eyeis="${esc(r.code)}">Pick its part</button><button class="btn" data-eyenew="${esc(r.code)}">Add as new</button></div>` : ''}`;
  const n = r.counted ? countNow(i.id) : i.count;
  return `<div class="eyecard">${photoOf(i)}<div><b>${esc(i.name)}</b><small class="text">${esc(i.partNo || i.no)}</small><small>${r.said ? `<span class="good">${esc(r.said)}</span>` : esc(i.place || 'No place yet')}</small>${e.mode === 'pack' ? careBar(i.care) : ''}</div>${e.mode === 'pack' ? `<span class="yes">${icon('check')}</span>` : `<div class="big"><strong>${n.toLocaleString()}</strong><small>${r.counted ? e.mode === 'in' ? 'came' : `of ${i.count.toLocaleString()}` : 'in stock'}</small></div>`}</div>
    ${e.mode === 'pack' || isKit(i) ? '' : `<div class="eyeacts"><button class="btn" data-eyeby="-1" aria-label="One less"${n ? '' : ' disabled'}>−</button><button class="btn" data-eyeby="1" aria-label="One more">+</button>${r.counted ? '' : `<button class="btn go" data-eyepart="${i.id}">Open</button>`}</div>`}`;
};
function drawEye(hit) {
  const e = S.eye; let b = $('#eye');
  if (!e) { b?.remove(); return document.body.classList.remove('seeing', 'thru'); }
  if (!b) { b = Object.assign(document.createElement('div'), { id: 'eye' }); b.setAttribute('role', 'dialog'); b.setAttribute('aria-label', 'Scan'); document.body.append(b); b.innerHTML = '<div class="film"></div><div class="aim"><i></i><i></i><i></i><i></i></div><div class="eyetop"></div><div class="eyelow"></div>'; }
  document.body.classList.add('seeing'); document.body.classList.toggle('thru', e.how === 'app');
  const at = document.activeElement?.id, typed = $('#eyeq')?.value, all = e.mode === 'in' ? sum(SHELF.came.map(l => l.count)) : e.mode === 'count' ? Object.keys(SHELF.got).length : 0;
  b.querySelector('.eyetop').innerHTML = `<div class="eyebar"><button class="round" data-eyeshut aria-label="Close">${icon('close')}</button><span class="grow"></span>${e.zooms ? `<button class="round" data-eyezoom aria-pressed="${e.zoom > 1}">${e.zoom > 1 ? '2×' : '1×'}</button>` : ''}${e.lamp ? `<button class="round" data-eyelight aria-pressed="${!!e.lit}" aria-label="Light">${icon('light')}</button>` : ''}</div><div class="eyemodes" role="group" aria-label="What to do">${eyeModes().map(([k, t]) => `<button data-eyemode="${k}" aria-pressed="${k === e.mode}">${t}</button>`).join('')}</div>`;
  b.querySelector('.eyelow').innerHTML = `${eyeCard(e)}${['in', 'count'].includes(e.mode) && e.strip.length > 1 ? `<div class="eyestrip">${e.strip.map(find).filter(Boolean).map(i => `<button data-eyeagain="${i.id}" aria-label="${esc(i.name)}, ${countNow(i.id)}">${photoOf(i)}<b>${countNow(i.id)}</b></button>`).join('')}</div>` : ''}
    <div class="eyeend"><button class="btn" data-eyetype>${icon('keys')}<span>${e.typing ? 'Use the camera' : 'Type it'}</span></button>${e.how === 'photo' && !e.typing ? `<label class="btn go" for="eyepic">${icon('scan')}${e.photo ? 'Next photo' : 'Take a photo'}</label><input id="eyepic" type="file" accept="image/*" capture="environment" class="gone">` : `<button class="btn${e.typing || e.last && (!e.last.item || !e.last.counted) && e.mode !== 'pack' ? '' : ' go'}" data-eyeshut>${all ? `Done, ${e.mode === 'in' ? many(all, 'part') : `${all} counted`}` : 'Done'}</button>`}</div>`;
  const film = b.querySelector('.film'); if (e.how === 'photo') film.style.backgroundImage = e.photo ? `url(${e.photo})` : ''; b.classList.toggle('still', e.how === 'photo');
  if (at === 'eyeq' && $('#eyeq')) { $('#eyeq').value = typed; $('#eyeq').focus(); }
  if (hit) { const a = b.querySelector('.aim'); a.className = 'aim'; void a.offsetWidth; a.classList.add(e.last?.good ? 'hit' : 'miss'); }
}
// The live picture of a browser. It reads the strip inside the frame, several times a second.
const film = {
  async start(e) {
    const s = await navigator.mediaDevices.getUserMedia({ audio: false, video: { facingMode: 'environment', width: { ideal: 1280 }, height: { ideal: 960 } } });
    if (S.eye !== e) return s.getTracks().forEach(t => t.stop());
    this.on = s; const v = this.v = Object.assign(document.createElement('video'), { playsInline: true, muted: true, srcObject: s }); $('#eye .film').replaceChildren(v); await v.play();
    e.lamp = !!s.getVideoTracks()[0].getCapabilities?.().torch; drawEye();
    const c = document.createElement('canvas'), x = c.getContext('2d', { willReadFrequently: true });
    let last = '', seen = 0;
    const look = () => {
      if (S.eye !== e || this.on !== s) return;
      if (v.videoWidth && !e.busy && !e.typing) {
        const w = v.videoWidth, h = v.videoHeight, k = Math.min(1, 1100 / w), top = h * .3, high = h * .4; c.width = w * k; c.height = high * k; x.drawImage(v, 0, top, w, high, 0, 0, c.width, c.height);
        const d = x.getImageData(0, 0, c.width, c.height).data, g = new Uint8Array(c.width * c.height); for (let i = 0; i < g.length; i++) g[i] = (d[i * 4] * 3 + d[i * 4 + 1] * 6 + d[i * 4 + 2]) / 10;
        const code = BARS.read(g, c.width, c.height), now = Date.now();
        // One look at a part counts once: the code has to leave the picture before it counts again.
        if (code) { const again_ = code === last && now - seen < 1100; last = code; seen = now; if (!again_) eyeTakes(code).catch(e => say(String(e))); }
      }
      setTimeout(look, 140);
    };
    look();
  },
  stop() { this.on?.getTracks().forEach(t => t.stop()); this.on = this.v = null; },
};
const eyeStart = async e => {
  if (e.how === 'app') return window.Phone.eyeOn();
  if (e.how === 'live') try { await film.start(e); } catch { if (S.eye === e) { e.how = 'photo'; drawEye(); } }
};
const eyeStop = () => { film.stop(); if (S.eye?.photo) URL.revokeObjectURL(S.eye.photo); window.Phone?.eyeOff?.(); S.eye = null; drawEye(); };
// The app tells here how the camera is doing, and then gives each code to phoneCode in bars.js.
window.phoneEye = s => { const e = S.eye; if (!e) return; Object.assign(e, { lamp: !!s.lamp, zooms: !!s.zooms, why: s.why || '' }); if (s.why) e.how = 'app'; drawEye(); };
Object.assign(A, {
  eyesold: () => window.Phone.code(),
  async eyes(mode) {
    const m = mode || (S.view === 'arrive' ? 'in' : S.view === 'count' ? 'count' : S.view === 'pack' && eyeModes().some(x => x[0] === 'pack') ? 'pack' : 'look');
    document.activeElement?.blur();
    S.eye = { mode: m, how: window.Phone?.eyeOn ? 'app' : LIVE() ? 'live' : 'photo', last: null, strip: [], zoom: 1, back: S.view }; drawEye(); keepBack(); await eyeStart(S.eye);
  },
  eyeshut() { const m = S.eye.mode; eyeStop(); if (m === 'in' && SHELF.came.length && S.view !== 'arrive') S.view = 'arrive'; if (m === 'count' && Object.keys(SHELF.got).length && S.view !== 'count') S.view = 'count'; draw(); },
  eyemode(k) { const e = S.eye; Object.assign(e, { mode: k, last: null, strip: k === 'in' ? SHELF.came.map(l => l.item) : k === 'count' ? Object.keys(SHELF.got).map(Number) : [] }); if (k === 'in') S.view = 'arrive'; else if (k === 'count') S.view = 'count'; else S.view = e.back; draw(); entered(S.view); },
  eyetype() { S.eye.typing = !S.eye.typing; drawEye(); $('#eyeq')?.focus(); },
  eyelight() { const e = S.eye; e.lit = !e.lit; if (e.how === 'app') window.Phone.eyeLight(e.lit); else film.on?.getVideoTracks()[0].applyConstraints({ advanced: [{ torch: e.lit }] }).catch(() => {}); drawEye(); },
  eyezoom() { const e = S.eye; e.zoom = e.zoom > 1 ? 1 : 2; window.Phone?.eyeZoom?.(e.zoom); drawEye(); },
  async eyeby(by) { const e = S.eye, id = e.last.item; if (e.last.counted) { setCount(id, Math.max(0, countNow(id) + +by)); draw(); } else { await call('raise', { id, by: +by }); await reload(); draw(); } drawEye(); },
  eyeagain(id) { S.eye.last = partCard(find(+id), { counted: true }); drawEye(); },
  eyepart(id) { eyeStop(); S.view = 'items'; open(+id); },
  eyeorder(id) { eyeStop(); A.open(id); },
  eyeis(code) { const count = S.eye.mode === 'count'; eyeStop(); S.view = count ? 'count' : 'arrive'; Object.assign(SHELF, { lost: code, found: '', q: '' }); draw(); $('#lostq')?.focus(); },
  eyenew(code) { const count = S.eye.mode === 'count'; eyeStop(); S.view = count ? 'count' : 'arrive'; SHELF.lost = code; A.lostnew(); },
});
document.addEventListener('submit', guard(async e => { if (e.target.id !== 'eyeform') return; e.preventDefault(); const v = $('#eyeq').value.trim(); if (v) { S.eye.typing = false; await eyeTakes(v); } }));
document.addEventListener('change', guard(async e => {
  if (e.target.id !== 'eyepic' || !e.target.files[0]) return;
  const x = S.eye, file = e.target.files[0]; if (x.photo) URL.revokeObjectURL(x.photo); x.photo = URL.createObjectURL(file); Object.assign(x, { last: null, why: 'Reading it…' }); drawEye();
  const code = await BARS.photo(file); if (S.eye !== x) return; x.why = '';
  if (code) await eyeTakes(code); else { x.last = { title: 'No bar code in that photo', sub: 'Hold the phone closer and straight, or type the number.' }; drawEye(true); }
}));
// The phone's own Back closes the camera first, and leaving the page turns it off.
stepBack = (plain => () => S.eye ? (A.eyeshut(), true) : plain())(stepBack);
document.addEventListener('visibilitychange', () => { const e = S.eye; if (!e || e.how === 'photo') return; if (document.hidden) film.stop(); else eyeStart(e); });
draw = (plain => () => { plain(); $('.fab')?.remove(); if (['home', 'orders', 'items', 'pack', 'part'].includes(S.view) && !S.dialog && !$('.eyebtn') && !opened_() && !picking()) document.body.insertAdjacentHTML('beforeend', eyeFab()); if (S.eye) drawEye(); })(draw);
