'use strict';
// The voices in Settings: a list by where they come from, and every way to add one. voices.rs does the work.
DRAW.play = '<path d="M8 5.5v13l10.5-6.5z"/>';
const FROM = {
  // Only in the made-up shop on a phone or in a browser, which has no voices of ours.
  own: ['This device', 'The voices it already has.'],
  supertonic: ['Quick', 'They start at once.'],
  kokoro: ['More like a person', 'They take a little longer to begin.'],
  file: ['From a file', 'Ones you added.'],
  fish: ['Fish Audio', 'Online, with your own key.'],
  eleven: ['ElevenLabs', 'Online, with your own key.'],
  cartesia: ['Cartesia', 'Online, with your own key.'],
};
const OTHERS = ['eleven', 'cartesia'];
// Only what each service says about itself. When that changes, change it here and in docs/help.md.
const COSTS = {
  eleven: 'It uses up credits of your ElevenLabs plan. The free plan has 10,000 a month and isn’t for business use.',
  cartesia: 'It uses up one credit of your Cartesia plan for each letter. The free plan has 20,000 a month and isn’t for business use.',
};
const FISHES = [['s3-pro-free', 'Free', 'Costs nothing, with limits on fair use. Fish Audio allows free use for personal things only, not for a shop.'], ['s3-pro', 'Paid', '15 dollars for each million letters, from the credit on your account. For use in your shop.']];
const groupOf = id => S.voices.groups.find(g => g.id === id);
const seeVoices = async () => { S.voices = await invoke('voices'); };

const oneVoice = v => `<div class="vo"${v.id === S.voices.voice ? ' aria-current="true"' : ''}><button class="sq" data-playvoice="${esc(v.id)}" aria-label="Listen to ${esc(v.name)}">${icon('play')}</button><button class="nm2" data-voice="${esc(v.id)}" aria-pressed="${v.id === S.voices.voice}"><b>${esc(v.name)}</b>${v.about ? `<small>${esc(v.about)}</small>` : ''}</button>${v.id === S.voices.voice ? icon('check') : /^(supertonic|kokoro):/.test(v.id) ? '' : `<button class="sq" data-dropvoice="${esc(v.id)}" aria-label="Remove ${esc(v.name)}">${icon('close')}</button>`}</div>`;
// Three places to look: this computer, Fish Audio, and the other services. Each one keeps to its own tab.
S.vtab = ''; S.vwho = ''; S.fish = { q: '', tag: '', found: null, page: 1, more: false, busy: false, bad: '' };
const fromWhere = id => { const k = id.split(':')[0]; return k === 'fish' ? 'fish' : OTHERS.includes(k) ? 'more' : 'pc'; };
const voiceTab = () => S.vtab || fromWhere(S.voices.voice);
const allVoices = () => S.voices.groups.flatMap(g => g.voices);
const TAGS = [['', 'Popular'], ['female', 'Women'], ['male', 'Men'], ['calm', 'Calm'], ['deep', 'Deep'], ['energetic', 'Lively'], ['british', 'British']];
const moreBar = () => S.gotMore && S.got ? `<div class="vfrom"><p><b>Getting more voices</b></p><div class="bar"><i id="gotbar" style="width:${S.got[0] / S.got[1] * 100}%"></i></div><div class="split"><p class="dim sm" id="gottext">${Math.round(S.got[0] / 1e6)} of ${Math.round(S.got[1] / 1e6)} MB</p><button class="btn" data-stopget>Stop</button></div></div>` : '';
const pcVoices = () => {
  const more = groupOf('kokoro'), all = S.voices.groups.filter(g => fromWhere(g.id) === 'pc' && g.voices.length), who = all.some(g => g.voices.some(v => v.about === 'Woman'));
  return `${who ? `<div class="chips" role="group" aria-label="Which voices">${[['', 'All'], ['Woman', 'Women'], ['Man', 'Men']].map(([k, n]) => `<button data-vwho="${k}" aria-pressed="${S.vwho === k}">${n}</button>`).join('')}</div>` : ''}
    ${all.map(g => [g, g.voices.filter(v => !S.vwho || !who || v.about === S.vwho)]).filter(([, l]) => l.length).map(([g, l]) => `<div class="vfrom"><p><b>${FROM[g.id][0]}</b> <span class="dim sm">${FROM[g.id][1]}</span></p><div class="vgrid">${l.map(oneVoice).join('')}</div></div>`).join('')}
    ${moreBar()}<div class="acts">${more.linked || S.got || !more.megabytes ? '' : `<button class="btn go" data-morevoices>Get 8 more, ${more.megabytes} MB</button>`}<button class="btn" data-voicefile>Add from a file</button></div>`;
};
// A voice there that isn't kept yet looks like any other: the arrow plays it, and its name picks it.
const fishVoice = v => { const id = `fish:${v.id}`; return groupOf('fish').voices.some(x => x.id === id) ? '' : `<div class="vo"><button class="sq" data-playvoice="${esc(id)}" aria-label="Listen to ${esc(v.name)}">${icon('play')}</button><button class="nm2" data-fishpick="${esc(v.id)}"><b>${esc(v.name)}</b>${v.about ? `<small>${esc(v.about)}</small>` : ''}</button></div>`; };
const fishList = () => {
  const f = S.fish, fresh = (f.found || []).map(fishVoice).join('');
  return `${f.bad ? `<p class="warn" style="margin-top:12px">${esc(f.bad)}</p>` : ''}${f.found ? (fresh ? `<div class="vgrid">${fresh}</div>` : f.busy ? '' : `<p class="empty">${f.found.length ? 'You have all of these already.' : 'No voice like that.'}</p>`) : ''}${f.busy ? '<p class="dim sm" style="margin-top:10px">Looking…</p>' : f.more ? '<div class="acts"><button class="btn" data-fishmore>Show more</button></div>' : ''}`;
};
const fishTab = () => {
  const g = groupOf('fish'), now = S.settings.fishModel || FISHES[0][0], f = S.fish;
  if (!g.linked) return `<p class="dim" style="margin-top:12px">Thousands of voices that sound like people, with a free key of your own.</p>
    <ol class="how"><li><span>Open Fish Audio, sign up for free and make a key. <button class="btn go" data-page="fish">Open Fish Audio</button></span></li><li><span>Copy the key and paste it here. It connects by itself.</span></li></ol>
    <div class="f vfind"><label for="fishkey">Key</label><input id="fishkey" type="password" placeholder="Paste the key" autocomplete="off"><button class="btn" data-fishlink${f.busy ? ' disabled' : ''}>${f.busy ? 'Checking…' : 'Connect'}</button></div>${f.bad ? `<p class="warn" style="margin-top:12px">${esc(f.bad)}</p>` : ''}
    <p class="dim sm" style="margin-top:12px">${FISHES[0][2]} The paid model is for that. Under 18, you need a parent’s permission there.</p>`;
  return `${g.voices.length ? `<div class="vfrom"><p><b>Yours</b></p><div class="vgrid">${g.voices.map(oneVoice).join('')}</div></div>` : ''}
    <div class="vfrom"><p><b>Add one</b> <span class="dim sm">The arrow plays it. Press the name to use it.</span></p>
    <input id="fishq" type="search" placeholder="Search, or paste a voice’s link" aria-label="Search, or paste a voice’s link" value="${esc(f.q)}" autocomplete="off" spellcheck="false">
    <div class="chips" role="group" aria-label="Kinds of voices">${TAGS.map(([k, n]) => `<button data-fishtag="${k}" aria-pressed="${!f.q && f.tag === k}">${n}</button>`).join('')}</div><div id="fishlist">${fishList()}</div></div>
    <div class="vcost">${FISHES.map(([k, t, w]) => `<div class="ck"><input type="radio" name="fishmodel" id="fm-${k}" value="${k}"${now === k ? ' checked' : ''}><label for="fm-${k}"><b>${t}</b> <span class="dim sm">${w}</span></label></div>`).join('')}</div>
    <p class="dim sm" style="margin-top:10px">${SENT} Voices there are made by its users, so pick one whose owner agreed to it. <button class="link" data-unfish>Remove the key</button></p>`;
};
const SENT = 'What to pack is sent there to be read out. Sentences with a buyer’s name, address or order number never are: a voice on this computer says those, and steps in when the internet is slow.';
const moreVoices = () => OTHERS.map(k => { const g = groupOf(k); return `<div class="vfrom"><div class="split"><p><b>${FROM[k][0]}</b> <span class="dim sm">${FROM[k][1]}</span></p><button class="btn" data-service="${k}">${g.linked ? 'Add or change' : 'Connect'}</button></div>${g.voices.length ? `<div class="vgrid">${g.voices.map(oneVoice).join('')}</div>` : ''}</div>`; }).join('');
const voiceList = () => {
  const tab = voiceTab(), now = allVoices().find(v => v.id === S.voices.voice);
  return `<h3>Voices</h3><p class="dim" style="margin-top:2px">${now ? `<b style="color:var(--ink)">${esc(now.name)}</b> reads to you now. ` : ''}Press the arrow to listen, and a name to pick it.</p>
    <div class="tabs vtabs" role="group" aria-label="Where voices come from">${[['pc', 'This computer'], ['fish', 'Fish Audio'], ['more', 'Others']].map(([k, n]) => `<button data-vtab="${k}" aria-pressed="${tab === k}">${n}</button>`).join('')}</div>
    ${S.told ? `<p class="${S.told.ok ? 'dim' : 'warn'}" style="margin-top:12px" role="status">${esc(S.told.text)}</p>` : ''}<div id="vtab">${{ pc: pcVoices, fish: fishTab, more: moreVoices }[tab]()}</div>`;
};
BLOCKS.push({ group: 'Voice', title: 'Voices', top: true, words: 'voice speaker natural robotic kokoro piper fish audio elevenlabs cartesia key online add listen', when: voiceReady, html: () => voiceList() });

D.voicefile = d => `<h2>Add a voice from a file</h2><p style="margin-top:6px">OpenShip can use any Piper voice in English. There are many, and they are free to download. <button class="link" data-page="piper">See them</button></p>
  <ol class="how"><li><span>Open a voice there, and download the file that ends in <b>.onnx</b> and the one that ends in <b>.onnx.json</b>. Keep both in one folder.</span></li><li><span>Pick the .onnx file here. An archive that ends in .tar.bz2 works too.</span></li></ol>
  <p class="dim sm">Each voice has a page called MODEL_CARD that says what it may be used for. Some are not for business.</p>
  ${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}<div class="acts"><button class="btn go" data-addvoice="file"${d.busy ? ' disabled' : ''}>${d.busy ? 'Trying it out…' : 'Pick a file'}</button><button class="btn" data-addvoice="folder"${d.busy ? ' disabled' : ''}>Pick a folder</button><button class="btn" data-shut>Cancel</button></div>`;

const keyStep = d => `<p class="sm" style="margin-top:8px">Make a key on its site and paste it here. <button class="link" data-page="${d.which}">Get a key</button></p>
  <div class="f"><label for="k-key">Key</label><input id="k-key" data-key="key" type="password" value="${esc(d.typed.key || '')}" autocomplete="off"></div>`;
const foundRow = v => { const id = `${S.dialog.which}:${v.id}`, has = groupOf(S.dialog.which).voices.some(x => x.id === id); return `<div><span><b>${esc(v.name)}</b>${v.about ? ` <span class="dim sm">${esc(v.about)}</span>` : ''}</span>${has ? '<span class="dim sm">Added</span>' : `<button class="btn" data-keepvoice="${esc(v.id)}">Add</button>`}</div>`; };
const findStep = d => `<div class="f vfind"><label for="k-find">Find by name</label><input id="k-find" data-key="find" value="${esc(d.typed.find || '')}" placeholder="Leave empty to see some" autocomplete="off" spellcheck="false"><button class="btn go" data-findvoice${d.busy ? ' disabled' : ''}>Search</button></div>
  ${d.found ? `<div class="rows vfound">${d.found.map(foundRow).join('') || `<p class="empty">No voice is called that.</p>`}</div>` : ''}
  <div class="f vfind"><label for="k-paste">Voice ID</label><input id="k-paste" data-key="paste" value="${esc(d.typed.paste || '')}" placeholder="Paste the ID of a voice" autocomplete="off" spellcheck="false"><button class="btn" data-pastevoice${d.busy ? ' disabled' : ''}>Add</button></div>`;
D.service = d => {
  const linked = groupOf(d.which).linked;
  return `<h2>${FROM[d.which][0]}</h2><p class="dim" style="margin-top:6px">${SENT}</p><p class="sm" style="margin-top:8px">${COSTS[d.which]}</p>
  ${linked ? findStep(d) : keyStep(d)}
  ${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}
  <div class="acts">${linked ? '<button class="btn" data-shut>Done</button><span class="grow"></span><button class="btn" data-unservice>Remove the key</button>' : `<button class="btn go" data-linkservice${d.busy ? ' disabled' : ''}>${d.busy ? 'Checking…' : 'Connect'}</button><button class="btn" data-shut>Cancel</button>`}</div>`;
};
// Runs something for the open dialog, and shows in it what went wrong.
const inDialog = async f => {
  const d = S.dialog;
  d.busy = true; d.bad = ''; draw();
  try { await f(d); } catch (e) { d.bad = String(e); }
  d.busy = false;
  if (S.dialog === d) draw();
};
// Fish Audio. A new look takes the place of one that is still under way.
let looks = 0;
const seeFish = () => put('#fishlist', fishList());
const lookFish = async more => {
  const f = S.fish, n = ++looks;
  if (!more) { f.found = null; f.page = 1; } else f.page++;
  f.busy = true; f.bad = ''; seeFish();
  try {
    const l = await invoke('voice_search', { service: 'fish', name: f.q.trim(), tag: f.q.trim() ? '' : f.tag, page: f.page });
    if (n !== looks) return;
    f.found = more ? f.found.concat(l.filter(v => !f.found.some(x => x.id === v.id))) : l; f.more = l.length >= 30;
  } catch (e) { if (n === looks) f.bad = String(e); }
  if (n === looks) { f.busy = false; seeFish(); }
};
const keepFish = async (voice, name) => { const one = await invoke('voice_keep', { service: 'fish', voice, name }); await pickVoice(one.id); say(`${one.name} is your voice now.`); draw(); await A.playvoice(one.id); };
let typing = 0, voiceTries = 0;
document.addEventListener('input', guard(async e => {
  if (e.target.id === 'fishkey') { if (e.inputType === 'insertFromPaste' && e.target.value.trim().length > 15) await A.fishlink(); return; }
  if (e.target.id !== 'fishq') return;
  S.fish.q = e.target.value; clearTimeout(typing);
  for (const b of document.querySelectorAll('[data-fishtag]')) b.setAttribute('aria-pressed', !S.fish.q && b.dataset.fishtag === S.fish.tag);
  if (/fish\.audio|^\s*[0-9a-f]{32}\s*$/i.test(S.fish.q)) {
    const link = S.fish.q; S.fish.q = '';
    try { await keepFish(link, ''); } catch (x) { S.fish.q = link; S.fish.bad = String(x); seeFish(); }
  } else typing = setTimeout(lookFish, 400);
}));
document.addEventListener('keydown', guard(async e => { if (e.target.id === 'fishkey' && e.key === 'Enter') { e.preventDefault(); await A.fishlink(); } }));
const pickVoice = async id => { await setting('voice', id); await seeVoices(); };
document.addEventListener('change', guard(async e => { if (e.target.name === 'fishmodel') await setting('fishModel', e.target.value); }));
Object.assign(A, {
  async voice(id) { await pickVoice(id); draw(); await A.playvoice(id); },
  async playvoice(id) {
    const far = OTHERS.includes(id.split(':')[0]) || id.startsWith('fish:'), n = ++voiceTries;
    if (far || !S.pack?.voice) say('One moment…');
    S.told = null;
    // Why an online voice stays quiet stands on the page until the next try, because a toast is gone too soon.
    let told = null;
    try { const ms = await invoke('voice_try', { voice: id }); if (ms) told = { ok: true, text: `It works. The first sound came after ${round(ms / 1000, 1)} seconds.` }; } catch (e) { if (!far) throw e; told = { text: String(e) }; }
    // Someone who pressed another one meanwhile only wants to know about that one.
    if (n !== voiceTries || !far) return;
    S.told = told;
    if (told && !told.ok) say(told.text);
    draw();
  },
  async dropvoice(id) { await invoke('voice_drop', { id }); await seeVoices(); draw(); },
  async morevoices() {
    S.gotMore = true; S.got = [0, 1]; draw();
    try { await invoke('voice_more'); say('Eight more voices are ready.'); } finally { S.got = null; S.gotMore = false; await seeVoices(); draw(); }
  },
  voicefile() { S.dialog = { kind: 'voicefile', bad: '' }; draw(); },
  addvoice: kind => inDialog(async () => {
    const v = await invoke('voice_file', { folder: kind === 'folder' });
    if (!v) return;
    await pickVoice(v.id);
    S.dialog = null; draw(); say(`${v.name} is ready.`);
    await A.playvoice(v.id);
  }),
  vtab(k) { S.vtab = k; S.told = null; draw(); if (k === 'fish' && groupOf('fish').linked && !S.fish.found) return lookFish(); },
  vwho(k) { S.vwho = k; draw(); },
  async fishlink() {
    const key = $('#fishkey')?.value.trim(), f = S.fish;
    if (!key || f.busy) return;
    f.busy = true; f.bad = ''; draw();
    try { await invoke('voice_link', { service: 'fish', key }); await seeVoices(); } catch (e) { f.bad = String(e); } finally { f.busy = false; S.vtab = 'fish'; draw(); }
    if (groupOf('fish').linked) { say('Fish Audio is connected.'); await lookFish(); }
  },
  fishtag(k) { S.fish.tag = k; S.fish.q = ''; draw(); return lookFish(); },
  fishmore: () => lookFish(true),
  fishpick: id => keepFish(id, S.fish.found.find(v => v.id === id).name),
  async unfish() { await invoke('voice_unlink', { service: 'fish' }); S.settings = (await invoke('start')).settings; S.fish = { ...S.fish, found: null, bad: '', q: '' }; S.vtab = 'fish'; await seeVoices(); draw(); },
  service(which) { S.dialog = { kind: 'service', which, typed: {}, bad: '' }; draw(); },
  linkservice: () => inDialog(async d => { await invoke('voice_link', { service: d.which, key: d.typed.key || '' }); d.typed = {}; await seeVoices(); d.found = await invoke('voice_search', { service: d.which, name: '', tag: '', page: 1 }); }),
  findvoice: () => inDialog(async d => { d.found = await invoke('voice_search', { service: d.which, name: d.typed.find || '', tag: '', page: 1 }); }),
  keepvoice: id => inDialog(async d => { const v = d.found.find(x => x.id === id), one = await invoke('voice_keep', { service: d.which, voice: id, name: v.name }); await pickVoice(one.id); say(`${one.name} is added.`); await A.playvoice(one.id); }),
  pastevoice: () => inDialog(async d => { const one = await invoke('voice_keep', { service: d.which, voice: d.typed.paste || '', name: '' }); d.typed.paste = ''; await pickVoice(one.id); say(`${one.name} is added.`); await A.playvoice(one.id); }),
  async unservice() { await invoke('voice_unlink', { service: S.dialog.which }); S.settings = (await invoke('start')).settings; S.dialog = null; await seeVoices(); draw(); },
});
