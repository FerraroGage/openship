'use strict';
// Somebody's own words for a command or a question. words.rs decides what is let in, and guide.js has the rest.
const MEANINGS = [['Print labels', 'Print the labels'], ['Next', 'Next one, this is packed'], ['Skip this one', 'Skip this one'], ['Go back', 'Go back'], ['Say that again', 'Read it out again'], ['Pause', 'Pause'], ['Keep going', 'Unpause and keep going'], ['Hold this order', 'Put the order on hold'], ['Cancel', 'Cancel'],
  ['Add them', 'Add the new orders'], ['Not now', 'Leave the new orders for later'], ['Where is it?', 'Say where it is'], ["What's in it?", 'Say what goes in the box'], ['Who is it for?', 'Say who it’s for'], ['How many are left?', 'Say how many are left'], ['How much is the label?', 'Look up the price'], ['Use the cheapest', 'Use the cheapest shipping'], ['Use the fastest', 'Use the fastest shipping'], ['What can I say?', 'Read out the commands']];
const ownWords = () => { try { return JSON.parse(S.settings.ownWords || '[]'); } catch { return []; } };
const meansIn = k => MEANINGS.find(m => m[0] === k)?.[1] || k;
const wordList = () => { const all = ownWords(); return all.length ? `<ul class="links whol">${all.map(w => `<li><div><b>“${esc(w.say)}”</b><p class="dim sm">${esc(meansIn(w.as))}</p></div><button class="link" data-wordgone="${esc(w.say)}">Remove</button></li>`).join('')}</ul>` : ''; };
D.mywords = d => `<h2>Your own words</h2><p class="dim" style="margin-top:4px">Pick what you want to say for something. The usual words keep working too.</p>${wordList()}
  <h3 style="margin-top:16px">Add one</h3>
  <div class="f"><label for="k-say">When I say</label><input id="k-say" data-key="say" maxlength="60" value="${esc(d.typed.say || '')}" placeholder="let’s rock" autocomplete="off"></div>
  <div class="f"><label for="k-as">Do this</label><select id="k-as" data-key="as">${MEANINGS.map(([k, t]) => `<option value="${esc(k)}"${k === (d.typed.as || 'Keep going') ? ' selected' : ''}>${esc(t)}</option>`).join('')}</select></div>
  ${S.far || !voiceReady() ? '' : S.ears.bench ? `<div class="voicebar" style="margin-top:12px"><span class="mic on">${icon('mic')}</span><div class="lvl" role="presentation"><i id="lvl"></i></div></div><p class="dim sm" style="margin-top:6px">Say it now. What it hears goes into the box above.</p>` : `<p class="sm" style="margin-top:12px"><button class="link" data-wordhear${S.ears.starting ? ' disabled' : ''}>${S.ears.starting ? 'Getting ready…' : 'Say it into the microphone instead'}</button></p>`}
  <p class="dim sm" style="margin-top:10px">Two or three words are heard best. Paying always keeps its own words.</p>
  ${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}<div class="acts"><button class="btn go" data-wordadd>Add it</button><button class="btn" data-shut>Done</button></div>`;
// Beside something that it heard and didn't know.
const teachLink = text => `<button class="link sm" data-teach="${esc(text)}">Teach it</button>`;
const hushBench = async () => { if (S.ears.bench) { S.ears.bench = false; await invoke('bench', { on: false }); } };
Object.assign(A, {
  mywords() { S.dialog = { kind: 'mywords', typed: {}, bad: '' }; draw(); if (!S.far) $('#k-say').focus(); },
  teach(t) { S.dialog = { kind: 'mywords', typed: { say: t.replace(/[.!?]+$/, '') }, bad: '' }; draw(); $('#k-as').focus(); },
  async wordhear() {
    const d = S.dialog; S.ears.starting = true; draw();
    try { await invoke('bench', { on: true }); S.ears.bench = true; } catch (e) { d.bad = String(e); } finally { S.ears.starting = false; }
    if (S.dialog !== d) return hushBench(); draw();
  },
  wordadd: () => inWindow(async d => {
    await invoke('word_add', { say: d.typed.say || '', means: $('#k-as').value }); S.settings = await invoke('start').then(s => s.settings); d.typed = { as: $('#k-as').value }; await hushBench();
  }),
  async wordgone(w) { await call('word_gone', { say: w }); S.settings = await invoke('start').then(s => s.settings); draw(); },
});
listen('bench', async e => { const d = S.dialog; if (d?.kind !== 'mywords' || !e.payload.text) return; d.typed.say = e.payload.text.replace(/[.!?]+$/, ''); d.typed.as = $('#k-as')?.value; await hushBench(); draw(); });
A.shut = (plain => async (...a) => { if (S.dialog?.kind === 'mywords') await hushBench(); return plain(...a); })(A.shut);
BLOCKS.splice(BLOCKS.findIndex(b => b.title === 'What you can say') + 1, 0, { group: 'Voice', title: 'Your own words', top: true, words: 'custom phrase alias teach add command unpause say listen', html: () => `<div class="split"><div><h3>Your own words</h3><p class="dim" style="margin-top:2px">${ownWords().length ? `${esc(andList(ownWords().slice(0, 3).map(w => `“${w.say}”`)))}${ownWords().length > 3 ? ` and ${ownWords().length - 3} more` : ''}.` : 'Teach it what you want to say, like “let’s rock” to keep going.'}</p></div><button class="btn" data-mywords>${ownWords().length ? 'Change' : 'Add one'}</button></div>` });
