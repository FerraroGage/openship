// Checks that link.js knows whose key it is. Every key here is made up. Run: node scripts/keys.mjs
import fs from 'node:fs';
const src = fs.readFileSync(new URL('../ui/link.js', import.meta.url), 'utf8').split('const stillNeeds')[0];
const sort = new Function(`${src}\nreturn sortKeys;`)();
const hex = n => '0123456789abcdef'.repeat(8).slice(3, 3 + n), al = n => 'aB3dE5gH7jK9mN1pQ2'.repeat(6).slice(0, n);
const uuid = 'a1b2c3d4-1111-2222-3333-444455556666';
const all = [
  [`shippo_test_${hex(40)}`, { shippo: ['key'] }], [`  "shippo_live_${hex(40)}"  `, { shippo: ['key'] }],
  [`Client ID\n${hex(32)}\nClient secret\nshpss_${hex(32)}\nhttps://admin.shopify.com/store/my-shop/apps`, { shopify: ['id', 'secret', 'shop'] }],
  ['https://My-Shop.myshopify.com/admin', { shopify: ['shop'] }],
  [`App ID (Client ID)  MyName-OpenShip-PRD-${hex(9)}-${hex(8)}\nDev ID ${uuid}\nCert ID (Client Secret)  PRD-${hex(12)}-1a2b-4c3d-9e8f-1234`, { ebay: ['id', 'secret'] }],
  ['Your_Shop-YourShop-OpenSh-abcdefgh', { ebay: ['ru'] }],
  ['https://signin.ebay.com/ws/eBayISAPI.dll?ThirdPartyAuthSucessFailure&isAuthSuccessful=true&code=v%5E1.1%23i&expires_in=299', { ebay: ['address'] }],
  [`amzn1.application-oa2-client.${hex(32)} amzn1.oa2-cs.v1.${hex(64)}\nAtzr|IwEB${al(80)}\nMerchant Token: A2EXAMPLE12345`, { amazon: ['id', 'secret', 'refresh', 'seller'] }],
  [`Client ID: ${uuid}\nClient Secret: AI-${al(70)}_-x`, { walmart: ['id', 'secret'] }],
  [`Consumer Key ${al(48)}\nConsumer Secret ${al(64)}`, { usps: ['id', 'secret'] }], [`${al(48)}\n${al(64)}`, { usps: ['id', 'secret'] }],
  [`xai-${al(80)}`, { grok: ['key'] }], [`AIza${al(35)}`, { gemini: ['key'] }], [`sk-proj-${al(60)}`, { openai: ['key'] }], [`sk_${hex(48)}`, { eleven: ['key'] }], [`sk_car_${al(22)}`, { cartesia: ['key'] }],
  [`https://myshop.com/wp-admin/admin.php?page=wc-settings\nck_${hex(40)}\ncs_${hex(40)}`, { woo: ['id', 'secret', 'url'] }],
  [`https://manage.wix.com/dashboard/${uuid}/home\nIST.eyJ${al(30)}.eyJ${al(90)}.${al(80)}`, { wix: ['key', 'site'] }], [`Store ID ${uuid}`, { godaddy: ['site'] }],
  ['Hello, this is a sentence about appliances-and-parts for you.', {}],
];
let bad = 0;
const say = (what, ok, got) => { if (!ok) { bad++; console.log('FAIL', what.slice(0, 60).replace(/\n/g, ' '), JSON.stringify(got)); } };
for (const [text, want] of all) { const r = sort(text), has = Object.fromEntries(Object.entries(r.got).map(([a, f]) => [a, Object.keys(f)])); say(text, !r.ask.length && !r.no.length && JSON.stringify(Object.entries(has).map(([a, f]) => [a, f.sort()]).sort()) === JSON.stringify(Object.entries(want).map(([a, f]) => [a, [...f].sort()]).sort()), r); }
// 32 letters and digits could be from Shopify or Fish Audio, so it asks, unless the rest says which.
let r = sort(hex(32)); say('asks', r.ask.length === 1 && r.ask[0].length === 4, r);
r = sort(hex(32), '', { shopify: { shop: 'x' } }); say('goes with the shop', r.got.shopify?.id, r);
r = sort(hex(32), 'shopify', { shopify: { id: hex(32) } }); say('the same one twice', r.got.shopify?.id && !r.got.shopify.secret, r);
r = sort(`shpss_${hex(32)}`, 'shopify', { shopify: { id: hex(32) } }); say('the secret', r.got.shopify?.secret, r);
for (const [k, w] of [[`MyName-OpenShip-SBX-${hex(9)}-${hex(8)}`, 'Sandbox'], [`shpat_${hex(32)}`, 'access token'], [`sk-ant-api03-${al(80)}`, 'Claude']]) { r = sort(k); say(k, r.no[0]?.includes(w) && !Object.keys(r.got).length, r); }
console.log(bad ? `${bad} went wrong` : 'ALL GOOD'); process.exit(bad ? 1 : 0);
