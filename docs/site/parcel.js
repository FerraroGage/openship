'use strict';
// The tracking page and the returns page that OpenShip links to in emails. The order comes from behind the # in the address.
// Nothing is saved or sent from here: the last button opens the buyer's own mail app.
const box = document.querySelector('#page'), q = new URLSearchParams(location.hash.slice(1)), get = (k, n = 80) => (q.get(k) || '').replace(/[\u0000-\u0009\u000b-\u001f\u202a-\u202e\u2066-\u2069]/g, '').trim().slice(0, n);
const shop = get('s'), order = get('o', 40), number = get('n', 40).replace(/[^A-Za-z0-9]/g, ''), mail = get('m', 120), items = get('i', 1500).split('\n').filter(Boolean).slice(0, 30);
// The addresses stand here, so that a link can't lead anywhere else.
const WAYS = { usps: ['USPS', n => `https://tools.usps.com/go/TrackConfirmAction?tLabels=${n}`], ups: ['UPS', n => `https://www.ups.com/track?tracknum=${n}`], fedex: ['FedEx', n => `https://www.fedex.com/fedextrack/?trknbr=${n}`], dhl: ['DHL', n => `https://www.dhl.com/us-en/home/tracking.html?tracking-id=${n}&submit=1`] };
const way = WAYS[get('c', 10)], add = (tag, text, more = {}) => { const e = Object.assign(document.createElement(tag), more); if (text) e.textContent = text; box.append(e); return e; };
const real = /^[^\s@"<>?&]+@[^\s@"<>?&]+\.[^\s@"<>?&]+$/.test(mail);
box.textContent = '';
if (!order || !(number && way || 'back' in box.dataset)) {
  add('h1', 'Nothing to show'); add('p', 'Open the link from your email again. The address may have been cut off.', { className: 'dim' });
} else if (!('back' in box.dataset)) {
  add('p', shop, { className: 'dim' }); add('h1', 'Your order is on its way');
  add('p', `Order ${order}${get('d', 20) ? `, shipped ${get('d', 20)}` : ''}`);
  add('h2', `${way[0]} tracking number`); add('p', number, { className: 'no' });
  add('a', `See where it is at ${way[0]}`, { className: 'btn go', href: way[1](number), rel: 'noreferrer' });
  if (items.length) { add('h2', 'In the box'); const l = add('ul'); for (const i of items) l.append(Object.assign(document.createElement('li'), { textContent: i })); }
  if (real) { add('h2', 'Something not right?'); add('a', 'Ask to send something back', { className: 'btn', href: `returns.html${location.hash}` }); }
} else {
  add('p', shop, { className: 'dim' }); add('h1', 'Send something back'); add('p', `Order ${order}`);
  const picks = items.map((t, n) => { if (!n) add('h2', 'What'); const l = add('label', '', { className: 'it' }), c = Object.assign(document.createElement('input'), { type: 'checkbox', checked: items.length === 1 }); l.append(c, t); return [c, t]; });
  add('h2', 'Why').id = 'why-h'; const why = add('select'); why.setAttribute('aria-labelledby', 'why-h');
  for (const t of ['It doesn’t fit', 'It’s the wrong part', 'It came broken', 'It doesn’t work', 'I don’t need it any more', 'Something else']) why.append(new Option(t));
  add('h2', 'Anything to add').id = 'more-h'; const more = add('textarea', '', { rows: 3, maxLength: 1000 }); more.setAttribute('aria-labelledby', 'more-h');
  if (real) {
    const go = add('button', 'Write the email', { className: 'btn go', type: 'button' }); add('p', `This opens your own mail app with everything filled in. ${shop || 'The shop'} answers you there.`, { className: 'dim' });
    const bad = add('p', ''); bad.setAttribute('role', 'alert');
    go.onclick = () => {
      const l = picks.filter(p => p[0].checked).map(p => p[1]); if (picks.length && !l.length) { bad.textContent = 'Pick what you want to send back first.'; return; }
      bad.textContent = '';
      location.href = `mailto:${encodeURIComponent(mail).replace('%40', '@')}?subject=${encodeURIComponent(`Return for order ${order}`)}&body=${encodeURIComponent([`I’d like to send this back from order ${order}:`, ...l, '', `Why: ${why.value}`, ...(more.value.trim() ? ['', more.value.trim()] : [])].join('\r\n'))}`;
    };
  } else add('p', 'Reply to the email from the shop to ask for it.', { className: 'dim' });
}
