'use strict';
// OpenShip on a phone without a PC. The program runs in the app itself (src-tauri/src/alone.rs) and asks this page for
// what only the phone can do: to talk and listen, to pick a file, to print, to save and to open a page. The Android app
// does those (Phone in Main.java). In a plain browser, which only the tests use, the browser does what it can.
if (ALONE) {
  const phone = window.Phone?.ownSay ? window.Phone : null, voice = { on: false, ears: false, busy: false, n: 0 };
  const told = what => invoke('own_told', what).catch(() => {}), news = (what, f) => window.__TAURI__.event.listen(what, e => f(e.payload));
  // It never listens while it talks.
  const hear = () => { if (voice.on && voice.ears && !voice.busy) phone?.ownHear(); };
  const quiet = () => { voice.n = 0; voice.busy = false; phone?.ownHush(); };
  news('own-on', e => { Object.assign(voice, { on: true, ears: false, busy: false }); if (e.listen) phone ? phone.ownMic() : told({ stuck: 'This browser can’t listen. Press the buttons, or type.' }); });
  news('own-off', () => { Object.assign(voice, { on: false, ears: false }); phone ? phone.hush() : quiet(); });
  news('own-hush', () => { quiet(); hear(); });
  news('own-say', e => { voice.busy = true; voice.n = e.n; phone ? phone.ownSay(e.text, e.speed) : setTimeout(() => window.ownTalk({ said: true })); });
  news('own-chime', () => {
    const c = S.chimes ||= new AudioContext(), o = c.createOscillator(), g = c.createGain(), t = c.currentTime;
    o.frequency.value = 880; g.gain.setValueAtTime(.12, t); g.gain.exponentialRampToValueAtTime(.001, t + .12); o.connect(g).connect(c.destination); o.start(t); o.stop(t + .13);
  });
  // What became of it.
  window.ownTalk = t => {
    if ('level' in t) { const l = $('#lvl'); if (l) l.style.transform = `scaleX(${Math.min(1, t.level * 1.7)})`; return; }
    if ('mic' in t) { voice.ears = !!t.mic; if (!t.mic) return told({ stuck: t.why }); return hear(); }
    // The app was left, or the phone can't go on.
    if (t.off) { Object.assign(voice, { ears: false, busy: false }); return t.why ? told({ stuck: t.why }) : invoke('voice_off'); }
    if (t.said) { voice.busy = false; told({ said: voice.n }); return hear(); }
    if (t.heard) { if (t.heard.length) told({ heard: t.heard }); hear(); }
  };

  const link = name => `file/${encodeURIComponent(name)}`;
  const saveHere = name => { const a = Object.assign(document.createElement('a'), { href: link(name), download: name }); a.click(); };
  news('own-file', f => {
    if (!phone) { saveHere(f.name); return say(`Saved: ${f.name}`); }
    f.print ? phone.ownPrint(f.name) : phone.ownKeep(f.name);
  });
  // What the app says once a file is there, or why it isn't.
  window.ownSaid = text => say(text);
  news('own-open', url => phone ? phone.ownOpen(url) : window.open(url, '_blank', 'noopener'));
  news('own-pick', e => {
    const i = Object.assign(document.createElement('input'), { type: 'file', accept: e.fits.map(f => `.${f}`).join() });
    // Android knows few kinds of files by their ending, and would leave the right one gray.
    if (phone && !e.fits.includes('png')) i.accept = '';
    i.oncancel = () => invoke('own_unpicked');
    i.onchange = async () => {
      const f = i.files[0];
      if (!f) return invoke('own_unpicked');
      const a = await fetch(`file?name=${encodeURIComponent(f.name)}`, { method: 'POST', body: f }).catch(() => null);
      if (!a?.ok) { invoke('own_unpicked'); say(a?.status === 413 ? 'That file is too large.' : 'That file can’t be opened.'); }
    };
    i.click();
  });

  // Settings that only a PC has: its printers, microphones, speakers, monitors, scale and link.
  const GONE = ['shipPrinter', 'printer', 'scale', 'bigScreen', 'micLock', 'boost', 'volume', 'auto', 'phoneStay', 'phoneAddresses', 'phonePays', 'phoneFind', 'devicesTab'];
  for (let n = SETTINGS.length; n--;) if (GONE.includes(SETTINGS[n].key)) SETTINGS.splice(n, 1);
  BLOCKS.splice(0, BLOCKS.length, ...BLOCKS.filter(b => !['Microphone', 'Speakers', 'Voices', 'Voice files', 'Version'].includes(b.title)));
  Object.assign(setBy.get('speed'), { block: 'The phone’s voice', help: '' });
  BLOCKS.push(
    { group: 'Voice', title: 'The phone’s voice', top: true, at: 1, words: 'woman man speaker speed voices', html: () => `<div class="split"><h3>The phone’s voice</h3><button class="link dim sm" data-speakertest>Play a sentence</button></div><p class="dim" style="margin-top:2px">Your phone reads and listens with its own speech service. Pick another voice in the phone’s settings. On a PC, OpenShip has voices of its own.</p>${phone ? '<div class="acts"><button class="btn" data-phonevoices>Pick a voice</button></div>' : ''}<div class="setrows in">${inBlock('The phone’s voice')}</div>` },
    { group: 'Updates and data', title: 'Version', top: true, words: 'update new release', html: () => `<p>This is version ${esc(S.version)}. <span class="dim">The app updates by itself.</span></p>` },
  );
  Object.assign(A, {
    phonevoices: () => phone.ownVoices(),
    // Nothing here has other windows or another phone.
    monitors() {}, phone() {},
  });
}
