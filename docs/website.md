# Linking a website of your own

OpenShip links to websites made with Wix, GoDaddy, WordPress (WooCommerce), Squarespace and Shopify by itself. Under **Stores**, press **Connect** beside *Your own website*, type its address, and follow the steps.

For every other website, OpenShip speaks the same language as a ShipStation *custom store*. Many carts have a plugin for that. Switch it on, and copy its address, name and password into OpenShip.

## For whoever made the website

Make one page on the site that answers two kinds of requests. It has to be on `https`. The name and password come as HTTP Basic authentication; answer `401` when they are wrong.

### 1. The list of orders

    GET https://myshop.com/orders?action=export&start_date=12/28/2026 00:00&end_date=12/29/2026 17:30&page=1

Give back every order that **changed** between the two times, whatever its state. Times are in UTC. With many orders, split them over pages and say how many there are in `pages`.

```xml
<?xml version="1.0" encoding="utf-8"?>
<Orders pages="1">
  <Order>
    <OrderID>1042</OrderID>
    <OrderNumber>1042</OrderNumber>
    <OrderDate>12/28/2026 17:07</OrderDate>
    <OrderStatus>paid</OrderStatus>
    <LastModified>12/28/2026 17:09</LastModified>
    <ShippingMethod><![CDATA[Standard]]></ShippingMethod>
    <OrderTotal>28.00</OrderTotal>
    <ShippingAmount>5.00</ShippingAmount>
    <Customer>
      <CustomerCode>buyer@example.com</CustomerCode>
      <BillTo><Name>Pat Doe</Name><Email>buyer@example.com</Email></BillTo>
      <ShipTo>
        <Name>Pat Doe</Name><Company></Company>
        <Address1>1 Example St</Address1><Address2></Address2>
        <City>Boise</City><State>ID</State><PostalCode>83702</PostalCode><Country>US</Country>
        <Phone>555 0100</Phone>
      </ShipTo>
    </Customer>
    <Items>
      <Item>
        <LineItemID>1</LineItemID><SKU>WPW10321304</SKU>
        <Name><![CDATA[Refrigerator Door Shelf Bin]]></Name>
        <ImageUrl>https://myshop.com/bin.jpg</ImageUrl>
        <Quantity>2</Quantity><UnitPrice>11.50</UnitPrice>
        <Options><Option><Name>Color</Name><Value>White</Value></Option></Options>
      </Item>
    </Items>
  </Order>
</Orders>
```

`OrderStatus` can be in your own words. OpenShip reads *paid*, *processing* or *awaiting shipment* as ready to ship, and knows *unpaid*, *pending*, *on hold*, *shipped*, *complete*, *cancelled* and *refunded*.

### 2. The tracking number

    POST https://myshop.com/orders?action=shipnotify&order_number=1042&carrier=usps&service=Ground Advantage&tracking_number=9400...

Mark the order as shipped, save the number, and answer with `200`. The body has the same in XML, with the items that are in the box. `NotifyCustomer` is `false` when OpenShip already emailed the buyer.
