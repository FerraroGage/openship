'use strict';
// What a screen can show, for the screens themselves (table.js), for picking (screens.js) and for the picture of it.
// An id, its name, what it is, and the size it was drawn for: wide and upright.
const SHOWS = [
  ['board', 'The board', 'Every group: ready, label printed, packed', [1100, 720], [560, 1120]],
  ['group', 'This group', 'What goes in the box now, in big letters', [900, 640], [560, 900]],
  ['last', 'Now and just packed', 'Short names, weight and box, side by side', [1100, 660], [560, 1080]],
  ['next', 'Up next', 'The groups that come after this one', [620, 640], [480, 760]],
  ['ready', 'Ready to ship', 'Groups without a label', [420, 640], [420, 760]],
  ['label', 'Label printed', 'Boxes to close and put out', [420, 640], [420, 760]],
  ['packed', 'Packed', 'What is done', [420, 640], [420, 760]],
  ['far', 'How far', 'Orders packed, how fast, and what is left', [640, 420], [420, 560]],
  ['say', 'What to say', 'The words for hands-free packing', [640, 460], [420, 620]],
];
const MOSTPARTS = 4;
// A screen as it is kept, with everything filled in.
const wholeScreen = o => ({ at: '', full: true, big: 100, look: '', lay: '', ...o, shows: (Array.isArray(o.shows) ? o.shows : []).filter(k => SHOWS.some(s => s[0] === k)).slice(0, MOSTPARTS) });
const readScreens = t => { try { const l = JSON.parse(t); return Array.isArray(l) ? l.filter(o => o?.id > 0).map(wholeScreen) : []; } catch { return []; } };
// How the parts share the screen: beside each other on a wide one and above each other on an upright one, unless it was
// picked. Three or four on a wide screen make two rows. The board takes the most room.
const areas = (shows, wide, lay) => {
  const n = shows.length, row = lay ? lay === 'row' : wide, big = k => ['board', 'group', 'last'].includes(k) ? 1.7 : ['far', 'say'].includes(k) ? .8 : 1;
  if (n < 2) return { cols: '1fr', rows: '1fr', spots: [''] };
  const share = l => l.map(k => `minmax(0,${big(k)}fr)`).join(' ');
  if (n < 4 && !(n === 3 && wide && !lay && shows.some(k => big(k) > 1))) return row ? { cols: share(shows), rows: 'minmax(0,1fr)', spots: shows.map(() => '') } : { cols: 'minmax(0,1fr)', rows: share(shows), spots: shows.map(() => '') };
  // A big one on the left and the small ones above each other beside it.
  if (n === 3) { const b = shows.findIndex(k => big(k) > 1), rest = shows.filter((_, i) => i !== b); return { cols: 'minmax(0,1.9fr) minmax(0,1fr)', rows: share(rest), spots: shows.map((k, i) => i === b ? '1/1/3/2' : `${rest.indexOf(k) + 1}/2`) }; }
  if (lay || !wide) return row ? { cols: share(shows), rows: 'minmax(0,1fr)', spots: shows.map(() => '') } : { cols: 'minmax(0,1fr)', rows: share(shows), spots: shows.map(() => '') };
  return { cols: 'minmax(0,1.4fr) minmax(0,1fr)', rows: 'minmax(0,1.4fr) minmax(0,1fr)', spots: shows.map(() => '') };
};
