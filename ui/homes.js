'use strict';
// The side bar: one home for each thing, in three groups. The order and what is left out can be changed. The setting
// "sideBar" keeps { order: [ids and lines], off: [ids] }. On a phone four of them stand at the bottom, and the rest is
// behind More.
const HOMES = [
  ['home', 'Home', 'home'], ['orders', 'Orders', 'list'], ['pack', 'Pack', 'box'], ['shipments', 'Shipments', 'truck'], ['returns', 'Returns', 'back'],
  ['items', 'Products', 'tag'], ['buyers', 'Buyers', 'user'], ['inbox', 'Inbox', 'mail', () => inboxShown()],
  ['reports', 'Reports', 'chart'], ['stores', 'Stores', 'link'], ['devices', 'Devices', 'phone', () => devicesTab()], ['set', 'Settings', 'gear'],
];
const homeBy = new Map(HOMES.map(h => [h[0], h])), BAR = ['home', 'orders', 'pack', 'shipments', 'returns', '-1', 'items', 'buyers', 'inbox', '-2', 'reports', 'stores', 'devices', 'set'], THUMB = ['home', 'orders', 'pack', 'items'];
const barKept = () => { let v = {}; try { v = JSON.parse(pref('sideBar') || '{}') || {}; } catch { /* the usual one */ } return { order: Array.isArray(v.order) ? BAR.reduce((l, k) => l.includes(k) ? l : putBack([...l, k], BAR, k), v.order.filter(k => BAR.includes(k))) : BAR, off: Array.isArray(v.off) ? v.off.filter(k => k !== 'set') : [] }; };
const mayHome = k => !(limited() && CLOSED.includes(k)) && (homeBy.get(k)?.[3]?.() ?? true);
// Pages that belong to one of them.
const homeOf = v => ['items', 'places', 'reorder', 'arrive', 'count', 'ebay', 'part'].includes(v) ? 'items' : v === 'news' ? 'inbox' : v === 'switch' ? 'stores' : v;
// What waits there: how many, how to say it, and whether something is wrong.
const waitsAt = k => {
  if (k === 'orders') return [tally_().tab.ready || 0, 'to ship'];
  if (k === 'shipments') return [tally_().problem, 'with a problem', 1];
  if (k === 'returns') return [tally_().back, 'still to come back'];
  if (k === 'inbox') return [unread(), 'not read'];
  if (k === 'stores') return [[...S.stores, ...S.carriers].filter(x => x.woe).length, 'needs you', 1];
  return [0];
};
const waitBadge = k => { const [n, t, bad] = waitsAt(k); return n ? `<i${bad ? ' class="bad"' : ''} aria-label="${n} ${t}" title="${n} ${t}">${count(n)}</i>` : ''; };
const sideBar = () => {
  const { order, off } = barKept(), here = homeOf(S.view), few = limited(), l = order.filter(k => !off.includes(k) && (k[0] === '-' || mayHome(k)));
  const rows = l.map((k, n) => {
    if (k[0] === '-') return n && l[n + 1] && l[n + 1][0] !== '-' ? '<hr>' : '';
    const [, t, i] = homeBy.get(k); return `<button data-view="${k}" class="${few || THUMB.includes(k) ? 'thumb' : ''}"${here === k ? ' aria-current="page"' : ''}>${icon(i)}<span>${t}</span>${waitBadge(k)}</button>`;
  }).join('');
  // Behind More waits what stands there, so the dot on it says that something does.
  const rest = few ? [] : HOMES.map(h => h[0]).filter(k => !THUMB.includes(k) && mayHome(k));
  return rows + (few ? '' : `<button data-view="more"${here === 'more' || rest.includes(here) ? ' aria-current="page"' : ''}>${icon('more')}<span>More</span>${SMALL.matches && rest.some(k => waitsAt(k)[0]) ? '<i class="dot" aria-label="Something waits there"></i>' : ''}</button><button class="barset" data-barset title="Change this side bar">${icon('looks')}<span>Change this side bar</span></button>`);
};
const keepBar = async v => { const done = setting('sideBar', v.order.join() === BAR.join() && !v.off.length ? '' : JSON.stringify(v)); draw(); await done; };
SORTED.bar = { way: 'y', usual: () => BAR, keep(keys) { const { order, off } = barKept(); return keepBar({ order: order.reduce((l, k) => l.includes(k) ? l : putBack([...l, k], order, k), keys), off }); } };
D.barset = () => {
  const { order, off } = barKept();
  return `${headed('Change this side bar', 'Drag the rows into your order. What you untick is hidden from the side bar, and nothing is lost: it comes back when you tick it again.', 'h2')}
    ${sortRows('bar', order.filter(k => k[0] === '-' || mayHome(k)).map(k => k[0] === '-' ? [k, '<u class="aline"></u><small class="dim">Line</small>', !off.includes(k), false] : [k, homeBy.get(k)[1], !off.includes(k), k === 'set', homeBy.get(k)[2]]), 'barshow')}
    <div class="acts"><button class="btn go" data-shut>Done</button><button class="btn" data-usualbar${pref('sideBar') ? '' : ' disabled'}>Usual side bar</button></div>`;
};
A.barset = () => { S.dialog = { kind: 'barset' }; draw(); };
A.usualbar = () => keepBar({ order: BAR, off: [] });
document.addEventListener('change', guard(async e => { const k = e.target.dataset?.barshow; if (!k) return; const { order, off } = barKept(); await keepBar({ order, off: e.target.checked ? off.filter(x => x !== k) : [...off, k] }); }));

// A page with a list: what it can show stands beside it, or as tabs where it is narrow, and what is picked opens on the
// right. Shipments, Returns and Buyers are made of it.
const listPage = ({ title, states, more = '', head, table, side }) => {
  const beside = hasColumn(), col = beside && states.length > 1, t = states.map(([at, on, name, n]) => [at, on, name, n]);
  const tabs_ = col || t.length < 2 ? '' : `<div class="tabs">${t.map(([at, on, name, n]) => `<button ${at} aria-pressed="${!!on}">${name}<span>${n ? count(n) : ''}</span></button>`).join('')}</div>`;
  const body = `<div class="${side ? 'two' : 'col'}"${side ? '' : ' style="grid-template-rows:minmax(0,1fr)"'}>${table}${side ? `<aside class="pane side">${side}</aside>` : ''}</div>`;
  return `<div class="col ohold"><div><div class="head"><h1>${title}</h1>${head}</div>${tabs_}</div>${col ? `<div class="withcol"><div class="ocol"><div role="group" aria-label="${title}">${t.map(x => sideRow(...x)).join('')}</div>${more}</div>${body}</div>` : body}</div>`;
};
// Only the first rows are drawn, and more of them while somebody scrolls.
S.rowsDrawn = 40; S.lq = '';
let rowsOf = () => [];
const listRows = (rows, cols, none) => {
  rowsOf = from => rows.slice(from, S.rowsDrawn).map(cols).join('');
  return rows.length ? rowsOf(0) : `<tr><td colspan="9" class="empty">${none}</td></tr>`;
};
document.addEventListener('scroll', e => {
  const l = e.target, body = $('#lrows'); if (!body || !(l.classList?.contains('slist') || l.id === 'main') || l.scrollTop + l.clientHeight * 2.5 < l.scrollHeight) return;
  const was = S.rowsDrawn; S.rowsDrawn += 50; const more = rowsOf(was); if (more) body.insertAdjacentHTML('beforeend', more); else S.rowsDrawn = was;
}, true);
const topOfList = () => { S.rowsDrawn = 40; const l = $('.slist'); if (l) l.scrollTop = 0; };
const listSearch = what => `<input id="lq" type="search" placeholder="Search" title="${what}" aria-label="${what}" value="${esc(S.lq)}" autocomplete="off" spellcheck="false">`;
document.addEventListener('input', e => { if (e.target.id === 'lq') { S.lq = e.target.value; topOfList(); draw(); } });

// Buyers: everybody who bought, the address book, and who is blocked.
Object.assign(S, { buyTab: 'all', who: '' });
V.buyers = () => {
  const words = S.lq.trim().toLowerCase(), all = [...buyersNow().values()], hit = l => !words || l.some(v => String(v || '').toLowerCase().includes(words)), here = S.far ? 'all' : S.buyTab;
  const list = here === 'all' ? all.filter(b => hit([b.name, b.town, b.mail])).sort((a, b) => b.paid - a.paid || b.orders.length - a.orders.length) : [];
  const b = here === 'all' && buyersNow().get(S.who);
  return listPage({
    title: 'Buyers', states: [['data-buytab="all"', here === 'all', 'Everybody', all.length], ...(S.far ? [] : [['data-buytab="book"', here === 'book', 'Address book', bookList().length], ['data-buytab="blocked"', here === 'blocked', 'Blocked', blockedList().length]])],
    head: `${here === 'all' ? listSearch('Name, town or email') : ''}<span class="grow"></span>${here === 'all' && !S.far ? '<button class="btn" data-buyersfile>Save as a spreadsheet</button>' : ''}`,
    table: here !== 'all' ? `<div class="pane roomy">${here === 'book' ? bookPanel() : blockedPanel()}</div>` : `<div class="pane flat slist"><table class="lines buyl"><thead><tr><th>Buyer</th><th class="l-town">Town</th><th class="l-mail">Email</th><th class="num l-n">Orders</th><th class="l-last">Last order</th><th class="num">Paid</th></tr></thead><tbody id="lrows">${listRows(list, x => `<tr data-buyrow="${esc(x.k)}" class="${x.k === S.who ? 'on' : ''}"><td class="l-main"><b>${esc(x.name)}</b></td><td class="l-town">${esc(x.town)}</td><td class="l-mail">${esc(x.mail)}</td><td class="num l-n">${x.orders.length}</td><td class="l-last">${esc(nice(new Date(x.orders[0].placed)))}</td><td class="num l-end">${money(x.paid)}</td></tr>`, words ? 'Nobody by that name.' : 'Buyers show up here with their first order.')}</tbody></table></div>`,
    side: b ? `<div class="split otop"><div><h2 class="text">${esc(b.name)}</h2><p class="dim sm text">${esc([b.town, b.mail].filter(Boolean).join('. '))}</p></div><button class="btn sq" data-buyrow="" aria-label="Close">${icon('close')}</button></div>${buyerCard(b)}${S.far || limited() ? '' : `<div class="acts"><button class="btn" data-buyeragain="${esc(b.k)}">New order for them</button></div>`}` : '',
  });
};
Object.assign(A, {
  buytab(k) { S.buyTab = k; S.who = ''; draw(); },
  buyrow(k) { S.who = k === S.who ? '' : k; draw(); },
  // What was picked on one page isn't picked on the next.
  view: (plain => v => { if (homeOf(v) !== homeOf(S.view)) { S.picked.clear(); Object.assign(S, { order: 0, who: '', lq: '', pop: '', rowsDrawn: 40 }); fresh(); } return plain(v); })(A.view),
});
