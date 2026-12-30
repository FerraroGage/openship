'use strict';
// Other monitors: a map of how they stand, and what each one shows. screens.rs opens the windows, table.js fills them.
S.scr = { monitors: [], open: [], list: [], at: null };
const seeScreens = async () => { const v = await invoke('screens_now'); Object.assign(S.scr, { monitors: v.monitors, open: v.open, list: readScreens(v.conf) }); };
const nameOf = k => SHOWS.find(s => s[0] === k)[1];
// Which screen is on which monitor. One without a monitor of its own gets the next free one, the way screens.rs does it.
const onMonitors = () => {
  const m = S.scr.monitors, out = new Map();
  for (const o of S.scr.list) if (o.at && m.some(x => x.at === o.at) && !out.has(o.at)) out.set(o.at, o);
  for (const o of S.scr.list) if (![...out.values()].includes(o)) { const free = m.find(x => !x.here && !out.has(x.at)); if (free) out.set(free.at, o); }
  return out;
};
const mini = (o, wide) => { const a = areas(o.shows, wide, o.lay, o.cut); return `<span class="mini" style="grid-template-columns:${a.cols};grid-template-rows:${a.rows}">${o.shows.map((k, i) => `<span${a.spots[i] ? ` style="grid-area:${a.spots[i]}"` : ''}>${nameOf(k)}</span>`).join('')}</span>`; };
const monitorMap = on => {
  const m = S.scr.monitors, x = Math.min(...m.map(a => a.x)), y = Math.min(...m.map(a => a.y)), w = Math.max(...m.map(a => a.x + a.w)) - x, h = Math.max(...m.map(a => a.y + a.h)) - y, tall = 230;
  return `<div class="mmap" style="aspect-ratio:${w}/${h};width:min(100%,${Math.round(tall * w / h)}px)">${m.map((a, n) => {
    const o = on.get(a.at);
    return `<button data-monitor="${esc(a.at)}" aria-pressed="${S.scr.at === a.at || (!!o && S.scr.at === o.id)}" aria-label="Monitor ${n + 1}, ${a.w} by ${a.h}" style="left:${(a.x - x) / w * 100}%;top:${(a.y - y) / h * 100}%;width:${a.w / w * 100}%;height:${a.h / h * 100}%">${o ? mini(o, a.w >= a.h) : `<span class="mini ${a.here ? 'app' : 'none'}"><span>${a.here ? 'OpenShip' : 'Nothing yet'}</span></span>`}<i class="${a.here || o && S.scr.open.includes(o.id) ? '' : 'off'}">${n + 1}</i></button>`;
  }).join('')}</div>`;
};
const picked = () => S.scr.list.find(o => o.id === S.scr.at);
const screenPart = (o, place) => {
  const open = S.scr.open.includes(o.id), chip = (key, now, l) => `<div class="chips" role="group">${l.map(([k, n]) => `<button data-${key}="${k}" aria-pressed="${now === k}">${n}</button>`).join('')}</div>`;
  return `<div class="split" style="margin-top:16px">${headed(place, 'Start from a ready-made one, or put your own together.')}<span class="dim sm">Up to ${MOSTPARTS} things</span></div>
    <div style="margin-top:8px">${spotReady()}</div>
    <div class="shows">${SHOWS.map(([k, n, what]) => `<button data-screenshow="${k}" aria-pressed="${o.shows.includes(k)}"><b>${n}</b><small>${what}</small></button>`).join('')}</div>
    ${fold('spots', 'What’s on it', 'Order, size, headings, and what each part shows', `<div class="spotlist">${o.shows.map(k => spotTools(o, k)).join('')}</div>`, true)}
    <div class="sopts">${o.shows.length > 1 ? `<div><span>Lay out</span>${chip('screenlay', o.lay, [['', 'By itself'], ['row', 'Side by side'], ['col', 'Stacked']])}</div>` : ''}
      <div><label for="screenbig">Size of words</label><input type="range" id="screenbig" min="50" max="200" step="10" value="${o.big}"></div>
      <div><span>Colors</span>${chip('screenlook', o.look, [['', 'Like the app'], ['light', 'Light'], ['dark', 'Dark']])}</div>
      <div><span>Window</span>${chip('screenfull', o.full ? '1' : '', [['1', 'Fills the monitor'], ['', 'A window I can move']])}</div></div>
    <div class="acts">${open ? '<button class="btn go" data-screenedit>Change it on the screen</button><button class="btn" data-screen="">Close this one</button>' : '<button class="btn go" data-screen="1">Open this one</button>'}<button class="btn" data-screendrop>Remove</button></div>`;
};
D.monitors = () => {
  const m = S.scr.monitors, on = onMonitors(), loose = S.scr.list.filter(o => ![...on.values()].includes(o)), o = picked(), spot = o && [...on].find(([, v]) => v === o)?.[0], n = spot ? m.findIndex(a => a.at === spot) + 1 : 0;
  return `${headed('Monitors', 'Each monitor can show something else, like the board or how far you are. Upright ones work too.', 'h2')}<p class="dim">${m.length > 1 ? 'Press a monitor to pick what it shows.' : 'Windows shows one monitor right now. Plug in another one, or open a window and drag it anywhere.'}</p>
    ${m.length ? monitorMap(on) : ''}
    <div class="acts wins">${loose.map((o, i) => `<button class="btn" data-pickscreen="${o.id}" aria-pressed="${S.scr.at === o.id}">Window ${i + 1}</button>`).join('')}<button class="btn" data-addscreen>Add a window</button>${m.length > 1 ? '<button class="btn" data-pointscreens>Show the numbers</button>' : ''}</div>
    ${o ? screenPart(o, n ? `Monitor ${n}` : `Window ${loose.indexOf(o) + 1}`) : m.find(a => a.at === S.scr.at)?.here ? '<p class="dim" style="margin-top:14px">OpenShip itself is on this monitor. Press Change this page on the Pack page to change what it shows.</p>' : ''}
    <div class="acts" style="border-top:1px solid var(--line);padding-top:14px"><button class="btn go" data-shut>Done</button>${S.scr.list.length > 1 ? '<button class="btn" data-allscreens="1">Open all</button>' : ''}${S.scr.open.length > 1 ? '<button class="btn" data-allscreens="">Close all</button>' : ''}<span class="grow"></span><label class="ck"><input type="checkbox" data-set="bigScreen" id="set-bigScreen"${pref('bigScreen') === '1' ? ' checked' : ''}> Open when packing starts</label></div>`;
};
const keepScreens = async () => { draw(); await setting('screens', JSON.stringify(S.scr.list)); };
const changeScreen = c => { const o = picked(); if (o) Object.assign(o, c); return keepScreens(); };
const newScreen = at => {
  const used = S.scr.list.flatMap(o => o.shows), id = Math.max(0, ...S.scr.list.map(o => o.id)) + 1;
  if (S.scr.list.length >= 12) throw 'Twelve screens is the most.';
  S.scr.list.push(wholeScreen({ id, at, full: !!at, shows: [['board', 'next', 'group', 'far', 'say'].find(k => !used.includes(k)) || 'board'] }));
  S.scr.at = id;
};
Object.assign(A, {
  async monitors() { S.dialog = { kind: 'monitors' }; await seeScreens(); if (S.scr.at === null) S.scr.at = [...onMonitors().values()][0]?.id ?? S.scr.list[0]?.id ?? null; draw(); },
  monitor(at) {
    const o = onMonitors().get(at), here = S.scr.monitors.find(m => m.at === at)?.here;
    if (o) { S.scr.at = o.id; return draw(); }
    if (here) { S.scr.at = at; return draw(); }
    newScreen(at); return keepScreens();
  },
  pickscreen(id) { S.scr.at = +id; draw(); },
  addscreen() { newScreen(''); picked().full = false; return keepScreens(); },
  screenshow(k) { const o = picked(), l = o.shows.includes(k) ? o.shows.filter(x => x !== k) : [...o.shows, k].slice(-MOSTPARTS); return l.length ? changeScreen({ shows: l, cut: {} }) : undefined; },
  spot: act => changeScreen(spotDone(picked(), act)),
  // The screen itself opens its panel, for dragging the parts right where they hang.
  async screenedit() { await invoke('screen_edit', { id: S.scr.at }); },
  screenlay: k => changeScreen({ lay: k, cut: {} }), screenlook: k => changeScreen({ look: k }), screenfull: k => changeScreen({ full: !!k }),
  async screendrop() { const id = S.scr.at; S.scr.list = S.scr.list.filter(o => o.id !== id); S.scr.open = S.scr.open.filter(o => o !== id); S.scr.at = null; await keepScreens(); },
  async screen(on) { S.scr.open = await invoke('screen_open', { id: S.scr.at, on: !!on }); draw(); },
  async allscreens(on) { S.scr.open = await invoke('screen_open', { id: null, on: !!on }); draw(); },
  pointscreens: () => invoke('screens_point'),
});
document.addEventListener('change', guard(async e => { if (e.target.id === 'screenbig') await changeScreen({ big: +e.target.value }); else if (e.target.dataset.spothead && picked()) await changeScreen(spotHead(picked(), e.target.dataset.spothead, e.target.value)); }));
// A screen can be set up on the screen itself too.
listen('screens', e => { S.settings.screens = e.payload; S.scr.list = readScreens(e.payload); if (S.dialog?.kind === 'monitors') draw(); });
