'use strict';
let opened = false;
async function start() {
  try {
    if (await waitForWho()) return;
    const s = await call('start');
    take(s.items);
    Object.assign(S, { orders: s.orders, ordersNo: s.orders_no, settings: s.settings, version: s.version, update: s.update });
    if (s.settings.colors && s.settings.colors !== localStorage.colors) { localStorage.colors = s.settings.colors; paint(); }
    if (!S.far) localStorage.partShow = s.settings.partShow || '';
    if (!opened && V[pref('startPage')]) S.view = pref('startPage');
    if (limited()) S.view = 'pack';
    if (!opened) openSetup();
    opened = true;
    draw();
    appBar();
    news();
    // The rest is asked for side by side, because some of it takes a moment.
    const get = (what, how) => invoke(what).then(how);
    await Promise.all([relink(), getBuys(), seeFronts(), seeMail().then(() => mailOn() && !limited() && seeInbox()), get('pack_view', x => { S.pack = x; }), get('voices', x => { S.voices = x; })]);
    if (!S.dialog && (S.setup || calm())) draw(); // Not under a number that is being typed.
  } catch (e) {
    $('#app').innerHTML = `<div class="empty text" style="grid-column:1/-1">${esc(e)}</div>`;
  }
}
// Redrawing under someone's typing, or while something is being dragged, would be rude.
const calm = () => !S.dialog && !S.setup && !pulled?.on && !(S.view !== 'pack' && document.activeElement?.matches('input:not([type=checkbox]),textarea'));
// A small note in the corner. It never covers the work, and the new version waits until the app is closed or restarted.
const news = () => {
  $('#news').innerHTML = S.update && S.told !== S.update ? `<div class="newsbox"><h3>OpenShip ${esc(S.update)} is ready</h3><p class="dim">Finish what you’re doing first. It goes in when you restart or close the app, and your list stays as it is.</p><div class="acts"><button class="btn go" data-install>Restart now</button><button class="btn" data-later>Later</button></div></div>` : '';
};
A.later = () => { S.told = S.update; news(); };
listen('crew', async () => { const was = S.crew.who; S.crew = await invoke('crew_now'); if (locked() ? S.dialog?.kind !== 'whois' : was !== S.crew.who && !S.dialog) return start(); });
listen('update-ready', e => { S.update = e.payload; news(); if (calm()) draw(); });
// A phone changed something in the list.
listen('items', async () => { await reload(); await getBuys(); if (calm()) draw(); });
// With thousands of orders, going through all of them after every box would keep a small computer busy. The Pack page
// has its own list, so there it can wait a little.
let later = 0;
const freshOrders = async () => { clearTimeout(later); later = 0; await getOrders(); if (calm()) draw(); };
listen('orders', () => { if (S.view === 'pack' && S.pack?.run && S.orders.length > 1500) later ||= setTimeout(freshOrders, 30000); else return freshOrders(); });
// Several of these come within one sentence, so the page is drawn once for all that came until the next picture.
let packDue = 0;
listen('pack', async e => {
  const p = packNews(S.pack, e.payload);
  S.pack = p || await invoke('pack_view');
  seeSound(); sayNew(S.pack.saying);
  if (!packDue) packDue = requestAnimationFrame(() => { packDue = 0; drawPack(); });
  // A window that nobody can see gets no pictures.
  if (document.hidden) { cancelAnimationFrame(packDue); packDue = 0; }
});
document.addEventListener('visibilitychange', () => { if (!document.hidden) drawPack(); });
function drawPack() {
  if (S.setup || S.view !== 'pack' || S.dialog) return;
  // What is half typed stays where it is.
  const a = document.activeElement, half = a?.id === 'typed' || a?.id === 'w' ? [a.id, a.value] : null;
  draw();
  const b = half && document.getElementById(half[0]);
  if (b && half[1]) b.value = half[1];
}
listen('level', e => { const l = $('#lvl'); if (l) l.style.transform = `scaleX(${Math.min(1, e.payload * 1.7)})`; });
listen('fetched', e => { S.got = e.payload; if (S.setup) return seeGot(); const b = $('#gotbar'); if (b) { b.style.width = `${e.payload[0] / e.payload[1] * 100}%`; $('#gottext').textContent = `${Math.round(e.payload[0] / 1e6)} of ${Math.round(e.payload[1] / 1e6)} MB`; } });
listen('saved', e => say(`Saved${e.payload.endsWith('.pdf') ? ' as a PDF' : ''}: ${e.payload}`));
start();
