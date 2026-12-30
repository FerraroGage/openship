'use strict';
// Stands in for Tauri when the screens are opened over the link, from a phone, a tablet or another computer. On a phone
// that runs the shop itself, the link goes no further than the phone, and nothing is kept back (ALONE).
// Commands go to the PC (src-tauri/src/remote.rs says which ones it takes), and its news comes back here.
window.__TAURI__ || (() => {
  const NO = 'Do this on the PC.', OFF = 'This link was turned off. Scan the new code on the PC.', LOST = ALONE ? 'The shop on this phone isn’t answering. Close the app and open it again.' : 'Can’t reach the PC. Check that OpenShip is open there and that both are on the same Wi-Fi.';
  // How things look is kept on this device, so that it doesn't change the PC. It starts from what the PC has.
  const LOOKS = ['colors', 'clock', 'weightUnit', 'sizeUnit', 'showImages', 'startPage', 'groupOrders', 'orderSort', 'orderView', 'packShows', 'packLook', 'sizes', 'motion', 'itemSort', 'coverDays', 'packSize', 'packList', 'packSort', 'packFar', 'packPics', 'packWho', 'packSay', 'packWords', 'packVoice', 'packButtons', 'tags', 'views', 'orderCols', 'sideBar', 'homeBoard', 'partShow', 'pageParts'];
  const mine = () => { try { return JSON.parse(localStorage.looks || '{}'); } catch { return {}; } };
  // Clicks that only the PC takes. The first group leaves a line behind, the others are just not there.
  const TOLD = { ordersfile: NO, make: 'Send these to eBay on the PC.' };
  const GONE = ['copythis', 'tellon', 'telloff', 'asknew', 'askoff', 'handnew', 'handedit', 'handdrop', 'sendto', 'knowndrop', 'presets', 'preset', 'buyersfile', 'ordersave', 'buyeragain', 'sliplogo', 'slipshow', 'blockbuyer', 'blocknew', 'unblock', 'doblock', 'sync', 'connect', 'disconnect', 'sent', 'slips', 'import', 'label', 'labels', 'send', 'page', 'mine', 'bare', 'screen', 'monitors', 'secondshows', 'phone', 'devices', 'linkon', 'unphone', 'letin', 'letout', 'devprint', 'devprinters', 'listen', 'quiet', 'getvoice', 'stopget', 'install', 'check', 'export', 'backups', 'sethelper', 'unhelper', 'print', 'pdf', 'price', 'pay', 'fast', 'practice', 'flow', 'mockup', 'reorderfile', 'stock', 'linkall', 'newtag', 'taggone', 'pickprint', 'boxes', 'sendback', 'backout', 'cancellabel', 'guess', 'dayform', 'rules', 'kit', 'buyend', 'ordered', 'mailto', 'mailedit', 'ordered', 'addpeople'];
  const listeners = {}, sleep = ms => new Promise(r => setTimeout(r, ms));

  async function ask(name, args = {}) {
    // Looking for a photo takes as long as the web does.
    // A phone that runs the shop itself also waits here for a file to be picked.
    const long = ALONE ? 650 : ['photo_find', 'line_photo', 'icon', 'pack_start'].includes(name) ? 90 : 15;
    let a;
    try { a = await fetch(`call/${name}`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(args), signal: AbortSignal.timeout(long * 1000) }); }
    catch { throw LOST; }
    const v = await a.json().catch(() => null);
    if (!a.ok) throw a.status === 404 ? OFF : typeof v === 'string' ? v : LOST;
    return v;
  }
  const own = ALONE ? {
    async start() {
      at ??= (await news(0)).at;
      const s = await ask('start');
      if (!following) { following = true; follow(); }
      return s;
    },
  } : {
    // Who's there is asked on the PC only.
    crew_now: async () => ({ all: [], who: 0 }),
    async start() {
      // The PC may still be starting, or the Wi-Fi may be on its way.
      let s;
      while (!s) {
        try { at ??= (await news(0)).at; s = await ask('start'); tellLink(''); }
        catch (e) { tellLink(e === 404 ? OFF : LOST); await sleep(2500); }
      }
      Object.assign(s.settings, mine());
      settle();
      return s;
    },
    // Only what was changed goes along, so that nothing newer on the PC is undone.
    save: ({ item, only }) => ask('save', { id: item.id, change: Object.fromEntries((only || Object.keys(item)).map(k => [k, item[k]])) }),
    set({ key, value }) { if (!LOOKS.includes(key)) throw NO; localStorage.looks = JSON.stringify({ ...mine(), [key]: value }); },
    voices: () => ({ ready: true, megabytes: 0, voices: [], mics: [], speakers: [] }), printers: () => [], helper_now: () => null, postage: () => ({ kind: 'live' }), carriers_now: () => [], practice_now: () => ({ pace: '' }),
  };
  window.__TAURI__ = { core: { invoke: async (name, args) => own[name] ? own[name](args) : ask(name, args) }, event: { listen: (n, f) => { listeners[n] = f; } } };

  // News from the PC. The question stays open until there is something, and is asked again right after.
  let at = null, stop = null, missed = 0, soon = 0, following = false;
  const news = async after => {
    stop = new AbortController();
    const late = setTimeout(() => stop.abort(), 40000);
    try {
      const a = await fetch(`news?after=${after}`, { signal: stop.signal });
      if (!a.ok) throw a.status;
      return await a.json();
    } finally { clearTimeout(late); }
  };
  async function refresh() {
    if (!S.far && !ALONE) return;
    try { await reload(); await getOrders(); S.pack = await invoke('pack_view'); S.stores = await invoke('stores_now'); if (calm()) draw(); } catch { /* the loop below says so */ }
  }
  const stir = () => { clearTimeout(soon); soon = setTimeout(refresh, 250); };
  async function follow() {
    for (;;) {
      if (document.hidden) await new Promise(r => document.addEventListener('visibilitychange', r, { once: true }));
      try {
        const n = await news(at ?? 0);
        // It was away, or the PC was started again: get everything anew.
        if (at !== null && (n.lost || missed)) stir();
        at = n.at;
        if (missed) { missed = 0; tellLink(''); }
        for (const [name, what] of n.news) !ALONE && ['changed', 'items', 'orders'].includes(name) ? stir() : listeners[name]?.({ payload: what });
      } catch (e) {
        if (document.hidden) continue;
        if (++missed > 1) tellLink(e === 404 ? OFF : LOST);
        await sleep(e === 404 ? 8000 : Math.min(missed, 5) * 1000);
      }
    }
  }
  // A phone that was asleep has a question open that nobody will answer.
  document.addEventListener('visibilitychange', () => { if (!document.hidden) stop?.abort(); });
  addEventListener('online', () => stop?.abort());
  function tellLink(text) {
    let b = document.getElementById('link');
    if (!text) return b?.remove();
    if (!b) { b = document.createElement('div'); b.id = 'link'; b.setAttribute('role', 'status'); document.body.prepend(b); }
    b.innerHTML = `<span>${text}</span>${window.Phone?.home ? '<button data-athome>Start page</button>' : ''}`;
  }

  // Once the screens are there: what they show and do differently from afar.
  function settle() {
    if (S.far) return;
    S.far = true;
    document.body.classList.add('far');
    for (const k of [...Object.keys(TOLD), ...GONE]) A[k] = () => say(NO);
    for (let n = SETTINGS.length; n--;) if (!LOOKS.includes(SETTINGS[n].key)) SETTINGS.splice(n, 1);
    BLOCKS.splice(0, BLOCKS.length, ...BLOCKS.filter(b => b.title === 'Colors'));
    A.athome = () => window.Phone?.home();
    A.keepbox = async () => {
      const list = chosen(), parcel = parcelNow();
      if (!parcel.ounces) { $('#oz').focus(); return say('Type what the box weighs first.'); }
      await call('parcel', { key: list[0].key, parcel }); await getOrders(); draw(); say('The box is saved.');
    };
    V.stores = () => `<div class="page"><div class="head"><h1>Stores</h1></div><div class="accs">${S.stores.map(s => `<section class="panel acc">${logo(s.id, true)}<div><h2>${esc(s.name)}</h2>${s.linked ? ok('Connected') : '<p class="dim">Not connected</p>'}</div>${s.woe ? `<p class="warn woe">${esc(s.woe)}</p>` : ''}</section>`).join('')}<p class="dim sm" style="padding:0 4px">To connect or disconnect a store: do this on the PC.</p></div></div>`;
    new MutationObserver(() => trim()).observe(document.getElementById('app'), { childList: true, subtree: true });
    follow();
  }
  const line = (text = NO) => Object.assign(document.createElement('p'), { className: 'dim sm pc', textContent: text });
  function trim() {
    const m = $('#main');
    // The voice and the big screen belong to the PC.
    for (const s of m.querySelectorAll('.ready .panel:not(.hero,.keep)')) s.remove();
    const pay = m.querySelector('.side .sec [data-price],.side .sec [data-pay]')?.closest('.sec');
    if (pay) { pay.replaceChildren(Object.assign(document.createElement('h3'), { textContent: 'Buy a label' }), line()); if ($('#b-long')) $('#b-long').closest('.sec').insertAdjacentHTML('beforeend', '<div class="acts"><button class="btn" data-keepbox>Save the box</button></div>'); }
    m.querySelector('[data-do=buy]')?.replaceWith(Object.assign(line('Buy it on the PC.'), { className: 'pc buy' }));
    for (const [k, text] of Object.entries(TOLD)) for (const b of m.querySelectorAll(`[data-${k}]`)) b.parentElement.querySelector('.pc') ? b.remove() : b.replaceWith(line(text));
    for (const b of document.querySelectorAll(GONE.map(k => `#app [data-${k}]`).join())) b.remove();
  }
})();
