/** Mails and printed documents say what was agreed in the words of the storefront. The server cannot read them here, so it keeps a written copy; this test writes it with `WRITE_AGREED_WORDS=1` and fails when a word changed. */
import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { expect, it } from "vitest";
import {
  storefrontText,
  type StorefrontWord,
} from "../../src/kit/storefront/storefront-i18n";
import { tariffText } from "../../src/shared/commerce/agreed-terms";
import type { UsageTariff } from "../../src/shared/commerce/offer-model";
import { meterUnits } from "../../src/shared/i18n/meter-units-i18n";

const locales = {
  en: "en-GB",
  de: "de-DE",
  fr: "fr-FR",
  es: "es-ES",
} as const;
const languages = Object.keys(locales) as (keyof typeof locales)[];
const said = [
  "timeOnDay",
  "timeAcross",
  "timeDays",
  "usageTariff",
  "usageIncluded",
  "usageThen",
  "usagePlus",
  "usageOnly",
  "usageCap",
  "plusTax",
  "perDay",
  "perWeek",
  "perMonth",
  "perQuarter",
  "perYear",
  "perBill",
  "everyDay",
  "everyWeek",
  "everyMonth",
  "everyQuarter",
  "everyYear",
  "recurring",
  "priceByUsage",
  "net",
  "shipping",
] as const satisfies StorefrontWord[];
/** Every `{parameter}` stands for itself. */
const open = new Proxy({}, { get: (_, name) => `{${String(name)}}` }) as Record<
  string,
  string
>;
const range = (count: number) => Array.from({ length: count }, (_, at) => at);

function words(language: keyof typeof locales) {
  const locale = locales[language];
  const t = storefrontText(locale);
  const name = (part: Intl.DateTimeFormatOptions, at: number) =>
    new Intl.DateTimeFormat(locale, { ...part, timeZone: "UTC" }).format(at);
  return {
    text: Object.fromEntries(said.map((word) => [word, t(word, open)])),
    // 4 January 2027 is a Monday.
    weekdays: range(7).map((day) =>
      name({ weekday: "long" }, Date.UTC(2027, 0, 4 + day)),
    ),
    // A month as it stands behind a day.
    months: range(12).map(
      (month) =>
        new Intl.DateTimeFormat(locale, {
          day: "numeric",
          month: "long",
          timeZone: "UTC",
        })
          .formatToParts(Date.UTC(2027, month, 15))
          .find((part) => part.type === "month")!.value,
    ),
    currencies: Object.fromEntries(
      ["EUR", "USD", "GBP"].map((currency) => [
        currency,
        new Intl.NumberFormat(locale, { style: "currency", currency })
          .formatToParts(1)
          .find((part) => part.type === "currency")!.value,
      ]),
    ),
  };
}

const tariffs: { tariff: UsageTariff; period?: string }[] = [
  { tariff: { unit: "kWh", currency: "EUR", minorPerUnit: 42 } },
  {
    tariff: {
      unit: "Espresso",
      currency: "EUR",
      baseMinor: 3900,
      includedUnits: 200,
      minorPerUnit: 19,
    },
    period: "month",
  },
  {
    tariff: {
      unit: "hour",
      currency: "USD",
      includedUnits: 1,
      minorPerUnit: 1250,
      capMinor: 123_456_789,
      taxBasis: "net",
    },
    period: "week",
  },
  {
    tariff: {
      unit: "Aufrufe",
      currency: "GBP",
      baseMinor: 990,
      includedUnits: 12_500,
      minorPerUnit: 0,
    },
    period: "year",
  },
  {
    tariff: { currency: "EUR", baseMinor: 2500, minorPerUnit: 5 },
    period: "quarter",
  },
  { tariff: { unit: "día", baseMinor: 100_000, minorPerUnit: 0 } },
];

it("is what mails and documents say as well", () => {
  const folder = resolve(
    import.meta.dirname,
    "../../../components/pricing/src/service",
  );
  const written = {
    "agreed-words.json": {
      languages: Object.fromEntries(
        languages.map((language) => [language, words(language)]),
      ),
      units: Object.values(meterUnits).map((names) =>
        Object.fromEntries(
          languages.map((language, at) => [language, names[at]]),
        ),
      ),
    },
    "agreed-words.fixture.json": tariffs.map(({ tariff, period }) => ({
      tariff,
      period,
      said: Object.fromEntries(
        languages.map((language) => [
          language,
          tariffText(
            tariff,
            locales[language],
            storefrontText(locales[language]),
            period,
          ),
        ]),
      ),
    })),
  };
  for (const [name, content] of Object.entries(written)) {
    const path = resolve(folder, name);
    if (process.env.WRITE_AGREED_WORDS)
      writeFileSync(path, `${JSON.stringify(content, null, 2)}\n`);
    expect(JSON.parse(readFileSync(path, "utf8"))).toEqual(
      JSON.parse(JSON.stringify(content)),
    );
  }
});
