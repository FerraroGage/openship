// Changing the weight or the box and looking things up, for the made-up shop. A small copy of change.rs: it only counts
// when it is everything that was said. The phrases that are always the same come from guide.js. What comes back is in
// short words, as scripts/phrases.json has them: "weight 352" (ounces), "size 14 10 6", "box Medium box", "Bigger".
window.CHANGE = (() => {
  const l = s => s.split('|');
  const SURE = l('thats wrong|that was wrong|that isnt right|thats not right|thats incorrect|its wrong|correction|corrections|i mean|i meant|i meant to say|actually|my mistake|my bad|oops|that strong|thats strong|that wrong|thats long');
  const NO = l('no|no no|nope|wait|sorry|wrong|hold on|hang on|not that'), LEADS = l('oh|hmm|could you|would you|will you|can we|could we|lets|go ahead and|i want to|i need to|id like to|tell me|okay|ok|alright|please|um|uh|hey|and|now|so|yeah|yep|yes|well|computer|just|you can|can you');
  const TAILS = l('instead|for this one|for that one|on this one|for this|for these|for it|for this box|for this order|for this group|for each box|each|right now|real quick|actually|please|now|thanks|thank you|okay|then');
  const VERBS = l('change|changed|changes|chain|chains|set|sat|sit|make|update|fix|correct|switch|edit|adjust|enter'), WEIGHT = l('weight|weights|waits|wait|waite|weigh|weighs|weighed|way|wade'), WEIGHS = l('weighs|weigh|weighed|weight|weights|waits|wait|ways|way|whey');
  const BOX = l('box|boxes|bucks|books|fox|boxed'), HOLDS = l('box|carton|mailer|envelope|bag|tube|one'), BY = l('by|buy|bye|bi|x|times'), LINK = l('to|at|as|is|be|should|now|about|around|only|exactly|its|it|of|a|the');
  const MAKE = l('make it|make that|make this|makes it|may get|make them|make each|make each one|call it|set it to|set that to|set it at|change it to|change that to|changed it to|change this to|change to|switch it to|correct it to|update it to|put it at|it should be|that should be|this should be|should be|its supposed to be|it needs to be|it should say');
  const WHO = l('it|this|that|this one|that one|the box|this box|the package|this package|each|each one|each box|they each|it only|it just|it really|it actually|this only');
  const TAKE = l('use|use the|use a|use my|switch to|switch to the|switch to a|change to|change to the|change to a|go with|go with the|go with a|try|try the|try a|take the|take a|put it in|put it in the|put it in a|put them in the|put them in a|put this in the|put this in a|pack it in the|pack it in a|pack them in the|make it the|make it a|it goes in the|it goes in a|they go in the');
  const SIZES = l('small|medium|large|big|little|flat|long|tall|extra large|extra small');
  const ONES = l('zero|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|thirteen|fourteen|fifteen|sixteen|seventeen|eighteen|nineteen'), TENS = l('twenty|thirty|forty|fifty|sixty|seventy|eighty|ninety');
  const UNIT = { pound: 16, pounds: 16, lb: 16, lbs: 16, pounce: 16, ounce: 1, ounces: 1, oz: 1, announces: 1, kg: -1000, kgs: -1000, kilo: -1000, kilos: -1000, kilogram: -1000, kilograms: -1000, g: -1, gram: -1, grams: -1 }, CM = l('cm|cms|centimeter|centimeters|centimetre|centimetres'), INCH = l('inch|inches|in|ins');
  const same = (a, b) => a.length === b.length && a.every((x, i) => x === b[i]);
  const once = w => { for (let n = 1; n <= w.length / 2; n++) if (w.length % n === 0 && w.every((x, i) => x === w[i % n])) return w.slice(0, n); return w; };
  const tidy = text => {
    const s = text.toLowerCase().replace(/(^|\s)-(?=\d)/g, ' minus ').replace(/(\d)?\.(?=\d)/g, (m, a) => a ? m : ' 0.').replace(/\.(?!\d)/g, ' ').replace(/[×*]/g, ' by ').replace(/(\d)["″]/g, '$1 inches ').replace(/½/g, ' 1/2 ').replace(/¼/g, ' 1/4 ').replace(/¾/g, ' 3/4 ').replace(/['’]/g, '').replace(/(\d)\/(?=\d)/g, '$1~').replace(/[^a-z0-9.~ ]/g, ' ').replace(/~/g, '/');
    const out = [];
    for (const w of s.split(/\s+/).filter(Boolean)) {
      let parts = w.match(/[\d./]+|[a-z]+/g) || [w];
      if (parts.length < 2 || !/^\d/.test(w) || !parts.every(p => /^\d/.test(p) || p === 'x' || UNIT[p] || CM.includes(p) || INCH.includes(p))) parts = [w];
      for (const p of parts) {
        const f = /^(\d+)\/(\d+)$/.exec(p);
        if (f && +f[2]) { const v = f[1] / f[2], whole = v < 1 && /^\d+$/.test(out.at(-1) || '') ? +out.pop() : 0; out.push(String(whole + v)); }
        else if (p === 'is' && ['what', 'that', 'it', 'who', 'when', 'where'].includes(out.at(-1))) out[out.length - 1] += 's';
        else out.push(p);
      }
    }
    return once(out);
  };
  const digits = w => { let out = ''; for (let n = 0; n < w.length; n++) { const x = w[n], t = TENS.indexOf(x), o = ONES.indexOf(x); if (/^\d+$/.test(x)) out += x; else if (t >= 0) { const one = ONES.indexOf(w[n + 1]), is = one > 0 && one < 10; out += (t + 2) * 10 + (is ? one : 0); n += is; } else if (o >= 0) out += o; else if (x === 'oh' || x === 'o') out += 0; else return ''; } return out; };
  const HEARD = { to: '2', too: '2', for: '4', fore: '4', won: '1', sex: '6', sicks: '6', ate: '8', tin: '10' };
  const whole = w => w.length === 1 && HEARD[w[0]] || digits(w);
  const number = w => {
    const part = { half: .5, quarter: .25 }[w.at(-1)], t = w.join(' ');
    if (part) { const r = w.slice(0, -1); if (!r.length || same(r, ['a'])) return part; const m = r.at(-1) === 'a' ? r.slice(0, -1) : r; const n = m.at(-1) === 'and' ? number(m.slice(0, -1)) : NaN; return n + part; }
    if (t === 'half a') return .5;
    if (/^three quarters?( of a)?$/.test(t)) return .75;
    if (t.endsWith(' and three quarters')) return number(w.slice(0, -3)) + .75;
    if (t === 'a' || t === 'an') return 1;
    if (w[1] === 'hundred') { const r = w.slice(w[2] === 'and' ? 3 : 2); return number([w[0]]) * 100 + (r.length ? number(r) : 0); }
    const p = w.indexOf('point');
    if (p >= 0) { const a = p ? whole(w.slice(0, p)) : '0', b = digits(w.slice(p + 1)); return a && b ? +`${a}.${b}` : NaN; }
    if (w.length === 1 && /^\d+(\.\d+)?$/.test(w[0])) return +w[0];
    const d = whole(w); return d ? +d : NaN;
  };
  const heavy = w => {
    let total = 0, part = [], last = 0;
    for (const x of w) {
      const u = UNIT[x];
      if (!u) { if (x !== 'and' || part.length) part.push(x); continue; }
      if (last && (last > 0 !== u > 0 || Math.abs(last) <= Math.abs(u))) return '';
      total += number(part) * Math.abs(u); last = u; part = [];
    }
    if (!last) return '';
    const rest = part.join(' ');
    if (/^(a )?half$/.test(rest)) total += Math.abs(last) / 2; else if (/^(a )?quarter$/.test(rest)) total += Math.abs(last) / 4;
    else if (part.length) { const n = number(part); if (last !== 16 || !(n < 16)) return ''; total += n; }
    return Number.isNaN(total) ? '' : last > 0 ? `weight ${Math.round(total * 100) / 100}` : `grams ${Math.round(total)}`;
  };
  const sides = w => {
    if (['a', 'an', 'the'].includes(w[0])) w = w.slice(1);
    const end = w.at(-1); if (end === 'one' ? w.some(x => BY.includes(x)) && !BY.includes(w.at(-2)) : BOX.includes(end) || HOLDS.slice(1, 5).includes(end)) w = w.slice(0, -1);
    let cm = null, c = [[]];
    for (const x of w) { if (BY.includes(x)) c.push([]); else if (CM.includes(x) || INCH.includes(x)) { const u = CM.includes(x); if (cm !== null && cm !== u || !c.at(-1).length) return ''; cm = u; } else c.at(-1).push(x); }
    if (c.length === 1) { if (c[0].length !== 3) return ''; c = c[0].map(x => [x]); }
    const n = c.map(x => x.length ? number(x) : NaN);
    return n.some(Number.isNaN) ? '' : n.length === 3 ? `size ${n.join(' ')}${cm ? ' cm' : ''}` : n.length === 2 ? 'Sides' : '';
  };
  const three = w => { const s = sides(w); return s === 'Sides' ? '' : s; };
  // What is left behind one of these beginnings, the longest first.
  const front = (w, all) => all.map(a => a.split(' ')).filter(a => a.every((x, i) => x === w[i])).sort((a, b) => b.length - a.length).map(a => w.slice(a.length));
  const first = (l, f) => { for (const x of l) { const y = f(x); if (y) return y; } return ''; };
  const after = (w, read) => {
    for (let n = 0; ;) {
      const r = w.slice(n), x = r[0], two = ['two', 'too', '2'].includes(x);
      if (n && ['to', 'too'].includes(x) || !(LINK.includes(x) || two)) { const t = read(r); if (t) return t; }
      if (two && r.length > 1) return !w.slice(0, n).includes('to') && !['and', 'point', 'hundred', ...BY].includes(r[1]) && read(r.slice(1)) || read(r);
      if (!LINK.includes(x) || n > 4) return '';
      if (['a', 'the'].includes(x)) { const t = read(r); if (t) return t; }
      n++;
    }
  };
  const weight = (w, sure) => {
    const verb = front(w, VERBS)[0]; let r = verb || w; r = front(r, l('the|its|this|that|my|a'))[0] || r;
    r = front(r, l('box|boxs|package|packages')).find(r => /^weights?$/.test(r[0])) || r;
    const quick = r => heavy(r) || after(r, heavy);
    if (r.length && (verb ? WEIGHT.includes(r[0]) : /^weights?$/.test(r[0]))) { let q = r.slice(1); q = front(q, l('of the box|of this box|of the package|of this package|of this one|of this order|of it|for this box'))[0] || q; if (q[0] === 'from' && q.includes('to')) q = q.slice(q.lastIndexOf('to')); const a = after(q, heavy); if (a) return a; }
    const a = first(front(w, MAKE), quick) || first([...front(w, WHO), w], r => r[0] === 'weighs' || r.length < w.length && WEIGHS.includes(r[0]) ? quick(r.slice(1)) : '');
    return a || (sure ? sure > 1 && heavy(w) || first(front(w, l('its|thats|it was')), quick) : '');
  };
  const size = (w, sure) => {
    const verb = front(w, VERBS)[0]; let r = verb || w; r = front(r, l('the|its|this|that|my'))[0] || r;
    const DIM = l('size|sizes|dimensions'), sized = r => after(front(r, l('of the box|of this box|of the bucks'))[0] || r, verb ? sides : three);
    const a = BOX.includes(r[0]) && DIM.includes(r[1]) ? sized(r.slice(2)) : verb && DIM.includes(r[0]) || BOX.includes(r[0]) ? sized(r.slice(1)) : '';
    return a || first([...front(w, MAKE), ...front(w, TAKE)], three) || (sure ? sure > 1 && three(w) || first(front(w, l('its|its a|thats|it was')), three) : '');
  };
  const called = w => w.map(x => digits([x]) || whole([x]) || (BOX.includes(x) ? 'box' : BY.includes(x) ? 'by' : x)).join(' ');
  const cut = s => { const i = s.lastIndexOf(' '); return i > 0 && HOLDS.includes(s.slice(i + 1)) ? s.slice(0, i) : s; };
  const named = (w, boxes, any) => {
    const change = front(w, VERBS).flatMap(r => front(r, l('the box to|the box to the|the box to a|box to|box to the|this box to the|the bucks to|the bucks to the|the box size to'))), all = [...change, ...front(w, TAKE)];
    for (const [n, r] of all.entries()) {
      if (!r.length || r.length > 6) continue;
      const put = w.slice(0, w.length - r.length), said = called(r), short = r.length > 1 && (HOLDS.includes(r.at(-1)) || BOX.includes(r.at(-1))) ? called(r.slice(0, -1)) : '', loose = put.some(x => ['put', 'pack', 'make', 'goes', 'go'].includes(x)) && w[0] !== 'go', key = `${put.join(' ')} @${short ? ' box' : ''}`;
      if (any && (short || n < change.length)) return ['box', key];
      const hit = boxes.find(b => { const is = called(tidy(b)), bare = cut(is); return is && (said === is || short && (short === bare || short === is) || said === bare && !loose); });
      if (hit) return [`box ${hit}`, key];
      if (short && SIZES.includes(short) && (n < change.length || said.endsWith(' box'))) return [`box ${short}`, key];
    }
    return null;
  };
  const alias = w => {
    const out = [];
    w.forEach((x, n) => {
      const end = n === w.length - 1, was = out.at(-1);
      if (['bucks', 'books', 'fox', 'boxed'].includes(x)) x = 'box'; else if (['raid', 'rates', 'raids', 'rait'].includes(x)) x = 'rate'; else if (['skew', 'skews', 'skus', 'sk'].includes(x)) x = 'sku';
      else if (x === 'k' && was === 's' && w[n + 1] === 'u') { out.pop(); x = 'sku'; } else if (x === 'u' && was === 'sku') return;
      else if (['dew', 'do'].includes(x) && end && n) x = 'due'; else if (['way', 'wait', 'weight', 'weighs', 'waits', 'whey'].includes(x) && end && ['it', 'this', 'one', 'box', 'they', 'its'].includes(was)) x = 'weigh';
      else if (['wait', 'way'].includes(x) && end && was === 'the' && n === 2) x = 'weight'; else if (x === 'stalk') x = 'stock'; else if (x === 'partner' && w[n + 1] === 'number') x = 'part'; else if (x === 'vigor' && BOX.includes(w[n + 1])) x = 'bigger'; else if (x === 'the' && n === 1 && w[0] === 'what') out[0] = 'whats';
      if (out.at(-1) !== x) out.push(x);
    });
    return out.join(' ').replace('small or box', 'smaller box').replace('big or box', 'bigger box').replace('large or box', 'larger box');
  };
  let fixed = null;
  const known = () => fixed ||= new Map(GUIDE.flatMap(g => g[1]).filter(r => /^Ask\(\w+\)$/.test(r[3])).flatMap(([a, , more, does]) => [a, ...more].map(p => [alias(tidy(p)), does.slice(4, -1)])));
  const frame = w => { const out = []; w.forEach((x, n) => { const is = digits([x]) || /^[\d.]+$/.test(x) || UNIT[x] || CM.includes(x) || INCH.includes(x) || ['point', 'half', 'hundred', 'quarter', 'quarters', ...BY].includes(x) || ['and', 'a'].includes(x) && out.at(-1) === '#' || x === 'a' && UNIT[w[n + 1]]; if (!is) out.push(x); else if (out.at(-1) !== '#') out.push('#'); }); return out.join(' '); };
  const form = (w, sure, boxes, any) => {
    const is = alias(w), f = known().get(is); if (f) return [f, is];
    const one = (w, sure) => { const a = weight(w, sure), b = a || size(w, sure); return b && [b, `${frame(w)} ${a ? 'weight' : 'box'}`]; }, a = one(w, sure); if (a) return a;
    const n = w.lastIndexOf('not'), value = r => { if (r[0] === 'its') r = r.slice(1); return r.length > 0 && (!!heavy(r) || !!sides(r) || !Number.isNaN(number(r))); };
    if (n > 0 && value(w.slice(n + 1))) { const f = one(w.slice(0, n), 2); if (f) return f; }
    if (n === 0 || n === 1 && ['its', 'thats'].includes(w[0])) for (let k = n + 2; k < w.length; k++) if (value(w.slice(n + 1, k))) { const f = one(w.slice(w[k] === 'but' ? k + 1 : k), 2); if (f) return f; }
    return named(w, boxes, any);
  };
  const search = (text, boxes, any) => {
    let w = tidy(text), sure = 0;
    while (w.length && w.length < 25) {
      const f = form(w, sure, boxes, any); if (f) return f;
      let left, n; for ([left, n] of [[front(w, SURE)[0], 2], [front(w, NO)[0], 1], [front(w, LEADS)[0], 0]]) if (left) break;
      if (left) { sure = Math.max(sure, n); w = left; continue; }
      const t = TAILS.map(t => t.split(' ')).filter(t => same(w.slice(-t.length), t)).sort((a, b) => b.length - a.length)[0];
      if (!t) return null;
      w = w.slice(0, -t.length);
    }
    return null;
  };
  /** `boxes` holds the names of the saved ones, and `off` the phrases that were switched off. */
  return (text, boxes = [], off = []) => { const f = search(text, boxes, false); return !f ? null : off.some(p => search(p, boxes, true)?.[1] === f[1]) ? 'off' : f[0]; };
})();
