"""Pretends to be the websites that OpenShip links to: Wix, GoDaddy, WooCommerce, Squarespace, BigCommerce, Magento, and a cart that speaks
ShipStation's list of orders. Each has an order to ship, one that isn't paid, and answers the way its guide says."""
import base64, html, re

NEW = "00000000-0000-0000-0000-000000000000"
kept = {"wix": {"id": "wi1", "revision": "3", "quantity": 9}, "woo": {"11": 9, "12/21": 4}, "squarespace": {"sv1": 9}, "bigcommerce": {"41": 9, "42/7": 4}, "magento": {}, "told": {}, "up": {}, "photos": [], "bay": {}}


def shop(web, path, b, here):
    """What Shopify does when a new product comes in. Gives back whether this was one."""
    if path == "/photo":
        assert b["file"] and b["with"], b
        kept["photos"].append("shopify")
        web.give(b"", 201)
        return True
    ask = b.get("query", "")
    say = lambda v: web.give({"data": v}) or True
    if "stagedUploadsCreate" in ask:
        return say({"stagedUploadsCreate": {"stagedTargets": [{"url": f"{here}/shopify/photo", "resourceUrl": f"{here}/shopify/photo/1.jpg", "parameters": [{"name": "key", "value": "a/b"}]}], "userErrors": []}})
    if "customers(" in ask:
        one = lambda m, state: {"firstName": "Yes", "lastName": "Please", "defaultEmailAddress": {"emailAddress": m, "marketingState": state}}
        return say({"customers": {"pageInfo": {"hasNextPage": False, "endCursor": None}, "nodes": [one("yes@example.com", "SUBSCRIBED"), one("no@example.com", "NOT_SUBSCRIBED")]}})
    if "locations(" in ask:
        return say({"locations": {"nodes": [{"id": "gid://shopify/Location/1"}]}})
    if "productSet(" in ask:
        new = b["variables"]["i"] is None
        assert new or b["variables"]["i"]["id"] == "gid://shopify/Product/77", b
        put("shopify", b["variables"]["s"], new)
        return say({"productSet": {"product": {"id": "gid://shopify/Product/77", "handle": "door-bin", "onlineStoreUrl": None if new else "https://parts.example.com/products/door-bin"}, "userErrors": []}})
    if "publications(" in ask:
        return say({"publications": {"nodes": [{"id": "gid://shopify/Publication/1", "name": "Point of Sale"}, {"id": "gid://shopify/Publication/2", "name": "Online Store"}]}})
    if "productUpdate(" in ask:
        kept["up"]["shopify"]["status"] = b["variables"]["p"]["status"]
        return say({"productUpdate": {"product": {"id": "gid://shopify/Product/77"}, "userErrors": []}})
    if "publishablePublish(" in ask:
        kept["up"]["shopify"]["on"] = b["variables"]["p"][0]["publicationId"]
        return say({"publishablePublish": {"userErrors": []}})
    return False


def bay(web, x, ns):
    """eBay's older interface, for what goes up for sale. Gives back whether this was one of its calls."""
    call = re.search(r"<(\w+)Request ", x)[1]
    say = lambda inside, ok="Success": web.give(f'<?xml version="1.0"?><{call}Response {ns}><Ack>{ok}</Ack>{inside}</{call}Response>'.encode(), kind="text/xml") or True
    of = lambda t: html.unescape((re.search(f"<{t}[^>]*>(.*?)</{t}>", x, re.S) or [0, ""])[1])
    if call == "GetUserPreferences":
        one = lambda n, kind, best: f"<SupportedSellerProfile><CategoryGroup><IsDefault>{best}</IsDefault><Name>ALL</Name></CategoryGroup><ProfileID>{n}</ProfileID><ProfileType>{kind}</ProfileType></SupportedSellerProfile>"
        return say(f"<SellerProfilePreferences><SellerProfileOptedIn>true</SellerProfileOptedIn><SupportedSellerProfiles>{one(1, 'SHIPPING', 'false')}{one(2, 'SHIPPING', 'true')}{one(3, 'RETURN_POLICY', 'false')}{one(4, 'PAYMENT', 'true')}</SupportedSellerProfiles></SellerProfilePreferences>")
    if call in ("AddFixedPriceItem", "VerifyAddFixedPriceItem"):
        assert [of(t) for t in ("ShippingProfileID", "ReturnProfileID", "PaymentProfileID", "PostalCode", "PictureURL")] == ["2", "3", "4", "83702", "https://i.example.com/1.jpg"], x
        fee = "0.35" if "Costly" in of("Title") else "0.0"
        n = str(2000 + len(kept["bay"]))
        if call[0] == "A":
            more = dict(re.findall(r"<Name>(.*?)</Name><Value>(.*?)</Value>", x))
            kept["bay"][n] = {"title": of("Title"), "price": of("StartPrice"), "count": int(of("Quantity")), "sku": of("SKU"), "category": of("CategoryID"), "condition": of("ConditionID"), "more": more, "words": of("Description"), "on": True}
        return say(f'{f"<ItemID>{n}</ItemID>" if call[0] == "A" else ""}<Fees><Fee><Name>BoldFee</Name><Fee currencyID="USD">0.0</Fee></Fee><Fee><Name>ListingFee</Name><Fee currencyID="USD">{fee}</Fee></Fee></Fees>')
    if call == "ReviseFixedPriceItem":
        kept["bay"][of("ItemID")].update(title=of("Title"), price=of("StartPrice"), again="ItemSpecifics" in x)
        return say("")
    if call == "ReviseInventoryStatus" and "<Quantity>0<" in x and any(f"<ItemID>{n}<" in x for n in kept["bay"]):
        return say("<Errors><ShortMessage>Quantity</ShortMessage><LongMessage>Invalid quantity.</LongMessage><ErrorCode>515</ErrorCode><SeverityCode>Error</SeverityCode></Errors>", "Failure")
    if call == "EndFixedPriceItem":
        kept["bay"][of("ItemID")]["on"] = False
        return say("")
    if call == "RelistFixedPriceItem":
        old, n = kept["bay"][of("ItemID")], str(2000 + len(kept["bay"]))
        kept["bay"][n] = {**old, "on": True, "count": int(of("Quantity"))}
        return say(f"<ItemID>{n}</ItemID>")
    return False


def bay_items():
    one = lambda n, v: f"<Item><ItemID>{n}</ItemID><ListingType>FixedPriceItem</ListingType><QuantityAvailable>{v['count']}</QuantityAvailable><SKU>{v['sku']}</SKU><Title>{html.escape(v['title'])}</Title></Item>"
    return "".join(one(n, v) for n, v in kept["bay"].items() if v["on"])


def bay_asks(web, how, path, q, b):
    say = lambda v, code=200: web.give(v, code) or True
    if "get_category_suggestions" in path:
        one = lambda n, name, above: {"category": {"categoryId": n, "categoryName": name}, "categoryTreeNodeAncestors": [{"categoryName": above}, {"categoryName": "Home"}]}
        return say({"categorySuggestions": [one("99697", "Parts & Accessories", "Dishwashers"), one("159903", "Dishwasher Pumps", "Dishwasher Parts")]})
    if "get_item_aspects_for_category" in path:
        must = lambda n, *v: {"localizedAspectName": n, "aspectConstraint": {"aspectRequired": True}, "aspectValues": [{"localizedValue": x} for x in v]}
        return say({"aspects": [must("Brand", "Whirlpool", "LG"), *([must("Color", "White", "Black")] if q["category_id"] == ["159903"] else []), {"localizedAspectName": "Width", "aspectConstraint": {"aspectRequired": False}}]})
    if path.endswith("/create_image_from_file"):
        assert b["file"], b
        kept["photos"].append("ebay")
        web.send_response(201)
        web.send_header("Location", "https://apim.ebay.com/commerce/media/v1_beta/image/v1_abc")
        web.send_header("Content-Length", "0")
        web.end_headers()
        return True
    if path.endswith("/image/v1_abc"):
        return say({"imageUrl": "https://i.example.com/1.jpg", "expirationDate": "2027-02-01T00:00:00Z"})
    return False


def put(who, v, new):
    was = kept["up"].get(who, {"times": 0})
    assert new == (was["times"] == 0), f"{who} got a new one twice"
    kept["up"][who] = {**was, **v, "times": was["times"] + 1}


def answer(who, web, how, path, q, b, part, at, here):
    sku, name, price = part
    give, head = web.give, web.headers
    auth = head.get("Authorization") or ""
    told = kept["told"].setdefault(who, [])
    if who == "page":
        # The front page of a website made with Wix
        return give(b'<html><head><script src="https://static.parastorage.com/x.js"></script></head></html>', kind="text/html")
    if who == "wix":
        if path == "/upload" and how == "PUT":
            assert q["filename"] == ["part.jpg"] and b["file"], (q, b)
            kept["photos"].append("wix")
            return give({"file": {"id": "f1", "url": "https://static.example.com/f1.jpg"}})
        if auth != "IST.good" or head.get("wix-site-id") != "a1b2c3d4-1111-2222-3333-444455556666":
            return give({"message": "Forbidden"}, 403)
        if path == "/ecom/v1/orders/search":
            one = lambda n, paid: {"id": f"wix-{n}", "number": n, "createdDate": at(5), "updatedDate": at(4), "status": "APPROVED", "paymentStatus": paid, "fulfillmentStatus": "FULFILLED" if any(x[0] == f"wix-{n}" for x in told) else "NOT_FULFILLED", "buyerInfo": {"email": f"wix{n}@example.com"},
                "lineItems": [{"id": f"line-{n}", "quantity": 2, "productName": {"original": name}, "physicalProperties": {"sku": sku, "shippable": True}, "price": {"amount": str(price)}, "itemType": {"preset": "PHYSICAL"}, "image": {"url": f"{here}/pictures/wix.png"}, "descriptionLines": [{"name": {"original": "Color"}, "plainText": {"original": "White"}}]},
                              {"id": f"gift-{n}", "quantity": 1, "productName": {"original": "Gift card"}, "itemType": {"preset": "GIFT_CARD"}, "price": {"amount": "5"}}],
                "shippingInfo": {"title": "Standard", "logistics": {"shippingDestination": {"address": {"country": "US", "subdivision": "US-ID", "city": "Boise", "postalCode": "83702", "addressLine": f"{n} Wix St"}, "contactDetails": {"firstName": "Wendy", "lastName": "Wix", "phone": "5550101"}}}}, "priceSummary": {"total": {"amount": str(price * 2)}}}
            return give({"orders": [one(10001, "PAID"), one(10002, "NOT_PAID")], "metadata": {"count": 2, "hasNext": False, "cursors": {}}})
        if m := re.fullmatch(r"/ecom/v1/fulfillments/orders/([\w-]+)/create-fulfillment", path):
            f = b["fulfillment"]
            told.append((m[1], f["trackingInfo"]["trackingNumber"], f["trackingInfo"]["shippingProvider"], f["lineItems"]))
            return give({"fulfillmentId": "f1"})
        if path == "/stores/v3/provision/version":
            return give({"catalogVersion": "V3_CATALOG"})
        if path == "/site-media/v1/files/generate-upload-url":
            assert int(b["sizeInBytes"]) > 100
            return give({"uploadUrl": f"{here}/wix/upload?token=1"})
        if path == "/stores/v3/products-with-inventory":
            put("wix", b["product"], True)
            return give({"product": {"id": "wp1", "revision": "1", "url": {"url": "https://shop.example.com/product-page/door-bin"}}})
        if path == "/stores/v3/products/wp1":
            if how == "PATCH":
                assert b["product"]["revision"] == "1" and b["product"]["variantsInfo"]["variants"][0]["id"] == "wv1", b
                put("wix", b["product"], False)
            return give({"product": {"id": "wp1", "revision": "1", "variantsInfo": {"variants": [{"id": "wv1"}]}}})
        item = kept["wix"]
        if path == "/stores/v3/inventory-items/query":
            return give({"inventoryItems": [{**item, "variantId": "v1", "locationId": "l1", "trackQuantity": True, "product": {"name": name, "variantSku": sku}}], "pagingMetadata": {"count": 1, "cursors": {}}})
        if path == "/stores/v3/inventory-items/wi1":
            if how == "PATCH":
                if b["inventoryItem"]["revision"] != item["revision"]:
                    return give({"message": "INVALID_REVISION"}, 409)
                item.update(quantity=b["inventoryItem"]["quantity"], revision=str(int(item["revision"]) + 1))
            return give({"inventoryItem": {**item, "trackQuantity": True}})
        return give({"message": "Not found"}, 404)
    if who == "godaddy":
        if auth != "Bearer good":
            return give({"code": "UNAUTHORIZED"}, 401)
        if head.get("x-store-id") != "store-1":
            return give({"errors": [{"message": "No store", "extensions": {"code": "UNAUTHENTICATED"}}]})
        ask = b["query"]
        if "__schema" in ask:
            named = lambda n: {"name": n, "ofType": None}
            must = lambda n: {"name": None, "ofType": named(n)}
            many = lambda n: {"name": None, "ofType": must(n)}
            kinds = {"Order": {"id": must("ID"), "number": named("String"), "numberDisplay": named("String"), "processedAt": named("DateTime"), "createdAt": named("DateTime"), "paidAt": named("DateTime"), "context": named("Context"), "statuses": named("OrderStatuses"), "shipping": named("ShippingInfo"), "billing": named("BillingInfo"), "shippingLines": many("ShippingLine"), "lineItems": many("LineItem"), "totals": named("OrderTotals"), "notes": many("Note")},
                     "Context": {"channelId": named("String"), "storeId": named("String")}, "OrderStatuses": {k: named("Status") for k in ("status", "paymentStatus", "fulfillmentStatus")}, "OrderTotals": {"total": named("Money")}, "Money": {"value": named("Int")}, "ShippingLine": {"name": named("String")}, "Note": {"id": named("ID"), "content": named("String")},
                     **{k: {**{f: named("String") for f in ("firstName", "lastName", "email", "phone")}, "address": named("Address")} for k in ("ShippingInfo", "BillingInfo")}, "Address": {f: named("String") for f in ("addressLine1", "addressLine2", "adminArea1", "adminArea2", "postalCode", "countryCode")},
                     "LineItem": {"id": must("ID"), "name": named("String"), "quantity": named("Float"), "type": named("Type"), "fulfillmentMode": named("Mode"), "unitAmount": named("Money"), "details": named("Details")}, "Details": {"sku": named("String"), "productAssetUrl": named("String"), "selectedOptions": many("Option")}, "Option": {"attribute": named("String"), "values": many("String")}}
            return give({"data": {"__schema": {"types": [{"name": k, "fields": [{"name": f, "type": t} for f, t in v.items()]} for k, v in kinds.items()] + [{"name": "Status", "fields": None}]}}})
        if "companyName" in ask:
            # A field that this shop doesn't have
            return give({"errors": [{"message": 'Cannot query field "companyName"', "extensions": {"code": "GRAPHQL_VALIDATION_FAILED"}}]}, 400)
        if "filterOrders" in ask:
            who_ = {"firstName": "Gail", "lastName": "Dad", "email": "gail@example.com", "phone": "5550102", "address": {"addressLine1": "20 Daddy St", "adminArea1": "ID", "adminArea2": "Nampa", "postalCode": "83651", "countryCode": "US"}}
            one = lambda n, paid: {"id": f"Order_{n}", "number": str(n), "numberDisplay": None, "processedAt": at(6), "createdAt": at(6), "paidAt": at(6) if paid == "PAID" else None, "statuses": {"status": "OPEN", "paymentStatus": paid, "fulfillmentStatus": "FULFILLED" if any(x[0] == f"Order_{n}" for x in told) else "UNFULFILLED"}, "shipping": who_, "billing": who_, "shippingLines": [{"name": "Flat rate"}],
                "lineItems": [{"id": f"LineItem_{n}", "name": name, "quantity": 1.0, "type": "PHYSICAL", "fulfillmentMode": "SHIP", "unitAmount": {"value": round(price * 100)}, "details": {"sku": sku, "productAssetUrl": None, "selectedOptions": [{"attribute": "Size", "values": ["Large"]}]}}], "totals": {"total": {"value": round(price * 100)}}}
            return give({"data": {"filterOrders": {"edges": [{"node": one(501, "PAID")}, {"node": one(502, "NONE")}], "pageInfo": {"hasNextPage": False, "endCursor": None}}}})
        if "orderById" in ask:
            return give({"data": {"orderById": {"context": {"channelId": "ch-1", "storeId": "store-1"}, "notes": [{"id": "n1", "content": "Leave at the door"}]}}})
        i = b["variables"]["i"]
        told.append((i["id"], [n["content"] for n in i["notes"]], i.get("statuses"), i["context"]))
        return give({"data": {"updateOrder": {"id": i["id"]}}})
    if who == "woo":
        # This one has no readable addresses, and its host keeps the key in the header from WordPress.
        route = q.get("rest_route", [""])[0]
        if path == "/" and route == "/":
            return give({"name": "Shop", "namespaces": ["wp/v2", "wc/v3"], "authentication": {"application-passwords": {"endpoints": {"authorization": f"{here}/woo/authorize-application"}}}})
        if path == "/authorize-application":
            # Whoever opens it is logged in there and says yes, and WordPress adds a password to the address it was given.
            back = q["success_url"][0]
            if not back.startswith("http://127.0.0.1:") or "-" not in q["app_id"][0]:
                return give(b"The URL must be served over a secure connection.", 403, "text/html")
            web.send_response(302)
            web.send_header("Location", f"{back}&site_url=x&user_login=woody&password=AppPass123")
            web.send_header("Content-Length", "0")
            return web.end_headers()
        if path != "/" or not route.startswith("/wc/v3/"):
            return give(b"<html>Not found</html>", 404, "text/html")
        app = web.headers.get("Authorization") == "Basic " + base64.b64encode(b"woody:AppPass123").decode()
        if not app and (q.get("consumer_key"), q.get("consumer_secret")) != (["ck_good"], ["cs_good"]):
            return give({"code": "woocommerce_rest_cannot_view", "message": "Sorry, you cannot list resources."}, 401)
        r = route.removeprefix("/wc/v3/")
        if r == "orders":
            who_ = {"first_name": "Woody", "last_name": "Press", "company": "", "address_1": "30 Press St", "address_2": "Apt 2", "city": "Boise", "state": "ID", "postcode": "83702", "country": "US"}
            one = lambda n, state: {"id": n, "number": str(n), "status": "completed" if any(x[0] == str(n) and x[1] == "completed" for x in told) else state, "date_created_gmt": at(8)[:-1], "date_paid_gmt": at(8)[:-1] if state == "processing" else None, "total": str(price * 3), "billing": {**who_, "email": "woody@example.com", "phone": "5550103"}, "shipping": {**who_, "phone": ""}, "refunds": [{"id": 5, "total": "-14"}] if state == "processing" else [],
                "line_items": [{"id": 71, "name": name, "sku": sku, "quantity": 3, "price": price, "image": {"src": f"{here}/pictures/woo.png"}, "meta_data": [{"key": "_hidden", "value": "x", "display_value": "x"}, {"key": "pa_color", "value": "white", "display_key": "Color", "display_value": "White"}]}], "shipping_lines": [{"method_id": "flat_rate", "method_title": "Flat rate"}]}
            return give([one(301, "processing"), one(302, "on-hold")] if q.get("page", ["1"]) == ["1"] else [])
        if r == "orders/301/refunds":
            return give([{"id": 5, "line_items": [{"id": 90, "quantity": -1, "meta_data": [{"key": "_refunded_item_id", "value": "71"}]}]}])
        if r.endswith("/fulfillments"):
            return give({"code": "rest_no_route", "message": "No route was found"}, 404)
        if r.endswith("/notes"):
            if how == "POST":
                told.append((r.split("/")[1], b["note"], b["customer_note"]))
            return give([])
        if re.fullmatch(r"orders/\d+", r):
            told.append((r.split("/")[1], b["status"]))
            return give({"id": 301})
        few = lambda n, kind, sku_, count: {"id": n, "name": name if n == 11 else "Hose", "sku": sku_, "type": kind, "manage_stock": count is not None, "stock_quantity": count, "attributes": []}
        if r == "products" and how == "POST":
            put("woo", b, True)
            return give({"id": 99, "permalink": "https://myshop.com/product/door-bin", "images": []}, 201)
        if r == "products/99":
            put("woo", b, False)
            return give({"id": 99, "permalink": "https://myshop.com/product/door-bin", "images": [{"id": 1}]})
        if r == "products":
            return give([few(11, "simple", sku, kept["woo"]["11"]), few(12, "variable", "", None), few(13, "external", "X", None)])
        if r == "products/12/variations":
            return give([{**few(21, "variation", "279838", kept["woo"]["12/21"]), "attributes": [{"name": "Size", "option": "4 ft"}]}])
        if m := re.fullmatch(r"products/(\d+)(?:/variations/(\d+))?", r):
            kept["woo"][f"{m[1]}/{m[2]}" if m[2] else m[1]] = b["stock_quantity"]
            return give({"id": 1})
        return give({"message": "No route"}, 404)
    if who == "bigcommerce":
        if head.get("X-Auth-Token", head.get("X-Auth-token")) != "bc-good":
            return give([{"status": 401, "message": "The required permissions are missing."}], 401)
        if not path.startswith("/stores/ab12cd/"):
            return give(b"", 404)
        path = path.removeprefix("/stores/ab12cd/")
        if path == "v2/orders":
            who_ = {"first_name": "Bea", "last_name": "Commerce", "company": "", "email": "bea@example.com", "phone": "5550107"}
            one = lambda n, st: {"id": n, "status_id": 2 if any(x[0] == str(n) for x in told) else st, "date_created": "Wed, 30 Dec 2026 01:00:00 +0000", "total_inc_tax": f"{price * 2:.4f}", "refunded_amount": "0.0000", "billing_address": who_}
            return give([one(700, 0), one(701, 11), one(702, 7)]) if q.get("page", ["1"]) == ["1"] else give(b"", 204)
        if m := re.fullmatch(r"v2/orders/(\d+)/products", path):
            return give([{"id": 81, "order_address_id": 91, "product_id": 41, "sku": sku, "name": name, "type": "physical", "quantity": 2, "quantity_shipped": 0, "quantity_refunded": 0, "price_inc_tax": str(price), "product_options": [{"display_name": "Side", "display_value": "Right"}]}, {"id": 82, "order_address_id": 91, "name": "Manual", "type": "digital", "quantity": 1}])
        if m := re.fullmatch(r"v2/orders/(\d+)/shipping_addresses", path):
            return give([{"id": 91, "first_name": "Bea", "last_name": "Commerce", "company": "", "street_1": "60 Cart Way", "street_2": "", "city": "Boise", "state": "Idaho", "zip": "83702", "country_iso2": "US", "phone": "", "shipping_method": "Flat Rate"}])
        if m := re.fullmatch(r"v2/orders/(\d+)/shipments", path):
            if how == "GET":
                return give([{"tracking_number": x[1]} for x in told if x[0] == m[1]]) if any(x[0] == m[1] for x in told) else give(b"", 204)
            told.append((m[1], b["tracking_number"], b["shipping_provider"], b["order_address_id"], b["items"]))
            return give({"id": 1}, 201)
        if path == "v3/inventory/locations":
            return give({"data": [{"id": 1, "enabled": True}]})
        have = kept["bigcommerce"]
        if path == "v3/catalog/products":
            return give({"data": [{"id": 41, "name": name, "sku": sku, "inventory_tracking": "product", "inventory_level": have["41"], "variants": [{"id": 1, "sku": sku, "option_values": []}]}, {"id": 42, "name": "Hose", "sku": "", "inventory_tracking": "variant", "inventory_level": 4, "variants": [{"id": 7, "sku": "279838", "inventory_level": have["42/7"], "option_values": [{"label": "4 ft"}]}]}], "meta": {"pagination": {"total_pages": 1}}})
        if m := re.fullmatch(r"v3/catalog/products/(\d+)(?:/variants/(\d+))?", path):
            have[f"{m[1]}/{m[2]}" if m[2] else m[1]] = b["inventory_level"]
            return give({"data": {}})
        return give({"status": 404, "title": "Not found"}, 404)
    if who == "magento":
        if auth != "Bearer mg-good":
            return give({"message": "The consumer isn't authorized to access %resources.", "parameters": {"resources": "Magento_Sales::sales"}}, 401)
        path = path.removeprefix("/rest/V1/")
        find = {k: v[0] for k, v in q.items()}
        have = kept["magento"]
        if path == "orders":
            assert find.get("searchCriteria[filter_groups][0][filters][0][field]", "updated_at") == "updated_at", find
            to = {"firstname": "Mag", "lastname": "Ento", "company": None, "street": ["70 Store St", "Apt 3"], "city": "Reno", "region": "Nevada", "region_code": "NV", "postcode": "89501", "country_id": "US", "telephone": "5550108"}
            one = lambda n, st: {"entity_id": n, "increment_id": f"{n:09}", "state": "complete" if any(x[0] == str(n) for x in told) else st, "created_at": "2026-12-30 01:00:00", "grand_total": price * 2, "customer_email": "mag@example.com", "shipping_description": "Flat Rate - Fixed", "billing_address": to,
                "items": [{"item_id": n * 10, "sku": sku, "name": name, "product_type": "configurable", "qty_ordered": 2, "price": price, "product_option": {"extension_attributes": {"custom_options": [{"option_id": "1", "option_value": "Blue"}]}}}, {"item_id": n * 10 + 1, "parent_item_id": n * 10, "sku": sku, "name": name, "qty_ordered": 2, "price": 0}],
                "extension_attributes": {"shipping_assignments": [{"shipping": {"address": to, "method": "flatrate_flatrate"}}]}}
            # Past the last page it sends the last one again.
            return give({"items": [one(801, "processing"), one(802, "new")], "total_count": 2})
        if path == "shipments":
            return give({"items": [{"tracks": [{"track_number": x[1]}]} for x in told if x[0] == find["searchCriteria[filter_groups][0][filters][0][value]"]], "total_count": 0})
        if m := re.fullmatch(r"order/(\d+)/ship", path):
            told.append((m[1], b["tracks"][0]["track_number"], b["tracks"][0]["carrier_code"], b["notify"], b.get("items")))
            return give(b'"5"')
        if path == "products":
            return give({"items": [{"sku": sku, "name": name}, {"sku": "279838", "name": "Hose"}], "total_count": 2})
        if path == "inventory/source-items":
            if how == "POST":
                for i in b["sourceItems"]:
                    assert i["source_code"] == "default" and i["status"] == (1 if i["quantity"] else 0), i
                    have[i["sku"]] = i["quantity"]
                return give([])
            return give({"items": [{"sku": sku, "source_code": "default", "quantity": have.get(sku, 9)}, {"sku": "279838", "source_code": "default", "quantity": 4}, {"sku": "279838", "source_code": "east", "quantity": 1}], "total_count": 3})
        return give({"message": "Request does not match any route."}, 404)
    if who == "squarespace":
        if auth != "Bearer sq-good" or not head.get("User-Agent"):
            return give({"message": "You are not authorized."}, 401)
        path = path.removeprefix("/1.0/commerce")
        if path == "/orders":
            one = lambda n, paid, test: {"id": f"sq{n}", "orderNumber": str(n), "createdOn": at(9).replace("Z", ".123Z"), "customerEmail": "sue@example.com", "testmode": test, "fulfillmentStatus": "FULFILLED" if any(x[0] == f"sq{n}" for x in told) else "PENDING", "paymentState": paid, "grandTotal": {"currency": "USD", "value": f"{price:.2f}"}, "shippingLines": [{"method": "UPS Ground"}],
                "shippingAddress": {"firstName": "Sue", "lastName": "Square", "address1": "40 Space St", "address2": None, "city": "Reno", "state": "NV", "countryCode": "US", "postalCode": "89501", "phone": "5550104"}, "lineItems": [{"id": f"sl{n}", "variantId": "sv1", "sku": sku, "productName": name, "quantity": 1, "unitPricePaid": {"value": f"{price:.2f}"}, "lineItemType": "PHYSICAL_PRODUCT", "variantOptions": [{"optionName": "Side", "value": "Left"}], "customizations": None, "imageUrl": f"{here}/pictures/sq.png"}]}
            return give({"result": [one(601, "PAID", False), one(602, "PAID", True)], "pagination": {"hasNextPage": False, "nextPageCursor": None}})
        if m := re.fullmatch(r"/orders/(\w+)/fulfillments", path):
            told.append((m[1], b["shipments"][0]["trackingNumber"], b["shouldSendNotification"], sorted(b["shipments"][0])))
            return give(b"", 204)
        if path == "/store_pages":
            return give({"storePages": [{"id": "page1", "isEnabled": True}]})
        if path == "/products" and how == "POST":
            put("squarespace", b, True)
            return give({"id": "sp1", "url": "https://sq.example.com/store/door-bin", "variants": [{"id": "spv1"}]}, 201)
        if path == "/products/sp1/images":
            assert b["file"] and b["name"], b
            kept["photos"].append("squarespace")
            return give({"imageId": "i1"}, 202)
        if path == "/products/sp1/variants/spv1":
            put("squarespace", {"variants": [b]}, False)
            return give({"id": "spv1"})
        if path == "/products/sp1":
            if how == "POST":
                put("squarespace", b, False)
            return give({"products": [{"id": "sp1", "url": "https://sq.example.com/store/door-bin", "variants": [{"id": "spv1"}]}]})
        if path == "/inventory":
            return give({"inventory": [{"variantId": "sv1", "sku": sku, "descriptor": name, "isUnlimited": False, "quantity": kept["squarespace"]["sv1"]}], "pagination": {"hasNextPage": False}})
        if path == "/inventory/adjustments" and head.get("Idempotency-Key"):
            for x in b["setFiniteOperations"]:
                kept["squarespace"][x["variantId"]] = x["quantity"]
            return give(b"", 204)
        return give({"message": "Not found"}, 404)
    # Any cart with a plugin for ShipStation
    if auth != "Basic " + base64.b64encode(b"ship:pass").decode():
        return give(b"No", 401, "text/plain")
    if q["action"] == ["shipnotify"]:
        told.append((q["order_number"][0], q["tracking_number"][0], q["carrier"][0], b["xml"]))
        return give(b"")
    assert re.fullmatch(r"\d\d/\d\d/\d{4} \d\d:\d\d", q["start_date"][0]), q
    sent = "shipped" if any(x[0] == "C-77" for x in told) else "paid"
    one = lambda no, state: f"""<Order><OrderID>{no}</OrderID><OrderNumber><![CDATA[{no}]]></OrderNumber><OrderDate>12/28/2026 5:07 PM</OrderDate><OrderStatus><![CDATA[{state}]]></OrderStatus><LastModified>12/28/2026 5:07 PM</LastModified><ShippingMethod><![CDATA[Ground]]></ShippingMethod><OrderTotal>{price}</OrderTotal>
      <Customer><CustomerCode>c</CustomerCode><BillTo><Name>Cara Cart</Name><Email>cara@example.com</Email></BillTo><ShipTo><Name><![CDATA[Cara & Co]]></Name><Address1>50 Cart St</Address1><City>Boise</City><State>ID</State><PostalCode>83702</PostalCode><Country>US</Country></ShipTo></Customer>
      <Items><Item><LineItemID>1</LineItemID><SKU>{sku}</SKU><Name><![CDATA[{name}]]></Name><ImageUrl></ImageUrl><Quantity>1</Quantity><UnitPrice>{price}</UnitPrice><Options><Option><Name>Kind</Name><Value>Deep</Value></Option></Options></Item><Item><SKU>OFF</SKU><Name>Coupon</Name><Quantity>1</Quantity><UnitPrice>-2</UnitPrice><Adjustment>true</Adjustment></Item></Items></Order>"""
    page = int(q["page"][0])
    give(f'<?xml version="1.0" encoding="utf-8"?>\n<Orders pages="2">{one("C-77", sent) if page == 1 else one("C-78", "awaiting_payment")}</Orders>'.encode(), kind="text/xml")
