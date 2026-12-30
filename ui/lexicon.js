'use strict';
// Which phrases count as a command. All of them stand in guide.js, and this switches some off. The setting wordsOff
// holds those, and words.rs leaves them alone. Nobody can add any here. A phrase with a number or a box in it counts for
// every number and every box. Looking for a part by its name can't be switched off.
DRAW.fold = '<path d="M6 9l6 6 6-6"/>';
const plainWords = s => s.toLowerCase().replace(/['’]/g, '').replace(/[^a-z0-9 ]/g, ' ').replace(/\s+/g, ' ').trim();
const wordsOff = () => { try { return new Set(JSON.parse(S.settings.wordsOff || '[]')); } catch { return new Set(); } };
const PHRASES = GUIDE.filter(([t]) => t !== 'Find something').flatMap(([, rows]) => rows).map(([a, what, more]) => ({ name: a, what, all: [a, ...more] }));
const offIn = (p, off) => p.all.filter(w => off.has(plainWords(w))).length;
const offSays = () => { const n = wordsOff().size; return n ? `${n} ${n === 1 ? 'phrase is' : 'phrases are'} off.` : 'All of them are on.'; };
D.wordsoff = d => { const off = wordsOff(); return `<div class="split"><h2>Words it listens for</h2><button class="btn sq" data-shut aria-label="Close">${icon('close')}</button></div><p class="dim" style="margin-top:4px">Turn off what you don’t want it to act on. The buttons on the page always work.</p>
  <ul class="onoff">${PHRASES.map(p => { const n = p.all.length, x = offIn(p, off), open = d.open === p.name; return `<li><button class="head" data-wordsof="${esc(p.name)}" aria-expanded="${open}"><b>${esc(p.name)}</b><span class="dim sm">${x === n ? 'Off' : x ? `${n - x} of ${n} on` : 'All on'}</span>${icon('fold')}</button>${open ? `<p class="dim sm">${esc(p.what)} ${x === n && p.name === 'Keep going' ? 'With all of these off, only the button ends a pause.' : ''}</p><div class="chips">${p.all.map(w => `<button data-wordflip="${esc(plainWords(w))}" aria-pressed="${!off.has(plainWords(w))}">${esc(w)}</button>`).join('')}</div><div class="acts">${x < n ? '<button class="btn" data-wordsall="off">Turn all off</button>' : ''}${x ? '<button class="btn" data-wordsall="on">Turn all on</button>' : ''}</div>` : ''}</li>`; }).join('')}</ul>${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}`; };
const keepOff = off => setting('wordsOff', JSON.stringify([...off]));
Object.assign(A, {
  wordsoff() { S.dialog = { kind: 'wordsoff', open: '' }; draw(); },
  wordsof(name) { S.dialog.open = S.dialog.open === name ? '' : name; draw(); },
  async wordflip(w) { const off = wordsOff(); off.delete(w) || off.add(w); await keepOff(off); draw(); },
  async wordsall(to) { const off = wordsOff(); for (const w of PHRASES.find(p => p.name === S.dialog.open).all) off[to === 'off' ? 'add' : 'delete'](plainWords(w)); await keepOff(off); draw(); },
});
BLOCKS.splice(BLOCKS.findIndex(b => b.title === 'What you can say') + 1, 0, { group: 'Listening', title: 'Words it listens for', top: true, at: 3, words: 'phrase command turn off disable mute unpause pause say listen', html: () => `<div class="split"><div><h3>Words it listens for</h3><p class="dim" style="margin-top:2px">Turn off the ones you don’t want. ${offSays()}</p></div><button class="btn" data-wordsoff>Choose</button></div>` });
