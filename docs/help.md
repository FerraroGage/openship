# Setting up OpenShip

You can look around in a made-up shop first. No account is needed for that. **Mockup mode**, further down, says how.

Accounts and keys have to belong to an adult, because every store below asks for that.

## Linking accounts

Under **Stores**, press **Link accounts** and paste what you copied: one key, a few of them, or the whole page they stand on. OpenShip sees what each one is for, says what's still missing, and checks it as soon as an account is complete. It knows the keys of Shopify, eBay, Amazon, Walmart, Shippo, USPS, Fish Audio, ElevenLabs, Cartesia, Grok, ChatGPT and Gemini. If a key could be from two places, it asks.

Below is where each key comes from.

## Coming from ShipStation

Open **Stores** and press **Start** beside **Coming from ShipStation?**. The first setup has the same button. OpenShip only reads at ShipStation. Nothing there is changed, and it goes on working.

Link your stores here first. Orders come from the stores themselves, and ShipStation only adds what they don't know.

### With a key

This brings everything at once. ShipStation gives keys with its **Standard** plan and higher (looked up in December 2026).

1. In ShipStation, press the gear, then **Account Settings**. Open **Account**, then **API Settings**.
2. Pick **V1** and press **Generate API Key**. ShipStation sends you an email first. Open its link, press the button once more, and pick how long the key lasts.
3. Copy the key and the secret into OpenShip, and press **Look at ShipStation**. They're shown only once there.

The key is kept in your computer's own password store, and **Take the key out** removes it. ShipStation answers 40 questions a minute, so a big shop takes a few minutes. A key for V2 doesn't work here.

### With files

This works with every plan. Drop the files on the page, all together. OpenShip knows each one by its headings.

- **Products**: open **Products**, pick none, and press **Export**.
- **Orders that wait**: open **Orders**, then **Other Actions**, **Export Orders**. Pick a custom format with Order - Number, Order - Status, Market - Store Name, Market - Marketplace Name, Tags, Notes - Internal, Date - Hold Until, Weight - TotalOz, the three Dimensions, and everything that starts with Ship To. For the parts, export the order line items too.
- **Past shipments**: open **Shipments**, pick the days, and press **Export Shipments**. The parts are in the export of the shipment line items.

Files have no colors for tags and none of the addresses that you ship from.

### What comes over

You see what was found before anything happens, and tick what you want.

- **Products**, found by SKU: name, shelf, weight, box size, UPC, price, cost, internal notes and customs details. What you have here stays, and only blanks are filled in. Counts don't come along, so new products start at 0. Count them before you turn on **Stock counts**.
- **Waiting orders**: tags, internal notes, hold dates, who packs it, and the weight and box that were picked. They go onto the same order here, found by its number and store.
- **Tags** with the closest color, and the **addresses that you ship from**.
- **Boxes** that you used three times or more lately. ShipStation doesn't give out its own list of saved packages.
- **Past shipments** of the last 3 months, 12 months, or all of them, up to 30,000. Reports, a buyer's earlier orders and the search by tracking number have them. They count as shipped at ShipStation, so OpenShip offers no label for them, writes no emails about them, and tells no store. The file for QuickBooks leaves them out too.
- **Waiting orders that no linked store has** and **buyers for the address book** are off until you tick them.

After that, a list says what came, and what was left out and why. **Take it all back** undoes the last move. What you changed or used since then stays. A backup is made before each move as well. You can do it again any time, and nothing comes twice.

If a store is linked later and brings an order that came from ShipStation, the two become one.

### Before you switch

The page ends with a short list: stores, postage, label printer, address, and a test label. Run both side by side for a few days, and never print the same order in both. Once a store knows that an order has shipped, it shows as shipped on the other side too.

Labels are bought through your own Shippo account, so look at a few prices next to the ones you pay now. **Postage**, further down, says how.

If you go by SKU, pick **By SKU** under **Settings, Orders and packing, Pack in this order**. To send out first what buyers paid shipping for, pick **Paid shipping first** there, and on the Orders page sort by **Shipping paid**. The amount stands beside an open order, for every store that says it. For a screen on the wall, see **Now and just packed** under **Monitors and phone**.

### Where things are

The order of things is the one you know. Only a few names differ.

| ShipStation | OpenShip |
|---|---|
| Insights | **Reports**, and today on **Home** |
| Orders, Awaiting Shipment | **Orders**, **To ship** |
| On Hold, Shipped, Cancelled | The same, in the column beside the list |
| Views | **Views**, below that. **By SKU**, **Shipping paid** and **Oldest first** are there from the start |
| Tag, Assign, Hold, Other Actions | **Tag**, **Assign**, **Hold** and **More**, above the list once you pick orders |
| Rate, Create Label | **Get the price**, then **Buy and print**, below the picked order |
| Shipments, End of Day | **Shipments**, **End of the day** |
| Returns | **Returns** |
| Products, Inventory, Purchase Orders | **Products**, with **Count**, **To order** and **Deliveries** |
| Customers | **Buyers** |

## The list of orders

Beside the list stand **To ship**, **On hold**, **Shipped** and **Cancelled** with their counts, then your views and your stores. In a narrow window they are tabs above it. Tick orders, and the row above the list has what you can do with them: **Print labels**, **Hold**, **Tag**, **Assign** and **More**. **Print labels** shows the price first and never buys by itself.

**Columns** picks what the list shows: age, order date, state, notes, shipping paid, tags, weight and more. Drag a heading to another place, or drag the line between two headings to change the width. **Usual columns** puts everything back.

The picked order has the same sections in the same order every time: Items, Notes, Tags, Buyer, Shipping, Money, More. Press a heading to fold one, and it stays that way.

## Home

Home is made of widgets. **Change this page** opens a panel, and while it is open everything can be moved. **Done** closes it, and after that nothing moves by accident.

- **Ready-made** has four pages to start from: Usual, Packing bench, Owner, and Just the numbers.
- Drag a widget to put it somewhere else, and the others make room. Drag its corner to make it Small, Flat, Medium, Wide or Tall. Esc calls a drag off, and two presses put it back.
- With the keyboard, go to the dots of a widget: the arrow keys move it, and Shift with the arrow keys changes its size.
- The sign beside the dots opens the widget's own choices, like how many orders it shows or which store. The × takes it away, and **Undo** brings it back.
- **Add a widget** lists the others: orders left, what is due, each store's orders, on hold, messages, notes, parcels with a problem, returns, sales, labels, packed today, the part that is needed most, a clock, quick buttons, and notes of your own.
- **Put it back to normal** brings back the usual page.

**New orders** shows the latest ones with a big photo and the part number: as big cards, as a list, or one at a time. A press opens the order.

On a phone the widgets stand below each other, and two arrows move them up and down.

## Part numbers your way

If you look for a part by the end or the start of its number, pick **Last 4**, **Last 3**, **First 3**, **First 4** or your **Own** under **Settings, Products**, or in the panel of **Change this page**. The short part then stands big, and the whole number small beside it. That works on Home, in the list of orders, on a picked order, while packing, and on other monitors.

Only letters and digits count, not dashes. A word like WP- in front of the number, or 2PK, is left out of the short part. When two different parts on one screen would look the same, both show more of their number.

## Moving other parts of the app

The same sign stands beside a picked order, on **Reports**, and on the page of a part. It opens a list of what is there. Drag the rows into your order, and untick what you don't need. Nothing is lost: tick it again and it is back. What you need for shipping always stays.

## The side bar

Every kind of thing has a page of its own. **Change this side bar**, at the bottom of it or under **Settings, Look**, puts the pages in your own order and hides the ones that you never use. On a phone the bar has Home, Orders, Pack and Products, and **More** has the rest.

## Shopify

The quickest one, about five minutes.

1. Open the [Dev Dashboard](https://dev.shopify.com/dashboard), signed in as the owner of the shop.
2. Press **Create app** and give it any name.
3. Add these access scopes and press **Release**: `read_orders, read_merchant_managed_fulfillment_orders, write_merchant_managed_fulfillment_orders, read_products, read_inventory, write_inventory, read_locations, write_products, read_publications, write_publications, read_customers`
4. Press **Install app** and pick your shop. The app and the shop have to be in the same organization.
5. Open **Settings**, and copy the Client ID and Client secret into OpenShip with your myshopify.com name.

Shopify shows an app the last 60 days of orders.

## Walmart

You need a seller account that Walmart has approved. Sign in to the [Developer Portal](https://developer.walmart.com), and copy the Client ID and Client secret into OpenShip.

## eBay

1. Sign in at [developer.ebay.com](https://developer.ebay.com/my/keys) and open **Application Keys**. Under **Production**, make a keyset.
2. eBay asks how you deal with deleted accounts before it turns the keys on. The answer is yours to give. This app keeps a buyer's name and address on your own computer until 30 days after the order ships, and the rest of the order after that.
3. Copy the **App ID** and **Cert ID** into OpenShip.
4. Next to the App ID, open **User Tokens**. Under **Get a Token from eBay via Your Application**, add a redirect URL. Give it `https://ferrarogage.github.io/openship/signed-in.html` as the accepted address, and copy the **RuName** into OpenShip.
5. Press **Sign in to eBay**, sign in and press **Agree**. OpenShip goes on by itself. If the browser stops on another page, copy its whole address and paste it into OpenShip. Be quick, because it only works for a few minutes.

If you linked eBay in the first version, disconnect it and connect it again, so that eBay lets the app send tracking numbers.

## Amazon

Amazon has to approve you first, and that can take a while. You need a Professional selling plan.

1. In Seller Central, open **Apps and Services**, then **Develop Apps**.
2. Register as a private developer, and ask for the roles for orders, for shipping to customers, and Product Listing for stock counts.
3. Once approved, add an app client, authorize it for your own shop, and copy the Client ID, Client secret and refresh token into OpenShip.
4. For stock counts, also copy your **Merchant Token**. It stands in Seller Central under **Account Info**.

Until then, download the **unshipped orders** report in Seller Central and open it in OpenShip with **Open a file from a store**. The same button takes order files from eBay, Etsy, Shopify, TikTok Shop and Walmart.

## Etsy

You need an app of your own at Etsy. One for your own shop is enough.

1. Open [Your apps](https://www.etsy.com/developers/your-apps) at Etsy, signed in as the owner of the shop, and make a new one.
2. Give it this callback URL, letter for letter: `https://ferrarogage.github.io/openship/signed-in.html`
3. In OpenShip, press **Connect** beside Etsy and paste the keystring and the shared secret.
4. Your browser opens Etsy. Allow it, and OpenShip goes on by itself. If the browser stops on another page, copy its whole address and paste it in OpenShip.

An app that you made at Etsy before has the older address, `https://localhost/openship`. Add the new one there, or press **Sign in with that** in OpenShip and paste the address of the page that can't be opened.

- Etsy only takes tracking numbers from apps that it has let in for that. If yours isn't, write to developers@etsy.com and ask. Until then, fill in the numbers on Etsy.
- Etsy won't show a listing with none left. With stock counts on, OpenShip takes a sold out one off, and brings it back when there are more. One that you took off yourself stays off.
- When a listing has one count for all of its kinds, change that one on Etsy.

## Your own website

Under **Stores**, press **Connect** next to **Your own website** and type its address. OpenShip finds out what it is made with and shows the steps. Orders come in from it like from any other store, and tracking numbers go back.

- **Wix**: an API key and the ID of the site. Counts can be kept the same.
- **GoDaddy**: an access key and the ID of the store, from GoDaddy's developer page. It works with stores that take payments through GoDaddy Payments. GoDaddy has no place for a tracking number, so it goes into the notes of the order. Counts stay as they are.
- **WordPress**: press **Log in with WordPress**, log in on your own website and approve OpenShip. That needs WordPress 7.0. On an older one, or when a plugin doesn't allow it, use a WooCommerce key with **Read/Write**. [More about logging in](logins.md). Counts can be kept the same.
- **Squarespace**: an API key, which Squarespace gives with its Commerce Advanced plan. Counts can be kept the same.
- **BigCommerce**: a store-level API account with its token and API path. Counts can be kept the same.
- **Magento** (Adobe Commerce): the access token of an integration. Counts can be kept the same.
- **Shopify**: the same as above.
- **Something else**: any site that can work with ShipStation as a custom store, or a page that your web person makes. [This page](website.md) has everything they need.

Wix and WordPress can write to the buyer themselves when an order ships. Turn that off there, or leave OpenShip's own emails off, so that nobody gets two.

## Emails to buyers

Under **Settings**, **Emails**. They go out from your own address, and answers come back to you.

1. Type your email address and its app password. **Make one** opens the page where Gmail, Outlook, Yahoo or iCloud makes it. A normal password doesn't work there.
2. Pick which emails go out: when it ships, and when it arrives. Both start switched off, and only count for what ships after you switch them on.
3. **Change the words** lets you write them your way, and **Send me a test** puts one in your own inbox.

On an order, **Write to the buyer** sends an email of your own, and **Email the return label** sends the label as a PDF.

**Link to a tracking page of your own** puts a page in the email with your shop's name, the tracking number, what's in the box, and a way to ask for a return. That request comes to you as an email. The page keeps nothing about the buyer, because it's all in the link.

eBay, Walmart and Amazon write to their buyers themselves, so these emails are for your own website, Shopify and order files.

## The inbox

Once your email is linked, an **Inbox** page stands on the left. Press **Turn it on**, and it shows the last 30 days of your mail. What buyers write stands apart from everything else, with their order beside it.

- An email belongs to an order when it comes from the buyer's address, or when the order's number stands in its subject.
- Under the email you write the answer. **Where it is**, **Send it back** and **A photo, please** start one for you, with the tracking number already in it. Nothing goes out until you press **Send**.
- **Show pictures** gets the photos that came along. Other files are saved into Downloads when you press them, and OpenShip never opens them.
- **Archive** and **Delete** move an email in your mail program too, where you can still find it.
- If your provider isn't known, it asks for the server for reading. Your provider calls it the incoming or IMAP server.

The words of those emails are kept on this PC. Turning it off, under **Settings**, **Emails**, forgets them. The emails themselves stay where they are.

## Your own emails

On the **Inbox** page, under **Your emails**: holidays, sales, new parts, reminders and anything else, on the day you pick.

1. **Add people.** Only who said yes to emails from you can be on the list. OpenShip asks Shopify, Wix or Squarespace who signed up, or you paste them or take a file, and tick that they agreed. Buyers from eBay, Amazon and Walmart can't be on it, because those stores don't allow it.
2. **New email.** Pick what it's about, change the words and the day, and press **Send me a test**.
3. **Turn on.** You see how many people get it and when. Nothing goes out before you say yes there. When you change the words later, it asks you again.

- A holiday email can go out every year, on the day or some days before.
- **New parts** lists what you put up for sale since the last one, with prices and links. With nothing new, nothing goes out.
- A **reminder** goes to people on your list so many days after they bought something, like 180 days after a water filter.
- Your shop's name and address and a way to stop stand under every email, because the law wants that. Whoever answers with **unsubscribe** is off the list within minutes, and so is an address that no longer exists. That's why the inbox has to be on.
- OpenShip sends up to 300 a day, so that your mail provider doesn't block you. The PC has to be on. When it was off on the day, the email still goes out for two days.
- For Shopify, the app needs the scope `read_customers`. For Squarespace the key needs **Profiles**, and for Wix the permission for **Contacts**.

## Install videos and pictures

Open a part under **Products** and make it bigger. **How to install it** shows up to three videos from YouTube.

- **Use this one** picks a video for that part, and **Not this one** puts it away. **Watch** opens it in your browser.
- **Has this part number** means that the number stands in the title or in the words under the video. **Same kind of part** means that it doesn't, so watch it first.
- **Look on YouTube** opens a search for the part. Found a good one? Press **Share** there, copy the link, and press **Paste a link** here. That works without any key.
- While you pack, a picked video stands beside the part as **How it fits**.
- To send it to buyers, switch on **Send the video with the shipping mail** under **Settings, Emails**. For a code to scan on the packing slip, press **Install video** under **Settings, Shipping, Packing slip**. Only a video that you picked goes out, never one that was only found.

**Let OpenShip find them.** That needs your own free Google key:

1. Under **Settings, Products, Advanced**, press **Open Google** and sign in. If it asks for a project, make one with any name.
2. Press **Enable** on the page of the YouTube Data API v3.
3. Press **Open the keys**, then **Create credentials** and **API key**. If it asks what the key is for, pick YouTube Data API v3.
4. Copy the key, paste it in OpenShip and press **Connect**.

Google gives 100 free searches a day. OpenShip makes up to 40 by itself, what sells and what is new first, and stops at 90 with the ones that you press for. A part takes one or two. What YouTube says about a video is kept for four weeks at most, as its rules ask, and then looked up again. Linked phones show the videos, and picking one is done on the PC.

**Look for more pictures**, under the photo of a part, shows up to nine from your own listings, from what is for sale on eBay, and from a free product list. It looks under the part number and the other and older numbers, and says where each one is from. Pictures from other sellers belong to them, so use your own photo when you put the part up for sale.

## Boxes, tags and filters

- **One box for several orders.** When a buyer has more than one order waiting for the same address, a line above the list says so. In one box you pay for one label, and each store still gets the tracking number for its own order. **Take them apart** undoes it until the label is bought. If one of them is cancelled at the store, the other stands on its own again.
- **Several boxes for one order.** Open the order and press **Split into boxes**. Each box gets its own label, and the store hears what was in which. **Put back in one box** undoes it.
- **Tags.** Under **Tag** above the list, or **Tags** beside an order, for one or for all that you picked. **Filter** shows only the ones with a tag.
- **Views.** Set the filters, or search for something, and press **Save this view**. They stand under **Views** with their count.
- **Pick list.** Everything to fetch for the orders in the list, shelf by shelf. Tick it off on the PC or on a phone, or print it.
- **Weights.** Pick orders of different kinds and press **Fill them in** to weigh them all in one go.

## Orders you type in

**New order** on the Orders page is for a call, a visit, or anything else that has to go out. Paste a whole address into the name box, and it sorts itself into the right fields. Add your parts by name or number, or type something that isn't on your list. The order is packed, shipped and counted like any other, and no store hears about it. **Change it** and **Delete it** work until it has a label.

Tick **Keep this address for next time**, and the buyer stands in the address book. The next time they come up as soon as you start typing. The list is on the page **Buyers**, under **Address book**.

**Change the address**, beside an order from a store, sends that one order somewhere else. The store isn't told. If the buyer changes the address there later, theirs counts again.

## How to pack it

**How to pack it**, on every product under **Products**, is for things like "It breaks, wrap it twice." It shows in color right under that part on the Pack page, whatever look it has, on the wall screens and on the phone, and also beside its orders. A part inside a kit has its own. A spreadsheet can bring it in with a column called **How to pack it**, and **Export** puts it in there too. That is also the quick way to fill it in for many parts. **Notes** on a product stays for everything else.

**Note for this part**, under each part beside an order, is for that one order. **Note to yourself**, further down, is for the whole order. When a group has several orders, the Pack page says which box a note is for. New orders from the store don't undo your notes, and they stay with the part when an order is split into boxes.

The voice reads how to pack it when the group comes up: "Careful: it breaks, wrap it twice." A long one is cut short. It also says when an order has a note. At the lowest step of **How much it says** it's only "Note on this one." Ask "what's the note?" to hear all of it.

Your notes never go on a packing slip, to a buyer or to a store. With an online voice, what stands on a product is sent there to be read out, and your notes on orders are read by the voice on your computer.

## What the buyer wrote

A message that comes with an order stands on it, in the list as **Message** and big on the Pack page. The voice says that there is one. OpenShip reads it from eBay, Shopify, Etsy, Wix, WooCommerce, Squarespace, BigCommerce, Magento and order files. A gift message is printed on the packing slip.

What a buyer filled in for one part, like a name to put on it or a model number, stands under that part in quotation marks. Shopify, Etsy, Wix, Squarespace and BigCommerce give it that way. WooCommerce and Magento mix it with what was picked, so there it stands with the size and the color. eBay, Walmart, Amazon, GoDaddy and other websites don't say it for each part, only for the whole order or not at all. The voice says that there is a message, and never reads the buyer's words.

**Settings, Orders and packing, Advanced** can hold every new order with a message until you've read it.

## Waiting, and who packs it

An order on hold can wait **until a day**. It goes back to **To ship** by itself that morning.

When you've added people, **Who packs it** gives an order to one of them, by hand or by a rule. **Filter** shows somebody's orders, and the Pack page offers **Yours**.

## One-tap choices

A box, a service, a signature and cover under one name, like "Small, ground". Set them up with the link above the label's price. After that one press sets them all, for one order or for all that you picked.

## Buyers

Beside an order it says when that buyer ordered before. Press it to see all their orders, what they paid and what they usually buy. The page **Buyers** has everybody in one list. The three dots on the Orders page have **Save as a spreadsheet** for the orders that the list shows.

**Block this buyer** puts their new orders on hold as they come in, with the reason beside them. It goes by the email, the street, or the name with the ZIP code. Nothing is cancelled, and the buyer isn't told. **Buyers**, **Blocked** has the list.

## The packing slip

Under **Settings, Shipping, Packing slip**, with a picture of it that changes along. Add your logo and a message, show or hide prices, part numbers and shelf places, and pick label paper or a full sheet. Full sheets can go to another printer. The code on it brings the order up again when you scan it on the Orders page. The barcode with the tracking number on a label does too.

## The keyboard

Press **F1** for the list. All of them need Ctrl or an arrow key, so a scanner never sets one off.

## Rules

Under **Settings**, **Shipping**, **Rules**. A rule looks at every new order as it comes in: when all of its questions fit, it does what you picked. It can add a tag, put the order on hold, cover it, ask for a signature, use one of your saved boxes, pick what it's sent with, or write a note. It never buys, ships or cancels anything.

- With commas between them, one of several is enough, like `AK, HI` for the state.
- While you make a rule, it shows which of the waiting orders it fits.
- What you change by hand afterwards stays. **Run them on waiting orders** goes over all of them again.
- With **Send it with**, you still see the price before anything is bought, or it counts toward the limit that you set. When nobody offers that for a box, the next best is shown and you're always asked. Saying “the fastest” or a company's name while you pack comes before the rule.
- A box is only used when the weight of every part is known, and never in place of a weight that you typed.

## Deliveries, counting and kits

All of it is under **Products**.

- **Deliveries**: scan each part as it comes out of the box, or type its name or number. Every row says which shelf it goes to. Nothing changes until you press **Put parts on the shelf**.
- **To order** makes a list for each supplier. **Copy the list** puts it in an email, and **I ordered these** remembers it, so that the delivery can be checked against it when it comes.
- **Count**: pick a shelf and scan what is there, or scan a part once and type how many. It shows what is different before you save, and **Undo** takes the whole count back.
- A code that no part has yet can be given to a part, and is known from then on.
- With a phone, **Scan** opens its camera. See [Scanning with the phone](#scanning-with-the-phone).
- **Kits**: open a part in the bigger view and press **Make it a kit**. A kit has as many as its parts allow. On the Pack page it shows the parts to fetch, and scanning wants every one of them. When it ships, its parts come off the shelf, and the stores hear of it if they are kept the same.

### Scanning with the phone

The round button at the bottom right opens the camera over the whole screen. On top you pick what it is for.

- **Look up** shows the part with its photo, its place and how many are left. Plus and minus correct the count. It also finds an order by the bar code on its shipping label, or by a serial number.
- **Delivery** counts every part that came, one more with each scan. **Count** does the same for what is on a shelf. Nothing changes until you save it on that page.
- **Pack** checks that each part goes in the box that is open. It is there while you pack.

The frame turns green when OpenShip knows the code, and red when it doesn't. Then you can pick the part it belongs to, or add a new one. **Type it** is for a code that can't be read, and phones that have a light show a button for it.

In the Android app the picture is live. In the web app you take a photo of each bar code, because browsers keep the camera to encrypted pages. Both read UPC, EAN, Code 128 and Code 39.

### Serial numbers

Open a part in the bigger view and pick under **Note before it ships** whether you want the serial number of each one, or one lot number for all of them in the box. While you pack, OpenShip then asks for it: scan it or type it. **Next** warns you once when one is missing. You can also fill them in beside an order.

The number stands on the packing slip, and the search under Orders finds the order by it later. A serial number that is on another order already is refused. A lot number can go out as often as you like.

## Stock counts

OpenShip can keep the number for sale on Shopify, eBay, Walmart and Amazon the same as what is on your shelf.

1. Under **Stores**, press **Stock counts** next to a store. You see what it shows now and what it would show. Nothing changes there yet.
2. Listings are matched to your parts by SKU, against your SKUs and part numbers. If your parts aren't in OpenShip yet, press **Add all** to make them from the listings, with their counts.
3. Press **Change and keep them right**, or **Only this once**.

From then on a count that you change, or a sale in another store, goes to that store within half a minute. What is sold but not shipped yet is taken off. **Keep back from the stores** holds some of each part back, so the last one isn't sold twice.

If 5 listings or more, and over a quarter of them, would go to 0 at once, nothing is changed and you're asked to look first.

- **Shopify**: an app that you made earlier needs four more scopes: `read_products, read_inventory, write_inventory, read_locations`. Release it again and accept the change in your shop. Parts kept in several places at Shopify are left alone.
- **eBay**: fixed price listings only. If you connected eBay before 0.5.3 and the counts are refused, disconnect it and connect it again.
- **Amazon**: what Amazon ships for you is left alone.

## Selling parts online

Open a part. Under **For sale online** there is a button for each linked store: eBay, Shopify, Wix, WordPress and Squarespace. You see the name, the price, the words and the photo first, and nothing is up until you press the button.

- **Add parts**, next to a store, puts up many at once.
- **New parts go up by themselves** is a switch in the same window. From then on, a part goes up as soon as it has a count, a price and a photo of your own. It's hidden when it sells out and comes back when you have more. Stock counts have to be on for that store.
- Photos that were found in somebody else's listing aren't sent by themselves, because they aren't yours. Take your own, or tick it yourself if you may use it.
- **eBay** also wants to know the condition and what kind of thing it is. OpenShip asks eBay which kinds fit. When eBay charges a fee for a listing, you're told how much first, and such a part never goes up by itself. eBay needs your shipping and return rules under **Account**, **Business policies**.
- **WordPress** takes photos only in its own editor, so add them there.
- **Shopify**: an app that you made earlier needs three more scopes: `write_products, read_publications, write_publications`.
- **Squarespace**: the key needs **Products** with **Read and Write** too, and **Wix** needs **Wix Media**.
- Amazon and Walmart only let you sell on a product page that they already have, so those can't be done from here yet. GoDaddy doesn't let apps add products.

## Postage

Shipping labels are bought through your own [Shippo](https://goshippo.com) account. The free plan has 30 labels a month, and more cost a few cents each on top of the postage.

- Without a key, no labels can be bought or printed here.
- A key that starts with `shippo_test_` gives test labels. They cost nothing and can't be mailed.
- A key that starts with `shippo_live_` buys real postage. The app reads out the price and buys nothing until you say yes, unless you set a limit under **Settings, Shipping, Advanced**.

Fill in where you ship from under **Settings** first.

**Get the price** shows what every carrier asks, with the days it takes, and marks the cheapest and the quickest. The app picks USPS unless another carrier is cheaper by more than 50 cents. Press another one to change it. Which carrier is preferred is under **Settings, Shipping**, and how much more it may cost is there under **Advanced**.

- **Cover and signature.** In the side panel, tick the cover for what the buyer paid, or ask for a signature. Both are in the price that's shown. Under **Settings, Shipping, Advanced** you can have them on by themselves from a certain amount.
- **Saved boxes.** Press **Save them** above the size of the box. After that a box is one press.
- **A cheaper box.** **Get the price** also asks what it costs in up to three more of your saved boxes, and takes the cheapest carrier, service and box together. When that is another box than usual, it says which one and how much you save. The Pack page, the other monitors and the order show that box, because the label is only for that one. **Keep the** and the size of the old box goes back to it.
  - It never picks a box that is too small. When every part has a size under Products, it tries boxes that they fit in. Without sizes, it only tries boxes that are at least as big every way as the one you use.
  - Type what each empty box weighs under **Your boxes**, so that the weight on the label is right for each of them.
  - Orders with the same things in them all go in the same box, the one that costs the least for all of them together. In a big group the other boxes are tried with the first orders, and the best one of them with the rest. When you price many different orders at once, only the first kinds get other boxes tried.
  - A box that you or a rule picked stays. **Let the app pick**, in the list of boxes, takes that back. To turn all of this off, open **Settings**, **Shipping**, **Try other boxes for a lower price**.
- **Price of a box.** On the page **Shipments**. It shows what a box would cost to any ZIP code, without an order.
- **Return label.** On an order that went out. Save it as a PDF for the buyer, or print it. USPS, UPS and FedEx charge for it when it's used.
- **Cancel the label.** Until somebody scans it. The order waits again, its parts are back on the shelf, and the money comes back at Shippo in about two weeks. If the store already has the tracking number, put the new one in there yourself.
- **A USB scale.** Plug it in and switch it on. Put a box on it, and the weight fills in by itself on the Pack page and beside an order. What you typed or saved before stays until you press **Use it**. When the same box is still on it at the next order, take it off first. The usual USB shipping scales work without a driver. One that only connects by Bluetooth doesn't.
- **USPS pickup.** On the page **Shipments**, under **End of the day**. USPS comes to you for free, once a day and not on Sundays, when at least one box goes with Priority Mail or abroad. Put the others beside it. To call it off, tell USPS the number that you get.
- **USPS form for today.** On the page **Shipments**, under **End of the day**. The driver scans that one page in place of every box.

## When something comes back

The page **Returns** shows what is on the way back, what came back, what was refunded, and the replacements you sent. Press **Start a return** there, or open any order that went out. A **Return label** goes to the buyer. When the box is here, press **It came back**. Say how many are still good and how many are no good, and why. The good ones are counted on the shelf again right away. **Change it** puts a mistake right, and the count follows. The money goes back to the buyer in the store itself.

## Sending a replacement

Something was lost, broke on the way, was the wrong part, or wasn't in the box. Open the order under **Shipped**, press **Send a replacement**, say what went wrong and how many of each part go out again. It goes to the same address unless you type another one. After about a month the street is gone from an order, so then you type it in again.

The replacement waits under **To ship** with the first order's number and R1 behind it. It is packed, labelled and followed like any other order, its parts come off the shelf, and the buyer pays nothing. The store isn't told about it, because its own order is finished there. Your shipping emails go to the buyer as usual, where you have their address.

The button is in the **Inbox** too, beside the email of a buyer. There it also writes the answer for you to read and send.

As long as it has no label, **Don't send it after all** takes it back. **Reports** counts replacements by reason and takes off what they cost, and never counts them as sales.

## Shipping from more than one address

Under **Settings, Shipping** press **Add another address**, for a second building or somebody who ships from home. A name, phone or email that you leave empty is the same as at the main address.

From then on every order has **Ships from** beside it. Orders go from the main address until you pick another one there, for one order or for several at once, or a rule does it, like "When the store is eBay, ship it from Garage". The label, its price, return labels, the USPS form and the pickup all go by it. The Pack page and the filter on Orders can show the orders of one address by itself.

If you remove an address, the orders that wait there go from the main one.

### Stock at each address

With more than one address, a part shows **Where they are** under its count. Say how many are at the other address, and the rest is at the main one. What ships comes off the shelf of the address it goes from, and a delivery asks where the parts go.

**Settings, Shipping, Advanced** can send new orders from the address that has the parts, when the main one doesn't have all of them. What you or a rule picks stays. An order says when something isn't at its address, and where it is.

## Sending abroad

An order for another country, a US base abroad or an island like Guam needs a customs form. Home and the order say so, and there is no label before the form is filled in.

1. Open the order and press **Fill it in**.
2. For each part, say what it is in plain words, where it was made, what it's worth and its tariff code. There is a list for the usual appliances, and [hts.usitc.gov](https://hts.usitc.gov) has every code.
3. Type your name, and tick that it's all true. Only you can say that.

What you fill in for a part is there again the next time, but the tick never is. When the order changes, look at the form again.

The label comes as a PDF that opens by itself, because it can have up to four pages. Print them all. The label goes on the box and the other pages go in a pouch beside it. It's also in Downloads, and **Print again** brings it back. UPS, FedEx and DHL may want customs papers too, and those are saved the same way.

- USPS leaves the duties to the buyer. When you pay them, only the other companies give a price.
- More than $2,500 of one kind of goods needs an export filing in the US first, except to Canada. OpenShip can't do that one.
- Return labels only work inside the country.

## Where a parcel is

Shipped orders show whether the parcel is on its way, out for delivery, delivered, or has a problem. The app looks by itself every few hours and stops when it has arrived, or after 45 days. **Where is it** looks right away, and the button next to it opens the carrier's own page. The page **Shipments** can show only the ones with a problem, or the ones that haven't moved for 5 days.

If you sent something without a label from here, mark it as shipped and type in its tracking number. The app follows USPS numbers when USPS is connected and the parcel was sent with your own USPS account. For the others it opens the carrier's page.

## USPS directly

You don't need this to buy USPS labels. It shows USPS's own prices next to the others.

1. Open [Getting Started](https://developers.usps.com/getting-started) at USPS, and make a free USPS Business Account.
2. Under **My Apps**, add an app and accept its terms.
3. Copy the **Consumer Key** and **Consumer Secret** into OpenShip, under **Stores**.

USPS can also check addresses before you buy a label. It asks for a paid licence for that, so it is off until you turn it on under **Settings, Shipping, Advanced**. When USPS writes an address another way, you see both and pick one.

[What each shipping company gives a small seller](shipping.md) has the details.

## Voice

Press **Download** on the Pack page once. It gets about 260 MB, and after that everything you say stays on this computer.

| Say | What happens |
|---|---|
| Print labels | Prints for the whole group, or reads out the price first |
| Pay for the labels | Buys, right after a price was read out |
| Next one | Marks the group as packed and goes on |
| Skip this one | Leaves it for the end |
| Go back | Opens the group before |
| Pause, keep going | Stops and starts again. While paused, only words like "keep going", "unpause", "I'm back" or "go" work |
| Say that again | Reads it out once more |
| Change the weight to 2 pounds | Sets the weight. "That's wrong, change weight to 22 lbs", "make it 12 ounces", "it's 1 pound 4 ounces, not 2 pounds" and kilograms work too |
| Change the box to 14 by 10 by 6 | Sets the size of the box |
| Use the medium box | Takes one of your saved boxes, by its name |
| Use a bigger box, use a smaller box | Takes the next one. A smaller one only when it still fits |
| Back to the usual box | The app picks the box again |
| Undo that | Takes back the last weight or box that you said |
| Where are the mugs? | Finds a product or an order |
| How many are left? | Counts what is still to pack |
| What's the rate? | Looks up the price and reads it out. It buys nothing |
| What does UPS cost? | Says what that carrier asks, and buys nothing |
| What's the cheapest? What's the fastest? | Says it, and changes nothing |
| What does it weigh? What box is it? When is it due? | Answers. So do "who is it for?", "what did they pay for shipping?", "how many do we have?", "what's the SKU?" and "what's the part number?" |
| Print it again | Prints another copy of the same label |
| Add them | Puts new orders that came in on the list |
| Not now | Leaves them for another time |
| Use USPS | Changes this group to that carrier and reads out the new price |

A command only counts when it is all you say. "Skip this one" skips, and "did you skip lunch" does nothing. Two or three words are heard better than one.

The voice and the microphone turn on when you start packing. **Settings, Voice** switches that off.

A headset works best. With speakers, the app leaves its own voice out of what it hears.

**Changing something.** OpenShip answers with what it did, like "22 pounds." or "The 14 by 10 by 6 box." It counts for everything with the same things in it, as when you type it. A price that was read out before is dropped, so nothing is ever bought for the old weight: ask for the rate again, or say "print labels". A box can weigh 70 pounds at most. When OpenShip doesn't know how big the parts are, it can't tell whether a smaller box fits, and asks you to name one.

**You can say**, the line at the top of the Pack page, shows what makes sense at this moment. Press one to do it. The weight in it is only an example, so that one takes you to the box to type it in. On a phone the line moves sideways. **All of them** opens the whole list. **Change this page** hides the line, and the other monitors show the same words under **What to say**.

**All of them** on the Pack page lists every command and question, with a search. It is also under **Settings, Listening**, and on a phone under **More**.

### Turning words off

**Settings, Listening, Advanced, Words it listens for** lists every phrase it acts on. Press one to turn it off, or turn off a whole command. It then does nothing when you say it, and the buttons on the page still work. One with a number in it, like "change the weight to 2 pounds", counts for every number. You can turn it on again at any time.

### Microphone and speakers

The first time you open OpenShip, a short setup goes through this with you. **Settings, Updates and data, Run the setup again** opens it once more.

Under **Settings, Listening**, every microphone has a bar that shows what it hears right now.

- **Find my microphone** listens with all of them while you say one sentence, and picks the one that hears you best. It says why. A quiet microphone can win too, because OpenShip turns it up.
- **Lock this microphone** means that no other one is ever used. When it is unplugged, OpenShip says so and waits, and goes on by itself when it is back. Without the lock, another microphone steps in when yours is gone or gives no sound for eight seconds, and yours takes over again when it is back.
- **Microphone boost**, under **Advanced** there, is automatic. Pick a fixed amount if that suits your microphone better.
- **Speakers**, under **Settings, Voice**: press one to use it, and it says a sentence. When they are unplugged, OpenShip reads out on others and says so.

All of this counts right away, also in the middle of packing, and so do another voice, its speed and the volume. OpenShip remembers what you picked after a restart, also when Windows changes its own choice.

**Try it out**, on the same page as the microphone, shows what OpenShip hears, what it would do, and how long it took from your last word. It never touches an order.

If no microphone hears anything, Windows may keep desktop apps away from it. OpenShip then says so and has a button that opens the right page. Turn on **Let desktop apps access your microphone** there.

### Other voices

Under **Settings, Voice**, press the arrow next to a voice to listen, and press its name to pick it. They sit in three tabs: **This computer**, **Fish Audio** and **Others**. In each of them women and men have a heading of their own. When a voice doesn't say which it is, it stands under **Not sorted yet**, and you put it in its place with **Woman** or **Man**. There are four ways to get more.

- **Get 8 that sound more like a person** downloads them, about 350 MB. They run on your computer. They take a little longer to begin than the quick ones, but the next group is always prepared ahead.
- **Add from a file** takes any [Piper voice](https://huggingface.co/rhasspy/piper-voices/tree/main/en) in English. Download its `.onnx` and `.onnx.json` files into one folder, and pick the `.onnx` file. Its MODEL_CARD says what it may be used for, and some are not for business.
- **Fish Audio** has thousands, with a free [key](https://fish.audio/app/api-keys) of your own. Make one there and copy it right away, because the whole key shows only once. It starts with `sk-fish-`, and it has to be allowed to make speech (`tts:write`) and to read voices (`models:read`). Paste it in that tab. It's checked, and then it connects by itself and shows popular voices. Press the arrow to listen and the name to use it, pick women or men and a style such as Calm, search, or paste the link of a voice. The free model costs nothing and has limits on fair use, but Fish Audio's terms allow free use for personal things only. For your shop, pick the paid model. It costs 15 dollars for each million letters. People under 18 need a parent's permission there.
- **Others** does the same with ElevenLabs or Cartesia. Both use up credits of your plan there, and neither allows business use on its free plan. An ElevenLabs key has to be allowed to read voices and to use text to speech.

Prices and terms are from December 2026. Look at each site before you count on them.

With an online voice, what to pack is sent to that service to be read out. A sentence with a buyer's name, address or order number is never sent. A voice on your computer says it. The same voice steps in when an online one takes longer than a few seconds to begin. After three times in a row, the voice on your computer takes over for five minutes, and the Pack page says why. If the online one is only slow, it still makes the sentences that come next, so you often hear it anyway.

Sentences are kept on your computer, up to 200 MB, so that the same words start at once the next time and aren't paid for twice. Those about a buyer are not kept.

The quick voices are Supertonic 3 (MIT license) and the eight others are Kokoro (Apache 2.0). Both may be used for business. The list of how words sound comes from Misaki (Apache 2.0).

### When Fish Audio doesn't answer

Open **Settings, Voice, Fish Audio** and press **Test Fish Audio**. It checks one thing after the other and shows each as a line: the internet address, your key, whether the key may make speech, what it costs, the voice, a test sentence with how long it took, and your speakers. The first line that is wrong says what to do. **Copy what happened** copies it as text. Your key isn't in it.

- **It doesn't know the key**: the key is incomplete or was deleted there. Press **Change the key** and paste a new one. The old key stays until the new one works.
- **The key isn't allowed to make speech**: make a new key there with `tts:write`, and with `models:read` so that voices can be looked up. A **Classic** key may do both.
- **No credit**: Paid needs API credit. Credit for the app on their website doesn't count. A key can have a limit on spending of its own too.
- **Nothing came back in time**: the free model is the same one, without a promise on how fast it is. OpenShip asks a second time by itself. It never changes from Free to Paid.
- **It can't be reached, or a web page came back**: a firewall, an antivirus program, a VPN, a web filter or the sign-in page of a Wi-Fi is in the way.

Under **Key and connection** you see the last four characters of your key. **Forget the key** takes it off this computer and keeps your list of voices for the next key. **Start over with Fish Audio** also removes the voices you added, the model you picked and the sentences that were kept. A voice on your computer reads from then on. Neither changes anything in your account there. For ElevenLabs and Cartesia, **Change the key** and **Forget the key** are under **Others, Add or change**.

## New orders while you pack

When orders come in during packing, the Pack page says how many, and how many match the group on the table. The voice says it once. Say **add them** or press the button, and they go on the list: matching ones into the group, as long as it has no labels yet, and the rest at the end. If a price was already read out, it is dropped, and you ask for a new one. Say **not now** to leave them under Orders.

When a buyer cancels, the order leaves the list, and the voice tells you not to send it.

## How much it says

**Settings, Voice, How much it says** goes from only what is in the box and for how many boxes, up to part numbers, weights and how many orders are left. The page shows what each step sounds like. With the first two, OpenShip also stays quiet when it hears something that it doesn't understand. A price, and an order that was cancelled, are always said.

## Mockup mode

A made-up shop to try things in. The first setup offers it at its end, and **Settings, Advanced** switches it on and off. While it is on, only made-up orders and parts are shown. Your own stay as they are, and come back when you turn it off. Labels only come out on the screen, nothing costs money, and no store hears of it.

Under **Stores**, new orders can come in like on a real day: one, five, a rush of 20, or one every so often until you press **Stop**. Now and then one has a problem, such as a part that is out, a missing address, no weight, or a buyer who cancels.

## Reports

- **Money** compares with the same number of days before, once orders here go back that far. What is left counts only orders where every part has a cost. Costs are filled in under **Products**.
- **Fees** are empty until you fill in your percentage for each store under **Settings, Stores, Advanced**. There is a place for a fixed fee on each order too, like 30 cents. Then you also see what is left after fees.
- **To order**, under Products, goes by the last 90 days, or by all there is once that is 14 days. It takes off what waiting orders need. A part that sold once shows up only when it is out.
- **Packing speed** runs from one **Next** to the following one. Breaks of more than 20 minutes don't count.
- **Shipping** knows how long parcels take only for the ones it can follow.

Press a part, type, brand, store or carrier to see its orders.

## QuickBooks

Under **Reports, QuickBooks** you make a file with your sales for QuickBooks Online. You don't need a developer account or a link for it.

1. Pick the first day, and one entry for each day or for each month.
2. Type your accounts just as they're called in QuickBooks. QuickBooks can't make new ones from the file. The names already there are the ones a new company starts with.
3. Press **Make the file**. It goes to Downloads.
4. In QuickBooks, press the gear, then **Import data**, then **Journal entries**. Pick the file and MM/DD/YYYY.

- An order counts on the day it ships, and goes in once that day or month is over.
- OpenShip remembers what went into a file, so no order goes in twice. If one is refunded or changed later, the next file takes that back.
- If you didn't use a file, press **I didn't use it** right after making it, and its orders go into the next one.
- The amount is what the buyer paid, with any shipping and tax the store counts in it. What a store keeps as its fee shows in QuickBooks when you match its payout.
- Postage and the cost of your parts are off until you tick them. Leave postage off if QuickBooks already gets it from your bank or card.

QuickBooks Desktop doesn't take this file.

## Settings

Each page of Settings starts with what most people change. The rest is at the end of the page, under **Advanced**. The search looks through everything.

A round **i** beside a word explains it. Press it, or keep the mouse on it for a moment. Warnings, prices and limits are always in sight.

## Sizes and motion

Drag the gap beside the side bar, or the one between two panels, to make them wider or narrower. The voice on the Pack page and the answer in the Inbox can be made higher the same way. A drag starts after a few pixels, so a press never moves anything, and Esc calls it off. A very narrow side bar shows only its pictures. Press a gap twice to put it back, or use **Put them all back** under **Settings, Look, Advanced**. With the keyboard, the arrow keys do the same.

**Move things softly**, on the same page, turns the motion off.

## Colors

The app has two colors, and the backgrounds stay gray. The first is for buttons, where you are and what is done. The second is for what waits for you. The charts are made of the same two. Red only stands for something that went wrong.

Each layout of the Pack page has a pair of its own, and picking a layout changes the whole app with it. To keep one pair whatever the layout, pick it under **Settings, Look**. **Your own** has two sliders for light mode and two for dark mode, and fields for codes like #1b7044.

## On a small computer

OpenShip is made to run on a computer with 2 slow processor cores and half a GB of memory to spare, with the voice on. The voice files stay on the disk, and Windows lends the app only the parts it is using.

## Monitors and phone

**Scan a part** with a bar code scanner while you pack, and the app checks that it goes in this box. Scan a packing slip or a label, and the page goes to the group with that order. A part number, a UPC or your own SKU all work. When it is another part, the app says which one. You can also type the number.

**Monitors** on the Pack page shows how your monitors stand. Press one and pick what goes on it: the board, the group on the table, what comes next, what isn’t printed yet, what is printed or packed, how far you are, or what to say. **Now and just packed** has this order and the last one side by side, with a photo, the weight and the box, in letters that read from across the room. Up to four things fit on one, side by side or stacked. An upright monitor stacks them by itself. **Size of words** and **Colors** are for that monitor alone. **Show the numbers** puts a big number on each one, so you know which is which. **Add a window** gives you one that you can drag anywhere. F11 fills the monitor, and Esc goes back to a window.

**Orders left** is one big number: everything that still has to be packed, from every store. An order whose label is printed still counts until it's in its box. Under the number stand the late ones, the ones due today, the ones on hold, and how many each store has. It shows before packing starts too, and goes down as you pack.

**Changing a screen.** Move the mouse on it and press **Change this screen**, or press **Change it on the screen** under Monitors. A panel opens beside it. Drag one part onto another to swap them, and drag the line between two to make one bigger. Every part can be made larger or smaller, or taken off. Most have a heading you can change, and boxes to tick for what they show, like the photo, the SKU, the weight and box, or who it’s for. **Just the number** leaves nothing but the count, for a screen that is far away. **Ready-made** has whole screens to start from. Everything is kept right away, and **Usual sizes** puts the sizes back.

**At the end of a list** you see how it went: orders an hour, how long it took, and what a label cost on average. **Settings, Orders and packing, Go to the next one after the label** counts a group as packed once its labels are printed, and the next one comes up by itself.

**Short names.** A SKU like `2PK-WP-341241-BELT` is long to read and to say, so **Now and just packed** calls it 2PK 1241: how many are in the pack, and the end of the number. When two parts on the list would end the same, both get more of their number, so they never look alike. **Settings, Voice, Advanced, How it calls a part** has the voice use these names too.

**The box.** Every group shows the box it goes in, with its size and a drawing, before anything is weighed. It's the one you used for the same things before. Otherwise, when every part has a size under Products, it's the smallest of your saved boxes that they fit in. Until then it's your usual box. Once there is a price it can be another one that costs less to send. Press it to use another one, and that is remembered for everything with the same things in it. Ask "what box?" to hear it.

**What is printed and what isn’t.** The list beside the group has three parts, each with its count. **Not printed yet** comes first and still needs labels. **Printed** has its label and waits to be packed. **Packed** is one line that opens when you press it. Every row says how many boxes, which part, where it is and who it’s for. Press one to go there. The Board on the Pack page and on other monitors has the same three.

**Change this page** on the Pack page opens a panel beside it, and the page changes while you press. **Layout** has nine pictures to pick from: Standard, Big, Photo, Steps, Checklist, Slip, Buyers, Small and the Board. Below it are the size, what the page shows, which buttons there are, where the list stands and how it is sorted, and which group comes first. **Put it back to normal** undoes all of it. **Done** or Esc closes the panel. On a narrow window the panel takes the place of the list, and on a phone it fills the screen. It opens before you start too, with your own orders as an example.

Before you start, **Or only** packs just what is due by tomorrow, the orders with one part, or one store.

**Settings, Devices** has everything that is connected: your phone, the printers, a scale, monitors, sound and a bar code scanner. Each one says whether it works. Tick **Show Devices in the side bar** there, under **Advanced**, to get a page of its own for it.

**Connect a phone** shows a code right on that page. Point the phone's camera at it. The phone has to be on the same Wi-Fi, and Windows may ask whether to allow OpenShip on private networks. The list under the code says who is connected.

**Without the code:** the Android app finds the PC by itself and shows its name with a **Connect** button. On any other phone, type the short address under the code into the browser. Either way the PC asks first: it shows a number, and the phone shows the same one. Press **Let it in**. When the router gives the PC a new address, the app finds it again. **Find this PC by themselves** turns all of that off, and then only the code works.

The code opens all of OpenShip in the phone's browser, on an iPhone, an Android phone or a tablet. To keep it on the home screen, use **Add to Home Screen** in the browser's menu. The address under the code does the same on another computer.

If the phone can't open it, press **My phone can't open it** under the code on the PC. That lets devices on your own network through the Windows firewall. Windows asks you first.

**Run the shop on the phone alone.** The Android app doesn't need a PC. Press **Run my shop on this phone** on its first page. Orders, products, stores, postage and packing are all there, and everything stays on that phone. Labels open in the phone's own print window.

**Move it to a PC later.** Install OpenShip on the PC and pick **My shop is on my phone** on its first page. It shows a code. On the phone, open **More**, press **Move to a PC**, and scan it. Orders, products, photos, keys and settings go over your own Wi-Fi, locked with a secret that is only in the code. If that PC already has a shop, it asks first and keeps a backup. From then on the PC runs the shop, and the phone is linked to it.

**Talk through the phone.** In the OpenShip app for Android, press **Scan the code**, and then **Talk through this phone** on the Pack page. The phone is then the PC's microphone and speaker. The PC does the listening, so it needs its voice files, and nothing leaves your own Wi-Fi. It stops when you leave the app. Browsers don't allow the microphone over a link like this, so on an iPhone you press the buttons, and the phone can read out what to pack.

What you say into the phone can do everything except pay. **Settings, Devices, Advanced, Pay for labels by voice** changes that.

The real work stays on the PC, so OpenShip has to be open there. From another device you can look at everything, pack, print a label again, change products, counts and places, put orders on hold and write notes. Buying labels, connecting stores, importing, updates and most settings are only on the PC. Colors and sorting are kept on each device.

The link inside your network isn't encrypted. That is why buyers' streets, ZIP codes and phone numbers stay on the PC. **Settings, Devices, Advanced** can let them through, but then someone else on the same Wi-Fi could read them. Names and towns are shown.

The link stays the same until you press **Turn the link off**, also after a restart. Whoever has the address can use it, so only give it to people you trust. If you lose a phone, turn the link off and link again: the new link has a new address. If the PC's own address changes, the Android app finds it again, and a browser needs the code once more.

The browser preview and the made-up shop in the Android app save nothing. They can talk and listen too, with the speech service of the phone or the browser: start packing, and say "print it". That service may send what you say to its maker. OpenShip on the PC does it all by itself.

## The helper

The app understands its commands and plain questions by itself. For the rest you can add Grok, ChatGPT or Gemini with your own key, or a small model on your own computer through [Ollama](https://ollama.com/download) or LM Studio. A model of 1 to 3 GB is plenty. Commands never wait for it.

## Other programs

**Settings, Advanced, Other programs.**

**Telling.** OpenShip sends a message to one https address when an order comes in, ships or comes back. In Zapier pick **Webhooks, Catch Hook**, in Make pick **Webhooks, Custom webhook**, and paste the address they give you. It sends a test first. A service that is down gets its messages later.

```json
{ "event": "order.shipped", "sent": "2026-12-30T12:00:00Z",
  "order": { "id": 12, "number": "1042", "store": "shopify", "status": "shipped", "total": "44.95",
    "lines": [{ "part_number": "W10536347", "sku": "", "name": "Washer drain pump", "options": "", "count": 1, "price": "42.50" }],
    "label": { "carrier": "USPS", "service": "Ground Advantage", "tracking": "9400...", "cost": "5.40" } } }
```

The events are `order.new`, `order.shipped`, `order.returned` and `test`. The buyer's name and address only go along when you tick that. The header `X-OpenShip-Signature` holds `sha256=` and the HMAC of the message with your secret.

**Asking.** A program on your network can ask OpenShip, while phones can connect. Make a key and send it along:

```
curl -H "Authorization: Bearer YOUR_KEY" http://192.168.1.20:8717/api/orders?status=ready
```

- `GET /api/orders?status=` with ready, hold, shipped or cancelled
- `GET /api/parts`
- `POST /api/orders` with `buyer` (name, street1, city, state, zip, email), `lines` (part_number, count, price) and, if you like, number, shipping, service and note
- `POST /api/count` with `part_number` and `count`

It can't buy labels. Your network isn't encrypted, so use it only on a network that you trust.

## People

Does somebody else pack with you? Under **Settings**, **People**, press **Add people** and start with yourself. You need a PIN. Then add the others and pick what each may do:

- **Everything.**
- **Packing and buying labels.** They see Orders, Pack, Shipments, Returns and Products.
- **Only packing.** The same, without buying labels.

OpenShip then asks who's there when it opens, and shows the name at the bottom left. Press it to switch. Each order remembers who packed it, and Reports adds it up.

This keeps people apart who share a PC. It's no lock against somebody who knows their way around Windows. A linked phone can never buy labels or change settings, whoever is there.

Forgot your PIN? Close OpenShip, press the Windows key and R, and start it once with `--forget-people` after its name. The list of people is empty then, and everything else stays.

## Your data

Everything is on your computer: `%APPDATA%\io.github.ferrarogage.openship`. Keys are in your system's password store.

## New versions

OpenShip looks for a new version when it starts and then every hour. When there is one, a note in the corner says so. Finish your work first: the new version goes in when you press **Restart now** or close the app, and your list stays. The Android app does the same when you leave it. **Settings, Updates and data** turns this off.
