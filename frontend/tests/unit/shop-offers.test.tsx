/** The offers a shop sells with their versions, and the rule that records are written on agreements only, as Studio shows and changes them. */
import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { QueryProvider } from "../../src/kit/query";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import OffersPanel from "../../../components/orders/ui/admin/modular/OffersPanel";
import type { ShopOffer } from "../../../components/orders/ui/admin/modular/shop-offers";
import WriteAuthorityPanel, {
  type WriteAuthority,
} from "../../../components/orders/ui/admin/modular/WriteAuthorityPanel";

const OFFERS = "/api/merchant/commerce/offers";
const RULE = "/api/merchant/commerce/authority";
const studio: ShopOffer = {
  id: "offer:studio-day@1.0.0",
  modelId: "studio-day",
  name: null,
  description: null,
  translations: {},
  composition: true,
  state: "on_sale",
  version: 2,
  currency: "EUR",
  unitMinor: 4202,
  lines: [
    {
      lineId: "booking:slot",
      commitment: "reserve_window",
      resourceType: "capacity_window",
      product: "ROOM-1",
      accessTerms: { days: null, maxUses: null, afterFullRefund: "stays" },
    },
    {
      lineId: "course:access",
      commitment: "grant_access",
      resourceType: "entitlement",
      product: "PASS-1",
      productName: "Open bench, one month",
      accessTerms: { days: 30, maxUses: 5, afterFullRefund: "stays" },
    },
  ],
  versions: [
    { version: 2, model: "1.0.0", onSale: true },
    { version: 1, model: "1.0.0", onSale: false },
  ],
};

/** The offers of a shop that writes in German first and in two more languages, one of them outside the interface. */
const listing = (offer: ShopOffer) => ({
  offers: [offer],
  mainLocale: "de-DE",
  locales: ["de-DE", "en-GB", "nl-NL"],
});

function shop(answers: Record<string, (body: any) => unknown>) {
  return vi.fn(async (path: string, body?: any, method?: string) => {
    const answer = answers[method ? `${method} ${path}` : path];
    if (!answer) throw Error(`Unexpected ${path}`);
    return structuredClone(await answer(body));
  });
}
function show(panel: ReactElement, locale = "en-GB") {
  localStorage.setItem("rac-locale", locale);
  return render(
    <LocaleProvider>
      <QueryProvider scope={String(Math.random())}>{panel}</QueryProvider>
    </LocaleProvider>,
  );
}
const sent = (request: ReturnType<typeof shop>, path: string) =>
  request.mock.calls.filter(([p, body]) => p === path && body !== undefined);

afterEach(() => localStorage.removeItem("rac-locale"));

describe("offers of the shop", () => {
  it("says which product and which place keep an offer from customers", async () => {
    const missing = [
      { lineId: "booking:slot", lacks: "place" as const, named: "bench" },
      { lineId: "course:access", lacks: "product" as const, named: "PASS-1" },
    ];
    const entry = async (offer: ShopOffer) => {
      const view = show(
        <OffersPanel
          request={shop({ [OFFERS]: () => listing(offer) })}
          canWrite
        />,
      );
      const text = (await screen.findByRole("listitem", { name: studio.id }))
        .textContent;
      view.unmount();
      return text;
    };
    const says = "Customers do not see this yet. Still missing:";
    const kept = await entry({ ...studio, buyable: false, missing });
    expect(kept).toContain(
      `${says}“bench” in the list “To lend and to book”, with how many there arethe product PASS-1, active and visible in the shop (Give access)`,
    );
    // Neither an offer that sells nor one the shop took out itself, nor the answer of the release before.
    for (const other of [
      { ...studio, buyable: true, missing: [] },
      {
        ...studio,
        state: "withdrawn" as const,
        buyable: false,
        missing,
      },
      studio,
    ])
      expect(await entry(other)).not.toContain(says);
  });

  it("shows the version on sale and publishes only what the merchant changed as the next one", async () => {
    let offer = studio;
    const request = shop({
      [OFFERS]: () => listing(offer),
      [`${OFFERS}/revise`]: () => {
        offer = {
          ...studio,
          version: 3,
          versions: [
            { version: 3, model: "1.0.0", onSale: true },
            ...studio.versions.map((one) => ({ ...one, onSale: false })),
          ],
        };
        return { offer };
      },
    });
    show(<OffersPanel request={request} canWrite />);
    const entry = await screen.findByRole("listitem", { name: studio.id });
    expect(entry).toHaveTextContent("On sale");
    expect(entry).toHaveTextContent(
      "studio-day 1.0.0On sale€42.02Name, price and terms: version 2 of 2",
    );
    expect(entry).toHaveTextContent(
      "Give access: Open bench, one month PASS-1 · 30 days of access · 5 uses · stays after a full refund",
    );
    // A product the catalogue does not name keeps its number alone.
    expect(entry).toHaveTextContent(/: ROOM-1(?! ROOM)/);
    expect(entry).not.toHaveTextContent(/course:access|offer:/);
    fireEvent.click(
      within(entry).getByRole("button", {
        name: /^Change name, price or terms/,
      }),
    );
    const publish = screen.getByRole("button", { name: "Publish version 3" });
    expect(publish).toBeDisabled();
    const access = screen.getByRole("group", { name: "Give access" });
    const pass = within(access).getByLabelText(/^Product that sets/);
    expect(pass).toHaveAccessibleDescription("Open bench, one month");
    fireEvent.change(pass, { target: { value: "PASS-2" } });
    expect(pass).not.toHaveAccessibleDescription();
    fireEvent.change(within(access).getByLabelText(/^Number of uses/), {
      target: { value: "" },
    });
    // Whether access outlives its money is the merchant's to say, and the offer shows which of the two holds.
    const refund = within(access).getByLabelText(/^After a full refund/);
    expect(refund).toHaveValue("stays");
    fireEvent.change(refund, { target: { value: "ends" } });
    fireEvent.click(publish);
    await screen.findByText(
      "studio-day 1.0.0: version 3 of name, price and terms is on sale.",
    );
    expect(sent(request, `${OFFERS}/revise`)).toEqual([
      [
        `${OFFERS}/revise`,
        {
          offerId: studio.id,
          expectedVersion: 2,
          priceProducts: { "course:access": "PASS-2" },
          accessTerms: {
            "course:access": {
              days: 30,
              maxUses: null,
              afterFullRefund: "ends",
            },
          },
          translations: {},
        },
      ],
    ]);
    expect(await screen.findByText(/version 3 of 3/)).toBeInTheDocument();
    // Only access can run for a time; a booked time has no such field.
    expect(screen.queryByLabelText(/^Access in days/)).toBeNull();
  });

  it("names an offer in the languages of the shop and sends only what changed", async () => {
    let offer: ShopOffer = {
      ...studio,
      name: "Workshop day",
      description: "A day at the bench",
      translations: {
        de: { name: "Werkstatttag", description: "Ein Tag an der Werkbank" },
        en: { name: "Workshop day", description: "A day at the bench" },
      },
    };
    const request = shop({
      [OFFERS]: () => listing(offer),
      [`${OFFERS}/revise`]: () => {
        offer = { ...offer, name: "Bench day", version: 3 };
        return { offer };
      },
    });
    show(<OffersPanel request={request} canWrite />);
    const entry = await screen.findByRole("listitem", { name: studio.id });
    expect(within(entry).getByText("Workshop day").tagName).toBe("STRONG");
    expect(entry).toHaveTextContent("A day at the bench");
    fireEvent.click(
      within(entry).getByRole("button", { name: /^Change name/ }),
    );
    const texts = within(
      screen.getByRole("group", { name: "What buyers read" }),
    );
    // One content language at a time, first the one the merchant works in.
    expect(texts.getAllByRole("textbox")).toHaveLength(2);
    expect(texts.getByLabelText("Name")).toHaveValue("Workshop day");
    fireEvent.change(texts.getByLabelText("Name"), {
      target: { value: "Bench day" },
    });
    // An empty description is a text of its own; a language without one shows the main language.
    const language = texts.getByRole("combobox");
    fireEvent.change(language, { target: { value: "nl-NL" } });
    expect(texts.getByLabelText("Name")).toHaveValue("");
    expect(texts.getByLabelText("Name")).toHaveAttribute(
      "placeholder",
      "Werkstatttag",
    );
    fireEvent.change(texts.getByLabelText("Description"), {
      target: { value: "x" },
    });
    fireEvent.change(texts.getByLabelText("Description"), {
      target: { value: "" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Publish version 3" }));
    await screen.findByText(
      "Bench day: version 3 of name, price and terms is on sale.",
    );
    expect(sent(request, `${OFFERS}/revise`)[0]?.[1]).toEqual({
      offerId: studio.id,
      expectedVersion: 2,
      priceProducts: {},
      accessTerms: {},
      translations: {
        en: { name: "Bench day", description: "A day at the bench" },
        "nl-NL": { name: null, description: "" },
      },
    });
  });

  it("tells the versions of a model apart and counts price and terms only once there are several", async () => {
    const offer = (version: string, state: ShopOffer["state"]) => ({
      ...studio,
      id: `offer:studio-day@${version}`,
      state,
      version: 1,
      versions: [{ version: 1, model: `studio-day@${version}`, onSale: true }],
    });
    const request = shop({
      [OFFERS]: () => ({
        offers: [offer("2.0.0", "on_sale"), offer("1.0.0", "replaced")],
      }),
    });
    show(<OffersPanel request={request} canWrite={false} />);
    expect(
      await screen.findByRole("listitem", { name: "offer:studio-day@2.0.0" }),
    ).toHaveTextContent("studio-day 2.0.0On sale");
    expect(
      screen.getByRole("listitem", { name: "offer:studio-day@1.0.0" }),
    ).toHaveTextContent("studio-day 1.0.0Replaced");
    expect(screen.queryByText(/version 1 of/i)).toBeNull();
  });

  it("ends a sale and sells again without naming a version nobody sells", async () => {
    let state: ShopOffer["state"] = "on_sale";
    const now = () => ({ ...studio, state });
    const request = shop({
      [OFFERS]: () => listing(now()),
      [`${OFFERS}/withdraw`]: () => {
        state = "withdrawn";
        return { offer: now() };
      },
      [`${OFFERS}/revise`]: () => {
        state = "on_sale";
        return { offer: now() };
      },
    });
    show(<OffersPanel request={request} canWrite />, "de-DE");
    fireEvent.click(
      await screen.findByRole("button", { name: /^Verkauf beenden/ }),
    );
    await screen.findByText(/wird nicht mehr verkauft/);
    fireEvent.click(
      await screen.findByRole("button", { name: /^Wieder verkaufen/ }),
    );
    await screen.findByRole("button", { name: /^Verkauf beenden/ });
    expect(sent(request, `${OFFERS}/withdraw`)[0]?.[1]).toEqual({
      offerId: studio.id,
      expectedVersion: 2,
    });
    expect(sent(request, `${OFFERS}/revise`)[0]?.[1]).toEqual({
      offerId: studio.id,
    });
  });

  it("tells why a change was refused and lets a reader change nothing", async () => {
    const request = shop({
      [OFFERS]: () => listing(studio),
      [`${OFFERS}/withdraw`]: () =>
        Promise.reject(Error("This offer has changed; reload it first")),
    });
    const { unmount } = show(<OffersPanel request={request} canWrite />);
    fireEvent.click(
      await screen.findByRole("button", { name: /^End the sale/ }),
    );
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "This offer has changed; reload it first",
    );
    unmount();
    show(<OffersPanel request={request} canWrite={false} />);
    await screen.findByRole("listitem", { name: studio.id });
    expect(screen.queryByRole("button")).toBeNull();
  });
});

describe("rule for the shop's records", () => {
  const open: WriteAuthority = {
    strict: false,
    forced: false,
    complete: false,
    missing: [
      { kind: "rentals", count: 2, more: false, examples: ["o-1", "o-2"] },
      { kind: "stock", count: 100, more: true, examples: ["o-3"] },
    ],
  };

  it("lists what is missing and switches only when nothing is", async () => {
    let state = open;
    const request = shop({
      [RULE]: () => state,
      [`${RULE}/take-over`]: () => {
        state = { ...open, complete: true, missing: [] };
        return { ...state, taken: 102 };
      },
      [`PUT ${RULE}`]: ({ strict }) => (state = { ...state, strict }),
    });
    show(<WriteAuthorityPanel request={request} canWrite />);
    expect(await screen.findByText("Rentals: 2, for example o-1, o-2")).toBe(
      screen.getAllByRole("listitem")[0],
    );
    expect(
      screen.getByText("Stock taken by orders: more than 100, for example o-3"),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Require agreements" }),
    ).toBeDisabled();
    fireEvent.click(
      screen.getByRole("button", { name: "Take over existing records" }),
    );
    await screen.findByText("102 records have their agreement now.");
    await waitFor(() =>
      expect(
        screen.getByRole("button", { name: "Require agreements" }),
      ).toBeEnabled(),
    );
    fireEvent.click(screen.getByRole("button", { name: "Require agreements" }));
    expect(
      await screen.findByText("The rule applies to this shop."),
    ).toBeInTheDocument();
    expect(request).toHaveBeenCalledWith(RULE, { strict: true }, "PUT");
  });

  it("offers no switch where the server decides", async () => {
    const request = shop({
      [RULE]: () => ({
        strict: true,
        forced: true,
        complete: true,
        missing: [],
      }),
    });
    show(<WriteAuthorityPanel request={request} canWrite />);
    await screen.findByText("The rule applies to this shop.");
    expect(
      screen.getByText(/The operator of this server requires it/),
    ).toBeInTheDocument();
    expect(screen.queryByRole("button")).toBeNull();
  });
});
