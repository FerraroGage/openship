// The preview has to understand the same sentences as the app. phrases.json has them, and a test in change.rs reads it too.
import { readFileSync } from 'fs';
const at = f => readFileSync(new URL(f, import.meta.url), 'utf8');
globalThis.window = globalThis;
const guide = at('../ui/guide.js'), from = guide.indexOf('const GUIDE = ') + 14;
globalThis.GUIDE = JSON.parse(guide.slice(from, guide.indexOf('\n];', from) + 2));
(0, eval)(at('../preview/change.js'));
const boxes = ['Small box', 'Medium box', 'Flat', 'Bubble mailer', 'Box 4', '10x8 mailer'];
// Commands and the older questions are backend.js's own work.
const others = /^(do |Costs|HowMany|Note)/, all = JSON.parse(at('phrases.json')).filter(([, m]) => !others.test(m));
const bad = all.map(([s, m]) => [s, m, CHANGE(s, boxes) || '']).filter(([, m, got]) => got !== m);
const off = [['Use a bigger box, please', 'Use a bigger box'], ['No, change the weight to three pounds', 'Change the weight to 2 pounds'], ['Use the small box', 'Use the medium box']].filter(([s, o]) => CHANGE(s, boxes, [o]) !== 'off');
for (const [s, m, got] of bad) console.log(`${s}: ${got || 'nothing'} and not ${m || 'nothing'}`);
for (const [s] of off) console.log(`${s} should be off`);
console.log(bad.length || off.length ? 'FAILED' : `All ${all.length} are understood.`);
process.exit(bad.length || off.length ? 1 : 0);
