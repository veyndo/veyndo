/** The checkout choices that count for a cart, by the rule the server prices it with (`counted` in domain/travel.rs). */
import type {
  Cart,
  Selection,
} from "../../../../../frontend/src/shared/api/shop-api";
import { somethingTravels } from "../../../../../frontend/src/shared/commerce/arrivals";

/** When nothing travels, the buyer sees and confirms the address of the invoice only. An address for a delivery that was
 * chosen before then decides nothing: neither the country, nor the methods, nor whether the form is complete. Who has none
 * gets none, the country is that of the invoice all the same. */
export default function countedSelection(
  cart: Cart | undefined,
  selection: Selection,
): Selection {
  const { address, billingAddress } = selection;
  const country = billingAddress?.country ?? selection.country;
  if (
    !cart ||
    somethingTravels(cart) ||
    !billingAddress ||
    !cart.availableCountries.includes(country) ||
    (country === selection.country &&
      (!address || JSON.stringify(address) === JSON.stringify(billingAddress)))
  )
    return selection;
  return {
    ...selection,
    country,
    ...(address && {
      address: billingAddress,
      shippingAddressId: selection.billingAddressId ?? null,
    }),
  };
}
