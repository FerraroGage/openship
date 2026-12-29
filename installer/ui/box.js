'use strict';
// The box from the app's logo, drawn large. It opens, parts drop in while the real work goes on, then it closes,
// gets a label and settles. Everything is moved by two small springs and a clock, so nothing jumps when the work
// is faster or slower than expected.
const Box = (() => {
  const INK = '#161616', MARK = '#ffd84d', PAPER = '#ffffff', INSIDE = '#4a4842', SHADE = '#e9bf33';
  // Plain parts, 100 units wide, in the style of ui/parts-art.js but filled in.
  const PARTS = [
    // Fan
    `<circle cx="50" cy="50" r="45" fill="${PAPER}"/><path d="M45 43C30 37 31 17 50 14c8 7 8 17 2 27zM58 49c13-10 30-1 29 18-9 5-19 1-27-11zM46 58c0 15-19 23-31 10 1-10 12-16 27-15z" fill="${MARK}"/><circle cx="50" cy="50" r="8" fill="${INK}"/>`,
    // Belt
    `<path d="M55 80L88 34A15.600 15.600 0 0066 12L20 45A25 25 0 1055 80zM47 74L80 28A6 6 0 0072 20L26 53A15.600 15.600 0 1047 74z" fill="${PAPER}" fill-rule="evenodd"/><circle cx="35" cy="65" r="7" fill="${MARK}"/><circle cx="76" cy="24" r="1.500"/>`,
    // Knob
    `<circle cx="50" cy="54" r="40" fill="${PAPER}"/><circle cx="50" cy="54" r="25" fill="${MARK}"/><path d="M50 30v22M50 2v5M15 15l4 4M85 15l-4 4" fill="none"/>`,
    // Circuit board
    `<rect x="7" y="14" width="86" height="72" rx="7" fill="${PAPER}"/><rect x="35" y="36" width="30" height="28" rx="3" fill="${MARK}"/><path d="M42 36V26H22M58 36V26h20M35 44H20v14M65 44h15v14M42 64v10H22M58 64v10h20" fill="none"/>`,
    // Heating element
    `<path d="M37 92V78H20a8 8 0 01-8-8V18a8 8 0 0116 0v36a7.500 7.500 0 0015 0V18a8 8 0 0116 0v36a7.500 7.500 0 0015 0V18a8 8 0 0116 0v52a8 8 0 01-8 8H63v14" fill="none" stroke-width="13"/><path d="M37 92V78H20a8 8 0 01-8-8V18a8 8 0 0116 0v36a7.500 7.500 0 0015 0V18a8 8 0 0116 0v36a7.500 7.500 0 0015 0V18a8 8 0 0116 0v52a8 8 0 01-8 8H63v14" fill="none" stroke="${PAPER}" stroke-width="4.500"/>`,
    // Water filter
    `<path d="M27 30h46v52a11 11 0 01-11 11H38a11 11 0 01-11-11z" fill="${PAPER}"/><path d="M27 30l7-13h32l7 13z" fill="${MARK}"/><path d="M41 17V6h18v11M27 43h46M27 77h46M39 51v18M50 51v18M61 51v18" fill="none"/>`,
    // Drawer wheel
    `<path d="M20 92h60" fill="none"/><circle cx="50" cy="47" r="40" fill="${PAPER}"/><circle cx="50" cy="47" r="27" fill="none"/><path d="M50 40V20M57 51l17 10M43 51L26 61" fill="none"/><circle cx="50" cy="47" r="8" fill="${MARK}"/>`,
  ];
  const svg = document.getElementById('box'), still = matchMedia('(prefers-reduced-motion:reduce)');
  svg.innerHTML = `<ellipse id="shade" cx="165" cy="386" rx="112" ry="17" fill="${SHADE}"/>
    <g id="all"><path d="M128 178l128-62 128 62-128 62z" fill="${INSIDE}"/><path id="far" fill="${INK}" stroke="${MARK}" stroke-width="9" stroke-linejoin="round"/>
    <g id="falling" stroke="${INK}" stroke-width="5" stroke-linecap="round" stroke-linejoin="round"></g>
    <path d="M128 178l128 62 128-62v156l-128 62-128-62z" fill="${INK}"/><path d="M256 240v156" stroke="${MARK}" stroke-width="9"/>
    <g id="label"><g transform="matrix(1 -.484 0 1 282 256)"><rect width="78" height="88" rx="5" fill="${PAPER}"/><path d="M10 14h26M10 24h40M10 34h33" stroke="${INK}" stroke-width="4" stroke-linecap="round"/><path d="M0 46h78" stroke="${INK}" stroke-width="2.500"/><path d="M11 55v23M17 55v23M25 55v23M30 55v23M38 55v23M43 55v23M52 55v23M58 55v23M67 55v23" stroke="${INK}" stroke-width="3"/></g></g>
    <path id="near" fill="${INK}" stroke="${MARK}" stroke-width="9" stroke-linejoin="round"/></g>
    <path id="hit" d="M50 170l115-60 115 60v170l-115 56-115-56z" fill="transparent"/>`;
  const at = id => svg.querySelector('#' + id), all = at('all'), falling = at('falling'), label = at('label');

  let open = 0, openV = 0, want = 0;      // the lid: 0 is shut, 1 is wide open
  let give = 0, giveV = 0;                // how far the box is pressed down
  let up = 0, upV = 0;                    // how far it is off the ground
  let near = 0, busy = false;             // the pointer, and whether the work has started
  let drops = [], queue = 0, next = 0, gap = 0, sent = 0, closing = null, stuck = 0, last = 0, frame = 0;

  const flap = (x, y, dx, dy) => {
    const a = open * 2.25, c = Math.cos(a), s = Math.sin(a), ox = dx * c, oy = dy * c - 78 * s;
    return `M${x} ${y}l128 62l${ox.toFixed(2)} ${oy.toFixed(2)}l-128-62z`;
  };
  function draw() {
    at('near').setAttribute('d', flap(128, 178, 64, -31));
    at('far').setAttribute('d', flap(256, 116, -64, 31));
    const w = .82 * (1 + give * .5), h = .82 * (1 - give);
    all.setAttribute('transform', `translate(165 ${(386 - up).toFixed(2)}) scale(${w.toFixed(4)} ${h.toFixed(4)}) translate(-256 -396)`);
    const far = 1 - Math.min(up / 160, .5);
    at('shade').setAttribute('transform', `translate(165 386) scale(${(far * (1 + give * .4)).toFixed(3)} ${far.toFixed(3)}) translate(-165 -386)`);
    for (const d of drops) d.el.setAttribute('transform', `translate(${d.x.toFixed(2)} ${d.y.toFixed(2)}) rotate(${d.turn.toFixed(2)}) scale(1.2) translate(-50 -50)`);
    // The label comes in from the front and is pressed on.
    const l = Math.min(stuck, 1), e = 1 - (1 - l) ** 3;
    label.style.opacity = Math.min(1, l * 3);
    label.setAttribute('transform', `translate(${((1 - e) * 60).toFixed(2)} ${((1 - e) * -34).toFixed(2)}) translate(321 281) scale(${(1.35 - .35 * e).toFixed(3)}) translate(-321 -281)`);
  }
  function drop(fromInside) {
    const el = document.createElementNS('http://www.w3.org/2000/svg', 'g'), n = next++ % PARTS.length, side = n % 2 ? 1 : -1;
    el.innerHTML = PARTS[n];
    falling.append(el);
    drops.push({ el, n, x: 256 + side * 7, y: fromInside ? 306 : -140, v: fromInside ? -1020 : 120, turn: fromInside ? 0 : side * -26, spin: fromInside ? side * 60 : side * 34, in: false });
  }
  // Moves everything on by a moment. The page's own test calls it by hand.
  function step(dt) {
    // The lid follows what is asked of it without swinging past.
    openV += ((want - open) * 150 - openV * 23) * dt; open += openV * dt;
    giveV += (-give * 420 - giveV * 17) * dt; give += giveV * dt;
    if (up > 0 || upV > 0) {
      up += upV * dt; upV -= 1900 * dt;
      if (up <= 0) { giveV += -upV * .0042; up = 0; upV = 0; }
    }
    for (const d of drops) {
      d.v += 2300 * dt; d.y += d.v * dt; d.turn += d.spin * dt;
      if (d.v > 0 && !d.in && d.y > 235) { d.in = true; giveV += 1.500; }
    }
    for (const d of drops.filter(d => d.v > 0 && d.y > 308)) d.el.remove();
    drops = drops.filter(d => !(d.v > 0 && d.y > 308));
    gap -= dt;
    if (busy && queue > 0 && gap <= 0 && open > .75) { drop(); queue--; gap = closing ? .24 : .46; }
    if (closing && !queue && !drops.length) {
      want = 0;
      if (open < .05) {
        // Shut for good: the label goes on, and the box answers with a small bounce.
        if (!stuck) giveV += 1.100;
        const before = stuck;
        stuck += dt / .3;
        if (before < 1 && stuck >= 1) { giveV += 2.200; upV = 150; }
        if (stuck > 2.800) { const done = closing; closing = null; busy = false; done(); }
      }
    } else if (!busy) want = drops.length ? 1 : near;
    draw();
    const quiet = Math.abs(want - open) < .002 && Math.abs(openV) < .01 && Math.abs(give) < .0006 && Math.abs(giveV) < .01;
    return !quiet || up > 0 || drops.length > 0 || queue > 0 || !!closing;
  }
  function run(now) {
    const dt = Math.min((now - last) / 1000, .05); last = now;
    // Small steps keep the springs steady when a frame comes late.
    let more = true;
    for (let left = dt; left > 0; left -= 1 / 120) more = step(Math.min(left, 1 / 120));
    frame = more ? requestAnimationFrame(run) : 0;
  }
  const wake = () => { if (!frame) { last = performance.now(); frame = requestAnimationFrame(run); } };
  // Without motion there are three pictures: shut, open, and shut with its label.
  const set = (o, l) => { open = want = o; openV = give = giveV = up = upV = 0; stuck = l; falling.textContent = ''; drops = []; draw(); };

  addEventListener('pointermove', e => {
    if (busy || still.matches || stuck) return;
    const r = svg.getBoundingClientRect(), away = Math.hypot(e.clientX - r.left - 165, e.clientY - r.top - 270);
    near = Math.max(0, Math.min(1, (250 - away) / 190)) * .34;
    wake();
  });
  document.documentElement.addEventListener('pointerleave', () => { near = 0; if (!busy && !still.matches) wake(); });
  // A click: it hops, and something jumps out and back in.
  at('hit').addEventListener('click', () => {
    if (busy || still.matches || up > 0 || drops.length) return;
    upV = 330;
    if (!stuck) { open = Math.max(open, .3); want = 1; drop(true); }
    wake();
  });
  draw();
  return {
    step, parts: PARTS.length,
    start() { busy = true; closing = null; queue = 0; sent = 0; stuck = 0; gap = .1; want = 1; still.matches ? set(1, 0) : wake(); },
    // How far the real work is, from 0 to 1. One part for each seventh.
    progress(p) {
      const n = Math.min(PARTS.length, 1 + Math.floor(p * (PARTS.length - 1) + 1e-6));
      if (n > sent) { queue += n - sent; sent = n; if (!still.matches) wake(); else queue = 0; }
    },
    finish() {
      if (still.matches) { set(0, 1); busy = false; return Promise.resolve(); }
      queue = Math.min(queue, 3);
      return new Promise(r => { closing = r; wake(); });
    },
    // Something went wrong: it just stays open.
    halt() { busy = true; closing = null; queue = 0; want = 1; still.matches ? set(1, 0) : wake(); },
  };
})();
