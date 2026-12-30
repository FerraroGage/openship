"""Pretends to be ShipStation's API, version 1: a key and a secret, pages, 40 questions a minute, and times in Pacific time.
A made-up shop. Its orders #1001 and #1002 are the ones that the pretend Shopify in standins.py has too. The key is
"key" and the secret "secret". The second question about products is told to wait for a second."""
import base64
from datetime import datetime, timedelta, timezone

busy = [False]
day = lambda n: (datetime.now(timezone(timedelta(hours=-8))) - timedelta(days=n)).strftime("%Y-%m-%d")
to = lambda n, street="Example St": {"name": f"Shopper {n}", "company": None, "street1": f"{n} {street}", "street2": None, "street3": None, "city": "Boise", "state": "ID", "postalCode": "83702", "country": "US", "phone": "5550100", "residential": True}
item = lambda sku, name, n=1, price=14.0: {"orderItemId": 1, "lineItemKey": None, "sku": sku, "name": name, "imageUrl": None, "quantity": n, "unitPrice": price, "options": [], "warehouseLocation": "A-01"}
BIN, KIT = ("WPW10321304", "Refrigerator Door Shelf Bin"), ("279838", "Dryer Heating Element Kit")
STORES = [{"storeId": 5, "storeName": "My shop", "marketplaceId": 1, "marketplaceName": "Shopify", "active": True}, {"storeId": 6, "storeName": "Manual Orders", "marketplaceId": 0, "marketplaceName": "ShipStation", "active": True}]


def products():
    p = lambda sku, name, oz, place: {"productId": 1, "sku": sku, "name": name, "price": 14.0, "defaultCost": 4.1, "length": 12, "width": 9, "height": 6, "weightOz": oz, "internalNotes": "From the old list", "warehouseLocation": place, "upc": "", "active": True,
                                      "customsDescription": "Plastic shelf", "customsValue": 5, "customsTariffNo": "8418.99", "customsCountryCode": "MX", "aliases": None, "tags": None, "thumbnailUrl": None}
    return [p(*BIN, 18, "A-01"), p(*KIT, 22, "A-02"), p("", "No number", 3, "")] + [p(f"OLD-{n:03}", f"Old part {n}", 8, f"B-{n % 30:02}") for n in range(600)]


def order(n, no, status, lines, store=5, **more):
    return {"orderId": n, "orderNumber": no, "orderKey": f"key-{n}", "orderDate": f"{day(2)}T08:46:27.0000000", "orderStatus": status, "customerEmail": f"shopper{n}@example.com", "shipTo": to(n), "items": lines, "orderTotal": 19.4, "shippingAmount": 5.4,
            "customerNotes": None, "internalNotes": None, "holdUntilDate": None, "weight": {"value": 20, "units": "ounces"}, "dimensions": {"units": "inches", "length": 14, "width": 10, "height": 6}, "advancedOptions": {"storeId": store, "warehouseId": 2}, "tagIds": None, "userId": None, **more}


def shipment(n, order_, no, days, track, line, **more):
    return {"shipmentId": n, "orderId": order_, "orderNumber": no, "createDate": f"{day(days)}T10:15:00.0000000", "shipDate": day(days), "shipmentCost": 5.4, "insuranceCost": 0, "trackingNumber": track, "isReturnLabel": False, "carrierCode": "stamps_com",
            "serviceCode": "usps_ground_advantage", "packageCode": "package", "voided": False, "shipTo": to(order_, "Past St"), "weight": {"value": 20, "units": "ounces"}, "dimensions": {"units": "inches", "length": 12, "width": 9, "height": 6}, "shipmentItems": [line], **more}


PAST = [shipment(900 + n, 700 + n, f"#{500 + n}", 3 + n * 4, f"94001000000000000{n:05}", item(*(BIN if n % 2 else KIT))) for n in range(40)]
PAST.append(shipment(990, 700, "#500", 3, "9400100000000000099999", item(*BIN), voided=True))


def answer(web, how, path, q, at):
    if web.headers.get("Authorization") != "Basic " + base64.b64encode(b"key:secret").decode():
        return web.give({"message": "Unauthorized"}, 401)
    if how != "GET":
        return web.give({"message": "Nobody changes anything here."}, 500)
    get = lambda k, d="": q.get(k, [d])[0]
    if path == "/products" and not busy[0]:
        busy[0] = True
        web.send_response(429)
        for k, v in [("Retry-After", "1"), ("X-Rate-Limit-Limit", "40"), ("X-Rate-Limit-Remaining", "0"), ("X-Rate-Limit-Reset", "1"), ("Content-Length", "0")]:
            web.send_header(k, v)
        return web.end_headers()

    def page(name, rows):
        n, size = int(get("page", "1")), min(500, int(get("pageSize", "100")))
        web.give({name: rows[(n - 1) * size:n * size], "total": len(rows), "page": n, "pages": -(-len(rows) // size)})
    if path == "/products":
        return page("products", products())
    if path == "/orders":
        waits = [order(1001, "1001", "awaiting_shipment", [item(*BIN)], tagIds=[8, 9], internalNotes="Call before it ships", userId="U1"), order(3001, "M-3001", "awaiting_shipment", [item(*KIT)], store=6)]
        held = [order(1002, "1002", "on_hold", [item(*BIN)], holdUntilDate=day(-9))]
        gone = [order(p["orderId"], p["orderNumber"], "shipped", p["shipmentItems"], orderDate=f"{p['shipDate']}T07:00:00.0000000") for p in PAST if not p["voided"]]
        return page("orders", {"awaiting_shipment": waits, "on_hold": held, "shipped": gone}.get(get("orderStatus"), []))
    if path == "/shipments":
        return page("shipments", sorted([p for p in PAST if p["shipDate"] >= get("shipDateStart", "2000-01-01")], key=lambda p: p["shipDate"], reverse=True))
    if path == "/customers":
        return page("customers", [{"customerId": n, "name": f"Shopper {n}", "street1": f"{n} Example St", "city": "Boise", "state": "ID", "postalCode": "83702", "countryCode": "US", "email": f"shopper{n}@example.com"} for n in range(1, 30)])
    web.give({"/accounts/listtags": [{"tagId": 8, "name": "Fragile", "color": "#FF0000"}, {"tagId": 9, "name": "Ask first", "color": "#800080"}], "/stores": STORES, "/users": [{"userId": "U1", "userName": "kim1", "name": "Kim"}],
              "/warehouses": [{"warehouseId": 2, "warehouseName": "Main shop", "originAddress": to(12), "returnAddress": to(12), "isDefault": True}, {"warehouseId": 3, "warehouseName": "Garage", "originAddress": {**to(40, "Sample Rd"), "postalCode": "83651", "city": "Nampa"}, "isDefault": False}]}.get(path, {"message": "Not found"}))
