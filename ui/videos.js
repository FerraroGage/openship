'use strict';
// "How to install it" on the page of a part: up to three videos from YouTube, one of which can be picked. videos.rs finds
// them and says what may be kept. A video opens in the browser, never in here. Also the window with more pictures.
S.how = { id: 0, now: null, busy: '', bad: '' };
S.vids = null;
const lasts = n => n > 0 ? `${n >= 3600 ? `${Math.floor(n / 3600)}:${String(Math.floor(n % 3600 / 60)).padStart(2, '0')}` : Math.floor(n / 60)}:${String(n % 60).padStart(2, '0')}` : '';
// YouTube's own icon, which has to stand with what comes from there. Until it is here there is a plain mark.
const YT = '<span class="ytm" data-pic="icon:youtube" aria-hidden="true"><i></i></span>';
// On a linked phone the browser of that phone opens it, everywhere else the app opens one.
const outTo = (url, vid, html, cls = 'btn') => S.far ? `<a class="${cls}" href="${esc(url)}" target="_blank" rel="noopener">${html}</a>` : `<button class="${cls}" data-vidopen="${esc(vid)}">${html}</button>`;
const sureOf = (c, o) => !c.no ? c.picked ? '' : 'Same kind of part' : bare(c.no) === bare(o.partNo) ? 'Has this part number' : `Has its other number ${c.no}`;
const vidRow = (c, o) => {
  const sure = sureOf(c, o), about = [c.channel, lasts(c.secs)].filter(Boolean).map(esc).join(', ');
  return `<li${c.picked ? ' class="mine"' : ''}><span class="vpic">${c.pic ? `<img src="${c.pic}" alt="" draggable="false">` : YT}</span><div><p class="vt">${c.title ? esc(c.title) : c.picked ? 'The video you picked' : 'A video on YouTube'}</p>${about ? `<p class="dim sm">${about}</p>` : ''}
    ${c.picked || sure ? `<p class="vtag">${c.picked ? `<b class="on">${icon('check')}Picked</b>` : ''}${sure ? `<span${c.no ? ' class="vsure"' : ''}>${esc(sure)}</span>` : ''}</p>` : ''}</div>
    <div class="acts">${outTo(c.url, c.vid, 'Watch')}${S.far ? '' : c.picked ? `<button class="btn" data-vidfree="${c.vid}">Don’t use it</button>` : `<button class="btn" data-viduse="${c.vid}">Use this one</button><button class="btn" data-vidno="${c.vid}">Not this one</button>`}</div></li>`;
};
const howIn = o => {
  const h = S.how, n = h.id === o.id ? h.now : null;
  if (!n) return `<p class="dim">${h.bad ? esc(h.bad) : 'One moment…'}</p>`;
  const sure = n.list.some(c => c.no || c.picked), none = n.list.length ? '' : `<p class="dim">${h.busy === 'find' ? 'Looking…' : n.looked ? 'No video found for this part.' : S.far ? 'No video yet.' : 'No video yet. Look on YouTube, and paste the link of a good one here.'}</p>`;
  return `${n.list.length ? `<ul class="vids">${n.list.map(c => vidRow(c, o)).join('')}</ul>` : none}${n.list.length && !sure ? '<p class="dim sm">None of these has the number of this part, so watch it before you pick it.</p>' : ''}
    ${h.bad ? `<p class="warn" style="margin-top:12px">${esc(h.bad)}</p>` : ''}
    ${h.paste ? `<div class="vpaste"><label for="vidlink">Link to the video</label><input id="vidlink" value="${esc(h.link || '')}" placeholder="https://youtu.be/…" autocomplete="off" spellcheck="false"><button class="btn go" data-vidadd${h.busy ? ' disabled' : ''}>${h.busy === 'add' ? 'Checking…' : 'Use it'}</button><button class="btn" data-vidpaste="">Cancel</button></div>` : ''}
    <div class="acts">${outTo(n.search, '', `${YT}Look on YouTube`)}${S.far ? '' : `${h.paste ? '' : '<button class="btn" data-vidpaste="1">Paste a link</button>'}${n.key ? `<button class="btn" data-vidfind${h.busy ? ' disabled' : ''}>${h.busy === 'find' ? 'Looking…' : n.looked ? 'Look again' : 'Find videos'}</button>` : ''}`}</div>`;
};
const howPart = o => {
  if (S.how.id !== o.id) { S.how = { id: o.id, now: null, busy: '', bad: '' }; setTimeout(() => seeHow(o.id)); }
  return `<div id="how">${howIn(o)}</div>`;
};
const HOWTIP = 'Videos from YouTube. The one you pick can go to buyers with the shipping mail and stands beside the part while you pack. The labels “Has this part number” and “Same kind of part” come from OpenShip, not from YouTube.';
const drawHow = () => { const e = $('#how'), o = find(S.how.id); if (!e || !o || S.view !== 'part' || S.item !== o.id) return; const t = document.createElement('div'); t.innerHTML = howIn(o); morphInto(e, t); };
// Not in line with the other calls, because some of these wait for the web.
const askHow = async (id, busy, name, args) => {
  const h = S.how; if (h.id !== id) return;
  Object.assign(h, { busy, bad: '' }); drawHow();
  try { const v = await invoke(name, { id, ...args }); if (S.how === h) { h.now = v; h.paste = false; h.link = ''; } const i = find(id); if (i) i.video = v.list.find(c => c.picked)?.vid || ''; return v; }
  catch (e) { if (S.how === h) h.bad = String(e); }
  finally { h.busy = ''; drawHow(); }
};
const seeHow = async id => {
  const v = await askHow(id, '', 'videos_now', {}), one = v?.list.find(c => c.picked);
  // What YouTube says is only kept for four weeks. The title of a picked one is asked for again when somebody looks.
  if (one && !one.title && !S.far) { try { const n = await invoke('video_again', { id }); if (S.how.id === id) { S.how.now = n; drawHow(); } } catch { /* it is still the same video */ } }
};
const FITS = name => name ? `How it fits: ${esc(name)}` : 'How it fits';
// While packing: only for a part that has a picked one.
const fitLink = (item, name = '') => { const i = item && find(item); return i?.video ? S.far ? `<a class="link fitl" href="https://www.youtube.com/watch?v=${esc(i.video)}" target="_blank" rel="noopener">${FITS(name)}</a>` : `<button class="link fitl" data-fit="${i.id}">${FITS(name)}</button>` : ''; };
listen('videos', e => { if (S.view === 'part' && S.item === e.payload && !S.how.paste) seeHow(e.payload); });

// The key, in Settings
const seeVids = async () => { try { S.vids = await invoke('video_state'); } catch { return; } if (S.view === 'set') draw(); };
const KEYSTEPS = 'It’s free, and takes about five minutes. 1. Press Open Google and sign in. If it asks, make a project with any name. 2. Press Enable under YouTube Data API v3. 3. Press Open the keys, then Create credentials, API key. If it asks what the key is for, pick YouTube Data API v3. 4. Copy the key and paste it here. The key is only for you, so don’t give it to anyone.';
const vidKey = () => {
  const v = S.vids, d = S.vidkey ||= { key: '', bad: '', busy: false };
  if (!v) return '<p class="dim">One moment…</p>';
  return v.linked ? `<p class="vkey">${ok('Connected')}<span class="dim">${v.used} of ${v.most} searches used today</span></p>${v.woe ? `<p class="warn" style="margin-top:10px">${esc(v.woe)}</p>` : ''}<div class="acts"><button class="btn" data-viddrop>Remove the key</button></div>`
    : `<div class="acts" style="margin-top:8px"><button class="btn" data-page="youtubeapi">Open Google</button><button class="btn" data-page="googlekeys">Open the keys</button></div><div class="vpaste"><label for="vidk">Google key</label><input id="vidk" type="password" value="${esc(d.key)}" autocomplete="off" spellcheck="false"><button class="btn go" data-vidkeep${d.busy ? ' disabled' : ''}>${d.busy ? 'Checking…' : 'Connect'}</button></div>${d.bad ? `<p class="warn" style="margin-top:10px">${esc(d.bad)}</p>` : ''}`;
};
BLOCKS.push({ group: 'Products', title: 'Install videos', more: true, words: 'youtube video how to install key google api tutorial', when: () => !S.far, html: () => {
  if (!S.vids && !S.vidsAsked) { S.vidsAsked = true; setTimeout(seeVids); }
  return `<div class="headed"><h3>Install videos</h3>${tip(KEYSTEPS)}</div><p class="dim">${S.vids?.linked ? 'OpenShip looks for videos by itself, for what sells and what is new first.' : 'With a free Google key, OpenShip finds videos for your parts by itself. Without one, you paste the links.'}</p>${S.vids?.linked ? `<div class="setrows in">${settingRow(setBy.get('videos'))}</div>` : ''}<div id="vidkey">${vidKey()}</div>
    <p class="dim sm" style="margin-top:12px">Videos come from YouTube, so <button class="link" data-page="youtubeterms">YouTube’s terms</button> and <button class="link" data-page="googleprivacy">Google’s privacy policy</button> count when you use this. What YouTube says about a video is kept for four weeks at most.</p>`;
} });

// More pictures
D.pics = d => `<h2>Pick a picture</h2><p class="dim" style="margin-top:4px">${d.list ? d.list.length ? 'Each of these names the part by one of its numbers. Press the one you want.' : 'Nothing else was found under the numbers of this part.' : 'Looking under every number of this part. This can take a minute.'}</p>
  ${d.list?.length ? `<div class="picks_">${d.list.map((p, n) => `<button data-pictake="${n}"${d.busy ? ' disabled' : ''}><img src="${p.pic}" alt="Picture ${n + 1}"><b>${esc(p.from)}</b>${p.title ? `<small title="${esc(p.title)}">${esc(p.title)}</small>` : ''}</button>`).join('')}</div><p class="dim sm" style="margin-top:12px">Pictures from other sellers belong to them. Use your own photo when you put the part up for sale.</p>` : ''}
  ${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}<div class="acts"><button class="btn" data-shut>${d.list ? 'Close' : 'Cancel'}</button></div>`;
Object.assign(A, {
  vidopen: vid => invoke('video_open', { id: S.how.id, vid }),
  fit: id => invoke('video_open', { id: +id, vid: find(+id).video }),
  viduse: vid => askHow(S.how.id, 'set', 'video_set', { vid, state: 'use' }),
  vidfree: vid => askHow(S.how.id, 'set', 'video_set', { vid, state: '' }),
  async vidno(vid) { const id = S.how.id; if (await askHow(id, 'set', 'video_set', { vid, state: 'no' })) { S.lastno = [id, vid]; say('That video won’t come up for this part again.', { act: 'vidback' }); } },
  async vidback() { const [id, vid] = S.lastno; quiet(); await invoke('video_set', { id, vid, state: '' }); if (S.how.id === id) await seeHow(id); },
  vidfind: () => askHow(S.how.id, 'find', 'video_find', {}),
  vidpaste(on) { Object.assign(S.how, { paste: !!on, bad: '' }); drawHow(); $('#vidlink')?.focus(); },
  vidadd() { const link = (S.how.link || '').trim(); if (!link) return $('#vidlink').focus(); return askHow(S.how.id, 'add', 'video_add', { link }); },
  async vidkeep() {
    const d = S.vidkey; if (!d.key.trim()) return $('#vidk').focus();
    Object.assign(d, { busy: true, bad: '' }); put('#vidkey', vidKey());
    try { S.vids = await invoke('video_link', { key: d.key }); d.key = ''; say('Connected. Videos for your parts come in little by little.'); } catch (e) { d.bad = String(e); }
    d.busy = false; S.how.id = 0; draw();
  },
  async viddrop() { S.vids = await invoke('video_unlink'); S.how.id = 0; draw(); say('The key is gone from this computer.'); },
  async morepics(id) {
    const d = S.dialog = { kind: 'pics', id: +id, list: null, bad: '', busy: false }; quiet(); draw();
    try { d.list = await invoke('photos_more', { id: +id }); } catch (e) { d.list = []; d.bad = String(e); }
    if (S.dialog === d) draw();
  },
  async pictake(n) {
    const d = S.dialog; d.busy = true; draw();
    try { await invoke('photo_take', { id: d.id, n: +n }); S.dialog = null; draw(); await photoIs(d.id); } catch (e) { d.bad = String(e); d.busy = false; draw(); }
  },
});
document.addEventListener('input', e => { if (e.target.id === 'vidlink') S.how.link = e.target.value; else if (e.target.id === 'vidk') S.vidkey.key = e.target.value; });
document.addEventListener('keydown', guard(async e => { if (e.key !== 'Enter') return; if (e.target.id === 'vidlink') { e.preventDefault(); await A.vidadd(); } else if (e.target.id === 'vidk') { e.preventDefault(); await A.vidkeep(); } }));
