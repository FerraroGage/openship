'use strict';
// Microphones, speakers and “Try it out”, for Settings and for the first setup. sound.rs and bench.rs do the work.
const MIC_LINE = 'Print labels, and then the next one please';
S.ears = { bars: [], found: null, finding: false, bench: false, starting: false, tries: [] };
const soundName = (list, id) => list?.find(d => d.id === id)?.name;
const usualOf = list => list?.find(d => d.usual)?.name || '';
const woeLine = w => w?.woe ? `<p class="warn">${esc(w.woe)}${w.blocked ? ' <button class="link" data-page="micprivacy">Open the Windows setting</button>' : ''}</p>` : '';
// What goes wrong while the voice is off is seen in the list. While it is on, the PC says what it is doing about it.
const awayLine = (list, key, now) => {
  if (now?.woe) return woeLine(now);
  const id = pref(key), name = pref(`${key}Name`);
  if (!id || !list || list.some(d => d.id === id || d.name === name)) return '';
  return key === 'mic' ? `<p class="warn">${esc(name || 'The microphone you picked')} isn’t plugged in. ${pref('micLock') === '1' ? 'It is locked, so OpenShip waits for it.' : 'Until it is back, another one is used.'}</p>` : `<p class="warn">${esc(name || 'The device you picked')} isn’t plugged in. Until it is back, others are used.</p>`;
};
const deviceRow = (what, d, now, note, more = '') => `<button class="dev${d.gone ? ' gone' : ''}" data-${what}="${esc(d.id)}" aria-pressed="${now}"><span class="dot"></span><span class="nm3"><b>${esc(d.name)}</b><small>${esc(note)}</small></span>${more}</button>`;
// The one that is picked stands in the list while it is unplugged too.
const devicesOf = (list, key) => {
  const id = pref(key), name = pref(`${key}Name`), all = list || [], here = all.find(d => d.id === id) || all.find(d => name && d.name === name);
  return { all: id && !here ? [...all, { id, name: name || 'The one you picked', gone: true }] : all, now: here ? here.id : id };
};
const micNote = d => {
  const f = S.ears.found?.all.find(e => e.id === d.id), b = S.ears.bars.find(b => b.id === d.id);
  return d.gone ? 'Not plugged in' : b?.blocked ? 'Windows keeps it from this app' : f ? f.why : d.own ? 'Records what the computer plays' : d.call && b?.shut ? 'For phone calls. Only opened when it is needed' : d.usual ? 'The one Windows uses' : '';
};
const micRows = () => {
  const { all, now } = devicesOf(S.voices?.mics, 'mic'), usual = usualOf(S.voices?.mics);
  if (!S.voices) return '<p class="dim">Looking…</p>';
  if (!all.length) return '<p class="dim">No microphone is plugged in. It shows up here as soon as one is.</p>';
  return deviceRow('micpick', { id: '', name: 'Whichever Windows uses' }, !now, usual ? `Now ${usual}` : 'None right now') + all.map(d => deviceRow('micpick', d, d.id === now, micNote(d), d.gone ? '' : `<i class="lv" data-lv="${esc(d.id)}"><u></u></i>`)).join('');
};
const findBox = () => {
  const { finding, found } = S.ears, best = found?.best;
  if (finding) return `<div class="sayit" role="status"><p class="dim">Say this now, the way you talk while you pack:</p><p class="line">“${MIC_LINE}”</p></div>`;
  if (!found) return `<div class="acts"><button class="btn go" data-findmic>Find my microphone</button><span class="dim sm hintline">You say one sentence, and it picks the one that hears you best.</span></div>`;
  const kept = best && pref('micLock') === '1' && pref('mic') !== best.id;
  return `<div class="sayit" role="status">${best ? `<p><b>${esc(best.name)} hears you best.</b> ${esc(found.why)}</p>${kept ? `<p class="dim">${esc(pref('micName'))} stays in use, because it is locked.</p>` : ''}` : `<p>${esc(found.why)}</p>`}<div class="acts">${kept ? `<button class="btn go" data-micpick="${esc(best.id)}">Use ${esc(best.name)}</button>` : ''}${found.blocked ? '<button class="btn go" data-page="micprivacy">Open the Windows setting</button>' : ''}<button class="btn" data-findmic>Try again</button></div></div>`;
};
const micBlock = () => `<div id="mic-woe">${awayLine(S.voices?.mics, 'mic', S.pack?.mic)}</div><div class="devs" id="ears">${micRows()}</div><div id="findbox">${findBox()}</div>`;
const inBlock = name => SETTINGS.filter(e => e.block === name && usable(e)).map(settingRow).join('');
const speakerRows = () => {
  const { all, now } = devicesOf(S.voices?.speakers, 'speaker'), usual = usualOf(S.voices?.speakers);
  if (!S.voices) return '<p class="dim">Looking…</p>';
  if (!all.length) return '<p class="dim">No speakers are plugged in.</p>';
  return [{ id: '', name: 'Whichever Windows uses' }, ...all].map(d => deviceRow('speakerpick', d, d.id === now, d.gone ? 'Not plugged in' : d.id ? (d.usual ? 'The ones Windows uses' : '') : usual ? `Now ${usual}` : 'None right now', d.id === now && !d.gone ? icon('sound') : '')).join('');
};
DRAW.sound = '<path d="M5 9.5v5h3.5L13 18.5v-13L8.5 9.5zM16.5 9a4.5 4.5 0 010 6"/>';
const speakerBlock = () => `<div id="out-woe">${awayLine(S.voices?.speakers, 'speaker', S.pack?.speakers)}</div><div class="devs" id="outs">${speakerRows()}</div>`;

const secondsOf = ms => `${(ms / 1000).toFixed(ms < 9950 ? 1 : 0)} s`;
const tries = () => S.ears.tries.map(t => `<li class="${t.did ? 'did' : ''}"><b>“${esc(t.text)}”</b><span>${t.did ? icon('check') : ''}${esc(t.means)}${t.did || !t.text || S.setup ? '' : ` ${teachLink(t.text)}`}</span><span class="num dim">${t.ms === null ? '' : secondsOf(t.ms)}</span></li>`).join('') || '<li class="none dim">Nothing heard yet. Say “next one”, or “how many are left”.</li>';
const benchBox = () => S.ears.bench ? `<div class="voicebar"><span class="mic on">${icon('mic')}</span><div class="lvl" role="presentation"><i id="lvl"></i></div><button class="btn" data-bench="">Stop</button></div><ul class="tries" id="tries">${tries()}</ul><p class="dim sm">The time runs from your last word to the answer.</p>` : `<div class="acts"><button class="btn go" data-bench="1"${S.ears.starting ? ' disabled' : ''}>${S.ears.starting ? 'Getting ready…' : 'Start listening'}</button></div>`;

BLOCKS.push(
  { group: 'Voice', title: 'Microphone', top: true, words: 'mic headset input find lock boost louder quiet privacy unplugged', html: () => `<h3>Microphone</h3><p class="dim" style="margin-top:2px">Press one to use it. The bars show what each one hears right now.</p>${micBlock()}<div class="setrows in">${inBlock('Microphone')}</div>` },
  { group: 'Voice', title: 'Speakers', top: true, words: 'output headphones volume louder sound test', html: () => `<div class="split"><h3>Speakers</h3><button class="link dim sm" data-speakertest>Play a sentence</button></div><p class="dim" style="margin-top:2px">Press one to use it. It says a sentence, so that you hear it.</p>${speakerBlock()}<div class="setrows in">${inBlock('Speakers')}</div>` },
  { group: 'Voice', title: 'Try it out', words: 'test bench microphone understand hear time speed command', when: voiceReady, html: () => `<h3>Try it out</h3><p class="dim" style="margin-top:2px">Say anything. This shows what OpenShip hears and what it would do. No order is touched.</p><div id="benchbox">${benchBox()}</div>` },
);

const put = (id, html) => { const e = $(id); if (e && e.innerHTML !== html) e.innerHTML = html; };
// Only the parts about sound are drawn again, so that nothing jumps while someone types elsewhere.
function seeSound() {
  put('#mic-woe', awayLine(S.voices?.mics, 'mic', S.pack?.mic)); put('#out-woe', awayLine(S.voices?.speakers, 'speaker', S.pack?.speakers));
  put('#ears', micRows()); put('#outs', speakerRows());
}
const seeBars = () => { for (const e of document.querySelectorAll('[data-lv]')) { const b = S.ears.bars.find(b => b.id === e.dataset.lv); e.firstChild.style.transform = `scaleX(${b ? b.level : 0})`; } };
const idsOf = l => (l || []).map(d => d.id + d.usual).join();
let watching = false, beat = 0;
// While the list of microphones is on the screen, the PC keeps sending how loud each one is. It stops by itself a few
// seconds after nobody asks any more.
async function pulse() {
  if (S.far) return;
  const e = $('#ears'), r = e?.getBoundingClientRect(), near = !!e && !document.hidden && r.bottom > 0 && r.top < innerHeight;
  if (S.ears.bench && !$('#benchbox')) await A.bench('');
  if (++beat % 3 && near === watching) return;
  if (S.ears.bench) await invoke('bench', { on: true });
  if (!near && !watching && !$('#outs')) return;
  watching = near;
  const now = await invoke('sound_now', { watch: near });
  if (!S.voices || idsOf(now.mics) === idsOf(S.voices.mics) && idsOf(now.speakers) === idsOf(S.voices.speakers)) return;
  Object.assign(S.voices, now);
  if (S.ears.found) { S.ears.found = null; put('#findbox', findBox()); }
  seeSound();
}
setInterval(() => pulse().catch(() => {}), 1000);
listen('mics', e => { const was = S.ears.bars.map(b => b.id + b.shut + b.blocked).join(); S.ears.bars = e.payload; if (was !== e.payload.map(b => b.id + b.shut + b.blocked).join()) put('#ears', micRows()); seeBars(); });
listen('bench', e => { S.ears.tries = [e.payload, ...S.ears.tries].slice(0, 5); put('#tries', tries()); S.setup && heardInSetup(e.payload); });

Object.assign(A, {
  async micpick(id) {
    await setting('mic', id); await setting('micName', soundName(S.voices.mics, id) || '');
    // Nothing to hold on to: the one that Windows uses may change.
    if (!id && pref('micLock') === '1') { await setting('micLock', '0'); draw(); }
    seeSound(); put('#findbox', findBox());
  },
  async findmic() {
    S.ears.finding = true; S.ears.found = null; put('#findbox', findBox()); put('#ears', micRows());
    try {
      const f = S.ears.found = await invoke('mic_find');
      if (f.best && pref('micLock') !== '1') { await setting('mic', f.best.id); await setting('micName', f.best.name); }
    } finally { S.ears.finding = false; seeSound(); put('#findbox', findBox()); }
  },
  async speakerpick(id) { await setting('speaker', id); await setting('speakerName', soundName(S.voices.speakers, id) || ''); seeSound(); await A.speakertest(); },
  async speakertest() { if (voiceReady() && !S.pack?.voice) say('One moment…'); await invoke('speaker_test'); },
  async bench(on) {
    if (!on) { S.ears.bench = false; put('#benchbox', benchBox()); return invoke('bench', { on: false }); }
    if (S.ears.starting) return;
    S.ears.starting = true; S.ears.tries = []; put('#benchbox', benchBox());
    try { await invoke('bench', { on: true }); S.ears.bench = true; } finally { S.ears.starting = false; put('#benchbox', benchBox()); }
    if (!$('#benchbox')) await A.bench('');
  },
});
// Locking needs one to lock. When none was picked, it is the one in use now.
async function lockMic(v) {
  if (v === '1' && !pref('mic')) { const d = S.voices?.mics.find(d => d.id === S.pack?.mic?.id) || S.voices?.mics.find(d => d.usual) || S.voices?.mics[0]; if (d) await A.micpick(d.id); }
  seeSound(); put('#findbox', findBox());
}
