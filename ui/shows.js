'use strict';
// What a screen can show, for the screens themselves (table.js), for picking (screens.js) and for the picture of it.
// An id, its name, what it is, and the size it was drawn for: wide and upright.
const SHOWS = [
  ['board', 'The board', 'Every group: not printed yet, printed, packed', [1100, 720], [560, 1120]],
  ['group', 'This group', 'What goes in the box now, in big letters', [900, 640], [560, 900]],
  ['last', 'Now and just packed', 'Short names, weight and box, side by side', [1100, 660], [560, 1080]],
  ['left', 'Orders left', 'One big number: everything still to pack', [640, 460], [460, 620]],
  ['next', 'Up next', 'The groups that come after this one', [620, 640], [480, 760]],
  ['ready', 'Not printed yet', 'Groups without a label', [420, 640], [420, 760]],
  ['label', 'Printed', 'Boxes to close and put out', [420, 640], [420, 760]],
  ['packed', 'Packed', 'What is done', [420, 640], [420, 760]],
  ['far', 'How far', 'Orders packed, how fast, and what is left', [640, 420], [420, 560]],
  ['say', 'What to say', 'The words for hands-free packing', [640, 460], [420, 620]],
];
const MOSTPARTS = 4;
// What can be taken off a part, and the headings that can be called something else.
const SPOTBITS = {
  last: [['pic', 'Photo'], ['nick', 'Short name'], ['sku', 'SKU'], ['box', 'Weight and box'], ['care', 'How to pack it'], ['who', 'Who it’s for'], ['sum', 'How it went, at the end']],
  left: [['due', 'Due today and late'], ['stores', 'By store'], ['done', 'Packed today'], ['hold', 'On hold']],
  group: [['pic', 'Photo'], ['place', 'Shelf'], ['box', 'Box'], ['care', 'How to pack it and notes'], ['say', 'What the voice says']],
  next: [['pic', 'Photo'], ['more', 'Shelf, buyer and box']],
  far: [['time', 'Speed and time left']],
};
const SPOTHEADS = { last: ['Now', 'Just packed'], left: ['Orders left'], next: ['Up next'], say: ['What to say'] };
// Whole screens to start from.
const SCREENSETS = [['Now and just packed', ['last']], ['Orders left', ['left']], ['Just the number', ['left'], { left: { hide: ['due', 'stores', 'done', 'hold'] } }], ['Both of those', ['last', 'left']], ['The board', ['board']], ['A bit of everything', ['group', 'next', 'left', 'say']]];
const spotOf = (o, k) => { const p = o.opts?.[k] || {}; return { big: +p.big || 100, hide: Array.isArray(p.hide) ? p.hide : [], heads: Array.isArray(p.heads) ? p.heads : [] }; };
const spotTitle = (o, k, n = 0) => (spotOf(o, k).heads[n] || '').trim() || SPOTHEADS[k][n];
// A screen as it is kept, with everything filled in.
const wholeScreen = o => ({ at: '', full: true, big: 100, look: '', lay: '', opts: {}, cut: {}, ...o, shows: (Array.isArray(o.shows) ? o.shows : []).filter(k => SHOWS.some(s => s[0] === k)).slice(0, MOSTPARTS) });
const readScreens = t => { try { const l = JSON.parse(t); return Array.isArray(l) ? l.filter(o => o?.id > 0).map(wholeScreen) : []; } catch { return []; } };
// The controls for one part, the same in the app and on the screen itself. The buttons all say data-spot="what:part:which".
const spotTools = (o, k) => {
  const n = o.shows.indexOf(k), p = spotOf(o, k), name = SHOWS.find(s => s[0] === k)[1], b = (what, t, label, off) => `<button data-spot="${what}:${k}" aria-label="${label}"${off ? ' disabled' : ''}>${t}</button>`;
  return `<div class="spot" data-tool="${k}"><b>${name}</b><span class="pbtns">${o.shows.length > 1 ? b('up', '←', `Move ${name} forward`, n < 1) + b('down', '→', `Move ${name} back`, n === o.shows.length - 1) : ''}${b('less', 'A−', `${name} smaller`, p.big <= 50)}${b('more', 'A+', `${name} bigger`, p.big >= 200)}${o.shows.length > 1 ? b('drop', 'Remove', `Remove ${name}`) : ''}</span>
    ${(SPOTHEADS[k] || []).map((h, i) => `<label class="phead"><span>${i || SPOTHEADS[k].length > 1 ? `Heading ${i + 1}` : 'Heading'}</span><input data-spothead="${k}:${i}" maxlength="40" placeholder="${h}" value="${esc(p.heads[i] || '')}"></label>`).join('')}
    ${SPOTBITS[k] ? `<div class="chips" role="group" aria-label="What ${name} shows">${SPOTBITS[k].map(([id, t]) => `<button data-spot="hide:${k}:${id}" aria-pressed="${!p.hide.includes(id)}">${t}</button>`).join('')}</div>` : ''}</div>`;
};
// What a press on one of them makes of the screen.
const spotDone = (o, act) => {
  const [what, k, id] = act.split(':'), p = spotOf(o, k), l = [...o.shows], n = l.indexOf(k), put = c => ({ opts: { ...o.opts, [k]: { ...o.opts?.[k], ...c } } });
  if (what === 'add') return l.includes(k) || l.length >= MOSTPARTS ? {} : { shows: [...l, k], cut: {} };
  if (what === 'drop') return l.length > 1 ? { shows: l.filter(x => x !== k), cut: {} } : {};
  if (what === 'swap') { const m = l.indexOf(id); if (n < 0 || m < 0) return {}; [l[n], l[m]] = [l[m], l[n]]; return { shows: l }; }
  if (what === 'up' || what === 'down') { const m = n + (what === 'up' ? -1 : 1); if (!l[m]) return {}; [l[n], l[m]] = [l[m], l[n]]; return { shows: l }; }
  if (what === 'less' || what === 'more') return put({ big: Math.min(200, Math.max(50, p.big + (what === 'more' ? 10 : -10))) });
  if (what === 'hide') return put({ hide: p.hide.includes(id) ? p.hide.filter(x => x !== id) : [...p.hide, id] });
  if (what === 'ready') return { shows: [...SCREENSETS[+k][1]], opts: structuredClone(SCREENSETS[+k][2] || {}), cut: {}, lay: '', big: 100 };
  return {};
};
const spotHead = (o, at, text) => { const [k, i] = at.split(':'), heads = [...spotOf(o, k).heads]; for (let n = 0; n <= +i; n++) heads[n] ??= ''; heads[+i] = text.slice(0, 40); return { opts: { ...o.opts, [k]: { ...o.opts?.[k], heads } } }; };
const spotAdd = o => { const l = SHOWS.filter(([k]) => !o.shows.includes(k)); return o.shows.length < MOSTPARTS ? `<div class="chips" role="group" aria-label="Add">${l.map(([k, n, what]) => `<button data-spot="add:${k}" title="${what}">+ ${n}</button>`).join('')}</div>` : `<p class="dim sm">${MOSTPARTS} things is the most for one screen. Remove one to add another.</p>`; };
const spotReady = () => `<div class="chips" role="group" aria-label="Ready-made screens">${SCREENSETS.map(([n], i) => `<button data-spot="ready:${i}">${n}</button>`).join('')}</div>`;
// How the parts share the screen: beside each other on a wide one and above each other on an upright one, unless it was
// picked. Three or four on a wide screen make two rows. The board takes the most room. Sizes that were dragged are in
// "cut", one set for wide screens and one for upright ones.
const areas = (shows, wide, lay, cut) => {
  const n = shows.length, row = lay ? lay === 'row' : wide, big = k => ['board', 'group', 'last'].includes(k) ? 1.7 : ['far', 'say'].includes(k) ? .8 : 1, own = cut?.[wide ? 'w' : 't'] || {}, none = shows.map(() => '');
  const out = (c, r, spots) => {
    const fit = (l, d) => Array.isArray(l) && l.length === d.length && l.every(x => x > 0) ? l.map(Number) : d;
    const cs = fit(own.c, c), rs = fit(own.r, r), say = l => l.map(x => `minmax(0,${+x.toFixed(3)}fr)`).join(' ');
    return { c: cs, r: rs, cols: say(cs), rows: say(rs), spots };
  };
  if (n < 2) return out([1], [1], ['']);
  // One tall part, and two above each other beside it: the first stands left, unless the big one was put last.
  if (n === 3 && wide && !lay && shows.some(k => big(k) > 1)) { return shows.findIndex(k => big(k) > 1) < 2 ? out([1.9, 1], shows.slice(1).map(big), shows.map((_, i) => i ? `${i}/2` : '1/1/3/2')) : out([1, 1.9], shows.slice(0, 2).map(big), shows.map((_, i) => i < 2 ? `${i + 1}/1` : '1/2/3/3')); }
  if (n < 4 || lay || !wide) return row ? out(shows.map(big), [1], none) : out([1], shows.map(big), none);
  return out([1.4, 1], [1.4, 1], none);
};
// What makes sense to say at this moment: the words, what they do, and what a press on them does (`data-…`). The strip
// on the Pack page and "What to say" on the other monitors show the same. A phrase that was switched off isn't there.
const sayNow = p => {
  const r = p.run, s = r.stops[r.at], flat = t => t.toLowerCase().replace(/['’]/g, '').replace(/[^a-z0-9 ]/g, ' ').replace(/\s+/g, ' ').trim(), one = s?.boxes.length === 1, { same = 0, others = 0 } = p.fresh || {};
  let none = []; try { none = JSON.parse(S.settings?.wordsOff || '[]').map(flat); } catch { /* Nothing is off. */ }
  const say = (t, what = '', does) => [t, what, does || `packsay="${t.replace('’', "'")}"`], weight = say(S.settings?.weightUnit === 'g' ? 'Change weight to 900 grams' : 'Change weight to 2 pounds', 'or whatever it is', 'sayweight'), noted = s && (s.boxes.some(b => b.note || b.told?.some(t => t.note)) || s.things.some(t => t.care));
  const more = same + others ? [say(same + others === 1 ? 'Add it' : 'Add them', 'the new orders'), say('Not now', 'leaves them')] : [];
  const l = r.mode === 'paused' ? [say('Keep going', 'when you’re back', 'do="continue"')]
    : r.mode === 'finished' || !s ? [...more, ...r.stops.some(x => !x.done) ? [say('Go back', 'to the ones you left', 'do="back"')] : []]
    : r.quote ? [say(`Pay for the label${one ? '' : 's'}`, 'buys them', 'do="buy"'), say('Cancel', 'buys nothing', 'do="cancel"'), say('Use a bigger box', 'and ask again'), weight, say('What’s the fastest?'), say('What does UPS cost?')]
    : ['printed', 'practice'].includes(s.labels) ? [say('Next one', 'it’s packed', 'do="next"'), ...more, say('Print it again', 'another copy'), say('What box is it?'), say('Who is it for?'), say('How many are left?'), say('Go back', 'to the one before', 'do="back"')]
    : s.labels === 'buying' ? [say('What box is it?'), say('Where is it?'), say('How many are left?')]
    : s.labels === 'pricing' ? [say('Cancel', 'buys nothing', 'do="cancel"'), say('Where is it?'), say('How many are left?')]
    : [say(`Print label${one ? '' : 's'}`, 'for the whole group', 'do="print"'), ...more, weight, say('Use a bigger box', 'the next one of yours'), say('What’s the rate?', 'buys nothing'), ...noted ? [say('What’s the note?')] : [], say('Where is it?'), say('Skip this one', 'leaves it for the end', 'do="skip"'), say('How many do we have?')];
  if (r.quote === null && !s?.parcel && l.includes(weight)) l.unshift(...l.splice(l.indexOf(weight), 1));
  return l.filter(x => !none.includes(flat(x[0]))).slice(0, 8);
};
