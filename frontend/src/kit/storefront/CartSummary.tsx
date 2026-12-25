/** Cart summary part: priced lines with quantity controls, discounts, taxes and totals from the server cart. */
import { z } from "zod";
import { Button } from "../ui";
import { amount, currency, definePart, locale, url } from "./contract";
import { arrivalText, money, storefrontText } from "./storefront-i18n";

const count = z.number().int().min(1).max(100000);
/** When goods arrive: a day or a span of days, or the start of the booked time they are needed for. */
const arrival = z.object({
  earliest: z.string().max(40),
  latest: z.string().max(40),
  startsAt: z.number().int().optional(),
  pickup: z.boolean().optional(),
});

export const cartSummary = definePart({
  id: "cart-summary",
  version: 1,
  schema: z.object({
    locale,
    currency,
    lines: z
      .array(
        z.object({
          id: z.string().min(1).max(200),
          label: z.string().min(1).max(300),
          quantity: count,
          unitPrice: amount.optional(),
          total: amount,
          url: url.optional(),
          image: url.optional(),
          minPurchase: count.default(1),
          purchaseSteps: count.default(1),
          maxPurchase: count.optional(),
          /** The line can be taken out but keeps its quantity, because a time is reserved for it. */
          fixed: z.boolean().optional(),
          /** What was agreed beside the price, one sentence each: a booked time, how often the price is due, what usage costs. */
          notes: z.array(z.string().min(1).max(400)).max(5).optional(),
          /** Usage decides the price, so a line without an amount says that instead of zero. */
          byUsage: z.boolean().optional(),
        }),
      )
      .max(200),
    subtotal: amount.optional(),
    discounts: z
      .array(
        z.object({
          id: z.string().min(1).max(200),
          label: z.string().max(300),
          amount,
        }),
      )
      .max(50)
      .default([]),
    shipping: amount.optional(),
    tax: amount.optional(),
    total: amount,
    /** The first delivery, for a host that states only one. */
    delivery: arrival.optional(),
    /** Every delivery of the order; none when nothing of it travels. */
    deliveries: z.array(arrival).max(50).optional(),
    priceKind: z.enum(["gross", "net"]).default("gross"),
    /** Disables the quantity controls while the host waits for the server. */
    busy: z.boolean().default(false),
  }),
  config: z.object({ showCheckout: z.boolean().default(true) }),
  Component: function CartSummary(props) {
    const t = storefrontText(props.locale);
    const m = (value: number) => money(props.locale, props.currency, value);
    const items = props.lines.reduce((n, line) => n + line.quantity, 0);
    const change = props.onQuantity;
    const arrivals = (
      props.deliveries ?? (props.delivery ? [props.delivery] : [])
    ).map((arrival) => arrivalText(props.locale, arrival));
    const counted = (line: (typeof props.lines)[number]) =>
      !!line.byUsage && !line.total;
    return (
      <section className="vy-sf-cart" aria-label={t("summary")}>
        <h3 className="vy-sf-cart-title">
          {t("summary")} <span>{items}</span>
        </h3>
        {!props.lines.length && <p>{t("emptyCart")}</p>}
        <div className="vy-sf-cart-lines">
          {props.lines.map((line) => (
            <article className="vy-sf-cart-line" key={line.id}>
              <a
                href={line.url}
                onClick={() => props.onOpen?.({ kind: "line", id: line.id })}
              >
                {line.image && (
                  <img
                    src={line.image}
                    alt=""
                    width="48"
                    height="48"
                    loading="lazy"
                  />
                )}
                <strong>{line.label}</strong>
                {/* A line that can be changed shows its quantity below. */}
                {!(counted(line) && change) && (
                  <small>
                    {line.unitPrice !== undefined && !counted(line)
                      ? `${m(line.unitPrice)} · ${t(props.priceKind)}`
                      : `${t("quantity")}: ${line.quantity}`}
                  </small>
                )}
                {line.notes?.map((note) => (
                  <small className="vy-sf-cart-note" key={note}>
                    {note}
                  </small>
                ))}
                {props.renderLineDetail?.(line.id)}
              </a>
              <strong>
                {counted(line) ? t("priceByUsage") : m(line.total)}
              </strong>
              {change && (
                <>
                  {line.fixed ? (
                    <small>
                      {t("quantity")}: {line.quantity}
                    </small>
                  ) : (
                    <div className="vy-sf-stepper">
                      <button
                        type="button"
                        disabled={
                          props.busy || line.quantity <= line.minPurchase
                        }
                        aria-label={`${t("quantity")} − ${line.label}`}
                        onClick={() =>
                          change({
                            lineId: line.id,
                            quantity: line.quantity - line.purchaseSteps,
                          })
                        }
                      >
                        −
                      </button>
                      <span>{line.quantity}</span>
                      <button
                        type="button"
                        disabled={
                          props.busy ||
                          (line.maxPurchase !== undefined &&
                            line.quantity + line.purchaseSteps >
                              line.maxPurchase)
                        }
                        aria-label={`${t("quantity")} + ${line.label}`}
                        onClick={() =>
                          change({
                            lineId: line.id,
                            quantity: line.quantity + line.purchaseSteps,
                          })
                        }
                      >
                        +
                      </button>
                    </div>
                  )}
                  <button
                    type="button"
                    className="vy-sf-text-button"
                    disabled={props.busy}
                    onClick={() => change({ lineId: line.id, quantity: 0 })}
                  >
                    {t("remove")}
                  </button>
                </>
              )}
            </article>
          ))}
        </div>
        {props.slot?.("beforeTotals")}
        <dl className="vy-sf-totals">
          {props.subtotal !== undefined && (
            <div>
              <dt>{t("subtotal")}</dt>
              <dd>{m(props.subtotal)}</dd>
            </div>
          )}
          {props.discounts.map((d) => (
            <div key={d.id}>
              <dt>{d.label || t("discount")}</dt>
              <dd>−{m(d.amount)}</dd>
            </div>
          ))}
          {props.shipping !== undefined && (
            <div>
              <dt>{t("shipping")}</dt>
              <dd>{m(props.shipping)}</dd>
            </div>
          )}
          {props.tax !== undefined && (
            <div>
              <dt>{t("tax")}</dt>
              <dd>{m(props.tax)}</dd>
            </div>
          )}
          <div className="vy-sf-total">
            <dt>{t("total")}</dt>
            <dd>{m(props.total)}</dd>
          </div>
        </dl>
        {arrivals.map((text) => (
          <p className="vy-sf-delivery" key={text}>
            {text}
          </p>
        ))}
        {props.slot?.("afterTotals")}
        {props.onCheckout && props.lines.length > 0 && (
          <Button type="button" tone="primary" onClick={props.onCheckout}>
            {t("checkout")}
          </Button>
        )}
      </section>
    );
  },
});
