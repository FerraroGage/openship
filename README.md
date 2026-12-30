# OpenShip

A Windows app that brings in orders from your stores, tells you what to pack, and prints the shipping labels. You can run the packing with your voice.

![The packing page](docs/pack.png)

## What it does

- Brings in orders from Shopify, eBay, Walmart, Amazon and your own website (Wix, GoDaddy, WordPress, Squarespace, BigCommerce, Magento and others), from an order file, or typed in by you.
- Emails your buyers when an order ships and when it arrives, from your own address, with a tracking page and a way to ask for a return.
- Shows your shop's inbox with each buyer's order beside their email, and answers from there.
- Sends your own emails for holidays, sales, new parts and reminders to people who signed up, and takes off whoever wants no more.
- Puts your parts up for sale on eBay, Shopify, Wix, WordPress and Squarespace, one at a time or by themselves, and hides what is sold out.
- Moves over from ShipStation: products, weights and box sizes, tags, notes, addresses and past shipments, with a key or from its export files.
- Puts orders with the same things in them into one group, so you pack them together.
- Puts several orders for one buyer in one box, or one order in several boxes, and tells every store. Tags, saved filters and a pick list, shelf by shelf, keep a long list short.
- Scans deliveries in and counts shelves, with a scanner or the phone’s camera, and lists what to order from each supplier.
- Sells kits that are made of several parts, and takes those parts off the shelf.
- Prints packing slips your way: your logo, a message, prices or not, on label paper or a full sheet, with a code that brings the order up again.
- Knows your buyers: what they ordered before, an address book, and a list of the ones you don't want to ship to.
- Sets the box, the service and a signature in one press, for one order or for many.
- Follows your own rules on every new order: tag it, hold it, cover it, ask for a signature or pick its box.
- Reads out what goes in the box and where it is. You answer "print labels", "next one", "skip this one", "go back" or "pause".
- Checks the part you scan, so the right one goes in the box.
- Compares USPS, UPS and other prices through your own Shippo account, and follows the parcels. Return labels, cover for loss and damage, signatures, and the USPS end-of-day form too.
- Shows what the buyer wrote, holds an order until a day, and gives orders to one person to pack.
- Knows how many of a part are at each of your addresses, and can ship from the one that has it.
- Tells other programs, like Zapier, when an order comes in, ships or comes back, and lets them ask for orders and parts.
- Takes returns back: the good parts are counted on the shelf again, and Reports shows why things come back.
- Sends a replacement when a part was lost, broken, wrong or missing: pick what goes out again, and it is packed and shipped like any other order.
- Shows a live board while you pack: what isn't printed yet, what is printed and what's packed, with who ordered it and how many go in a row. Put it, or the next groups, or the current one in big letters, on as many monitors as you have, upright ones too. One of them can show how many orders are left, and every screen is changed right where it hangs: drag, resize, rename or take off what you don't need.
- Shows which box each group goes in, and has nine looks for the packing page.
- Runs on an Android phone alone, and moves to a PC later by scanning a code.
- Works from a phone on the same Wi-Fi: scan a code, and it opens in the browser. With the Android app, the phone is also the microphone and the speaker.
- Keeps the number for sale in your stores and on your website the same as what is on your shelf, if you turn that on.
- Keeps parts with their part numbers, places, counts and costs, and shows what to reorder and from whom.

![The board](docs/board.png)

![Reports](docs/reports.png)

The orders in these pictures are made up.

Listening and reading aloud run on your PC. An AI helper is optional and only gets questions the app doesn't understand by itself.

## Get it

[The website](https://ferrarogage.github.io/openship/) has the downloads for Windows and Android, and the screens to try in your browser.

Download `OpenShip-Setup.exe` from the [releases page](../../releases/latest). Windows warns about an unknown publisher, because the app isn't signed. If you trust it, press **More info**, then **Run anyway**.

The first time, a short setup helps you find your microphone and pick a voice. The voice files are a 260 MB download. At its end you can connect a store, or look around in a made-up shop first. Settings, Advanced has a switch for that shop, called Mockup mode.

`OpenShip-Preview.html` on the same page shows the screens in any browser, without installing anything.

## Setting up

[docs/help.md](docs/help.md) goes through the stores, postage, the voice, the phone and the printer.

## Known problems

- This is an early version. It has been tested with pretend stores, pretend postage and recorded voices, and not yet with a real shop.
- Websites have only been tried with pretend ones.
- Amazon has to approve you before it can be connected.
- There is no Mac or Linux version. An iPhone works with your PC, but can’t run the shop by itself the way an Android phone can.

## Building it

You need [Rust](https://rustup.rs) and Node.

```sh
cd src-tauri
cargo test
npx @tauri-apps/cli@2 build
```

[CLAUDE.md](CLAUDE.md) says where everything is and how the tests work.

## License

[PolyForm Perimeter 1.0.0](LICENSE). You can read the code, use the app for free, also in your shop, and change it for yourself. You can't use it to make a product that competes with OpenShip, free or paid. Copies have to keep the license and the copyright line. Versions up to 0.5.1 came out under the MIT license.

The typeface, the voices and the word list are other people's work. See [NOTICES.md](NOTICES.md).
