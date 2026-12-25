/** Words a visitor or a new owner meets first: the names of built-in models, units, what a cart line can change and what the footer of a shop says. */
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { tariffText } from "../../src/shared/commerce/agreed-terms";
import { keepsQuantity } from "../../src/shared/commerce/cart-offers";
import {
  businessModelName,
  listedName,
} from "../../src/shared/i18n/business-model-names";
import { storefrontText } from "../../src/kit/storefront";
import StorefrontFooter from "../../src/storefront/shell/StorefrontFooter";

vi.mock("../../src/shared/i18n/shop-i18n", () => ({
  useShopText: () => ({ s: (key: string) => key }),
}));
afterEach(cleanup);

describe("the name of an offer", () => {
  const rental = { id: "rental", title: "Miete und …", source: "builtin" };
  it("is the name of the built-in model in the language of the reader", () => {
    expect(listedName(rental, "de-DE")).toBe("Verleih & Rückgabe");
    expect(listedName(rental, "en-GB")).toBe("Rental & handover");
    expect(listedName(rental, "es-ES")).toBe("Alquiler y entrega");
    // A language Studio does not speak reads English.
    expect(listedName(rental, "it-IT")).toBe("Rental & handover");
  });
  it("stays what the shop called it", () => {
    expect(
      listedName({ ...rental, title: "Kameraverleih", named: true }, "en-GB"),
    ).toBe("Kameraverleih");
    expect(
      listedName(
        { id: "hire", title: "Kameraverleih", source: "custom" },
        "en-GB",
      ),
    ).toBe("Kameraverleih");
    expect(businessModelName("hire", "en-GB")).toBeUndefined();
  });
});

it("names the unit of a tariff in the language of the reader", () => {
  const text = (locale: string, unit: string, includedUnits = 0) =>
    tariffText(
      { unit, minorPerUnit: 42, includedUnits, currency: "EUR" } as never,
      locale,
      storefrontText(locale),
    ).replaceAll("\u00a0", " ");
  expect(text("de-DE", "unit")).toBe("0,42 € je Einheit");
  expect(text("en-GB", "")).toBe("€0.42 per unit");
  expect(text("de-DE", "kWh")).toBe("0,42 € je kWh");
  expect(text("de-DE", "Espresso", 200)).toContain(
    "200 Espresso je Abrechnung inklusive",
  );
});

describe("a line with a reserved time", () => {
  const part = (
    lineId: string,
    offerId = "offer:hire",
    reserved?: boolean,
  ) => ({
    offer: {
      lineId,
      offerId,
      ...(reserved === undefined ? {} : { time: { reserved } }),
    },
  });
  it("keeps its quantity, and so does every other part of its offer", () => {
    const lines = [part("machine", "offer:hire", true), part("access")];
    expect(lines.map((line) => keepsQuantity(lines, line))).toEqual([
      true,
      true,
    ]);
  });
  it("leaves other lines and unreserved times as they are", () => {
    const lines = [
      part("machine", "offer:hire", true),
      part("room", "offer:room", false),
      {},
    ];
    expect(keepsQuantity(lines, lines[1])).toBe(false);
    expect(keepsQuantity(lines, lines[2])).toBe(false);
  });
});

it("speaks of a test payment only in a shop that takes one", () => {
  const { rerender } = render(<StorefrontFooter name="Rösterei" />);
  expect(screen.queryByText("simulation")).toBeNull();
  rerender(<StorefrontFooter name="Rösterei" testPayment />);
  expect(screen.getByText("simulation")).toBeInTheDocument();
});
