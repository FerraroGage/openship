'use strict';
// Puts new html into an element and leaves alone what is the same already. Pictures that are there don't load again, what
// has the focus keeps it, lists stay where they were scrolled to, and a small computer has less to lay out. A box to type
// in gets what the new html says, exactly as if it had been made anew.
const keyOf = e => e.nodeType !== 1 ? '' : e.id || (e.attributes[0]?.name.startsWith('data-') ? `${e.nodeName} ${e.attributes[0].name} ${e.attributes[0].value}` : '');
const alike_ = (a, b) => a.nodeType === b.nodeType && a.nodeName === b.nodeName && keyOf(a) === keyOf(b);

function morphOne(a, b) {
  if (a.nodeType !== 1) { if (a.data !== b.data) a.data = b.data; return; }
  // A picture that has come stays, as long as it is of the same thing.
  const pic = a.dataset.pic, has = pic && a.classList.contains('has'), keep = has && pic === b.dataset.pic;
  for (const { name, value } of b.attributes) if (!(keep && name === 'class') && a.getAttribute(name) !== value) a.setAttribute(name, value);
  if (a.attributes.length !== b.attributes.length) for (const { name } of [...a.attributes]) if (!b.hasAttribute(name)) a.removeAttribute(name);
  if (keep) { const c = `${b.className} has`; if (a.className !== c) a.className = c; return; }
  const tag = a.nodeName;
  if (tag === 'TEXTAREA') { if (a.defaultValue !== b.defaultValue) a.defaultValue = b.defaultValue; if (a.value !== b.value) a.value = b.value; return; }
  morphInto(a, b);
  if (tag === 'INPUT') {
    if (a.type === 'checkbox' || a.type === 'radio') { a.checked = b.hasAttribute('checked'); a.indeterminate = b.hasAttribute('data-some'); }
    else if (a.type !== 'file') { const v = b.getAttribute('value') ?? ''; if (a.value !== v && !(a.type === 'range' && v === '')) a.value = v; }
  } else if (tag === 'SELECT') { const n = [...a.options].findIndex(o => o.hasAttribute('selected')); if (a.selectedIndex !== Math.max(0, n)) a.selectedIndex = Math.max(0, n); }
  if (b.dataset.pic && !keep) lookPic(a);
}
function morphInto(old, fresh) {
  let a = old.firstChild, keys = null;
  for (let b = fresh.firstChild, next; b; b = next) {
    next = b.nextSibling;
    if (a && alike_(a, b)) { const n = a.nextSibling; morphOne(a, b); a = n; continue; }
    const k = keyOf(b);
    // Something came in or went out before it. Whoever has a name is found again further on.
    if (k && a) {
      if (!keys) { keys = new Map(); for (let c = a; c; c = c.nextSibling) { const q = keyOf(c); if (q && !keys.has(q)) keys.set(q, c); } }
      const c = keys.get(k);
      if (c && c.parentNode === old && c.nodeName === b.nodeName && (c.compareDocumentPosition(a) & 2 || c === a)) { old.insertBefore(c, a); morphOne(c, b); continue; }
    }
    const after = a?.nextSibling;
    // One in between is gone, or a new one has come. Otherwise it is another thing in the same place.
    if (after && alike_(after, b)) { a.remove(); const n = after.nextSibling; morphOne(after, b); a = n; continue; }
    old.insertBefore(b, a || null);
    if (a && !k && !keyOf(a) && !(next && alike_(a, next))) { const n = a.nextSibling; a.remove(); a = n; }
  }
  while (a) { const n = a.nextSibling; a.remove(); a = n; }
}
/** The same as e.innerHTML = html, but only what is different is touched. */
const morph = (e, html) => { const t = document.createElement('template'); t.innerHTML = html; morphInto(e, t.content); };
