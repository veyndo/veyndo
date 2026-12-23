/** The tariff a merchant types for a usage line in the currency of the shop, and the exact terms it publishes. */
import { minorUnitDigits } from "../../../../../frontend/src/kit/api";
import { minorAmount } from "../../../../../frontend/src/shared/money/typed-values";

export const TARIFF_FIELDS = [
  "tariffUnit",
  "tariffBase",
  "tariffIncluded",
  "tariffPrice",
  "tariffCap",
] as const;
export type TariffField = (typeof TARIFF_FIELDS)[number];
export type TariffDraft = Partial<Record<TariffField, string>>;

/** The fields that are amounts of money. */
export const isAmount = (field: TariffField) =>
  field === "tariffBase" || field === "tariffPrice" || field === "tariffCap";

/** What a filled field states: its text, a whole number of units or an exact amount in the minor unit. */
function stated(field: TariffField, text: string, currency: string) {
  if (field === "tariffUnit") return text;
  return isAmount(field)
    ? minorAmount(text, minorUnitDigits(currency))
    : /^\d{1,15}$/.test(text)
      ? Number(text)
      : undefined;
}

/** The filled fields that state no value the server could take. */
export const unusable = (draft: TariffDraft | undefined, currency: string) =>
  TARIFF_FIELDS.filter((field) => {
    const text = draft?.[field]?.trim();
    return text && stated(field, text, currency) === undefined;
  });

/** The tariff to publish for a usage line, or nothing while no field is filled. The server checks what it states. */
export function publishedTariff(
  draft: TariffDraft | undefined,
  currency: string,
) {
  const value = (field: TariffField) => {
    const text = draft?.[field]?.trim();
    return text ? stated(field, text, currency) : undefined;
  };
  if (!TARIFF_FIELDS.some((field) => draft?.[field]?.trim())) return undefined;
  return {
    // The amounts were typed in this currency, whatever the shop calculates in when it is published.
    currency,
    unit: value("tariffUnit"),
    baseMinor: value("tariffBase"),
    includedUnits: value("tariffIncluded"),
    minorPerUnit: value("tariffPrice"),
    capMinor: value("tariffCap"),
  };
}
