/** What a buyer agrees to for one line beside its price, in the words of the offer page: the booked time, how often the price is due and what usage costs. Basket, check-out, confirmation and order pages all read it here; the order mail has the same words from `components/pricing/src/service/agreed-words.json`, which a test keeps equal. */
import {
  everyPeriodText,
  money,
  perPeriodText,
  storefrontText,
  windowText,
} from "../../kit/storefront";
import type { CartOffer } from "../api/shop-api";
import { meterUnitName } from "../i18n/meter-units-i18n";
import type { UsageTariff } from "./offer-model";

type Text = ReturnType<typeof storefrontText>;

/** What usage costs, as the shopper agrees to it with the order. `period` is the interval the shop bills by; without one the shop closes its bills by hand, and the sentence names no interval. */
export function tariffText(
  tariff: UsageTariff,
  locale: string,
  t: Text,
  period?: string,
) {
  const currency = tariff.currency ?? "EUR";
  const digits =
    new Intl.NumberFormat(locale, {
      style: "currency",
      currency,
    }).resolvedOptions().maximumFractionDigits ?? 2;
  const amount = (minor: number) =>
    money(locale, currency, minor / 10 ** digits);
  const every = perPeriodText(t, period);
  const named = (count: number) =>
    meterUnitName(count, tariff.unit || "unit", locale);
  const unit = named(1);
  const several = named(tariff.includedUnits ?? 0);
  const price = amount(tariff.minorPerUnit);
  const included = new Intl.NumberFormat(locale).format(
    tariff.includedUnits ?? 0,
  );
  const base = tariff.baseMinor ? `${amount(tariff.baseMinor)} ${every}` : "";
  const sentences = [
    ...(tariff.includedUnits
      ? [
          base
            ? t("usageTariff", { base, included, unit: several })
            : t("usageIncluded", { included, unit: several, period: every }),
          tariff.minorPerUnit ? t("usageThen", { price, unit }) : "",
        ]
      : [
          !base
            ? t("usageOnly", { price, unit })
            : tariff.minorPerUnit
              ? t("usagePlus", { base, price, unit })
              : `${base}.`,
        ]),
    tariff.capMinor === undefined
      ? ""
      : t("usageCap", { cap: `${amount(tariff.capMinor)} ${every}` }),
    tariff.taxBasis === "net" ? t("plusTax") : "",
  ].filter(Boolean);
  // A price on its own is a note, not a sentence.
  return sentences.length > 1
    ? sentences.join(" ")
    : sentences.join("").replace(/\.$/, "");
}

/** The sentences below a line that is part of an offer, and whether usage decides its price. A line of its own has none. */
export function agreedTerms(offer: CartOffer | undefined, locale: string) {
  if (!offer) return { notes: [], byUsage: false };
  const t = storefrontText(locale);
  const { time, tariff, period, charge } = offer;
  const notes = [
    time && windowText(locale, time.startsAt, time.endsAt),
    tariff
      ? tariffText(tariff, locale, t, period)
      : charge === "recurring" && everyPeriodText(t, period),
  ].filter((note) => typeof note === "string");
  return { notes, byUsage: charge === "usage" };
}

/** The same sentences where a page draws its lines by itself. */
export function AgreedTerms({
  offer,
  locale,
}: {
  offer?: CartOffer;
  locale: string;
}) {
  return agreedTerms(offer, locale).notes.map((note) => (
    <small key={note}>{note}</small>
  ));
}
