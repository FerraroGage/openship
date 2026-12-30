'use strict';
// The keyboard, for the jobs that come up all day. All of them need Ctrl, so a scanner that types never sets one off.
const SHORTCUTS = [
  ['Ctrl 1 to 9', 'Go to a page, counted from the top of the side bar'], ['Ctrl F', 'Search'], ['Ctrl N', 'New order, or a new part under Products'],
  ['↑ ↓', 'The order above or below'], ['Ctrl A', 'Pick every order in the list'], ['Ctrl P', 'Price of the label'], ['Ctrl Enter', 'Buy the label at that price and print it'],
  ['Ctrl D', 'Print the packing slip'], ['Ctrl H', 'Put on hold'], ['Esc', 'Close'], ['F1', 'This list'],
];
const keyRows = () => `<div class="keylist">${SHORTCUTS.map(([k, t]) => `<div><span>${k.split(' ').map(x => /^(to|or)$/.test(x) ? ` ${x} ` : `<kbd>${x}</kbd>`).join('')}</span><span>${t}</span></div>`).join('')}</div>`;
D.keys = () => `<h2>Keyboard shortcuts</h2>${keyRows()}<div class="acts"><button class="btn go" data-shut>Done</button></div>`;
Object.assign(A, { keys() { S.dialog = { kind: 'keys' }; draw(); } });
BLOCKS.push({ group: 'Orders and packing', title: 'Keyboard shortcuts', words: 'keys hotkeys keyboard ctrl shortcut', when: () => !SMALL.matches && !S.far, html: () => '<div class="split"><div><h3>Keyboard shortcuts</h3><p class="dim" style="margin-top:2px">For pages, labels, slips and more. F1 shows them anywhere.</p></div><button class="btn" data-keys>See them</button></div>' });
document.addEventListener('keydown', guard(async e => {
  if (e.key === 'F1') { e.preventDefault(); if (!S.setup && !S.dialog) A.keys(); return; }
  if (S.setup || S.dialog) return;
  const cmd = (e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey, typing = e.target.matches('input:not([type=checkbox]),textarea,select');
  const stop = () => { e.preventDefault(); e.stopImmediatePropagation(); };
  if (cmd && /^[1-9]$/.test(e.key)) { const b = document.querySelectorAll('#nav [data-view]')[+e.key - 1]; if (b) { stop(); b.click(); } return; }
  if (S.view !== 'orders') return;
  if (cmd && e.key === 'n' && !S.far && !limited()) { stop(); return A.handnew(); }
  if (!cmd && !e.ctrlKey && !e.altKey && !typing && (e.key === 'ArrowDown' || e.key === 'ArrowUp')) {
    const l = seen(); if (!l.length) return;
    stop(); const at = l.findIndex(o => o.id === S.order), to = l[at < 0 ? 0 : Math.max(0, Math.min(l.length - 1, at + (e.key === 'ArrowDown' ? 1 : -1)))];
    A.o(to.id); return $(`tr[data-o="${to.id}"]`)?.scrollIntoView({ block: 'nearest' });
  }
  if (!cmd || typing) return;
  const press = sel => { const b = document.querySelector(sel); if (b && !b.disabled) b.click(); };
  const does = { a: () => { S.order = 0; for (const o of seen()) S.picked.add(o.id); fresh(); draw(); }, p: () => press('aside.side [data-price]'), Enter: () => press('aside.side [data-pay]'), d: () => press('aside.side [data-slips]'), h: () => press('aside.side [data-hold]') }[e.key];
  if (does) { stop(); does(); }
}), true);
