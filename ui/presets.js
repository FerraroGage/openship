'use strict';
// A box, a service, a signature and cover in one press, for one order or for many. Rules do the same by themselves; this
// is for picking by hand. They are kept in the setting "presets".
const presetList = () => { try { return JSON.parse(S.settings.presets || '[]'); } catch { return []; } };
const presetSays = p => [p.box && [p.box.long, p.box.wide, p.box.high].map(sizeBox).join(' × '), p.by && wayBy(p.by), p.sign && SIGNS.find(s => s[0] === p.sign)?.[1], p.cover && 'Covered'].filter(Boolean).join(', ');
const presetPart = open => !open.length || S.far || limited() ? '' : `<div class="presets">${presetList().map((p, i) => `<button class="btn" data-preset="${i}" title="${esc(presetSays(p))}">${esc(p.name)}</button>`).join('')}<button class="link sm" data-presets>${presetList().length ? 'Edit' : 'Set up one-tap choices'}</button></div>`;
D.presets = d => {
  const all = presetList(), t = d.typed;
  return `<h2>One-tap choices</h2><p class="dim" style="margin-top:4px">Press one beside an order, and its box, service and the rest are set. Leave out what it shouldn’t change.</p>
  ${all.length ? `<ul class="blist">${all.map((p, i) => `<li><div><b class="text">${esc(p.name)}</b><small>${esc(presetSays(p))}</small></div><button class="btn sq" data-presetgone="${i}" aria-label="Remove ${esc(p.name)}">${icon('close')}</button></li>`).join('')}</ul>` : ''}
  <h3 style="margin-top:18px">New one</h3><div class="two2" style="margin-top:6px"><div><label for="k-name">Name</label><input id="k-name" data-key="name" maxlength="24" placeholder="Small, ground" value="${esc(t.name || '')}" autocomplete="off"></div>
  <div><label for="p-box">Box</label><select id="p-box" data-presetf="box"><option value="">Leave as it is</option>${savedBoxes().map((b, i) => `<option value="${i}"${t.box === String(i) ? ' selected' : ''}>${esc(boxName(b))}</option>`).join('')}</select></div></div>
  <div class="two2"><div><label for="p-by">Service</label><select id="p-by" data-presetf="by"><option value="">Leave as it is</option>${WAYS.map(([k, n]) => `<option value="${k}"${t.by === k ? ' selected' : ''}>${esc(n[0].toUpperCase() + n.slice(1))}</option>`).join('')}</select></div>
  <div><label for="p-sign">Signature</label><select id="p-sign" data-presetf="sign"><option value="none">Leave as it is</option>${SIGNS.map(([k, n]) => `<option value="${k}"${t.sign === k ? ' selected' : ''}>${n}</option>`).join('')}</select></div></div>
  <div class="ck" style="margin-top:12px"><input type="checkbox" id="p-cover" data-presetf="cover"${t.cover ? ' checked' : ''}><label for="p-cover">Cover it for what was paid</label></div>
  ${savedBoxes().length ? '' : '<p class="dim sm" style="margin-top:8px">No saved boxes yet. <button class="link" data-boxes>Add your boxes</button></p>'}
  ${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}<div class="acts"><button class="btn go" data-presetadd>Add it</button><button class="btn" data-shut>Done</button></div>`;
};
Object.assign(A, {
  presets() { S.dialog = { kind: 'presets', typed: { sign: 'none' }, bad: '' }; draw(); },
  async presetadd() {
    const d = S.dialog, t = d.typed, p = { name: (t.name || '').trim(), box: t.box ? (({ long, wide, high }) => ({ long, wide, high }))(savedBoxes()[+t.box]) : null, by: t.by || '', sign: t.sign === 'none' ? null : t.sign, cover: !!t.cover };
    d.bad = !p.name ? 'Give it a name.' : !p.box && !p.by && p.sign == null && !p.cover ? 'Pick at least one thing that it sets.' : presetList().length >= 12 ? 'Twelve are enough. Take one out first.' : '';
    if (d.bad) return draw();
    d.typed = { sign: 'none' }; await setting('presets', JSON.stringify([...presetList().filter(x => x.name !== p.name), p])); draw();
  },
  async presetgone(i) { await setting('presets', JSON.stringify(presetList().filter((_, n) => n !== +i))); draw(); },
  async preset(i) {
    const p = presetList()[i], open = chosen().filter(o => ['ready', 'hold'].includes(o.status) && !['bought', 'practice'].includes(o.label.state));
    if (!p || !open.length) return;
    // A size is remembered for everything with the same things in it, so it is set once for each kind of box.
    if (p.box) for (const key of new Set(open.map(o => o.key))) { const o = open.find(x => x.key === key), oz = o.parcel?.ounces || weighs(o).oz; if (oz > 0) await call('parcel', { key, parcel: { ounces: oz, ...p.box } }); await call('carton', { key, ...p.box }); }
    for (const o of open) { const x = { ...extraOf(o) }; if (p.by) x.by = p.by; if (p.sign != null) x.sign = p.sign; if (p.cover) x.cover = o.total; if (p.by || p.sign != null || p.cover) await call('order_extra', { ids: [o.id], extra: x }); }
    fresh(); await again();
    const bare = p.box ? open.filter(o => !(o.parcel?.ounces || weighs(o).oz)).length : 0;
    say(bare ? `Set. ${many(bare, 'box', 'boxes')} still ${bare === 1 ? 'needs' : 'need'} a weight.` : open.length > 1 ? `Set for ${open.length} orders.` : 'Set.');
  },
});
document.addEventListener('change', e => { const t = e.target, f = t.dataset.presetf; if (f && S.dialog?.kind === 'presets') S.dialog.typed[f] = t.type === 'checkbox' ? t.checked : t.value; });
