'use strict';
// Who works with the app. Without a list of people none of this shows. crew.rs decides who may do what, and this only
// leaves out what they couldn't press anyway.
const MAY = [[2, 'Everything'], [1, 'Packing and buying labels'], [0, 'Only packing']];
S.crew = { all: [], who: 0 };
const locked = () => !!S.crew.all.length && !S.crew.who;
const nowHere = () => S.crew.all.find(p => p.id === S.crew.who);
const limited = () => !!S.crew.all.length && (nowHere()?.may ?? 0) < 2;
const CLOSED = ['home', 'inbox', 'news', 'reports', 'stores', 'devices', 'set', 'more'];

const crewButton = () => { const p = nowHere(); return p && !S.far ? `<button class="here" data-crewout title="Somebody else is here">${icon('user')}<span>${esc(p.name)}</span><small>Switch</small></button>` : ''; };
D.whois = d => {
  const p = S.crew.all.find(x => x.id === d.who);
  return `<h2>Who’s there?</h2>${!p ? `<div class="whos">${S.crew.all.map(x => `<button class="btn" data-crewis="${x.id}">${esc(x.name)}</button>`).join('')}</div>`
    : `<form id="pinform"><p class="dim" style="margin-top:4px">${esc(p.name)}, type your PIN.</p><input id="k-pin" class="pin" data-key="pin" type="password" inputmode="numeric" maxlength="8" aria-label="PIN" autocomplete="off" value="${esc(d.typed.pin || '')}"><div class="acts"><button class="btn go"${d.busy ? ' disabled' : ''}>${d.busy ? 'One moment…' : 'Go on'}</button><button type="button" class="btn" data-crewis="0">Somebody else</button></div></form>`}
    ${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}`;
};
D.person = d => {
  const first = !S.crew.all.length;
  return `<h2>${d.p.id ? esc(d.p.name) : first ? 'Start with yourself' : 'Add somebody'}</h2>${first ? '<p class="dim" style="margin-top:4px">You can do everything. From then on, OpenShip asks who’s there when it opens.</p>' : ''}
    <div class="f"><label for="k-name">Name</label><input id="k-name" data-key="name" maxlength="30" value="${esc(d.typed.name ?? d.p.name)}" autocomplete="off"></div>
    ${first ? '' : `<div class="f"><label for="k-may">May do</label><select id="k-may" data-key="may">${MAY.map(([k, t]) => `<option value="${k}"${+(d.typed.may ?? d.p.may) === k ? ' selected' : ''}>${t}</option>`).join('')}</select></div>`}
    <div class="f"><label for="k-pin">${d.p.pin ? 'New PIN' : 'PIN'}</label><input id="k-pin" data-key="pin" type="password" inputmode="numeric" maxlength="8" placeholder="${d.p.pin ? 'Stays as it is' : first ? '4 to 8 digits' : '4 to 8 digits, or none'}" value="${esc(d.typed.pin || '')}" autocomplete="off"></div>
    ${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}<div class="acts"><button class="btn go" data-crewkeep${d.busy ? ' disabled' : ''}>${d.p.id ? 'Save' : 'Add'}</button><button class="btn" data-shut>Cancel</button></div>`;
};
BLOCKS.push({ group: 'People', title: 'People', words: 'users accounts staff workers packers pin limits who employees team roles', html: () => `<div class="split"><div><p class="dim">${S.crew.all.length ? 'Each order remembers who packed it.' : 'Does somebody else pack with you? Give them a name of their own, and pick what they may do.'}</p></div><button class="btn" data-person="0">Add ${S.crew.all.length ? 'somebody' : 'people'}</button></div>
  ${S.crew.all.length ? `<ul class="links whol">${S.crew.all.map(p => `<li><span>${esc(p.name)} <span class="dim sm">${MAY.find(m => m[0] === p.may)[1]}${p.pin ? '' : ', no PIN'}</span></span><span class="plinks"><button class="link" data-person="${p.id}">Change</button><button class="link" data-persongone="${p.id}">Remove</button></span></li>`).join('')}</ul><p class="dim sm" style="margin-top:10px">Those who only pack see Orders, Pack and Products. They don’t see sales, the inbox, your stores or these settings.</p>` : ''}` });
D.persongone = d => { const p = S.crew.all.find(x => x.id === d.id), one = S.crew.all.length === 1; return `<h2>Remove ${esc(p.name)}?</h2><p style="margin-top:6px">${one ? 'After that, OpenShip doesn’t ask who’s there any more.' : 'What they packed stays in the reports.'}</p>${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}<div class="acts"><button class="btn go" data-dopersongone>Remove</button><button class="btn" data-shut>Cancel</button></div>`; };

const askWho = () => { Object.assign(S, { orders: [], items: [], quote: null, order: 0, item: 0, view: 'pack' }); S.picked.clear(); S.dialog = { kind: 'whois', who: S.crew.all.length === 1 ? S.crew.all[0].id : 0, typed: {}, bad: '' }; draw(); $('#k-pin')?.focus(); };
// True when the app has to wait until somebody says who they are.
const waitForWho = async () => {
  S.crew = await invoke('crew_now');
  if (locked()) askWho();
  return locked();
};
const comeIn = async (id, pin) => {
  const d = S.dialog;
  d.busy = true; d.bad = ''; draw();
  try { await invoke('crew_in', { id, pin }); } catch (e) { Object.assign(d, { busy: false, bad: String(e) }); d.typed.pin = ''; draw(); return $('#k-pin')?.focus(); }
  S.dialog = null;
  await start();
  if (limited()) await A.view('pack');
};
Object.assign(A, {
  shut: (plain => () => { if (S.dialog?.kind !== 'whois') plain(); })(A.shut),
  view: (plain => v => plain(limited() && CLOSED.includes(v) ? 'orders' : v))(A.view),
  async crewis(id) { const p = S.crew.all.find(x => x.id === +id); if (p && !p.pin) return comeIn(p.id, ''); Object.assign(S.dialog, { who: +id, typed: {}, bad: '' }); draw(); $('#k-pin')?.focus(); },
  async crewout() { if (S.pack?.run && !S.pack.run.finished && S.leaving !== 1) { S.leaving = 1; setTimeout(() => { S.leaving = 0; }, 6000); return say('Packing stops when you leave. Press again to go on.'); } S.leaving = 0; await invoke('crew_out'); await waitForWho(); },
  person(id) { const p = S.crew.all.find(x => x.id === +id) || { id: 0, name: '', may: S.crew.all.length ? 0 : 2, pin: false }; S.dialog = { kind: 'person', p, typed: {}, bad: '' }; draw(); $('#k-name').focus(); },
  crewkeep: () => inWindow(async d => {
    const t = d.typed; await invoke('crew_keep', { person: { id: d.p.id, name: t.name ?? d.p.name, may: +(t.may ?? d.p.may) }, pin: t.pin || '' });
    S.crew = await invoke('crew_now'); S.dialog = null; say(d.p.id ? 'Saved.' : `${(t.name || '').trim()} is in the list.`);
  }),
  persongone(id) { S.dialog = { kind: 'persongone', id: +id, bad: '' }; draw(); },
  dopersongone: () => inWindow(async d => { await invoke('crew_drop', { id: d.id }); S.crew = await invoke('crew_now'); S.dialog = null; if (locked()) askWho(); }),
});
document.addEventListener('submit', e => { if (e.target.id !== 'pinform') return; e.preventDefault(); if (!S.dialog.busy) comeIn(S.dialog.who, S.dialog.typed.pin || ''); });

// Who packed how much, for the reports.
const packedBy = p => { const m = new Map(); for (const f of FACTS().all) { const t = f.o.packedBy && localTime(f.o.packedAt); if (t >= p.from && t <= p.to) m.set(f.o.packedBy, (m.get(f.o.packedBy) || 0) + 1); } return [...m].sort((a, b) => b[1] - a[1]); };
