# Shipping companies

What a small seller can get from each company, and what this app does with it. Looked up on December 29, 2026. Prices and rules change, so follow the links before you rely on them.

## In short

- **Labels, prices and tracking** come through [Shippo](https://goshippo.com). You need no account with USPS, UPS or FedEx for that.
- **USPS directly** is an extra. It adds USPS's own prices to compare, and tracking for parcels sent with your own USPS account. It is free, apart from the address check.
- **UPS and FedEx directly** are not in the app. Their prices come through Shippo.

## What Shippo gives

| What | Without your own account at the carrier? | Cost |
|---|---|---|
| USPS prices and labels | Yes | The postage |
| UPS prices and labels | Yes, if Shippo offers it to you. You accept UPS's terms on Shippo's website once | The postage. UPS can add charges later when a weight or size was wrong |
| FedEx prices and labels | Often. Shippo decides, and may want to check your shop first | The postage |
| DHL Express | Yes, for parcels going abroad | The postage |
| Tracking of labels bought there | Yes | Nothing |
| Tracking of other numbers | Yes | 2 cents a number, so the app doesn't do it |
| Address check | Yes | Shippo's pages disagree. The price list for the API says 2 cents for each US address, and the page about the plans says free. So the app doesn't use it |

The first 30 labels a month are free, and then each one is 7 cents on top of the postage.

If UPS or FedEx prices don't show up, open **Carriers** on Shippo's website and look whether they are turned on.

Sources: [API prices](https://goshippo.com/pricing/api), [plans](https://support.goshippo.com/hc/en-us/articles/360003855652-Shippo-Subscription-Plan-Overview), [carriers](https://docs.goshippo.com/carriers/carrier-capabilities), [carrier accounts](https://docs.goshippo.com/carriers/carrier-accounts), [UPS through Shippo](https://support.goshippo.com/hc/en-us/articles/360049250351), [FedEx through Shippo](https://support.goshippo.com/hc/en-us/articles/11496314789275-FedEx-FAQ-s), [tracking](https://docs.goshippo.com/tracking/tracking), [address check](https://docs.goshippo.com/addresses/address-validation).

## USPS directly

You need a free USPS Business Account and an app in the [USPS Business Portal](https://developers.usps.com/getting-started). The app gives you a Consumer Key and a Consumer Secret. The old Web Tools stopped on January 25, 2026.

| What | Can a small seller use it? |
|---|---|
| **Prices** | Yes, free. It gives the published prices. The app asks for the commercial ones and shows what USPS calls them. You can't buy at these prices here |
| **Tracking** | Only for parcels sent with your own Mailer ID, since April 1, 2026. You accept new terms in the portal, and then it stays free. A label from Shippo carries another Mailer ID, so expect USPS to refuse it. The app follows those through Shippo |
| **Address check** | It costs money since August 1, 2026. You need a signed licence and a funded USPS payment account. Others who read USPS's price sheet say $10 a month for up to 2,000 checks. USPS keeps the sheet in a PDF that could not be opened for this page, so check it there. In the app the check is off until you turn it on |
| **Labels** | Not in this app. USPS wants you enrolled in USPS Ship, with an Enterprise Payment Account that it takes the postage from |

A new key may ask about 60 questions an hour, all kinds together. That number comes from others, because USPS's own page only says that there is a limit. The app stops at 55, and it only compares USPS's prices for five orders or fewer at a time.

New keys only get the newer tracking, version 3.2. The older one goes away on July 31, 2027. The app uses the newer one.

Sources: [USPS API access](https://www.usps.com/business/api-access.htm), [getting started](https://developers.usps.com/getting-started), [list of APIs](https://developers.usps.com/apis?page=2), [questions and answers](https://developers.usps.com/faq), [USPS's examples](https://github.com/USPS/api-examples), [address price sheet, August 13, 2026](https://postalpro.usps.com/Addresses_API_Tech_Sheet). Not from USPS: [address prices](https://address.cc/usps-address-api-alternatives/), [the hourly limit](https://revaddress.com/blog/usps-api-access-control-april-2026/), [how to ask for tracking and prices](https://freightapis.dev/guides/usps-api).

## UPS directly

You make a UPS account and an app on the [UPS developer page](https://developer.ups.com/), and get a client ID and secret. Published prices are the usual answer. Your own lower prices need your UPS account number, proven with a recent invoice. That page could not be opened for this one, so this comes from an [older UPS guide](https://filexfer.ups.com/assets/resources/webcontent/en_GB/ups-dev-kit-user-guide.pdf) and a [guide by others](https://www.17track.net/en/blog/how-to-get-ups-api-access-and-make-your-first-request).

## FedEx directly

You need a FedEx account with a nine-digit number, which is free to open, and a project on the [FedEx developer page](https://developer.fedex.com/api/en-us/get-started.html). A real key needs at least one account number linked. To print labels, FedEx checks printed test labels first and takes about three business days. Sources: [help page](https://developer.fedex.com/api/en-ca/support.html), [steps for shippers](https://developer.fedex.com/api/en-br/get-started/shipper.html).

## What the app does

- It asks for every carrier's price at once. It picks the preferred carrier, USPS at first, unless another one is cheaper by more than 50 cents. Both are under **Settings**. With **Fastest**, only services that are just as quick are compared.
- Picking another price gives it a new number, and the old one can't be bought any more. Nothing is bought without a yes.
- It looks for each parcel every 4 hours, never more often than every 2, and stops when it is delivered or after 45 days.
- It never changes an address by itself. It shows both, and you pick.

## Adding a company

`src-tauri/src/carriers.rs` has a small trait, `Service`, with prices, tracking and an address check. Shippo (`ship.rs`) and USPS (`usps.rs`) both fit into it. For UPS or FedEx, write one file like `usps.rs`, add it to `SERVICES`, and give it a row in `carriers_now` and `carrier_link` in `parcels.rs`.

Buying labels from USPS would go into `usps.rs`: a payment authorization, then `/labels/v3/label`. It has to follow the same steps as in `ship.rs`: write down what is being bought before any money moves, and look it up when no answer comes.
