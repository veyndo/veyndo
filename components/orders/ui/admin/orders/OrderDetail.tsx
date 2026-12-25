/** Order workspace: server actions, exact-once commands, provider progress and visible event history. */
import { storefrontText } from "../../../../../frontend/src/kit/storefront";
import {
  AgreedTerms,
  agreedTerms,
} from "../../../../../frontend/src/shared/commerce/agreed-terms";
import { lineKey } from "../../../../../frontend/src/shared/commerce/cart-offers";
import { forApps } from "../../../../../frontend/src/shared/api/types";

import CoreExtensions from "../../../../../frontend/src/shared/apps/CoreExtensions";
import { useCrmText } from "../../../../../frontend/src/shared/i18n/crm-i18n";
import EntityHistory from "../../../../../frontend/src/shared/history/EntityHistory";
import { useActorName } from "../../../../../frontend/src/shared/history/actor-name";
import AddressCard from "../../../../../frontend/src/shared/customer/AddressCard";
import { useCustomerText } from "../../../../../frontend/src/shared/i18n/customer-i18n";
import "../../../../../frontend/src/shared/styles/customers.css";

import { useCallback, useEffect, useRef, useState } from "react";
import { useOperationsText } from "../../../../../frontend/src/shared/i18n/operations-i18n";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import OrderPaymentDelivery from "./OrderPaymentDelivery";
import type { Pieces, Quote, RecordedGoods } from "./GoodsBack";
import OrderReturns from "./OrderReturns";
import OrderWorkflow, {
  type OpenObligation,
  type OrderAction,
} from "./OrderWorkflow";
import { useOrderEventText } from "../../../../../frontend/src/shared/i18n/order-event-text";
import type { ShipmentPosition } from "./ShipmentSplit";
import ReceiptPanel from "./ReceiptPanel";
import ConfigurationSummary from "../../../../../frontend/src/shared/apps/ConfigurationSummary";
import { configurationSnapshots } from "../../../../../frontend/src/shared/api/configuration-types";
import { useUnsavedWorkspace } from "../../../../../frontend/src/shared/ui/useUnsavedWorkspace";
import {
  Badge,
  Button,
  Card,
  Field,
  Notice,
  Spinner,
  TextArea,
} from "../../../../../frontend/src/kit/ui";
import "./orders.css";
/** What an order still has to pay back for the goods of its returns, in minor units. */
const owedBack = (order: any) =>
  ((order.workflow?.openObligations ?? []) as OpenObligation[]).reduce(
    (sum, step) => sum + (step.owed?.amountMinor ?? 0),
    0,
  );
export default function OrderDetail({
  id,
  request,
  rights,
  onBack,
  download,
  onCustomer,
  onProduct,
  onDirtyChange,
}: {
  onDirtyChange?: (dirty: boolean) => void;
  onCustomer?: (email: string) => void;
  onProduct?: (id: string) => void;
  id: string;
  request: RequestFn;
  rights: string[];
  onBack: () => void;
  download: (path: string) => Promise<void>;
}) {
  const { o, locale } = useOperationsText();
  const { r } = useCrmText();
  const eventText = useOrderEventText();
  const actorName = useActorName();
  const { c } = useCustomerText();
  const [order, setOrder] = useState<any>(),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false),
    [feedback, setFeedback] = useState(""),
    [note, setNote] = useState("");
  const inflight = useRef(false);
  useUnsavedWorkspace(!!note.trim(), onDirtyChange);
  const retry = useRef<
    { signature: string; key: string; body: any } | undefined
  >(undefined);
  const load = useCallback(async () => {
    const next = await request(`/api/merchant/orders/${id}`);
    setOrder(next);
    return next;
  }, [request, id]);
  useEffect(() => {
    void load().catch((e) => setError(e.message));
  }, [load]);
  const run = async (fn: () => Promise<boolean | void>) => {
    if (inflight.current) return false;
    inflight.current = true;
    setBusy(true);
    setError("");
    setFeedback(o("processing"));
    try {
      const done = await fn();
      await load();
      if (done !== false) setFeedback(o("applied"));
      return done !== false;
    } catch (e) {
      // The reloaded order lists the steps this refusal names.
      setError(
        (e as Error & { pointer?: string }).pointer === "/openObligations"
          ? o("openObligations")
          : o((e as Error).message),
      );
      if ((e as Error & { status?: number }).status === 409)
        retry.current = undefined;
      setFeedback("");
      await load().catch(() => {});
      return false;
    } finally {
      inflight.current = false;
      setBusy(false);
    }
  };
  const transition = (
    a: OrderAction,
    tracking = "",
    trackingUrl = "",
    named: { amountMinor?: number } & Partial<RecordedGoods> = {},
  ) =>
    run(async () => {
      const signature = JSON.stringify({
        id,
        action: a.id,
        tracking,
        trackingUrl,
        named,
      });
      if (retry.current?.signature !== signature)
        retry.current = {
          signature,
          key: crypto.randomUUID(),
          body: {
            revision: order.revision,
            kind: a.kind,
            state: a.state,
            action:
              a.kind === "order" || a.id === "hand_over" ? a.id : undefined,
            deliveryIndex: a.deliveryIndex,
            trackingCode: tracking,
            trackingUrl: a.kind === "delivery" ? trackingUrl : undefined,
            returnId: a.returnId,
            ...named,
          },
        };
      const current = retry.current;
      const result = await request(`/api/merchant/orders/${id}/transition`, {
        ...current.body,
        requestKey: current.key,
      });
      setOrder({ ...order, ...result });
      retry.current = undefined;
    });
  /** Asks what is still to be paid for these pieces; the server answers with the order as it would be and changes nothing. Money that went back before counts, so it is what the order would owe more than now. */
  const quote = async (a: OrderAction, positions: Pieces[]): Promise<Quote> => {
    const would = await request(`/api/merchant/orders/${id}/transition`, {
      revision: order.revision,
      kind: a.kind,
      state: a.state,
      positions,
      refund: "owed",
      preview: true,
    });
    return {
      refundMinor: Math.max(0, owedBack(would) - owedBack(order)),
      creditMinor: would.returns.at(-1).creditMinor,
    };
  };
  /** The merchant confirms a step nothing else records; the rental behind a step moves on instead. */
  const confirmStep = ({ nodeKey, confirm }: OpenObligation) =>
    void run(async () => {
      if (confirm?.kind === "rental") {
        const { id: rental, action, revision } = confirm;
        await request("/api/merchant/commerce/rentals/transition", {
          id: rental,
          action,
          revision,
        });
        return;
      }
      const agreement = await request(
        `/api/merchant/commerce/agreements/${id}`,
      );
      await request("/api/merchant/commerce/agreements/settle", {
        agreementId: id,
        revision: agreement.revision ?? agreement.settlementRevision,
        obligation: nodeKey,
      });
    });
  const money = (n: number) =>
    new Intl.NumberFormat(locale, {
      style: "currency",
      currency: order?.cart.price.currency ?? "EUR",
    }).format(n);
  if (!order) return <p role="status">{error || o("processing")}</p>;
  return (
    <>
      <div className="orders-toolbar">
        <Button onClick={onBack}>← {r("back")}</Button>
        <Button
          disabled={busy}
          onClick={() => void run(() => load().then(() => true))}
        >
          {o("refresh")}
        </Button>
      </div>
      <CoreExtensions
        objectId={id}
        extensions={order.extensions}
        omittedExtensions={order.omittedExtensions}
        request={forApps(request)}
      />
      <div className="orders-heading">
        <div>
          <small className="orders-eyebrow">{o("order")}</small>
          <h2>{order.orderNumber}</h2>
          <p>
            {order.customerEmail &&
            (order.orderCustomer?.customerId ||
              order.orderCustomer?.guest === true) &&
            onCustomer &&
            rights.includes("customers.read") ? (
              <button
                type="button"
                className="entity-link"
                onClick={() => onCustomer(order.customerEmail)}
              >
                {order.customerEmail}
              </button>
            ) : (
              (order.customerEmail ?? "—")
            )}{" "}
            · {new Date(order.createdAt).toLocaleString(locale)}
          </p>
        </div>
        <div className="orders-total">
          <small className="orders-eyebrow">{o("orderTotal")}</small>
          <strong>{money(order.cart.price.totalPrice)}</strong>
        </div>
      </div>
      {error && <Notice tone="danger">{error}</Notice>}
      {feedback && (
        <Notice tone={busy ? "accent" : "positive"}>
          {busy ? (
            <>
              <Spinner decorative /> {feedback}
            </>
          ) : (
            feedback
          )}
        </Notice>
      )}
      <OrderWorkflow
        order={order}
        busy={busy}
        canEdit={rights.includes("orders.write")}
        onAction={(action) => void transition(action)}
        onConfirm={confirmStep}
      />
      <div className="orders-detail-grid">
        <Card
          level={2}
          title={o("items")}
          actions={<Badge>{order.cart.lineItems.length}</Badge>}
        >
          <div className="orders-items shared-columns">
            {order.cart.lineItems.map((item: any) => (
              <div className="operation-row" key={lineKey(item)}>
                <div>
                  {onProduct &&
                  rights.includes("catalog.read") &&
                  (item.type == null || item.type === "product") &&
                  typeof item.referencedId === "string" ? (
                    <button
                      type="button"
                      className="entity-link"
                      onClick={() => onProduct(item.referencedId)}
                    >
                      <strong>{item.label}</strong>
                    </button>
                  ) : (
                    <strong>{item.label}</strong>
                  )}
                  <small>{item.referencedId}</small>
                  <AgreedTerms offer={item.offer} locale={locale} />
                  <ConfigurationSummary
                    configurations={configurationSnapshots(item)}
                    language={locale}
                  />
                </div>
                <span>× {item.quantity}</span>
                <strong>
                  {agreedTerms(item.offer, locale).byUsage &&
                  !item.price.totalPrice
                    ? storefrontText(locale)("priceByUsage")
                    : money(item.price.totalPrice)}
                </strong>
              </div>
            ))}
          </div>
          <div className="customer-address-grid orders-addresses">
            <div>
              <small className="orders-eyebrow">{c("billingAddress")}</small>
              <AddressCard
                address={
                  order.billingAddress ?? order.cart.checkout?.billingAddress
                }
              />
            </div>
            {/* The buyer of a sale that was paid at the register took the goods along, and of a booking nothing is sent. */}
            {!order.workflow?.atRegister && !!order.deliveries.length && (
              <div>
                <small className="orders-eyebrow">{c("shippingAddress")}</small>
                <AddressCard
                  address={
                    order.shippingAddress ?? order.cart.checkout?.address
                  }
                />
              </div>
            )}
          </div>
          <small>{c("snapshotHint")}</small>
        </Card>
        <OrderPaymentDelivery
          order={order}
          busy={busy}
          rights={rights}
          onAction={(action, tracking, trackingUrl) =>
            void transition(action, tracking, trackingUrl)
          }
          onSplit={(index: number, positions: ShipmentPosition[]) =>
            run(async () => {
              const signature = JSON.stringify({
                operation: "delivery.split",
                id,
                index,
                positions,
              });
              if (retry.current?.signature !== signature)
                retry.current = {
                  signature,
                  key: crypto.randomUUID(),
                  body: {
                    revision: order.revision,
                    deliveryIndex: index,
                    positions,
                  },
                };
              const current = retry.current;
              await request(`/api/merchant/orders/${id}/deliveries/split`, {
                ...current.body,
                requestKey: current.key,
              });
              retry.current = undefined;
            })
          }
          onChanged={load}
        />
      </div>
      <OrderReturns
        order={order}
        busy={busy}
        canEdit={rights.includes("orders.write")}
        onRecord={(action, goods) => transition(action, "", "", goods)}
        onQuote={quote}
        onRefunded={(action, amountMinor) =>
          void transition(action, "", "", { amountMinor })
        }
      />
      {rights.includes("documents.read") && (
        <ReceiptPanel
          order={order}
          request={request}
          canCreate={rights.includes("documents.create")}
          download={download}
        />
      )}
      <EntityHistory
        request={request}
        entity="order"
        id={id}
        revision={order.revision}
      />
      <Card level={2} title={o("activity")}>
        {rights.includes("orders.write") && (
          <form
            className="orders-note"
            onSubmit={(e) => {
              e.preventDefault();
              void run(async () => {
                await request(`/api/merchant/orders/${id}/notes`, {
                  revision: order.revision,
                  text: note,
                });
                setNote("");
              });
            }}
          >
            <Field label={o("note")}>
              <TextArea
                value={note}
                onChange={(e) => setNote(e.target.value)}
                required
                maxLength={4000}
              />
            </Field>
            <Button type="submit" tone="primary" disabled={busy}>
              {o("addNote")}
            </Button>
          </form>
        )}
        <div className="orders-timeline">
          {order.activity.map((event: any) => (
            <div className="orders-event" key={event.id}>
              <span className="orders-event-dot" aria-hidden="true" />
              <div>
                <small>
                  {new Date(event.createdAt).toLocaleString(locale)} ·{" "}
                  {actorName(event.actor, event.actorName)}
                </small>
                <p>{eventText(event, order.workflow)}</p>
                {event.kind === "flow" && (
                  <Badge>
                    {o("flow")} · {event.data.event}
                  </Badge>
                )}
              </div>
            </div>
          ))}
        </div>
      </Card>
    </>
  );
}
