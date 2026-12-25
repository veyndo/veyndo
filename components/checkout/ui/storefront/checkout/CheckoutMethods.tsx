/** Method cards keep delivery and payment discoverable without concealing country restrictions. */
import SavedPaymentChoice from "./SavedPaymentChoice";
import type {
  Cart,
  Selection,
} from "../../../../../frontend/src/shared/api/shop-api";
import { useShopText } from "../../../../../frontend/src/shared/i18n/shop-i18n";
import { useCheckoutText } from "../../../../../frontend/src/shared/i18n/checkout-i18n";
import { somethingTravels } from "../../../../../frontend/src/shared/commerce/arrivals";
export default function CheckoutMethods({
  cart,
  selection,
  onChange,
  disabled,
}: {
  cart: Cart;
  selection: Selection;
  onChange: (p: Partial<Selection>) => void;
  disabled: boolean;
}) {
  const { s, money } = useShopText();
  const { x } = useCheckoutText();
  const shipping = (
    cart.shippingMethodOptions ?? cart.availableShippingMethods
  ).filter((v) => v.countries.includes(selection.country));
  const payments = (
    cart.paymentMethodOptions ?? cart.availablePaymentMethods
  ).filter(
    (v) =>
      (!v.restrictedCountries && !v.countries?.length) ||
      v.countries?.includes(selection.country),
  );
  return (
    <div className="checkout-methods">
      {[
        ...(somethingTravels(cart)
          ? [
              {
                key: "shippingMethodId" as const,
                title: s("shipping"),
                methods: shipping,
              },
            ]
          : []),
        {
          key: "paymentMethodId" as const,
          title: s("payment"),
          methods: payments,
        },
      ].map((group) => (
        <fieldset key={group.key} disabled={disabled}>
          <legend>{group.title}</legend>
          {!group.methods.length && <p role="status">{x("unavailable")}</p>}
          {group.methods.map((method) => (
            <label
              className={`checkout-method ${selection[group.key] === method.id ? "selected" : ""}`}
              key={method.id}
            >
              <input
                type="radio"
                name={group.key}
                value={method.id}
                checked={selection[group.key] === method.id}
                onChange={() =>
                  onChange({
                    [group.key]: method.id,
                    ...(group.key === "paymentMethodId"
                      ? { paymentFunding: null }
                      : {}),
                  })
                }
                required
              />
              <span>
                <strong>{s(method.name)}</strong>
                {method.description && <small>{method.description}</small>}
                {"mode" in method && method.mode === "simulated" && (
                  <small>{x("test")}</small>
                )}
                {"netDays" in method && !!method.netDays && (
                  <small>
                    {method.netDays === 1
                      ? x("payWithinDay")
                      : x("payWithin", { days: String(method.netDays) })}
                  </small>
                )}
                {"freeAbove" in method && method.freeAbove != null && (
                  <small>
                    {s("freeFrom")} {money(method.freeAbove)}
                  </small>
                )}
              </span>
              {"price" in method && <strong>{money(method.price)}</strong>}
            </label>
          ))}
        </fieldset>
      ))}
      <SavedPaymentChoice
        cart={cart}
        selection={selection}
        onChange={onChange}
        disabled={disabled}
      />
    </div>
  );
}
