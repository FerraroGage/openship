"""Pretends to be ShipStation, Shopify, eBay, Walmart, Amazon, Shippo, USPS, a product list, the stores' websites and an AI helper, so that the whole app can be
tried without any account and without paying for anything. Run it, then start a debug build with
OPENSHIP_WEB=http://127.0.0.1:9911 and OPENSHIP_EBAY=http://127.0.0.1:9911/ebay. Everything it was asked for
is listed at /log."""
import json, os, re, struct, sys, threading, time, zlib
from datetime import datetime, timedelta, timezone
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, unquote, urlparse
import standins_sites, standins_ship, standins_voice

PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 9911
# With "door", two of the orders at Shopify go to the same person.
DOOR = "door" in sys.argv
# One order goes to Canada, and nobody gave a phone number.
ABROAD = "abroad" in sys.argv
log, bought, lock = [], {}, threading.Lock()
etsy = {"turn": 0, "told": [], "state": {"501": "active", "502": "active"}, "counts": {"WPW10321304": 9, "BELT-S": 5, "BELT-L": 2}}
at = lambda h: (datetime.now(timezone.utc) - timedelta(hours=h)).strftime("%Y-%m-%dT%H:%M:%SZ")
BIN, KIT = ("WPW10321304", "Refrigerator Door Shelf Bin", 14.0), ("279838", "Dryer Heating Element Kit", 9.5)
# Short name, company, service, price and days.
RATES = [("a", "USPS", "Ground Advantage", "5.40", 4), ("b", "UPS", "2nd Day Air", "18.10", 2), ("c", "UPS", "Ground Saver", "5.15", 5), ("d", "FedEx", "Home Delivery", "8.35", 3), ("e", "USPS", "Priority Mail", "8.95", 2)]
looks = {}
# How many each store shows as left.
left = {"shopify": {BIN[0]: 9, KIT[0]: 4}, "walmart": {BIN[0]: 9}, "amazon": {BIN[0]: 9}, "ebay": {BIN[0]: 9, "8318084": 6}}
HERE = f"http://127.0.0.1:{PORT}"


def shopify(n, thing, count=1):
    sku, name, price = thing
    return {"id": f"gid://shopify/Order/{n}", "name": f"#{n}", "createdAt": at(n % 40), "cancelledAt": None, "displayFinancialStatus": "PAID", "displayFulfillmentStatus": "UNFULFILLED",
            "note": "Back door, please" if n == 1003 and os.environ.get("NOTED") else None, "email": f"shopper{n}@example.com", "totalPriceSet": {"shopMoney": {"amount": str(price * count)}}, "shippingLine": {"title": "Standard"},
            "shippingAddress": {"name": f"Shopper {1001 if DOOR and n == 1002 else n}", "address1": f"{1001 if DOOR and n == 1002 else n} Example St", "city": "Boise", "provinceCode": "ID", "zip": "83702", "countryCodeV2": "US"},
            **({"shippingAddress": {"name": f"Shopper {n}", "address1": f"{n} Example Rd", "city": "Ottawa", "provinceCode": "ON", "zip": "K1A 0B1", "countryCodeV2": "CA"}} if ABROAD and n == 1003 else {}),
            "lineItems": {"nodes": [{"id": f"gid://shopify/LineItem/{n}", "title": name, "variantTitle": "Default Title", "sku": sku, "image": {"url": f"{HERE}/pictures/{sku}.png"}, "currentQuantity": count, "requiresShipping": True, "customAttributes": [{"key": "Name on it", "value": "Print labels"}, {"key": "_app", "value": "7"}] if n == 1003 and os.environ.get("NOTED") else [], "originalUnitPriceSet": {"shopMoney": {"amount": str(price)}}}]}}


def walmart(n, thing):
    sku, name, price = thing
    line = lambda k: {"lineNumber": k, "item": {"productName": name, "sku": sku}, "charges": {"charge": [{"chargeType": "PRODUCT", "chargeAmount": {"amount": price}}]}, "orderLineQuantity": {"amount": "1"}, "orderLineStatuses": {"orderLineStatus": [{"status": "Created"}]}}
    return {"purchaseOrderId": str(n), "customerOrderId": f"2000{n}", "orderDate": int(time.time() * 1000) - 7200000, "orderLines": {"orderLine": [line("1"), line("2")]},
            "shippingInfo": {"phone": "5550100", "estimatedShipDate": int(time.time() * 1000) + 86400000, "methodCode": "Standard", "postalAddress": {"name": "Wal Shopper", "address1": "5 Example St", "city": "Tulsa", "state": "OK", "postalCode": "74103", "country": "USA"}}}


def png(w, h):
    rows = b"".join(b"\0" + bytes(0 if (x // 12 + y // 12) % 7 == 0 or x < 4 or y < 4 else 255 for x in range(w)) for y in range(h))
    part = lambda k, d: struct.pack(">I", len(d)) + k + d + struct.pack(">I", zlib.crc32(k + d))
    return b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 0, 0, 0, 0)) + part(b"IDAT", zlib.compress(rows)) + part(b"IEND", b"")


def drawing(name, size=600):
    """A flat picture that is different for each name."""
    n = zlib.crc32(name.encode())
    ink, paper = bytes([n & 127, n >> 8 & 127, n >> 16 & 127]), b"\xf4\xf4\xf2"
    a, b = size // 5, size // 2 + n % (size // 4)
    plain, across = paper * size, paper * a + ink * (size - 2 * a) + paper * a
    rows = b"".join(b"\0" + (across if a < y < b else plain) for y in range(size))
    part = lambda k, d: struct.pack(">I", len(d)) + k + d + struct.pack(">I", zlib.crc32(k + d))
    return b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 2, 0, 0, 0)) + part(b"IDAT", zlib.compress(rows)) + part(b"IEND", b"")


PICKUPS = []
HOOKS = {"down": False, "got": []}


class Web(BaseHTTPRequestHandler):
    # Connections stay open, like the real ones.
    protocol_version = "HTTP/1.1"

    def log_message(self, *a): pass

    def give(self, v, code=200, kind="application/json"):
        b = v if isinstance(v, bytes) else json.dumps(v).encode()
        self.send_response(code)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(b)))
        self.end_headers()
        self.wfile.write(b)

    def do_GET(self): self.answer("GET")
    def do_POST(self): self.answer("POST")

    def answer(self, how):
        raw = self.rfile.read(int(self.headers.get("Content-Length") or 0)).decode("utf-8", "replace")
        u = urlparse(self.path)
        path, q = unquote(u.path), parse_qs(u.query)
        body = {"file": raw.count("\ufffd") > 20, "name": 'name="file"' in raw or "name=" not in raw, "with": 'name="key"' in raw} if "\ufffd" in raw else {"xml": raw} if raw[:1] == "<" else json.loads(raw) if raw[:1] in "{[" and raw else {k: v[0] for k, v in parse_qs(raw).items()}
        if path == "/left":
            return self.give(left)
        if path == "/sites":
            return self.give(standins_sites.kept)
        if path == "/etsys":
            return self.give(etsy)
        if path == "/hooks":
            HOOKS["down"] = q.get("down", ["0"])[0] == "1"
            return self.give(HOOKS["got"])
        if path.startswith("/hook/"):
            if HOOKS["down"]:
                return self.give({}, 503)
            HOOKS["got"].append([self.headers.get("X-OpenShip-Event"), self.headers.get("X-OpenShip-Signature"), raw])
            return self.give({})
        if path == "/log":
            return self.give(log)
        with lock:
            log.append([how, path, u.query, body])
        if path.endswith(("/access_token", "/v3/token", "/o2/token", "/oauth2/token")):
            return self.give({"error": "invalid_client"}, 401) if body.get("client_secret") == "wrong" else self.give({"access_token": "pass", "expires_in": 3600})
        who, _, path = path[1:].partition("/")
        if who == "none":
            return self.give([])
        getattr(self, who)(how, "/" + path, q, body)

    def pictures(self, how, path, q, b):
        self.give(drawing(path), kind="image/png")

    def upc(self, how, path, q, b):
        """The free product list. It knows the two parts, and answers with a wrong one first."""
        code, want = q.get("upc", [""])[0], q.get("s", [""])[0].upper()
        known = [(BIN, "045901893924", "Whirlpool"), (KIT, "888000000012", "Whirlpool")]
        hit = [x for x in known if x[1] == code or x[0][0] == want]
        if not hit:
            return self.give({"code": "NOT_FOUND"}, 404)
        one = lambda sku, name, upc, brand: {"title": f"{brand} {sku} {name}", "model": sku, "brand": brand, "upc": upc, "ean": "0" + upc, "asin": "", "images": [f"{HERE}/pictures/list-{sku}.png"]}
        self.give({"code": "OK", "total": 2, "items": [one("999999", "Something Else", "111111111117", "Other")] + [one(t[0], t[1], c, m) for t, c, m in hit]})

    def youtube(self, how, path, q, b):
        """Videos. It takes one key, says that another one has used up its searches, and knows one video with the number of
        the door bin, one about the same kind of part, and one about something else."""
        VIDEOS = {"binbinbin01": ("How to replace a door shelf bin", f"You need part {BIN[0]}.", "PT4M12S"), "kindkind001": ("Install a refrigerator door shelf bin", "Any brand", "PT1M5S"), "otherother1": ("Ten tips for a clean kitchen", "", "PT9M"), "pastedone01": ("Pasted video", "", "PT2M")}
        snip = lambda v: {"title": VIDEOS[v][0], "description": VIDEOS[v][1], "channelTitle": "Example Channel", "thumbnails": {"medium": {"url": f"{HERE}/pictures/video-{v}.png"}}}
        if path == "/oembed":
            v = q["url"][0][-11:]
            return self.give({"title": VIDEOS[v][0], "author_name": "Example Channel", "thumbnail_url": f"{HERE}/pictures/video-{v}.png"}) if v in VIDEOS else self.give(b"Not Found", 404, "text/plain")
        key = self.headers.get("X-Goog-Api-Key")
        no = lambda code, why, more: self.give({"error": {"code": code, "message": why, "errors": [{"reason": why}], "details": [{"reason": more}]}}, code)
        if key == "youtube-stand-in-used-up" and path == "/search":
            return no(403, "quotaExceeded", "")
        if key not in ("youtube-stand-in-good", "youtube-stand-in-used-up"):
            return no(400, "badRequest", "API_KEY_INVALID")
        if path == "/search":
            return self.give({"items": [{"id": {"kind": "youtube#video", "videoId": v}} for v in ("otherother1", "kindkind001", "binbinbin01")]})
        self.give({"items": [{"id": v, "snippet": snip(v), "contentDetails": {"duration": VIDEOS[v][2]}} for v in q["id"][0].split(",") if v in VIDEOS]})

    def icons(self, how, path, q, b):
        """/icons/<store>/ is a store's website. eBay's names its icon on the page, the others have it in the usual place."""
        store, _, rest = path[1:].partition("/")
        if store == "ebay" and rest == "":
            return self.give(f'<html><head><link rel="icon" sizes="128x128" href="{HERE}/icons/ebay.png"></head></html>'.encode(), kind="text/html")
        if store.endswith(".png") or store != "ebay" and rest == "apple-touch-icon.png":
            return self.give(drawing(store.removesuffix(".png"), 120), kind="image/png")
        self.give({}, 404)

    def do_PUT(self): self.answer("PUT")
    def do_PATCH(self): self.answer("PATCH")

    def shopify(self, how, path, q, b):
        if standins_sites.shop(self, path, b, HERE):
            return
        if "productVariants(" in b["query"]:
            one = lambda n, t: {"id": f"gid://shopify/ProductVariant/{n}", "title": "Default Title", "sku": t[0], "product": {"title": t[1], "status": "ACTIVE"}, "inventoryItem": {"id": f"gid://shopify/InventoryItem/{n}", "tracked": True, "inventoryLevels": {"nodes": [{"location": {"id": "gid://shopify/Location/1"}, "quantities": [{"quantity": left["shopify"][t[0]]}]}]}}}
            return self.give({"data": {"productVariants": {"pageInfo": {"hasNextPage": False, "endCursor": None}, "nodes": [one(1, BIN), one(2, KIT)]}}})
        if "inventorySetQuantities(" in b["query"]:
            for x in b["variables"]["i"]["quantities"]:
                sku = {"1": BIN, "2": KIT}[x["inventoryItemId"][-1]][0]
                if x["changeFromQuantity"] != left["shopify"][sku]:
                    return self.give({"data": {"inventorySetQuantities": {"userErrors": [{"code": "CHANGE_FROM_QUANTITY_STALE", "message": "Stale"}]}}})
                left["shopify"][sku] = x["quantity"]
            return self.give({"data": {"inventorySetQuantities": {"userErrors": []}}})
        if "orders(" in b["query"]:
            return self.give({"data": {"orders": {"pageInfo": {"hasNextPage": False, "endCursor": None}, "nodes": [shopify(1001, BIN), shopify(1002, BIN), shopify(1003, KIT, 2)]}}})
        if "fulfillmentOrders" in b["query"]:
            return self.give({"data": {"order": {"fulfillmentOrders": {"nodes": [{"id": "gid://shopify/FulfillmentOrder/1", "status": "OPEN", "lineItems": {"nodes": [{"id": "gid://shopify/FulfillmentOrderLineItem/9", "remainingQuantity": 2, "lineItem": {"id": "gid://shopify/LineItem/" + b["variables"]["id"].split("/")[-1]}}]}}]}}}})
        self.give({"data": {"fulfillmentCreate": {"fulfillment": {"id": "1"}, "userErrors": []}}})

    def walmart(self, how, path, q, b):
        if path == "/v3/items":
            return self.give({"ItemResponse": [{"sku": BIN[0], "productName": BIN[1]}]})
        if path == "/v3/inventories":
            return self.give({"meta": {}, "elements": {"inventories": [{"sku": k, "nodes": [{"shipNode": "1", "inputQty": {"unit": "EACH", "amount": n}}]} for k, n in left["walmart"].items()]}})
        if path == "/v3/inventory":
            left["walmart"][q["sku"][0]] = b["quantity"]["amount"]
            return self.give(b)
        self.give({"list": {"meta": {}, "elements": {"order": [walmart(77, BIN)]}}} if how == "GET" else {})

    def amazon(self, how, path, q, b):
        if path.startswith("/listings/"):
            if how == "PATCH":
                left["amazon"][path.split("/")[-1]] = b["patches"][0]["value"][0]["quantity"]
                return self.give({"sku": path.split("/")[-1], "status": "ACCEPTED", "issues": []})
            return self.give({"items": [{"sku": k, "summaries": [{"itemName": BIN[1]}], "fulfillmentAvailability": [{"fulfillmentChannelCode": "DEFAULT", "quantity": n}]} for k, n in left["amazon"].items()], "pagination": {}})
        if path.startswith("/catalog/"):
            return self.give({"asin": path.split("/")[-1], "images": [{"marketplaceId": "ATVPDKIKX0DER", "images": [{"variant": "PT01", "link": f"{HERE}/pictures/wrong.png"}, {"variant": "MAIN", "link": f"{HERE}/pictures/amazon.png"}]}]})
        self.give({"orders": [{"orderId": "112-0000001-0000001", "createdTime": at(5), "recipient": {"deliveryAddress": {"name": "Ama Shopper", "addressLine1": "8 Example St", "city": "Reno", "stateOrRegion": "NV", "postalCode": "89501", "countryCode": "US"}}, "proceeds": {"grandTotal": {"amount": "14.00"}}, "fulfillment": {"fulfillmentStatus": "UNSHIPPED", "shipByWindow": {"latestDateTime": at(-20)}},
                               "orderItems": [{"orderItemId": "7", "quantityOrdered": 1, "product": {"asin": "B0STANDIN1", "title": BIN[1], "sellerSku": BIN[0]}, "proceeds": {"proceedsTotal": {"amount": "14.00"}}}]}]} if how == "GET" else {})

    def ebay(self, how, path, q, b):
        if path == "/ws/api.dll":
            # eBay's older interface speaks XML.
            x, ns = b["xml"], 'xmlns="urn:ebay:apis:eBLBaseComponents"'
            if standins_sites.bay(self, x, ns):
                return
            if "GetMyeBaySelling" in x:
                item = lambda n, t, sku: f"<Item><ItemID>{n}</ItemID><ListingType>FixedPriceItem</ListingType><Quantity>{left['ebay'][sku] + 3}</Quantity><QuantityAvailable>{left['ebay'][sku]}</QuantityAvailable><SKU>{sku}</SKU><Title>{t}</Title></Item>"
                return self.give(f'<?xml version="1.0"?><GetMyeBaySellingResponse {ns}><Ack>Success</Ack><ActiveList><ItemArray>{standins_sites.bay_items()}{item(1100, BIN[1], BIN[0])}{item(1101, "Washer Lid Switch", "8318084")}<Item><ItemID>1102</ItemID><Title>No number</Title><QuantityAvailable>1</QuantityAvailable></Item></ItemArray><PaginationResult><TotalNumberOfPages>1</TotalNumberOfPages></PaginationResult></ActiveList></GetMyeBaySellingResponse>'.encode(), kind="text/xml")
            for one in re.findall(r"<InventoryStatus>(.*?)</InventoryStatus>", x):
                n, count = re.search(r"<ItemID>(\d+)", one)[1], int(re.search(r"<Quantity>(\d+)", one)[1])
                if n in standins_sites.kept["bay"]:
                    standins_sites.kept["bay"][n]["count"] = count
                    continue
                left["ebay"][{"1100": BIN[0], "1101": "8318084"}[n]] = count
            return self.give(f'<?xml version="1.0"?><ReviseInventoryStatusResponse {ns}><Ack>Success</Ack></ReviseInventoryStatusResponse>'.encode(), kind="text/xml")
        if standins_sites.bay_asks(self, how, path, q, b):
            return
        if "get_item_by_legacy_id" in path:
            return self.give({"itemId": "v1|1100|0", "image": {"imageUrl": f"{HERE}/pictures/listing.png"}})
        if "/buy/browse/" in path:
            # A search on eBay brings up other parts too.
            want = q["q"][0]
            sale = lambda title, name: {"itemId": "v1|1|0", "title": title, "image": {"imageUrl": f"{HERE}/pictures/{name}.png"}}
            return self.give({"total": 2, "itemSummaries": [sale("Genuine 1111111 Other Part", "wrong")] + ([sale(f"New {want} for Whirlpool", f"ebay-{want}")] if want in (BIN[0], KIT[0]) else [])})
        self.give({"orders": [{"orderId": "03-10001-20002", "creationDate": at(7), "orderPaymentStatus": "PAID", "orderFulfillmentStatus": "NOT_STARTED", "cancelStatus": {"cancelState": "NONE_REQUESTED"}, "pricingSummary": {"total": {"value": "14.0"}},
                               "fulfillmentStartInstructions": [{"shippingStep": {"shipTo": {"fullName": "Bay Shopper", "contactAddress": {"addressLine1": "9 Example St", "city": "Duluth", "stateOrProvince": "MN", "postalCode": "55802", "countryCode": "US"}}}}],
                               "lineItems": [{"lineItemId": "5", "legacyItemId": "1100", "title": BIN[1], "sku": BIN[0], "quantity": 1, "lineItemCost": {"value": "14.0"}}]}]} if how == "GET" else {})

    def shippo(self, how, path, q, b):
        if path.startswith("/label"):
            return self.give(png(812, 1218), kind="image/png")
        if path.startswith("/refunds"):
            r = next((r for r, x in bought.items() if x["object_id"] == b["transaction"]), None)
            if not r or bought[r]["status"] != "SUCCESS":
                return self.give({"detail": "Not found."}, 404)
            bought[r]["status"] = "REFUNDPENDING"
            return self.give({"object_id": "refund-1", "status": "QUEUED", "transaction": b["transaction"], "test": False}, 201)
        if path.startswith("/rates/"):
            return self.give({"object_id": path.split("/")[-1], "carrier_account": "usps-1"})
        if path.startswith("/pickups"):
            # Once a day, and only for some kinds.
            day = b["requested_start_time"][:10]
            if day in PICKUPS:
                return self.give({"status": "ERROR", "messages": ["A pickup is already scheduled for that day."]}, 201)
            PICKUPS.append(day)
            return self.give({"object_id": "pickup-1", "status": "CONFIRMED", "confirmation_code": "WTC123", "timezone": "US/Mountain", "messages": []}, 201)
        if path.startswith("/manifests"):
            # It takes a moment, and turns away what was cancelled.
            if how == "POST":
                no = {t: {"reason": "refunded"} for t in b["transactions"] if any(x["object_id"] == t and x["status"] != "SUCCESS" for x in bought.values())}
                if no:
                    return self.give({"transactions": no}, 404)
            return self.give({"object_id": "form-1", "status": "QUEUED" if how == "POST" else "SUCCESS", "documents": [] if how == "POST" else [f"{HERE}/shippo/label-form.pdf"], "errors": []}, 201 if how == "POST" else 200)
        if path.startswith("/papers") or path.startswith("/pages"):
            return self.give(b"%PDF-1.4\n% " + path.encode() + b"\n%%EOF\n", kind="application/pdf")
        if path.startswith("/customs/declarations"):
            return self.give({"object_id": "customs-1", "object_state": "VALID"}, 201)
        if path.startswith("/shipments"):
            home = b["address_to"].get("country", "US") == "US"
            if not home and b.get("customs_declaration") != "customs-1":
                return self.give({"rates": [], "messages": [{"text": "A customs declaration is required."}]}, 201)
            time.sleep(.25)
            n = (b["address_to"]["street1"] or "guess").split()[0]
            if DOOR:
                # Several boxes go to one address, and each has rates of its own.
                n += f"x{len(log)}"
            # A long, flat box goes for $1.90 less, and a big one costs $2.00 more. Each has rates of its own.
            box = sorted(float(b["parcels"][0][k]) for k in ("length", "width", "height"))
            more = -1.9 if box[0] <= 3 and box[2] >= 14 else 2 if box[0] * box[1] * box[2] > 1000 else 0
            if more:
                n += "-" + "x".join(f"{s:g}" for s in box)
            rate = lambda k, by, name, cost, days: {"object_id": f"rate-{n}-{k}", "currency": "USD", "provider": by, "servicelevel": {"name": name}, "amount": f"{float(cost) + more:.2f}", "estimated_days": days}
            # UPS is a little cheaper, but not by enough to be picked over USPS.
            return self.give({"rates": [rate(*r) for r in RATES], "messages": []}, 201)
        if path.startswith("/tracks/"):
            # The first look finds it on its way, and the next one that it couldn't be delivered.
            _, _, who, number = path.split("/")
            looks[number] = looks.get(number, 0) + 1
            code, text, act = ("package_departed", "Your shipment has departed from the origin facility.", False) if looks[number] == 1 else ("delivery_attempted", "The carrier tried to deliver it, and nobody was there.", True)
            return self.give({"carrier": who, "tracking_number": number, "eta": at(-48), "tracking_status": {"status": "TRANSIT", "status_details": text, "status_date": at(3), "substatus": {"code": code, "text": text, "action_required": act}, "location": {"city": "Spokane", "state": "WA", "zip": "99201", "country": "US"}}, "tracking_history": [], "messages": []})
        if path.startswith("/transactions"):
            if how == "GET":
                return self.give({"results": [t for r, t in bought.items() if r == q.get("rate", [""])[0]]})
            time.sleep(.3)
            r = b["rate"]
            with lock:
                if r in bought:
                    log.append(["TWICE", r, "", {}])
                bought[r] = {"object_id": f"t-{r}", "status": "SUCCESS", "rate": {"object_id": r, "provider": next(x[1] for x in RATES if x[0] == r[-1])}, "tracking_number": f"9400{len(bought):08d}", "label_url": f"{HERE}/shippo/" + ("pages.pdf" if b["label_file_type"] == "PDF_4x6" else "label.png"), "commercial_invoice_url": f"{HERE}/shippo/papers.pdf" if b["label_file_type"] == "PDF_4x6" else ""}
            return self.give(bought[r], 201)
        self.give({"results": []})

    def etsy(self, how, path, q, b):
        """A shop with one order, a knob, and a belt in two sizes. A pass for signing in works once, as at Etsy."""
        e, key = etsy, self.headers.get("x-api-key")
        if path == "/v3/public/oauth/token":
            good = b.get("code") == "C0DE" and len(b.get("code_verifier", "")) >= 43 if b["grant_type"] == "authorization_code" else b.get("refresh_token") == f"next{e['turn']}"
            if not good:
                return self.give({"error": "invalid_grant"}, 400)
            e["turn"] += 1
            return self.give({"access_token": f"77.pass{e['turn']}", "refresh_token": f"next{e['turn']}", "expires_in": 121 if b["grant_type"] == "authorization_code" else 3600})
        path = path.removeprefix("/v3/application")
        if key != "keystring1:shared1" or self.headers.get("Authorization") != f"Bearer 77.pass{e['turn']}":
            return self.give({"error": "Invalid API key or pass"}, 401)
        product = lambda sku, n, more=(): {"product_id": 1, "sku": sku, "is_deleted": False, "property_values": list(more), "offerings": [{"offering_id": 2, "quantity": n, "is_enabled": True, "is_deleted": False, "readiness_state_id": 44, "price": {"amount": 1400, "divisor": 100, "currency_code": "USD"}}]}
        size = lambda v: [{"property_id": 513, "property_name": "Size", "scale_id": None, "scale_name": None, "value_ids": [1], "values": [v]}]
        inv = lambda i: {"products": [product(BIN[0], e["counts"][BIN[0]])] if i == 501 else [product("BELT-S", e["counts"]["BELT-S"], size("Small")), product("BELT-L", e["counts"]["BELT-L"], size("Large"))], "price_on_property": [], "quantity_on_property": [] if i == 501 else [513], "sku_on_property": [] if i == 501 else [513], "readiness_state_on_property": []}
        listing = lambda i: {"listing_id": i, "state": e["state"][str(i)], "title": BIN[1] if i == 501 else "Dryer &quot;Drum&quot; Belt", "listing_type": "physical", "inventory": inv(i)}
        if path == "/users/me":
            return self.give({"user_id": 77, "shop_id": 88})
        if path == "/shops/88/receipts":
            money = lambda c: {"amount": c, "divisor": 100, "currency_code": "USD"}
            return self.give({"count": 1, "results": [{"receipt_id": 3000000001, "status": "Completed" if e["told"] else "Paid", "is_paid": True, "is_shipped": bool(e["told"]), "name": "Etsy Shopper", "first_line": "9 Example St", "second_line": None, "city": "Boise", "state": "ID", "zip": "83702", "country_iso": "US", "buyer_email": None, "grandtotal": money(1400),
                "created_timestamp": int(time.time()) - 7200, "transactions": [{"transaction_id": 9001, "listing_id": 501, "title": BIN[1], "sku": BIN[0], "quantity": 1, "is_digital": False, "price": money(1400), "expected_ship_date": int(time.time()) + 200000, "variations": []}]}]})
        if path.endswith("/tracking"):
            e["told"].append([path, b])
            return self.give({"receipt_id": 3000000001, "is_shipped": True})
        if path == "/shops/88/listings":
            return self.give({"results": [listing(i) for i in (501, 502) if e["state"][str(i)] == "active"]})
        i = int(path.split("/listings/")[1].split("/")[0])
        if how == "PATCH":
            e["state"][str(i)] = b["state"]
            return self.give(listing(i))
        if how == "PUT":
            wrong = [k for p in b["products"] for k in ("product_id", "is_deleted") if k in p] + [k for p in b["products"] for o in p["offerings"] for k in ("offering_id",) if k in o]
            if wrong or not all(o.get("readiness_state_id") and isinstance(o["price"], (int, float)) for p in b["products"] for o in p["offerings"]) or not sum(o["quantity"] for p in b["products"] for o in p["offerings"]):
                return self.give({"error": f"That isn't how it's sent. {wrong}"}, 400)
            e["counts"].update({p["sku"]: p["offerings"][0]["quantity"] for p in b["products"]})
            return self.give(inv(i))
        self.give(inv(i) if path.endswith("/inventory") else listing(i))

    def usps(self, how, path, q, b):
        """Prices, parcels and addresses. It knows 1003 Example St under another ZIP code, and everything else as it is."""
        if path.startswith("/prices/"):
            one = lambda k, what, price: {"totalBasePrice": price, "totalPrice": price, "rates": [{"mailClass": k, "description": what, "priceType": b["priceType"], "price": price}], "extraServices": []}
            return self.give({"rateOptions": [one("PRIORITY_MAIL", "Priority Mail Flat Rate Envelope", 9.10), one("USPS_GROUND_ADVANTAGE", "USPS Ground Advantage Machinable Single-piece", 6.05), one("PRIORITY_MAIL", "Priority Mail Machinable Single-piece", 9.85)]})
        if path.startswith("/tracking/"):
            return self.give([{"trackingNumber": t["trackingNumber"], "statusCategory": "Out for Delivery", "status": "Out for Delivery", "deliveryDateExpectation": {"expectedDeliveryDate": at(0)[:10]}, "trackingEvents": [{"eventType": "Out for Delivery", "eventTimestamp": at(1), "eventCity": "BOISE", "eventState": "ID", "eventZIP": "83702"}]} for t in b])
        get = lambda k: q.get(k, [""])[0]
        self.give({"firm": None, "address": {"streetAddress": get("streetAddress").upper(), "secondaryAddress": get("secondaryAddress").upper() or None, "city": get("city").upper(), "state": get("state"), "ZIPCode": "83704" if get("streetAddress").startswith("1003 ") else get("ZIPCode"), "ZIPPlus4": "1234"}, "additionalInfo": {"DPVConfirmation": "Y"}, "corrections": [{"code": "", "text": ""}], "matches": [{"code": "31", "text": "Single Response - exact match"}]})
    # Websites, in a file of their own.
    def wix(self, *a): standins_sites.answer("wix", self, *a, BIN, at, HERE)
    def godaddy(self, *a): standins_sites.answer("godaddy", self, *a, BIN, at, HERE)
    def woo(self, *a): standins_sites.answer("woo", self, *a, BIN, at, HERE)
    def squarespace(self, *a): standins_sites.answer("squarespace", self, *a, BIN, at, HERE)
    def bigcommerce(self, *a): standins_sites.answer("bigcommerce", self, *a, BIN, at, HERE)
    def magento(self, *a): standins_sites.answer("magento", self, *a, BIN, at, HERE)
    def site(self, *a): standins_sites.answer("site", self, *a, BIN, at, HERE)
    def page(self, *a): standins_sites.answer("page", self, *a, BIN, at, HERE)
    # ShipStation, to move away from. It only ever lets anybody read.
    def shipstation(self, how, path, q, b): standins_ship.answer(self, how, path, q, at)
    # Voices, in a file of their own.
    def fish(self, how, path, q, b): standins_voice.answer("fish", self, how, path, q, b)
    def eleven(self, how, path, q, b): standins_voice.answer("eleven", self, how, path, q, b)
    def cartesia(self, how, path, q, b): standins_voice.answer("cartesia", self, how, path, q, b)

    def ai(self, how, path, q, b):
        if how == "GET":
            return self.give({"data": [{"id": "big-thinker"}, {"id": "tiny-instruct:1b"}]})
        said = b["messages"][-1]["content"].rsplit("They said: ", 1)[1].lower()
        self.give({"choices": [{"message": {"content": "Sure! " + json.dumps({"do": "say", "value": "", "say": "Yes, use the padded one."} if "envelope" in said else {"do": "ignore"})}}]})


if __name__ == "__main__":
    ThreadingHTTPServer(("127.0.0.1", PORT), Web).serve_forever()
