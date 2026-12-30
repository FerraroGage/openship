'use strict';
// A USB scale. While a box for the weight is on the screen, this asks scale.rs what is on it.
S.scale = null;
const scaleOn = () => !S.far && pref('scale') !== '0';
const weightBoxes = () => $('#w') || $('#oz');
// Which boxes the weight is for: the group on the Pack page, or the orders in the side panel.
const weighFor = () => $('#w')?.dataset.weigh || ($('#oz') ? chosen()[0]?.key : '') || '';
const typedOunces = () => $('#w') ? weightTyped($('#w').value) : $('#oz') ? parcelNow().ounces : 0;
// Two readings of the same box can be a little apart.
const alike = (a, b) => Math.abs(a - b) <= Math.max(.1, b * .005);
const scaleLine = () => {
  const s = S.scale;
  if (!s) return '';
  if (s.upset) return '<span class="warn">The scale can’t tell. Take everything off and try again.</span>';
  if (!s.ounces) return '<span class="dim">The scale is empty.</span>';
  return `<span class="dim">On the scale: ${weightShown(s.ounces)}</span>${alike(typedOunces(), s.ounces) ? '' : ' <button class="link" data-usescale>Use it</button>'}`;
};
const scaleSpot = () => scaleOn() ? `<p id="scl" class="sm" aria-live="off">${scaleLine()}</p>` : '';
// Puts it in as if it had been typed.
const fillWeight = oz => {
  const w = $('#w');
  if (w) { w.value = weightBox(oz); return w.dispatchEvent(new Event('change', { bubbles: true })); }
  if (!$('#oz')) return;
  if (inGrams()) $('#oz').value = weightBox(oz); else { const all = +oz.toFixed(1); $('#lb').value = Math.floor(all / 16) || ''; $('#oz').value = +(all % 16).toFixed(1); }
  $('#oz').dispatchEvent(new Event('input', { bubbles: true }));
};
// The box of the order before may still stand there, so the same weight only counts by itself after the scale was empty.
let lastBox = null, before = 0;
const seeScale = s => {
  S.scale = s;
  const still = s?.steady && s.ounces > 0 && alike(before, s.ounces), key = weighFor();
  if (s?.steady && !s.ounces) lastBox = null;
  before = s?.steady ? s.ounces : 0;
  const busy = document.activeElement?.matches('#w,#oz,#lb') && document.activeElement.value;
  if (still && key && !busy && !typedOunces() && !(lastBox && lastBox.key !== key && alike(lastBox.ounces, s.ounces))) { lastBox = { key, ounces: s.ounces }; fillWeight(s.ounces); }
  const p = $('#scl'), now = scaleLine();
  if (p && p.innerHTML !== now) p.innerHTML = now;
};
A.usescale = () => { const s = S.scale; if (s?.ounces) { lastBox = { key: weighFor(), ounces: s.ounces }; fillWeight(s.ounces); $('#scl').innerHTML = scaleLine(); } };
(async () => {
  for (;;) {
    let rest = 1000;
    if (weightBoxes() && scaleOn() && !document.hidden && !S.dialog) {
      const s = await invoke('scale_now').catch(() => null);
      // Without one there is no hurry.
      rest = s ? 500 : 4000;
      if (weightBoxes()) seeScale(s);
    }
    await new Promise(r => setTimeout(r, rest));
  }
})();
