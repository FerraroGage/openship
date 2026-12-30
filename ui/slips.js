'use strict';
// The packing slip: what stands on it and on what paper, with a picture of it beside the choices. slips.rs draws it.
// Its code, and the number on a label, bring an order up again wherever they are scanned.
S.slip = { svg: '', logo: null };
const seeSlip = async () => {
  try { S.slip.svg = await invoke('slip_look'); if (S.slip.logo == null) S.slip.logo = await invoke('slip_logo_there'); } catch { return; }
  put('#slippic', S.slip.svg); put('#sliplogo', slipLogo());
};
const slipLogo = () => S.slip.logo ? '<button class="btn" data-sliplogo="1">Change the logo</button><button class="btn" data-sliplogo="">Take it off</button>' : '<button class="btn" data-sliplogo="1">Add your logo</button>';
const SLIPSHOWS = [['slipPrices', 'Prices'], ['slipNumbers', 'Part numbers'], ['slipPlaces', 'Shelf places'], ['slipCode', 'Code to scan'], ['slipVideo', 'Install video']];
BLOCKS.push({ group: 'Shipping', title: 'Packing slip', fold: 'logo, message, prices, paper', words: 'packing slip invoice receipt logo message thank you prices paper letter sheet template print', when: () => !S.far, html: () => {
  if (!S.slip.svg && !S.slip.asked) { S.slip.asked = true; setTimeout(seeSlip); }
  const row = k => settingRow(setBy.get(k));
  return `<div class="slipset"><div><div class="setrows in">${row('slipToo')}${row('slipPaper')}${pref('slipPaper') === 'letter' ? row('slipPrinter') : ''}${row('slipShop')}</div>
    <h3 style="margin-top:14px">Show</h3><div class="chips">${SLIPSHOWS.map(([k, t]) => `<button data-slipshow="${k}" aria-pressed="${pref(k) === '1'}">${t}</button>`).join('')}</div>
    <div style="margin-top:14px"><label for="slipnote">Message at the bottom</label><textarea id="slipnote" rows="3" maxlength="600" placeholder="Thank you! Something wrong? Write to us before you send it back.">${esc(pref('slipNote'))}</textarea></div>
    <div class="acts" id="sliplogo">${slipLogo()}</div></div><div class="slippic ${pref('slipPaper') === 'letter' ? 'sheet' : ''}" id="slippic">${S.slip.svg}</div></div>`;
} });
Object.assign(A, {
  async slipshow(k) { await setting(k, pref(k) === '1' ? '0' : '1'); draw(); await seeSlip(); },
  async sliplogo(on) { S.slip.logo = await call('slip_logo', { take: !!on }); await seeSlip(); },
});
document.addEventListener('change', guard(async e => { if (e.target.id === 'slipnote') { await setting('slipNote', e.target.value.trim()); await seeSlip(); } }));

// A scanned order number or tracking number finds its order. The long codes on USPS labels hold the ZIP code first.
const orderOf = code => { const c = squash(code); return c.length < 4 ? null : S.orders.find(o => squash(o.no) === c) || (c.length > 9 && S.orders.find(o => { const t = squash(o.label.tracking || ''); return t.length > 9 && c.endsWith(t); })) || null; };
{
  let got = '', last = 0;
  document.addEventListener('keydown', guard(async e => {
    if (!['orders', 'home'].includes(S.view) || S.dialog || S.setup || e.ctrlKey || e.metaKey || e.altKey || e.target.matches('input,textarea,select')) return;
    if (e.timeStamp - last > 80) got = '';
    last = e.timeStamp;
    if (e.key.length === 1) got += e.key;
    else if (e.key === 'Enter' && got.length > 3) {
      const o = orderOf(got), code = got.trim(); got = '';
      e.preventDefault(); e.stopPropagation();
      if (o) { A.open(o.id); say(`Order ${o.no}.`); } else say(`No order has the code ${code}.`);
    }
  }), true);
}
