/** Names the carts that wait beside the open one and takes one of them up again. */
import { Button, Notice } from "../../kit/ui";
import type { Cart } from "../../shared/api/shop-api";
import { useShopText } from "../../shared/i18n/shop-i18n";
import { separateOrderText as text } from "./separate-order-i18n";
import "../styles/waiting-carts.css";

export default function WaitingCarts({
  carts,
  busy,
  onOpen,
}: {
  carts: Cart[];
  busy?: boolean;
  onOpen: (cart: Cart) => void;
}) {
  const { locale } = useShopText();
  return (
    <div className="waiting-carts">
      {carts.map((cart) => {
        const count = cart.lineItems.reduce((n, line) => n + line.quantity, 0);
        const total = new Intl.NumberFormat(locale, {
          style: "currency",
          currency: cart.price.currency ?? "EUR",
        }).format(cart.price.totalPrice);
        return (
          <Notice
            key={cart.token}
            tone="accent"
            action={
              <Button
                type="button"
                disabled={busy}
                onClick={() => onOpen(cart)}
              >
                {text("open")}
              </Button>
            }
          >
            {text("waiting", {
              items: count === 1 ? text("oneItem") : text("items", { count }),
              total,
            })}
          </Notice>
        );
      })}
    </div>
  );
}
