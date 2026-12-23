/** Interface patterns over the published offers: finding, comparing and choosing them, and what they cost. */
import {
  Badge,
  Button,
  Checkbox,
  Field,
  Select,
  TextInput,
} from "../../../kit/ui";
import {
  chargeText,
  commitmentText,
  storefrontText,
} from "../../../kit/storefront";
import type {
  OfferLineSummary,
  OfferSummary,
} from "../../commerce/offer-summary";
import { usePatternText } from "../../i18n/pattern-i18n";
import { tierOf } from "../pattern-data";
import { usePositionText } from "./agreements";
import { quoteAction, quoteArgs, withQuantity } from "../pattern-input";
import {
  Empty,
  PatternTable,
  PatternValues,
  Shown,
  usePatternFormat,
  usePatternView,
} from "../pattern-view";

/** Names of what an offer promises and how it charges; a kind this release does not know stays readable as sent. */
export function useOfferWords() {
  const { locale, t, money } = usePatternFormat();
  const words = storefrontText(locale);
  const kind = (offer: OfferSummary, commitment: string) =>
    offer.unknown.includes(commitment)
      ? commitment
      : commitmentText(words, commitment as OfferLineSummary["commitment"]);
  return {
    kind,
    charge: (line: OfferLineSummary) => chargeText(words, line.charge),
    price: (line: OfferLineSummary) =>
      line.price
        ? money(line.price)
        : line.tariff
          ? t("byUsage")
          : t("unpriced"),
    total: (offer: OfferSummary) =>
      !offer.total
        ? t("unpriced")
        : offer.choice
          ? t("fromPrice", { price: money(offer.total) })
          : money(offer.total),
  };
}

const facetsOf = (offer: OfferSummary) => [
  ...new Set(offer.lines.map((line) => line.commitment)),
];

export function SearchBar() {
  const { t } = usePatternText();
  const { data, offers, query, search } = usePatternView();
  return (
    <Shown source={data.offers} empty="noOffers">
      {(all) => (
        <div className="vy-pat-list">
          <TextInput
            type="search"
            value={query}
            placeholder={t("searchPlaceholder")}
            aria-label={t("pat_search_bar")}
            onChange={(e) => search(e.target.value)}
          />
          <p className="vy-glass-action-desc" role="status">
            {t("found", { found: offers.length, all: all.length })}
          </p>
        </div>
      )}
    </Shown>
  );
}

export function FacetFilter() {
  const { data, facets, toggleFacet } = usePatternView();
  const { kind } = useOfferWords();
  return (
    <Shown source={data.offers} empty="noOffers">
      {(all) => (
        <div className="vy-pat-list">
          {[...new Set(all.flatMap(facetsOf))].map((facet) => {
            const having = all.filter((offer) =>
              facetsOf(offer).includes(facet),
            );
            return (
              <Checkbox
                key={facet}
                label={`${kind(having[0], facet)} (${having.length})`}
                checked={facets.has(facet)}
                onChange={() => toggleFacet(facet)}
              />
            );
          })}
        </div>
      )}
    </Shown>
  );
}

export function OfferCards() {
  const { t } = usePatternText();
  const { data, offers, offer, chooseOffer } = usePatternView();
  const words = useOfferWords();
  return (
    <Shown source={data.offers} empty="noOffers">
      {() =>
        offers.length === 0 ? (
          <Empty text="noMatch" />
        ) : (
          <div className="vy-pat-card-grid">
            {offers.map((one) => (
              <div
                key={one.id}
                className="vy-pat-mini-card"
                data-offer={one.id}
              >
                <div className="vy-glass-action-head">
                  <strong>{one.title}</strong>
                  <strong>{words.total(one)}</strong>
                </div>
                <ul className="vy-pat-plain">
                  {one.lines.map((line) => (
                    <li key={line.id}>
                      {line.label} · {words.kind(one, line.commitment)}
                    </li>
                  ))}
                </ul>
                <Button
                  type="button"
                  tone="secondary"
                  aria-pressed={offer?.id === one.id}
                  onClick={() => chooseOffer(one.id)}
                >
                  {offer?.id === one.id ? t("chosen") : t("chooseOffer")}
                </Button>
              </div>
            ))}
          </div>
        )
      }
    </Shown>
  );
}

export function OfferComparison() {
  const { t } = usePatternText();
  const { data, offers } = usePatternView();
  const words = useOfferWords();
  return (
    <Shown source={data.offers} empty="noOffers">
      {() =>
        offers.length === 0 ? (
          <Empty text="noMatch" />
        ) : (
          <PatternTable
            label={t("pat_comparison_table")}
            head={[t("offer"), t("contents"), t("price")]}
            rows={offers.map((one) => ({
              id: one.id,
              cells: [
                one.title,
                one.lines
                  .map(
                    (line) =>
                      `${words.kind(one, line.commitment)} (${words.charge(line)})`,
                  )
                  .join(", "),
                words.total(one),
              ],
            }))}
          />
        )
      }
    </Shown>
  );
}

export function AlternativePicker() {
  const { t } = usePatternText();
  const { data, offers, offer, chooseOffer, actions, busy, quantity, run } =
    usePatternView();
  const words = useOfferWords();
  return (
    <Shown source={data.offers} empty="noOffers">
      {() => {
        const quote = offer && quoteAction(actions, offer);
        const asked = quote && quoteArgs(quote, offer);
        return (
          <div className="vy-pat-list">
            <div
              className="vy-pat-chips"
              role="radiogroup"
              aria-label={t("pat_alternative_picker")}
            >
              {offers.map((one) => (
                <button
                  key={one.id}
                  type="button"
                  role="radio"
                  className="vy-pat-chip"
                  aria-checked={offer?.id === one.id}
                  onClick={() => chooseOffer(one.id)}
                >
                  <span>{one.title}</span>
                  <Badge tone="neutral">{words.total(one)}</Badge>
                </button>
              ))}
            </div>
            {asked && "problem" in asked && <Empty text={asked.problem} />}
            {asked && "args" in asked && (
              <Button
                type="button"
                tone="secondary"
                disabled={busy}
                onClick={() =>
                  void run(quote!, withQuantity(quote!, asked.args, quantity))
                }
              >
                {t("requestQuote")}
              </Button>
            )}
          </div>
        );
      }}
    </Shown>
  );
}

/** The product picker of an offer that leaves the product to the shopper. */
function ProductChoice() {
  const { t } = usePatternText();
  const { data, offer, chooseProduct } = usePatternView();
  if (!offer?.openProduct || data.choices.length === 0) return null;
  return (
    <Field label={t("openProduct")}>
      <Select
        value={offer.productId ?? ""}
        onChange={(e) => chooseProduct(e.target.value)}
      >
        <option value="" />
        {data.choices.map((one) => (
          <option key={one.id} value={one.id}>
            {one.name}
          </option>
        ))}
      </Select>
    </Field>
  );
}

export function VariantSelector() {
  const { t, money } = usePatternFormat();
  const { data, offer, chooseProduct } = usePatternView();
  return (
    <div className="vy-pat-list">
      <ProductChoice />
      <Shown
        source={data.product}
        empty="noProduct"
        isEmpty={(product) => product === null}
      >
        {(product) =>
          product!.variants.length === 0 ? (
            <Empty text="noVariants" />
          ) : (
            <ul className="vy-pat-plain" aria-label={product!.name}>
              {product!.variants.map((variant) => {
                const chosen = variant.id === offer?.productId;
                return (
                  <li key={variant.id} data-variant={variant.id}>
                    <span>
                      <strong>{variant.label}</strong> · {money(variant.price)}{" "}
                      · {t("stock", { count: variant.stock })}
                    </span>{" "}
                    {offer?.openProduct ? (
                      <Button
                        type="button"
                        tone="secondary"
                        aria-pressed={chosen}
                        onClick={() => chooseProduct(variant.id)}
                      >
                        {chosen ? t("chosen") : t("chooseOffer")}
                      </Button>
                    ) : (
                      <Badge tone={chosen ? "positive" : "neutral"}>
                        {chosen ? t("offered") : t("notOffered")}
                      </Badge>
                    )}
                  </li>
                );
              })}
            </ul>
          )
        }
      </Shown>
    </div>
  );
}

export function DiscountPreview() {
  const { t, money, locale } = usePatternFormat();
  const { data, quantity } = usePatternView();
  const percent = new Intl.NumberFormat(locale, {
    style: "percent",
    maximumFractionDigits: 1,
  });
  return (
    <Shown
      source={data.product}
      empty="noProduct"
      isEmpty={(product) => product === null}
    >
      {(product) => {
        const tiers = product!.tiers;
        if (tiers.length < 2) return <Empty text="noTiers" />;
        const reached = tierOf(tiers, quantity);
        return (
          <PatternTable
            label={t("pat_discount_preview")}
            head={[t("quantity"), t("unitPrice"), t("discount")]}
            rows={tiers.map((tier) => ({
              id: String(tier.quantity),
              cells: [
                <>
                  {t("fromQuantity", { count: tier.quantity })}{" "}
                  {tier === reached && (
                    <Badge tone="positive">{t("yourTier")}</Badge>
                  )}
                </>,
                money(tier.price),
                percent.format(tier.discountPercent / 100),
              ],
            }))}
          />
        );
      }}
    </Shown>
  );
}

export function PriceBreakdown() {
  const { t } = usePatternFormat();
  const { data, offer } = usePatternView();
  const words = useOfferWords();
  const position = usePositionText();
  if (data.agreement.state !== "unchosen")
    return (
      <Shown
        source={data.agreement}
        empty="noTerms"
        isEmpty={({ terms }) => !terms.at(-1)?.length}
      >
        {({ terms }) => (
          <>
            <strong>{t("agreedPrice")}</strong>
            <PatternValues
              rows={terms
                .at(-1)!
                .map((one) => ({ label: one.key, value: position(one) }))}
            />
          </>
        )}
      </Shown>
    );
  return (
    <Shown source={data.offers} empty="noOffers">
      {() =>
        !offer ? (
          <Empty text="noMatch" />
        ) : !offer.total && offer.lines.every((line) => !line.tariff) ? (
          <Empty text="noPrice" />
        ) : (
          <>
            <strong>{offer.title}</strong>
            <PatternValues
              rows={[
                ...offer.lines.map((line) => ({
                  label: line.label,
                  value: words.price(line),
                })),
                ...(offer.total
                  ? [
                      {
                        label: <strong>{t("total")}</strong>,
                        value: <strong>{words.total(offer)}</strong>,
                      },
                    ]
                  : []),
              ]}
            />
          </>
        )
      }
    </Shown>
  );
}

export function TariffComparison() {
  const { t, money } = usePatternFormat();
  const { data } = usePatternView();
  return (
    <Shown source={data.offers} empty="noOffers">
      {(all) => {
        const rows = all.flatMap((one) =>
          one.lines.flatMap((line) => {
            const { tariff } = line;
            if (!tariff) return [];
            const unit = tariff.currency ?? line.price?.unit ?? "";
            const price = (minor?: number) =>
              minor === undefined ? "–" : money({ minor, unit });
            return [
              {
                id: `${one.id}:${line.id}`,
                cells: [
                  one.title,
                  price(tariff.baseMinor),
                  `${tariff.includedUnits ?? 0} ${tariff.unit ?? ""}`.trim(),
                  price(tariff.minorPerUnit),
                  price(tariff.capMinor),
                ],
              },
            ];
          }),
        );
        return rows.length === 0 ? (
          <Empty text="noTariff" />
        ) : (
          <PatternTable
            label={t("pat_tariff_comparison")}
            head={[
              t("offer"),
              t("base"),
              t("included"),
              t("perUnit"),
              t("cap"),
            ]}
            rows={rows}
          />
        );
      }}
    </Shown>
  );
}
