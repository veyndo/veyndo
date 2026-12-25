/** Modular commerce storefront parts, embeddable custom elements, deterministic CommerceFlow and Veyndo Admin UI. */
import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import {
  CommerceFlow,
  addToCartEvent,
  capacitySlot,
  entitlementList,
  offerBundle,
  parts,
  registerPartElements,
  selectEvent,
  storefrontText,
  usageMeter,
} from "../../src/kit/storefront";
import { tariffText } from "../../src/shared/commerce/agreed-terms";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import ModularCommerceManager from "../../../components/orders/ui/admin/modular/ModularCommerceManager";
import ModelRelations from "../../../components/orders/ui/admin/modular/ModelRelations";
import RelationStates from "../../../components/orders/ui/admin/modular/RelationStates";
import { useRelationText } from "../../../components/orders/ui/admin/modular/relation-i18n";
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

    // An offer says what it is by its name and its parts, not by a heading of its kind.
    expect(screen.queryByText("Kombiniertes Angebot")).toBeNull();
    expect(screen.getByText("2 von 4 frei")).toBeTruthy();
    expect(screen.getByText("1 von 5 genutzt")).toBeTruthy();
    expect(screen.getByText("20 m3 inklusive")).toBeTruthy();

    fireEvent.click(screen.getByText("In den Warenkorb"));
    expect(onAddToCart).toHaveBeenCalledWith({
      productId: "mess-1",
      quantity: 1,
    });
  });

  it("mounts embeddable custom web elements", async () => {
    registerPartElements(parts);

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
          locale="en-GB"
          bundle={{
            profileId: "combined-messdienst",
            requiresAiSession: false,
            preservesHostChrome: true,
            blocks: [
              {
                blockId: "blk-1",
                taskId: "catalog.browse",
                pattern: "discovery",
                operation: "catalog.search",
                slotIndex: 0,
              },
            ],
          }}
          onSelectAction={onSelectAction}
        />
        <CommerceFlow
          locale="de-DE"
          bundle={{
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
    expect(screen.getByText("Find the right product")).toBeTruthy();
    expect(
      screen.getByRole("button", { name: "Search products" }),
    ).toBeTruthy();
    expect(screen.getByText("So geht es weiter")).toBeTruthy();
    // An operation without a name for shoppers keeps its own.
    fireEvent.click(screen.getByText("commerce.metering.rate"));
    expect(onSelectAction).toHaveBeenCalled();
  });

  it("plans tasks, tools and brand directions for the chosen model and leads each task to its records", async () => {
    let refuse = false;
    const onOpenRecords = vi.fn();
    const request = vi.fn(async (path: string) => {
      if (refuse) throw new Error("Simulated backend refusal");
      if (path.startsWith("/api/merchant/commerce/tasks/"))
        return {
          profileId: "rental",
          channel: "storefront",
          tasks: [
            {
              id: "orders.manage_obligations",
              module: "orders",
              pattern: "EntitlementList",
              actions: [
                { id: "grant", operation: "commerce.entitlements.grant" },
                { id: "pool", operation: "commerce.capacity.pool.save" },
                { id: "find", operation: "catalog.search" },
              ],
            },
          ],
        };
      if (path.startsWith("/api/merchant/commerce/tools/discover"))
        return {
          tools: [{ name: "commerce.reconcile", description: "Reconcile" }],
        };
      if (path === "/api/merchant/commerce/design/plan")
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
          ],
          audits: [{ passed: true, openDecisions: [] }],
        };
      if (path === "/api/merchant/commerce/models/compile")
        return { rootId: "own-model", digest: "customdigest1234" };
      return {};
    });
    render(
      <LocaleProvider>
        <ModularCommerceManager
          request={request as never}
          headers={{ Authorization: "Bearer tok", "x-tenant": "demo" }}
          focusedModelId="rental"
          onOpenRecords={onOpenRecords}
        />
      </LocaleProvider>,
    );
    const press = (name: RegExp) =>
      fireEvent.click(screen.getByRole("button", { name }));

    press(/Generate TaskSpec plan|TaskSpec-Plan erzeugen/i);
    expect(
      await screen.findByText(/orders\.manage_obligations/),
    ).toBeInTheDocument();
    expect(request).toHaveBeenCalledWith(
      "/api/merchant/commerce/tasks/rental/storefront",
    );
    // A task leads to the records its operations work with; there is nothing to run without a record.
    const steps = screen
      .getAllByRole("button", { name: /^(Open the list|Liste öffnen): / })
      .map((step) => {
        fireEvent.click(step);
        return onOpenRecords.mock.lastCall;
      });
    expect(steps).toEqual([["entitlements"], ["pools"]]);
    expect(
      request.mock.calls.some(([path]) => String(path).includes("mcp")),
    ).toBe(false);

    press(/Discover permitted tools|Zulässige Werkzeuge finden/i);
    expect(await screen.findByText("commerce.reconcile")).toBeInTheDocument();

    fireEvent.change(screen.getByLabelText(/Brand|Marke/i), {
      target: { value: " Own brand " },
    });
    press(/Generate 3 brand directions|3 Design-Richtungen erzeugen/i);
    expect(await screen.findByText("Editorial Commerce")).toBeInTheDocument();
    expect(request).toHaveBeenCalledWith("/api/merchant/commerce/design/plan", {
      profileId: "rental",
      brandName: "Own brand",
    });

    const json = screen.getByLabelText(/JSON/i);
    fireEvent.change(json, { target: { value: "{" } });
    press(/Compile & persist custom JSON|Eigenes JSON kompilieren/i);
    expect(await screen.findByRole("alert")).toBeInTheDocument();
    fireEvent.change(json, { target: { value: '{"rootId":"own-model"}' } });
    press(/Compile & persist custom JSON|Eigenes JSON kompilieren/i);
    expect(await screen.findByText(/own-model · /)).toBeInTheDocument();
    expect(request).toHaveBeenCalledWith(
      "/api/merchant/commerce/models/compile",
      { rootId: "own-model" },
    );

    refuse = true;
    press(/Verify release gate|Release/i);
    expect(
      (await screen.findAllByText("Simulated backend refusal")).length,
    ).toBeGreaterThan(0);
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
      title: "On loan",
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
    // The product of a booked time carries the name of the pool; the reservation is what the line is about.
    expect(nonCatalogBuilt.items[0]?.referencedId).toBe("bike-pool");
    expect(nonCatalogBuilt.items[0]?.offer.subject).toEqual({
      tenant: "demo",
      source: "inventory",
      resourceType: "window",
      id: "alloc:alloc-9",
      version: "1",
    });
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
    expect(parseCustomTimeWindow("", "2026-12-22T12:00", "en-GB")).toBeNull();
    expect(
      parseCustomTimeWindow("2026-12-22T14:00", "2026-12-22T12:00", "en-GB"),
    ).toBeNull();
    const slot = parseCustomTimeWindow(
      "2026-12-22T10:00Z",
      "2026-12-22T14:00Z",
      "en-GB",
    );
    expect(slot).not.toBeNull();
    const rentalBuilt = buildOfferCartItems(
      {
        id: "rental",
        title: "On loan",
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

it("puts the found product into the cart when the offer names it by number", () => {
  const model = {
    id: "weekend",
    title: "Weekend",
    source: "custom",
    parameters: {
      composedOf: {},
      priceProducts: { mixer: "RW-MIX-DAY" },
    },
    offerPlan: {
      profileId: "weekend",
      profileVersion: "1.0.0",
      authority: "declared_model" as const,
      requiresCatalogProduct: false,
      lines: [
        {
          lineId: "mixer",
          resourceType: "service_milestone" as const,
          charge: "once" as const,
          commitment: "provide_service" as const,
        },
      ],
    },
  };
  const products = [
    { id: "p-1", product_number: "RW-MIX-DAY", name: "Mixer", price: 48 },
  ];
  const built = buildOfferCartItems(
    model as never,
    "demo",
    (line) => resolveLineProduct(model as never, line, products, "")?.id,
    undefined,
    "",
    null,
  );
  expect(built.items.map((item) => item.referencedId)).toEqual(["p-1"]);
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
    within(screen.getByRole("group", { name: "Capacity pool" })).getByLabelText(
      "fleet-a · Keep the booked time",
    ),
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

/** A shop that calculates in `baseCurrency` and offers one model with a metered line. */
const meteredShop = (baseCurrency: string) =>
  vi.fn(async (path: string, body?: { previewOnly?: boolean }) => {
    if (path === "/store-api/currencies") return { baseCurrency };
    if (path === "/store-api/commerce/models")
      return {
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
      };
    return body?.previewOnly
      ? { reviewedDigest: "reviewed", surfaces: [] }
      : { rootId: "messdienst", digest: "published" };
  });
/** Chooses the metered model and waits until its tariff can be typed. */
async function chooseMetered() {
  fireEvent.click(
    await screen.findByRole("checkbox", {
      name: /Enter and bill the usage · Do the work$/,
    }),
  );
  // Only the line that charges for usage takes a tariff.
  const tariff = screen.getByRole("group", { name: /^Usage tariff/ });
  expect(tariff).toHaveAccessibleName(
    "Usage tariff · Metered usage billing · Enter and bill the usage",
  );
  await waitFor(() => expect(tariff).toBeEnabled());
  return within(tariff);
}

it("publishes the tariff of a usage line and names no price when a period is billed", async () => {
  const request = meteredShop("EUR");
  render(
    <LocaleProvider>
      <ModularCommerceManager request={request as never} />
    </LocaleProvider>,
  );
  const fields = await chooseMetered();
  for (const [label, value] of [
    ["Metered unit", "reading"],
    ["Base fee per period (EUR)", "29"],
    ["Included units", "1000"],
    ["Price per further unit (EUR)", "0,02"],
  ] as const)
    fireEvent.change(fields.getByLabelText(label), { target: { value } });
  fireEvent.change(fields.getByLabelText("Billing period"), {
    target: { value: "month" },
  });
  fireEvent.change(screen.getByLabelText(/Model ID|Modell-ID/i), {
    target: { value: "messdienst" },
  });
  const review = screen.getByRole("button", { name: "Generate and review" });
  // An amount the currency cannot state exactly is refused, never rounded.
  const price = fields.getByLabelText("Price per further unit (EUR)");
  fireEvent.change(price, { target: { value: "0.025" } });
  expect(price).toBeInvalid();
  expect(price).toHaveAccessibleDescription(
    "Enter an exact amount in EUR, for example 12.50.",
  );
  expect(review).toBeDisabled();
  fireEvent.change(price, { target: { value: "0,02" } });
  fireEvent.click(review);
  await waitFor(() =>
    expect(request).toHaveBeenCalledWith(
      "/api/merchant/commerce/models/compile",
      expect.objectContaining({
        composeProfiles: [
          expect.objectContaining({
            tariffs: {
              "usage-meter": {
                currency: "EUR",
                unit: "reading",
                baseMinor: 2900,
                includedUnits: 1000,
                minorPerUnit: 2,
                capMinor: undefined,
              },
            },
            billingPeriods: { "usage-meter": "month" },
          }),
        ],
      }),
    ),
  );
});

it("starts the next composition without the tariff and billing period of the published one", async () => {
  const request = meteredShop("JPY");
  render(
    <LocaleProvider>
      <ModularCommerceManager request={request as never} />
    </LocaleProvider>,
  );
  let fields = await chooseMetered();
  // A currency without decimals takes the amount as it is typed.
  fireEvent.change(fields.getByLabelText("Metered unit"), {
    target: { value: "reading" },
  });
  fireEvent.change(fields.getByLabelText("Price per further unit (JPY)"), {
    target: { value: "120" },
  });
  fireEvent.change(fields.getByLabelText("Billing period"), {
    target: { value: "year" },
  });
  fireEvent.change(screen.getByLabelText("Model ID"), {
    target: { value: "messdienst" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Generate and review" }));
  fireEvent.click(
    await screen.findByRole("button", { name: "Publish combined offer" }),
  );
  await waitFor(() =>
    expect(screen.queryByRole("group", { name: /^Usage tariff/ })).toBeNull(),
  );
  expect(
    request.mock.calls
      .map(([, body]) => body as Record<string, any> | undefined)
      .find((body) => body?.reviewedDigest),
  ).toMatchObject({
    composeProfiles: [
      {
        tariffs: { "usage-meter": { currency: "JPY", minorPerUnit: 120 } },
        billingPeriods: { "usage-meter": "year" },
      },
    ],
  });
  fields = await chooseMetered();
  expect(fields.getByLabelText("Metered unit")).toHaveValue("");
  expect(fields.getByLabelText("Price per further unit (JPY)")).toHaveValue("");
  expect(fields.getByLabelText("Billing period")).toHaveValue("");
});

it("tells a design direction that did not pass its check from one that is ready", async () => {
  const direction = (id: string, label: string) => ({
    id,
    label,
    rhythm: "even",
    tokens: { displayFont: "Inter", contrastRatioBody: 4 },
  });
  const request = vi.fn(async (path: string) =>
    path === "/api/merchant/commerce/design/plan"
      ? {
          directions: [direction("a", "Calm"), direction("b", "Loud")],
          audits: [
            { passed: true, findings: [] },
            { passed: false, findings: ["body contrast is below 4.5"] },
          ],
        }
      : {},
  );
  render(
    <LocaleProvider>
      <ModularCommerceManager request={request as never} />
    </LocaleProvider>,
  );
  fireEvent.change(screen.getByLabelText("Brand name"), {
    target: { value: "Own brand" },
  });
  fireEvent.click(
    screen.getByRole("button", { name: "Generate 3 brand directions" }),
  );
  const rows = within(
    await screen.findByRole("region", { name: "Design & WCAG audit" }),
  ).getAllByRole("listitem");
  expect(rows[0]).toHaveTextContent(/Calm.*Ready$/);
  expect(rows[1]).toHaveTextContent(
    /Loud.*Check not passedbody contrast is below 4\.5$/,
  );
});

it("states which part of a composition starts after another and drops it with the part", async () => {
  const model = (id: string, commitment: string) => ({
    id,
    version: "1.0.0",
    title: id,
    offerPlan: {
      authority: "declared_model",
      lines: [{ lineId: "line", commitment, charge: "once" }],
    },
  });
  const request = vi.fn(async (path: string, body?: any) => {
    if (path === "/store-api/commerce/models")
      return {
        models: [model("goods", "deliver"), model("course", "grant_access")],
      };
    if (!path.endsWith("/relations/validate"))
      return { reviewedDigest: "reviewed", surfaces: [] };
    const [{ from, to }] = body.graph.relations;
    const carriedOut = from === "goods";
    const reason = { index: 0, code: "circle", from, to, reason: "circle" };
    return {
      relations: [{ carriedOut }],
      reasons: carriedOut ? [] : [reason],
    };
  });
  render(
    <LocaleProvider>
      <ModularCommerceManager request={request as never} />
    </LocaleProvider>,
  );
  const goods = await screen.findByRole("checkbox", { name: /Deliver/ });
  fireEvent.click(goods);
  // One part alone belongs to nothing.
  expect(screen.queryByRole("button", { name: "Add a relation" })).toBeNull();
  fireEvent.click(screen.getByRole("checkbox", { name: /Give access/ }));
  fireEvent.click(screen.getByRole("button", { name: "Add a relation" }));
  expect(
    screen.getByRole("group", {
      name: "course starts after goods is fulfilled",
    }),
  ).toBeInTheDocument();
  // What the shop said about an earlier statement never stands beside the present one.
  const first = screen.getByLabelText("First part");
  expect(await screen.findByText("Carried out by this shop")).toBeVisible();
  fireEvent.change(first, { target: { value: "course" } });
  expect(screen.queryByText("Carried out by this shop")).toBeNull();
  expect(screen.getByText("Being checked …")).toBeVisible();
  expect(await screen.findByText("Not possible")).toBeVisible();
  fireEvent.change(first, { target: { value: "goods" } });
  expect(screen.queryByText("Not possible")).toBeNull();
  expect(await screen.findByText("Carried out by this shop")).toBeVisible();
  fireEvent.change(screen.getByLabelText(/Model ID/i), {
    target: { value: "bundle" },
  });
  const review = () =>
    fireEvent.click(
      screen.getByRole("button", { name: /Generate and review/ }),
    );
  const sent = (relations: unknown) =>
    waitFor(() =>
      expect(request).toHaveBeenCalledWith(
        "/api/merchant/commerce/models/compile",
        expect.objectContaining({ relations }),
      ),
    );
  review();
  await sent([{ kind: "depends_on", from: "goods", to: "course" }]);
  fireEvent.click(goods);
  review();
  await sent([]);
});

describe("how the parts of a model belong together", () => {
  const PARTS = [
    { id: "rental", label: "Digger" },
    { id: "access", label: "Manual" },
    { id: "check", label: "Inspection" },
  ];
  type Answer = {
    relations?: object[];
    reasons?: object[];
    implied?: object[];
  };
  /** The editor with the relations it holds and what the shop last said about them. */
  function Editor({ answer, start }: { answer?: Answer; start: object[] }) {
    const [relations, setRelations] = useState(start as never[]);
    return (
      <LocaleProvider>
        <output>{JSON.stringify(relations)}</output>
        <ModelRelations
          parts={PARTS}
          relations={relations}
          resources={["digger-pool"]}
          judgement={answer as never}
          disabled={false}
          request={vi.fn(async () => ({ companies: [] })) as never}
          onChange={setRelations as never}
        />
      </LocaleProvider>
    );
  }
  const states = () =>
    JSON.parse(document.querySelector("output")!.textContent!);
  const choose = (label: string, value: string) =>
    fireEvent.change(screen.getByLabelText(label), { target: { value } });
  const pair = { from: "rental", to: "access" };
  afterEach(() => localStorage.setItem("rac-locale", "en-GB"));

  it("states each kind with its own fields and nothing else", () => {
    render(<Editor start={[]} />);
    fireEvent.click(screen.getByRole("button", { name: "Add a relation" }));
    expect(states()).toEqual([{ kind: "depends_on", ...pair }]);
    choose("Relation", "temporal_coupling");
    expect(states()).toEqual([
      {
        kind: "temporal_coupling",
        ...pair,
        temporalAnchor: "after_start",
        offsetSecs: 0,
      },
    ]);
    choose("Time between", "3");
    choose("Unit of time", "days");
    expect(states()[0].offsetSecs).toBe(3 * 86_400);
    expect(
      screen.getByRole("group", {
        name: "Manual starts 3 days after Digger starts",
      }),
    ).toBeInTheDocument();
    choose("Moment", "before_end");
    expect(states()[0].temporalAnchor).toBe("before_end");
    choose("Relation", "shared_resource");
    expect(states()).toEqual([
      { kind: "shared_resource", ...pair, resourceKey: "digger-pool" },
    ]);
    choose("Relation", "conditional");
    choose("Condition", "damaged");
    choose("Second part", "check");
    expect(states()).toEqual([
      {
        kind: "conditional",
        from: "rental",
        to: "check",
        condition: "damaged",
      },
    ]);
    // Naming the other part changes places; a part never relates to itself.
    choose("First part", "check");
    expect(states()[0]).toMatchObject({ from: "check", to: "rental" });
    choose("Relation", "compensates_with");
    choose("What happens then", "cascade");
    expect(states()).toEqual([
      {
        kind: "compensates_with",
        from: "check",
        to: "rental",
        compensationPolicy: "cascade",
      },
    ]);
  });

  it("keeps the shares on one statement of the group and moves them when it goes", () => {
    const paid = { kind: "shared_settlement", settlementGroup: "order" };
    render(
      <Editor
        start={[
          { ...paid, ...pair },
          { ...paid, from: "rental", to: "check" },
        ]}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Add another share" }));
    choose("Partner", "service-partner");
    choose("Share in percent", "12,5");
    const share = {
      partyId: "service-partner",
      role: "service",
      shareBps: 1250,
    };
    expect(states().map((one: any) => one.shares)).toEqual([
      [share],
      undefined,
    ]);
    expect(screen.getAllByRole("group")[1]).toHaveAccessibleName(
      "Digger and Manual are paid as one amount. service-partner receives 12.5% of what was really paid",
    );
    choose("Share in percent", "much");
    expect(states()[0].shares[0].shareBps).toBe(0);
    choose("Share in percent", "15");
    fireEvent.click(screen.getAllByRole("button", { name: /^Remove: / })[0]!);
    expect(states()).toEqual([
      {
        ...paid,
        from: "rental",
        to: "check",
        shares: [{ ...share, shareBps: 1500 }],
      },
    ]);
  });

  it("puts the reason of the shop beside the relation it is about, in the language of the reader", () => {
    const answer = {
      relations: [{ carriedOut: true }, { carriedOut: false }],
      reasons: [
        {
          index: 1,
          code: "needs_cascade",
          from: "rental",
          to: "check",
          reason: "'check' is delivered once",
        },
        {
          code: "choice_inside",
          from: "check",
          to: "check",
          reason: "'check' leaves its buyer a choice",
        },
        {
          code: "not_booked",
          from: "rental",
          to: "check:digital-access",
          reason: "'check:digital-access' books no time of 'digger-pool'",
        },
      ],
    };
    localStorage.setItem("rac-locale", "de-DE");
    render(
      <Editor
        answer={answer}
        start={[
          { kind: "depends_on", ...pair },
          {
            kind: "compensates_with",
            from: "rental",
            to: "check",
            compensationPolicy: "terminate",
          },
        ]}
      />,
    );
    const [fine, wrong] = [
      screen.getByRole("group", {
        name: "Manual beginnt, wenn Digger erfüllt ist",
      }),
      screen.getByRole("group", { name: "Inspection endet mit Digger" }),
    ];
    expect(fine).toHaveTextContent("Wird in diesem Shop ausgeführt");
    expect(fine).not.toHaveTextContent("Nicht möglich");
    expect(wrong).toHaveTextContent(
      "Nicht möglichInspection wird einmal geleistet; lege fest, dass der Preis zurückgeht",
    );
    // What concerns no single relation stands below all of them.
    const below = screen.getByText(/lässt den Käufern eine Wahl/);
    expect(below).toHaveTextContent(
      "seine Teile. Digger und Inspection · Digitale Leistung & Rechte sind eine Buchung: ein Pool",
    );
  });

  it("words every kind, field value and refusal in four languages", () => {
    const kinds = [
      "depends_on",
      "parallel",
      "alternative",
      "conditional",
      "shared_resource",
      "shared_settlement",
      "compensates_with",
      "temporal_coupling",
    ];
    const codes =
      "circle ends_before_start cannot_keep chain_open parallel_waits choice_only choice_incomplete later_priced later_kind later_only unknown_condition no_such_fact not_booked one_loan one_window second_group outside_group split_twice invalid_shares needs_cascade no_start no_agreed_end offset_access_only offset_negative offset_too_long second_moment second_policy renews renews_kind renews_alone same_product choice_inside missing_field unknown_part".split(
        " ",
      );
    const seen = new Map<string, Set<string>>();
    function Words() {
      const { kindName, conditionName, choiceName, refusal } =
        useRelationText();
      const say = (code: string) =>
        refusal(
          { code, from: "rental", to: "access", reason: "ENGLISH" },
          (part) => part,
          "pool",
        );
      const all = {
        ...Object.fromEntries(
          kinds.map((kind) => [kind, kindName(kind as never)]),
        ),
        ...Object.fromEntries(
          ["started", "returned", "damaged", "fulfilled"].map((one) => [
            one,
            conditionName(one),
          ]),
        ),
        ...Object.fromEntries(
          [
            "terminate",
            "cascade",
            "keep",
            "after_start",
            "after_completion",
            "before_end",
          ].map((one) => [one, choiceName(one)]),
        ),
        ...Object.fromEntries(codes.map((code) => [`code ${code}`, say(code)])),
        "a booking inside": refusal(
          { code: "one_window", from: "rental", to: "access", reason: "" },
          (part) => part,
        ),
      };
      for (const [key, text] of Object.entries(all)) {
        expect(text, key).not.toMatch(/[{}_]|ENGLISH/);
        seen.set(key, (seen.get(key) ?? new Set()).add(text));
      }
      expect(say("a_code_of_a_later_release")).toBe("ENGLISH");
      return null;
    }
    for (const locale of ["en-GB", "de-DE", "fr-FR", "es-ES"]) {
      localStorage.setItem("rac-locale", locale);
      const shown = render(
        <LocaleProvider>
          <Words />
        </LocaleProvider>,
      );
      shown.unmount();
    }
    for (const [key, texts] of seen)
      expect([key, texts.size]).toEqual([key, 4]);
  });
});

describe("the relations of a published model", () => {
  const show = (request: unknown, relations: object[]) =>
    render(
      <LocaleProvider>
        <RelationStates
          request={request as never}
          relations={relations as never}
          label={(part) => part.toUpperCase()}
        />
      </LocaleProvider>,
    );
  const rows = () =>
    screen.getAllByRole("listitem").map((row) => row.textContent);
  const stated = [
    { kind: "depends_on", from: "a", to: "b" },
    { kind: "conditional", from: "a", to: "c", condition: "damaged" },
  ];

  it("shows the answer of the shop, whatever it is", async () => {
    show(
      vi.fn(async (_path: string, body: any) => ({
        relations: body.graph.relations.map((one: any) => ({
          carriedOut: one.kind === "depends_on" ? true : null,
        })),
        implied: [
          { part: "b", from: "a", effect: "withdrawn" },
          { part: "b", from: "a", effect: "an effect of a later release" },
        ],
      })),
      stated,
    );
    await waitFor(() =>
      expect(rows()).toEqual([
        "B starts after A is fulfilledCarried out by this shop",
        "C is added when A is damagedUnknown until the part is sold here",
        "B is withdrawn as well if A is withdrawn before it starts.",
      ]),
    );
  });

  it("names the reasons of a refusal, and says so when the shop gave no judgement", async () => {
    const refused = show(
      vi.fn(async () => {
        throw Object.assign(new Error("Check your entries"), {
          status: 400,
          reasons: [
            { index: 0, code: "circle", from: "a", to: "b", reason: "circle" },
            { code: "choice_inside", from: "c", to: "c", reason: "a choice" },
          ],
        });
      }),
      stated,
    );
    expect(
      await screen.findByText("B would wait for A, which cannot come first"),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/^C leaves the buyer a choice/),
    ).toBeInTheDocument();
    refused.unmount();
    show(
      vi.fn(async () => {
        throw Object.assign(new Error("Try again"), {
          status: 503,
          diagnostic: "busy",
        });
      }),
      stated,
    );
    expect(
      await screen.findByText("The relations could not be checked: busy"),
    ).toBeInTheDocument();
  });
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
    "€29.00 per bill, 1,000 readings included. After that, €0.02 per reading.",
  );
  expect(text("de-DE", { capMinor: 9900, taxBasis: "net" })).toBe(
    "29,00 € je Abrechnung, 1.000 Messwerte inklusive. Danach 0,02 € je Messwert. Höchstens 99,00 € je Abrechnung. Dazu kommt die Steuer.",
  );
  expect(text("en-GB", { currency: "JPY" })).toContain("JP¥2,900 per bill");
});
