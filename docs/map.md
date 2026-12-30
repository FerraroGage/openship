# Where everything lives

One home for each thing. "Was" is where it stood until 0.23, "is" where it stands now. Where only one place is named, it stayed. The names of the screens are in `ui/`: `V` are pages, `D` windows, `A` presses.

| Home | What is there | Was |
|---|---|---|
| **Home** (`widgets.js`, `home.js`) | Widgets in an order and size of one's own: new orders with a big photo, to pack, orders left, due, stores, on hold, messages, notes, parcels with a problem, returns, running low or what is left to set up, to do now, today, sales, labels, packed, frequently sold, needed most, own notes, clock, quick buttons | A fixed page. The counts of orders also stand in the left column of Orders, those of parcels in Shipments, the best parts in Reports |
| **Orders** (`orders.js`, `columns.js`) | Left column: To ship, On hold, Shipped, Cancelled, ready-made and own views, stores. Above the list: filters, sorting, columns, and what is done with picked orders. Views Simple, Medium, Most. New order, a file from a store, pick list, one box for several orders, scanning a slip | Tabs, a row of saved filters, and the buttons in the panel on the right |
| The picked order | Items, Notes, Tags, Buyer, Shipping, Returns and replacements, Money, More, then the price and the button that stays in sight. Splitting, holding, customs, cover, signature, one-tap choices, serial numbers, address in doubt, tracking, emails to the buyer | The same things in another order |
| **Pack** (`pack.js`, `board.js`, `looks.js`) | Packing by voice or by hand, the board, layouts of the page, the monitors, what you can say | |
| **Shipments** (`shipments.js`) | Every parcel by where it is, tracking numbers, what labels cost, the USPS form for today, USPS pickup, the price of a box | Orders, Shipped, behind the filter and the three dots; Home |
| **Returns** (`shipments.js`, `returns.js`, `resends.js`) | Waited for, came back, refunded, replacements. Start a return, return labels, back on the shelf, send a replacement | Buttons on a shipped order, with no list of their own |
| **Products** (`products.js`, `shelf.js`, `front.js`) | List, Places, To order, Deliveries, Count, eBay drafts. A part's own page, kits, photos, labels, spreadsheets, selling on a store | To order was in Reports |
| **Buyers** (`buyers.js`, `hand.js`, `blocked.js`) | Everybody who bought, address book, blocked buyers | A window behind the three dots; two blocks in Settings |
| **Inbox** (`inbox.js`, `news.js`) | Emails from buyers, everything else, your own emails to buyers | |
| **Reports** (`reports.js`, `books.js`) | Money, sales, best and worst parts, not sold, types, brands, stores, times, packing speed, shipping, refunds, QuickBooks | |
| **Stores** (`stores.js`, `stock.js`, `link.js`) | Stores, your website, postage, carriers, stock counts | |
| **Devices** (`devices.js`) | Phone, printers, scale, monitors. In the side bar only when switched on, otherwise a page of Settings | |
| **Settings** (`settings.js`) | Shipping, rules, slip, orders and packing, voice, listening, stores, products, emails, people, look, updates, data, trash, helper, other programs | |
| On every page | Who is there, a new version, search, F1 for the keyboard, the camera for bar codes, the first setup | |

On phones the bar at the bottom has Home, Orders, Pack, Products and More. More holds the rest.

## For people who come from ShipStation

| There | Here |
|---|---|
| Insights | Reports, and today on Home |
| Orders: Awaiting Shipment, On Hold, Shipped, Cancelled | Orders: To ship, On hold, Shipped, Cancelled |
| Awaiting Payment, Pending Fulfillment | Not needed: orders come in once they are paid, and nobody else ships them |
| Views, Stores | Views and Stores in the same column |
| Tag, Assign, Hold, Other Actions | Tag, Assign, Hold, More, above the list |
| Update Rates, Create Label | Get the price, then Buy and print, under the picked order |
| Columns | Columns, above the list |
| Shipments: In Transit, Delivered, Delivery Exception, End of Day | Shipments: On its way, Delivered, Problem, End of the day |
| Returns | Returns |
| Products, Inventory, Purchase Orders | Products: List, Count, To order, Deliveries |
| Customers | Buyers |

## What can be dragged

Rows of the side bar (**Change this side bar**), columns and their widths, and the gaps between panels. A drag starts after 5 pixels, a line shows where it lands, Esc calls it off, two presses put it back, and the arrow keys do the same on a grip that has the focus.

Only after **Change this page** (`areas.js`): the widgets on Home and their size, the sections of a picked order, the panels of Reports, and the sections on the page of a part. The last two and the picked order can hide parts as well.

Not on the lists of Orders, Shipments, Returns, Buyers and the Inbox, because the list has to be where the eye looks for it, and columns can be moved there already. Not on Stores, Devices and Settings, because the help says where things stand there. The Pack page has layouts of its own.

## Part numbers

One setting, `partShow`, for every place where a part number stands big: Home, the list of orders, the picked order, the Pack page and the other monitors. It is picked under Settings, Products, and in the panels of Home, Pack and the picked order.
