'use strict';
// Small pieces that every screen uses.
const DRAW = {
  home: '<path d="M4 11l8-7 8 7v9h-5.5v-5.5h-5V20H4z"/>',
  pics: '<rect x="4" y="4" width="7" height="7" rx="1.5"/><rect x="4" y="13.500" width="7" height="7" rx="1.500"/><path d="M14.500 6h5.500M14.500 9.500h3.500M14.500 15.500h5.500M14.500 19h3.500"/>', plain: '<path d="M4 7h16M4 12h16M4 17h16"/>', detail: '<path d="M4 5h16M4 9h9M4 15h16M4 19h9"/>', filter: '<path d="M4 7h16M7 12h10M10 17h4"/>',
  sync: '<path d="M19 12a7 7 0 01-12.500 4.300M5 12a7 7 0 0112.500-4.300M17.500 3.800v4h-4M6.500 20.200v-4h4"/>',
  list: '<path d="M8 6h12M8 12h12M8 18h12M4 6h.01M4 12h.01M4 18h.01"/>',
  box: '<path d="M4 8l8-4 8 4v8l-8 4-8-4z"/><path d="M4 8l8 4 8-4M12 12v8"/>',
  tag: '<path d="M4 4h8l8 8-8 8-8-8z"/><path d="M8.5 8.5h.01"/>',
  chart: '<path d="M4 20h16M7 16v-5M12 16V5M17 16V9"/>',
  link: '<path d="M10 14a4 4 0 005.7 0l3-3A4 4 0 0013 5.3l-1 1M14 10a4 4 0 00-5.7 0l-3 3A4 4 0 0011 18.7l1-1"/>',
  looks: '<rect x="3.5" y="4" width="7" height="16" rx="1.5"/><rect x="14" y="4" width="6.5" height="6.5" rx="1.5"/><rect x="14" y="14" width="6.5" height="6" rx="1.5"/>',
  gear: '<path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="17" r="2"/>',
  mail: '<rect x="3" y="5.5" width="18" height="13" rx="2"/><path d="m3.6 7 8.4 6.2L20.4 7"/>',
  truck: '<path d="M3 6h11v10H3zM14 9h4l3 3.5V16h-7"/><circle cx="7.5" cy="17" r="2"/><circle cx="17" cy="17" r="2"/>',
  check: '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
  user: '<circle cx="12" cy="8" r="3.8"/><path d="M4.8 19.6c.9-3.4 3.8-5.2 7.2-5.2s6.3 1.8 7.2 5.2"/>',
  back: '<path d="M9 5L4 10l5 5"/><path d="M4 10h10a5 5 0 010 10h-3"/>',
  hold: '<path d="M9 6v12M15 6v12"/>',
  dots: '<circle cx="5" cy="12" r="1.6" fill="currentColor"/><circle cx="12" cy="12" r="1.6" fill="currentColor"/><circle cx="19" cy="12" r="1.6" fill="currentColor"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  info: '<circle cx="12" cy="12" r="8.5"/><path d="M12 11.3v4.7M12 7.9h.01"/>',
  close: '<path d="M6 6l12 12M18 6L6 18"/>',
  mic: '<rect x="9" y="3.5" width="6" height="11" rx="3"/><path d="M5.5 11.5a6.5 6.5 0 0013 0M12 18v2.5"/>',
  phone: '<rect x="7" y="3" width="10" height="18" rx="2.5"/><path d="M11 18h2"/>',
  screen: '<rect x="3.5" y="5" width="17" height="11" rx="2"/><path d="M9 20h6M12 16v4"/>',
  file: '<path d="M6 3.5h8l4 4v13H6z"/><path d="M14 3.5v4h4M9 12h6M9 16h6"/>',
  up: '<path d="M12 19V5M6 11l6-6 6 6"/>',
  next: '<path d="M5 12h14M13 6l6 6-6 6"/>',
  fold: '<path d="M6 9l6 6 6-6"/>',
  columns: '<rect x="4" y="5" width="16" height="14" rx="1.5"/><path d="M9.300 5v14M14.700 5v14"/>',
  down: '<path d="M12 5v14M6 13l6 6 6-6"/>',
  label: '<path d="M6 4h12v16H6zM9 8h6M9 11h6M9 15v2M11 15v2M13 15v2M15 15v2"/>',
};
const icon = n => `<svg class="i" viewBox="0 0 24 24" aria-hidden="true">${DRAW[n]}</svg>`;
// A round “i” that keeps an explanation until somebody wants it. What to do next, what went wrong, prices and limits stay in sight.
const tip = text => `<button data-tipof="${esc(text)}" type="button" class="tipb" aria-label="What is this?">${icon('info')}</button>`;
// A heading with one behind it.
const headed = (title, why, tag = 'h3') => `<div class="headed"><${tag}>${title}</${tag}>${why ? tip(why) : ''}</div>`;
const STORE = { shopify: 'Shopify', ebay: 'eBay', walmart: 'Walmart', amazon: 'Amazon', etsy: 'Etsy', wix: 'Wix', godaddy: 'GoDaddy', woo: 'WooCommerce', squarespace: 'Squarespace', bigcommerce: 'BigCommerce', magento: 'Magento', site: 'Your website', sample: 'Sample', file: 'From a file', hand: 'Made here', past: 'ShipStation' };
// Where an order really came from. Sample orders pretend to be from one of the stores.
const shopOf = o => o.via || o.store;

// Pictures: a company's icon, and photos of parts. Each is asked for once, when it is first on the screen, and never
// waited for. An element with data-pic="icon:ebay" or data-pic="photo:12:stamp" fills itself in when its picture is here.
const PICS = new Map();
const showPic = el => { const url = PICS.get(el.dataset.pic); if (!url || el.classList.contains('has')) return; const i = new Image(); i.alt = ''; i.draggable = false; i.referrerPolicy = 'no-referrer'; i.onload = () => { el.replaceChildren(i); el.classList.add('has'); }; i.src = url; };
const askPic = key => {
  if (PICS.has(key)) return;
  PICS.set(key, null);
  const [kind, id] = key.split(':'), [ord, n] = id.split('.');
  // Not in line with the other calls, since some of these come from the internet.
  invoke(kind, kind === 'icon' ? { store: id } : kind === 'line_photo' ? { id: +ord, n: +n } : { id: +id }).then(url => { PICS.set(key, url); if (url) document.querySelectorAll(`[data-pic="${key}"]`).forEach(showPic); }, () => {});
  // A few hundred photos is plenty to keep in memory.
  if (PICS.size > 400) PICS.delete([...PICS.keys()].find(k => !k.startsWith('icon')));
};
const nearPic = new IntersectionObserver(l => l.forEach(e => { if (e.isIntersecting) { nearPic.unobserve(e.target); askPic(e.target.dataset.pic); showPic(e.target); } }), { rootMargin: '200px' });
const lookPic = el => { if (!el.dataset.pic) return; if (PICS.get(el.dataset.pic)) showPic(el); else nearPic.observe(el); };
new MutationObserver(l => { for (const m of l) for (const n of m.addedNodes) if (n.nodeType === 1) { lookPic(n); n.querySelectorAll('[data-pic]').forEach(lookPic); } }).observe(document.body, { childList: true, subtree: true });

// The company's own icon. Until it is here, or when there is none, two letters in the company's color. Shippo
// and Shopify start the same, so Shippo gets a label.
const logo = (id, big) => { const name = { shippo: 'Shippo', usps: 'USPS' }[id] || STORE[id] || id, own = !['sample', 'file', 'site', 'hand', 'past'].includes(id); return `<span class="logo${big ? ' l' : ''}" style="--c:var(--${id}t,var(--dim))" role="img" aria-label="${esc(name)}" title="${esc(name)}"${own ? ` data-pic="icon:${esc(id)}"` : ''}>${own ? (id === 'shippo' ? icon('label') : esc(name.slice(0, 2))) : icon({ file: 'file', site: 'link', hand: 'user', past: 'truck' }[id] || 'box')}</span>`; };
// The photo of a part, or a plain drawing of that kind of part. `size` is '', 'm' or 'l'. In lists use listPhoto, which
// is empty when pictures in lists are switched off.
const photoOf = (i, size = '') => `<span class="pic ${size}"${i?.id ? ` data-item="${i.id}"` : ''}${i?.photo && i.photo !== 'none' ? ` data-pic="photo:${i.id}:${esc(i.photo)}"` : ''} aria-hidden="true">${partArt(i)}</span>`;
// The picture of one thing on an order. When the list of products has none, the store's own picture of it.
const linePhoto = (o, k, size = '') => { const l = o.lines[k], i = find(l.item); return i && (i.photo && i.photo !== 'none' || !l.image) ? photoOf(i, size) : `<span class="pic ${size}"${i ? ` data-item="${i.id}"` : ''} data-pic="line_photo:${o.id}.${k}" aria-hidden="true">${partArt(i || l)}</span>`; };
const listPhoto = (i, size) => pref('showImages') === '1' ? photoOf(i, size) : '';
// A photo was found, changed or taken away: put the new one in place without drawing the page again.
async function newPhoto(id) {
  const i = find(id), now = (await call('items')).find(x => x.id === id);
  if (!i || !now || i.photo === now.photo) return;
  i.photo = now.photo;
  for (const el of document.querySelectorAll(`.pic[data-item="${id}"]`)) { const t = document.createElement('template'); t.innerHTML = photoOf(i, el.className.replace(/pic|has/g, '').trim()); el.replaceWith(t.content); }
}

// Weights are kept in ounces and sizes in inches. These only change what is shown and typed.
const GRAMS = 28.349523125, inGrams = () => pref('weightUnit') === 'g', inCm = () => pref('sizeUnit') === 'cm';
const round = (n, d = 1) => +(+n).toFixed(d);
const weightShown = oz => !(oz > 0) ? '' : inGrams() ? (oz * GRAMS >= 1000 ? `${round(oz * GRAMS / 1000, 2)} kg` : `${Math.round(oz * GRAMS)} g`) : oz < 16 ? `${round(oz)} oz` : `${Math.floor(round(oz) / 16)} lb${round(round(oz) % 16) ? ` ${round(round(oz) % 16)} oz` : ''}`;
const weightBox = oz => oz > 0 ? inGrams() ? Math.round(oz * GRAMS) : round(oz, 2) : '';
const weightTyped = v => { const n = parseFloat(String(v).replace(',', '.')) || 0; return inGrams() ? round(n / GRAMS, 3) : n; };
const sizeBox = inches => inCm() ? round(inches * 2.54) : inches;
// The three sides of a part, kept in inches like 10 x 4 x 3.
const sidesBox = t => (String(t || '').match(/[\d.]+/g) || []).map(n => sizeBox(+n)).join(' x ');
const sidesTyped = v => { const n = String(v).replace(/,(?=\d)/g, '.').match(/\d+(?:\.\d+)?/g) || []; return n.slice(0, 3).map(x => +sizeTyped(x)).join(' x '); };
const sizeTyped = v => { const n = parseFloat(String(v).replace(',', '.')) || 0; return inCm() ? round(n / 2.54, 3) : n; };
// Goes into every toLocaleString that shows a time of day.
const hours = () => pref('clock') ? { hour12: pref('clock') === '12' } : {};
const cents = v => Math.round((parseFloat(String(v ?? '').replace(/[$,\s]/g, '')) || 0) * 100);

const STATE = { ready: ['To ship', 'box', 'ship'], hold: ['On hold', 'hold', 'sale'], shipped: ['Shipped', 'truck', 'done'], cancelled: ['Cancelled', 'back', 'back'] };
const tile = k => `<span class="tile ${STATE[k][2]}">${icon(STATE[k][1])}</span>`;
const money = c => (c < 0 ? '-' : '') + '$' + wayOf(Intl.NumberFormat, { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(Math.abs(c) / 100);
const whole = c => '$' + count(Math.round(c / 100));
const sum = a => a.reduce((x, y) => x + y, 0);
const pct = (a, b) => b ? Math.round(a / b * 100) : 0;
const day = d => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
const nice = d => dateText(d, { month: 'short', day: 'numeric' });
// "2 hours", "3 days"
const age = t => {
  const h = (Date.now() - new Date(t)) / 36e5;
  return !(h >= 0) ? '' : h < 1 ? 'just now' : h < 24 ? many(Math.floor(h), 'hour') : many(Math.floor(h / 24), 'day');
};

// The bubble that tip() opens: by a press, by staying on it with the mouse, or with Enter. There is one for the whole app.
{
  const box = Object.assign(document.createElement('div'), { id: 'why' });
  box.setAttribute('role', 'tooltip'); box.setAttribute('aria-live', 'polite');
  document.body.append(box);
  let at = null, pressed = false, soon = 0, place = null;
  const shut = () => {
    clearTimeout(soon); if (!at) return;
    at.removeAttribute('aria-describedby'); at = null; pressed = false; box.classList.remove('on'); box.textContent = '';
  };
  const put = () => {
    const b = at.getBoundingClientRect(), w = box.offsetWidth, h = box.offsetHeight, W = document.documentElement.clientWidth, below = b.bottom + 6 + h <= innerHeight - 10 || b.top < h + 16;
    place = [b.left, b.top];
    box.style.left = `${Math.max(10, Math.min(W - w - 10, b.left + b.width / 2 - Math.min(w / 2, 40)))}px`;
    box.style.top = `${Math.max(10, Math.min(innerHeight - h - 10, below ? b.bottom + (b.height > 30 ? -6 : 6) : b.top - h - (b.height > 30 ? -6 : 6)))}px`;
  };
  const show = (b, press) => {
    if (at !== b) { shut(); at = b; box.textContent = b.dataset.tipof; b.setAttribute('aria-describedby', 'why'); box.classList.add('on'); put(); glide(box, { opacity: 0, transform: 'translateY(4px)' }, { opacity: 1, transform: 'none' }, 160); }
    clearTimeout(soon); pressed ||= press;
  };
  const near = e => e.target.closest?.('.tipb,#why');
  // On the window, so that it comes before everything that the pages do with a press or a key.
  addEventListener('click', e => {
    const b = e.target.closest?.('.tipb');
    if (b) { e.preventDefault(); e.stopPropagation(); return at === b && pressed ? shut() : show(b, true); }
    if (at && !box.contains(e.target)) shut();
  }, true);
  addEventListener('pointerover', e => {
    if (e.pointerType !== 'mouse') return;
    const n = near(e), b = n?.matches('.tipb') ? n : null;
    clearTimeout(soon);
    if (b && b !== at) soon = setTimeout(() => b.isConnected && show(b, false), 350);
    else if (!n && at && !pressed) soon = setTimeout(shut, 180);
  }, true);
  addEventListener('keydown', e => { if (e.key === 'Escape' && at) { e.preventDefault(); e.stopImmediatePropagation(); shut(); } }, true);
  addEventListener('focusout', e => { if (e.target === at) shut(); }, true);
  addEventListener('scroll', e => { if (at && e.target !== box && (b => !b.width || Math.hypot(b.left - place[0], b.top - place[1]) > 2)(at.getBoundingClientRect())) shut(); }, true);
  addEventListener('resize', shut);
  // The page was drawn again: it stays beside its button, or goes with it.
  new MutationObserver(() => { if (!at) return; if (!at.isConnected || box.textContent !== at.dataset.tipof) return shut(); if (!at.hasAttribute('aria-describedby')) at.setAttribute('aria-describedby', 'why'); const b = at.getBoundingClientRect(); if (Math.hypot(b.left - place[0], b.top - place[1]) > 2) put(); }).observe(document.body, { childList: true, subtree: true, attributeFilter: ['aria-describedby'] });
}
