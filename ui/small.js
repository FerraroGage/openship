'use strict';
// What a phone or a small tablet needs beside small.css: a More page, one thing at a time on the screen, and Back.
const SMALL = matchMedia('(max-width:900px)');
DRAW.more = '<path d="M5 12h.01M12 12h.01M19 12h.01"/>';
S.sub = false; S.peek = false;

const onAndroid = () => S.far && /Android/.test(navigator.userAgent) && !window.Phone;
// Opens the same address in the Android app. Without the app the browser comes back to #noapp.
const inApp = () => `intent://${location.host}${location.pathname}#Intent;scheme=openship;package=io.github.ferrarogage.openship;S.browser_fallback_url=${encodeURIComponent(location.href.split('#')[0] + '#noapp')};end`;
V.more = () => `<div class="page"><div class="head"><h1>More</h1></div><section class="panel" style="margin-top:12px"><div class="rows" style="margin:0">
  ${barKept().order.filter(k => homeBy.has(k) && !THUMB.includes(k) && mayHome(k)).map(k => homeBy.get(k)).map(([k, t, i]) => `<button data-view="${k}"><span class="at">${icon(i)}<span>${t}</span>${waitBadge(k)}</span>${icon('right')}</button>`).join('')}<button data-guide><span class="at">${icon('mic')}<span>What you can say</span></span>${icon('right')}</button></div></section>
  ${ALONE ? moveCard() : ''}${S.far ? `<section class="panel" style="margin-top:12px"><h2>Your PC</h2><p style="margin-top:4px">This shows OpenShip on your PC, version ${esc(S.version)}. What you change here changes there. You can pack from here, and the labels print there. Buying labels and changing stores is done on the PC.</p><div class="acts">${onAndroid() ? `<a class="btn go" href="${esc(inApp())}">Open in the OpenShip app</a>` : ''}<a class="btn" href="../">Simple packing page</a>${window.Phone?.home ? '<button class="btn" data-athome>Use another PC</button>' : ''}</div>${location.hash === '#noapp' ? '<p class="dim sm" style="margin-top:10px">The app isn’t on this phone yet.</p>' : ''}</section>` : ''}</div>`;

const picking = () => S.view === 'orders' && S.picked.size > 0 && !S.peek;
// Something is open on top of the list: an order, a part, a new part, an email, or the parts in one place.
const opened_ = () => S.view === 'orders' ? !picking() && !!$('aside.side') : ['shipments', 'returns', 'buyers'].includes(S.view) ? !!$('aside.side') : S.view === 'items' ? S.adding || !!S.item : S.view === 'inbox' ? !!$('.mtalk') : S.view === 'places' && S.sub;
const spots = new Map();
let place = '';
draw = (plain => () => {
  const m = $('#main'), top = m.scrollTop;
  if (S.view === 'orders' && !S.picked.size) S.peek = false;
  plain();
  const open = opened_(), pick = picking();
  document.body.classList.toggle('open', open);
  document.body.classList.toggle('picking', pick);
  // Asking for the color makes the browser lay everything out, so it waits until that is done anyway.
  if (SMALL.matches) requestAnimationFrame(() => $('meta[name=theme-color]')?.setAttribute('content', getComputedStyle(document.documentElement).getPropertyValue('--ground').trim()));
  if (SMALL.matches) {
    const back = '<button class="btn sq goback" data-goback aria-label="Back">' + icon('left') + '</button>';
    if (open) $(S.view === 'places' ? '.two>.pane:last-child' : S.view === 'inbox' ? '.mread' : '.two>:last-child')?.insertAdjacentHTML('afterbegin', `<div class="backbar"><button class="btn" data-goback>${icon('left')}Back</button></div>`);
    if (!THUMB.includes(homeOf(S.view)) && S.view !== 'more' && !limited() && !open) $('.head')?.insertAdjacentHTML('afterbegin', back);
    if (pick) m.insertAdjacentHTML('beforeend', `<div class="pickbar"><b>${count(S.picked.size)} picked</b><span class="grow"></span><button class="btn go" data-peek>Open</button>${allPicked() ? '' : '<button class="btn" data-pickall>All</button>'}<button class="btn" data-none>Deselect all</button></div>`);
    // Each list is found again where it was left, and whatever is opened starts at its top.
    const now = [S.view, open && (S.adding ? 'new' : S.view === 'inbox' ? S.talk : S.order || S.item || S.who || S.place), S.view === 'part' && S.item, S.view === 'set' && S.part].join();
    if (now !== place) { spots.set(place, top); place = now; m.scrollTop = open || S.view === 'part' ? 0 : spots.get(now) || 0; } else m.scrollTop = top;
  }
  keepBack();
})(draw);

// One step back: out of a window, then out of what is open, then to Home. False when there is nowhere to go.
function stepBack() {
  if (S.dialog) A.shut();
  else if (S.view === 'part') A.leave();
  else if (S.view === 'items' && S.adding) A.cancel();
  else if (S.view === 'items' && S.item) A.close();
  else if (S.view === 'orders' && S.peek) { S.peek = false; draw(); }
  else if (S.view === 'orders' && (S.order || S.picked.size)) A.none();
  else if (['shipments', 'returns'].includes(S.view) && S.order) A.none();
  else if (S.view === 'buyers' && S.who) A.buyrow('');
  else if (S.view === 'inbox' && SMALL.matches && S.talk) { S.talk = ''; draw(); }
  else if (S.view === 'places' && S.sub) { S.sub = false; draw(); }
  else if (S.view === 'switch') A.view('stores');
  else if (['places', 'reorder', 'arrive', 'count', 'ebay'].includes(S.view)) A.view('items');
  else if (S.view === 'set' && SMALL.matches && (S.part >= 0 || S.sq)) { S.part = -1; S.sq = ''; draw(); }
  else if (!THUMB.includes(homeOf(S.view)) && S.view !== 'more' && !limited() && SMALL.matches) A.view('more');
  else if (S.view !== 'home') A.view('home');
  else return false;
  return true;
}
// The phone's own Back does the same. The Android app calls stepBack itself, and the browser gets one page to go back from.
let deep = false, skip = false;
function keepBack() {
  if (window.Phone || !SMALL.matches && !S.far) return;
  const inside = S.dialog || S.eye || S.view !== 'home';
  if (inside && !deep) { history.pushState(1, ''); deep = true; } else if (!inside && deep) { deep = false; skip = true; history.back(); }
}
addEventListener('popstate', () => { if (skip) { skip = false; return; } if (deep) { deep = false; stepBack(); } });

Object.assign(A, {
  goback: stepBack,
  peek() { S.peek = true; draw(); },
  view: (plain => v => { if (SMALL.matches) { Object.assign(S, { item: 0, order: 0, adding: false, sub: false, peek: false, part: -1, sq: '' }); S.picked.clear(); } return plain(v); })(A.view),
  place: (plain => p => { S.sub = SMALL.matches; plain(p); })(A.place),
});
SMALL.addEventListener('change', () => { if (!S.dialog) draw(); });
// The whole page is what scrolls here, so the rest of a long list is drawn when its end comes near.
$('#main').addEventListener('scroll', e => { const m = e.target; if (SMALL.matches && S.view === 'items' && drawn < 500 && $('#rows') && m.scrollTop + m.clientHeight * 2 > m.scrollHeight) { drawn = 500; $('#rows').innerHTML = table(); } });
// With the keyboard up there is no room for the bar at the bottom.
const types = e => SMALL.matches && matchMedia('(pointer:coarse)').matches && e.target.matches('input:not([type=checkbox],[type=radio],[type=range],[type=color]),textarea');
// It comes back a moment after typing ends, or else the button that was just pressed would move away.
let typingEnds;
document.addEventListener('focusin', e => { clearTimeout(typingEnds); if (types(e)) document.body.classList.add('typing'); else typingEnds = setTimeout(() => document.body.classList.remove('typing'), 400); });
document.addEventListener('focusout', () => { clearTimeout(typingEnds); typingEnds = setTimeout(() => document.body.classList.remove('typing'), 400); });
