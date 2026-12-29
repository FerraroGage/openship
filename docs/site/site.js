'use strict';
// The box opens once when the page does, and puts the parts away.
const wait = ms => new Promise(r => setTimeout(r, ms));
(async () => {
  await wait(500); Box.start();
  for (let n = 1; n <= 7; n++) { Box.progress(n / 7); await wait(420); }
  await Box.finish();
})();

// What fits this device comes first. The others stay, because this can be wrong.
const ua = navigator.userAgent, $ = s => document.querySelector(s);
const kind = /Android/.test(ua) ? 'droid' : /iPhone|iPad|iPod/.test(ua) || /Macintosh/.test(ua) && navigator.maxTouchPoints > 1 ? 'web' : /Windows/.test(ua) ? 'win' : '';
if (kind) $('#' + kind).classList.add('first');
if (kind === 'win' || kind === 'droid') { const from = $(`#${kind} .go`); $('#get').href = from.href; $('#get').textContent = from.textContent; }
else if (kind !== 'web') $('#mac').hidden = false;

// The conversation, read out. Each line lights up while it is said: these are the seconds at which they start.
const STARTS = [0, 8.8, 9.9, 17.4, 18.8], play = $('#play'), sound = $('#sound'), list = $('.talk ol'), text = play.querySelector('span').textContent;
play.hidden = false;
play.onclick = () => { if (sound.paused) { sound.currentTime = 0; sound.play(); } else sound.pause(); };
const show = () => {
  const on = !sound.paused && !sound.ended;
  play.querySelector('span').textContent = on ? 'Stop' : text; list.classList.toggle('on', on);
  [...list.children].forEach((li, n) => li.classList.toggle('now', on && sound.currentTime >= STARTS[n] && !(sound.currentTime >= STARTS[n + 1])));
};
for (const e of ['play', 'pause', 'ended', 'timeupdate']) sound.addEventListener(e, show);
