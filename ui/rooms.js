'use strict';
// Stock in more than one building: how many of a part are at each address that orders ship from. rooms.rs keeps it. With
// one address nothing of this shows.
const roomsOn = () => fromList().length > 1;
const roomOf = (i, place) => place ? i.rooms?.find(r => r.place === place)?.count || 0 : i.count - sum((i.rooms || []).map(r => r.count));
// Beside the count of a part
const roomPart = o => !roomsOn() || isKit(o) || !o.id ? '' : `<div class="rooms"><h3>Where they are</h3>${fromList().map(d => `<div class="split"><label${d.id ? ` for="room-${esc(d.id)}"` : ''}>${esc(d.title)}</label>${d.id ? `<span class="step"><button data-roomby="${o.id} ${esc(d.id)} -1" aria-label="One less"${roomOf(o, d.id) ? '' : ' disabled'}>−</button><input id="room-${esc(d.id)}" data-room="${o.id} ${esc(d.id)}" inputmode="numeric" value="${roomOf(o, d.id)}"><button data-roomby="${o.id} ${esc(d.id)} 1" aria-label="One more"${roomOf(o, '') > 0 ? '' : ' disabled'}>+</button></span>` : `<span class="num"><b>${roomOf(o, '').toLocaleString()}</b> <span class="dim sm">the rest</span></span>`}</div>`).join('')}</div>`;
// On orders that wait: what isn't at the address that they go from, and where it is. Whoever never said where parts
// are hears nothing of it.
const roomShort = list => {
  if (!roomsOn() || !S.items.some(i => i.rooms?.length)) return '';
  const all = new Map(), lacks = new Map();
  for (const o of list) for (const [id, n] of needed([o])) { const k = `${id} ${doorIn(o).id}`; all.set(k, (all.get(k) || 0) + n); }
  for (const [k, n] of all) { const [id, place = ''] = k.split(' '), i = find(+id); if (i && !isKit(i) && roomOf(i, place) < n && i.count >= n) lacks.set(place, [...(lacks.get(place) || []), i]); }
  return [...lacks].map(([place, l]) => {
    const other = fromList().filter(d => d.id !== place && l.some(i => roomOf(i, d.id) > 0)).map(d => esc(d.title));
    return `<p class="warn sm" style="margin-top:8px">Not enough at ${esc(doorTitle(place))}: ${l.map(i => `${esc(i.partNo || i.name)}, ${roomOf(i, place)} there`).join('; ')}. The rest is at ${andList(other)}.</p>`;
  }).join('');
};
// For a delivery: which building it came to
const roomPick = () => roomsOn() ? `<div class="f" style="margin-top:14px"><label for="roomto">They go to</label><select id="roomto">${fromList().map(d => `<option value="${esc(d.id)}"${d.id === (S.roomTo || '') ? ' selected' : ''}>${esc(d.title)}</option>`).join('')}</select></div>` : '';
const roomSet = async (id, place, n) => { const i = find(+id); if (!i) return; await call('room_set', { item: +id, place, count: Math.max(0, Math.min(roomOf(i, place) + roomOf(i, ''), n || 0)) }); await reload(); draw(); };
Object.assign(A, { roomby(v) { const [id, place, by] = v.split(' '); return roomSet(id, place, roomOf(find(+id), place) + +by); } });
document.addEventListener('change', guard(async e => {
  if (e.target.id === 'roomto') S.roomTo = e.target.value;
  if (e.target.dataset?.room) { const [id, place] = e.target.dataset.room.split(' '); await roomSet(id, place, parseInt(e.target.value, 10)); }
}));
