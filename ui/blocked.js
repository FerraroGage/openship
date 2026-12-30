'use strict';
// Buyers and addresses that are not shipped to. blocked.rs puts their new orders on hold, with the reason beside it.
const blockedList = () => { try { return JSON.parse(S.settings.blocked || '[]'); } catch { return []; } };
const BLOCKWHY = ['Never paid', 'Said it didn’t come', 'Sent back something else', 'Returns everything', 'Address is a scam'];
const isBlocked = o => o.status === 'hold' && /^Blocked/.test(o.note);
const blockLink = o => S.far || limited() || !o.to.zip || isBlocked(o) ? '' : `<p style="margin-top:6px"><button class="link sm" data-blockbuyer="${o.id}">Block this buyer</button></p>`;
const blockName = b => b.name || b.mail || b.street;
const BLOCKBOX = [['name', 'Name'], ['mail', 'Email'], ['street', 'Street'], ['zip', 'ZIP code']];
D.block = d => `<h2>Block a buyer</h2><p class="dim" style="margin-top:4px">New orders go on hold when the email, the street or the name fits. You decide what happens then, and the buyer isn’t told.</p>
  <div class="two2" style="margin-top:14px">${BLOCKBOX.map(([k, t]) => `<div><label for="k-${k}">${t}</label><input id="k-${k}" data-key="${k}" maxlength="200" value="${esc(d.typed[k] || '')}" autocomplete="off" spellcheck="false"></div>`).join('')}</div>
  <h3 style="margin-top:16px">Why?</h3><div class="chips" style="margin-top:8px" role="group">${BLOCKWHY.map((t, i) => `<button data-blockwhy="${i}" aria-pressed="${d.why === t}">${t}</button>`).join('')}</div>
  ${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}<div class="acts"><button class="btn go" data-doblock>Block</button><button class="btn" data-shut>Cancel</button></div>`;
BLOCKS.push({ group: 'Orders and packing', title: 'Blocked buyers', words: 'blocklist blacklist fraud risky address scam ban hold', html: () => { const all = blockedList(); return `<div class="split"><div><h3>Blocked buyers</h3><p class="dim" style="margin-top:2px">${all.length ? 'Their new orders go on hold.' : 'Nobody yet. New orders from a blocked buyer go on hold.'}</p></div><button class="btn" data-blocknew>Add</button></div>
  ${all.length ? `<ul class="blist">${all.map(b => `<li><div><b class="text">${esc(blockName(b))}</b><small>${esc([b.name && b.mail, [b.street, b.zip].filter(Boolean).join(', '), b.why].filter(Boolean).join('. '))}</small></div><button class="btn sq" data-unblock="${b.id}" aria-label="Take ${esc(blockName(b))} off the list">${icon('close')}</button></li>`).join('')}</ul>` : ''}`; } });
Object.assign(A, {
  blockbuyer(id) { const o = S.orders.find(x => x.id === +id), a = o.to; S.dialog = { kind: 'block', typed: { name: a.name, mail: o.mail || '', street: a.street1, zip: a.zip }, why: '', bad: '' }; draw(); },
  blocknew() { S.dialog = { kind: 'block', typed: {}, why: '', bad: '' }; draw(); $('#k-name').focus(); },
  blockwhy(i) { const d = S.dialog; d.why = d.why === BLOCKWHY[i] ? '' : BLOCKWHY[i]; draw(); },
  doblock: () => inWindow(async d => {
    const n = await invoke('block', { who: { ...Object.fromEntries(BLOCKBOX.map(([k]) => [k, (d.typed[k] || '').trim()])), why: d.why } });
    S.settings.blocked = (await invoke('start')).settings.blocked;
    await getOrders(); S.dialog = null; draw(); say(n ? `Blocked. ${many(n, 'order')} ${n === 1 ? 'is' : 'are'} on hold now.` : 'Blocked.');
  }),
  async unblock(id) { await call('unblock', { id: +id }); S.settings.blocked = JSON.stringify(blockedList().filter(b => b.id !== +id)); draw(); say('Off the list. Orders on hold stay there.'); },
});
