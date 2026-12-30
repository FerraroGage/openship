'use strict';
// Sales for QuickBooks, as a file that it takes in. books.rs works out what goes into it and what already went.
const BOOK_NAMES = [['money', 'Money from buyers', 'Undeposited Funds'], ['sales', 'Sales', 'Sales of Product Income']];
const bookSwitch = (d, k, label, fields) => `<div class="ck"><input type="checkbox" id="q-${k}" data-book="${k}"${d.w[k] ? ' checked' : ''}><label for="q-${k}">${label}</label></div>${d.w[k] ? fields.map(([f, t, hint]) => bookName(d, f, t, hint)).join('') : ''}`;
const bookName = (d, f, t, hint) => `<div class="f"><label for="q-${f}">${t}</label><input id="q-${f}" data-book="${f}" maxlength="100" value="${esc(d.w[f])}" placeholder="${esc(hint)}" autocomplete="off"></div>`;
const bookSays = p => {
  const span = p.first && (p.first === p.last ? `from ${dayWords(p.first)}` : `from ${dayWords(p.first)} to ${dayWords(p.last)}`);
  if (!p.entries) return '<p class="dim">Nothing new. An order counts once it has shipped and its day or month is over.</p>';
  return `<p><b>${p.orders ? `${many(p.orders, 'order')} for ${money(p.sales)}` : 'Changes to earlier sales'}</b>${span ? ` ${span}` : ''}${p.fixes ? `, and ${money(Math.abs(p.fixes))} ${p.fixes < 0 ? 'taken back for refunds and changes' : 'more for changes'}` : ''}.</p>
    ${p.more ? `<p class="dim sm">QuickBooks takes 1,000 rows at a time, so ${many(p.more, 'more day')} go into the next file.</p>` : ''}${p.no_cost ? `<p class="warn sm" style="margin-top:8px">${many(p.no_cost, 'order')} ${p.no_cost === 1 ? 'has' : 'have'} a part without a cost. Fill it in under Products first, because it can’t be added later.</p>` : ''}`;
};
D.books = d => !d.w ? `<h2>QuickBooks</h2>${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : '<p class="dim" style="margin-top:6px">One moment…</p>'}`
  : d.made ? `<h2>The file is in Downloads</h2><p style="margin-top:6px">${d.made.orders ? `${many(d.made.orders, 'order')} for ${money(d.made.sales)}.` : 'Only changes to earlier sales.'} Put it into QuickBooks Online like this:</p>
    <ol class="steps"><li>Press the gear, then <b>Import data</b>, then <b>Journal entries</b>.</li><li>Pick the file, and <b>MM/DD/YYYY</b> for the date.</li><li>The columns have the names that QuickBooks uses, so match them and start the import.</li></ol>
    <p class="dim sm" style="margin-top:10px">If it says that an account doesn’t exist, its name here isn’t quite the one in QuickBooks. Press <b>I didn’t use it</b>, fix the name and make the file again.</p>
    <div class="acts"><button class="btn go" data-shut>Done</button><button class="btn" data-bookundo>I didn’t use it</button></div>`
  : `<h2>QuickBooks</h2><p class="dim" style="margin-top:4px">A file with what you sold, for QuickBooks Online. No order goes in twice, and refunds are taken back in the next file.</p>
    <div id="booksays" class="says">${bookSays(d.plan)}</div>
    <div class="f"><label for="q-from">Start with</label><input type="date" id="q-from" data-book="from" value="${esc(d.w.from)}" max="${day(new Date())}"></div>
    <div class="f"><label for="q-monthly">One entry for each</label><select id="q-monthly" data-book="monthly"><option value="">Day</option><option value="1"${d.w.monthly ? ' selected' : ''}>Month</option></select></div>
    <h3 style="margin-top:16px">Your accounts</h3><p class="dim sm">Type them just as they’re called in QuickBooks. It can’t make new ones from a file.</p>
    ${BOOK_NAMES.map(([f, t, h]) => bookName(d, f, t, h)).join('')}
    ${bookSwitch(d, 'post', 'Postage bought here', [['post_to', 'Postage account', 'Shipping'], ['post_from', 'Paid from', 'Checking']])}
    ${bookSwitch(d, 'cost', 'What the parts cost', [['cost_to', 'Cost account', 'Cost of Goods Sold'], ['cost_from', 'Stock account', 'Inventory Asset']])}
    <p class="dim sm" style="margin-top:10px">Leave postage off when QuickBooks already gets it from your bank or card, or it counts twice.</p>
    ${d.bad ? `<p class="warn" style="margin-top:12px">${esc(d.bad)}</p>` : ''}<div class="acts"><button class="btn go" data-bookfile${d.busy || !d.plan.entries ? ' disabled' : ''}>${d.busy ? 'One moment…' : 'Make the file'}</button><button class="btn" data-shut>Cancel</button>${d.plan.file_orders ? `<span class="grow"></span><span class="dim sm">Last file: ${dayWords(d.plan.file_at.slice(0, 10))}</span>` : ''}</div>`;
Object.assign(A, {
  async books() {
    const d = S.dialog = { kind: 'books', w: null, plan: null, bad: '', typed: {} }; draw();
    try { const x = await invoke('books_now', { want: null }); d.w = x.want; d.plan = x.plan; } catch (e) { d.bad = String(e); }
    if (S.dialog === d) draw();
  },
  bookfile: () => inWindow(async d => { d.made = await invoke('books_file', { want: d.w }); }),
  bookundo: () => inWindow(async () => { await invoke('books_undo'); await A.books(); }),
});
document.addEventListener('change', guard(async e => {
  const k = e.target.dataset.book, d = S.dialog; if (!k || d?.kind !== 'books') return;
  d.w[k] = e.target.type === 'checkbox' ? e.target.checked : k === 'monthly' ? !!e.target.value : e.target.value.trim(); d.bad = '';
  if (['from', 'monthly', 'post', 'cost'].includes(k)) {
    try { d.plan = (await invoke('books_now', { want: d.w })).plan; } catch (x) { d.bad = String(x); }
    if (S.dialog === d) draw();
  }
}));
