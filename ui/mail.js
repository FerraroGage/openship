'use strict';
// Emails to buyers: the account they go out from, the two that go out by themselves, and one that is written by hand. mail.rs sends them.
S.mail = null;
const MAILS = { shipped: ['When it ships', 'With the tracking number, ten minutes after the label is bought.'], arrived: ['When it arrives', 'Once the shipping company says it was delivered.'] };
const MAILDID = { shipped: 'Told that it shipped', arrived: 'Told that it arrived', back: 'Sent the return label', note: 'You wrote' };
// These write to their buyers themselves, and don't let anybody else.
const mailable = o => !!o.mail && !['ebay', 'walmart', 'amazon', 'etsy'].includes(o.store) && !/@([\w-]+\.)*(marketplace\.amazon\.com|members\.ebay\.com|relay\.walmart\.com)$/i.test(o.mail);
const seeMail = async () => { if (!S.far) S.mail = await invoke('mail_now'); };
const mailOn = () => !!S.mail?.address;
S.mailTyped = { address: '', pass: '', host: '', port: '' }; S.mailWoe = ''; S.mailBusy = '';
const ownServer = a => /@[\w-]+\.\w/.test(a) && !/@(gmail|googlemail|yahoo|ymail|rocketmail|icloud|me|mac|aol|fastmail|zoho|zohomail)\.(com|fm)$/i.test(a.trim());
const mailHint = a => /@(gmail|googlemail)\.com$/i.test(a.trim()) ? 'Google wants an app password here, not your usual one. It needs 2-step verification to be on. <button class="link" data-page="apppass">Make one</button>'
  : /@(outlook|hotmail|live|msn)\./i.test(a) ? 'Microsoft doesn’t let apps send from these addresses with a password. Use another address of yours.' : 'Most providers want an app password here, not your usual one. You make it on their website, under security.';
const mailPanel = () => {
  const m = S.mail, t = S.mailTyped, b = S.mailBusy ? ' disabled' : '';
  if (!m) { seeMail().then(() => { if (S.view === 'set') draw(); }); return '<h3>Emails to buyers</h3><p class="dim">Looking…</p>'; }
  if (!m.address) return `<h3>Emails to buyers</h3><p class="dim" style="margin-top:2px">They go out from your own address, and answers come back to you. eBay, Walmart and Amazon write to their buyers themselves, so this is for your own website, Shopify and order files.</p>
    <div class="set" style="margin-top:12px"><label for="mail-address">Your email</label><input id="mail-address" type="email" data-mailf="address" value="${esc(t.address)}" autocomplete="off" spellcheck="false"><label for="mail-pass">App password</label><input id="mail-pass" type="password" data-mailf="pass" value="${esc(t.pass)}" autocomplete="off">
    ${ownServer(t.address) ? `<label for="mail-host">Mail server</label><input id="mail-host" data-mailf="host" value="${esc(t.host)}" placeholder="smtp.example.com" autocomplete="off" spellcheck="false"><label for="mail-port">Port</label><input id="mail-port" data-mailf="port" value="${esc(t.port)}" placeholder="465" inputmode="numeric" autocomplete="off">` : ''}</div>
    <p class="dim sm" id="mailhint" style="margin-top:8px">${mailHint(t.address)}</p>${S.mailWoe ? `<p class="warn" style="margin-top:12px">${esc(S.mailWoe)}</p>` : ''}
    <div class="acts"><button class="btn go" data-maillink${b}>${S.mailBusy ? 'Signing in…' : 'Link this address'}</button></div>`;
  return `<div class="split"><div><h3>Emails to buyers</h3><p class="dim" style="margin-top:2px">They go out from ${esc(m.address)}. eBay, Walmart and Amazon write to their buyers themselves, so nothing goes to those.</p></div><button class="btn" data-mailunlink>Unlink</button></div>
    ${m.woe || S.mailWoe ? `<p class="warn" style="margin-top:12px">${esc(S.mailWoe || m.woe)}</p>` : ''}
    <div class="setrows in" style="margin-top:10px">${Object.entries(MAILS).map(([k, [n, h]]) => `<div class="setrow"><div><label for="auto-${k}">${n}</label><small>${h} <button class="link" data-mailedit="${k}">Change the words</button></small></div><div class="ctl"><input type="checkbox" id="auto-${k}" data-mailauto="${k}"${m[k] ? ' checked' : ''}></div></div>`).join('')}
    <div class="setrow"><div><label for="ownpage">Link to a tracking page of your own</label><small>With your shop’s name, what’s in the box, and a way to ask for a return. Otherwise the link goes to the shipping company.</small></div><div class="ctl"><input type="checkbox" id="ownpage" data-mailpage${m.page ? ' checked' : ''}></div></div></div>
    <div class="setrows in"><div class="setrow"><div><label for="readmail">Read and answer your email here</label><small>${S.inbox?.on ? 'The Inbox page shows the last 30 days, next to the order each one is about.' : 'Adds an Inbox page with what buyers write, next to their order.'}</small></div><div class="ctl"><button class="btn" id="readmail" ${S.inbox?.on ? 'data-inboxoff' : 'data-view="inbox"'}>${S.inbox?.on ? 'Turn off' : 'Set it up'}</button></div></div></div>
    <p class="dim sm" style="margin-top:10px">Only for what ships after you switch it on. Shopify stops sending its own shipping email then, so nobody gets two.</p>
    <div class="acts"><button class="btn" data-mailtest="shipped"${b}>${S.mailBusy ? 'Sending…' : 'Send me a test'}</button></div>`;
};
const mailPart = o => {
  if (S.far || !o || !mailable(o) || mockup()) return '';
  return `<div class="sec"><h3>Emails</h3><p class="text">${esc(o.mail)}</p>${o.mails.length ? `<ul class="hist">${o.mails.map(m => `<li>${m.sent ? `${MAILDID[m.kind]}<span class="dim">, ${esc(when(m.at, true))}</span>` : `<span class="back">Not sent: ${esc(m.woe)}</span>`}</li>`).join('')}</ul>` : ''}
    <div class="acts" style="margin-top:8px"><button class="btn" data-mailto="${o.id} note">Write to the buyer</button>${o.back && o.back.state !== 'buying' ? `<button class="btn" data-mailto="${o.id} back">Email the return label</button>` : ''}</div></div>`;
};
D.mail = d => `<h2>${d.what === 'back' ? 'Email the return label' : 'Write to the buyer'}</h2><p class="dim text" style="margin-top:4px">To ${esc(d.to)}, from ${esc(S.mail?.address || 'your address')}</p>
  ${mailOn() ? '' : '<p class="warn" style="margin-top:12px">Link your email first, under Settings, Emails.</p>'}
  <div class="mailbox"><input id="mail-subject" data-key="subject" aria-label="Subject" maxlength="200" value="${esc(d.typed.subject)}" autocomplete="off"><textarea id="mail-body" data-key="body" rows="11" aria-label="Email">${esc(d.typed.body)}</textarea></div>${d.what === 'back' ? '<p class="dim sm" style="margin-top:8px">The label goes along as a PDF.</p>' : ''}
  ${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}<div class="acts">${mailOn() ? `<button class="btn go" data-mailgo${d.busy ? ' disabled' : ''}>${d.busy ? 'Sending…' : 'Send'}</button>` : '<button class="btn go" data-mailset>Open settings</button>'}<button class="btn" data-shut>Cancel</button></div>`;
const FILLS = [['first', 'First name'], ['order', 'Order number'], ['items', 'What they bought'], ['carrier', 'Shipping company'], ['tracking', 'Tracking number'], ['link', 'Tracking link'], ['shop', 'Your shop']];
D.mailedit = d => `<h2>${MAILS[d.what][0]}</h2><p class="dim" style="margin-top:4px">The words in braces are filled in for each order.</p>
  <div class="mailbox"><input id="mail-subject" data-key="subject" aria-label="Subject" maxlength="200" value="${esc(d.typed.subject)}" autocomplete="off"><textarea id="mail-body" data-key="body" rows="12" aria-label="Email">${esc(d.typed.body)}</textarea></div>
  <div class="chips" style="margin-top:10px">${FILLS.map(([k, t]) => `<button data-mailfill="${k}">${t}</button>`).join('')}</div>
  <div class="acts"><button class="btn go" data-mailkeep>Save</button><button class="btn" data-shut>Cancel</button><button class="btn" data-mailkeep="first">Back to the first words</button></div>`;
const mailDo = async (what, f) => { if (S.mailBusy) return; S.mailBusy = what; S.mailWoe = ''; draw(); let ok = true; try { await f(); } catch (e) { S.mailWoe = String(e); ok = false; } S.mailBusy = ''; await seeMail(); draw(); return ok; };
Object.assign(A, {
  async maillink() { const t = S.mailTyped; if (await mailDo('link', () => invoke('mail_link', { post: { address: t.address, pass: t.pass, host: t.host, port: +t.port || 0 } }))) { S.mailTyped = { address: '', pass: '', host: '', port: '' }; say('It works. Now pick which emails go out.'); draw(); } },
  async mailunlink() { await call('mail_unlink'); await seeMail(); draw(); say('Unlinked. No more emails go out.'); },
  async mailtest(kind) { if (await mailDo('test', () => invoke('mail_try', { kind }))) say(`Sent to ${S.mail.address}. Look in your inbox.`); },
  mailset() { S.dialog = null; A.view('set'); S.part = GROUPS.indexOf('Emails'); draw(); },
  mailedit(what) { S.dialog = { kind: 'mailedit', what, typed: { ...S.mail.words[what] } }; draw(); $('#mail-body').focus(); },
  mailfill(k) { const b = $('#mail-body'), at = b.selectionStart, t = `{${k}}`; b.setRangeText(t, at, b.selectionEnd, 'end'); S.dialog.typed.body = b.value; b.focus(); },
  async mailkeep(first) {
    const d = S.dialog; let all = {}; try { all = JSON.parse(S.settings.mailWords || '{}'); } catch { /* start over */ }
    if (first) delete all[d.what]; else all[d.what] = { subject: d.typed.subject.trim(), body: d.typed.body.trimEnd() };
    await setting('mailWords', JSON.stringify(all)); S.dialog = null; await seeMail(); draw(); say('Saved.');
  },
  async mailto(v) {
    const [id, what] = v.split(' '), o = S.orders.find(o => o.id === +id); if (!S.mail) await seeMail();
    S.dialog = { kind: 'mail', id: o.id, what, to: o.mail, bad: '', busy: false, typed: await call('mail_words', { id: o.id, kind: what }) }; draw();
    const b = $('#mail-body'), at = b.value.indexOf('\n\n') + 2; b.focus(); b.setSelectionRange(at, at);
  },
  async mailgo() {
    const d = S.dialog; if (d.busy) return; d.busy = true; d.bad = ''; draw();
    try { await invoke('mail_send', { id: d.id, kind: d.what, ...d.typed }); S.dialog = null; say('Sent.'); } catch (e) { d.bad = String(e); d.busy = false; }
    await getOrders(); draw();
  },
});
document.addEventListener('input', e => { const f = e.target.dataset?.mailf; if (!f) return; const was = ownServer(S.mailTyped.address); S.mailTyped[f] = e.target.value; if (f === 'address') { if (ownServer(e.target.value) !== was) draw(); else $('#mailhint').innerHTML = mailHint(e.target.value); } });
document.addEventListener('change', guard(async e => {
  const t = e.target;
  if (t.dataset?.mailauto) { await mailDo('auto', () => invoke('mail_auto', { kind: t.dataset.mailauto, on: t.checked })); }
  else if (t.dataset && 'mailpage' in t.dataset) { await mailDo('page', () => invoke('mail_page', { on: t.checked })); }
}));
