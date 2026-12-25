/** One-page checkout: server-reviewed selection, explicit purchase and durable provider handoff. */
import { useLegalText } from "../../../../../frontend/src/shared/i18n/legal-i18n";
import CheckoutLegal from "../../../../shop/ui/storefront/legal/CheckoutLegal";
import { useEffect, useRef, useState, type ReactNode } from "react";
import type {
  Cart,
  Order,
  Selection,
} from "../../../../../frontend/src/shared/api/shop-api";
import { AppSurfaceSlot } from "../../../../../frontend/src/shared/apps/AppSurfaces";
import { useShopText } from "../../../../../frontend/src/shared/i18n/shop-i18n";
import { useCheckoutText } from "../../../../../frontend/src/shared/i18n/checkout-i18n";
import { somethingTravels } from "../../../../../frontend/src/shared/commerce/arrivals";
import Icon from "../../../../../frontend/src/shared/ui/Icon";
import CheckoutDetails from "./CheckoutDetails";
import countedSelection from "./counted-selection";
import CheckoutSummary from "./CheckoutSummary";
import PaymentSession from "./PaymentSession";
import CheckoutPurchase from "./CheckoutPurchase";
import ChannelPreview from "../../../../../frontend/src/storefront/shell/ChannelPreview";
import CheckoutProgress from "./CheckoutProgress";
import CheckoutApproval from "./CheckoutApproval";
import { useB2BText } from "../../../../../frontend/src/shared/i18n/b2b-i18n";
export default function CheckoutPanel({
  cart,
  order,
  busy,
  onClose,
  onQuantity,
  onSelection,
  onBuy,
  onCoupons,
  onCart,
  requestError,
  notice,
  preview = false,
}: {
  /** What the shopper should know before the lines, such as another cart that waits. */
  notice?: ReactNode;
  preview?: boolean;
  requestError?: string;
  cart?: Cart;
  order?: Order;
  busy: boolean;
  onClose: () => void;
  onCart: (c: Cart) => void;
  onQuantity: (id: string, q: number) => void;
  onSelection: (s: Selection) => Promise<Cart>;
  onBuy: () => Promise<void>;
  onCoupons: (codes: string[]) => Promise<void>;
}) {
  const { s, money } = useShopText();
  const { x } = useCheckoutText();
  const { l } = useLegalText();
  const t = useB2BText();
  const ref = useRef<HTMLDialogElement>(null);
  const [chosen, setSelection] = useState<Selection>(
    cart?.checkout ?? {
      country: "DE",
      shippingMethodId: "pickup",
      paymentMethodId: "demo-card",
    },
  );
  const selection = countedSelection(cart, chosen);
  const [legalReady, setLegalReady] = useState(false);
  const acceptLegal = useRef<() => Promise<void>>(async () => {});
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");
  const [reviewedRevision, setReviewedRevision] = useState<number>();
  const identity = `${cart?.id}:${cart?.customerId ?? ""}`;
  useEffect(() => {
    ref.current?.showModal();
  }, []);
  // Preserve unsaved contact/address drafts when quantity or coupons refresh the cart.
  useEffect(() => {
    if (cart) {
      setSelection(cart.checkout);
      setReviewedRevision(undefined);
    }
  }, [identity]);
  const dirty =
    !!cart?.selectionNeedsConfirmation ||
    JSON.stringify(selection) !== JSON.stringify(cart?.checkout);
  const reviewed = !!cart && !dirty && reviewedRevision === cart.revision;
  const locked = busy || saving;
  const purchaseBlocked =
    !!cart?.b2b &&
    (!cart.b2b.budgetAvailable ||
      (cart.b2b.approvalRequired && cart.b2b.approval?.state !== "approved"));
  const close = () => {
    if (!locked) onClose();
  };
  const submit = async () => {
    if (!cart || locked || preview) return;
    setSaving(true);
    setError("");
    try {
      if (!reviewed) {
        const next = await onSelection(selection);
        setSelection(next.checkout);
        setReviewedRevision(next.revision);
      } else if (purchaseBlocked) {
        return;
      } else if (legalReady) {
        await acceptLegal.current();
        await onBuy();
      } else throw new Error(l("agree"));
    } catch (e) {
      setReviewedRevision(undefined);
      setError((e as Error).message);
    } finally {
      setSaving(false);
    }
  };
  return (
    <dialog
      ref={ref}
      className="shop-bag veyndo-checkout"
      onCancel={(e) => {
        if (locked) e.preventDefault();
        else close();
      }}
      onClick={(e) => {
        if (e.target === ref.current) close();
      }}
      aria-labelledby="bag-title"
    >
      <header className="bag-heading">
        <div>
          <p className="checkout-security">{x("secure")}</p>
          <h2 id="bag-title">{x("title")}</h2>
          <p>
            {x(
              cart?.lineItems.length && !somethingTravels(cart)
                ? "subtitleNothingShipped"
                : "subtitle",
            )}
          </p>
        </div>
        <button
          type="button"
          disabled={locked}
          aria-label={s("close")}
          onClick={close}
        >
          <Icon name="close" />
        </button>
      </header>
      {preview && <ChannelPreview />}
      <CheckoutProgress reviewed={reviewed} complete={!!order} />
      <div className="bag-body">
        {notice}
        <AppSurfaceSlot
          location="cart.summary"
          context={{ itemCount: cart?.lineItems.length ?? 0 }}
        />
        {!order && !!cart?.lineItems.length && (
          <AppSurfaceSlot
            location="checkout.summary"
            context={{ itemCount: cart.lineItems.length }}
          />
        )}
        {order ? (
          <section className="checkout-success">
            <Icon name="check" />
            <h3>
              {s("orderPlaced")} · {order.orderNumber}
            </h3>
            {order.payment.attemptId && cart ? (
              <PaymentSession
                autoRedirect
                id={order.payment.attemptId}
                token={cart.token}
              />
            ) : (
              <p>{s(order.payment.state)}</p>
            )}
            <button className="shop-secondary" onClick={close}>
              {x("back")}
            </button>
          </section>
        ) : !cart?.lineItems.length ? (
          <p>{s("empty")}</p>
        ) : (
          <div className="checkout-layout">
            <div className="checkout-form">
              <AppSurfaceSlot
                location="checkout.content"
                context={{ itemCount: cart.lineItems.length }}
              />
              <CheckoutDetails
                cart={cart}
                selection={selection}
                onChange={(patch) =>
                  setSelection((old) => ({ ...old, ...patch }))
                }
                onCart={onCart}
                busy={locked || preview}
                onSubmit={submit}
              />
              <CheckoutLegal
                token={cart.token}
                digital={!!cart.legal?.requiresDigital}
                onReady={(ready, accept) => {
                  setLegalReady(ready);
                  if (accept) acceptLegal.current = accept;
                }}
              />
              {!import.meta.env.VEYNDO_WITHOUT_B2B && (
                <CheckoutApproval
                  cart={cart}
                  reviewed={reviewed}
                  busy={locked || preview}
                  onBusy={setSaving}
                  onCart={(next) => {
                    if (
                      next.revision !== cart.revision ||
                      JSON.stringify([
                        next.checkout,
                        next.price,
                        next.lineItems,
                        next.currencyContext,
                      ]) !==
                        JSON.stringify([
                          cart.checkout,
                          cart.price,
                          cart.lineItems,
                          cart.currencyContext,
                        ])
                    )
                      setReviewedRevision(undefined);
                    onCart(next);
                  }}
                />
              )}
              {(error || requestError) && (
                <p className="shop-error" role="alert">
                  {error || requestError}
                </p>
              )}
            </div>
            <CheckoutSummary
              cart={cart}
              busy={locked || preview}
              reviewed={reviewed}
              onQuantity={onQuantity}
              onCoupons={async (codes) => {
                setSaving(true);
                try {
                  await onCoupons(codes);
                } finally {
                  setSaving(false);
                }
              }}
              onClose={close}
            />
          </div>
        )}
      </div>
      {!order && cart?.lineItems.length ? (
        <footer className="checkout-mobile-action">
          <div>
            <small>{s("total")}</small>
            <strong>{money(cart.price.totalPrice)}</strong>
          </div>
          <CheckoutPurchase
            busy={locked || preview}
            blockedLabel={
              reviewed && purchaseBlocked
                ? t(cart.b2b?.budgetAvailable ? "pending" : "budgetExceeded")
                : undefined
            }
            reviewed={reviewed}
            total={cart.price.totalPrice}
          />
        </footer>
      ) : null}
    </dialog>
  );
}
