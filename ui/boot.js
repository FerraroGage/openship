'use strict';
let opened = false;
async function start() {
  try {
    const s = await call('start');
    take(s.items);
    Object.assign(S, { orders: s.orders, settings: s.settings, version: s.version, update: s.update });
    if (s.settings.colors && s.settings.colors !== localStorage.colors) { localStorage.colors = s.settings.colors; paint(); }
    if (!opened && V[pref('startPage')]) S.view = pref('startPage');
    if (!opened) openSetup();
    opened = true;
    draw();
    appBar();
    news();
    await relink();
    await getBuys();
    S.pack = await invoke('pack_view');
    S.voices = await invoke('voices');
    if (!S.dialog) draw();
  } catch (e) {
    $('#app').innerHTML = `<div class="empty text" style="grid-column:1/-1">${esc(e)}</div>`;
  }
}
// Redrawing under someone's typing would be rude.
const calm = () => !S.dialog && !S.setup && !(S.view !== 'pack' && document.activeElement?.matches('input:not([type=checkbox]),textarea'));
// A small note in the corner. It never covers the work, and the new version waits until the app is closed or restarted.
const news = () => {
  $('#news').innerHTML = S.update && S.told !== S.update ? `<div class="newsbox"><h3>OpenShip ${esc(S.update)} is ready</h3><p class="dim">Finish what you’re doing first. It goes in when you restart or close the app, and your list stays as it is.</p><div class="acts"><button class="btn go" data-install>Restart now</button><button class="btn" data-later>Later</button></div></div>` : '';
};
A.later = () => { S.told = S.update; news(); };
listen('update-ready', e => { S.update = e.payload; news(); if (calm()) draw(); });
// A phone changed something in the list.
listen('items', async () => { await reload(); await getBuys(); if (calm()) draw(); });
listen('orders', async () => { await getOrders(); if (calm()) draw(); });
listen('pack', e => { S.pack = e.payload; seeSound(); sayNew(S.pack.saying); if (S.setup || S.view !== 'pack' || S.dialog) return;
  // What is half typed stays where it is.
  const a = document.activeElement, half = a?.id === 'typed' || a?.id === 'w' ? [a.id, a.value] : null;
  draw();
  const b = half && document.getElementById(half[0]);
  if (b && half[1]) b.value = half[1];
});
listen('level', e => { const l = $('#lvl'); if (l) l.style.width = `${Math.min(100, e.payload * 170)}%`; });
listen('fetched', e => { S.got = e.payload; if (S.setup) return seeGot(); const b = $('#gotbar'); if (b) { b.style.width = `${e.payload[0] / e.payload[1] * 100}%`; $('#gottext').textContent = `${Math.round(e.payload[0] / 1e6)} of ${Math.round(e.payload[1] / 1e6)} MB`; } });
listen('saved', e => say(`Saved as a PDF: ${e.payload}`));
start();
