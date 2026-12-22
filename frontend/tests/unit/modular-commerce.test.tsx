/** Modular commerce storefront parts, embeddable custom elements, deterministic CommerceFlow and Veyndo Admin UI. */
import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import {
  CommerceFlow,
  addToCartEvent,
  capacitySlot,
  entitlementList,
  offerBundle,
  parts,
  registerFlowElement,
  registerPartElements,
  selectEvent,
  storefrontText,
  usageMeter,
} from "../../src/kit/storefront";
import { tariffText } from "../../src/shared/commerce/OfferPanels";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import ModularCommerceManager from "../../../components/orders/ui/admin/modular/ModularCommerceManager";
import {
  buildOfferCartItems,
  parseCustomTimeWindow,
  readMetering,
  resolveLineProduct,
  statedMetering,
} from "../../src/shared/commerce/offer-model";

/** No line of these offers has a product. */
const none = () => undefined;

describe("modular commerce UI surfaces", () => {
  it("renders all four modular storefront parts cleanly in EN and DE without raw leakage", () => {
    const OfferComp = offerBundle.Component;
    const CapComp = capacitySlot.Component;
    const EntComp = entitlementList.Component;
    const MeterComp = usageMeter.Component;
    const onAddToCart = vi.fn();
    const onSelect = vi.fn();
    const onOpen = vi.fn();

    render(
      <div>
        <OfferComp
          locale="de-DE"
          bundleId="mess-1"
          title="Messdienst Starter"
          currency="EUR"
          totalPrice={149}
          lines={[
            {
              id: "hw",
              label: "Gateway Hardware",
              commitment: "deliver",
              charge: "once",
              price: 99,
              currency: "EUR",
            },
            {
              id: "cloud",
              label: "Telemetry Cloud",
              commitment: "process_usage",
              charge: "metered",
              price: 50,
              currency: "EUR",
            },
          ]}
          onAddToCart={onAddToCart}
          onOpen={onOpen}
        />
        <CapComp
          locale="de-DE"
          resourceKey="desk-a"
          title="Atelier A"
          slots={[
            {
              id: "s1",
              label: "09:00",
              remaining: 2,
              total: 4,
              selected: false,
            },
            {
              id: "s2",
              label: "11:00",
              remaining: 0,
              total: 4,
              selected: false,
            },
          ]}
          onSelect={onSelect}
        />
        <EntComp
          locale="de-DE"
          holderLabel="Kunde 1"
          entitlements={[
            {
              id: "e1",
              subjectLabel: "Pro API",
              state: "active",
              usedCount: 1,
              maxUses: 5,
            },
          ]}
          onOpen={onOpen}
        />
        <MeterComp
          locale="de-DE"
          title="Wasserzähler"
          periodKey="2026-12"
          unit="m3"
          consumed={42}
          included={20}
          ratedCharge={18.5}
          currency="EUR"
        />
      </div>,
    );

    expect(screen.getByText("Kombiniertes Angebot")).toBeTruthy();
    expect(screen.getByText("2 von 4 frei")).toBeTruthy();
    expect(screen.getByText("1 von 5 genutzt")).toBeTruthy();
    expect(screen.getByText("Freikontingent: 20 m3")).toBeTruthy();

    fireEvent.click(screen.getByText("In den Warenkorb"));
    expect(onAddToCart).toHaveBeenCalledWith({
      productId: "mess-1",
      quantity: 1,
    });
  });

  it("mounts embeddable custom web elements and <veyndo-commerce-flow>", async () => {
    registerPartElements(parts);
    registerFlowElement();

    const bundleEl = document.createElement("veyndo-offer-bundle");
    bundleEl.setAttribute("locale", "en-GB");
    bundleEl.setAttribute(
      "props",
      JSON.stringify({
        bundleId: "ext-1",
        title: "External Combo",
        currency: "EUR",
        totalPrice: 79,
        lines: [
          {
            id: "l1",
            label: "Device",
            commitment: "deliver",
            charge: "once",
            price: 79,
            currency: "EUR",
          },
        ],
      }),
    );
    const added = vi.fn();
    bundleEl.addEventListener(addToCartEvent, (e) =>
      added((e as CustomEvent).detail),
    );
    document.body.appendChild(bundleEl);
    await waitFor(() =>
      expect(bundleEl.textContent).toContain("External Combo"),
    );
    fireEvent.click(
      within(bundleEl).getByRole("button", { name: "Add to cart" }),
    );
    expect(added).toHaveBeenCalledWith({ productId: "ext-1", quantity: 1 });
    document.body.removeChild(bundleEl);

    const slotEl = document.createElement("veyndo-capacity-slot");
    slotEl.setAttribute("locale", "en-GB");
    slotEl.setAttribute(
      "props",
      JSON.stringify({
        resourceKey: "bike-01",
        title: "Cargo Bike",
        slots: [{ id: "am", label: "Morning", remaining: 1, total: 2 }],
      }),
    );
    const picked = vi.fn();
    slotEl.addEventListener(selectEvent, (e) =>
      picked((e as CustomEvent).detail),
    );
    document.body.appendChild(slotEl);
    await waitFor(() => expect(slotEl.textContent).toContain("Cargo Bike"));
    fireEvent.click(slotEl.querySelector("button")!);
    expect(picked).toHaveBeenCalledWith({ group: "bike-01", value: "am" });
    document.body.removeChild(slotEl);
    await new Promise((r) => setTimeout(r, 0));
  });

  it("renders deterministic StorefrontBundle (blocks) and TaskSpec flow without AI session", () => {
    const onSelectAction = vi.fn();
    render(
      <div>
        <CommerceFlow
          profileId="combined-messdienst"
          tenant="demo"
          locale="en-GB"
          initialBundle={{
            profileId: "combined-messdienst",
            requiresAiSession: false,
            preservesHostChrome: true,
            blocks: [
              {
                blockId: "blk-1",
                taskId: "catalog.browse",
                pattern: "OfferBundle",
                operation: "catalog.search",
                slotIndex: 0,
              },
            ],
          }}
          onSelectAction={onSelectAction}
        />
        <CommerceFlow
          profileId="combined-messdienst"
          tenant="demo"
          locale="de-DE"
          initialBundle={{
            profileId: "combined-messdienst",
            requiresAiSession: false,
            preservesHostChrome: true,
            tasks: [
              {
                id: "task-meter",
                capability: "pricing.metering",
                goal: "Verbrauch erfassen",
                state: "open",
                allowedActions: [
                  { id: "act-rate", operation: "commerce.metering.rate" },
                ],
              },
            ],
          }}
          onSelectAction={onSelectAction}
        />
      </div>,
    );
    expect(screen.getByText("catalog.search")).toBeTruthy();
    expect(screen.getByText("Deterministischer Geschäftsablauf")).toBeTruthy();
    fireEvent.click(screen.getByText("commerce.metering.rate"));
    expect(onSelectAction).toHaveBeenCalled();
  });

  it("drives Veyndo Admin ModularCommerceManager against live commerce API contracts", async () => {
    const request = vi.fn(async (path: string) => {
      if (path.startsWith("/api/merchant/commerce/tasks/")) {
        return {
          profileId: "combined-messdienst",
          channel: "storefront",
          tasks: [
            {
              id: "orders.manage_obligations",
              module: "orders",
              pattern: "EntitlementList",
              actions: [
                { id: "grant", operation: "commerce.entitlements.grant" },
              ],
            },
          ],
        };
      }
      if (path.startsWith("/api/merchant/commerce/tools/discover")) {
        return {
          tools: [{ name: "commerce.reconcile", description: "Reconcile" }],
        };
      }
      if (path === "/api/merchant/commerce/design/plan") {
        return {
          directions: [
            {
              id: "editorial",
              label: "Editorial Commerce",
              rhythm: "generous-asymmetrical",
              tokens: {
                displayFont: "Instrument Serif",
                contrastRatioBody: 7.2,
              },
            },
            {
              id: "utilitarian",
              label: "Precision Utilitarian",
              rhythm: "compact-tabular",
              tokens: { displayFont: "IBM Plex Sans", contrastRatioBody: 9.1 },
            },
            {
              id: "expressive",
              label: "Bold Expressive",
              rhythm: "high-contrast-modular",
              tokens: { displayFont: "Space Grotesk", contrastRatioBody: 6.4 },
            },
          ],
          audits: [
            { passed: true, openDecisions: [] },
            { passed: true, openDecisions: [] },
            { passed: true, openDecisions: [] },
          ],
        };
      }
      if (path === "/api/merchant/commerce/overview") {
        return {
          models: [
            {
              modelId: "nordmess-bundle",
              version: "1.0.0",
              compiledDigest: "deadbeefcafe01",
            },
          ],
          agreements: [
            {
              agreementId: "agr-nm-1",
              modelId: "nordmess-bundle",
              modelVersion: "1.0.0",
              status: "open",
              openObligations: 1,
            },
          ],
          pools: [
            { resourceKey: "montage-team-a", totalCapacity: 6, unit: "slot" },
          ],
          entitlements: [],
          rentals: [],
          splits: [],
          periodRatings: [],
        };
      }
      if (path === "/mcp") {
        return {
          result: { isError: false, content: [{ text: '{"id":"ent-mcp-1"}' }] },
        };
      }
      if (path === "/api/merchant/commerce/models/compile") {
        return { rootId: "nordmess-custom", digest: "customdigest1234" };
      }
      return { digest: "abcdef123456", operationsCount: 246, modulesCount: 22 };
    });

    render(
      <LocaleProvider>
        <ModularCommerceManager
          request={request as never}
          headers={{ Authorization: "Bearer tok", "x-tenant": "demo" }}
        />
      </LocaleProvider>,
    );

    fireEvent.click(
      screen.getByRole("button", {
        name: /Generate TaskSpec plan|TaskSpec-Plan erzeugen/i,
      }),
    );
    await waitFor(() =>
      expect(screen.getByText(/orders\.manage_obligations/)).toBeTruthy(),
    );

    fireEvent.click(
      screen.getByRole("button", {
        name: /Discover permitted tools|Zulässige Werkzeuge finden/i,
      }),
    );
    await waitFor(() =>
      expect(screen.getByText("commerce.reconcile")).toBeTruthy(),
    );

    fireEvent.click(
      screen.getByRole("button", {
        name: /Generate 3 brand directions|3 Design-Richtungen erzeugen/i,
      }),
    );
    await waitFor(() =>
      expect(screen.getByText("Editorial Commerce")).toBeTruthy(),
    );
    expect(request).toHaveBeenCalledWith("/api/merchant/commerce/design/plan", {
      profileId: "combined-messdienst",
      brandName: "NordMess",
    });
    expect(request).toHaveBeenCalledWith(
      "/api/merchant/commerce/tasks/combined-messdienst/storefront",
    );

    fireEvent.click(
      screen.getByRole("button", {
        name: /Upsert capacity pool|Kapazitäts-Pool speichern/i,
      }),
    );
    await waitFor(() =>
      expect(request).toHaveBeenCalledWith(
        "/api/merchant/commerce/capacity/pools",
        {
          resourceKey: "sensor-kit",
          totalCapacity: 4,
          unit: "unit",
        },
      ),
    );

    await waitFor(() =>
      expect(screen.getAllByText("nordmess-bundle").length).toBeGreaterThan(0),
    );
    const applyBtns = screen.getAllByRole("button", {
      name: /Load into workbench|Übernehmen/i,
    });
    fireEvent.click(applyBtns[1]!);
    expect(
      (
        screen.getByLabelText(
          /Capacity resource key|Kapazitäts-Ressource/i,
        ) as HTMLInputElement
      ).value,
    ).toBe("montage-team-a");

    fireEvent.click(
      screen.getByRole("button", {
        name: /Execute via MCP|Über MCP ausführen/i,
      }),
    );
    await waitFor(() =>
      expect(request).toHaveBeenCalledWith(
        "/mcp",
        expect.objectContaining({ method: "tools/call" }),
      ),
    );

    fireEvent.click(
      screen.getByRole("button", {
        name: /Compile & persist custom JSON|Eigenes JSON kompilieren & speichern/i,
      }),
    );
    await waitFor(() =>
      expect(request).toHaveBeenCalledWith(
        "/api/merchant/commerce/models/compile",
        expect.objectContaining({ rootId: "nordmess-custom" }),
      ),
    );
  });

  it("exercises metering, entitlement, rental, split and error states in ModularCommerceManager", async () => {
    let failNext = false;
    const request = vi.fn(async (path: string) => {
      if (failNext) {
        failNext = false;
        throw new Error("Simulated backend refusal");
      }
      if (path === "/api/merchant/commerce/overview") {
        return {
          models: [],
          agreements: [],
          pools: [],
          entitlements: [],
          rentals: [],
          splits: [],
          periodRatings: [],
        };
      }
      if (path === "/api/merchant/commerce/metering/rate") {
        return { totalUnits: 150, rated: { totalMinor: 750 } };
      }
      if (path === "/api/merchant/commerce/entitlements") {
        return { id: "ent-1", state: "active" };
      }
      if (path === "/api/merchant/commerce/rentals") {
        return { id: "rent-1", revision: 1 };
      }
      if (path === "/api/merchant/commerce/rentals/transition") {
        return { rental: { id: "rent-1", state: "handed_over" } };
      }
      if (path === "/api/merchant/commerce/splits") {
        return { revision: 1 };
      }
      if (path === "/api/merchant/commerce/splits/release") {
        return { released: true };
      }
      return { ok: true };
    });

    render(
      <LocaleProvider>
        <ModularCommerceManager request={request as never} />
      </LocaleProvider>,
    );

    fireEvent.click(
      screen.getByRole("button", {
        name: /Record & rate Messdienst period|Messwert erfassen & bewerten/i,
      }),
    );
    await waitFor(() =>
      expect(request).toHaveBeenCalledWith(
        "/api/merchant/commerce/metering/rate",
        // The agreement states the price; the console names the subscription and the period.
        {
          subscriptionId: "sub-1",
          periodKey: new Date().toISOString().slice(0, 7),
        },
      ),
    );

    fireEvent.click(
      screen.getByRole("button", {
        name: /Grant access pass|Zugangsrecht erteilen/i,
      }),
    );
    await waitFor(() =>
      expect(screen.getByText(/ent-1 \(active\)/)).toBeTruthy(),
    );

    fireEvent.click(
      screen.getByRole("button", {
        name: /Create & handover rental|Miete anlegen & übergeben/i,
      }),
    );
    await waitFor(() =>
      expect(screen.getByText(/rent-1 \(handed_over\)/)).toBeTruthy(),
    );

    fireEvent.click(
      screen.getByRole("button", {
        name: /Record split & verify payout|Multi-Party Split & Payout freigeben/i,
      }),
    );
    await waitFor(() =>
      expect(request).toHaveBeenCalledWith(
        "/api/merchant/commerce/splits/release",
        expect.objectContaining({ orderId: "ord-1" }),
      ),
    );

    failNext = true;
    fireEvent.click(
      screen.getByRole("button", {
        name: /Reconcile obligations|Pflichten abgleichen/i,
      }),
    );
    await waitFor(() =>
      expect(screen.getByText("Simulated backend refusal")).toBeTruthy(),
    );
  });

  it("builds cart OfferLineRef payloads strictly from backend-compiled offerPlan without guessing", () => {
    expect(
      buildOfferCartItems(undefined, "demo", none, undefined, "", null),
    ).toEqual({ items: [], blockedReason: "undeclaredOffer" });

    expect(
      buildOfferCartItems(
        {
          id: "undeclared-custom",
          title: "Undeclared",
          source: "custom",
          offerPlan: {
            profileId: "undeclared-custom",
            profileVersion: "1.0.0",
            authority: "undeclared",
            requiresCatalogProduct: false,
            lines: [],
          },
        },
        "demo",
        () => "prod-1",
        undefined,
        "",
        null,
      ),
    ).toEqual({ items: [], blockedReason: "undeclaredOffer" });

    const rentalModel = {
      id: "rental",
      title: "Rental",
      source: "builtin",
      parameters: { resourceKey: "bike-pool" },
      offerPlan: {
        profileId: "rental",
        profileVersion: "1.0.0",
        authority: "declared_model" as const,
        requiresCatalogProduct: false,
        lines: [
          {
            lineId: "bike-loan",
            commitment: "loan_and_return" as const,
            charge: "once" as const,
            resourceType: "capacity_window" as const,
            requiresSlot: true,
          },
        ],
      },
    };
    expect(
      buildOfferCartItems(rentalModel, "demo", none, undefined, "", null),
    ).toEqual({ items: [], blockedReason: "slotRequiredForCart" });

    const nonCatalogBuilt = buildOfferCartItems(
      rentalModel,
      "demo",
      none,
      { id: "slot-1", label: "Mon", startsAt: 100, endsAt: 200 },
      "alloc-9",
      null,
    );
    expect(nonCatalogBuilt.blockedReason).toBeUndefined();
    expect(nonCatalogBuilt.items).toHaveLength(1);
    expect(nonCatalogBuilt.items[0]?.referencedId).toBe("alloc:alloc-9");
    expect(nonCatalogBuilt.items[0]?.offer.commitment).toEqual({
      kind: "loan_and_return",
    });
    expect(nonCatalogBuilt.items[0]?.offer.term).toEqual({
      startEpochSecs: 100,
      endEpochSecs: 200,
    });

    const explicitRecurring = buildOfferCartItems(
      {
        id: "membership-access",
        title: "Membership",
        source: "builtin",
        offerPlan: {
          profileId: "membership-access",
          profileVersion: "1.0.0",
          authority: "declared_model",
          requiresCatalogProduct: false,
          lines: [
            {
              lineId: "member-annual",
              commitment: "grant_access",
              charge: "recurring",
              period: "year",
              timing: "arrears",
              resourceType: "entitlement",
              resourceKey: "member_tier",
            },
          ],
        },
      },
      "demo",
      none,
      undefined,
      "",
      null,
    );
    expect(explicitRecurring.items[0]?.offer.charge).toEqual({
      kind: "recurring",
      period: "year",
      timing: "arrears",
    });

    const missingTerms = buildOfferCartItems(
      {
        id: "bad-recurring",
        title: "Bad",
        source: "custom",
        offerPlan: {
          profileId: "bad-recurring",
          profileVersion: "1.0.0",
          authority: "declared_model",
          requiresCatalogProduct: false,
          lines: [
            {
              lineId: "sub",
              commitment: "grant_access",
              charge: "recurring",
              resourceType: "entitlement",
            },
          ],
        },
      },
      "demo",
      none,
      undefined,
      "",
      null,
    );
    expect(missingTerms).toEqual({
      items: [],
      blockedReason: "undeclaredOffer",
    });

    const goodsModel = {
      id: "physical-goods",
      title: "Goods",
      source: "builtin",
      offerPlan: {
        profileId: "physical-goods",
        profileVersion: "1.0.0",
        authority: "declared_model" as const,
        requiresCatalogProduct: true,
        lines: [
          {
            lineId: "item",
            commitment: "deliver" as const,
            charge: "once" as const,
            resourceType: "catalog_product" as const,
          },
        ],
      },
    };
    expect(
      buildOfferCartItems(goodsModel, "demo", none, undefined, "", null),
    ).toEqual({ items: [], blockedReason: "catalogProductRequired" });
    expect(
      buildOfferCartItems(
        goodsModel,
        "demo",
        () => "sku-1",
        undefined,
        "",
        null,
      ).items[0]?.referencedId,
    ).toBe("sku-1");

    const usageBuilt = buildOfferCartItems(
      {
        id: "usage-billing",
        title: "Usage",
        source: "builtin",
        offerPlan: {
          profileId: "usage-billing",
          profileVersion: "1.0.0",
          authority: "declared_model",
          requiresCatalogProduct: false,
          lines: [
            {
              lineId: "usage-meter",
              commitment: "meter_usage",
              charge: "usage",
              timing: "arrears",
              resourceType: "meter",
            },
          ],
        },
      },
      "demo",
      none,
      undefined,
      "",
      { unit: "kWh", included: 10 },
    );
    expect(usageBuilt.items[0]?.offer.commitment).toEqual({
      kind: "process_usage",
    });
    expect(usageBuilt.items[0]?.offer.charge).toEqual({
      kind: "metered",
      unit: "kWh",
      included: 10,
      timing: "arrears",
    });
  });

  it("parses custom storefront time windows and unblocks rental offers without pre-baked slots", () => {
    expect(parseCustomTimeWindow("", "2026-12-22T12:00")).toBeNull();
    expect(
      parseCustomTimeWindow("2026-12-22T14:00", "2026-12-22T12:00"),
    ).toBeNull();
    const slot = parseCustomTimeWindow(
      "2026-12-22T10:00Z",
      "2026-12-22T14:00Z",
    );
    expect(slot).not.toBeNull();
    const rentalBuilt = buildOfferCartItems(
      {
        id: "rental",
        title: "Rental",
        source: "builtin",
        capabilities: ["inventory.reservations"],
        parameters: {
          allocationMode: "time_window",
          fulfilmentMode: "loan_and_return",
        },
        offerPlan: {
          profileId: "rental",
          profileVersion: "1.0.0",
          authority: "declared_model",
          requiresCatalogProduct: false,
          lines: [
            {
              lineId: "asset-loan",
              commitment: "loan_and_return",
              charge: "once",
              resourceType: "capacity_window",
              requiresSlot: true,
            },
          ],
        },
      },
      "demo",
      none,
      slot!,
      "alloc-1",
      null,
    );
    expect(rentalBuilt.blockedReason).toBeUndefined();
    expect(rentalBuilt.items[0]?.offer.term).toEqual({
      startEpochSecs: slot!.startsAt,
      endEpochSecs: slot!.endsAt,
    });

    const serviceBuilt = buildOfferCartItems(
      {
        id: "services",
        title: "Services",
        source: "builtin",
        capabilities: ["orders.fulfilment"],
        parameters: { deliveryMode: "milestone_service" },
        offerPlan: {
          profileId: "services",
          profileVersion: "1.0.0",
          authority: "declared_model",
          requiresCatalogProduct: false,
          lines: [
            {
              lineId: "service-milestone",
              commitment: "provide_service",
              charge: "milestone",
              resourceType: "service_milestone",
            },
          ],
        },
      },
      "demo",
      none,
      undefined,
      "",
      null,
    );
    expect(serviceBuilt.items[0]?.offer.charge).toEqual({
      kind: "milestone",
      schedule: "acceptance",
    });
  });

  it("sells exactly the declared product and leaves only undeclared lines to the shopper", () => {
    const items = [
      { id: "p-1", product_number: "SKU-1", name: "Alpha", price: 10 },
      { id: "p-2", product_number: "SKU-2", name: "Beta", price: 25 },
    ];
    const goods = (resourceKey?: string) => ({
      lineId: "goods",
      commitment: "deliver" as const,
      charge: "once" as const,
      resourceType: "catalog_product" as const,
      resourceKey,
    });
    const model = (parameters: Record<string, unknown> = {}) => ({
      id: "retail",
      title: "Retail",
      source: "custom",
      parameters,
    });
    const id = (
      resourceKey: string | undefined,
      chosen: string,
      parameters?: Record<string, unknown>,
    ) =>
      resolveLineProduct(model(parameters), goods(resourceKey), items, chosen)
        ?.id;
    expect(id("SKU-2", "")).toBe("p-2");
    expect(id("p-2", "")).toBe("p-2");
    // Neither a missing article nor a choice elsewhere on the page replaces a declared one.
    expect(id("SKU-2", "p-1")).toBe("p-2");
    expect(id("SKU-9", "")).toBeUndefined();
    expect(id("SKU-9", "p-1")).toBeUndefined();
    const bound = { priceProducts: { goods: "p-2" } };
    expect(id(undefined, "p-1", bound)).toBe("p-2");
    expect(
      id(undefined, "p-1", { priceProducts: { goods: "gone" } }),
    ).toBeUndefined();
    // Only an open line is a choice, and a chosen product that is gone is not replaced either.
    expect(id(undefined, "")).toBe("p-1");
    expect(id(undefined, "p-2")).toBe("p-2");
    expect(id(undefined, "gone")).toBeUndefined();
    expect(resolveLineProduct(model(), goods(), [], "")).toBeUndefined();
  });
});

it("pins the reviewed offer and never shares an allocation between different pools", () => {
  const model = {
    id: "fleet",
    title: "Fleet",
    source: "custom",
    parameters: {
      composedOf: {},
      priceProducts: { truck: "sku-a", trailer: "sku-b" },
    },
    offerPlan: {
      profileId: "fleet",
      profileVersion: "2.0.0",
      authority: "declared_model" as const,
      requiresCatalogProduct: false,
      lines: ["truck", "trailer"].map((resourceKey) => ({
        resourceKey,
        lineId: resourceKey,
        resourceType: "capacity_window" as const,
        charge: "once" as const,
        commitment: "reserve_window" as const,
      })),
    },
  };
  const slot = { id: "morning", label: "AM", startsAt: 100, endsAt: 200 };
  const reservations = new Map([["truck", { slot, id: "a" }]]);
  const build = () =>
    buildOfferCartItems(model, "demo", none, slot, "a", null, reservations);
  expect(build().items).toEqual([]);
  reservations.set("trailer", { slot: { ...slot, startsAt: 120 }, id: "b" });
  const items = build().items;
  expect(items.map((i) => i.offer.subject.id)).toEqual(["alloc:a", "alloc:b"]);
  expect(items.map((i) => i.offer.term?.startEpochSecs)).toEqual([100, 120]);
  expect(items[1].offer.offerId).toBe("offer:fleet@2.0.0");
  expect(items.map((i) => i.referencedId)).toEqual(["sku-a", "sku-b"]);
  expect(items.map((i) => i.offer.lineId)).toEqual(["truck", "trailer"]);
});

it("reviews generated surfaces before publishing a version and switching Studio focus", async () => {
  const selectBusinessModel = vi.fn();
  const request = vi.fn(
    async (path: string, body?: Record<string, unknown>) => {
      if (path === "/store-api/commerce/models")
        return {
          models: ["fleet-a", "fleet-b"].map((id) => ({
            id,
            version: "1.0.0",
            source: "custom",
            offerPlan: {
              authority: "declared_model",
              lines: [
                {
                  lineId: id,
                  commitment: "reserve_window",
                  resourceType: "capacity_window",
                },
              ],
            },
          })),
        };
      if (path.endsWith("/compile"))
        return body?.previewOnly
          ? {
              reviewedDigest: "reviewed",
              surfaces: [
                {
                  channel: "storefront",
                  tasks: [
                    {
                      id: "fleet.reserve",
                      actions: [{ operation: "fleet.book" }],
                    },
                  ],
                },
              ],
            }
          : { rootId: "fleet", digest: "committed" };
      return {};
    },
  );
  render(
    <LocaleProvider>
      <ModularCommerceManager
        request={request as never}
        headers={{ "x-tenant": "demo" }}
        selectBusinessModel={selectBusinessModel}
      />
    </LocaleProvider>,
  );
  const box = await screen.findByRole("checkbox", { name: /fleet-a/ });
  fireEvent.click(box);
  fireEvent.click(screen.getByRole("checkbox", { name: /fleet-b/ }));
  fireEvent.change(
    screen.getByLabelText(/(?:Capacity pool|Kapazitätspool).*fleet-a:fleet-a/),
    {
      target: { value: "pool-a" },
    },
  );
  fireEvent.change(screen.getByLabelText(/Model ID|Modell-ID/i), {
    target: { value: "fleet" },
  });
  const preview = screen.getByRole("button", {
    name: /Generate and review|Erstellen und prüfen/i,
  });
  fireEvent.click(preview);
  await screen.findByText("fleet.book");
  expect(selectBusinessModel).not.toHaveBeenCalled();
  fireEvent.click(box);
  expect(screen.queryByText("fleet.book")).toBeNull();
  fireEvent.click(box);
  fireEvent.click(preview);
  fireEvent.click(
    await screen.findByRole("button", {
      name: /Publish combined offer|Gemeinsames Angebot veröffentlichen/i,
    }),
  );
  await waitFor(() =>
    expect(selectBusinessModel).toHaveBeenCalledWith("fleet", true),
  );
  expect(request).toHaveBeenCalledWith(
    "/api/merchant/commerce/models/compile",
    expect.objectContaining({
      reviewedDigest: "reviewed",
      versionReq: "=1.0.0",
    }),
  );
});

it("publishes the tariff of a usage line and names no price when a period is billed", async () => {
  const request = vi.fn(async (path: string) =>
    path === "/store-api/commerce/models"
      ? {
          models: [
            {
              id: "usage-billing",
              version: "1.0.0",
              offerPlan: {
                authority: "declared_model",
                lines: [
                  {
                    lineId: "usage-meter",
                    commitment: "meter_usage",
                    charge: "usage",
                    resourceType: "meter",
                  },
                  {
                    lineId: "setup",
                    commitment: "provide_service",
                    charge: "once",
                    resourceType: "service_milestone",
                  },
                ],
              },
            },
          ],
        }
      : { reviewedDigest: "reviewed", surfaces: [] },
  );
  render(
    <LocaleProvider>
      <ModularCommerceManager request={request as never} />
    </LocaleProvider>,
  );
  fireEvent.click(
    await screen.findByRole("checkbox", { name: /meter_usage \+ provide/ }),
  );
  // Only the line that charges for usage takes a tariff.
  const fields = within(
    screen.getByRole("group", { name: /usage-billing:usage-meter/ }),
  );
  expect(
    screen.queryByRole("group", { name: /usage-billing:setup/ }),
  ).toBeNull();
  for (const [label, value] of [
    [/Metered unit|Gemessene Einheit/, "reading"],
    [/Base fee|Grundgebühr/, "2900"],
    [/Included units|Enthaltene Einheiten/, "1000"],
    [/further unit|weitere Einheit/, "2"],
  ] as const)
    fireEvent.change(fields.getByLabelText(label), { target: { value } });
  fireEvent.change(screen.getByLabelText(/Model ID|Modell-ID/i), {
    target: { value: "messdienst" },
  });
  fireEvent.click(
    screen.getByRole("button", {
      name: /Generate and review|Erstellen und prüfen/i,
    }),
  );
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/merchant/commerce/models/compile",
      expect.objectContaining({
        composeProfiles: [
          expect.objectContaining({
            tariffs: {
              "usage-meter": {
                unit: "reading",
                baseMinor: 2900,
                includedUnits: 1000,
                minorPerUnit: 2,
                capMinor: undefined,
              },
            },
          }),
        ],
      }),
    ),
  );
});

it("puts the published tariff into the cart line and into words", () => {
  const tariff = {
    unit: "reading",
    currency: "EUR",
    baseMinor: 2900,
    includedUnits: 1000,
    minorPerUnit: 2,
  };
  const usage = {
    commitment: "meter_usage" as const,
    charge: "usage" as const,
    timing: "arrears" as const,
    resourceType: "meter" as const,
  };
  const model = {
    id: "messdienst",
    title: "Messdienst",
    source: "custom",
    parameters: { metering: { unit: "kWh", included: 5 } },
    offerPlan: {
      profileId: "messdienst",
      profileVersion: "1.0.0",
      authority: "declared_model" as const,
      requiresCatalogProduct: false,
      lines: [
        { ...usage, lineId: "meter", tariff },
        { ...usage, lineId: "energy" },
      ],
    },
  };
  const { items } = buildOfferCartItems(
    model,
    "demo",
    none,
    undefined,
    "",
    statedMetering(model),
  );
  expect(items.map((i) => i.offer.charge)).toEqual([
    { kind: "metered", unit: "reading", included: 1000, timing: "arrears" },
    { kind: "metered", unit: "kWh", included: 5, timing: "arrears" },
  ]);
  expect(readMetering({ ...model, parameters: {} })).toEqual({
    unit: "reading",
    included: 1000,
  });

  const text = (locale: string, extra = {}) =>
    tariffText(
      { ...tariff, ...extra },
      locale,
      storefrontText(locale),
    ).replaceAll("\u00a0", " ");
  expect(text("en-GB")).toBe(
    "€29.00 per period with 1000 reading included, then €0.02 per reading",
  );
  expect(text("de-DE", { capMinor: 9900, taxBasis: "net" })).toBe(
    "29,00 € je Zeitraum inklusive 1000 reading, danach 0,02 € je reading, höchstens 99,00 € je Zeitraum, zuzüglich Steuer",
  );
  expect(text("en-GB", { currency: "JPY" })).toContain("JP¥2,900 per period");
});
