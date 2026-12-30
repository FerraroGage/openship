'use strict';
// Settings. To add one, put one line in SETTINGS. The page, the search and “Put back the first settings” come from it.
//   key    its name in the database. Read it with pref('key') here, and with settings.get("key") in Rust.
//   group  one of GROUPS. label is what people read. help goes behind the round “i”, and note stands below the label: keep that for warnings, limits
//          and what costs money. words are extra words to find it by.
//   more   it stands under “Advanced” at the end of its page. A page shows about seven things at first. sub is the small heading that it has there.
//   type   switch ('1' or '0'), number (with min and max), percent (may stay empty), choice (with options: [[value, text]], or a function that
//          gives them), text, money (kept in cents), length (kept in inches) or range (with min, max and step).
//   start  what counts until someone picks something else. Rust has to start from the same.
//   block  the title of the block that shows it, when it doesn't stand in the plain list.
//   when   show it only when this is true.   after  do this once it has changed.   id  for the box, when a script needs it.
// Anything bigger than one box, like the address, goes in BLOCKS. Those can have more as well.
// The pages of Settings, under three small headings: the name, its icon, and what is on it.
const PAGES = [
  ['Work', [['Shipping', 'truck', 'Address, labels, postage and boxes'], ['Orders and packing', 'box', 'The list of orders and the Pack page'], ['Voice', 'sound', 'Who reads to you, how much and how loud'], ['Listening', 'mic', 'Microphone and the words it knows']]],
  ['Shop', [['Stores', 'link', 'Stock, tracking and fees'], ['Products', 'tag', 'Pictures, stock and product labels'], ['Emails', 'mail', 'What buyers get from you'], ['People', 'user', 'Who packs, and what they may do']]],
  ['This app', [['Look', 'pics', 'Colors, units and the first page'], ALONE ? ['Computer', 'screen', 'Move your shop to a PC'] : ['Devices', 'phone', 'Phone, printers, scale and monitors'], ['Updates and data', 'sync', 'Version, backups and exports'], ['Advanced', 'gear', 'Helper, mockup mode and the rest']]],
];
const GROUPS = PAGES.flatMap(([, l]) => l.map(([g]) => g));
const heardOf = (list, none) => [['', list?.length ? none : 'None found'], ...(list || []).map(x => [x, x])];
// Only the stores that someone really sells at.
const packAgain = () => { if (S.view === 'pack') draw(); };
const sells = k => S.stores.some(s => s.id === k && s.linked) || S.orders.some(o => shopOf(o) === k);
const voiceReady = () => !!S.voices?.ready;
const SETTINGS = [
  { key: 'shipPrinter', group: 'Shipping', sub: 'Labels', label: 'Shipping label printer', help: 'Labels are 4 × 6 in.', type: 'choice', id: 'ship', start: '', words: 'thermal pdf', options: () => [['', S.printers?.length ? 'The usual printer' : 'No printer found'], ...(S.printers || []).map(p => [p, p]), ['pdf', 'Save as PDF in Downloads']] },
  { key: 'fast', group: 'Shipping', sub: 'Postage', label: 'Postage to look for', type: 'choice', start: '0', words: 'speed', options: [['0', 'Cheapest'], ['1', 'Fastest']] },
  { key: 'coverOver', group: 'Shipping', more: true, sub: 'Labels', label: 'Cover orders from', note: '0 leaves it off.', help: 'Loss and damage, for what the buyer paid. You can still pick it for one order.', type: 'number', min: 0, max: 10000, unit: 'dollars', start: '0', words: 'insurance insure' },
  { key: 'signOver', group: 'Shipping', more: true, sub: 'Labels', label: 'Ask for a signature from', note: '0 leaves it off.', type: 'number', min: 0, max: 10000, unit: 'dollars', start: '0' },
  { key: 'copies', group: 'Shipping', more: true, sub: 'Labels', label: 'Copies of each shipping label', type: 'number', min: 1, max: 5, start: '1' },
  { key: 'checkAddress', group: 'Shipping', more: true, sub: 'Labels', label: 'Check addresses with USPS first', note: 'USPS asks for a paid licence for this. Without one, leave it off.', help: 'It looks before a price is asked.', type: 'switch', start: '0', when: () => S.carriers.some(c => c.id === 'usps' && c.linked), words: 'correct validate' },
  // These stand together under "Packing slip", with a picture of it. slips.js has that.
  { key: 'slipToo', group: 'Shipping', block: true, label: 'Print one with each label', type: 'switch', start: '0' },
  { key: 'slipPaper', group: 'Shipping', block: true, label: 'Paper', type: 'choice', start: '', options: () => [['', 'Label paper, 4 × 6 in'], ['letter', 'Full sheet, 8½ × 11 in']], after: () => { draw(); return seeSlip(); } },
  { key: 'slipPrinter', group: 'Shipping', block: true, label: 'Printer for full sheets', type: 'choice', start: '', options: () => [['', S.printers?.length ? 'The usual printer' : 'No printer found'], ...(S.printers || []).map(p => [p, p]), ['pdf', 'Save as PDF in Downloads']] },
  { key: 'slipShop', group: 'Shipping', block: true, label: 'Name at the top', help: 'Empty means the name that your emails or labels have.', type: 'text', start: '', after: () => seeSlip() },
  { key: 'slipPrices', group: 'Shipping', block: true, label: 'Prices', type: 'switch', start: '0' }, { key: 'slipNumbers', group: 'Shipping', block: true, label: 'Part numbers', type: 'switch', start: '1' },
  { key: 'slipPlaces', group: 'Shipping', block: true, label: 'Shelf places', type: 'switch', start: '0' }, { key: 'slipCode', group: 'Shipping', block: true, label: 'Code to scan', type: 'switch', start: '1' }, { key: 'slipVideo', group: 'Shipping', block: true, label: 'Install video, as a code to scan', type: 'switch', start: '0', words: 'youtube' },
  { key: 'slipNote', group: 'Shipping', block: true, label: 'Message on the packing slip', type: 'text', start: '' },
  { key: 'holdSaid', group: 'Orders and packing', more: true, sub: 'List of orders', label: 'Hold new orders when the buyer wrote something', help: 'Until you’ve read it and take them off hold.', type: 'switch', start: '0', words: 'message note gift' },
  { key: 'fromStock', group: 'Shipping', more: true, sub: 'Postage', label: 'Ship new orders from the address that has the parts', help: 'When the main address doesn’t have all of them. What you or a rule picks stays.', type: 'switch', start: '0', words: 'warehouse building location stock route', when: () => roomsOn() },
  { key: 'prefer', group: 'Shipping', sub: 'Postage', label: 'Carrier to prefer', help: 'Picked first, as long as it doesn’t cost much more than the others.', type: 'choice', start: 'usps', words: 'carrier company usps ups fedex dhl postage', options: [['', 'Any carrier'], ...Object.entries(CARRIERS)], after: () => draw() },
  { key: 'tryBoxes', group: 'Shipping', sub: 'Postage', label: 'Try other boxes for a lower price', help: 'Asks what it costs in your other saved boxes that the parts fit in too, and takes the cheapest. A box that you or a rule picked stays.', type: 'switch', start: '1', words: 'box bigger cheaper cheapest size postage rates' },
  { key: 'preferUpTo', group: 'Shipping', more: true, sub: 'Postage', label: 'The preferred carrier may cost more by up to', help: 'For one label. When another carrier is cheaper by more than this, that one is picked.', type: 'money', none: 'Nothing', start: '50', when: () => pref('prefer') !== '', words: 'carrier prefer price' },
  { key: 'track', group: 'Shipping', more: true, sub: 'Parcels on their way', label: 'Follow parcels until they arrive', help: 'It looks by itself, and stops after 45 days.', type: 'switch', start: '1', words: 'tracking where delivered' },
  { key: 'trackHours', group: 'Shipping', more: true, sub: 'Parcels on their way', label: 'Look for each parcel every', unit: 'hours', type: 'number', min: 2, max: 48, start: '4', words: 'tracking' },
  { key: 'limitEach', group: 'Shipping', more: true, sub: 'Postage', label: 'Buy without asking, up to', note: 'For one label. Empty means nothing is bought until you say yes to the price.', type: 'money', none: 'Always ask', start: '0', words: 'postage limit price spend' },
  { key: 'limitDay', group: 'Shipping', more: true, sub: 'Postage', label: 'Buy without asking, in one day', note: 'With both filled in, “print labels” buys right away while it stays under them.', type: 'money', none: 'Always ask', start: '0', words: 'postage limit price spend' },
  { key: 'scale', group: 'Shipping', more: true, sub: 'Box and weight', label: 'Read the weight from a USB scale', help: 'Plug it in and switch it on. The weight fills in by itself when you put a box on it.', type: 'switch', start: '1', words: 'scales weigh dymo ounces pounds' },
  { key: 'boxLong', group: 'Shipping', more: true, sub: 'Box and weight', label: 'Usual box, length', help: 'Used until a group of orders has its own box.', type: 'length', start: '9', words: 'size parcel' },
  { key: 'boxWide', group: 'Shipping', more: true, sub: 'Box and weight', label: 'Usual box, width', type: 'length', start: '6', words: 'size parcel' },
  { key: 'boxHigh', group: 'Shipping', more: true, sub: 'Box and weight', label: 'Usual box, height', type: 'length', start: '4', words: 'size parcel' },

  { key: 'groupOrders', group: 'Orders and packing', more: true, sub: 'List of orders', label: 'Group matching orders', help: 'Orders with exactly the same things stand together in the list.', type: 'switch', start: '1' },
  { key: 'orderView', group: 'Orders and packing', sub: 'List of orders', label: 'List of orders', type: 'choice', start: '', words: 'expanded simple medium most compact view rows photos pictures', options: [['', 'Simple, one line each'], ['full', 'Medium, with details'], ['most', 'Most, with a picture of every part']] },
  { key: 'orderSort', group: 'Orders and packing', sub: 'List of orders', label: 'Sort orders by', type: 'choice', start: 'placed-down', words: 'order list', options: () => SORTS.flatMap(([k, , , , a, b]) => [[k, a], [`${k}-down`, b]]) },
  { key: 'packShows', group: 'Orders and packing', more: true, sub: 'While packing', label: 'While packing, this screen shows', type: 'choice', start: '', words: 'board monitor dual two', options: [['', 'The group on the table'], ['board', 'The board']], after: () => packAgain() },
  { key: 'packOrder', group: 'Orders and packing', sub: 'While packing', label: 'Pack in this order', help: 'Counts from the next time you press Start packing.', type: 'choice', start: '', words: 'sort route walk shelf', options: [['', 'By shelf, so you walk less'], ['big', 'Biggest groups first'], ['due', 'Ship by, soonest first'], ['old', 'Oldest orders first'], ['paid', 'Paid shipping first'], ['sku', 'By SKU']] },
  { key: 'autoNext', group: 'Orders and packing', sub: 'While packing', label: 'Go to the next one after the label', help: 'Once its labels are printed, a group counts as packed and the next one comes up by itself.', type: 'switch', start: '0', words: 'auto next automatic print skip' },
  { key: 'bigScreen', group: 'Orders and packing', more: true, sub: 'While packing', label: 'Open the other monitors when packing starts', type: 'switch', start: '0', words: 'big screen dual two monitors second' },
  // What stands on the Pack page. The page draws itself again right away, also beside its panel.
  { key: 'packLook', group: 'Orders and packing', sub: 'The Pack page', label: 'Layout of the Pack page', type: 'choice', start: '', words: 'look template layout big photo checklist slip steps', options: LOOKS_.map(l => [l[0], l[1]]), after: () => packAgain() },
  { key: 'packSize', group: 'Orders and packing', more: true, sub: 'The Pack page', label: 'Size', type: 'range', min: .8, max: 1.5, step: .05, start: '1', words: 'bigger smaller zoom', after: v => { const e = $('.packbox'); if (e) e.style.zoom = v; } },
  { key: 'packList', group: 'Orders and packing', more: true, sub: 'The Pack page', label: 'The list', type: 'choice', start: '', options: [['', 'On the right'], ['left', 'On the left'], ['none', 'Hidden']], after: () => packAgain() },
  { key: 'packSort', group: 'Orders and packing', more: true, sub: 'The Pack page', label: 'Sort the list', type: 'choice', start: '', words: 'printed sections', options: [['', 'By printed or not'], ['one', 'One list']], after: () => packAgain() },
  ...[['packFar', 'How far you are', 'progress bar speed time left'], ['packPics', 'Pictures', 'photos'], ['packWho', 'Who it’s for', 'buyers names orders'], ['packSay', 'What you can say now', 'hints commands voice words strip'], ['packWords', 'What to say, on the buttons', 'hints commands'], ['packVoice', 'The voice, and what it heard', 'microphone typing']]
    .map(([key, label, words]) => ({ key, group: 'Orders and packing', more: true, sub: 'The Pack page', label, type: 'switch', start: '1', words, after: () => packAgain() })),

  { key: 'words', group: 'Voice', block: 'How much it says', label: 'How much it says', type: 'choice', start: '3', options: () => WORDS.map(([k, t]) => [k, t]), words: 'talk less more quiet short simple detailed read out places part numbers' },
  { key: 'sayParts', group: 'Voice', more: true, label: 'How it calls a part', help: 'A short number is the end of the SKU, like “12 41” for WP-BELT-341241.', type: 'choice', start: '', options: [['', 'By name'], ['nick', 'By its short number']], words: 'sku short number name nickname' },
  { key: 'autoVoice', group: 'Voice', label: 'Turn the voice and microphone on when packing starts', type: 'switch', start: '1' },
  { key: 'sounds', group: 'Listening', more: true, label: 'Short tone when a command is understood', type: 'switch', start: '1', words: 'beep sound' },
  // Which voice is picked in voices.js.
  { key: 'speed', group: 'Voice', block: 'Speakers', label: 'Speed', type: 'range', min: .8, max: 1.5, step: .05, start: '1.05', when: voiceReady },
  // Which microphone and which speakers are picked in sound.js.
  { key: 'micLock', group: 'Listening', block: 'Microphone', label: 'Lock this microphone', help: 'Only this one is ever used. When it is unplugged, OpenShip waits until it is back.', type: 'switch', start: '0', after: v => lockMic(v) },
  { key: 'boost', group: 'Listening', more: true, label: 'Microphone boost', help: 'Brings a quiet microphone up. Automatic follows how loud you talk.', type: 'choice', start: 'auto', options: [['auto', 'Automatic'], ['0', 'None'], ['6', 'A little'], ['12', 'More'], ['20', 'A lot'], ['28', 'As much as possible']] },
  { key: 'volume', group: 'Voice', block: 'Speakers', label: 'Volume', type: 'range', min: .1, max: 2, step: .05, start: '1' },

  { key: 'photos', group: 'Products', sub: 'Pictures', label: 'Find product photos on the web', help: 'Looks up the part number. You can always put in your own photo.', type: 'switch', start: '1', words: 'pictures images' },
  { key: 'showImages', group: 'Products', sub: 'Pictures', label: 'Pictures in lists', type: 'switch', start: '1', words: 'photos images' },
  { key: 'partShow', group: 'Products', block: true, label: 'Part numbers', type: 'text', start: '', words: 'last four three first short sku' },
  { key: 'itemSort', group: 'Products', more: true, label: 'Sort products by', type: 'choice', start: '', words: 'list order', options: () => ITEMSORTS() },
  { key: 'lowAt', group: 'Products', sub: 'Stock', label: 'Running low at', help: 'A part shows up as running low when this many or fewer are left.', type: 'number', min: 0, max: 9999, start: '2', words: 'stock count warning' },
  { key: 'mailShop', group: 'Emails', label: 'Your shop’s name', help: 'How emails sign off. Empty means the name you ship from.', type: 'text', start: '', words: 'signature name' },
  { key: 'videoMail', group: 'Emails', label: 'Send the video with the shipping mail', help: 'Adds the line “How to install it” with the video that you picked on the part’s page, under Products. Parts without a picked one go without it.', type: 'switch', start: '0', words: 'youtube install how to' },
  { key: 'videos', group: 'Products', block: true, label: 'Find install videos by itself', help: 'At most 40 searches a day. Google gives 100 for free.', type: 'switch', start: '1', words: 'youtube install' },
  { key: 'scanBeep', group: 'Products', more: true, label: 'Beep when something is scanned', help: 'High for a part it knows, low for one it doesn’t.', type: 'switch', start: '1', words: 'scanner sound delivery count bar code' },
  { key: 'coverDays', group: 'Products', more: true, label: 'Order enough parts for', help: 'The page To order under Products works out how many of each part you need for this long.', unit: 'days', type: 'number', min: 7, max: 365, start: '30', words: 'reorder restock buy report', after: () => { if (['reports', 'reorder'].includes(S.view)) draw(); } },
  { key: 'printer', group: 'Products', sub: 'Product labels', label: 'Product label printer', type: 'choice', start: '', options: () => heardOf(S.printers, 'The usual printer') },
  { key: 'size', group: 'Products', sub: 'Product labels', label: 'Product label size', type: 'choice', start: 'small', options: [['small', 'Label printer, 2¼ × 1¼ in'], ['sheet', 'Sheet of 30, 2⅝ × 1 in']] },

  { key: 'syncMinutes', group: 'Stores', more: true, label: 'Look for new orders every', unit: 'minutes', type: 'number', min: 2, max: 1440, start: '10', words: 'sync' },
  { key: 'stockKeep', group: 'Stores', label: 'Keep back from the stores', help: 'So the last ones of a part are never sold twice.', type: 'number', min: 0, max: 999, unit: 'of each part', start: '0', words: 'stock counts quantity buffer oversell' },
  { key: 'tell', group: 'Stores', label: 'Give stores the tracking number', help: 'As soon as a label is bought.', type: 'switch', start: '1' },
  ...['ebay', 'amazon', 'walmart', 'shopify', 'wix', 'godaddy', 'woo', 'squarespace', 'bigcommerce', 'magento', 'site', 'etsy', 'file'].map((k, n) => ({ key: `fee_${k}`, group: 'Stores', block: 'Fees', label: k === 'file' ? 'Fees on orders from a file' : `Fees at ${STORE[k]}`, help: n ? '' : 'The part of each sale that the store and card company keep, as you know it from your statements. Only Reports use it.', type: 'percent', start: '', when: () => sells(k), words: 'percent fee charge commission reports' })),
  ...['ebay', 'amazon', 'walmart', 'shopify', 'wix', 'godaddy', 'woo', 'squarespace', 'bigcommerce', 'magento', 'site', 'etsy', 'file'].map((k, n) => ({ key: `each_${k}`, group: 'Stores', block: 'Fees', label: k === 'file' ? 'Fixed fee on orders from a file' : `Fixed fee at ${STORE[k]}`, help: n ? '' : 'An amount for each order, on top of the part above. For example 0.30.', type: 'money', start: '', when: () => sells(k), words: 'fee charge fixed order reports cents' })),
  { key: 'keepDays', group: 'Stores', more: true, label: 'Remove buyers’ addresses after', note: 'Counted from the day an order ships.', unit: 'days', type: 'number', min: 1, max: 3650, start: '30', words: 'privacy delete' },

  { key: 'devicesTab', group: 'Devices', block: 'Devices in the side bar', label: 'Show Devices in the side bar', help: 'A page of its own for your phone, printers, scale and monitors.', type: 'switch', start: '0', words: 'tab page menu', after: () => draw() },
  { key: 'phoneFind', group: 'Devices', more: true, sub: 'What phones may do', label: 'Find this PC by themselves', help: 'Nobody gets in without your yes here. With this off, only the code works.', type: 'switch', start: '1', words: 'connect link discover search wifi' },
  { key: 'phoneStay', group: 'Devices', more: true, sub: 'What phones may do', label: 'Stay connected after a restart', help: 'The link comes back by itself when OpenShip starts.', type: 'switch', start: '1', words: 'web app android tablet wifi' },
  { key: 'phoneAddresses', group: 'Devices', sub: 'What phones may do', label: 'See buyers’ streets and phone numbers', more: true, note: 'The link inside your own network isn’t encrypted. With this on, someone else on the same Wi-Fi could read them.', type: 'switch', start: '0', words: 'privacy address web app android' },

  { key: 'phonePays', group: 'Devices', sub: 'What phones may do', label: 'Pay for labels by voice', more: true, note: 'What you say into the phone can do everything except buy postage. With this on, “pay for the labels” works there too, for anyone who has the link.', type: 'switch', start: '0', words: 'microphone android buy' },

  { key: 'startPage', group: 'Look', sub: 'Start', label: 'Page to start on', type: 'choice', start: 'home', options: [['home', 'Home'], ['orders', 'Orders'], ['pack', 'Pack'], ['shipments', 'Shipments'], ['items', 'Products'], ['reports', 'Reports']] },
  { key: 'clock', group: 'Look', sub: 'Units', label: 'Clock', type: 'choice', start: '', words: 'time hours', options: [['', `Same as the ${HERE}`], ['12', '3:15 PM'], ['24', '15:15']] },
  { key: 'motion', group: 'Look', more: true, label: 'Move things softly', help: 'Pages, windows and drop-downs slide and fade. Off is a little lighter for a slow computer.', type: 'switch', start: '1', words: 'animation animate motion ease smooth', after: () => draw() },
  { key: 'weightUnit', group: 'Look', sub: 'Units', label: 'Weights in', type: 'choice', start: 'oz', words: 'units grams', options: [['oz', 'Pounds and ounces'], ['g', 'Grams']], after: () => draw() },
  { key: 'sizeUnit', group: 'Look', sub: 'Units', label: 'Sizes in', type: 'choice', start: 'in', words: 'units centimeters', options: [['in', 'Inches'], ['cm', 'Centimeters']], after: () => draw() },

  { key: 'auto', group: 'Updates and data', label: 'Update by itself from GitHub', type: 'switch', start: '1' },
  { key: 'keepBackups', group: 'Updates and data', more: true, label: 'Backups to keep', help: 'One is made every day and before each update.', type: 'number', min: 3, max: 365, start: '30' },

  // Switching it changes the whole shop on the screen, so the PC does more than write it down.
  { key: 'mockup', group: 'Advanced', label: 'Mockup mode', help: 'Shows a made-up shop to try things with. Your own orders and products stay as they are, and come back when you turn it off.', type: 'switch', start: '0', words: 'sample practice demo test fake orders', keep: v => A.mockup(v) },
];
// What the list of products can start sorted by. The names are the ones that products.js sorts by.
const ITEMSORTS = () => [['', 'Newest first'], ...Object.entries(PART_SORTS).filter(([k]) => k !== 'new').flatMap(([k, t]) => { const T = t[0].toUpperCase() + t.slice(1), n = k in VALUE; return [[k, `${T}, ${n ? 'lowest first' : 'A to Z'}`], [`${k}-down`, `${T}, ${n ? 'highest first' : 'Z to A'}`]]; })];
const setBy = new Map(SETTINGS.map(e => [e.key, e]));
// What is picked, or what counts until something is.
const pref = key => S.settings[key] ?? setBy.get(key)?.start ?? '';
const choices = e => typeof e.options === 'function' ? e.options() : e.options;
const usable = e => !e.when || e.when();

const addressBox = (k, label) => `<label for="fr-${k}">${label}</label><input id="fr-${k}" data-from="${k}" value="${esc(k === 'email' ? S.settings.email : from()[k])}" autocomplete="off">`;
// How much is read out, with what it then sounds like. pack.rs makes the sentences.
const WORDS = [['1', 'Least', 'Four boxes, each with one door shelf bin.'], ['2', 'Short', 'Four boxes, each with one door shelf bin. Aisle 1, bin A-01.'], ['3', 'Normal', 'Group 2. Four orders, all the same. In each box, one door shelf bin. It’s all in Aisle 1, bin A-01.'],
  ['4', 'Long', 'Group 2 of 6. Four orders, all the same. In each box, one door shelf bin. The part number is W P W, one zero three two, one three zero four. It’s all in Aisle 1, bin A-01. Each box weighs 1 pound and 2 ounces.'], ['5', 'All of it', 'All of that, and “Eleven orders left, counting this one.”']];
const WORDNOTE = { 1: 'When it doesn’t understand something, it stays quiet. New orders only show on the screen.', 2: 'When it doesn’t understand something, it stays quiet.' };
const wordsPanel = () => { const v = WORDS.find(w => w[0] === pref('words')) || WORDS[2]; return `<h3>How much it says</h3><div class="steps5" role="group" aria-label="How much it says">${WORDS.map(([k, t]) => `<button data-words="${k}" aria-pressed="${k === v[0]}">${t}</button>`).join('')}</div><p class="heard5">${v[2]}</p>${WORDNOTE[v[0]] ? `<p class="dim sm" style="margin-top:6px">${WORDNOTE[v[0]]}</p>` : ''}`; };
const BLOCKS = [
  { group: 'Shipping', title: 'Rules', words: 'automation automatic if then tag hold', html: () => { const n = ruleList().filter(r => !r.off).length; return `<div class="split"><div>${headed('Rules', 'They tag, hold or cover orders by themselves as they come in.')}${n ? `<p class="dim">${many(n, 'rule')} at work on every new order.</p>` : ''}</div><button class="btn" data-rules>Open</button></div>`; } },
  { group: 'Shipping', title: 'Where you ship from', top: true, words: 'address name street city state zip phone email sender return several more second warehouse location', html: () => doorPanel() },
  { group: 'Voice', title: 'Voice files', top: true, at: 0, words: 'download microphone speakers speed', when: () => !voiceReady(), html: () => S.voices ? '<div class="split"><p class="dim">Get the voice files on the Pack page to pick a voice, microphone and speakers.</p><button class="btn" data-view="pack">Open Pack</button></div>' : '<p class="dim">Looking for the voice files…</p>' },
  { group: 'Voice', title: 'How much it says', top: true, at: 2, words: 'talk less more quiet short simple detailed maximum minimum read out places part numbers', html: () => wordsPanel() },
  { group: 'Listening', title: 'What you can say', top: true, at: 2, words: 'commands words guide help terms list', html: () => `<div class="split">${headed('What you can say', 'Every command and question, and what each one does.')}<button class="btn" data-guide>Open</button></div>` },
  { group: 'Products', title: 'Part numbers', top: true, at: 6, words: 'part number last four three first short own digits big sku', html: () => headed('Part numbers', `How they stand where they are big: on Home, in the list of orders, while packing and on other monitors. ${PARTWHY}`) + partPanel('st') },
  { group: 'Stores', title: 'Fees', more: true, words: 'cost percent commission card reports money ebay amazon', when: () => feeStores().length, html: () => feePanel() },
  { group: 'Emails', title: 'Emails to buyers', top: true, words: 'mail gmail smtp shipped delivered arrived notify customer message tracking page return', html: () => mailPanel() },
  { group: 'Look', title: 'Colors', top: true, words: 'color scheme dark light theme highlight', html: () => colorPanel() },
  { group: 'Look', title: 'Side bar', words: 'menu tabs pages order hide move sort home navigation', when: () => !SMALL.matches && !limited(), html: () => `<div class="split">${headed('Side bar', 'Put the pages in your own order, and hide the ones you never use.')}<button class="btn" data-barset>Change this side bar</button></div>` },
  { group: 'Orders and packing', title: 'Columns', words: 'fields list table heading width show hide order', when: () => !SMALL.matches, html: () => `<div class="split">${headed('Columns', 'Which columns the list of orders has, and in what order.')}<button class="btn" data-columns>Choose columns</button></div>` },
  { group: 'Look', title: 'Sizes', more: true, words: 'width resize drag side bar panel wider narrower reset', when: () => !SMALL.matches, html: () => `<div class="split">${headed('Sizes', 'Drag the gap beside the side bar or between two panels. Press it twice to put it back.')}<button class="btn" data-evensizes${Object.keys(sizesNow()).length ? '' : ' disabled'}>Put them all back</button></div>` },
  { group: 'Advanced', title: 'Helper', words: 'ai grok chatgpt gemini local model ollama key', html: () => { const h = S.helper; return headed('Helper', `The app understands commands and plain questions by itself. Grok, ChatGPT, Gemini${ALONE ? '' : ' or a small model on this computer'} can help with the rest. Commands never wait for it.`) + (h ? `<div class="setrow"><div><label for="model">${HELPERS[h.kind]}</label>${tip('Small, quick models are best here.')}</div><select id="model">${[...new Set([h.model, ...h.models])].map(m => `<option${m === h.model ? ' selected' : ''}>${esc(m)}</option>`).join('')}</select></div><div class="acts"><button class="btn" data-unhelper>Remove</button></div>` : '<div class="acts" style="margin-top:8px"><button class="btn" data-sethelper>Set up a helper</button></div>'); } },
  { group: 'Advanced', title: 'Other programs', fold: 'Zapier, Make, your own', words: 'api webhook zapier make key connect integration json', when: () => !S.far && !ALONE, html: () => programPanel() },
  { group: 'Updates and data', title: 'Version', top: true, words: 'update new release', html: () => `<div class="split"><p>This is version ${esc(S.version)}. <span class="dim">${esc(S.checked)}</span>${/releases page/.test(S.checked) ? ' <button class="link" data-page="releases">Open the page</button>' : ''}</p>${S.update ? `<button class="btn go" data-install>Restart to version ${esc(S.update)}</button>` : `<button class="btn" data-check${S.checking ? ' disabled' : ''}>Check now</button>`}</div>` },
  { group: 'Updates and data', title: 'Your data', words: 'export spreadsheet restore backup trash', html: () => `${headed('Your data', `Everything is kept on this ${HERE}.`)}<div class="acts" style="margin-top:8px"><button class="btn" data-export>Export products</button><button class="btn" data-backups>Restore a backup</button><button class="btn" data-bin>Trash (${S.trash.length})</button></div>` },
];

const control = e => {
  const id = e.id || `set-${e.key}`, v = pref(e.key), at = `id="${id}" data-set="${e.key}"`, unit = t => `<span class="unit">${t}</span>`;
  if (e.type === 'switch') return `<input type="checkbox" ${at}${v === '1' ? ' checked' : ''}>`;
  if (e.type === 'choice') return `<select ${at}>${choices(e).map(([k, t]) => `<option value="${esc(k)}"${k === v ? ' selected' : ''}>${esc(t)}</option>`).join('')}</select>`;
  if (e.type === 'range') return `<input type="range" ${at} min="${e.min}" max="${e.max}" step="${e.step}" value="${esc(v)}">`;
  if (e.type === 'money') return `${unit('$')}<input class="short" ${at} inputmode="decimal" placeholder="${e.none || '0.00'}" value="${+v ? (v / 100).toFixed(2) : ''}" autocomplete="off">`;
  if (e.type === 'percent') return `<input class="short" ${at} inputmode="decimal" placeholder="Not set" value="${esc(v)}" autocomplete="off">${unit('%')}`;
  if (e.type === 'length') return `<input class="short" ${at} inputmode="decimal" value="${esc(sizeBox(v))}" autocomplete="off">${unit(inCm() ? 'cm' : 'in')}`;
  if (e.type === 'number') return `<input class="short" ${at} inputmode="numeric" value="${esc(v)}" autocomplete="off">${e.unit ? unit(e.unit) : ''}`;
  return `<input ${at} value="${esc(v)}" autocomplete="off">`;
};
const settingRow = e => `<div class="setrow ${e.type}"><div><div class="headed"><label for="${e.id || `set-${e.key}`}">${e.label}</label>${e.help ? tip(e.help) : ''}</div>${e.note ? `<small>${e.note}</small>` : ''}</div><div class="ctl">${control(e)}</div></div>`;
const changed = g => SETTINGS.filter(e => e.group === g && pref(e.key) !== e.start);
S.sq = '';
const setHits = g => {
  const words = S.sq.toLowerCase().split(/\s+/).filter(Boolean), hit = e => usable(e) && words.every(w => [g, e.sub, e.label, e.title, e.help, e.note, e.words].join(' ').toLowerCase().includes(w));
  return { rows: SETTINGS.filter(e => e.group === g && !e.block && hit(e)), blocks: BLOCKS.filter(b => b.group === g && hit(b)) };
};
const setList = l => l.length ? `<div class="setrows">${l.map(settingRow).join('')}</div>` : '';
// The rows under their small headings, in the order in which those first come up.
const bySub = rows => {
  const subs = [...new Set(rows.map(e => e.sub).filter(Boolean))];
  return setList(rows.filter(e => !e.sub)) + subs.map(k => `<h3 class="sub">${k}</h3>${setList(rows.filter(e => e.sub === k))}`).join('');
};
// What is under “Advanced” on each page, in a few words.
const DEEP = { Shipping: 'cover, signatures, limits, usual box', 'Orders and packing': 'the Pack page, blocked buyers, address book', Voice: 'names or short numbers', Listening: `${ALONE ? '' : 'boost, '}tones, words to turn off`, Stores: 'fees, how often it looks, old addresses', Products: 'install videos, sorting, how much to order', Look: 'movement and sizes', Devices: 'what phones may do, the side bar', 'Updates and data': 'how many backups to keep' };
// While something is searched for, everything that was found is in sight.
const folded = (id, t, note, html, open) => S.sq.trim() ? `<h3 class="sub">${t}</h3>${html}` : fold(id, t, note, html, open);
// One line for each store: its part of a sale, and what it takes for every order.
const feeStores = () => SETTINGS.filter(e => e.key.startsWith('fee_') && usable(e));
const feePanel = () => `${headed('Fees, for the reports', 'What the store and the card company keep of each sale, as your statements show it. Only Reports use it.')}<div class="fees"><span></span><span class="dim sm">Part of the sale</span><span class="dim sm">For each order</span>${feeStores().map(e => { const each = setBy.get(e.key.replace('fee_', 'each_')), name = STORE[e.key.slice(4)] || 'Orders from a file'; return `<b>${name}</b><span class="ctl" title="${esc(e.label)}">${control(e)}</span><span class="ctl" title="${esc(each.label)}">${control(each)}</span>`; }).join('')}</div>`;
const panelOf = g => {
  const { rows, blocks } = setHits(g), part = b => `<div class="setblock">${b.html()}</div>`, inOrder = blocks.toSorted((a, b) => (a.at || 5) - (b.at || 5)), first = rows.filter(e => !e.more), rest = rows.filter(e => e.more), deep = inOrder.filter(b => b.more), low = inOrder.filter(b => !b.top && !b.more);
  if (!rows.length && !blocks.length) return '';
  const adv = rest.length || deep.length ? `${bySub(rest)}${deep.map(part).join('')}` : '', all = first.length + blocks.length - deep.length;
  return `<section class="panel" id="part-${GROUPS.indexOf(g)}"><div class="split"><h2>${g}</h2>${!S.sq && SETTINGS.some(e => e.group === g) ? `<button class="link dim sm" data-firsts="${g}"${changed(g).length ? '' : ' hidden'}>Put back the first settings</button>` : ''}</div>${inOrder.filter(b => b.top && !b.more).map(part).join('')}${setList(first)}${low.map(b => b.fold && all > 1 ? folded(`${g}/${b.title}`, b.title, b.fold, part(b), !!b.open) : part(b)).join('')}${adv && all ? folded(`${g}/Advanced`, 'Advanced', S.far ? many(rest.length + deep.length, 'setting') : DEEP[g] || '', `<div class="deep">${adv}</div>`) : adv}</section>`;
};
// One page at a time, and while something is searched for, whatever fits from all of them. A phone starts with the list of pages.
S.part = 0;
const hasPart = g => { const h = setHits(g); return h.rows.length || h.blocks.length; };
// A linked phone has only a few of them.
const partNow = () => SMALL.matches && S.part < 0 ? -1 : hasPart(GROUPS[S.part]) ? S.part : GROUPS.findIndex(hasPart);
const pageList = () => PAGES.map(([t, l]) => { const on = l.filter(([g]) => hasPart(g)); return on.length ? `<section class="panel"><h2>${t}</h2><div class="rows setpages">${on.map(([g, i, what]) => `<button data-part="${GROUPS.indexOf(g)}"><span class="at">${icon(i)}<span>${g}<small>${what}</small></span></span>${icon('right')}</button>`).join('')}</div></section>` : ''; }).join('');
const settingsList = () => S.sq.trim() ? GROUPS.map(panelOf).join('') || `<div class="panel empty">Nothing matches “${esc(S.sq)}”.</div>` : partNow() < 0 ? pageList() : panelOf(GROUPS[partNow()]);
const settingsNav = () => SMALL.matches ? '' : PAGES.map(([t, l]) => { const on = l.filter(([g]) => hasPart(g)); return on.length ? `<h4>${t}</h4>${on.map(([g]) => { const n = GROUPS.indexOf(g); return `<button data-part="${n}"${!S.sq.trim() && n === partNow() ? ' aria-current="true"' : ''}>${g}</button>`; }).join('')}` : ''; }).join('');
V.set = () => `<div class="page" id="setpage"><div class="head"><h1>Settings</h1><span class="grow"></span>${SMALL.matches && S.part >= 0 && !S.sq ? '' : `<input id="sq" type="search" placeholder="Search settings" aria-label="Search settings" value="${esc(S.sq)}" autocomplete="off" spellcheck="false">`}</div><div class="setp">${SMALL.matches ? '' : `<aside><div id="setnav">${settingsNav()}</div></aside>`}<div id="setlist">${settingsList()}</div></div></div>`;
// Opens the drop-downs that something is in.
const unfoldTo = e => { for (let f = e.closest('.fold:not(.open)'); f; f = f.parentElement.closest('.fold:not(.open)')) f.querySelector('.foldh').click(); };
/** Opens one page of Settings, and there one setting or block when it is named. */
const openSet = (group, at = '') => { S.dialog = null; S.sq = ''; A.view('set'); A.part(GROUPS.indexOf(group)); if (at && $(at)) { unfoldTo($(at)); $(at).scrollIntoView({ block: 'center' }); } };

// Keeps what was typed or picked, in the units that the database uses.
async function keepSetting(t, done) {
  const e = setBy.get(t.dataset.set);
  let v = e.type === 'switch' ? (t.checked ? '1' : '0') : t.value;
  if (e.type === 'number') {
    const n = parseInt(v);
    // Half typed. It is put right when the box is left.
    if (!done && !(n >= e.min && n <= e.max)) return;
    v = String(Number.isNaN(n) ? pref(e.key) : Math.max(e.min, Math.min(e.max, n)));
  } else if (e.type === 'money') v = String(Math.max(0, cents(v)));
  else if (e.type === 'percent') { const n = parseFloat(v.replace(',', '.')); v = n >= 0 && n < 100 ? String(round(n, 2)) : ''; if (done) t.value = v; }
  else if (e.type === 'length') { v = sizeTyped(v); if (!(v > 0)) { if (!done) return; v = e.start; } v = String(v); }
  if (done) { if (e.type === 'number') t.value = v; else if (e.type === 'length') t.value = sizeBox(v); else if (e.type === 'money') t.value = +v ? (v / 100).toFixed(2) : ''; }
  if (v === pref(e.key)) return;
  if (e.keep) return e.keep(v);
  await setting(e.key, v);
  const b = document.querySelector(`[data-firsts="${e.group}"]`);
  if (b) b.hidden = !changed(e.group).length;
  await e.after?.(v);
}
document.addEventListener('change', guard(async e => { if (e.target.dataset.set && !['checkbox', 'range'].includes(e.target.type) && e.target.tagName !== 'SELECT') await keepSetting(e.target, true); }));
const wordFor = (e, v) => e.key === 'partShow' && !v ? 'Whole number' : e.type === 'switch' ? (v === '1' ? 'On' : 'Off') : e.type === 'choice' ? choices(e).find(([k]) => k === v)?.[1] || v || 'The usual one' : e.type === 'percent' ? (v ? `${v}%` : 'Not set') : e.type === 'money' ? (+v ? money(+v) : e.none) : e.type === 'length' ? `${sizeBox(v)} ${inCm() ? 'cm' : 'in'}` : v;
D.firsts = d => `<h2>Put back the first settings?</h2><p class="dim" style="margin-top:4px">These change under ${esc(d.group)}. ${d.group === 'Shipping' ? 'Your address stays.' : d.group === 'Look' ? 'Your colors stay.' : ''}</p><div class="rows">${changed(d.group).map(e => `<div><span>${e.label}</span><span class="num">${esc(wordFor(e, e.start))}</span></div>`).join('')}</div><div class="acts"><button class="btn go" data-dofirsts="${esc(d.group)}">Put them back</button><button class="btn" data-shut>Cancel</button></div>`;
Object.assign(A, {
  async words(k) { const done = setting('words', k); draw(); await done; },
  part(n) { S.part = +n; S.sq = ''; draw(); $('#main').scrollTop = 0; const p = $('#setpage'); if (p) p.scrollTop = 0; },
  setpart: k => openSet(k),
  firsts(group) { S.dialog = { kind: 'firsts', group }; draw(); },
  async dofirsts(group) { for (const e of changed(group)) await (e.keep ? e.keep(e.start) : setting(e.key, e.start)); S.dialog = null; draw(); say('The first settings are back.'); },
});

// Colors

// A small picture of the app in two colors: words, a button and a chart.
const small = (two, mode) => `<span class="look" style="${inline(two, mode)}"><span class="pl"><span class="wd"><u></u><u></u><b></b></span><span class="ct"><i></i><i></i><i></i><i></i></span></span></span>`;
const lookTile = (c, id, name, sub = '') => `<button class="scheme" data-scheme="${id}" aria-pressed="${c.pair === id}">${small(pairOf(c, modeNow(c), id), modeNow(c))}<span class="cap">${esc(name)}${sub ? `<small>${esc(sub)}</small>` : ''}</span></button>`;
const layoutOf = c => c.layout === 'board' ? 'Board' : (LOOKS_.find(l => l[0] === c.layout) || LOOKS_[0])[1];
const pairTiles = (c, own) => `<div class="schemes">${lookTile(c, '', 'Goes with the layout', `Now ${layoutOf(c)}`)}${PAIRS.map(p => lookTile(c, p.id, p.name)).join('')}${own ? lookTile(c, 'own', 'Your own') : ''}</div>`;
const modeTabs = c => `<div class="tabs">${[['', `Match the ${HERE}`], ['light', 'Light'], ['dark', 'Dark']].map(([k, t]) => `<button data-look="${k}" aria-pressed="${c.look === k}">${t}</button>`).join('')}</div>`;
const HUES = 24;
const hueBar = mode => Array.from({ length: HUES }, (_, i) => { const x = ofHue(i * 360 / HUES, mode); return `${x} ${i * 100 / HUES}% ${(i + 1) * 100 / HUES}%`; }).join(',');
const ownRow = (c, mode, n) => { const k = `${mode} ${n}`, v = c.mine[mode][n]; return `<div class="ownc"><label for="hue-${mode}${n}">${n ? 'Second' : 'First'}</label><input type="range" class="hue" id="hue-${mode}${n}" data-hue="${k}" min="0" max="359" value="${hueOf(v)}" style="--hues:${hueBar(mode)};--now:${v}"><input data-hexof="${k}" aria-label="The color as a code" value="${v}" maxlength="7" spellcheck="false" autocomplete="off"></div>`; };
const colorPanel = () => { const c = colors(); return `<div class="split wrap">${headed('Colors', 'The first color is for buttons and what’s done. The second is for what waits for you.')}${modeTabs(c)}</div>${pairTiles(c, true)}
  ${c.pair === 'own' ? `<div class="owns">${[['light', 'Light mode'], ['dark', 'Dark mode']].map(([m, t]) => `<div><h4 class="mode">${t}</h4>${ownRow(c, m, 0)}${ownRow(c, m, 1)}</div>`).join('')}</div>` : ''}`; };
// Kept with the other settings, so that backups hold it, and close at hand for the big screen and for the next start.
async function keepColors(c) { localStorage.colors = JSON.stringify(c); paint(); await setting('colors', localStorage.colors); }
// One's own color shows while it is being moved, and is kept a moment after that.
let keepSoon = 0;
const myColor = (k, v) => {
  const [mode, n] = k.split(' '), c = colors(); c.mine[mode][n] = v; c.pair = 'own';
  localStorage.colors = JSON.stringify(c); paint();
  const t = document.querySelector('[data-scheme="own"] .look'), code = document.querySelector(`[data-hexof="${k}"]`), hue = $(`#hue-${mode}${n}`);
  if (t) t.outerHTML = small(pairOf(c, modeNow(c)), modeNow(c));
  if (code !== document.activeElement) code.value = v;
  if (hue !== document.activeElement) hue.value = hueOf(v);
  hue.style.setProperty('--now', v);
  clearTimeout(keepSoon); keepSoon = setTimeout(() => keepColors(c), 400);
};
document.addEventListener('change', e => { const [m, n] = (e.target.dataset.hexof || '').split(' '); if (m) e.target.value = colors().mine[m][n]; });
Object.assign(A, {
  async look(k) { await keepColors({ ...colors(), look: k }); draw(); },
  async scheme(id) { await keepColors({ ...colors(), pair: id }); draw(); },
});

