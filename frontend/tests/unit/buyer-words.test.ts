/** How the storefront writes a time, a billing period and the price of usage, in every bundled language. */
import { describe, expect, it } from "vitest";
import {
  dateText,
  freeText,
  periodText,
  storefrontText,
  windowText,
} from "../../src/kit/storefront";
import { momentText } from "../../src/kit/storefront/storefront-i18n";
import { offerPartners } from "../../src/shared/commerce/offer-model";
import { tariffText } from "../../src/shared/commerce/agreed-terms";

const locales = ["en-GB", "de-DE", "fr-FR", "es-ES"] as const;
const at = (iso: string) => Date.parse(iso) / 1000;
const zone = { timeZone: "Europe/Berlin", now: at("2026-12-25T12:00Z") };
const plain = (text: string) => text.replace(/[\u00a0\u202f]/g, " ");
const inAll = (say: (locale: string) => string) =>
  locales.map((locale) => plain(say(locale)));

describe("times", () => {
  it("writes a slot as a day with its hours", () => {
    const [start, end] = [at("2027-02-18T08:00Z"), at("2027-02-18T11:00Z")];
    expect(inAll((l) => windowText(l, start, end, zone))).toEqual([
      "Thu 18 February, 9am to 12pm",
      "Do., 18. Februar, 9 bis 12 Uhr",
      "jeu. 18 février, de 9 h à 12 h",
      "jue, 18 de febrero, de 9:00 a 12:00",
    ]);
  });

  it("writes a hire of a year as its two days", () => {
    const [start, end] = [at("2027-02-02T08:00Z"), at("2028-02-02T08:00Z")];
    expect(inAll((l) => windowText(l, start, end, zone))).toEqual([
      "2 February 2027 to 2 February 2028",
      "2. Februar 2027 bis 2. Februar 2028",
      "du 2 février 2027 au 2 février 2028",
      "del 2 de febrero de 2027 al 2 de febrero de 2028",
    ]);
    // Summer time in between moves the hour of the day by nothing.
    expect(windowText("de-DE", start, at("2027-08-02T07:00Z"), zone)).toBe(
      "2. Februar 2027 bis 2. August 2027",
    );
  });

  it("keeps the hours of a window over several days, and the minutes that matter", () => {
    expect(
      windowText(
        "de-DE",
        at("2027-02-19T15:30Z"),
        at("2027-02-21T10:00Z"),
        zone,
      ),
    ).toBe("Fr., 19. Februar, 16:30 Uhr bis So., 21. Februar, 11 Uhr");
    expect(
      windowText(
        "en-GB",
        at("2027-02-19T15:30Z"),
        at("2027-02-21T10:00Z"),
        zone,
      ),
    ).toBe("Fri 19 February, 4:30pm to Sun 21 February, 11am");
  });

  it("names the year only when a reader could mistake it", () => {
    const say = (iso: string) => momentText("de-DE", at(iso), zone);
    expect(say("2027-03-01T08:00Z")).not.toContain("2027");
    expect(say("2027-10-01T08:00Z")).toContain("2027");
    expect(say("2025-03-01T08:00Z")).toContain("2025");
    expect(dateText("de-DE", at("2027-03-01T08:00Z"), zone)).toBe(
      "1. März 2027",
    );
  });

  it("uses the time zone it is given", () => {
    const start = at("2027-02-18T23:30Z");
    const say = (timeZone: string) =>
      windowText("en-GB", start, start + 3600, { ...zone, timeZone });
    expect(say("Europe/Berlin")).toBe("Fri 19 February, 12:30am to 1:30am");
    expect(say("UTC")).toContain("Thu 18 February, 11:30pm");
  });

  it("names a billing period as people do", () => {
    expect(inAll((l) => periodText(l, "2026-12"))).toEqual([
      "December 2026",
      "Dezember 2026",
      "décembre 2026",
      "diciembre de 2026",
    ]);
    const say = (key: string) => periodText("de-DE", key);
    expect(say("meter-1:2026-12-24")).toBe("24. Dezember 2026");
    expect(say("2026-Q4")).toBe("4. Quartal 2026");
    expect(say("2026-W51")).toBe("Woche 51, 2026");
    expect(say("meter-1:2026")).toBe("2026");
    // A key of the shop's own making stays as it is.
    expect(say("winter")).toBe("winter");
  });

  it("says that a time is taken, free or how many places are left", () => {
    const t = storefrontText("de-DE");
    expect(freeText(t, 4, 12)).toBe("4 von 12 frei");
    expect(freeText(t, 1, 1)).toBe("Frei");
    expect(freeText(t, 0, 1)).toBe("Ausgebucht");
  });
});

describe("the price of usage", () => {
  const tariff = { minorPerUnit: 19, currency: "EUR", unit: "Espresso" };
  const say = (extra: object, period?: string) =>
    inAll((l) =>
      tariffText({ ...tariff, ...extra }, l, storefrontText(l), period),
    );

  it("reads as a monthly price with what it includes", () => {
    expect(say({ baseMinor: 3900, includedUnits: 200 }, "month")).toEqual([
      "€39.00 a month, 200 Espresso included. After that, €0.19 per Espresso.",
      "39,00 € im Monat, 200 Espresso inklusive. Danach 0,19 € je Espresso.",
      "39,00 € par mois, 200 Espresso inclus. Ensuite, 0,19 € par Espresso.",
      "39,00 € al mes, 200 Espresso incluidos. Después, 0,19 € por Espresso.",
    ]);
  });

  it("names one price only when there is one", () => {
    const [english, german] = say({ minorPerUnit: 42, unit: "kWh" }, "month");
    expect([english, german]).toEqual(["€0.42 per kWh", "0,42 € je kWh"]);
  });

  it("names the interval that is agreed and none where the shop bills by hand", () => {
    const german = (extra: object, period?: string) => say(extra, period)[1];
    const plan = { baseMinor: 3900, includedUnits: 200 };
    expect(german(plan, "week")).toContain("39,00 € in der Woche");
    expect(german(plan, "quarter")).toContain("39,00 € im Quartal");
    expect(german(plan, "year")).toContain("39,00 € im Jahr");
    expect(german(plan)).toContain("39,00 € je Abrechnung");
    expect(german(plan)).not.toMatch(/Monat/);
    expect(german(plan, "fortnight")).not.toMatch(/Monat|fortnight/);
  });

  it("states a cap, free units without a base price and tax on top", () => {
    const german = (extra: object) => say(extra, "month")[1];
    expect(german({ includedUnits: 50 })).toBe(
      "50 Espresso im Monat inklusive. Danach 0,19 € je Espresso.",
    );
    expect(german({ baseMinor: 3900 })).toBe(
      "39,00 € im Monat plus 0,19 € je Espresso",
    );
    expect(german({ baseMinor: 3900, minorPerUnit: 0 })).toBe(
      "39,00 € im Monat",
    );
    expect(german({ capMinor: 9900, taxBasis: "net" })).toBe(
      "0,19 € je Espresso. Höchstens 99,00 € im Monat. Dazu kommt die Steuer.",
    );
  });
});

it("finds every company that earns a share of an offer", () => {
  const model = (parameters: object, lines: object[] = []) =>
    ({
      id: "offer",
      title: "Offer",
      source: "tenant",
      parameters,
      offerPlan: { authority: "declared_model", lines },
    }) as unknown as Parameters<typeof offerPartners>[0];
  const shared = { relations: [{ shares: [{ partyId: "c-1" }, {}] }, null] };
  expect([...offerPartners(model(shared))]).toEqual(["c-1"]);
  const line = { commitment: "split_settlement", resourceKey: "c-2" };
  expect([...offerPartners(model({}, [line]))]).toEqual(["c-2"]);
  expect(offerPartners(model({})).size).toBe(0);
});
