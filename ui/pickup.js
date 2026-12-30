'use strict';
// USPS comes for the boxes. pickup.rs asks for it at Shippo.
const PICKUPS = [['Front Door', 'At the front door'], ['Back Door', 'At the back door'], ['Side Door', 'At the side door'], ['Knock on Door', 'Inside, they should knock'], ['Ring Bell', 'Inside, they should ring'], ['Mail Room', 'In the mail room'], ['Office', 'In the office'], ['Reception', 'At the reception'], ['In/At Mailbox', 'In or at the mailbox'], ['Other', 'Somewhere else']];
const mayPickup = () => !S.far && !mockup() && S.postage === 'live' && !(limited() && !nowHere()?.may) && S.orders.some(o => o.label.state === 'bought' && o.label.carrier === 'USPS' && ['', 'label'].includes(o.track?.state || ''));
const dayKey = t => `${t.getFullYear()}-${String(t.getMonth() + 1).padStart(2, '0')}-${String(t.getDate()).padStart(2, '0')}`;
const dayName = k => { const t = new Date(`${k}T12:00:00`), n = Math.round((t - new Date().setHours(12, 0, 0, 0)) / 864e5); return n === 0 ? 'today' : n === 1 ? 'tomorrow' : `on ${dateText(t, { weekday: 'long', month: 'short', day: 'numeric' })}`; };
// The next days that USPS works. After 2 in the afternoon the driver may have been there already.
const pickupDays = () => { const out = []; for (let n = new Date().getHours() < 14 ? 0 : 1; out.length < 5; n++) { const t = new Date(); t.setDate(t.getDate() + n); if (t.getDay()) out.push(dayKey(t)); } return out; };
D.pickup = d => {
  const x = d.now;
  if (!x) return `<h2>USPS pickup</h2>${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p><div class="acts"><button class="btn" data-shut>Close</button></div>` : '<p class="dim" style="margin-top:6px">One moment…</p>'}`;
  const several = fromList().length > 1, at = x.places.find(p => p.id === d.typed.from) || x.places.find(p => p.good) || x.places[0] || { id: '', good: 0, all: 0 };
  const coming = x.coming.map(c => `<p style="margin-top:8px">USPS comes <b>${esc(dayName(c.day))}</b>${several ? ` to ${esc(doorTitle(c.from) || mainDoor())}` : ''} for ${many(c.boxes, 'box', 'boxes')}.${c.code ? ` The number is <span class="text">${esc(c.code)}</span>. Tell it to USPS if you want to call it off.` : ''}</p>`).join('');
  const rest = at.all - at.good, taken = x.coming.filter(c => (doorTitle(c.from) ? c.from : '') === at.id).map(c => c.day), days = pickupDays().filter(k => !taken.includes(k));
  const where = several && x.places.length ? `<div class="f"><label for="k-from">At which address</label><select id="k-from" data-key="from">${x.places.map(p => `<option value="${esc(p.id)}"${p.id === at.id ? ' selected' : ''}>${esc(doorTitle(p.id))}</option>`).join('')}</select></div>` : '';
  if (!at.good) return `<h2>USPS pickup</h2>${coming}${where}<p class="dim" style="margin-top:8px">${at.all ? `USPS only comes when at least one box goes with Priority Mail or abroad. Your ${many(at.all, 'box', 'boxes')} ${at.all === 1 ? 'goes' : 'go'} another way, so drop ${at.all === 1 ? 'it' : 'them'} off or give ${at.all === 1 ? 'it' : 'them'} to your mail carrier.` : 'No other USPS boxes are waiting.'}</p><div class="acts"><button class="btn" data-shut>Close</button></div>`;
  return `<h2>USPS pickup</h2>${coming}${where}<p class="dim" style="margin-top:6px">It’s free. ${many(at.good, 'box', 'boxes')} ${at.good === 1 ? 'is' : 'are'} ready${rest ? `. Put the other ${rest === 1 ? 'one' : rest} beside ${at.good === 1 ? 'it' : 'them'}` : ''}.</p>
    <div class="f"><label for="k-day">Day</label><select id="k-day" data-key="day">${days.map(k => `<option value="${k}"${k === d.typed.day ? ' selected' : ''}>${esc(((n) => n[0].toUpperCase() + n.slice(1))(dayName(k).replace(/^on /, '')))}</option>`).join('')}</select></div>
    <div class="f"><label for="k-place">Where they are</label><select id="k-place" data-key="place">${PICKUPS.map(([k, t]) => `<option value="${esc(k)}"${k === d.typed.place ? ' selected' : ''}>${t}</option>`).join('')}</select></div>
    <div class="f"><label for="k-note">Note for the driver</label><input id="k-note" data-key="note" maxlength="100" placeholder="${d.typed.place === 'Other' ? 'Say where' : 'If there is something to know'}" value="${esc(d.typed.note || '')}" autocomplete="off"></div>
    ${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}<div class="acts"><button class="btn go" data-dopickup${d.busy ? ' disabled' : ''}>${d.busy ? 'Asking USPS…' : 'Ask USPS to come'}</button><button class="btn" data-shut>Cancel</button></div>`;
};
Object.assign(A, {
  async pickup() {
    const d = S.dialog = { kind: 'pickup', now: null, typed: { place: localStorage.pickupPlace || 'Front Door' }, bad: '' }; draw();
    try { d.now = await invoke('pickup_now'); } catch (e) { d.bad = String(e); }
    if (S.dialog === d) draw();
  },
  dopickup: () => inWindow(async d => {
    const day = $('#k-day').value, place = $('#k-place').value, from = $('#k-from')?.value ?? d.now.places.find(p => p.good).id;
    Object.assign(d.typed, { day, place, from });
    if (place === 'Other' && !d.typed.note?.trim()) throw 'Say where the boxes will be.';
    const c = await invoke('pickup_ask', { from, day, place, note: d.typed.note || '' });
    localStorage.pickupPlace = place; S.dialog = null; say(`USPS comes ${dayName(c.day)}.`);
  }),
});
document.addEventListener('change', e => { if (e.target.id === 'k-from' && S.dialog?.kind === 'pickup') { S.dialog.typed.from = e.target.value; draw(); } });
