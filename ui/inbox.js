'use strict';
// The shop's inbox: what buyers write on the left, the letter in the middle, and the order it is about beside it. inbox.rs reads the mail.
Object.assign(S, { inbox: null, talk: '', mailTab: 'buyers', iq: '', whole: {}, answer: {}, mailPics: {}, inboxTyped: { host: '', port: '' }, inboxWoe: '', inboxBusy: false });
const seeInbox = async () => { if (!S.far) S.inbox = mockup() ? madeUp() : await invoke('inbox_now'); };
const inboxShown = () => !S.far && (mockup() || mailOn());
// In the made-up shop there are a few letters to look around in, about its made-up orders.
const madeUp = () => {
  const own = S.orders.filter(o => !['ebay', 'amazon', 'walmart', 'etsy'].includes(shopOf(o))), sent = own.filter(o => o.status === 'shipped'), o = [sent[0], sent[1], own.find(o => o.status === 'ready')], ago = h => { const d = new Date(Date.now() - h * 36e5 - new Date().getTimezoneOffset() * 6e4); return d.toISOString().slice(0, 19).replace('T', ' '); };
  const one = (id, o, h, subject, text, more = {}) => o && ({ id, who: o.mail || `buyer${id}@example.com`, name: o.to.name, subject, at: ago(h), text, files: [], seen: false, answered: false, out: false, order: o.id, ...more });
  return { on: true, woe: '', list: [
    one(1, o[0], .4, `Where is order ${o[0]?.no}?`, 'Hi,\n\nI was hoping this would be here by now. Can you tell me where it is? My washer is in pieces on the floor.\n\nThank you'),
    one(2, o[1], 3, `Order ${o[1]?.no}`, `Hello,\n\nthe ${(o[1]?.lines[0]?.name || 'part').toLowerCase()} came today, but the clip on one side is broken. Can I send it back or get a new one?`),
    one(3, o[2], 26, 'Will this fit?', `Hi, before you ship it: will the ${(o[2]?.lines[0]?.name || 'part').toLowerCase()} fit a model WTW5000DW1? I found that number inside the lid.`, { seen: true }),
    { id: 4, who: 'orders@partswholesale.example', name: 'Parts Wholesale', subject: 'Your invoice for December', at: ago(30), text: 'Your invoice for December is attached.\n\nParts Wholesale', files: ['Invoice December.pdf'], seen: true, answered: false, out: false, order: 0 },
  ].filter(Boolean) };
};
// Letters that go together: the same person, and the same subject without its Re: and Fwd:.
const plainSubject = s => s.replace(/^((re|fw|fwd|aw|sv)\s*(\[\d+\])?:\s*)+/i, '').trim();
const chats = () => {
  const all = new Map();
  for (const l of S.inbox?.list || []) { const k = `${l.who} ${plainSubject(l.subject).toLowerCase()}`; if (!all.has(k)) all.set(k, []); all.get(k).push(l); }
  // The newest one stands for the lot. Answers alone are not something that came in.
  return [...all].filter(([, l]) => l.some(x => !x.out)).map(([key, l]) => ({ key, l, last: l[0], got: l.find(x => !x.out), order: l.find(x => x.order)?.order || 0, unread: l.some(x => !x.out && !x.seen) }));
};
const unread = () => inboxShown() ? chats().filter(t => t.unread && t.order).length : 0;
const mailTabs = { buyers: ['Buyers', t => t.order], rest: ['Everything else', t => !t.order] };
const mailWhen = at => { const d = new Date(at.replace(' ', 'T')), now = new Date(); return d.toDateString() === now.toDateString() ? d.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' }) : d.toLocaleDateString([], { month: 'short', day: 'numeric' }); };
const chatsNow = () => { const w = S.iq.toLowerCase().split(/\s+/).filter(Boolean), no = t => S.orders.find(o => o.id === t.order)?.no || ''; return chats().filter(t => w.length ? w.every(x => [t.last.who, t.got.name, t.last.subject, t.last.text, no(t)].join(' ').toLowerCase().includes(x)) : mailTabs[S.mailTab][1](t)); };
const inboxTabs = on => { const all = S.inbox?.on ? chats() : []; return `<div class="tabs">${Object.entries(mailTabs).map(([k, [n, f]]) => `<button data-mailtab="${k}" aria-pressed="${on === k}">${n}<span>${all.filter(t => f(t) && t.unread).length || ''}</span></button>`).join('')}<button data-view="news" aria-pressed="${on === 'news'}">Your emails</button></div>`; };
const talkRow = t => `<button class="ibrow${t.unread ? ' new' : ''}" data-chat="${esc(t.key)}" aria-pressed="${t.key === S.talk}"><span class="split"><b>${esc(t.got.name || t.got.who)}</b><small>${esc(mailWhen(t.last.at))}</small></span><span class="ibabout">${esc(plainSubject(t.last.subject) || 'No subject')}</span><small>${t.last.out ? 'You: ' : ''}${esc(cutOld(t.last.text)[0].replace(/\s+/g, ' ').slice(0, 110))}</small></button>`;
// What was written before stands under most answers. It is folded away.
const cutOld = text => {
  const l = text.split('\n'), at = l.findIndex((x, i) => i > 0 && (/^>/.test(x) || /^-{2,}\s*(original message|forwarded message)/i.test(x) || /^On .{8,120}wrote:$/.test(x.trim()) || /^On /.test(x) && /wrote:$/.test((l[i + 1] || '').trim())));
  return at < 1 ? [text, ''] : [l.slice(0, at).join('\n').trimEnd(), l.slice(at).join('\n')];
};
const oneLetter = l => {
  const [now, old] = cutOld((S.whole[l.id] || l).text), pics = S.mailPics[l.id];
  return `<article class="letter${l.out ? ' mine' : ''}"><div class="split"><b>${l.out ? 'You' : esc(l.name || l.who)}</b><small class="dim">${esc(when(l.at, true))}</small></div>${l.out ? '' : `<small class="dim text">${esc(l.who)}</small>`}<div class="ibwords text">${esc(now || 'No words, only files.')}</div>${old ? `<details><summary>What was written before</summary><div class="ibwords text dim">${esc(old)}</div></details>` : ''}
    ${l.files.length ? `<div class="mfiles">${pics ? pics.map((p, n) => p ? `<button class="mpic" data-mailzoom="${l.id} ${n}" aria-label="Bigger view of ${esc(l.files[n] || 'the picture')}"><img src="${p}" alt=""></button>` : '').join('') : ''}${l.files.map((f, n) => pics?.[n] ? '' : `<button class="btn" data-mailfile="${l.id} ${n}">${icon('file')}${esc(f)}</button>`).join('')}${!pics && l.files.some(f => /\.(jpe?g|png|webp)$/i.test(f)) ? `<button class="btn" data-mailpics="${l.id}">${S.mailPicking === l.id ? 'Getting them…' : 'Show pictures'}</button>` : ''}</div>` : ''}</article>`;
};
// The same pages as in carriers.rs.
const trackPage = o => { const n = o.label.tracking.replace(/\s/g, ''), c = (o.label.carrier || '').toLowerCase(); return /usps/.test(c) ? `https://tools.usps.com/go/TrackConfirmAction?tLabels=${n}` : /ups/.test(c) ? `https://www.ups.com/track?tracknum=${n}` : /fedex/.test(c) ? `https://www.fedex.com/fedextrack/?trknbr=${n}` : /dhl/.test(c) ? `https://www.dhl.com/us-en/home/tracking.html?tracking-id=${n}` : ''; };
// Answers that only need what the order says already.
const answers = o => {
  const hi = `Hi ${(o?.to.name || S.talkNow?.got.name || 'there').split(' ')[0]},\n\n`, end = `\n\n${S.settings.mailShop || S.mail?.name || (() => { try { return JSON.parse(S.settings.from || '{}').name || ''; } catch { return ''; } })()}`.trimEnd();
  if (!o) return [['Thanks', `${hi}Thank you for your message.${end}`]];
  const l = o.label, there = l.tracking && o.status === 'shipped', link = there ? trackPage(o) : '', day = d => new Date(d).toLocaleDateString([], { weekday: 'long', month: 'long', day: 'numeric' }), got = o.track?.state === 'delivered';
  return [
    ['Where it is', there ? `${hi}Your order ${o.no} ${got ? `was delivered, as ${l.carrier || 'the shipping company'} tells us` : `is on its way with ${l.carrier || 'the shipping company'}`}. The tracking number is ${l.tracking}.${link ? `\n${link}` : ''}${end}` : `${hi}Your order ${o.no} hasn’t left yet.${o.due ? ` It goes out by ${day(o.due)}.` : ' It goes out soon.'} You get the tracking number as soon as it does.${end}`],
    ['Send it back', `${hi}I’m sorry that it isn’t right. You can send it back. I’ll email you a label for it, and once it is here you get your money back or a new one, whichever you like.\n\nWhich would you prefer?${end}`],
    ...(resentFor(o).some(x => x.status !== 'shipped') ? [['A new one', `${hi}I’m sorry about that. A new one goes out to you soon, and it costs you nothing. You get the tracking number as soon as it leaves.${end}`]] : []),
    ['A photo, please', `${hi}Could you send me a photo of it, and one of the number that stands on the part? Then I can tell you what to do next.${end}`],
  ];
};
const mailSide = o => {
  if (!o) return '<div class="pane mside"><h2>No order</h2><p class="dim" style="margin-top:6px">This email doesn’t belong to an order here.</p></div>';
  const st = STATE[o.status] || ['', ''];
  return `<div class="pane mside"><div class="split"><h2>${esc(o.no)}</h2><button class="btn" data-mailorder="${o.id}">Open</button></div><p class="at" style="margin-top:6px">${logo(shopOf(o))}${esc(STORE[shopOf(o)] || '')}, ${esc(st[0])}</p>
    <ul class="ibparts">${o.lines.map((l, k) => `<li>${linePhoto(o, k)}<span>${esc(thing(l))}${partOf(l) ? `<small class="mono dim">${esc(partOf(l))}</small>` : ''}</span></li>`).join('')}</ul>
    <dl class="ibfacts"><dt>Placed</dt><dd>${esc(when(o.placed))}</dd>${o.label.tracking ? `<dt>Tracking</dt><dd class="mono text">${esc(o.label.tracking)}</dd>` : ''}${o.track?.state ? `<dt>Now</dt><dd>${esc(PLACES[o.track.state]?.[0] || o.track.state)}</dd>` : ''}<dt>Total</dt><dd>${money(o.total)}</dd><dt>Ships to</dt><dd>${esc([o.to.name, o.to.city, o.to.state].filter(Boolean).join(', '))}</dd></dl>${resentFor(o).length ? `<p class="sm" style="margin-top:10px">Sent again: ${resentFor(o).map(x => `${esc(x.no)}, ${x.status === 'shipped' ? 'on its way' : 'waiting to ship'}`).join('; ')}</p>` : ''}${mayResend(o) ? `<div class="acts"><button class="btn" data-resend="${o.id}">Send a replacement</button></div>` : ''}</div>`;
};
V.inbox = () => {
  const x = S.inbox;
  if (!x) { seeInbox().then(() => S.view === 'inbox' && draw()); return '<div class="col"><div class="head"><h1>Inbox</h1></div><div class="pane"><p class="dim">Looking…</p></div></div>'; }
  if (!x.on) return `<div class="col"><div class="head"><h1>Inbox</h1>${inboxTabs('buyers')}</div><div class="pane"><div class="empty"><h2>Read and answer your email here</h2><p>What buyers write shows up next to their order. It reads the inbox of ${esc(S.mail?.address || 'your address')}, and keeps the last 30 days on this ${ALONE ? 'phone' : 'PC'}.</p>${S.inboxHost ? `<div class="set" style="margin:14px auto 0;max-width:420px;text-align:left"><label for="inbox-host">Server for reading</label><input id="inbox-host" data-inboxf="host" value="${esc(S.inboxTyped.host)}" placeholder="imap.example.com" autocomplete="off" spellcheck="false"><label for="inbox-port">Port</label><input id="inbox-port" data-inboxf="port" inputmode="numeric" value="${esc(S.inboxTyped.port)}" placeholder="993" autocomplete="off"></div>` : ''}${S.inboxWoe ? `<p class="warn" style="margin-top:14px">${esc(S.inboxWoe)}</p>` : ''}<div class="acts"><button class="btn go" data-inboxon${S.inboxBusy ? ' disabled' : ''}>${S.inboxBusy ? 'Reading your inbox…' : 'Turn it on'}</button></div></div></div></div>`;
  const all = chats(), list = chatsNow(), t = all.find(t => t.key === S.talk), o = t && S.orders.find(o => o.id === t.order), d = t && (S.answer[t.key] ??= ''); S.talkNow = t;
  return `<div class="col"><div class="head"><h1>Inbox</h1>${inboxTabs(S.iq ? '' : S.mailTab)}<span class="grow"></span><input id="iq" type="search" placeholder="Search" aria-label="Search emails" value="${esc(S.iq)}" autocomplete="off" spellcheck="false"><button class="btn" data-newletter>Write an email</button></div>
    ${x.woe ? `<p class="warn">${esc(x.woe)}</p>` : ''}
    <div class="mgrid${t ? '' : ' bare'}"><div class="pane flat mlist" id="mlist">${list.map(talkRow).join('') || `<p class="empty">${S.iq ? 'Nothing found.' : S.mailTab === 'buyers' ? 'No emails from buyers.' : 'Nothing here.'}</p>`}</div>
    ${t ? `<div class="mtalk"><div class="pane mread"><div class="split top"><h2 class="text">${esc(plainSubject(t.last.subject) || 'No subject')}</h2><span class="mbtns"><button class="btn" data-mailaway="archive">Archive</button><button class="btn" data-mailaway="trash">Delete</button></span></div>${[...t.l].reverse().map(oneLetter).join('')}</div>
      <div class="pane manswer"><textarea id="answer" rows="${d.split('\n').length > 4 ? 10 : 4}" aria-label="Your answer" placeholder="Answer ${esc(t.got.name || t.got.who)}">${esc(d)}</textarea><div class="split"><span class="chips">${answers(o).map(([n], i) => `<button data-answer="${i}">${esc(n)}</button>`).join('')}</span><button class="btn go" data-answergo${S.answering ? ' disabled' : ''}>${S.answering ? 'Sending…' : 'Send'}</button></div>${S.answerWoe ? `<p class="warn">${esc(S.answerWoe)}</p>` : ''}</div></div>${mailSide(o)}` : '<div class="pane mnone"><p class="empty">Pick an email to read it.</p></div>'}</div></div>`;
};
D.newletter = d => `<h2>Write an email</h2><p class="dim" style="margin-top:4px">From ${esc(S.mail?.address || 'your address')}</p><div class="mailbox"><label>To<input id="new-to" data-key="to" type="email" value="${esc(d.typed.to)}" autocomplete="off" spellcheck="false"></label><label>Subject<input id="new-subject" data-key="subject" maxlength="200" value="${esc(d.typed.subject)}" autocomplete="off"></label><textarea id="new-body" data-key="body" rows="10" aria-label="Email">${esc(d.typed.body)}</textarea></div>${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}<div class="acts"><button class="btn go" data-newgo${d.busy ? ' disabled' : ''}>${d.busy ? 'Sending…' : 'Send'}</button><button class="btn" data-shut>Cancel</button></div>`;
D.mailpic = d => `<img class="mbig" src="${S.mailPics[d.id][d.n]}" alt="${esc(d.name)}"><div class="acts"><button class="btn" data-mailfile="${d.id} ${d.n}">Save it</button><button class="btn" data-shut>Close</button></div>`;
const talkOf = () => chats().find(t => t.key === S.talk);
Object.assign(A, {
  mailtab(k) { S.view = 'inbox'; S.mailTab = k; S.iq = ''; S.talk = ''; draw(); },
  async chat(k) {
    S.talk = k; S.answerWoe = ''; const t = talkOf(), old = t.l.filter(l => !l.out && !l.seen); old.forEach(l => { l.seen = true; }); draw(); $('.mread').scrollTop = 1e6;
    if (mockup()) return;
    const more = t.l.filter(l => !S.whole[l.id] && l.text.length >= 200).map(l => l.id);
    if (more.length) { for (const l of await invoke('letters_read', { ids: more })) S.whole[l.id] = l; if (S.view === 'inbox' && S.talk === k && document.activeElement?.id !== 'answer') draw(); }
    if (old.length) invoke('letters_seen', { ids: old.map(l => l.id), on: true }).catch(() => { /* the next look says how it is */ });
  },
  async mailaway(what) {
    const t = talkOf(), list = chatsNow(), at = list.findIndex(x => x.key === t.key), next = list[at + 1] || list[at - 1];
    if (mockup()) S.inbox.list = S.inbox.list.filter(l => !t.l.includes(l)); else { await call('letters_away', { ids: t.l.map(l => l.id), trash: what === 'trash' }); await seeInbox(); }
    S.talk = ''; draw(); say(what === 'trash' ? 'In the trash of your mail now.' : 'Archived.'); if (next) await A.chat(next.key);
  },
  answer(n) { const t = talkOf(), o = S.orders.find(o => o.id === t.order); S.answer[t.key] = answers(o)[+n][1]; draw(); $('#answer').focus(); },
  async answergo() {
    const t = talkOf(), body = $('#answer').value.trim(); if (!body || S.answering) return;
    if (mockup()) return say('This is the made-up shop, so nothing goes out.');
    S.answering = true; S.answerWoe = ''; draw();
    try { await invoke('letter_send', { letter: t.got.id, to: '', subject: `Re: ${plainSubject(t.got.subject)}`, body }); S.answer[t.key] = ''; say(`Sent to ${t.got.who}.`); } catch (e) { S.answerWoe = String(e); }
    S.answering = false; await seeInbox(); draw();
  },
  newletter() { S.dialog = { kind: 'newletter', bad: '', busy: false, typed: { to: '', subject: '', body: '' } }; draw(); $('#new-to').focus(); },
  async newgo() {
    const d = S.dialog; if (d.busy) return; if (mockup()) return say('This is the made-up shop, so nothing goes out.'); d.busy = true; d.bad = ''; draw();
    try { await invoke('letter_send', { letter: 0, ...d.typed }); S.dialog = null; say('Sent.'); } catch (e) { d.bad = String(e); d.busy = false; }
    draw();
  },
  async mailpics(id) { S.mailPicking = +id; draw(); try { S.mailPics[id] = await invoke('letter_pictures', { id: +id }); } finally { S.mailPicking = 0; draw(); } },
  mailzoom(v) { const [id, n] = v.split(' ').map(Number); S.dialog = { kind: 'mailpic', id, n, name: '' }; draw(); },
  async mailfile(v) { if (mockup()) return say('This is a made-up email, so there is no file.'); const [id, n] = v.split(' ').map(Number); say(`Saved in Downloads as ${await invoke('letter_file', { id, n })}.`); },
  mailorder(id) { const o = S.orders.find(o => o.id === +id); S.view = 'orders'; S.tab = o.status; S.picked.clear(); S.order = o.id; draw(); },
  async inboxon() {
    S.inboxBusy = true; S.inboxWoe = ''; draw();
    try { await invoke('inbox_on', { host: S.inboxTyped.host, port: +S.inboxTyped.port || 0 }); await seeInbox(); } catch (e) { S.inboxWoe = String(e); S.inboxHost = true; }
    S.inboxBusy = false; draw();
  },
  async inboxoff() { await call('inbox_off'); await seeInbox(); draw(); say('Off. Your emails are still where they were.'); },
});
document.addEventListener('input', e => {
  const t = e.target;
  if (t.id === 'answer') { const x = talkOf(); if (x) S.answer[x.key] = t.value; }
  else if (t.id === 'iq') { S.iq = t.value; $('#mlist').innerHTML = chatsNow().map(talkRow).join('') || '<p class="empty">Nothing found.</p>'; }
  else if (t.dataset?.inboxf) S.inboxTyped[t.dataset.inboxf] = t.value;
});
listen('inbox', async () => { await seeInbox(); if (S.view === 'inbox' ? !S.dialog : calm()) draw(); });
