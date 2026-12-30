'use strict';
// Other programs: telling one address when something happens to an order, and a key for programs that ask. programs.rs.
S.programs = null; S.tellTyped = '';
const seePrograms = async () => { S.programs = await invoke('programs_now'); };
const programPanel = () => {
  const p = S.programs;
  if (!p) { seePrograms().then(() => { if (S.view === 'set') draw(); }).catch(e => say(String(e))); return '<h3>Other programs</h3><p class="dim">Looking…</p>'; }
  const copy = (id, t, v) => `<label for="${id}">${t}</label><div class="copyrow"><input id="${id}" class="mono" value="${esc(v)}" readonly><button class="btn sq" data-copythis="${id}" aria-label="Copy" title="Copy">${icon('copy')}</button></div>`;
  return `<h3>Tell another program</h3><p class="dim" style="margin-top:2px">OpenShip sends a message when an order comes in, ships or comes back. Zapier, Make and most others give you an address for that, called a webhook.</p>
    ${p.url ? `<div class="set" style="margin-top:12px">${copy('tell-url', 'It goes to', p.url)}${copy('tell-secret', 'Secret', p.secret)}</div>
      <div class="setrows in" style="margin-top:10px"><div class="setrow"><div><label for="tellbuyer">Send who bought it too</label><small>Name, address, email and phone. Leave it off when the other program doesn’t need them.</small></div><div class="ctl"><input type="checkbox" id="tellbuyer"${p.buyer ? ' checked' : ''}></div></div></div>
      ${p.woe ? `<p class="warn sm" style="margin-top:10px">${esc(p.woe)} It is tried again by itself.</p>` : `<p class="dim sm" style="margin-top:10px">${p.sent ? `${many(p.sent, 'message')} sent since you turned it on.` : 'Nothing to tell yet.'} Each one is signed with the secret, so the other side can check that it’s from you.</p>`}
      <div class="acts"><button class="btn" data-telloff>Turn it off</button></div>`
    : `<div class="set" style="margin-top:12px"><label for="tell-new">Address</label><input id="tell-new" type="url" value="${esc(S.tellTyped)}" placeholder="https://" autocomplete="off" spellcheck="false"></div>${S.tellWoe ? `<p class="warn sm" style="margin-top:10px">${esc(S.tellWoe)}</p>` : ''}<div class="acts"><button class="btn go" data-tellon${S.tellBusy ? ' disabled' : ''}>${S.tellBusy ? 'Trying it…' : 'Send a test and turn it on'}</button></div>`}
    <h3 style="margin-top:22px">Let programs ask</h3><p class="dim" style="margin-top:2px">A program on your network can read orders and parts, add an order and set a count. It can’t buy anything.</p>
    ${p.ask ? `<div class="set" style="margin-top:12px">${p.at ? copy('ask-at', 'Address', p.at) : ''}${copy('ask-key', 'Key', p.ask)}</div>${p.at ? '' : '<p class="warn sm" style="margin-top:10px">This needs the link for phones. <button class="link" data-view="devices">Turn it on under Devices</button></p>'}
      <p class="dim sm" style="margin-top:10px">Whoever has this key sees your buyers’ addresses. <button class="link" data-page="programs">How to use it</button></p><div class="acts"><button class="btn" data-asknew>Make a new key</button><button class="btn" data-askoff>Turn it off</button></div>`
    : '<div class="acts"><button class="btn" data-asknew>Make a key</button></div>'}`;
};
const programsAgain = async () => { await seePrograms(); draw(); };
Object.assign(A, {
  async copythis(id) { await copyText($(`#${id}`).value); say('Copied.'); },
  async tellon() {
    S.tellWoe = ''; S.tellBusy = true; draw();
    try { await invoke('tell_link', { url: S.tellTyped }); S.tellTyped = ''; say('It works. New orders are told from now on.'); } catch (e) { S.tellWoe = String(e); } finally { S.tellBusy = false; }
    await programsAgain();
  },
  async telloff() { await call('tell_unlink'); await programsAgain(); },
  async asknew() { await call('ask_key', { on: true }); await programsAgain(); },
  async askoff() { await call('ask_key', { on: false }); await programsAgain(); },
});
document.addEventListener('change', guard(async e => { if (e.target.id === 'tellbuyer') await setting('tellBuyer', e.target.checked ? '1' : '0'); }));
document.addEventListener('input', e => { if (e.target.id === 'tell-new') S.tellTyped = e.target.value; });
