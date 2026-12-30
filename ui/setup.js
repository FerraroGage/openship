'use strict';
// The first setup: one thing at a time, and every part can be left out. What is picked goes straight into Settings, so
// nothing has to be saved at the end. The setting `setup` keeps how far someone came: a number while it is open,
// "later:3" when they left it for later, and "done".
const calmly = matchMedia('(prefers-reduced-motion:reduce)');
const filesLine = () => S.got ? `${Math.round(S.got[0] / 1e6)} of ${Math.round(S.got[1] / 1e6)} MB` : '';
const wait4 = what => `<div class="wait"><p>${what}</p><p class="dim">${S.got ? `They are on their way: <span class="setgot">${filesLine()}</span>. Stay here, or go on and come back to this under Settings, Voice.` : 'You can also do this later, under Settings, Voice.'}</p>${S.got ? '' : `<div class="acts"><button class="btn go" data-getfiles>Get the voice files${S.voices ? `, ${S.voices.megabytes} MB` : ''}</button></div>`}</div>`;
const inputs = l => `<div class="set wide2">${l.map(x => addressBox(...x)).join('')}</div>`;
const STEPS = [
  { name: 'Your shop' },
  { name: 'Colors', title: 'Pick your colors', html: () => { const c = colors(), mode = modeNow(c); return `<div class="tabs pickmode">${[['', `Match the ${HERE}`], ['light', 'Light'], ['dark', 'Dark']].map(([k, t]) => `<button data-look="${k}" aria-pressed="${c.look === k}">${t}</button>`).join('')}</div><div class="schemes">${schemesOf(c, mode).filter(s => s.id !== 'own' || c[mode] === 'own').map(s => lookTile(c, s)).join('')}</div><p class="dim sm foot">You can pick any other color under Settings.</p>`; } },
  { name: 'Voice files', title: 'Pack with your voice', html: () => `<p>OpenShip reads out what goes in each box, and you answer with short commands like “next one”. For that it needs some files, once. After that, everything you say stays on this computer.</p>${voiceReady() ? `<p class="good">${icon('check')}The voice files are here.</p>` : S.got ? `<div class="bar"><i class="setbar" style="width:${S.got[0] / S.got[1] * 100}%"></i></div><p class="dim sm setgot">${filesLine()}</p><p style="margin-top:12px">You can go on. It downloads while you do the rest.</p>` : `${S.setup.bad ? `<p class="warn" style="margin-top:14px">${esc(S.setup.bad)}</p>` : ''}<div class="acts"><button class="btn go" data-getfiles>Get the voice files${S.voices ? `, ${S.voices.megabytes} MB` : ''}</button></div><p class="dim sm foot">It downloads while you do the rest.</p>`}` },
  { name: 'Microphone', title: 'Find your microphone', html: () => `<p class="dim">Say something and watch the bars, or let OpenShip find it.</p>${micBlock()}<div class="setrows in">${settingRow(setBy.get('micLock'))}</div>` },
  { name: 'Sound', title: 'Pick what you want to hear', html: () => `<h3>Speakers</h3>${speakerBlock()}<div class="setrows in">${settingRow(setBy.get('volume'))}</div><h3 style="margin-top:20px">Voice</h3>${voiceReady() ? `<p class="dim" style="margin-top:2px">Press the arrow to listen, and the name to pick it.</p>${byWho(S.voices.groups.flatMap(g => g.voices).slice(0, 18))}` : wait4('The voices show up here once their files are in.')}` },
  { name: 'Try it', title: 'Say “print labels”', html: () => voiceReady() ? `<p class="dim">Nothing is printed yet. This only shows whether OpenShip understands you.</p><div id="benchbox">${tryBox()}</div>` : wait4('To try it, the voice files have to be here.') },
  { name: 'Your address', title: 'Where do you ship from?', html: () => `<p class="dim">It goes on every label. Carriers want a phone number and an email too.</p>${inputs([['name', 'Name or shop'], ['phone', 'Phone'], ['street1', 'Street'], ['email', 'Email'], ['street2', 'Apt or suite'], ['city', 'City'], ['state', 'State'], ['zip', 'ZIP code']])}` },
  { name: 'Label printer', title: 'Pick your label printer', html: () => `<p class="dim">For shipping labels, 4 × 6 in. Put a label in, and print a test page.</p>${S.printers ? `<div class="setrows in">${settingRow(setBy.get('shipPrinter'))}</div><div class="acts"><button class="btn go" data-testpage${S.setup.printing ? ' disabled' : ''}>${S.setup.printing ? 'Printing…' : pref('shipPrinter') === 'pdf' || !S.printers.length ? 'Save a test page' : 'Print a test page'}</button></div>${S.setup.printed ? `<p class="good">${icon('check')}${S.printers.length && pref('shipPrinter') !== 'pdf' ? 'Sent. If it came out too small or crooked, check that the printer is set to 4 × 6 in.' : 'It is in your Downloads folder.'}</p>` : ''}` : '<p class="dim">Looking for printers…</p>'}` },
  { name: 'Your phone', title: 'Connect your phone', html: () => `<p class="dim">It shows your shop, reads bar codes with its camera, and can be your microphone. You can also do this later, under Settings, Devices.</p>${phonePanel()}` },
  { name: 'Start', title: 'Ready to pack', html: () => {
    const left = [!voiceReady() && !S.got && 'the voice files', !from().street1 && 'your address'].filter(Boolean), shop = S.orders.length > 0;
    return `<p>${shop ? 'Everything you picked counts right away.' : 'Connect your store, and its orders come in by themselves. Or look around first: nothing in the made-up shop is real, and you turn it off under Settings, Advanced.'}</p>${S.got ? `<p class="dim" style="margin-top:6px">The voice files go on downloading: <span class="setgot">${filesLine()}</span>.</p>` : ''}${left.length ? `<p class="dim" style="margin-top:6px">Left for later: ${left.join(' and ')}. Home reminds you.</p>` : ''}
      <div class="acts last">${shop ? '<button class="btn go" data-allset="">Open OpenShip</button>' : '<button class="btn go" data-allset="stores">Connect a store</button><button class="btn" data-allset="mockup">Look around in a made-up shop</button><button class="link" data-allset="">Just open OpenShip</button>'}</div>`;
  } },
];
// The phone brings its own voice, ears and way to print, so nothing about those has to be asked there.
const SHOWN = [...STEPS.keys()].filter(n => !ALONE || ![2, 3, 4, 7, 8].includes(n));
const LAST = STEPS.length - 1;
// The next step that way, over the ones that aren't shown.
const stepOn = (n, by) => SHOWN[Math.max(0, Math.min(SHOWN.length - 1, SHOWN.indexOf(n) + by))];
// Trying it: big and simple, since only one thing has to be said.
const tryBox = () => {
  const t = S.ears.tries[0], ok = S.ears.tries.find(t => /^Print the labels/.test(t.means));
  if (ok) return `<p class="yes">${icon('check')}<span>That works. It answered ${secondsOf(ok.ms)} after your last word.</span></p><div class="acts"><button class="btn" data-saymore>Do it again</button></div>`;
  return S.ears.bench ? `<div class="voicebar"><span class="mic on">${icon('mic')}</span><div class="lvl" role="presentation"><i id="lvl"></i></div></div><p class="line">“Print labels”</p>${t ? `<p>It heard “${esc(t.text)}”. ${t.did ? 'That is a command too, but another one.' : 'Try once more, a little louder.'}</p>` : '<p class="dim">Listening…</p>'}${woeLine(S.pack?.mic)}` : `<div class="acts"><button class="btn go" data-again${S.ears.starting ? ' disabled' : ''}>${S.ears.starting ? 'Getting ready…' : 'Start listening'}</button></div>`;
};
const heardInSetup = () => { put('#benchbox', tryBox()); if (S.ears.tries.some(t => /^Print the labels/.test(t.means))) { S.setup.did.add(5); put('#rail', rail()); S.ears.bench = false; invoke('bench', { on: false }); } };
const seeGot = () => { document.querySelectorAll('.setgot').forEach(e => { e.textContent = filesLine(); }); document.querySelectorAll('.setbar').forEach(e => { e.style.width = `${S.got[0] / S.got[1] * 100}%`; }); };

const rail = () => SHOWN.map((n, k) => [STEPS[n], n, k]).map(([s, n, k]) => `<li><button data-tostep="${n}"${n === S.setup.at ? ' aria-current="step"' : ''}>${S.setup.did.has(n) && n !== S.setup.at ? icon('check') : `<i>${k + 1}</i>`}<span>${s.name}</span></button></li>`).join('');
const gotLine = () => S.got ? `<div class="gotline"><div class="bar"><i class="setbar" style="width:${S.got[0] / S.got[1] * 100}%"></i></div><p class="dim sm">Voice files, <span class="setgot">${filesLine()}</span></p></div>` : '';
let boxAt = 0;
function drawSetup() {
  const p = S.setup, s = STEPS[p.at], a = document.activeElement, id = a?.closest?.('#setup') && a.id, sel = id && 'selectionStart' in a ? a.selectionStart : null, top = $('#setup .sbody')?.scrollTop || 0, same = p.shown === p.at;
  let e = $('#setup');
  if (!e) { e = document.createElement('div'); e.id = 'setup'; document.body.insertBefore(e, $('#dlg')); }
  document.body.classList.add('setting'); $('#app').inert = true; p.shown = p.at;
  e.className = same ? '' : 'new';
  e.innerHTML = p.at === 0 && p.phone ? `<div class="hello"><div class="bigbox">${LOGO}</div><div class="helloside"><h1>Bring your shop from your phone</h1><ol class="how"><li><span>In the app on your phone, press <b>More</b>, then <b>Move to a PC</b>, then <b>Scan the code</b>.</span></li><li><span>Point it at this code. Both have to be on the same Wi-Fi.</span></li></ol>${p.phone.code ? `<div class="qr">${p.phone.code}</div><p class="dim sm">If Windows asks whether to allow OpenShip on your network, press Allow.</p>` : `<p class="${p.phone.bad ? 'warn' : 'dim'}" style="margin-top:14px">${esc(p.phone.bad || 'One moment…')}</p>`}<div class="acts"><button class="btn" data-phonefirst="">Back</button>${p.phone.code ? '<button class="btn" data-phoneallow>My phone can’t reach it</button>' : ''}</div></div></div>`
    : p.at === 0 ? `<div class="hello"><div class="bigbox">${LOGO}</div><div class="helloside"><h1>Welcome to OpenShip</h1><p>A few steps, and you can pack hands-free. Leave out whatever you like. Everything can be changed later.</p>
      <label for="fr-name">What is your shop called?</label><input id="fr-name" data-from="name" value="${esc(from().name)}" autocomplete="off" placeholder="It goes on your labels"><div class="acts"><button class="btn go" data-onstep="1">Start</button><button class="btn" data-skipsetup>Skip setup</button></div>${ALONE || window.SAMPLE ? '' : '<p class="sm" style="margin-top:14px"><button class="link" data-phonefirst="1">My shop is on my phone</button></p>'}</div></div>`
    : `<div class="wiz"><aside><div class="brand">${LOGO}<b>OpenShip</b></div><ol id="rail">${rail()}</ol>${p.at === 2 ? '' : gotLine()}</aside><section class="panel"><div class="sbody"><p class="dim sm count">Step ${SHOWN.indexOf(p.at) + 1} of ${SHOWN.length}</p><h1>${s.title}</h1>${s.html()}</div><footer><button class="btn" data-onstep="-1">Back</button><button class="link dim sm" data-latersetup>Finish later</button><span class="grow"></span>${p.at < LAST ? `<button class="btn" data-skipstep>Skip this step</button><button class="btn go" data-onstep="1">Next</button>` : ''}</footer></section></div>`;
  pose(p.at ? 0 : boxAt);
  if (same) $('#setup .sbody')?.scrollTo(0, top);
  seeBars();
  const b = id && document.getElementById(id);
  if (b) { b.focus(); if (sel != null) try { b.setSelectionRange(sel, sel); } catch { /* not a text box */ } }
}
draw = (plain => () => S.setup ? drawSetup() : plain())(draw);

// The box opens once, and stays open until the first step is done.
function openBox() {
  boxAt = 0;
  if (calmly.matches) { boxAt = .4; return pose(boxAt); }
  const begun = performance.now() + 250, step = now => {
    if (S.setup?.at !== 0 || !$('#logo')) return;
    const t = Math.min(1, Math.max(0, now - begun) / 1300);
    pose(boxAt = .4 * (1 - (1 - t) ** 3));
    if (t < 1) requestAnimationFrame(step);
  };
  requestAnimationFrame(step);
}
// A new computer, or someone who was in the middle of it. Whoever already has something here isn't asked.
function openSetup() {
  if (S.far) return;
  const at = S.settings.setup, empty = !S.orders.length && !S.items.length && !S.trash.length && !S.settings.from && !Object.keys(S.settings).some(k => k.startsWith('since_'));
  if (location.hash === '#setup' || /^\d$/.test(at) || at == null && empty) beginSetup(+at || 0);
}
function beginSetup(at) {
  S.setup = { at: SHOWN.find(n => n >= at) ?? LAST, did: new Set([...Array(at).keys()].filter(n => n === 2 ? voiceReady() || S.got : n === 6 ? from().street1 : n === 8 ? S.link.seen.length : n !== 5)), bad: '' };
  drawSetup();
  if (!at) openBox(); else enterStep();
}
async function enterStep() {
  const p = S.setup, n = p.at;
  if ([3, 4].includes(n) || !S.voices) { S.voices = await invoke('voices'); if (S.setup?.at === n) drawSetup(); }
  if (n === 7 && !S.printers) { S.printers = await invoke('printers'); if (S.setup?.at === n) drawSetup(); }
  if (n === 8 && !S.link.begun && pref('phoneOff') !== '1') await openLink();
  if (n === 5 && voiceReady() && !S.ears.tries.length) await A.saymore();
}
async function toStep(n) {
  const p = S.setup;
  if (S.ears.bench) await A.bench('');
  Object.assign(p, { at: Math.max(0, Math.min(LAST, n)), printed: false });
  if (p.at === 5) S.ears.tries = [];
  if (p.at === 0) boxAt = .4;
  drawSetup();
  $('#setup .panel h1,#setup h1')?.scrollIntoView({ block: 'nearest' });
  await setting('setup', p.at);
  await enterStep();
}
async function endSetup(how) {
  if (S.ears.bench) await A.bench('');
  S.setup = null; S.ears.tries = [];
  $('#setup')?.remove(); document.body.classList.remove('setting');
  await setting('setup', how);
  draw(); hop();
}
Object.assign(A, {
  // Ticked off is only what was really done, not what was passed by.
  onstep(by) { const n = S.setup.at; if (+by > 0 && (n === 2 ? voiceReady() || S.got : n === 6 ? from().street1 : n === 8 ? S.link.seen.length : n !== 5)) S.setup.did.add(n); return toStep(stepOn(S.setup.at, +by)); },
  skipstep: () => toStep(stepOn(S.setup.at, 1)),
  tostep: n => toStep(+n),
  skipsetup: () => endSetup('done'),
  latersetup: () => endSetup(`later:${S.setup.at}`),
  async allset(what) {
    await endSetup('done');
    if (what === 'mockup') return A.mockup('1');
    await A.view(what === 'stores' ? 'stores' : 'home');
  },
  setupagain: () => beginSetup(0),
  // The shop began on a phone. The same code that links one also lets it move here (moving.js).
  async phonefirst(on) { const p = S.setup; p.phone = on ? {} : null; drawSetup(); if (!on) return; try { p.phone = await invoke('phone_on'); } catch (e) { p.phone = { bad: String(e) }; } if (S.setup === p) drawSetup(); },
  async getfiles() {
    if (S.got) return;
    S.setup.bad = ''; S.got = [0, (S.voices?.megabytes || 1) * 1e6];
    // It goes on beside the rest, so nothing here waits for it.
    invoke('voice_fetch').catch(e => { if (S.setup) S.setup.bad = String(e); say(String(e)); }).finally(async () => { S.got = null; S.voices = await invoke('voices'); if (S.voices.ready) S.setup ? S.setup.did.add(2) : say('The voice files are here.'); if (S.setup ? !S.ears.finding : calm()) draw(); if (S.setup?.at === 5) await A.saymore().catch(e => say(String(e))); });
    await toStep(S.setup.at === 2 ? 3 : S.setup.at);
  },
  saymore() { S.ears.tries = []; return A.bench('1'); },
  async testpage() {
    const p = S.setup; p.printing = true; p.printed = false; drawSetup();
    try { await invoke('test_page'); p.printed = true; } finally { p.printing = false; if (S.setup === p) drawSetup(); }
  },
  view: (plain => v => v === 'setup' ? beginSetup(+(S.settings.setup || '').split(':')[1] || 0) : plain(v))(A.view),
  // The box on the step for trying shows less than the one in Settings.
  bench: (plain => async on => { try { return await plain(on); } finally { if (S.setup) put('#benchbox', tryBox()); } })(A.bench),
});
document.addEventListener('change', e => { if (S.setup?.at === 7 && e.target.id === 'ship') { S.setup.printed = false; setTimeout(drawSetup); } });
// The shortcuts of the screens underneath mean nothing here. Enter goes on.
document.addEventListener('keydown', e => {
  if (!S.setup || S.dialog) return;
  if (e.key === 'Enter' && e.target.matches('#setup input:not([type=checkbox])')) { e.preventDefault(); A.onstep(1); }
  if (e.ctrlKey || e.metaKey || e.key === 'Escape' || e.key === 'Enter' && !e.target.matches('button')) e.stopImmediatePropagation();
}, true);
BLOCKS.push({ group: 'Updates and data', title: 'First setup', words: 'onboarding welcome again start wizard', html: () => `<div class="split"><div><h3>First setup</h3><p class="dim" style="margin-top:2px">Goes through ${ALONE ? 'colors, voice and address' : 'colors, microphone, speakers, address and printer'} once more. Nothing is lost.</p></div><button class="btn" data-setupagain>${ALONE ? 'Run it' : 'Run the setup again'}</button></div>` });
