/** Review owner-rated offers and recover a confirmed agreement from its native idempotency key. */
import { type ReactNode, useEffect, useRef, useState } from "react";
import { storefrontText, money } from "../../kit/storefront";
import { Button, Notice } from "../../kit/ui";
import {
  invokeOperation,
  isOperation,
  type OperationInputs,
} from "@veyndo/commerce-client/operations";
import type { Surface, OfferSelection } from "@veyndo/ui-headless";

type Period = "day" | "week" | "month" | "quarter" | "year";
type Offer = {
  lines: {
    entry: string;
    subject: { id: string };
    charge:
      | { kind: "recurring"; period: Period }
      | { kind: "once" }
      | { kind: "metered"; unit: string };
  }[];
  offerId: string;
  offerVersion: number;
  modelId: string;
  currency: string;
};
type Terms = {
  quantity: number;
  charges: { entry: string; grossMinor: number }[];
  offer: Offer;
  dueNowMinor: number;
  futureMinor: number;
  currencyScale: number;
};
type Quote = { quoteId: string; digest: string; terms: Terms };
type Receipt = {
  quoteId: string;
  agreementId: string;
  quoteDigest: string;
  terms: Terms;
};
type Intent = { quoteId: string; idempotencyKey: string; digest: string };
type Recovery = { intent: Intent; confirmed: boolean };

export function CommercialOffers({
  tenant,
  surface,
  locale,
  channel,
  render,
}: {
  tenant: string;
  surface: Surface;
  locale: string;
  channel: string;
  render: (selection: OfferSelection) => ReactNode;
}) {
  const { profileId } = surface;
  const t = storefrontText(locale);
  const controls = useRef<HTMLElement>(null);
  const [offers, setOffers] = useState<Offer[]>([]);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [quote, setQuote] = useState<Quote>();
  const [receipt, setReceipt] = useState<Receipt>();
  const [pending, setPending] = useState<Intent>();
  const [quantity, setQuantity] = useState("1");
  const key = "veyndo:quote:" + JSON.stringify([tenant, channel, profileId]);
  const buyer = "veyndo:buyer:" + tenant;

  async function run<T>(
    operation: string,
    args: Record<string, unknown>,
  ): Promise<T> {
    const task = surface.tasks.find((task) =>
      task.actions.some((action) => action.operation === operation),
    );
    const action = task?.actions.find(
      (action) => action.operation === operation,
    );
    if (
      !task ||
      !action ||
      !isOperation(operation) ||
      action.contract.name !== operation ||
      !action.fromStates.includes(task.initialState)
    )
      throw Error();
    // Only the explicit acceptance button can request a write. Automatic reads cannot approve.
    if (action.requiresApproval !== (operation === "commerce.quotes.confirm"))
      throw Error();
    const token = sessionStorage.getItem(buyer) ?? crypto.randomUUID();
    sessionStorage.setItem(buyer, token);
    const result = await invokeOperation(
      async (_, input) => {
        const response = await fetch("/store-api/commerce/tasks/invoke", {
          method: "POST",
          headers: {
            "x-tenant": tenant,
            "x-commerce-buyer-token": token,
            "sw-sales-channel-id": channel,
            "Content-Type": "application/json",
          },
          body: JSON.stringify({
            profileId,
            channel: surface.channel,
            taskId: task.id,
            state: task.initialState,
            actionId: action.id,
            confirm: action.requiresApproval,
            arguments: input,
          }),
        });
        if (!response.ok) throw Error(String(response.status));
        return response.json();
      },
      operation,
      args as OperationInputs[typeof operation],
    );
    if (result.status !== "ok" || result.nextState !== action.toState)
      throw Error();
    return result.data as T;
  }
  async function requestQuote(offer: Offer) {
    setError("");
    setBusy(true);
    try {
      const answer = await run<Quote>("commerce.offers.request", {
        offerId: offer.offerId,
        offerVersion: offer.offerVersion,
        quantity: Number(quantity),
      });
      if (
        answer.terms.offer.modelId !== profileId ||
        answer.terms.offer.offerId !== offer.offerId ||
        answer.terms.offer.offerVersion !== offer.offerVersion
      )
        throw Error();
      setQuote(answer);
    } catch {
      setError(t("loadFlowFailed"));
    } finally {
      setBusy(false);
    }
  }

  async function confirm(intent: Intent, readOnly = false) {
    setError("");
    setBusy(true);
    setPending(intent);
    try {
      if (!readOnly)
        sessionStorage.setItem(
          key,
          JSON.stringify({ intent, confirmed: false }),
        );
      const answer = await run<Receipt>(
        readOnly ? "commerce.quotes.receipt" : "commerce.quotes.confirm",
        { quoteId: intent.quoteId, idempotencyKey: intent.idempotencyKey },
      );
      if (
        !answer.agreementId ||
        answer.quoteId !== intent.quoteId ||
        answer.quoteDigest !== intent.digest ||
        answer.terms.offer.modelId !== profileId
      )
        throw Error();
      sessionStorage.setItem(key, JSON.stringify({ intent, confirmed: true }));
      setReceipt(answer);
      setPending(undefined);
      setQuote(undefined);
    } catch {
      setError(t("quoteFailed"));
    } finally {
      setBusy(false);
    }
  }

  useEffect(() => {
    let active = true;
    void run<{ offers: Offer[] }>("commerce.offers.list", { profileId })
      .then(({ offers }) => {
        if (active)
          setOffers(offers.filter((item) => item.modelId === profileId));
      })
      .catch(() => {
        if (active) setError(t("loadFlowFailed"));
      });
    try {
      const saved = sessionStorage.getItem(key);
      if (saved) {
        const { intent, confirmed } = JSON.parse(saved) as Recovery;
        // Never auto-submit an uncertain or unconfirmed intent after a navigation.
        if (typeof confirmed === "boolean") void confirm(intent, true);
      }
    } catch {
      setError(t("loadFlowFailed"));
    }
    return () => {
      active = false;
    };
  }, [key]);

  const terms = quote?.terms ?? receipt?.terms;
  const amount = (minor: number) =>
    terms &&
    money(locale, terms.offer.currency, minor / 10 ** terms.currencyScale);
  return (
    <>
      {render({
        offers: offers.map(({ offerId, offerVersion }) => ({
          offerId,
          offerVersion,
        })),
        choose: (offer) => {
          const selected = offers.find(
            (item) =>
              item.offerId === offer.offerId &&
              item.offerVersion === offer.offerVersion,
          );
          if (!selected || busy || quote || receipt || pending) return;
          controls.current?.focus();
          controls.current?.scrollIntoView({ block: "center" });
          // The guest can only focus a published offer. A human requests the quote here.
          controls.current
            ?.querySelectorAll("button")
            [offers.indexOf(selected)]?.focus();
        },
      })}
      <section
        className="vy-sf-flow"
        ref={controls}
        tabIndex={-1}
        aria-label={t("quote")}
      >
        {error && <Notice tone="danger">{error}</Notice>}
        {!quote && !pending && !receipt && offers.length > 0 && (
          <form
            className="vy-sf-flow-actions"
            onSubmit={(event) => event.preventDefault()}
          >
            <label>
              {t("quantity")}
              <input
                type="number"
                min={1}
                required
                value={quantity}
                onChange={(event) => setQuantity(event.target.value)}
              />
            </label>
            {offers.map((offer) => (
              <Button
                type="button"
                key={JSON.stringify([offer.offerId, offer.offerVersion])}
                disabled={
                  busy ||
                  !Number.isSafeInteger(Number(quantity)) ||
                  Number(quantity) < 1
                }
                onClick={() => void requestQuote(offer)}
              >
                {t("requestQuote")} · {offer.offerId} ({offer.offerVersion})
              </Button>
            ))}
          </form>
        )}
        {terms && (
          <>
            <h2>{terms.offer.offerId}</h2>
            <ul>
              {terms.offer.lines.map((line) => {
                const charged = terms.charges.find(
                  (item) => item.entry === line.entry,
                );
                return (
                  <li key={line.entry}>
                    {terms.quantity} × {line.subject.id} ·{" "}
                    {charged && amount(charged.grossMinor)} ·{" "}
                    {line.charge.kind === "recurring"
                      ? t(line.charge.period)
                      : line.charge.kind === "metered"
                        ? t("perUnit", { unit: line.charge.unit })
                        : t("once")}
                  </li>
                );
              })}
            </ul>
            <dl>
              <dt>{t("dueNow")}</dt>
              <dd>{amount(terms.dueNowMinor)}</dd>
              <dt>{t("dueLater")}</dt>
              <dd>{amount(terms.futureMinor)}</dd>
            </dl>
            <details>
              <summary>{t("detailsTerms")}</summary>
              <pre style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>
                {JSON.stringify(terms.offer, null, 2)}
              </pre>
            </details>
          </>
        )}
        {quote && !pending && (
          <>
            <Button
              type="button"
              tone="primary"
              disabled={busy}
              onClick={() =>
                void confirm({
                  quoteId: quote.quoteId,
                  digest: quote.digest,
                  idempotencyKey: crypto.randomUUID(),
                })
              }
            >
              {t("acceptQuote")}
            </Button>
            <Button
              type="button"
              disabled={busy}
              onClick={() => setQuote(undefined)}
            >
              {t("back")}
            </Button>
          </>
        )}
        {pending && (
          <Button
            type="button"
            disabled={busy}
            onClick={() => void confirm(pending, true)}
          >
            {t("retryReceipt")}
          </Button>
        )}
        {receipt && (
          <>
            <output>
              {t("agreement")} · {receipt.agreementId}
            </output>
            <Button
              type="button"
              disabled={busy}
              onClick={() => {
                sessionStorage.removeItem(key);
                setReceipt(undefined);
              }}
            >
              {t("continueShopping")}
            </Button>
          </>
        )}
      </section>
    </>
  );
}
