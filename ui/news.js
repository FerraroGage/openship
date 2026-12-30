'use strict';
// The seller's own emails: holidays, sales, reminders and new parts, and the people who asked for them. news.rs sends them.
Object.assign(S, { news: null, folk: null, folkq: '', newsBusy: '' });
const seeNews = async () => { if (!S.far) S.news = await invoke('news_now'); };
const NEWSKINDS = {
  holiday: ['A holiday', 'Goes out by itself on Christmas, Black Friday or any other one, every year if you like.', 'spark'],
  sale: ['A sale', 'Goes out on the day you pick.', 'tag'],
  parts: ['New parts', 'Lists what you put up for sale since the last one. Nothing goes out when there is nothing new.', 'box'],
  reminder: ['A reminder', 'So many days after somebody bought something, like a new water filter after six months.', 'clock'],
  note: ['Something else', 'Any other news, on the day you pick.', 'mail'],
};
const WISH = { newyear: 'Happy New Year', valentine: 'Happy Valentine’s Day', presidents: 'Our Presidents’ Day sale', easter: 'Happy Easter', mothers: 'Happy Mother’s Day', memorial: 'Remembering on Memorial Day', fathers: 'Happy Father’s Day', july4: 'Happy Fourth of July', labor: 'Happy Labor Day', halloween: 'Happy Halloween', thanksgiving: 'Happy Thanksgiving', blackfriday: 'Black Friday at {shop}', cybermonday: 'Cyber Monday at {shop}', christmas: 'Merry Christmas' };
const SALES = ['blackfriday', 'cybermonday', 'presidents'];
const feastWords = k => ({ subject: `${WISH[k] || 'Hello'}${WISH[k]?.includes('{shop}') ? '' : ' from {shop}'}`, body: SALES.includes(k) ? `Hi {first},\n\nIt’s on: \n\nThank you for buying from us.\n\n{shop}` : k === 'memorial' ? 'Hi {first},\n\nToday we remember those who gave their lives for this country. Orders that come in today go out tomorrow.\n\n{shop}' : `Hi {first},\n\n${WISH[k] || 'Hello'}! Thank you for buying from us this year.\n\nOrders that come in over the holiday go out as soon as we’re back.\n\n{shop}` });
const newsWords = { sale: { subject: 'A sale at {shop}', body: 'Hi {first},\n\n\n\n{shop}' }, parts: { subject: 'New parts at {shop}', body: 'Hi {first},\n\nThese are new:\n\n{parts}\n\n{shop}' }, reminder: { subject: 'Time for a new one?', body: 'Hi {first},\n\na while ago you bought this from us:\n\n{items}\n\nIt may be time to change it. Just answer this email if you need another one.\n\n{shop}' }, note: { subject: 'News from {shop}', body: 'Hi {first},\n\n\n\n{shop}' } };
const isoDay = d => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
const dayWords = s => new Date(`${s}T12:00`).toLocaleDateString([], { weekday: 'short', month: 'short', day: 'numeric', ...(s.slice(0, 4) === String(new Date().getFullYear()) ? {} : { year: 'numeric' }) });
const clockWords = c => new Date(`2027-01-01T${c || '10:00'}`).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
const AGAIN = { '': 'Only once', week: 'Every week', month: 'Every month', year: 'Every year' };
const newsWhen = n => n.kind === 'reminder' ? `${many(n.after, 'day')} after ${n.word ? `somebody bought a ${n.word}` : 'an order'}` : `${dayWords(n.day)} at ${clockWords(n.clock)}${n.every ? `, ${AGAIN[n.every].toLowerCase()}` : ''}`;
const newsRow = n => `<li><div><b>${esc(n.title)}</b><small>${n.live || !n.last ? `${n.live ? 'Goes out' : 'Set for'} ${esc(newsWhen(n))}` : ''}${n.sent ? `${n.live || !n.last ? '. ' : ''}Sent ${many(n.sent, 'time')}${n.last ? `, last on ${esc(dayWords(n.last))}` : ''}` : ''}</small>${n.woe ? `<small class="bad">${esc(n.woe)}</small>` : ''}</div><span class="mbtns"><button class="btn" data-newsedit="${n.id}">Change</button><button class="btn${n.live ? '' : ' go'}" data-newslive="${n.id}">${n.live ? 'Turn off' : 'Turn on'}</button></span></li>`;
// What has to be there before anything can go out, one thing at a time.
const newsLacks = { mail: ['Link your email first', 'Emails go out from your own address.', '<button class="btn go" data-mailset>Link it</button>'], inbox: ['Turn the inbox on first', 'When somebody answers with “unsubscribe”, OpenShip takes them off the list. It has to read your inbox for that.', '<button class="btn go" data-mailtab="buyers">Open the inbox</button>'], address: ['Fill in your address first', 'The law wants your business address under these emails.', '<button class="btn go" data-newsaddress>Open settings</button>'] };
V.news = () => {
  const x = S.news;
  if (!x) { seeNews().then(() => S.view === 'news' && draw()); }
  const head = `<div class="head"><h1>Inbox</h1>${inboxTabs('news')}<span class="grow"></span>${x ? '<button class="btn go" data-newnews>New email</button>' : ''}</div>`;
  if (!x) return `<div class="col">${head}<div class="pane"><p class="dim">Looking…</p></div></div>`;
  const lack = newsLacks[x.lacks];
  return `<div class="col">${head}<div class="pane"><div class="newsw">
    ${lack && !mockup() ? `<div class="dup split"><span><b>${lack[0]}</b><br><span class="dim">${lack[1]}</span></span>${lack[2]}</div>` : ''}
    <div class="split"><div><h2>${x.people ? `${many(x.people, 'person', 'people')} on your list` : 'Nobody is on your list yet'}</h2><p class="dim">Only people who said yes to emails from you. Buyers from eBay, Amazon and Walmart can’t be on it.</p></div><button class="btn${x.people ? '' : ' go'}" data-folk>${x.people ? 'See the list' : 'Add people'}</button></div>
    ${x.list.length ? `<ul class="counts newsl">${x.list.map(newsRow).join('')}</ul>` : `<div class="kinds">${Object.entries(NEWSKINDS).map(([k, [n, t]]) => `<button data-newnews="${k}"><b>${n}</b><small>${t}</small></button>`).join('')}</div>`}
  </div></div></div>`;
};
D.newnews = () => `<h2>What is it about?</h2><div class="kinds">${Object.entries(NEWSKINDS).map(([k, [n, t]]) => `<button data-newnews="${k}"><b>${n}</b><small>${t}</small></button>`).join('')}</div><div class="acts"><button class="btn" data-shut>Cancel</button></div>`;
const NFILL = { holiday: ['first', 'shop'], sale: ['first', 'shop'], note: ['first', 'shop'], parts: ['first', 'parts', 'shop'], reminder: ['first', 'items', 'shop'] }, NSAY = { first: 'First name', shop: 'Your shop', parts: 'The new parts', items: 'What they bought' };
D.news = d => {
  const n = d.typed, pickDay = `<label>Day<input id="news-day" type="date" data-key="day" min="${isoDay(new Date())}" value="${esc(n.day)}"></label>`;
  return `<h2>${esc(NEWSKINDS[n.kind][0])}</h2><div class="mailbox"><div class="newsw3">
    ${n.kind === 'holiday' ? `<label>Holiday<select id="news-feast" data-newsf="feast">${S.news.feasts.map(([k, t, day]) => `<option value="${k}"${k === n.feast ? ' selected' : ''}>${esc(t)}, ${dayWords(day)}</option>`).join('')}</select></label><label>Goes out<select data-newsf="before">${[0, 1, 2, 3, 5, 7, 10, 14].map(b => `<option value="${b}"${b === n.before ? ' selected' : ''}>${b ? `${many(b, 'day')} before` : 'On the day'}</option>`).join('')}</select></label>`
      : n.kind === 'reminder' ? `<label>Days after it shipped<input id="news-after" type="number" min="1" max="1500" data-key="after" value="${n.after}"></label><label>Only for parts with this word<input id="news-word" data-key="word" value="${esc(n.word)}" placeholder="filter" autocomplete="off"></label>` : pickDay}
    ${n.kind === 'reminder' ? '' : `<label>Time<input id="news-clock" type="time" data-key="clock" value="${esc(n.clock)}"></label><label>Again<select data-newsf="every">${Object.entries(AGAIN).filter(([k]) => n.kind !== 'holiday' || !k || k === 'year').map(([k, t]) => `<option value="${k}"${k === n.every ? ' selected' : ''}>${t}</option>`).join('')}</select></label>`}</div>
    <label>Subject<input id="news-subject" data-key="subject" maxlength="200" value="${esc(n.subject)}" autocomplete="off"></label><textarea id="news-body" data-key="body" rows="9" aria-label="Email">${esc(n.body)}</textarea></div>
    <div class="chips" style="margin-top:10px">${NFILL[n.kind].map(k => `<button data-newsfill="${k}">${NSAY[k]}</button>`).join('')}</div>
    <p class="dim sm" style="margin-top:10px">Under it stands your shop’s name and address${S.news.stands ? ` (${esc(S.news.stands)})` : ''}, and how to stop these emails.</p>
    ${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}
    <div class="acts"><button class="btn go" data-newskeep${d.busy ? ' disabled' : ''}>Save</button><button class="btn" data-newstest${d.busy ? ' disabled' : ''}>${d.busy === 'test' ? 'Sending…' : 'Send me a test'}</button><button class="btn" data-shut>Cancel</button>${n.id ? '<button class="btn" data-newsdrop>Delete it</button>' : ''}</div>`;
};
// The last look before it goes to everybody.
D.newsyes = d => {
  const n = d.n, c = S.news.people, big = c > S.news.a_day;
  return `<h2>Turn it on?</h2><p style="margin-top:6px">${n.kind === 'reminder' ? `Everybody on your list who bought ${n.word ? `a ${esc(n.word)}` : 'something'} gets this ${many(n.after, 'day')} later.` : `It goes to ${many(c, 'person', 'people')} on ${esc(dayWords(n.day))} at ${clockWords(n.clock)}${n.every ? `, and then ${AGAIN[n.every].toLowerCase()}` : ''}.`}</p>${big && n.kind !== 'reminder' ? `<p class="dim" style="margin-top:6px">OpenShip sends ${S.news.a_day} a day, so that your mail provider doesn’t block you. It takes ${many(Math.ceil(c / S.news.a_day), 'day')}.</p>` : ''}<p class="dim" style="margin-top:6px">The PC has to be on with OpenShip open.</p>
    <div class="see newsp"><b>${esc(n.subject)}</b><p class="ibwords text">${esc(n.body)}</p></div><div class="acts"><button class="btn go" data-newsgo>${n.kind === 'reminder' ? 'Turn it on' : `Yes, send it on ${esc(dayWords(n.day))}`}</button><button class="btn" data-shut>Not yet</button></div>`;
};
const folkRows = () => { const w = S.folkq.toLowerCase(), l = (S.folk || []).filter(p => !w || `${p.mail} ${p.name}`.toLowerCase().includes(w)); return `${l.slice(0, 200).map(p => `<li><div><b>${esc(p.name || p.mail)}</b><small>${esc(p.name ? p.mail : '')}${p.gone ? `${p.name ? '. ' : ''}Left the list on ${esc(when(p.gone))}` : ''}</small></div>${p.gone ? '' : `<button class="btn" data-folkoff="${esc(p.mail)}">Take off</button>`}</li>`).join('') || '<li><div class="dim">Nobody found.</div></li>'}`; };
D.folk = d => `<h2>Who gets your emails</h2><p class="dim" style="margin-top:4px">Only people who said yes, for example at your website’s checkout. Whoever leaves stays off, also when you add them again.</p>
  ${S.news.from.length ? `<div class="acts">${S.news.from.map(s => `<button class="btn" data-folkfrom="${s}"${d.busy ? ' disabled' : ''}>${logo(s)}${d.busy === s ? 'Asking…' : `Get them from ${STORE[s]}`}</button>`).join('')}</div>` : ''}
  <div class="mailbox"><label>Or paste them, one to a line<textarea id="folk-new" data-key="text" rows="4" placeholder="Ann Example, ann@example.com">${esc(d.typed.text)}</textarea></label></div>
  <div class="ck" style="margin-top:8px"><input type="checkbox" id="folk-yes"${d.agreed ? ' checked' : ''}><label for="folk-yes">These people said yes to emails from my shop</label></div>
  <div class="acts" style="margin-top:8px"><button class="btn go" data-folkadd>Add them</button><label class="btn">Take a file<input type="file" id="folk-file" accept=".csv,.txt,.tsv" hidden></label></div>
  ${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}
  ${S.folk?.length ? `<input id="folkq" type="search" placeholder="Search" aria-label="Search people" value="${esc(S.folkq)}" style="margin-top:14px" autocomplete="off"><ul class="counts" id="folkl">${folkRows()}</ul>` : ''}<div class="acts"><button class="btn" data-shut>Close</button></div>`;
const seeFolk = async () => { [S.folk] = await Promise.all([invoke('people_now'), seeNews()]); };
const newsOf = id => S.news.list.find(n => n.id === +id);
Object.assign(A, {
  async newnews(k) {
    if (!k) { S.dialog = { kind: 'newnews' }; return draw(); }
    const f = S.news.feasts[0], soon = new Date(); soon.setDate(soon.getDate() + 1);
    S.dialog = { kind: 'news', bad: '', busy: '', typed: { id: 0, kind: k, title: '', ...(k === 'holiday' ? feastWords(f[0]) : newsWords[k]), day: k === 'holiday' ? f[2] : isoDay(soon), clock: '10:00', every: k === 'holiday' ? 'year' : k === 'parts' ? 'month' : '', feast: k === 'holiday' ? f[0] : '', before: 0, after: 180, word: '', live: false } }; draw(); $('#news-subject').focus();
  },
  newsedit(id) { S.dialog = { kind: 'news', bad: '', busy: '', typed: { ...newsOf(id) } }; draw(); },
  newsfill(k) { const b = $('#news-body'); b.setRangeText(`{${k}}`, b.selectionStart, b.selectionEnd, 'end'); S.dialog.typed.body = b.value; b.focus(); },
  async newskeep() {
    const d = S.dialog, n = { ...d.typed, after: +d.typed.after || 1, before: +d.typed.before || 0 };
    n.title = n.kind === 'holiday' ? S.news.feasts.find(f => f[0] === n.feast)[1] : n.kind === 'reminder' && n.word ? `Reminder: ${n.word}` : n.subject.replaceAll('{shop}', '').replace(/\s+(at|from)\s*$/, '').trim() || NEWSKINDS[n.kind][0];
    d.busy = 'save'; d.bad = ''; draw();
    try { const id = await invoke('news_save', { news: n }); await seeNews(); S.dialog = null; draw(); if (!S.news.lacks && S.news.people && !newsOf(id)?.live) A.newslive(id); else say('Saved. Turn it on when it’s ready to go out.'); } catch (e) { d.bad = String(e); d.busy = ''; draw(); }
  },
  async newstest() { const d = S.dialog; d.busy = 'test'; d.bad = ''; draw(); try { say(`Sent to ${await invoke('news_try', { news: { ...d.typed, after: +d.typed.after || 1, before: +d.typed.before || 0 } })}.`); } catch (e) { d.bad = String(e); } d.busy = ''; draw(); },
  async newsdrop() { await call('news_drop', { id: S.dialog.typed.id }); S.dialog = null; await seeNews(); draw(); say('Deleted.'); },
  async newslive(id) {
    const n = newsOf(id); if (n.live) { await call('news_live', { id: n.id, on: false }); await seeNews(); draw(); return say('Off. It doesn’t go out.'); }
    if (n.kind !== 'reminder' && !S.news.people) return A.folk();
    S.dialog = { kind: 'newsyes', n }; draw();
  },
  async newsgo() { const n = S.dialog.n; await call('news_live', { id: n.id, on: true }); S.dialog = null; await seeNews(); draw(); say('It’s on.'); },
  async folk() { S.folkq = ''; S.dialog = { kind: 'folk', bad: '', busy: '', agreed: false, typed: { text: '' } }; await seeFolk(); draw(); },
  async folkadd() { const d = S.dialog; d.bad = ''; try { const n = await invoke('people_add', { text: d.typed.text, agreed: d.agreed }); d.typed.text = ''; d.agreed = false; await seeFolk(); say(n ? `${many(n, 'person', 'people')} added.` : 'Nobody new in that.'); } catch (e) { d.bad = String(e); } draw(); },
  async folkfrom(store) { const d = S.dialog; d.busy = store; d.bad = ''; draw(); try { const n = await invoke('people_from', { store }); await seeFolk(); say(n ? `${many(n, 'person', 'people')} added.` : `Nobody new at ${STORE[store]}.`); } catch (e) { d.bad = String(e); } d.busy = ''; draw(); },
  async folkoff(mail) { await call('people_off', { mail }); await seeFolk(); draw(); say(`${mail} gets no more of these.`); },
  newsaddress() { S.dialog = null; A.view('set'); S.part = GROUPS.indexOf('Shipping'); draw(); },
});
document.addEventListener('change', guard(async e => {
  const t = e.target, d = S.dialog;
  if (t.dataset?.newsf && d) {
    const n = d.typed, was = feastWords(n.feast); n[t.dataset.newsf] = t.dataset.newsf === 'before' ? +t.value : t.value;
    // The words follow the holiday for as long as nobody changed them.
    if (t.dataset.newsf === 'feast' && n.subject === was.subject && n.body === was.body) Object.assign(n, feastWords(n.feast));
    if (n.feast) n.day = S.news.feasts.find(f => f[0] === n.feast)[2]; draw();
  } else if (t.id === 'folk-yes') d.agreed = t.checked;
  else if (t.id === 'folk-file' && t.files[0]) { d.typed.text = (await t.files[0].text()).slice(0, 5e6); draw(); }
}));
document.addEventListener('input', e => { if (e.target.id === 'folkq') { S.folkq = e.target.value; $('#folkl').innerHTML = folkRows(); } });
listen('news', async () => { await seeNews(); if (S.view === 'news' && !S.dialog) draw(); });
