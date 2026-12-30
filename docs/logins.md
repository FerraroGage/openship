# Logging in to a store

What each store offers for “just log in”, what OpenShip does with it, and what somebody would have to register first. Looked up on December 30, 2026, in the companies' own pages. Rules change, so follow the links before you rely on them.

## In short

- **WordPress with WooCommerce: a real log-in.** Type the website's address, log in there, approve. Nothing has to be registered and nothing is copied.
- **eBay and Etsy: one set-up, then a log-in.** The seller makes an app of their own at the store once and copies its keys. After that the browser comes back to OpenShip by itself, and no address has to be pasted.
- **Everybody else: keys, as before.** Their log-ins need a secret that belongs to the maker of the app.

## Why there is no button for every store

A store that lets an app in wants to know which app it is. Most want a **client secret** for that, each time. OpenShip's code and its builds are public, so a secret in them would be everybody's. None of the stores below documents a log-in that does without one: Etsy has PKCE, which is made for that, and still wants the shared secret with every other question.

So a button for everybody takes a small server that belongs to the maker of OpenShip, holds the secret and adds it. There is none today.

## Store by store

| Store | A log-in for apps? | What the maker registers once | Cost and review | Secret? | Where the browser may be sent back | PKCE |
|---|---|---|---|---|---|---|
| **WooCommerce** | Yes, through WordPress's application passwords | Nothing | None | No | `http://127.0.0.1` since WordPress 7.0. Before that only https or an app's own scheme | No |
| **eBay** | Yes | A free developer account, a Production keyset, a RuName, and an answer about deleted accounts | Free. A check, also free, for more calls | Yes, for every pass | What stands in the RuName. eBay's page doesn't say what it takes. Others report that it refuses localhost | Not mentioned |
| **Etsy** | Yes | A personal app, then commercial access | No fee is named. Etsy reviews both | Not to log in, but with every other question | https, letter for letter. The quick start shows `http://localhost`, the reference says that only https works | Required |
| **Shopify** | Yes | An app with public distribution. One with custom distribution is for one shop | A one-time fee for the App Store, and a review | Yes | An address that the app has listed. Their page doesn't say whether it may be on this computer | Not mentioned |
| **Amazon** | Yes | A public developer profile and an app in the Selling Partner Appstore | No yearly fee, Amazon dropped that plan. Reviews of the business and of security, because orders have addresses in them | Yes | An address that the app has listed | Not mentioned |
| **Walmart** | Yes, for approved Solution Providers | A Solution Provider account and an app | No fee is named. A call, a demonstration and a review | Yes | An address that the app has listed | Not mentioned |
| **BigCommerce** | Yes, when a shop installs the app | A Technology Partner account and an app | $99 for the review and the listing | Yes | https, open to the internet | Not mentioned |
| **Squarespace** | Yes | An app under Developer Apps, with links to terms and a privacy policy | No fee is named. A review ends its demo mode | Yes | An address that the app has listed. The log-in ends after 7 days without use | Not mentioned |
| **Wix** | Yes, when a site installs the app | An app at Wix | Not found in their pages | Yes | https, and no localhost once the app is out | Not mentioned |
| **Shippo** | Yes, for partners | An agreement with their sales team | They don't say | Yes | An address that Shippo sets up | Not mentioned |

Sources: eBay [consent](https://developer.ebay.com/api-docs/static/oauth-consent-request.html), [RuName](https://developer.ebay.com/api-docs/static/oauth-redirect-uri.html), [token](https://developer.ebay.com/api-docs/static/oauth-auth-code-grant-request.html), [account and cost](https://developer.ebay.com/develop/guides/sell/get-started-with-ebay-apis), and a [forum question about localhost](https://community.ebay.com/t5/eBay-APIs-Talk-to-your-fellow/RuName-eBay-Redirect-URL-name-Not-allowing-localhost-as-quot/td-p/33588688) that nobody from eBay answered. Etsy [authentication](https://developer.etsy.com/documentation/essentials/authentication/), [quick start](https://developers.etsy.com/documentation/tutorials/quickstart/), [kinds of access](https://help.etsy.com/hc/en-us/articles/360025870013-How-to-Use-Etsy-s-API). Shopify [log-in](https://shopify.dev/docs/apps/build/authentication-authorization/access-tokens/authorization-code-grant), [distribution](https://shopify.dev/docs/apps/launch/distribution). Amazon [log-in](https://developer-docs.amazon/sp-api/docs/website-authorization-workflow), [public developers](https://developer-docs.amazon/sp-api/docs/register-as-a-public-developer), [fees](https://developer.amazonservices.com/cancellation-of-sp-api-fees). Walmart [log-in](https://developer.walmart.com/us-marketplace/docs/oauth-20-authorization), [review](https://developer.walmart.com/us-marketplace/docs/app-registration-and-approval-process-for-publishing-to-app-store). BigCommerce [log-in](https://docs.bigcommerce.com/developer/docs/integrations/apps/guide/auth), [fee](https://docs.bigcommerce.com/developer/docs/integrations/apps/guide/publishing-apps). Squarespace [log-in](https://developers.squarespace.com/oauth), [apps since July 27, 2026](https://developers.squarespace.com/changes/self-service-oauth-credential-management). Wix [authentication](https://dev.wix.com/docs/build-apps/develop-your-app/access/authentication/about-authentication), [installing from outside](https://dev.wix.com/docs/build-apps/launch-your-app/app-distribution/install-your-app/about-the-external-install-flow). Shippo [OAuth](https://docs.goshippo.com/o-auth-integrations/o-auth).

## WordPress

WooCommerce has a page of its own for this, [`/wc-auth/v1/authorize`](https://developer.woocommerce.com/docs/apis/rest-api/authentication/). OpenShip can't use it. The shop's own server sends the new key to an address, and that has to be https and reachable from the internet, so never a computer at home. A server in the middle would see everybody's keys.

WordPress itself has [application passwords](https://make.wordpress.org/core/2020/11/05/application-passwords-integration-guide/), and that is what the button uses. WooCommerce's own phone app [logs in with them too](https://woocommerce.com/document/troubleshooting-store-credentials-login-issues-on-the-woocommerce-mobile-app/). The browser brings the password straight to OpenShip on the same computer. It never goes over the project's website.

- It needs WordPress 7.0 or newer, which [takes an address on this computer](https://core.trac.wordpress.org/changeset/62096) to go back to, and a website with https. On an older one WordPress says that the address isn't secure. Use a key there.
- Log in as an administrator or a shop manager. The password may do in WordPress whatever that person may, which is more than a WooCommerce key. Someone who wants less makes a user with the role **Shop manager** for it.
- Disconnecting makes OpenShip forget the password. To end it at the website too, remove **OpenShip** under **Users**, **Profile**, **Application Passwords**.
- Wordfence and other plugins can switch application passwords off. Then use a key.

## How the browser comes back

OpenShip opens a port on 127.0.0.1, which only this computer can reach, and picks a random word for this one log-in. The port is closed after the right answer, when the window is closed, or after five minutes. An answer with another word is turned away. Nothing of it is written down.

eBay and Etsy get `https://ferrarogage.github.io/openship/signed-in.html` as the address to go back to. That page is [in this folder](signed-in.html). It reads the port from the front of the word, passes the answer on to `http://127.0.0.1`, and sends nothing to anybody else. GitHub, which serves the page, sees its address like that of any page, with the store's one-time code in it. The code is worth nothing without the secret at eBay, or without the proof that only OpenShip has at Etsy.

**The page is only there once GitHub Pages is switched on** for the project. Until then the browser ends on “not found”, and the address of that page can still be copied and pasted into OpenShip.

## “Log in with eBay” for everybody

The code is ready for it, and the button stays hidden until all three of these are set for the build, under **Settings**, **Secrets and variables**, **Actions**, **Variables**. None of them is a secret.

| Name | What it is |
|---|---|
| `OPENSHIP_EBAY_ID` | The App ID of a Production keyset |
| `OPENSHIP_EBAY_RU` | Its RuName, with the page above as the accepted address |
| `OPENSHIP_EBAY_TRADE` | The https address of the maker's own small server |

That server gets a form at `/ebay`, the same one that eBay's `/identity/v1/oauth2/token` takes. It adds the App ID and Cert ID as `Authorization: Basic`, sends it on to eBay, and gives eBay's answer back as it is. It should keep nothing and write nothing down, and take only the three kinds of request that OpenShip makes: `authorization_code`, `refresh_token` and `client_credentials`. It is asked again about every two hours for each shop, so when it is down, nobody's eBay works. Everybody's calls count against one limit at eBay, and the maker answers to eBay for all of them.

This has not been tried, because there is no such server and no such account. Etsy would need more than that: its shared secret goes with every question, so a server would have to pass on all orders with their addresses. That's why there is no such name for Etsy.
