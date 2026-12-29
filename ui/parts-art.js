'use strict';
// Shown while a part has no photo: a plain drawing of that kind of part, 64 units wide. app.css and products.css
// set the thickness of the line, so the same drawing works small in a list and large on a part's own page.
const ART = {
  pump: '<path d="M43 35V13M31 20.5V13M28 13h18"/><path d="M31 20.5a16 16 0 1012 14.5"/><circle cx="27" cy="36" r="5"/><path d="M27 31c1-4 4-5 7-4M31.300 38.500c3 2.900 2.400 5.900-.100 8M22.700 38.500c-4 1.200-6.500-.500-7.100-3.700"/><path d="M17 57h20M20 50.500V57M34 50.500V57"/>',
  element: '<path d="M26 58v-8H13a5 5 0 01-5-5V12a5 5 0 0110 0v23a4.5 4.5 0 009 0V12a5 5 0 0110 0v23a4.5 4.5 0 009 0V12a5 5 0 0110 0v33a5 5 0 01-5 5H38v8M22 58h8M34 58h8"/>',
  belt: '<path d="M35.0 51.3L56.1 21.8A10 10 0 0 0 42.2 7.9L12.7 29.0A16 16 0 1 0 35.0 51.3z"/><path d="M30.5 48.1L51.7 18.6A4.5 4.5 0 0 0 45.4 12.3L15.9 33.5A10.5 10.5 0 1 0 30.5 48.1z"/><path d="M22 42h.01"/>',
  thermostat: '<circle cx="32" cy="35" r="14"/><circle cx="32" cy="35" r="7"/><path d="M20.500 27H11a6 6 0 00-6 6v4a6 6 0 006 6h9.500M43.500 27H53a6 6 0 016 6v4a6 6 0 01-6 6h-9.500M12 35h.01M52 35h.01"/><path d="M23 24V11h5v10.500M36 21.500V11h5v13"/>',
  valve: '<rect x="23" y="13" width="20" height="17" rx="2"/><path d="M28 13V7M38 13V7M23 18.500h20M23 24.500h20M28 30v6M38 30v6"/><path d="M22 36h22v16H22zM22 38H8v12h14M12.500 38v12M17 38v12M44 40h12M44 48h12M50 40v8"/>',
  igniter: '<path d="M24 34V13a4 4 0 018 0v13a0 0 0 000 0V13a4 4 0 018 0v21"/><rect x="18" y="34" width="28" height="11" rx="2.500"/><path d="M26 45v3c0 5-9 3-9 10M38 45v3c0 5 9 3 9 10"/>',
  bin: '<path d="M6 32h42v19a4 4 0 01-4 4H10a4 4 0 01-4-4zM6 32l10-13h42L48 32M58 19v19L48 51M16 19V8h42v11M12 40h30"/>',
  ice: '<rect x="42" y="9" width="15" height="25" rx="2.500"/><path d="M42 13H7v6a12 12 0 0012 12h23M18.500 13v17.500M30 13v18M49.500 16v5"/><rect x="12" y="43" width="12" height="12" rx="2.500" transform="rotate(-14 18 49)"/><rect x="31" y="42" width="12" height="12" rx="2.500" transform="rotate(16 37 48)"/>',
  gasket: '<rect x="12" y="5" width="40" height="54" rx="8"/><rect x="19" y="12" width="26" height="40" rx="3"/><path d="M14.400 7.400l5.500 5.500M49.600 7.400l-5.500 5.500M14.400 56.600l5.500-5.500M49.600 56.600l-5.500-5.500"/>',
  wheel: '<circle cx="32" cy="30" r="23"/><circle cx="32" cy="30" r="16"/><circle cx="32" cy="30" r="5"/><path d="M32 25V14M36.300 32.500l9.600 5.500M27.700 32.500L18.100 38M12 59h40"/>',
  switch: '<rect x="10" y="24" width="44" height="22" rx="3"/><path d="M39 24v-7h8v7M12 18l37-8M12 18v6M18 46v10M32 46v10M46 46v10M20 35h.01M44 35h.01"/>',
  board: '<rect x="6" y="11" width="52" height="42" rx="3"/><rect x="24" y="24" width="16" height="16" rx="1.500"/><path d="M28 24v-4M36 24v-4M28 44v-4M36 44v-4M24 28h-4M24 36h-4M44 28h-4M44 36h-4"/><path d="M13 18h.01M51 18h.01M13 46h.01M51 46h.01M20 28h-7M20 36h-4v10h6M44 28h7M44 36h4v10h-6M28 20v-3h-8M36 20v-3h8"/>',
  filter: '<path d="M18 19h28v32a7 7 0 01-7 7H25a7 7 0 01-7-7zM18 19l4-7h20l4 7M27 12V6h10v6M18 27h28M18 47h28M25 32v10M32 32v10M39 32v10"/>',
  knob: '<circle cx="32" cy="35" r="22"/><circle cx="32" cy="35" r="13"/><path d="M32 22v10M32 4v3M10.500 13l2 2M53.500 13l-2 2"/>',
  motor: '<rect x="10" y="17" width="34" height="30" rx="5"/><path d="M44 27h6v10h-6M50 32h9M18 25h18M18 32h18M18 39h18M15 47v7M39 47v7M10 54h34M22 17v-6h10v6"/>',
  fan: '<circle cx="32" cy="32" r="26"/><circle cx="32" cy="32" r="5"/><path d="M29 28C20 24 21 12 32 11c4 4 4 10 1 16M37 31c8-6 18 0 16 11-5 2-11-1-15-7M29.500 36.500C29 46 17 50 11 41c1-5 7-9 16-8"/>',
  hose: '<path d="M7 20h12c10 0 13 5 13 12s3 12 13 12h12M7 9h12c17 0 24 9 24 23M21 32c0 15 8 23 24 23h12M7 7v15M12 7v15M52 42v15M57 42v15"/>',
  handle: '<path d="M18 5h8a4 4 0 014 4v3h4a12 12 0 0112 12v16a12 12 0 01-12 12h-4v3a4 4 0 01-4 4h-8zM30 20h1a7 7 0 017 7v10a7 7 0 01-7 7h-1zM24 13h.01M24 51h.01"/>',
  part: '<path d="M27 7h10l1.500 7 4.500 2.600 6.800-2.200 5 8.700L49.500 28v8l5.300 4.900-5 8.700-6.800-2.200-4.500 2.600L37 57H27l-1.500-7-4.500-2.600-6.800 2.200-5-8.700 5.300-4.900v-8l-5.300-4.900 5-8.700 6.800 2.200 4.500-2.600z"/><circle cx="32" cy="32" r="9"/>',
};
// The first line that fits decides, so "door switch" comes before "door bin". The type is asked before the name.
const KINDS = [
  ['board', /\b(boards?|pcb|control (module|unit|panel)|timers?|modules?|inverter)\b/], ['pump', /pump/], ['valve', /valve|solenoid/], ['filter', /filter/],
  ['switch', /switch/], ['thermostat', /thermostat|fuse|thermistor|sensor|cut-?off|thermal/], ['igniter', /ignit(e|o)r|spark|electrode/], ['element', /element|heater|\bcoil|burner|heating/],
  ['ice', /\bice\b/], ['belt', /\bbelts?\b/], ['wheel', /wheel|adjuster|roller|caster|pulley|bearing/], ['gasket', /gasket|\bseals?\b|\bboot\b|bellow/], ['fan', /\bfans?\b|blower|blade/],
  ['motor', /motor|compressor/], ['hose', /hose|tube|tubing|duct/], ['knob', /knob|dial/], ['handle', /handle|latch|strike|hinge/], ['bin', /\bbins?\b|shelf|drawer|basket|tray|\brack|crisper|dispenser/],
];
const artOf = i => { for (const s of [i?.kind, i?.name]) { const t = (s || '').toLowerCase(), k = t && KINDS.find(([, r]) => r.test(t)); if (k) return k[0]; } return 'part'; };
const partArt = i => `<svg class="art" viewBox="0 0 64 64" aria-hidden="true">${ART[artOf(i)]}</svg>`;
Object.assign(DRAW, {
  grow: '<path d="M9 4H4v5M15 4h5v5M9 20H4v-5M15 20h5v-5"/>',
  copy: '<rect x="8" y="8" width="12" height="12" rx="2.5"/><path d="M16 4.500H6.500a2 2 0 00-2 2V16"/>',
  left: '<path d="M15 5l-7 7 7 7"/>',
  right: '<path d="M9 5l7 7-7 7"/>',
});
