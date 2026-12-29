'use strict';
// The voices in Settings: a list by where they come from, and every way to add one. voices.rs does the work.
DRAW.play = '<path d="M8 5.5v13l10.5-6.5z"/>';
const FROM = {
  // Only in the made-up shop on a phone or in a browser, which has no voices of ours.
  own: ['This device', 'The voices it already has.'],
  supertonic: ['Quick', 'On this computer. They start at once.'],
  kokoro: ['More like a person', 'On this computer. They take a little longer to begin.'],
  file: ['From a file', 'On this computer.'],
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
const voiceList = () => {
  const more = groupOf('kokoro');
  return `<div class="split"><h3>Voices</h3></div><p class="dim" style="margin-top:2px">Pick one, or press the arrow to listen first.</p>
    ${S.voices.groups.filter(g => g.voices.length).map(g => `<div class="vfrom"><div class="split"><p><b>${FROM[g.id][0]}</b> <span class="dim sm">${FROM[g.id][1]}</span></p>${online(g.id) ? `<button class="link dim sm" data-service="${g.id}">Add or change</button>` : ''}</div><div class="vgrid">${g.voices.map(oneVoice).join('')}</div></div>`).join('')}
    ${S.gotMore && S.got ? `<div class="vfrom"><p><b>Getting more voices</b></p><div class="bar"><i id="gotbar" style="width:${S.got[0] / S.got[1] * 100}%"></i></div><div class="split"><p class="dim sm" id="gottext">${Math.round(S.got[0] / 1e6)} of ${Math.round(S.got[1] / 1e6)} MB</p><button class="btn" data-stopget>Stop</button></div></div>` : ''}
    <div class="acts">${more.linked || S.got ? '' : `<button class="btn go" data-morevoices>Get more voices, ${more.megabytes} MB</button>`}<button class="btn" data-voicefile>Add from a file</button>${groupOf('fish').voices.length ? '' : '<button class="btn" data-service="fish">Use Fish Audio</button>'}<button class="btn" data-service="${OTHERS[0]}">Other services</button></div>`;
};
const online = id => id === 'fish' || OTHERS.includes(id);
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
  <div class="f vfind"><label for="k-paste">${d.which === 'fish' ? 'Link or ID' : 'Voice ID'}</label><input id="k-paste" data-key="paste" value="${esc(d.typed.paste || '')}" placeholder="${d.which === 'fish' ? 'Paste the link of a voice' : 'Paste the ID of a voice'}" autocomplete="off" spellcheck="false"><button class="btn" data-pastevoice${d.busy ? ' disabled' : ''}>Add</button></div>
  ${d.which === 'fish' ? '<p class="dim sm" style="margin-top:8px">Voices there are made by its users. Pick one whose owner agreed to it.</p>' : ''}`;
D.service = d => {
  const fish = d.which === 'fish', linked = groupOf(d.which).linked, now = S.settings.fishModel || FISHES[0][0];
  return `<h2>${fish ? 'Use Fish Audio' : 'Other services'}</h2>${fish ? '' : `<div class="tabs" style="margin:8px -4px 0">${OTHERS.map(k => `<button data-service="${k}" aria-pressed="${d.which === k}">${FROM[k][0]}</button>`).join('')}</div>`}
  <p class="dim" style="margin-top:6px">What to pack is sent there to be read out. Sentences with a buyer’s name, address or order number never are. A voice on this computer says those, and steps in when the internet is slow.</p>
  ${fish ? `<div class="vcost">${FISHES.map(([k, t, w]) => `<div class="ck"><input type="radio" name="fishmodel" id="fm-${k}" data-key="model" value="${k}"${now === k ? ' checked' : ''}><label for="fm-${k}"><b>${t}</b> <span class="dim sm">${w}</span></label></div>`).join('')}</div>` : `<p class="sm" style="margin-top:8px">${COSTS[d.which]}</p>`}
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
const pickVoice = async id => { await setting('voice', id); await seeVoices(); };
document.addEventListener('change', guard(async e => { if (e.target.name === 'fishmodel') await setting('fishModel', e.target.value); }));
Object.assign(A, {
  async voice(id) { await pickVoice(id); draw(); await A.playvoice(id); },
  async playvoice(id) { if (!S.pack?.voice) say('One moment…'); await invoke('voice_try', { voice: id }); },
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
  service(which) { S.dialog = { kind: 'service', which, typed: {}, bad: '' }; draw(); },
  linkservice: () => inDialog(async d => { await invoke('voice_link', { service: d.which, key: d.typed.key || '' }); d.typed = {}; await seeVoices(); d.found = await invoke('voice_search', { service: d.which, name: '' }); }),
  findvoice: () => inDialog(async d => { d.found = await invoke('voice_search', { service: d.which, name: d.typed.find || '' }); }),
  keepvoice: id => inDialog(async d => { const v = d.found.find(x => x.id === id), one = await invoke('voice_keep', { service: d.which, voice: id, name: v.name }); await pickVoice(one.id); say(`${one.name} is added.`); await A.playvoice(one.id); }),
  pastevoice: () => inDialog(async d => { const one = await invoke('voice_keep', { service: d.which, voice: d.typed.paste || '', name: '' }); d.typed.paste = ''; await pickVoice(one.id); say(`${one.name} is added.`); await A.playvoice(one.id); }),
  async unservice() { await invoke('voice_unlink', { service: S.dialog.which }); S.settings = (await invoke('start')).settings; S.dialog = null; await seeVoices(); draw(); },
});
