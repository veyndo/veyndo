/** One published offer as a shopper uses it: what it is, its times, what it includes with its price, and the quote a shopper may ask for. The storefront page and the embeddable element render exactly this. */
import { useState } from "react";
import {
  actionText,
  CommerceFlow,
  storefrontText,
  type StorefrontTaskBundle,
} from "../../kit/storefront";
import { useQuery } from "../../kit/query";
import { Notice } from "../../kit/ui";
import { buyerVerb, quotable, useBuyerActions } from "./buyer-actions";
import {
  CapacityPanel,
  EntitlementPanel,
  OfferPanel,
  timeNames,
  UsagePanel,
  type PanelNotice,
} from "./OfferPanels";
import {
  useOffer,
  useOfferShop,
  type Offer,
  type OfferProduct,
} from "./offer-session";

const CHOICES = 50;
/** The steps a price of one's own needs. Everything else an offer declares, such as finding a product, booking and ordering, is on the page itself. */
const quotes = (operation: string) =>
  ["request_quote", "commit_agreement"].includes(buyerVerb(operation) ?? "");

/** The declared steps that lead to a price of one's own, each once. */
export function quoteSteps(bundle?: StorefrontTaskBundle) {
  const seen = new Set<string>();
  const blocks = (bundle?.blocks ?? []).filter(({ operation }) => {
    if (!quotes(operation) || seen.has(operation)) return false;
    seen.add(operation);
    return true;
  });
  return bundle && blocks.length ? { ...bundle, blocks } : undefined;
}

/** The quote steps of an offer where the shop really takes them: a shopper is not shown a step that ends in a refusal. */
function useQuoteSteps(offer: Offer, enabled: boolean) {
  const { scope, request, accountHref } = useOfferShop();
  // On another origin nobody is signed in: the steps lead to the shop, and only an offer without a price needs them.
  const wanted =
    enabled &&
    offer.status === "ready" &&
    (!accountHref || offer.missingProduct);
  const steps = useQuery<StorefrontTaskBundle>(
    ["offers", scope, "steps", offer.modelId],
    async () =>
      (await request(
        `/store-api/commerce/tasks/${encodeURIComponent(offer.modelId)}`,
      )) as StorefrontTaskBundle,
    { enabled: wanted, staleMs: 15_000 },
  );
  const bundle = wanted ? quoteSteps(steps.data) : undefined;
  const admitted = useQuery<boolean>(
    ["offers", scope, "quotes", offer.modelId],
    () => quotable(request, offer.modelId),
    { enabled: !!bundle && !accountHref, staleMs: 15_000 },
  );
  return accountHref || admitted.data ? bundle : undefined;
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
  const [notice, setNotice] = useState<PanelNotice>();
  const [busy, setBusy] = useState(false);
  const known = useOffer(profile, pageProducts, productId);
  // A page without a product list still lets the shopper choose where the offer leaves the product open.
  const choices = useQuery(
    ["offers", scope, "choices"],
    async () =>
      (await request("/store-api/product", { limit: CHOICES })) as {
        elements?: OfferProduct[];
      },
    {
      enabled: known.choosesProduct && !pageProducts.length,
      staleMs: 15_000,
    },
  );
  const offer = useOffer(
    profile,
    pageProducts.length ? pageProducts : (choices.data?.elements ?? []),
    productId,
  );
  const runBuyerAction = useBuyerActions(offer.model, locale);

  async function act(operation: string): Promise<PanelNotice | undefined> {
    const action = actionText(t, operation);
    if (accountHref)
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
    const { total = "" } = outcome;
    const text =
      outcome.kind === "quoted"
        ? t("quoteReady", { action, total })
        : total
          ? t("quotePrice", { total })
          : buyerVerb(operation) === "commit_agreement"
            ? t("quoteAccepted")
            : t("actionDone", { action });
    return { tone: "neutral", text };
  }

  return {
    offer,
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

/** Everything a shopper sees and does with one published offer, in the order of a purchase: the time, what is included and its price, the cart. */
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
  const flow = useOfferFlow(profile, products, locale);
  // At the counter somebody else buys: the offer and its time are sold there, the buyer's own records and steps are not.
  const own = useOfferShop().buyer !== "counter";
  /** Counts the purchases, so that the next one starts without the times of the last. */
  const [sold, setSold] = useState(0);
  const { offer, notice } = flow;
  const steps = useQuoteSteps(offer, own);
  const names = timeNames(offer, locale);
  const has = (commitment: string) =>
    offer.lines.some((line) => line.commitment === commitment);
  return (
    <div className="vy-sf-offer-flow">
      <OfferPanel
        offer={offer}
        locale={locale}
        onProduct={flow.setProductId}
        onAdded={() => setSold((before) => before + 1)}
      >
        {offer.times.length > 0 &&
          offer.times.map((time, index) => (
            <CapacityPanel
              key={`${time.key}:${sold}`}
              resource={time.resource}
              time={time.key}
              slots={offer.slots}
              preset={offer.windowOf(time.key)?.slot.id ?? ""}
              locale={locale}
              title={names[index]}
            />
          ))}
      </OfferPanel>
      {own && has("grant_access") && (
        <EntitlementPanel locale={locale} optional />
      )}
      {own && has("meter_usage") && (
        <UsagePanel locale={locale} modelId={profile} optional />
      )}
      {steps && (
        <CommerceFlow
          bundle={steps}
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
