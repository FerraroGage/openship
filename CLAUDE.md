# OpenShip

Desktop app for packing and shipping orders from several stores, with a hands-free voice mode. Windows
only for now; it still builds on Linux, which is handy for testing. Tauri 2: Rust in `src-tauri`, plain HTML, CSS and JavaScript in `ui`. No framework and
no build step for the screens.

## What matters most

1. **Speed.** Commands run on this computer with no AI in between. An AI helper gets only what the plain
   rules don't understand, and nothing ever waits for it.
2. **No wrong move.** A command counts only when it is everything that was said. Buying needs its own
   words, right after a price was read out. Neither the quick word spotter, the helper nor a phone can buy, whatever limits are set.
3. **Small.** Half a GB of memory and 10% of a processor with two slow cores, with the voice on. `scripts/weight.py` measures it, `scripts/speed.py` how fast every page opens with 10,000 orders, and `scripts/smooth.py` how long the picture stands still after each press.
4. **Easy to understand.** Short, plain words. No gradients, no glass, no emoji icons, no invented numbers.

No keys, no real orders and no real addresses go into this repository. The signing key of the Android app stays outside it.

## Where things are

| File | What it does |
|---|---|
| `src-tauri/src/words.rs`, `ui/lexicon.js` | What counts as a command. New wording goes in `COMMANDS` and `ui/guide.js`. `OFF` holds the phrases that were switched off, from the setting `wordsOff`; nobody can add any. `wakes` is for an "unpause" that was written down as "and pause" |
| `src-tauri/src/change.rs`, `preview/change.js` | Another weight or box by voice, and looking things up. Fixed phrases go in `FIXED` and `ui/guide.js`, and `scripts/phrases.json` has sentences that both files are tried with (`node scripts/phrases.mjs` for the preview's). A weight or box goes through `Do::Weigh`, `Do::Rebox` and `Do::PutBack`, and drops the price. `Ask::Price` only looks: `look` and `turn` in pack.rs see to it that nothing is bought for it, or for an old weight |
| `src-tauri/src/pack.rs` | The packing list: groups, what is read out, what each command does. No I/O, so easy to test |
| `src-tauri/src/voice.rs` | Voice files, listening, writing down speech, reading aloud |
| `src-tauri/src/sound.rs` | Microphones and speakers: which there are, which one counts (`choose`), the lock, stepping in, bringing quiet ones up (`Boost`), and finding the best one (`judge`) |
| `src-tauri/src/bench.rs` | “Try it out”, level bars, the finder's command, the test sentence and the test page. While it is on, nothing that is heard reaches an order |
| `src-tauri/src/voices.rs` | Every kind of voice, evening out how loud they are, sentences kept on disk, which sentences may go online, and who steps in |
| `src-tauri/src/online.rs` | Fish Audio, ElevenLabs and Cartesia. `speak` always fails with words for a person, and asks a second time only where that can't cost twice (`Again`). `check` is the test on the voices page. Its tests have a pretend Fish Audio of their own |
| `src-tauri/src/aloud.rs`, `sounds.bz2` | How numbers, part numbers and places are said, and what each word sounds like (from Misaki, Apache 2.0) |
| `src-tauri/src/station.rs` | Joins the list to voice, postage, helper and phone |
| `src-tauri/src/orders.rs` | Orders in the database. `key()` decides which orders are "the same" |
| `src-tauri/src/boxes.rs`, `ui/boxes.js` | Orders that share a box (`joined`), boxes split off from an order (`piece_of`), tags, saved filters, the pick list. `Db::orders` shows orders that share a box as one; `untold` gives each to its own store |
| `src-tauri/src/extras.rs`, `ui/labels.js` | Cover, signatures, return labels, cancelling a label, saved boxes, the price of a box, the USPS form. A return label is written down before it is asked for, like any other |
| `src-tauri/src/logins.rs`, `docs/signed-in.html`, `docs/logins.md` | Logging in in the browser: a port on 127.0.0.1 that takes one answer with the right word, for five minutes. The page passes answers on for stores that insist on https (`scripts/signed.mjs` checks it). WordPress needs no keys, eBay and Etsy use the seller's own app. The file says which store can do what. Never put a secret in the code: `ebay()` only works with a server that adds it |
| `src-tauri/src/etsy.rs` | Etsy: signing in with the seller's own app (logins.rs, or a pasted address), orders, counts, tracking. Each pass for signing in works once, so the newest is always kept. Sold out listings are switched off, and `etsy-off` in the password store says which ones came from here |
| `src-tauri/src/crew.rs`, `ui/crew.js` | People who share the app. `stops` stands before every command of the windows (`gate` in main.rs): with nobody in the list it lets all through, and otherwise only what is in its lists. A new command is closed to packers unless it is put in one. `packed` in orders.rs writes down who it was |
| `src-tauri/src/origins.rs`, `ui/origins.js` | More than one address to ship from. The main one is still in the settings `from` and `email`, the others in `froms`. `orders.ship_from` holds the id of one, and `Places::of` finds what counts for an order |
| `src-tauri/src/books.rs`, `ui/books.js` | Sales as a file of journal entries for QuickBooks Online. The table `books` holds what went into which file, so nothing goes twice and refunds are put right |
| `src-tauri/src/scale.rs`, `ui/scale.js` | A USB scale, read only while a box for the weight is on the screen. In a debug build `OPENSHIP_SCALE` names a file with the bytes of one |
| `src-tauri/src/pickup.rs`, `ui/pickup.js` | Asks USPS through Shippo to come for the boxes |
| `src-tauri/src/customs.rs`, `ui/customs.js` | The customs form for boxes that go abroad. `needs` says which ones, `goods` remembers each part, and `form_of` gives a form only when a person has signed it for the order as it is now. Labels for abroad are bought as PDF_4x6, because PNG would lose pages, and `hand_over` saves and opens them |
| `src-tauri/src/since.rs`, `ui/morph.js` | Only what changed. A screen asks for the orders since the number it knows (`getOrders`), and a page that is drawn again keeps every part that stays the same |
| `src-tauri/src/shelf.rs`, `ui/shelf.js` | Deliveries, counting, orders at suppliers, and kits. A kit's count is worked out in `fill_kits` each time and is never its own. `shelve` takes a line's parts off the shelf or puts them back |
| `ui/eye.js`, `eye.css` | The scanner that fills a phone's screen, with its four modes. The picture comes from the Android app (`Eye.java`, behind a see-through page), from the browser's camera on encrypted pages, or from photos |
| `src-tauri/src/cartons.rs`, `ui/cartons.js` | Which box a group goes in before anything is weighed: `why` is kept, fits, big, usual or cheap. `others` has the boxes to ask prices for as well (`quote_by` in ship.rs asks, `lead` in carriers.rs picks one box for each kind of order, `Swap` is what is shown). `fixed` says when a person or a rule picked it. The table `boxed` has the other box that an order's label was bought for. A picked one waits in the table `cartons` until there is a weight, and then it is part of the parcel. `preview/backend.js` has a copy of the sum |
| `ui/looks.js`, `looks.css` | How the group on the table looks. Each look in `SEE` has to have the box, `#w` and the serial numbers |
| `ui/sizes.js`, `sizes.css` | Gaps that can be dragged. The widths are `--nav`, `--side`, `--tree` and `--split`, shared by every page (`--list` is the column beside a list, `--answer` and `--voice` are heights), so a new page with panels uses `.two` or `.two.tree2` and gets them by itself |
| `ui/motion.js` | How things come and go, and the drop-downs (`fold`). The page is drawn again all the time, so what moves goes through `soft`, which carries on after that |
| `src-tauri/src/alone.rs`, `android/core`, `ui/alone.js` | The shop on an Android phone without a PC: the same Rust code as a library behind 127.0.0.1, with stand-ins for Tauri in `android/core`. `ALONE` is true in the page |
| `src-tauri/src/moving.rs`, `ui/moving.js` | Moves a shop from the phone to a PC, locked with the secret after `#m=` in the PC's code |
| `src-tauri/src/shipstation.rs`, `switch.rs`, `ui/switch.js`, `switch.css` | Moving here from ShipStation. shipstation.rs reads, over its API (version 1, only GET) or from its files, and switch.rs takes over what was ticked. Every step is written down in the table `moves`, which is how the last move is taken back. Past shipments have the store `past` (with the real one in `via`) and the label state `moved`: nothing may be bought, printed, mailed or told for them. When their store brings the order itself, `belongs_to` makes the two one |
| `src-tauri/src/resends.rs`, `ui/resends.js` | Replacements. Each is an order of its own whose number in `ext` has R1 behind the store's own, and that keeps it from ever being told to a store. `FACTS()` in reports.js has them apart in `again`, so they only count as cost |
| `src-tauri/src/serials.rs`, `ui/serials.js` | Serial numbers: which parts need one, asking for them while packing, finding an order by one |
| `ui/bars.js` | Reads bar codes from a photo, for phones on the web app. On Android `Eye.java` does it live. `scripts/bars.py` makes test photos and `scripts/bars.mjs` checks them |
| `src-tauri/src/rules.rs`, `ui/rules.js` | Rules on new orders. `take_orders` runs them once for what came in. They have no way to buy, ship or cancel |
| `src-tauri/src/stock.rs`, `ui/stock.js` | How many the stores show as left, kept the same as the shelf. Off until someone has seen the list for a store and turned it on |
| `ui/link.js`, `scripts/keys.mjs` | Knows whose key was pasted, by its shape and by the words around it. The script checks it |
| `src-tauri/src/stores.rs`, `ebay.rs` | Shopify, Walmart, Amazon, and eBay |
| `src-tauri/src/sites.rs` | The shop's own website: Wix, GoDaddy, WooCommerce, Squarespace, and any site that speaks ShipStation's custom store. `made_with` tells them apart. GoDaddy is asked only for fields that its list of fields has. `docs/website.md` is for whoever builds a site |
| `src-tauri/src/front.rs`, `ui/front.js` | Parts up for sale on eBay, Shopify, Wix, WordPress and Squarespace. `go` puts one up or changes it, `keep` does it by itself where that is switched on (it never pays a fee), `turn` hides what is sold out. `plain` and `frontWords` have to make the same words. eBay's older calls end on June 30, 2027; its Listing API follows them |
| `src-tauri/src/news.rs`, `ui/news.js` | The seller's own emails to people who agreed. Every run is written down in `newsed` before it goes out, so nobody gets one twice. `heard` takes people off the list, and nothing puts them back. It only runs while the inbox is on |
| `src-tauri/src/inbox.rs`, `src-tauri/src/imap.rs`, `ui/inbox.js` | The inbox beside the orders. `round` makes the list here the same as the one there, and only `BODY.PEEK` is ever asked, so that looking marks nothing. A letter is text: nothing in it is opened or followed |
| `src-tauri/src/mail.rs`, `ui/mail.js` | Emails to buyers over SMTP. Each goes out once, and only for what happens after it was switched on. `docs/track.html` and `docs/returns.html` get everything from the part of the link after `#`, which never reaches a server |
| `src-tauri/src/slim.rs` | Moves the numbers of a model into a file beside it, so the engine doesn't need them in memory of its own |
| `src-tauri/src/carriers.rs` | USPS, UPS, FedEx and DHL: the rule that picks a price, the choices, tracking pages, and the `Service` trait. No I/O |
| `src-tauri/src/ship.rs`, `usps.rs` | Prices, labels and tracking through Shippo. USPS itself: prices to compare, tracking, address check |
| `src-tauri/src/parcels.rs` | Keeps where parcels are and which addresses are in doubt, and looks for parcels in the background |
| `src-tauri/src/helper.rs` | Grok, ChatGPT, Gemini, or a local model. `RULES` is its prompt |
| `src-tauri/src/photos.rs`, `icons.rs` | Product photos and the stores' own icons, looked up on the web and kept on the computer |
| `src-tauri/src/videos.rs`, `ui/videos.js` | “How to install it” on the page of a part. The table `videos` only has ids that a person picked (`use`) or put away (`no`). What YouTube says stands in `videos.db`, a file that no backup takes along, for 28 days, because its rules allow 30. `find` counts the searches (`MOST`, `QUIET`), `fits` ranks. Never read YouTube’s pages, never play a video in the app, and send only picked ones to buyers. `videos.js` also has the window with more pictures (`more` in photos.rs) |
| `src-tauri/src/sample.json` | The made-up shop: real part numbers, made-up orders |
| `src-tauri/src/practice.rs` | Orders that keep coming in Mockup mode, like real ones. Always store `sample`, so nothing is bought, told or taken off the shelf. Every sixth one has something wrong, in turn: stock, address, cancelled, weight |
| `src-tauri/src/phone.rs` | The little server for phones and other computers on the same network: key, addresses, files, news |
| `src-tauri/src/remote.rs` | What they may do. Every command stands in `OPEN` or `LEFT`, and a test fails until a new one does |
| `src-tauri/src/labels.rs`, `printer.rs` | Drawing labels and slips, and printing them |
| `src-tauri/src/main.rs` | Commands that the screens call |
| `ui/orders.js`, `pack.js`, `home.js`, `stores.js`, `products.js` | One file for each part of the screens. The Pack page itself is set up with `packSize`, `packList`, `packSort`, `packFar`, `packPics`, `packWho`, `packSay`, `packWords`, `packVoice` and `packButtons` in the panel `changePanel`, which `A.packset` opens and closes. `V` holds screens, `D` dialogs, `A` clicks (`data-name="value"` calls `A.name(value)`) |
| `ui/widgets.js`, `widgets.css` | The widgets on Home (setting `homeBoard`). One entry in `WIDGETS` is one widget: `draw(x)` gets its size (`x.s`) and choices, and draws only what fits. Rows are 140 pixels high, and `fits` says how many lines there is room for. `home.js` does the sums. What needs all orders goes through `once` or `seen_`, so that Home opens fast with 10,000 |
| `ui/areas.js` | “Change this page” outside the Pack page (`S.arrange`), and the parts of a picked order, of Reports and of a part's page that can be moved or hidden (`AREAS`, setting `pageParts`) |
| `ui/partno.js` | `partText(no)`: a part number whole, or its last or first few letters big (setting `partShow`). `tellParts` keeps two parts on one screen apart. The other monitors get the setting through `localStorage.partShow` |
| `docs/map.md` | Which page each thing lives on. A new thing goes on the page where it fits before it gets one of its own |
| `ui/homes.js`, `homes.css` | The side bar (`HOMES`, `BAR`, setting `sideBar`), `listPage()` that Shipments, Returns and Buyers are made of, and the Buyers page. A new page needs a line in `HOMES`. The room between things is `--s1` to `--s4` |
| `ui/shipments.js` | The pages Shipments and Returns. Both are worked out once for each new list of orders (`everyFew`) |
| `ui/columns.js` | The columns of the list of orders (`OCOLS`, setting `orderCols`). One more column is one line there. Only rows that are drawn are worked out |
| `ui/drag.js` | All dragging: `pull()` is one drag, `SORTED` are the lists with an order of one's own, `holdOf()` is their grip, and `boxFrom` drags things that lie beside and below each other. It starts after 5 pixels, Esc calls it off, two presses put it back, arrow keys work |
| `ui/orders.css` | The list on the Orders page: the views Simple, Medium and Most (`orderView`: nothing, `full`, `most`), light and dark rows, which columns go when it gets narrow, and its shape on a phone |
| `ui/reports.js`, `reports.css` | Reports, and what Home and others need of them. `FACTS()` works each order out once for each new list. Samples count only until there is a real order |
| `ui/guide.js` | “What you can say”: every command, what it does, and words on the screens. A test in words.rs fails when a command is missing or wrong here |
| `ui/practice.js` | Mockup mode, its pretend printer, and the offer of new orders on the Pack page |
| `ui/talk.js` | Phones: talking through the Android app, and reading aloud in a browser |
| `src-tauri/src/doors.rs`, `ui/devices.js`, `ui/knock.html`, `android/src/Find.java` | Who is linked, who asks to be let in (the same four digits on both screens, and a yes on the PC), and the call every other second that lets phones find this PC (UDP 8718). The panels of the Devices page, which also stand in Settings and in the setup. Try it with `scripts/devices.py` |
| `src-tauri/src/afar.rs` | The linked phone as a microphone and speaker. `sound.rs` treats it as one more device |
| `ui/parcels.js` | The prices to pick from, addresses in doubt, and where parcels are |
| `ui/settings.js` | Every simple setting in one list. A new setting is one line there, plus the place that reads it. `PAGES` names the pages, and one shows at a time. `openSet('Shipping')` leads to one, and `openSet('Stores', '.fees')` also opens the drop-down that the thing is in. `more: true` puts a setting or a block under “Advanced” at the end of its page, so that a page starts with about seven things. `help` goes behind the round “i”, `note` stays in sight |
| `ui/parts.js` | Small pieces for every screen. `tip(text)` is the round “i” with a bubble, `headed(title, why)` a heading with one. An explanation goes in there. What to do next, what went wrong, prices, limits and warnings stay in sight |
| `ui/voices.js` | The list of voices in Settings and the ways to add one |
| `ui/sound.js` | Microphones, speakers and “Try it out”, in Settings and in the setup |
| `ui/setup.js`, `setup.css` | The first setup. One entry in `STEPS` for each step. The setting `setup` keeps how far someone came. The preview shows it with `#setup` at the end of the address |
| `ui/colors.js` | The two colors that the whole app has (`PAIRS`), one pair for each layout of the Pack page, and `shades()`, which works everything else out from them. `--one` is for buttons, where you are and what's done, `--two` for what waits. Red only for what went wrong. The backgrounds are always gray |
| `src-tauri/src/hand.rs`, `ui/hand.js` | Orders that are typed in (store "hand", never told to anybody), the address book (setting `book`), and another address for one order. That one is kept in `checks` as "taken", so the store's own doesn't undo it |
| `src-tauri/src/blocked.rs`, `ui/blocked.js` | Buyers whose new orders go on hold (setting `blocked`) |
| `src-tauri/src/slips.rs`, `ui/slips.js` | The packing slip, its settings and its picture. `preview/slip.js` draws the same for the preview. Scanning a code on the Orders page is in slips.js too |
| `src-tauri/src/rooms.rs`, `ui/rooms.js` | Stock at more than one address, and shipping from the one that has it |
| `src-tauri/src/programs.rs`, `ui/programs.js` | Telling other programs about orders, and answering them |
| `ui/said.js` | What the buyer wrote, how to pack a part (`careBar`), notes on lines (`underThing` puts them under a part in every look), on hold until a day, and who packs it |
| `src-tauri/src/returns.rs`, `ui/returns.js` | What came back, and how much of it is on the shelf again |
| `src-tauri/src/carts.rs` | BigCommerce and Magento. sites.rs calls it |
| `ui/presets.js`, `ui/buyers.js`, `ui/keys.js` | One-tap choices (setting `presets`), who bought what, and the keyboard |
| `ui/parts-art.js` | Drawings for parts without a photo |
| `ui/remote.js` | Stands in for Tauri in a browser over the link, and takes away what only the PC does |
| `ui/small.css`, `small.js` | Phones and small tablets, up to 900 px: bar at the bottom, cards, Back. For the web app, the Android app and the preview |
| `ui/board.*` | The board: every group by how far it is (not printed yet, printed, packed), and `progress()`. The Pack page (`packShows`) and the other monitors show the same one |
| `ui/shows.js` | What a monitor can show (`SHOWS`), how one to four of them share it (`areas`), and what one can say at the moment (`sayNow`, also the strip on the Pack page). The app and the monitors both load it |
| `ui/screens.js`, `src-tauri/src/screens.rs` | The Monitors window with its map, and the windows it opens (`screen-<id>`). The setting `screens` is a list of `{id, at, full, shows, big, look, lay}` |
| `scripts/monitors.py` | Tries the screens on three pretend monitors, one of them upright |
| `ui/table.*` | What stands on another monitor. Everything in a part grows with `--u`, worked out from that part's own room, so any size or shape works |
| `preview/backend.js`, `voice.js` | Stand in for Rust, for the preview that opens in a browser and the app's made-up shop. The voice there is the browser's or the phone's own (`Own.java`); `scripts/shop.mjs` tests it |
| `android` | The Android app: the made-up shop from `scripts/preview.py phone`, the page to connect with, and then the PC's own screens. Its version is the one in `tauri.conf.json`, and `OpenShip.apk` goes into the same release as the Windows app. The package name, the key and the names `v<version>` and `OpenShip.apk` stay, because installed copies update by them |
| `installer` | Our own installer window for Windows, a small program of its own around the setup that Tauri makes (see below) |
| `src-tauri/icons` | Made by `scripts/icons.py`, with thicker lines in the small sizes. The picture itself is `icons-src/icon.svg` |

## Orders that change while packing

`station::arrived` goes after anything that brings in or changes orders. `Run::arrived` in `pack.rs` offers new ones and
takes out cancelled ones. Rules: a group with labels never grows, adding or losing a box drops the price that was read
out, the offer is said once, and never in the middle of a sentence or while a price waits for its yes.

A scanned code is looked up in `ui/pack.js` (`scan`), and `Run::scanned` says the answer. It never prints or moves on by itself.

The list is at schema version 25: `moves` (switch.rs), `care` on items (how to pack it), `said` and `note` on lines (the buyer's words about one part, and a note of your own; `take_orders` keeps the note when the store says the order again), `ship_paid` (what the buyer paid for shipping, in cents; each store's reader fills it where the store says it), `said`, `gift`, `until` and `whose` on orders, `rooms` (rooms.rs), `hooked` (programs.rs), `returned` (returns.rs), `resends` (resends.rs), `cartons`, `boxed` and the column `size` on items (cartons.rs), `serials` and the column `serials` on items (serials.rs), `crew` and `packed_by` on orders (crew.rs), `goods` and `customs` (customs.rs), `fronts` and `front_woes` (front.rs), `letters` (inbox.rs), `people`, `news`, `newsed` and `bought` (news.rs), `mails` (mail.rs), `extra`, `again` and `l_txn` on orders, `backs`, `cancelled` and `forms` (extras.rs), `tags`, `joined` and `piece_of` on orders (boxes.rs), `listings` for the counts in the stores (stock.rs), `packed_at` on orders, from which Reports work out packing speed, `why` for orders that came back, and `supplier` on parts.

All screens share one scope for names. Two files with the same `const` at the top break the whole app, so put helpers
that only one file needs inside a block, as `reports.js` does.

## Working on it

```sh
cd src-tauri
cargo test                      # quick, no network
cargo build                     # debug build, which can use the stand-ins below
npx @tauri-apps/cli@2 dev       # run it
python3 scripts/preview.py      # from the top folder: makes OpenShip-Preview.html
```

On Linux you need Tauri's packages and `libasound2-dev`.

The voice tests need the voice files:

```sh
OPENSHIP_VOICE=/some/folder cargo test gets_the_voice -- --ignored       # downloads them there, 260 MB
OPENSHIP_VOICE=/some/folder cargo test gets_more_voices -- --ignored     # the extra ones, 350 MB
OPENSHIP_VOICE=/some/folder cargo test hears_what -- --ignored --nocapture
OPENSHIP_VOICE=/some/folder cargo test says_it_right -- --ignored --nocapture   # each voice, written down again and timed
```

`talks_to_the_stand_ins` tries the online voices against `scripts/standins.py`. Never use a real key in a test.
The full Kokoro is faster than its smaller int8 version, which took about three times as long here.
OpenAI is left out on purpose: its speech models end on January 6, 2027.

**The inbox and the seller's own emails:** `python3 scripts/inbox.py /tmp/inbox`, against a pretend mail server. `scripts/sites.py` tries the websites and eBay, also what goes up by itself. Give each its own folder when they run side by side.

**Typed orders, addresses, slips, one-tap choices, buyers, keys, install videos and more pictures:** `python3 scripts/hand.py /tmp/out`. **Serial numbers:** `python3 scripts/serials.py /tmp/out`. **Moving from ShipStation:** `python3 scripts/move.py /tmp/out`, against the pretend one in `scripts/standins_ship.py`. **Replacements:** `python3 scripts/resends.py /tmp/out`. **The box, the looks, dragging and drop-downs:** `python3 scripts/looks.py /tmp/out`. **The shop on a phone alone, and moving it:** `cargo build` in `android/core`, then `python3 scripts/alone.py /tmp/out`.

**Stock counts and linking by pasting:** `python3 scripts/counts.py /tmp/out`, about a minute, with the same pretend stores. `python3 scripts/abroad.py /tmp/out` sends one to Canada, and `python3 scripts/etsy.py /tmp/out` goes through all of Etsy, also the browser that comes back by itself, and `python3 scripts/crew.py /tmp/out` tries who may do what. `python3 scripts/desk.py /tmp/out` tries the scale, a rule that picks the shipping, the pickup, and a bigger box that costs less. `python3 scripts/books.py /tmp/out` tries the file for QuickBooks and the colors. `python3 scripts/places.py /tmp/out` ships from two addresses, and `python3 scripts/words.py /tmp/out` turns some off. `unpauses`, `hears_the_guide` and `hears_changes` in voice.rs say them with a voice. `python3 scripts/boxes.py /tmp/out` does the same for sharing and splitting boxes, tags, filters, the pick list, and everything in extras.rs, `python3 scripts/rules.py /tmp/out` for rules, `python3 scripts/shelf.py /tmp/out` for deliveries, counting and kits, `python3 scripts/mail.py /tmp/out` for emails, and `python3 scripts/sites.py /tmp/out` for websites.

**The whole app, with nothing real:** `python3 scripts/real.py /tmp/out` (Linux, needs `xvfb` and
`webkit2gtk-driver`) starts a debug build, connects pretend stores and pretend postage from
`scripts/standins.py`, buys, packs, links a phone, opens the second monitor's screen, and leaves pictures in `/tmp/out`.
A pretend microphone or pair of speakers is a folder under `OPENSHIP_MIC` or `OPENSHIP_SPEAKER`. Rename it to start with a dot, and it is
unplugged. `pretend` in sound.rs says what else can be in it.
Set `OPENSHIP_VOICE`, and `CLIPS` to a folder with recordings of the commands, to do the packing by voice.

**The web app:** `python3 scripts/remote.py /tmp/out` does the same from a phone's side. It opens the link in Chromium at four
sizes, goes through every screen, packs, and checks that nothing can be bought and no street goes out. It needs
`playwright-core` and `@sparticuz/chromium` in `NODE_MODULES`. `node scripts/look.mjs file://…/OpenShip-Preview.html /tmp/out`
goes through the preview in the same way and names what is cut off or too small to press.

**The Android app:** `android/build.sh <number> <out.apk>`, with `KEY` and `PASS` to sign it. The workflow tries it on a pretend phone.

Never test with a `shippo_live_` key against the real Shippo, because that spends money.

## The installer

`OpenShip-Setup.exe` is the program in `installer/` with Tauri's plain NSIS setup inside. It is not part of the app's workspace,
so run cargo from its own folder. `src/plan.rs` has no Windows in it and holds the tests, `src/win.rs` does the work on
Windows, `src/pretend.rs` stands in for it elsewhere, and `ui/` is the page (`box.js` is the animation).

- **With any switch (`/S`, `/P`, `/R`, `/UPDATE`, `/D=`) there is no window**, and the plain setup gets the switches as they were
  typed. The app updates itself that way, so don't change it. Without WebView2 the plain setup opens too, because it can get it.
- The progress is real: the plain setup first unpacks into its temporary folder (85 percent) and then writes into the app's folder
  (15 percent), and both are counted. The whole size comes from the `installer.nsi` that Tauri leaves behind.
- Nothing asks for an administrator, nothing is closed without asking, and "Test 1" goes only when that box is ticked. Its list stays.
- It isn't signed. Leave the Windows warning alone and don't try to get around it.

```sh
cd installer && cargo test
PRETEND=old,open cargo run                                   # the real window on Linux; words are in pretend.rs
cargo clippy --target x86_64-pc-windows-gnu --all-targets    # checks the Windows part, needs mingw
node scripts/setup.mjs /tmp/out                              # from the top folder: pictures of every step
python scripts/installer.py 0.3.0 <plain setup.exe> OpenShip-Setup.exe   # the finished file
```

On Windows the workflow goes through the window with `scripts/window.ps1` and keeps its pictures, and some of the app, as `pictures`.

## Releasing

Run the **Release** workflow (Actions, Release, Run workflow). It builds and tests on Windows and puts out the next version. Installed copies look for new releases by themselves.
Raise the version in `tauri.conf.json` first, and give the workflow the same one, so that the Android app matches.

The Android app goes out in two steps, because its signing key isn't on GitHub: push to `android-build` to build and try it, sign the
APK with the key, then push it as `signed/OpenShip.apk` on top of the same commit to `android-signed`. That adds it to the release with the same version.

New versions: the app looks 8 seconds after it starts and then every hour (`main.rs`), downloads, and shows a note in the corner
(`news` in `ui/boot.js`). It goes in at **Restart now** or when the app closes. The Android app does the same with a window of its own (`Main.news`).

After each release run `python3 scripts/site.py <version>` and push, so the website has the new preview.

## The website

`docs/index.html` with `docs/site/`, served by GitHub Pages from `main`, folder `/docs`. `docs/try.html` is the preview, made by
`scripts/site.py`. `docs/site/packing.mp3` is the app's own voice (`says_it_right` with `TEXT` and `WAVS`); its lines stand in the page too.

## Good next steps

1. Try it with a real microphone, a label printer and a Shippo test key, and fix what shows up.
2. Etsy by its own connection. It needs an app that Etsy approves.
3. Google and Instagram numbers next to the sales. Each needs its own account connection.

## Still open

- Finding videos was only tried with a stand-in, never with a real Google key. YouTube’s `|` for “either word” in a search comes from memory of its documentation.
- The online voices were only tried against the stand-ins, never with a real key.
- Finding, locking and boosting microphones was only tried with pretend ones, and what Windows answers when it blocks them comes from its documentation.
- On Windows the workflow has done all of this for real: the voice files, 72 of 72 spoken commands from recordings, photo and icon look-ups, installing, packing, printing to a PDF printer, updating, and the installer's window.
- Never tried with a real store, real postage, a real label printer or a real microphone. Start there.
- USPS directly was only tried with a stand-in. The shape of its answers for prices and tracking 3.2 still has to be checked with a real key. See `docs/shipping.md`.
- Amazon access has to be asked for and approved. Order files work until then.
- Windows shows a warning on install, because the app isn't signed.
- No Mac version, and no Etsy connection beyond order files.
