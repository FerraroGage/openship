// Checks docs/signed-in.html: a store's answer goes on to OpenShip on this computer, and nothing else goes anywhere.
import fs from 'node:fs';
import vm from 'node:vm';
const page = fs.readFileSync(new URL('../docs/signed-in.html', import.meta.url), 'utf8'), code = page.match(/<script>([\s\S]*?)<\/script>/)[1];
const went = search => { let to = ''; const e = {}; vm.runInNewContext(code, { URLSearchParams, location: { search, replace: a => { to = a; } }, document: { querySelector: () => e } }); if (to !== (e.href || '')) throw Error('the button leads somewhere else'); return to; };
const w = 'ab'.repeat(16), bad = [];
const is = (search, want) => { const got = went(search); if (got !== want) bad.push(`${search}\n  went to ${got || 'nowhere'}`); };
is(`?code=C0DE&state=50123-${w}`, `http://127.0.0.1:50123/signed-in?code=C0DE&state=50123-${w}`);
is(`?state=50123-${w}&code=v%5E1.1%23i%5E1%26x%3D%3D&expires_in=299`, `http://127.0.0.1:50123/signed-in?code=v%5E1.1%23i%5E1%26x%3D%3D&state=50123-${w}`);
is(`?error=access_denied&state=50123-${w}`, `http://127.0.0.1:50123/signed-in?error=access_denied&state=50123-${w}`);
for (const s of ['', '?code=x', `?state=50123-${w}`, `?code=x&state=0-${w}`, `?code=x&state=80-${w}`, `?code=x&state=1023-${w}`, `?code=x&state=65536-${w}`, `?code=x&state=99999-${w}`, `?code=x&state=50123-${w}0`, `?code=x&state=50123@evil.example-${w}`, `?code=x&state=50123%0A-${w}`, `?code=x&state=50123-${w}%0A`, `?code=a%0Ab&state=50123-${w}`, `?error=%3Cb%3E&state=50123-${w}`]) is(s, '');
if (/https?:\/\/(?!127\.0\.0\.1)/.test(code) || /fetch|XMLHttp|sendBeacon|localStorage|cookie/.test(code)) bad.push('the page talks to somebody else');
console.log(bad.length ? bad.join('\n') : 'ALL GOOD');
process.exit(bad.length ? 1 : 0);
