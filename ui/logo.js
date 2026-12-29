'use strict';
// The box in the corner. A click opens it, something hops out and back in, and it closes again.
const LOGO = `<svg id="logo" viewBox="100 90 312 332" aria-hidden="true"><path class="in" d="M128 178l128-62 128 62-128 62z"/><path class="lid" id="lid2"/><g id="hop"><path class="gift" d="M256 118l46 22v52l-46 22-46-22v-52z"/><path class="cut" d="M210 140l46 22 46-22M256 162v52"/></g><path class="side" d="M128 178l128 62 128-62v156l-128 62-128-62z"/><path class="cut" d="M256 240v156"/><path class="lid" id="lid1"/></svg>`;
const ease = t => t < 0 ? 0 : t > 1 ? 1 : t * t * (3 - 2 * t);
let hopping = 0;
function pose(t) {
  // Open for the first third, closed again in the last, with a little squash at the end.
  const open = ease(t / .26) - ease((t - .68) / .2), a = open * 2.25, up = Math.sin(Math.PI * ease((t - .1) / .62)) * 150;
  const flap = (x, y, dx, dy) => { const c = Math.cos(a), s = Math.sin(a), ox = dx * c, oy = dy * c - 78 * s; return `M${x} ${y}l128 62l${ox} ${oy}l-128-62z`; };
  $('#lid1').setAttribute('d', flap(128, 178, 64, -31));
  $('#lid2').setAttribute('d', flap(256, 116, -64, 31));
  $('#hop').setAttribute('transform', `translate(0 ${60 - up}) rotate(${Math.sin(t * 9) * 9 * open} 256 166)`);
  $('#hop').style.display = open > .02 ? '' : 'none';
  const j = Math.sin(Math.PI * ease(t / .16)) * .07 + Math.sin(Math.PI * ease((t - .84) / .16)) * .09, big = 1 + open * .22;
  $('#logo').style.transform = `scale(${big * (1 + j)},${big * (1 - j)})`;
}
function hop() {
  if (hopping) return;
  if (matchMedia('(prefers-reduced-motion:reduce)').matches) { $('#logo').animate?.([{ opacity: .4 }, { opacity: 1 }], 300); return; }
  const from = performance.now(), step = now => {
    const t = (now - from) / 1150;
    // The bar may have been drawn again in the meantime.
    if (!$('#logo')) { hopping = 0; return; }
    pose(Math.min(t, 1));
    hopping = t < 1 ? requestAnimationFrame(step) : 0;
  };
  hopping = requestAnimationFrame(step);
}
