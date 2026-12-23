/** One published offer as a shopper uses it: its live sections, the steps its model declares and what each of them does. The storefront page and the embeddable element render exactly this. */
import { useState } from "react";
import {
  actionText,
  CommerceFlow,
  storefrontText,
  type StorefrontTaskBundle,
} from "../../kit/storefront";
import { useQuery } from "../../kit/query";
import { Button, Notice } from "../../kit/ui";
import { buyerVerb, useBuyerActions } from "./buyer-actions";
import {
  addOffer,
  CapacityPanel,
  EntitlementPanel,
  OfferPanel,
  UsagePanel,
  type PanelNotice,
} from "./OfferPanels";
import {
  useCapacity,
  useOffer,
  useOfferShop,
  type Offer,
  type OfferProduct,
} from "./offer-session";

const CHOICES = 50;
/** The operations that put the whole offer in the cart; the order itself is placed in the checkout. */
const buys = new Set(["cart.create", "cart.offer", "checkout.complete"]);
const reserves = (operation: string) =>
  operation === "commerce.capacity.reserve" ||
  buyerVerb(operation) === "reserve_allocation";

/** The steps the shop resolves for the offer. */
export function useOfferSteps(profile: string) {
  const { scope, request } = useOfferShop();
  const query = useQuery<StorefrontTaskBundle>(
    ["offers", scope, "steps", profile],
    async () =>
      (await request(
        `/store-api/commerce/tasks/${encodeURIComponent(profile)}`,
      )) as StorefrontTaskBundle,
    { enabled: !!profile, staleMs: 15_000 },
  );
  return { bundle: query.data, failed: query.status === "error" };
}

/** The state of one offer on a page and `run`, which does what a declared action really does here and says what came of it. */
export function useOfferFlow(
  profile: string,
  pageProducts: OfferProduct[],
  locale: string,
) {
  const t = storefrontText(locale);
  const { scope, request, accountHref } = useOfferShop();
  const [productId, setProductId] = useState("");
  const [picked, setPicked] = useState("");
  const [notice, setNotice] = useState<PanelNotice>();
  const [busy, setBusy] = useState(false);
  const search = async () =>
    (await request("/store-api/product", { limit: CHOICES })) as {
      elements?: OfferProduct[];
      total?: number;
    };
  const known = useOffer(profile, pageProducts, productId);
  // A page without a product list still lets the shopper choose where the offer leaves the product open.
  const choices = useQuery(["offers", scope, "choices"], search, {
    enabled: known.choosesProduct && !pageProducts.length,
    staleMs: 15_000,
  });
  const offer = useOffer(
    profile,
    pageProducts.length ? pageProducts : (choices.data?.elements ?? []),
    productId,
  );
  const { model, times } = offer;
  const time = times.find(({ key }) => key === picked) ?? times[0];
  const capacity = useCapacity(time?.resource ?? "", time?.key);
  const runBuyerAction = useBuyerActions(model, locale);

  async function act(operation: string): Promise<PanelNotice | undefined> {
    const action = actionText(t, operation);
    if (reserves(operation)) {
      const slot = time && offer.windowOf(time.key)?.slot;
      if (!time || !capacity.pool || !capacity.reserve)
        return { tone: "neutral", text: t("capacityUnavailable") };
      if (!slot) return { tone: "neutral", text: t("slotRequiredForCart") };
      try {
        await capacity.reserve(slot);
        return {
          tone: "neutral",
          text: t("slotReservedStatus", { slot: slot.label }),
        };
      } catch {
        return {
          tone: "danger",
          text: t("slotReserveFailed", { slot: slot.label }),
        };
      }
    }
    if (buys.has(operation)) return addOffer(offer, t);
    if (operation === "catalog.search")
      try {
        const found = await search();
        return {
          tone: "neutral",
          text: t("productsFound", {
            count: found.total ?? found.elements?.length ?? 0,
          }),
        };
      } catch {
        return { tone: "danger", text: t("liveDataFailed") };
      }
    if (buyerVerb(operation) && accountHref)
      return {
        tone: "neutral",
        text: t("continueInShop", { action }),
        link: { href: accountHref(profile), label: t("openShop") },
      };
    const outcome = await runBuyerAction(operation);
    if (outcome.kind === "unavailable")
      return { tone: "neutral", text: t("actionNotHere", { action }) };
    if (outcome.kind === "refused")
      return {
        tone: "danger",
        text: t("actionRefused", { action, reason: outcome.reason }),
      };
    if (outcome.kind === "quoted")
      return {
        tone: "neutral",
        text: t("quoteReady", { action, total: outcome.total }),
      };
    const { receipt } = outcome;
    const proof = [...receipt.events, ...receipt.affectedIds, outcome.total]
      .filter(Boolean)
      .join(" · ");
    return {
      tone: "neutral",
      text: `${t("actionDone", { action })} ${t("actionReceipt")}: ${proof || receipt.idempotencyKey}`,
    };
  }

  return {
    offer,
    time,
    pickTime: setPicked,
    setProductId,
    notice,
    busy,
    run: async (operation: string) => {
      if (busy) return;
      setBusy(true);
      // An earlier result must not read as the outcome of this action.
      setNotice(undefined);
      try {
        setNotice(await act(operation));
      } finally {
        setBusy(false);
      }
    },
  };
}

/** What is sold with a booked time. */
const productNames = (offer: Offer, lines: string[]) =>
  offer.lines
    .filter((line) => lines.includes(line.lineId))
    .flatMap((line) => offer.productOf(line)?.name ?? [])
    .join(", ") || undefined;

/** Everything a shopper sees and does with one published offer. */
export function OfferFlow({
  profile,
  products = [],
  locale,
}: {
  profile: string;
  /** Products the page already shows; without them the offer reads its own. */
  products?: OfferProduct[];
  locale: string;
}) {
  const t = storefrontText(locale);
  const flow = useOfferFlow(profile, products, locale);
  // At the counter somebody else buys: the offer and its time are sold there, the buyer's own records and steps are not.
  const own = useOfferShop().buyer !== "counter";
  const steps = useOfferSteps(
    own && flow.offer.status === "ready" ? profile : "",
  );
  const { offer, time, notice } = flow;
  const has = (commitment: string) =>
    offer.lines.some((line) => line.commitment === commitment);
  return (
    <div className="vy-sf-offer-flow">
      <OfferPanel offer={offer} locale={locale} onProduct={flow.setProductId} />
      {offer.times.length > 1 && (
        <section aria-label={t("reserveSlot")}>
          {offer.times.map(({ key, resource, lines }) => (
            <Button
              type="button"
              key={key}
              tone={time?.key === key ? "primary" : "secondary"}
              onClick={() => flow.pickTime(key)}
            >
              {/* Two times of one pool are told apart by what is booked. */}
              {offer.times.some(
                (one) => one.key !== key && one.resource === resource,
              )
                ? (productNames(offer, lines) ?? resource)
                : resource}{" "}
              {offer.windowOf(key)?.id && offer.windowOf(key)?.slot.label}
            </Button>
          ))}
        </section>
      )}
      {time && (
        <CapacityPanel
          key={time.key}
          resource={time.resource}
          time={time.key}
          slots={offer.slots}
          locale={locale}
        />
      )}
      {own && has("grant_access") && <EntitlementPanel locale={locale} />}
      {own && has("meter_usage") && (
        <UsagePanel locale={locale} modelId={profile} />
      )}
      {own && offer.status === "ready" && (
        <CommerceFlow
          {...steps}
          busy={flow.busy}
          locale={locale}
          onSelectAction={(_step, action) => flow.run(action.operation)}
        />
      )}
      {notice && (
        <Notice tone={notice.tone}>
          {notice.text}
          {notice.link && (
            <>
              {" "}
              <a href={notice.link.href} target="_blank" rel="noopener">
                {notice.link.label}
              </a>
            </>
          )}
        </Notice>
      )}
    </div>
  );
}
