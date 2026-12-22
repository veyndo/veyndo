# storefront/embed

What another website loads from a shop: one script (`/assets/elements.js`) with the kit's web elements and one published offer that sells.

## Modules

- [`elements.ts`](elements.ts): The entry of `/assets/elements.js`: styles, part elements, `<veyndo-document>` and `<veyndo-commerce-flow>`.
- [`flow-element.tsx`](flow-element.tsx): `<veyndo-commerce-flow>`: the live offer from [`shared/commerce`](../../shared/commerce/README.md), the guest cart and the way to the checkout.
- [`shop-client.ts`](shop-client.ts): The calls to the shop: anonymous reads and one guest cart.

## The element

```html
<script type="module" src="https://<shop address>/assets/elements.js"></script>
<veyndo-commerce-flow
  tenant="<shop ID>"
  profile="<offer ID>"
></veyndo-commerce-flow>
```

- `tenant` and `profile` are required. Without them the element names what is missing, sets `data-invalid` and asks no shop.
- `shop` is the shop's address when the script comes from elsewhere, `channel` a sales channel, `locale` the language (otherwise the page's `lang`). Prices and names come in the shop's own locale of that language, or in its main language when it does not have it.
- It shows price, times and steps as the shop answers them, reserves a time, fills one guest cart and hands that cart to the shop's own checkout with a link that works once. Terms, payment and the order stay there.
- Before the page leaves it fires `veyndo:checkout` with `{ address }`. A host that wants a window of its own calls `preventDefault()` and opens the address.
- Steps that need the shopper's account (a quote, an agreement) lead to the offer in the shop. The element never holds a sign-in.

Which calls the shop admits from another origin is listed in [`contracts/browser-reads.json`](../../../../contracts/browser-reads.json): the reads without any token, the cart calls with the cart's own token only.

## Verification

`npm test -- commerce-flow-element` and the journey `embedded-offer` of `scripts/browser_journeys.py`, which buys from a page on another origin.
