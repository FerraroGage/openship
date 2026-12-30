// Packs the made-up shop with the voice, with stand-ins for the phone's and the browser's speech services.
// Usage: shop.mjs <page of the phone> <preview> <pictures>. NODE_MODULES says where playwright-core is.
import { browse } from './look.mjs';
import { mkdirSync } from 'fs';
const [, , phone, preview, out] = process.argv;
mkdirSync(out, { recursive: true });
let bad = 0;
const ok = (what, got, want) => { const good = typeof want === 'function' ? want(got) : JSON.stringify(got) === JSON.stringify(want); if (!good) bad++; console.log(good ? 'ok  ' : 'FAIL', what, good ? '' : JSON.stringify(got)); };
const b = await browse();
const open = async (url, size, before) => {
  const c = await b.newContext({ viewport: size, deviceScaleFactor: 2, hasTouch: size.width < 500, isMobile: size.width < 500 }), p = await c.newPage();
  p.on('pageerror', e => ok('no mistakes on the page', String(e), 'none'));
  await p.addInitScript(before); await p.goto(url); await p.waitForFunction('S.orders.length>0'); return p;
};
const until = (p, what, f) => p.waitForFunction(f, null, { timeout: 5000 }).then(() => ok(what, true, true), async () => ok(what, await p.evaluate('({said:window.said,saying:S.pack?.saying,heard:S.pack?.heard?.slice(0,2),voice:S.pack?.voice,listening:S.pack?.listening,trouble:S.pack?.trouble})'), 'in time'));

// The Android app
let p = await open(phone, { width: 390, height: 844 }, `
  window.said = []; window.does = []; window.may = true;
  window.Phone = { ownSay(t) { said.push(t); does.push('say'); clearTimeout(window.end); window.end = setTimeout(() => ownTalk({ said: true }), 30); }, ownHear() { does.push('hear'); }, ownHush() { clearTimeout(window.end); does.push('hush'); }, ownMic() { setTimeout(() => ownTalk({ mic: may, why: may ? '' : 'Not allowed.' }), 10); }, state: () => '{}', home() {} };
  window.hear = (...l) => ownTalk({ heard: l });`);
await p.evaluate(`A.packthese('all')`);
await until(p, 'it reads the first group and listens by itself', `said.length>0 && does.at(-1)==='hear' && S.pack.listening`);
await p.screenshot({ path: `${out}/phone-listening.png` });
const at = () => p.evaluate('S.pack.run.at'), last = () => p.evaluate('said.at(-1)');
await p.evaluate(`hear('some talk about lunch')`);
ok('other talk does nothing', [await at(), await p.evaluate('S.pack.heard[0].did')], [0, 'nothing']);
await p.evaluate(`hear('prince it', 'print it')`);
await until(p, '“print it” prints, also as the second guess', `S.pack.run.stops[0].labels==='practice' && /^Printing/.test(said.at(-1)) && !!document.querySelector('#paper')`);
await p.waitForTimeout(900); await p.screenshot({ path: `${out}/phone-printing.png` });
await p.evaluate(`hear('Next one please')`);
await until(p, '“next one please”', `S.pack.run.at===1 && S.pack.run.stops[0].done`);
await p.evaluate(`hear('how many are left')`); await until(p, 'how many are left', `/orders? left, in/.test(said.at(-1))`);
await p.evaluate(`hear('it weighs 2 pounds and 4 ounces')`); await until(p, 'the weight', `S.pack.run.stops[1].parcel.ounces===36 && /2 pounds and 4 ounces/.test(said.at(-1))`);
await p.evaluate(`hear('that is strong', 'thats wrong change weight to 22 lbs')`); await until(p, 'another weight, as the second guess', `S.pack.run.stops[1].parcel.ounces===352 && said.at(-1)==='22 pounds.'`);
await p.evaluate(`hear('change the box to 20 by 12 by 8')`); await until(p, 'another box', `S.pack.run.stops[1].carton.long===20 && /20 by 12 by 8/.test(said.at(-1))`);
await p.evaluate(`hear('undo that')`); await until(p, 'and back', `S.pack.run.at===1 && S.pack.run.stops[1].carton.long!==20 && S.pack.run.stops[1].parcel.ounces===352 && /^Back to/.test(said.at(-1))`);
await p.evaluate(`hear("what's the rate for this")`); await until(p, 'the rate, without a label', `/^\\$/.test(said.at(-1)) && S.pack.run.stops[1].labels==='no'`);
await p.evaluate(`hear('my dog weighs 20 pounds')`); await until(p, 'a dog is no box', `S.pack.run.stops[1].parcel.ounces===352 && S.pack.heard[0].did==='nothing'`);
await p.evaluate(`hear('where is it')`); await until(p, 'where it is', `/Aisle|:|don’t know/.test(said.at(-1))`);
await p.evaluate(`hear('go back')`); await until(p, 'go back', `S.pack.run.at===0`);
await p.evaluate(`hear('skip this one')`); await until(p, 'skip', `S.pack.run.at===1 && S.pack.run.stops[0].skipped`);
const n = await p.evaluate('said.length'); await p.evaluate(`hear('say that again')`); await until(p, 'say that again', `said.length===${n + 1} && /Group 2/.test(said.at(-1))`);
await p.evaluate(`hear('pause')`); await p.evaluate(`hear('next')`); ok('paused, “next” does nothing', await at(), 1);
await p.evaluate(`hear('keep going')`); await until(p, 'keep going', `S.pack.run.mode==='going'`);
await p.evaluate(`hear('hold this order')`); await until(p, 'on hold', `/on hold/.test(said.at(-1)) || /on hold/.test(S.pack.saying)`);
await p.evaluate(`does.length=0; hear('next')`); await p.waitForTimeout(200);
ok('it never listens while it talks', await p.evaluate(`does.join(' ')`), s => /say hear$/.test(s) && !/hear say/.test(s.replace(/hush /g, '')));
await p.evaluate(`ownTalk({off:true,why:'The service is gone.'})`); await until(p, 'it says why it stopped', `!S.pack.voice && document.body.innerText.includes('The service is gone.')`);
await p.evaluate(`may=false; A.listen('1')`); await until(p, 'without the microphone it reads, and says why', `S.pack.voice && !S.pack.listening && S.pack.trouble==='Not allowed.'`);
await p.evaluate(`invoke('pack_end')`); await until(p, 'it ends with the packing', `!S.pack.voice && !S.pack.run`);

// A browser
p = await open(preview, { width: 1280, height: 820 }, `
  window.said = [];
  Object.defineProperty(window, 'speechSynthesis', { value: { getVoices: () => [{ name: 'Google US English', lang: 'en-US', voiceURI: 'g' }, { name: 'Hans', lang: 'de-DE', voiceURI: 'h' }], cancel() {}, speak(u) { said.push(u.text); setTimeout(() => u.onend(), 30); } } });
  window.SpeechSynthesisUtterance = class { constructor(t) { this.text = t; } };
  window.SpeechRecognition = window.webkitSpeechRecognition = class { start() { window.ear = this; } abort() { this.onend?.(); } };
  window.hear = (...l) => { const e = ear; e.onresult({ results: [l.map(transcript => ({ transcript }))] }); e.onend(); };`);
await p.evaluate(`A.packthese('all')`); await p.waitForTimeout(150);
ok('a browser asks for nothing by itself', await p.evaluate('[said.length, !!window.ear, S.pack.voice]'), [0, false, false]);
await p.evaluate(`A.listen('1')`); await until(p, 'it reads and then listens', `said.length>0 && !!window.ear`);
await p.evaluate(`hear('print it')`); await until(p, '“print it” prints', `S.pack.run.stops[0].labels==='practice' && !!document.querySelector('#paper')`);
await p.screenshot({ path: `${out}/browser.png` });
await p.waitForTimeout(200); await p.evaluate(`ear.onerror({error:'not-allowed'}); ear.onend()`); await until(p, 'it says that the microphone isn’t allowed', `!S.pack.voice && /isn’t allowed/.test(S.pack.trouble)`);
await p.evaluate(`invoke('pack_end')`); await p.evaluate(`S.view='pack';S.voices=null;invoke('voices').then(v=>{S.voices=v;draw()})`); await p.waitForTimeout(300); await p.screenshot({ path: `${out}/browser-pack.png` });
await p.evaluate(`S.view='set';draw()`); await p.waitForTimeout(200);
await b.close();
console.log(bad ? `${bad} FAILED` : 'ALL GOOD'); process.exit(bad ? 1 : 0);
