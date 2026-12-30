'use strict';
// Everything that is connected: phones with the code to scan, printers, the scale, monitors, sound and the scanner.
// The same panels stand on a page of their own (the box “Show Devices in the side bar”), in Settings and in the window
// on the Pack page. doors.rs knows who is linked and who asks to be.
S.link = { on: false, url: '', short: '', code: '', bad: '', seen: [], asks: [], begun: false };
S.devscan = null;
const devicesTab = () => !S.far && !ALONE && pref('devicesTab') === '1';
const agoOf = s => s < 90 ? 'a minute ago' : s < 5400 ? `${many(Math.round(s / 60), 'minute')} ago` : s < 129600 ? `${many(Math.round(s / 3600), 'hour')} ago` : `${many(Math.round(s / 86400), 'day')} ago`;

// Phones
const askRow = a => `<div class="asks"><span><b>${esc(a.who)}</b> wants to connect. Its screen shows <b class="num">${esc(a.digits)}</b>.</span><span class="acts"><button class="btn go" data-letin="${esc(a.id)}">Let it in</button><button class="btn" data-letout="${esc(a.id)}">No</button></span></div>`;
const phoneRows = () => S.link.asks.map(askRow).join('') + (S.link.seen.length ? S.link.seen.map(s => `<div class="devl"><span class="at">${icon(/computer|Mac|Chromebook/.test(s.who) ? 'screen' : 'phone')}<span>${esc(s.who)}<small>${s.app ? 'In the OpenShip app' : 'In the browser'}</small></span></span>${s.here ? ok('Connected') : `<span class="dim">Here ${agoOf(s.ago)}</span>`}</div>`).join('') : S.link.on ? '<p class="met" role="status">Waiting for your phone…</p>' : '');
const phonePanel = () => {
  const l = S.link, off = !l.on && (pref('phoneOff') === '1' || !l.begun && !!S.sq.trim());
  if (window.PREVIEW_VERSION) return '<p class="dim">The real app shows a code here. Point your phone’s camera at it, and your shop is on your phone.</p><div id="devphones"></div>';
  if (off || l.bad || !l.code) return `${l.bad ? `<p class="warn">${esc(l.bad)}</p>` : `<p class="dim">${!off ? 'One moment…' : l.begun || pref('phoneOff') === '1' ? 'The link is off, so no phone can connect.' : 'Your phone shows your shop once it has scanned a code.'}</p>`}<div id="devphones"></div>${off || l.bad ? `<div class="acts"><button class="btn go" data-linkon>${off ? 'Show the code' : 'Try again'}</button></div>` : ''}`;
  return `<div class="qr">${l.code}<div><p><b>Point your phone’s camera at the code</b>, and press the link that comes up.</p><p class="dim sm" style="margin-top:8px">The phone has to be on the same Wi-Fi.</p>${pref('phoneFind') === '1' ? `<p class="short"><span class="dim sm">No camera? Type this in the phone’s browser:</span><b>${esc(l.short)}</b><button class="link sm" data-copyshort>Copy</button></p>` : ''}</div></div>
    <div id="devphones">${phoneRows()}</div><div class="acts"><button class="btn" data-phoneallow>My phone can’t open it</button><button class="btn" data-unphone>Turn the link off</button></div>`;
};
D.phone = () => `${headed('Connect a phone', `Everything opens on the phone except buying labels${pref('phoneAddresses') === '1' ? '' : ', and buyers’ streets stay here'}. If your shop is already on your phone, scan this in the app there, under More, Move to a PC.`, 'h2')}${phonePanel()}<p class="dim sm" style="margin-top:12px">Only let in people you trust.</p><div class="acts"><button class="btn go" data-shut>Done</button><span class="grow"></span><button class="link" data-setpart="Devices">All devices</button></div>`;
D.knock = () => { const a = S.link.asks[0]; return a ? `<h2>Let this device in?</h2><p style="margin-top:4px">${esc(a.who)} wants to open your shop. Only say yes if its screen shows this number.</p><p class="digits">${esc(a.digits)}</p><div class="acts"><button class="btn go" data-letin="${esc(a.id)}">Let it in</button><button class="btn" data-letout="${esc(a.id)}">No</button></div>` : ''; };

// The rest. Each one says how it is, and has one thing to press.
const printPanel = () => {
  const l = S.printers, pick = (key, id) => `<div class="setrow"><label for="${id}">${key === 'printer' ? 'Product labels' : 'Shipping labels'}</label><div class="ctl">${control({ ...setBy.get(key), id })}</div></div>`;
  if (!l) return '<p class="dim">Looking for printers…</p>';
  return `${l.length ? `<div class="setrows in">${pick('shipPrinter', 'dev-ship')}${pick('printer', 'dev-tags')}</div>` : '<p class="dim">No printer found. Add it in Windows, then press Look again. Until then, labels are saved in Downloads.</p>'}<div class="acts">${l.length ? '<button class="btn" data-devprint>Print a test page</button>' : '<button class="btn go" data-page="printers">Open the Windows setting</button>'}<button class="btn" data-devprinters>Look again</button></div>`;
};
const scaleNow_ = () => { const s = S.scale; return pref('scale') === '0' ? '<span class="dim">Turned off</span>' : !s ? '<span class="dim">Not found. Plug it in and switch it on.</span>' : s.upset ? '<span class="warn">Take everything off it and try again.</span>' : `${ok('Connected')} <b class="num">${s.ounces ? weightShown(s.ounces) : 'Empty'}</b>`; };
const scalePanel = () => `<div class="devl"><span id="devscale">${scaleNow_()}</span><label class="ck"><input type="checkbox" id="dev-scale" data-set="scale"${pref('scale') === '0' ? '' : ' checked'}> Use it for weights</label></div>`;
const monitorPanel = () => { const n = S.scr.monitors.length, o = S.scr.open.length; return `<div class="devl"><span>${n ? `${many(n, 'monitor')}${o ? `, ${o} showing your list` : ''}` : 'Looking…'}</span><button class="btn" data-monitors>Set up</button></div>`; };
const soundRow = (what, list, key, part) => { const { all, now } = devicesOf(list, key), d = all.find(x => x.id === now); return `<div class="devl"><span>${what}<small>${!S.voices ? 'Looking…' : d ? `${esc(d.name)}${d.gone ? ', not plugged in' : ''}` : esc(usualOf(list) || 'None found')}</small></span><button class="btn" data-setpart="${part}">Change</button></div>`; };
const soundPanel = () => soundRow('Microphone', S.voices?.mics, 'mic', 'Listening') + soundRow('Speakers', S.voices?.speakers, 'speaker', 'Voice');
const scanSays = () => { const c = S.devscan; if (!c) return 'A USB scanner works by itself. Press the box and scan anything.'; const i = exactly(c); return `${ok('It works')} It read <b class="text">${esc(c)}</b>${i ? `, which is ${esc(i.name)}` : ''}.`; };
const scanPanel = () => `<div class="devl"><input id="devscan" placeholder="Scan here to try it" aria-label="Scan here to try the scanner" autocomplete="off" spellcheck="false"></div><p class="dim sm" id="devscansays">${scanSays()}</p>`;
const DEVICES = [['Printers', printPanel, 'for shipping and product labels', 'printer thermal label paper test'], ['Scale', scalePanel, 'reads the weight of a box', 'usb weigh weight'], ['Monitors', monitorPanel, 'the list on other screens', 'second dual screen'], ['Microphone and speakers', soundPanel, 'for packing hands-free', 'sound headset'], ['Bar code scanner', scanPanel, 'try yours here', 'usb scan upc']];
const phoneSets = () => SETTINGS.filter(e => e.group === 'Devices' && !e.block);

V.devices = () => `<div class="page"><div class="head"><h1>Devices</h1></div><div class="devgrid"><section class="panel phonep"><h2>Connect a phone</h2>${phonePanel()}${fold('Devices/phone', 'What phones may do', many(phoneSets().length, 'setting'), `<div class="setrows">${phoneSets().map(settingRow).join('')}</div>`, false)}</section>
  <div class="devcol">${DEVICES.map(([t, html]) => `<section class="panel"><h2>${t}</h2>${html()}</section>`).join('')}</div></div></div>`;

if (!ALONE) {
  BLOCKS.push(
    { group: 'Devices', title: 'Devices in the side bar', more: true, words: 'tab page menu add show', html: () => `<div class="setrows in">${settingRow(setBy.get('devicesTab'))}</div>` },
    { group: 'Devices', title: 'Connect a phone', top: true, at: 2, words: 'qr code link scan android iphone tablet wifi pair', html: () => `<h3>Connect a phone</h3>${phonePanel()}` },
    ...DEVICES.map(([t, html, note, words]) => ({ group: 'Devices', title: t, fold: note, words, html: () => `<h3>${t}</h3>${html()}` })));
}

// What stands there is looked up when the page opens, and again now and then while it is in sight.
const redrawLink = () => { if (S.setup || $('#devphones')) draw(); };
async function openLink() {
  const l = S.link;
  l.begun = true; l.bad = '';
  try { Object.assign(l, await invoke('phone_on'), { on: true }); } catch (e) { l.bad = String(e); }
  if (S.dialog?.kind === 'phone') Object.assign(S.dialog, { url: l.url, code: l.code });
  await seeLink(); redrawLink();
  if (l.code) glide($('.qr svg'), { opacity: 0, transform: 'scale(.96)' }, { opacity: 1, transform: 'none' }, 240);
}
async function seeLink() {
  const v = await invoke('phone_now').catch(() => null);
  if (v) Object.assign(S.link, v.on ? v : { on: false, seen: [], asks: [] });
  if (S.link.code && S.link.on) put('#devphones', phoneRows());
}
const lookAtDevices = () => {
  if (!S.printers && $('#dev-ship,[data-devprinters]')) findPrinters(); else if (!S.printers && S.view === 'devices') findPrinters();
  if (!S.scr.monitors.length) seeScreens().then(() => { if ($('#devphones') && !S.dialog) draw(); }).catch(() => {});
  if (!S.voices) invoke('voices').then(v => { S.voices = v; if ($('#devphones') && !S.dialog) draw(); }).catch(() => {});
};
const devicesPage = () => !ALONE && !S.far && (S.view === 'devices' || S.view === 'set' && !S.sq.trim() && GROUPS[partNow()] === 'Devices');
let wasDevices = false;
draw = (plain => () => {
  const l = S.link;
  if (S.dialog?.kind === 'knock' && !l.asks.length) S.dialog = null;
  plain();
  const on = devicesPage();
  if (($('#devphones') && !S.sq.trim() || S.setup && $('#devphones')) && !l.begun && pref('phoneOff') !== '1') openLink();
  if (on && !wasDevices) { S.devscan = null; if (S.printers) invoke('printers').then(p => { if (String(p) !== String(S.printers)) { S.printers = p; draw(); } }).catch(() => {}); lookAtDevices(); }
  wasDevices = on;
})(draw);
(async () => {
  for (;;) {
    await new Promise(r => setTimeout(r, 2000));
    if (document.hidden || S.far || ALONE) continue;
    if ($('#devphones') && S.link.begun) await seeLink();
    if ($('#devscale') && pref('scale') !== '0') { S.scale = await invoke('scale_now').catch(() => null); put('#devscale', scaleNow_()); }
  }
})();
// Somebody asks to be let in. Where the list of phones is in sight it stands there, otherwise a window comes up.
listen('knock', e => {
  if (limited()) return;
  S.link.asks = e.payload || [];
  if ($('#devphones')) return put('#devphones', phoneRows());
  if (S.setup) return;
  if (!S.dialog && S.link.asks.length) { S.dialog = { kind: 'knock' }; draw(); } else if (S.dialog?.kind === 'knock') draw(); else if (S.link.asks.length) say(`${S.link.asks[0].who} wants to connect. Close this window to answer.`);
});
listen('phone-met', () => { S.met = true; if ($('#devphones')) seeLink(); else say('A new device is connected.'); });

const answerAsk = async (id, yes) => {
  S.link.asks = S.link.asks.filter(a => a.id !== id);
  if (S.dialog?.kind === 'knock') S.dialog = null;
  if (S.setup) put('#devphones', phoneRows()); else draw();
  await invoke('phone_let', { id, yes });
  if (yes) say('It’s in. Your shop opens there now.');
};
Object.assign(A, {
  // Each time there is a new code, so the one from before isn't shown any more. The first time, drawing asks for it.
  phone() { const again = S.link.begun; if (again) S.link.code = ''; S.dialog = { kind: 'phone' }; draw(); return again ? openLink() : undefined; },
  async linkon() { await setting('phoneOff', ''); await openLink(); },
  async unphone() { await invoke('phone_off'); await setting('phoneOff', '1'); Object.assign(S.link, { on: false, code: '', url: '', seen: [], asks: [] }); S.met = false; draw(); say('The link is off. Every phone is out, and the old code is worthless.'); },
  letin: id => answerAsk(id, true),
  letout: id => answerAsk(id, false),
  async copyshort() { await navigator.clipboard.writeText(S.link.short); say('Copied.'); },
  devprinters: () => findPrinters(),
  async devprint(_, e) { const b = e.target.closest('button'); b.disabled = true; try { await invoke('test_page'); say(pref('shipPrinter') === 'pdf' ? 'Saved in Downloads.' : 'Sent to the printer.'); } finally { b.disabled = false; } },
  shut: (plain => (...a) => { const r = plain(...a); if (S.link.asks.length && !S.dialog && !$('#devphones') && !limited()) { S.dialog = { kind: 'knock' }; draw(); } return r; })(A.shut),
});
document.addEventListener('keydown', e => { if (e.target.id !== 'devscan' || e.key !== 'Enter') return; e.preventDefault(); e.stopPropagation(); S.devscan = e.target.value.trim() || null; e.target.value = ''; put('#devscansays', scanSays()); }, true);
