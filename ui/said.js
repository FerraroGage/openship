'use strict';
// What the buyer wrote with an order, the day that it waits for, and who packs it.
const saidBox = o => [['The buyer wrote', o.said], ['Gift message', o.gift]].filter(x => x[1]).map(([t, x]) => `<blockquote class="wrote"><b>${t}</b><p class="text">${esc(x)}</p></blockquote>`).join('');
// True when the buyer wrote anything, with the order or about one of its parts.
// The buyer's words, or a note of one's own.
const notedIn = o => !!(o.note || o.said || o.gift || o.lines.some(l => l.said || l.note));
const wroteIn = o => !!(o.said || o.gift || o.lines.some(l => l.said));
// How to pack a part, as it stands on the product now. A look from afar can be behind, so the list's own words help out.
const careOf = t => { const i = t.item && find(t.item); return i ? i.care || '' : t.care || ''; };
const careBar = text => text ? `<div class="carebar"><b>Pack it like this</b><span class="text">${esc(text)}</span></div>` : '';
// What was written about one line of an order: a note of your own, and the buyer's own words.
const toldRow = (x, who = '') => `<li${x.note ? '' : ' class="his"'}>${who ? `<em>${esc(who)}</em>` : ''}${x.note ? `<p class="text"><b>Note:</b> ${esc(x.note)}</p>` : ''}${x.said ? `<p class="text"><b>Buyer:</b> “${esc(x.said)}”</p>` : ''}</li>`;
const boxWho = (s, b) => s.boxes.length > 1 ? `Box for ${b.name || b.no}, ${b.no}` : '';
const toldIn = (s, k) => s.boxes.flatMap(b => (b.told || []).filter(t => t.at === k).map(t => [t, boxWho(s, b)]));
const moreNotes = n => `<button class="link" data-allnotes="1">And ${n} more. Show them all</button>`;
// Under a part of the group on the table: how to pack it, and which boxes need something else.
const underThing = (s, k, fit = true) => { const l = toldIn(s, k); return careBar(careOf(s.things[k])) + (fit ? fitLink(s.things[k].item) : '') + (l.length ? `<ul class="tolds">${l.slice(0, 4).map(x => toldRow(...x)).join('')}${l.length > 4 ? `<li>${moreNotes(l.length - 4)}</li>` : ''}</ul>` : ''); };
// Above the parts: what was written with the orders, with whose it is when there is more than one box.
const aboutBoxes = s => s.boxes.flatMap(b => { const o = S.orders.find(o => o.id === b.id), who = boxWho(s, b); return [b.note && ['Note', b.note, who, true], o?.said && ['Buyer', o.said, who], o?.gift && ['Gift message', o.gift, who]].filter(Boolean); });
const aboutRow = ([t, x, who, own]) => `<p class="wrote text${own ? ' own' : ''}">${who ? `<em>${esc(who)}</em>` : ''}<b>${t}:</b> ${own ? esc(x) : `“${esc(x)}”`}</p>`;
const saidPack = s => { const l = aboutBoxes(s); return l.length ? `<div class="wrotes">${l.slice(0, 4).map(aboutRow).join('')}${l.length > 4 ? moreNotes(l.length - 4) : ''}</div>` : ''; };
D.allnotes = () => { const r = S.pack?.run, s = r?.stops[r.at]; return `<h2>Every note in this group</h2>${s ? `<div class="wrotes" style="margin-top:12px">${aboutBoxes(s).map(aboutRow).join('')}</div>${s.things.map((t, k) => { const l = toldIn(s, k); return l.length ? `<h3>${esc(t.name)}</h3><ul class="tolds">${l.map(x => toldRow(...x)).join('')}</ul>` : ''; }).join('')}` : ''}<div class="acts"><button class="btn go" data-shut>Done</button></div>`; };
A.allnotes = () => { S.dialog = { kind: 'allnotes' }; draw(); };
// Beside one order, under each of its parts, with a place to write a note.
// Once it went out there is nothing more to write there.
const lineTold = (o, l, n) => `${l.said ? `<p class="linesaid text"><b>Buyer:</b> “${esc(l.said)}”</p>` : ''}${!l.note && !['ready', 'hold'].includes(o.status) ? '' : `<input class="linenote${l.note ? ' set' : ''}" id="ln-${n}" data-linenote="${o.id}:${n}" value="${esc(l.note || '')}" maxlength="500" placeholder="Note for this part" aria-label="Note for ${esc(l.name)}" autocomplete="off">`}`;
// Beside several orders: only the ones that have something.
const notesOf = list => { const l = list.flatMap(o => o.lines.filter(l => l.said || l.note).map(l => [l, `${o.no}, ${l.name}`])); return l.length ? `<ul class="tolds" style="margin-top:8px">${l.slice(0, 6).map(x => toldRow(...x)).join('')}${l.length > 6 ? `<li class="dim sm">And ${l.length - 6} more, on their orders.</li>` : ''}</ul>` : ''; };
const dayAhead = n => { const d = new Date(Date.now() + n * 864e5); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`; };
const untilDay = d => nice(new Date(`${d}T12:00:00`));
// For orders on hold
const holdPart = list => { const u = [...new Set(list.map(o => o.until || ''))]; return `<div class="sec"><h3><label for="until">On hold until</label></h3><div class="untilrow"><input id="until" type="date" min="${dayAhead(1)}" value="${u.length === 1 ? u[0] : ''}" data-until="${list.map(o => o.id)}"><button class="btn" data-unhold="${list.map(o => o.id)}">Take off hold</button></div><p class="dim sm" style="margin-top:6px">${u.length === 1 && u[0] ? `It goes back to “To ship” by itself on ${untilDay(u[0])}.` : 'Pick a day, and it goes back to “To ship” by itself.'}</p></div>`; };
// Who packs it. Only there once there is a list of people.
const people = () => S.crew.all.map(p => p.name);
const whosePart = list => { if (!people().length || !list.length) return ''; const w = [...new Set(list.map(o => o.whose || ''))]; return `<div class="sec"><h3><label for="whose">Who packs it</label></h3><select id="whose" data-whose="${list.map(o => o.id)}" style="margin-top:6px;width:100%">${w.length > 1 ? '<option value="mixed" selected>Different people</option>' : ''}<option value="">Anybody</option>${[...new Set([...people(), ...w.filter(Boolean)])].map(n => `<option${w.length === 1 && w[0] === n ? ' selected' : ''}>${esc(n)}</option>`).join('')}</select></div>`; };
document.addEventListener('change', guard(async e => {
  const t = e.target, d = t.dataset;
  if (!d) return;
  if (d.linenote) { const [id, n] = d.linenote.split(':').map(Number), l = S.orders.find(o => o.id === id)?.lines[n]; if (l) { await call('line_note', { id, n, name: l.name, note: t.value }); await again(); } }
  if (d.until) { await call('hold_until', { ids: nums(d.until), day: t.value }); await again(); say(t.value ? `On hold until ${untilDay(t.value)}.` : 'On hold until you take it off.'); }
  if ('whose' in d && t.value !== 'mixed') { await call('order_whose', { ids: nums(d.whose), who: t.value }); await again(); }
}));
