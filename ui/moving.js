'use strict';
// A shop that began on a phone moves to a PC. On the phone: how it goes, and the way there. On the PC: the question
// whether to take it, when there already is a shop. moving.rs does the work.
S.moving = null;
const canMove = () => ALONE && !mockup();
const moveSteps = '<ol class="how"><li><span>Install OpenShip on the PC and open it. It’s free, from <b>github.com/FerraroGage/openship</b>.</span></li><li><span>In its setup, press <b>My shop is on my phone</b>. Later you find the same code on the Pack page, under <b>Phone</b>.</span></li><li><span>Scan the code with this phone. Both have to be on the same Wi-Fi.</span></li></ol>';
// On the More page, and in Settings.
const moveCard = () => `<section class="panel" style="margin-top:12px"><h2>Connect a computer</h2><p style="margin-top:4px">Your whole shop runs on this phone. When you want a bigger screen, a label printer or voices on a PC, move it there, and this phone goes on working with it.</p><div class="acts"><button class="btn go" data-move>Move to a PC</button>${window.Phone?.home ? '<button class="btn" data-athome>Start page</button>' : ''}</div></section>`;
D.move = d => {
  const m = S.moving;
  if (!canMove()) return `<h2>Move to a PC</h2><p style="margin-top:6px">This is the made-up shop. Turn Mockup mode off first, under Settings, Advanced.</p><div class="acts"><button class="btn" data-shut>Close</button></div>`;
  if (m) return `<h2>Moving your shop</h2><p style="margin-top:6px" role="status">${m.ask ? 'Everything is there. The PC already has a shop, so it asks first. Press <b>Use the one from the phone</b> there.' : m.at === m.of && m.of ? 'Everything is there. The PC is putting it in its place.' : 'Keep this open, and stay on the same Wi-Fi.'}</p><div class="bar" style="margin-top:14px"><i style="width:${m.of ? m.at / m.of * 100 : 2}%"></i></div>`;
  return `<h2>Move to a PC</h2><p style="margin-top:6px">Orders, products, photos, settings and the keys of your stores all go along, encrypted. After that the PC does the work, and this phone shows it.</p>${moveSteps}
    ${d.bad ? `<p class="warn" style="margin-top:12px" role="alert">${esc(d.bad)}</p>` : ''}<div class="acts"><button class="btn go" data-movescan>${icon('scan')}Scan the code</button><button class="btn" data-shut>Not now</button></div>`;
};
// On the PC.
D.coming = d => {
  const has = (o, p) => `${many(o, 'order')} and ${many(p, 'product')}`;
  return `<h2>Use the shop from your phone?</h2><div class="rows" style="margin-top:10px"><div><span><b>From the phone</b>${d.about.name ? ` <span class="dim">${esc(d.about.name)}</span>` : ''}</span><span>${has(d.about.orders, d.about.parts)}</span></div><div><span><b>On this PC now</b></span><span>${has(d.orders, d.parts)}</span></div></div>
    <p style="margin-top:12px">The two aren’t mixed. The one from the phone takes the place of this one, and this one goes into a backup, which you can bring back under Settings, Updates and data.</p>
    <div class="acts"><button class="btn go" data-moveyes="1"${d.busy ? ' disabled' : ''}>${d.busy ? 'One moment…' : 'Use the one from the phone'}</button><button class="btn" data-moveyes=""${d.busy ? ' disabled' : ''}>Keep this one</button></div>`;
};
async function moveTo(code) {
  const d = S.dialog = { kind: 'move', bad: '' };
  S.moving = { at: 0, of: 0 }; draw();
  try {
    const url = await invoke('move_out', { to: code });
    S.settings.movedTo = new Date().toISOString().slice(0, 10); S.moving = null; S.dialog = null; draw();
    if (window.Phone?.ownMoved) window.Phone.ownMoved(url);
  } catch (e) { S.moving = null; d.bad = String(e); S.dialog = d; draw(); }
}
listen('moving', e => { if (!S.moving) return; Object.assign(S.moving, e.payload); if (S.dialog?.kind === 'move') draw(); });
listen('coming', e => { S.dialog = { kind: 'coming', ...e.payload }; draw(); });
// Everything on the screen is from the shop before, so it starts anew.
listen('came', e => { if (e.payload) sessionStorage.came = String(e.payload); location.reload(); });
if (sessionStorage.came) { setTimeout(say, 1500, sessionStorage.came); delete sessionStorage.came; }
Object.assign(A, {
  move() { S.dialog = { kind: 'move', bad: '' }; draw(); },
  movescan() { S.dialog = null; draw(); return A.eyes('pc'); },
  async moveyes(yes) { S.dialog.busy = true; draw(); try { await invoke('move_take', { yes: !!yes }); } finally { if (S.dialog?.kind === 'coming') { S.dialog = null; draw(); } } },
  // The shop on this phone is wanted again, although a PC has it too.
  async moveback() { await invoke('move_back'); delete S.settings.movedTo; draw(); },
  athome: () => window.Phone?.home(),
});
if (ALONE) BLOCKS.push({ group: 'Computer', title: 'Connect a computer', top: true, words: 'pc windows move transfer link bigger', html: () => `<h3>Move your shop to a PC</h3><p class="dim" style="margin-top:2px">Everything goes along, encrypted. After that this phone works with the PC.</p>${moveSteps}<div class="acts"><button class="btn go" data-move>${icon('scan')}Scan the PC’s code</button></div>` });
// It has moved: nothing here goes on by itself, so that no order is worked on twice.
draw = (plain => () => {
  plain();
  let b = $('#moved');
  if (!ALONE || !S.settings.movedTo) return b?.remove();
  if (!b) document.body.insertAdjacentHTML('afterbegin', `<div id="moved" role="status"><span><b>This shop moved to your PC.</b> The copy here rests, so that nothing happens twice.</span>${window.Phone?.home ? '<button data-athome>Link the PC</button>' : ''}<button data-moveback>Use this one again</button></div>`);
})(draw);
