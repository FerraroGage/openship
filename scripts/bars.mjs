// Has the page read the photos that bars.py made. Usage: node bars.mjs <file:///preview.html> <folder>
import { browse } from './look.mjs';
const b = await browse(), p = await b.newPage(); await p.goto(process.argv[2]); await p.waitForFunction('S.orders.length>0');
const { readdirSync, readFileSync } = await import('fs'); let bad = 0;
for (const f of readdirSync(process.argv[3]).filter(f => f.endsWith('.jpg')).sort()) {
  const want = f.split('_')[1].replace(/~/g, '-'), data = readFileSync(`${process.argv[3]}/${f}`).toString('base64'), t = Date.now();
  const got = await p.evaluate(async d => { const r = await fetch(`data:image/jpeg;base64,${d}`); return BARS.photo(await r.blob()); }, data).catch(e => String(e).slice(0, 90));
  if ((got ?? 'null') !== want) { bad++; console.log('BAD', f, got); } else console.log('ok', f, Date.now() - t, 'ms');
}
await b.close(); console.log(bad ? `${bad} bad` : 'ALL GOOD'); process.exit(bad ? 1 : 0);
