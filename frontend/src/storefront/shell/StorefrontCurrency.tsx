/** Currency switching is a revision-bound server re-quote, scoped to tenant and sales channel; it takes its turn among the cart commands. */
import { useCurrencyText } from "../../shared/i18n/currency-i18n";
import { useStorefront } from "./StorefrontContext";
export default function StorefrontCurrency() {
  const { c } = useCurrencyText();
  const { cart, busy, run, actions } = useStorefront();
  if (!cart || (cart.availableCurrencies?.length ?? 0) < 2) return null;
  return (
    <div className="shop-currency-picker">
      <select
        aria-label={c("select")}
        value={cart.price.currency ?? "EUR"}
        disabled={busy || cart.status !== "open"}
        onChange={(e) => {
          const currency = e.target.value;
          void run(() => actions.changeCurrency(currency));
        }}
      >
        {cart.availableCurrencies?.map((code) => (
          <option key={code} value={code}>
            {code}
          </option>
        ))}
      </select>
    </div>
  );
}
