'use strict';
// Where orders ship from, when that is more than one address. origins.rs knows which one each order goes from.
const moreDoors = () => { try { return JSON.parse(S.settings.froms || '[]'); } catch { return []; } };
const mainDoor = () => S.settings.fromTitle || 'Main address';
const fromList = () => [{ id: '', title: mainDoor() }, ...moreDoors()];
const doorIn = o => fromList().find(d => d.id === o.from) || fromList()[0];
const doorTitle = id => fromList().find(d => d.id === id)?.title;
const DOORBOXES = [['name', 'Name or shop'], ['phone', 'Phone'], ['street1', 'Street'], ['email', 'Email'], ['street2', 'Apt or suite'], ['city', 'City'], ['state', 'State'], ['zip', 'ZIP code']];
const doorLine = d => [d.street1, d.city, [d.state, d.zip].filter(Boolean).join(' ')].filter(Boolean).join(', ');
const doorPanel = () => {
  const more = moreDoors();
  return `<h3>Where you ship from</h3>${more.length ? `<div class="set wide2" style="margin-bottom:6px"><label for="fromTitle">Call it</label><input id="fromTitle" data-doormain maxlength="30" value="${esc(S.settings.fromTitle)}" placeholder="Main address" autocomplete="off"></div>` : ''}<div class="set wide2">${DOORBOXES.map(x => addressBox(...x)).join('')}</div><p class="dim sm" style="margin-top:8px">Carriers want a phone number and an email for the sender.</p>
    ${more.length ? `<h4 class="mode">Other addresses</h4><ul class="links whol">${more.map(d => `<li><div><b>${esc(d.title)}</b><p class="dim sm">${esc(doorLine(d))}</p></div><button class="btn" data-door="${esc(d.id)}">Change</button></li>`).join('')}</ul><p class="dim sm" style="margin-top:8px">Orders go from the main address until you pick another one on the order, or a rule does.</p>` : ''}
    <div class="acts"><button class="btn" data-door="new">Add another address</button></div>`;
};
D.door = d => `<h2>${d.id ? esc(d.title) : 'Another address'}</h2><p class="dim" style="margin-top:4px">It goes on the labels of the orders that ship from there.</p>
  <div class="f"><label for="k-title">Call it</label><input id="k-title" data-key="title" maxlength="30" value="${esc(d.typed.title || '')}" placeholder="Garage" autocomplete="off"></div>
  ${['name', 'phone', 'email', 'street1', 'street2', 'city', 'state', 'zip'].map(k => DOORBOXES.find(x => x[0] === k)).map(([k, t]) => `<div class="f"><label for="k-${k}">${t}</label><input id="k-${k}" data-key="${k}" maxlength="100" value="${esc(d.typed[k] || '')}"${['name', 'phone', 'email'].includes(k) ? ` placeholder="${esc((k === 'email' ? S.settings.email : from()[k]) || '')}"` : ''} autocomplete="off"></div>`).join('')}
  <p class="dim sm" style="margin-top:8px">A name, phone or email that you leave empty is the same as at the main address.</p>
  ${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}<div class="acts"><button class="btn go" data-doorkeep>Save</button><button class="btn" data-shut>Cancel</button>${d.id ? `<span class="grow"></span><button class="btn" data-doorgone>${d.sure ? 'Yes, remove it' : 'Remove'}</button>` : ''}</div>
  ${d.sure ? `<p class="sm" style="margin-top:10px">${d.uses ? `${many(d.uses, 'waiting order')} would go from the main address then.` : 'No waiting order goes from there.'}</p>` : ''}`;
// On an order: where it goes from. Only there once there is more than one address.
const doorPart = list => {
  if (fromList().length < 2) return '';
  const open = list.filter(o => ['ready', 'hold'].includes(o.status) && ['', 'practice'].includes(o.label.state)), is = [...new Set((open.length ? open : list).map(o => doorIn(o).id))];
  if (S.far || !open.length) return `<div class="sec"><h3>${open.length ? 'Ships from' : 'Shipped from'}</h3><p>${esc(is.map(doorTitle).join(', '))}</p></div>`;
  return `<div class="sec"><h3><label for="doorof">Ships from</label></h3><select id="doorof" data-doorof="${open.map(o => o.id)}" style="margin-top:6px;width:100%">${is.length > 1 ? '<option value="mixed" selected>Different addresses</option>' : ''}${fromList().map(d => `<option value="${esc(d.id)}"${is.length === 1 && d.id === is[0] ? ' selected' : ''}>${esc(d.title)}${d.id && d.city ? `, ${esc(d.city)}` : ''}</option>`).join('')}</select></div>`;
};
Object.assign(A, {
  door(id) { const d = moreDoors().find(x => x.id === id); S.dialog = { kind: 'door', id: d?.id || '', title: d?.title, typed: { ...d }, bad: '' }; draw(); if (!d) $('#k-title').focus(); },
  async doorkeep() {
    const d = S.dialog, t = {}; for (const k of ['title', ...DOORBOXES.map(x => x[0])]) t[k] = (d.typed[k] || '').trim();
    const lacks = [['title', 'a name for it'], ['street1', 'the street'], ['city', 'the city'], ['state', 'the state'], ['zip', 'the ZIP code']].filter(([k]) => !t[k]).map(x => x[1]);
    if (lacks.length) { d.bad = `Fill in ${andList(lacks)}.`; return draw(); }
    if (fromList().some(x => x.id !== d.id && x.title.toLowerCase() === t.title.toLowerCase())) { d.bad = 'Another address has that name.'; return draw(); }
    // Never the number of one that was removed, or its orders would go from here.
    const x = { ...t, country: 'US', id: d.id || Date.now().toString(36) }, all = moreDoors();
    await setting('froms', JSON.stringify(d.id ? all.map(o => o.id === d.id ? x : o) : [...all, x])); S.quote = null; S.dialog = null; draw(); say(`${t.title} is saved.`);
  },
  async doorgone() {
    const d = S.dialog;
    if (!d.sure) { d.sure = true; d.uses = S.orders.filter(o => o.from === d.id && ['ready', 'hold'].includes(o.status)).length; return draw(); }
    await setting('froms', JSON.stringify(moreDoors().filter(x => x.id !== d.id))); if (S.door === d.id) S.door = ''; S.quote = null; S.dialog = null; draw();
  },
});
document.addEventListener('change', guard(async e => {
  const t = e.target, d = t.dataset;
  if ('doormain' in d) { await setting('fromTitle', t.value.trim()); }
  if ('doorof' in d && t.value !== 'mixed') { await call('order_from', { ids: nums(d.doorof), place: t.value }); fresh(); await again(); }
}));
