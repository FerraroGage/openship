// Every screen file shares one list of actions, so the same name in two of them quietly replaces the first.
// The ones that do that on purpose keep the first one inside themselves, as `name: (plain => ...)(A.name)`.
import fs from 'node:fs';
const ui = new URL('../ui/', import.meta.url), names = {};
for (const f of fs.readdirSync(ui).filter(f => f.endsWith('.js') && f !== 'table.js')) {
  const s = fs.readFileSync(new URL(f, ui), 'utf8');
  for (const b of s.matchAll(/(?:const A = \{|Object\.assign\(A, \{)([\s\S]*?)^\}\)?;/gm))
    for (const m of b[1].matchAll(/^  (?:async )?(\w+)(?:\(|:|,$)(.*)/gm)) if (!m[2].includes('plain =>')) (names[m[1]] ??= []).push(f);
}
const twice = Object.entries(names).filter(([, l]) => l.length > 1);
for (const [n, l] of twice) console.log(`${n} is in ${l.join(' and ')}`);
process.exit(twice.length ? 1 : 0);
