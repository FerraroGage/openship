'use strict';
// What the buyer wrote with an order, the day that it waits for, and who packs it.
const saidBox = o => [['The buyer wrote', o.said], ['Gift message', o.gift]].filter(x => x[1]).map(([t, x]) => `<blockquote class="wrote"><b>${t}</b><p class="text">${esc(x)}</p></blockquote>`).join('');
// While packing: every message in this group, with whose it is when there is more than one box.
const saidPack = s => { const l = boxOrders(s).filter(o => o.said || o.gift); return l.length ? `<div class="wrotes">${l.slice(0, 4).map(o => `<p class="wrote text"><b>${s.boxes.length > 1 ? esc(o.to.name || o.no) : 'The buyer'} wrote:</b> ${esc([o.said, o.gift && `For the gift: ${o.gift}`].filter(Boolean).join(' '))}</p>`).join('')}${l.length > 4 ? `<p class="dim sm">And ${l.length - 4} more, on their orders.</p>` : ''}</div>` : ''; };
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
  if (d.until) { await call('hold_until', { ids: nums(d.until), day: t.value }); await again(); say(t.value ? `On hold until ${untilDay(t.value)}.` : 'On hold until you take it off.'); }
  if ('whose' in d && t.value !== 'mixed') { await call('order_whose', { ids: nums(d.whose), who: t.value }); await again(); }
}));
