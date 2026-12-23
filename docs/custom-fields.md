# Custom fields and types

A custom type adds validated fields to native objects without an app: products, variants,
categories, customers, carts, line items and orders. Types come from the API, MCP or Studio
(**Developers → API & integrations → Custom types**); app manifests that extend native objects
(`extends`) are listed beside them read-only.

## Defining a type

| Request | Right |
| --- | --- |
| `GET /api/merchant/custom-types?resource=order` | any member |
| `POST /api/merchant/custom-types` `{"definition":{…}}` | `developer.manage` |
| `PUT /api/merchant/custom-types/{id}` `{"definition":{…},"revision":n}` | `developer.manage` |
| `DELETE /api/merchant/custom-types/{id}?revision=n` | `developer.manage` |

```json
{"id":"fulfilment","resources":["order","cart"],
 "label":{"en-GB":"Fulfilment"},
 "fields":[
  {"name":"warehouse","kind":"enum","values":["north","south"],"indexed":true,"label":{"en-GB":"Warehouse"}},
  {"name":"giftNote","kind":"text","localized":true,"label":{"en-GB":"Gift note"}}]}
```

Kinds are `string`, `text` (translatable, always `localized`), `integer`, `number`, `boolean`,
`date`, `dateTime` and `enum`. The resources are `product`, `variant`, `category`, `customer`,
`cart`, `line-item` and `order`. Labels need the shop's main language and accept every enabled
content language. A cart type must also apply to orders: placing an order copies the cart's values.

Limits per shop and type: 100 types, 50 fields per type, 8 indexed fields, 4 public (storefront
filter) fields, 16 KiB of values per object, values on at most 200 line items and 64 KiB for an
object with its line items. `string`, `integer`, `boolean`, `date` and `enum` fields can be indexed.
A public field is indexed and belongs to a type for products, variants or categories only. An update must be
compatible: no removed fields, no changed kinds, no new required fields, enum values and maximum
lengths only grow. A type in use cannot be deleted.

## Values

`PUT /api/merchant/custom-fields/{resource}/{id}` (`?lineItem=` for a cart or order line) with
`{"type":"fulfilment","fields":{"warehouse":"north"},"revision":0}` validates the values against
the type and the shop's languages, stores them on the object under revision CAS and emits
`{resource}.custom_fields_changed` through the outbox. `null` removes one value; `"type":null`
removes them all. A translatable value inherits the main language when a language is missing; an
explicitly empty string stays empty. Reading needs the owner's read right (`catalog.read`, `orders.read`, or `customers.read`
with `customers.pii`); writing also needs its write right (`catalog.write`, `customers.write`,
`orders.write`).

## Search, filters and exports

Indexed fields are exact-match filters:
`GET /api/merchant/custom-fields/order?type=fulfilment&filter=[{"field":"warehouse","value":"north"}]`
and the order list (`customType`, `customFilter`), with at most four conditions. The search answers
up to 200 objects per page (`limit`, 50 without it) and continues with `after`.
They use a GIN containment index per owner.
Public product and variant fields become storefront facets in the
[storefront listing](storefront-listing.md) (`custom:<field>`). Values appear in events, [bulk exports](bulk-exports.md),
[webhooks](webhooks.md) and the MCP operations `merchant.custom.types`,
`merchant.custom.type.save`, `merchant.custom.values`, `merchant.custom.values.set` and
`merchant.custom.search`.
