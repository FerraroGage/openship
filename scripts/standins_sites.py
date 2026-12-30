"""Pretends to be the websites that OpenShip links to: Wix, GoDaddy, WooCommerce, Squarespace, and a cart that speaks
ShipStation's list of orders. Each has an order to ship, one that isn't paid, and answers the way its guide says."""
import base64, re

NEW = "00000000-0000-0000-0000-000000000000"
kept = {"wix": {"id": "wi1", "revision": "3", "quantity": 9}, "woo": {"11": 9, "12/21": 4}, "squarespace": {"sv1": 9}, "told": {}}


def answer(who, web, how, path, q, b, part, at, here):
    sku, name, price = part
    give, head = web.give, web.headers
    auth = head.get("Authorization") or ""
    told = kept["told"].setdefault(who, [])
    if who == "page":
        # The front page of a website made with Wix
        return give(b'<html><head><script src="https://static.parastorage.com/x.js"></script></head></html>', kind="text/html")
    if who == "wix":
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
        if path != "/" or not route.startswith("/wc/v3/"):
            return give(b"<html>Not found</html>", 404, "text/html")
        if (q.get("consumer_key"), q.get("consumer_secret")) != (["ck_good"], ["cs_good"]):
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
        if r == "products":
            return give([few(11, "simple", sku, kept["woo"]["11"]), few(12, "variable", "", None), few(13, "external", "X", None)])
        if r == "products/12/variations":
            return give([{**few(21, "variation", "279838", kept["woo"]["12/21"]), "attributes": [{"name": "Size", "option": "4 ft"}]}])
        if m := re.fullmatch(r"products/(\d+)(?:/variations/(\d+))?", r):
            kept["woo"][f"{m[1]}/{m[2]}" if m[2] else m[1]] = b["stock_quantity"]
            return give({"id": 1})
        return give({"message": "No route"}, 404)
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
