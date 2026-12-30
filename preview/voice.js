// The voice of the made-up shop. The real app brings its own, on the PC. Here the device does it: the Android app lends
// the phone's speech services (Own.java), and a browser has its own. It never listens while it talks.
window.OWN = (() => {
  const phone = window.Phone?.ownSay ? window.Phone : null, Ears = window.SpeechRecognition || window.webkitSpeechRecognition;
  const reads = !!phone || 'speechSynthesis' in window, hears = !!phone || !!Ears;
  // What to call back: heard(list of guesses), said(), level(0 to 1), stuck(why).
  let to = null, ear = null, asked = null, turn = 0;
  const english = () => speechSynthesis.getVoices().filter(v => /^en[-_]/i.test(v.lang)).sort((a, b) => /natural|premium|enhanced|google/i.test(b.name) - /natural|premium|enhanced|google/i.test(a.name));
  if (reads && !phone) speechSynthesis.getVoices();
  // A device doesn't say whose voice is whose, so the usual names have to do. The rest can be sorted by hand.
  const HERS = /\b(female|zira|jenny|aria|samantha|victoria|karen|moira|tessa|fiona|susan|hazel|michelle|ana|emma|ava|libby|sonia|natasha|clara|catherine|heera|neerja|allison|kate|serena|nicky|joelle|us english)\b/i, HIS = /\b(male|david|mark|george|james|guy|daniel|alex|fred|tom|eric|roger|steffan|christopher|andrew|brian|ryan|liam|william|aaron|rishi|ravi|richard|sean|thomas|oliver|arthur|evan|nathan)\b/i;
  const who = n => HERS.test(n) ? 'woman' : HIS.test(n) ? 'man' : '';
  // Part numbers are read one sign at a time.
  const aloud = t => t.replace(/\b(?=[a-z-]*\d)[a-z\d-]{5,}\b/gi, w => w.replace(/-/g, '').split('').join(' '));
  const hush = () => { turn++; if (phone) return phone.ownHush(); if (reads) speechSynthesis.cancel(); const e = ear; ear = null; e?.abort(); };
  window.ownTalk = t => {
    if ('mic' in t) { asked?.(t.mic ? '' : t.why); asked = null; return; }
    if ('level' in t) to?.level(t.level);
    else if (t.off) { const was = to; to = null; was?.stuck(t.why); }
    else if (t.said) to?.said();
    else if (t.heard) to?.heard(t.heard);
  };
  const WHY = { 'not-allowed': 'The microphone isn’t allowed here. Allow it for this page in your browser, then turn the voice on again.', 'service-not-allowed': 'This browser doesn’t let this page listen. The app does.', 'audio-capture': 'There is no microphone to listen with.', network: 'This browser’s speech service can’t be reached.' };
  return {
    reads, hears,
    about: phone ? 'In this made-up shop your phone’s own speech service does it. Linked to your PC, OpenShip itself listens and talks.' : hears ? 'In this preview your browser’s own speech service does it, so what you say may go to the browser’s maker. In the real app it stays on your PC.' : 'In this preview your browser reads out loud. This one can’t listen, so press the buttons. The real app can.',
    voices: () => phone || !reads ? [] : english().slice(0, 8).map(v => ({ id: `own:${v.voiceURI}`, name: v.name.replace(/^(Microsoft|Google) /, '').replace(/ Online \(Natural\).*| - English.*/, ''), about: '', who: who(v.name) })),
    /** Asks for the microphone if it is needed. What comes back is why it can't, or nothing. */
    open(listen, calls) { hush(); to = calls; return !listen || !phone ? Promise.resolve('') : new Promise(r => { asked = r; phone.ownMic(); }); },
    say(text, voice, speed) {
      hush(); const mine = turn;
      if (phone) return phone.ownSay(aloud(text));
      const u = new SpeechSynthesisUtterance(aloud(text)), all = english();
      u.lang = 'en-US'; u.voice = all.find(v => `own:${v.voiceURI}` === voice) || all[0] || null; u.rate = speed || 1;
      u.onend = u.onerror = () => { if (mine === turn) to?.said(); };
      speechSynthesis.speak(u);
    },
    hear() {
      if (phone) return phone.ownHear();
      if (!Ears) return;
      hush(); const e = ear = new Ears(); let got = [], bad = '';
      e.lang = 'en-US'; e.maxAlternatives = 5; e.continuous = false; e.interimResults = false;
      e.onspeechstart = () => to?.level(.5); e.onspeechend = () => to?.level(0);
      e.onresult = r => { got = [...r.results[0]].map(x => x.transcript); };
      e.onerror = x => { bad = WHY[x.error] || ''; };
      e.onend = () => { if (ear !== e) return; ear = null; if (bad) { const was = to; to = null; was?.stuck(bad); } else setTimeout(() => { if (to && !ear) to.heard(got); }, got.length ? 0 : 150); };
      try { e.start(); } catch { ear = null; to?.stuck(WHY['service-not-allowed']); }
    },
    close() { to = null; hush(); },
  };
})();
