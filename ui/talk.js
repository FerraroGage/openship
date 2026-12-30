'use strict';
// Phones: talking through the phone, and getting there. In the Android app the phone becomes the PC's microphone and
// speaker: Talk.java sends the sound, and afar.rs takes it in. A browser may not use the microphone over a link like
// this one, so there the phone can only read out loud.
S.talk = { on: false, busy: false, why: '', level: 0 };
S.aloud = false; S.met = false;
const talks = () => S.far && !!window.Phone?.talk, reads = () => S.far && !talks() && 'speechSynthesis' in window;
const APK = 'https://github.com/FerraroGage/openship/releases/latest/download/OpenShip.apk';
const who = Array.from(crypto.getRandomValues(new Uint8Array(8)), b => b.toString(16).padStart(2, '0')).join('');

const talkButton = () => talks() ? `<button class="btn${S.talk.on ? '' : ' go'}" data-talk="${S.talk.on ? '' : '1'}"${S.talk.busy ? ' disabled' : ''}>${icon('mic')}${S.talk.busy ? 'Starting…' : S.talk.on ? 'Stop talking' : 'Talk through this phone'}</button>`
  : reads() ? `<button class="btn" data-aloud aria-pressed="${S.aloud}">${icon('mic')}${S.aloud ? 'Stop reading' : 'Read out loud'}</button>` : '';
const talkBar = () => `<div class="talkbar">${S.talk.on ? `<span class="mic on">${icon('mic')}</span><div class="lvl" role="presentation"><i id="lvl"></i></div>` : ''}${talkButton()}</div>${S.talk.why ? `<p class="warn" style="margin-top:10px">${esc(S.talk.why)}</p>` : ''}`;
// On the Pack page, before packing starts.
const talkPanel = () => talks() || reads() ? `<section class="panel keep"><h2>Pack with your voice</h2><p class="dim" style="margin-top:4px">${talks() ? 'This phone becomes the microphone and the speaker. The PC does the listening, so nothing leaves your own Wi-Fi.' : onAndroid() ? 'This phone can read out what to pack. To talk to it too, use the OpenShip app.' : 'This phone can read out what to pack, and you press the buttons. The microphone at the PC works too.'}</p>${talkBar()}</section>` : '';

const speakOut = t => { if (!reads()) return; speechSynthesis.cancel(); if (t) speechSynthesis.speak(new SpeechSynthesisUtterance(t)); };
let spoken = '';
const sayNew = t => { if (S.aloud && t !== spoken) speakOut(t); spoken = t; };
const quietTalk = why => { const was = S.talk.on || S.talk.busy; S.talk = { on: false, busy: false, why: why || '', level: 0 }; if (was) invoke('phone_voice', { who, name: '', on: false }).catch(() => {}); if (calm() || S.view === 'pack') draw(); };
// The app tells what became of it.
window.phoneTalk = async t => {
  if ('level' in t) { S.talk.level = t.level; const l = $('#lvl'); if (l) l.style.transform = `scaleX(${Math.min(1, t.level * 1.7)})`; return; }
  if (t.mic === false || t.off) return quietTalk(t.why);
  if (!t.mic || !S.talk.busy) return;
  try {
    await invoke('phone_voice', { who, name: t.name || '', on: true });
    S.talk = { on: true, busy: false, why: '', level: 0 };
    window.Phone.talk(who); draw();
    if (S.pack?.run) await invoke('pack_do', { what: 'repeat' });
  } catch (e) { quietTalk(String(e)); }
};
Object.assign(A, {
  talk(on) { if (!on) { window.Phone.hush(); return quietTalk(); } S.talk = { on: false, busy: true, why: '', level: 0 }; draw(); window.Phone.mic(); },
  aloud() { S.aloud = !S.aloud; speakOut(S.aloud ? S.pack?.saying || 'I read out what to pack.' : ''); draw(); },
  noapp() { localStorage.noapp = '1'; appBar(); },
  async phoneallow() { await invoke('phone_allow'); say('Windows lets your phone in now. Scan the code again.'); },
});

// Android browsers get one quiet line about the app. Apple phones never do, because there is none for them.
const appBar = () => {
  const b = $('#getapp');
  if (!onAndroid() || localStorage.noapp) return b?.remove();
  if (!b) document.body.insertAdjacentHTML('afterbegin', `<div id="getapp"><span>To talk through this phone, use the app.</span><a href="${esc(inApp())}">Open</a><a href="${APK}">Get it</a><button data-noapp aria-label="Close">${icon('close')}</button></div>`);
};
