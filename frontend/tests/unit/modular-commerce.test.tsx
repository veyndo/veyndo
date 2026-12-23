/** Modular commerce storefront parts, embeddable custom elements, deterministic CommerceFlow and Veyndo Admin UI. */
import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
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
import { tariffText } from "../../src/shared/commerce/OfferPanels";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import ModularCommerceManager from "../../../components/orders/ui/admin/modular/ModularCommerceManager";
import RelationStates from "../../../components/orders/ui/admin/modular/RelationStates";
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
    expect(screen.getByText("Deine Schritte")).toBeTruthy();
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
    within(screen.getByRole("group", { name: "Capacity pool" })).getByLabelText(
      "fleet-a · Reserve and provide the slot",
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
      name: /Measure and bill the usage · Perform the service$/,
    }),
  );
  // Only the line that charges for usage takes a tariff.
  const tariff = screen.getByRole("group", { name: /^Usage tariff/ });
  expect(tariff).toHaveAccessibleName(
    "Usage tariff · Metered usage billing · Measure and bill the usage",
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
  const request = vi.fn(async (path: string) =>
    path === "/store-api/commerce/models"
      ? {
          models: [model("goods", "deliver"), model("course", "grant_access")],
        }
      : { reviewedDigest: "reviewed", surfaces: [] },
  );
  render(
    <LocaleProvider>
      <ModularCommerceManager request={request as never} />
    </LocaleProvider>,
  );
  const goods = await screen.findByRole("checkbox", { name: /Deliver/ });
  fireEvent.click(goods);
  expect(screen.queryByRole("group", { name: /starts after/ })).toBeNull();
  fireEvent.click(screen.getByRole("checkbox", { name: /Grant access/ }));
  const course = within(
    screen.getByRole("group", { name: "course starts after" }),
  );
  fireEvent.click(course.getByLabelText("goods"));
  // The other direction would be a circle.
  const other = within(
    screen.getByRole("group", { name: "goods starts after" }),
  ).getByLabelText<HTMLInputElement>("course");
  expect(other.disabled).toBe(true);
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

describe("what this shop does with each relation", () => {
  const KINDS = [
    "depends_on",
    "parallel",
    "alternative",
    "conditional",
    "shared_resource",
    "shared_settlement",
    "compensates_with",
    "temporal_coupling",
  ];
  /** A shop that carries out only these kinds and refuses `wrong` relations in its own words. */
  const shop = (carried: string[], wrong?: string) =>
    vi.fn(async (_path: string, body: any) => {
      const { relations } = body.graph;
      if (wrong && relations.length)
        throw Object.assign(new Error("Check your entries"), {
          status: 400,
          diagnostic: wrong,
        });
      const judged = (kind: string) => ({
        kind,
        carriedOut: carried.includes(kind),
      });
      return {
        relations: relations.map((r: any) => ({ ...r, ...judged(r.kind) })),
        kinds: KINDS.map(judged),
      };
    });
  const show = (request: unknown, relations: object[], locale = "en-GB") => {
    localStorage.setItem("rac-locale", locale);
    return render(
      <LocaleProvider>
        <RelationStates
          request={request as never}
          relations={relations as never}
          label={(part) => part.toUpperCase()}
        />
      </LocaleProvider>,
    );
  };
  const rows = () =>
    screen.getAllByRole("listitem", { hidden: true }).map((row) => {
      const [words, state] = row.children;
      return [words.textContent, state.getAttribute("data-tone")];
    });
  afterEach(() => localStorage.setItem("rac-locale", "en-GB"));

  it("shows the answer of the server, whatever it is", async () => {
    const stated = [
      { kind: "depends_on", from: "a", to: "b" },
      { kind: "conditional", from: "a", to: "c" },
    ];
    const first = show(shop(["depends_on"]), stated);
    await waitFor(() => expect(rows()).toHaveLength(10));
    expect(rows().slice(0, 3)).toEqual([
      ["B starts after A", "positive"],
      ["C joins A only under a condition", "warning"],
      ["B starts after A", "positive"],
    ]);
    expect(rows().filter(([, tone]) => tone === "positive")).toHaveLength(2);
    first.unmount();
    // A later release that carries out more says so itself.
    show(shop(KINDS), stated);
    await waitFor(() => expect(rows()).toHaveLength(10));
    expect(rows().every(([, tone]) => tone === "positive")).toBe(true);
  });

  it("names the reason a model cannot be published with the chosen relations", async () => {
    const circle = "ordering cycle detected among a, b, c";
    show(shop(KINDS, circle), [{ kind: "depends_on", from: "a", to: "b" }]);
    expect(await screen.findByText(circle)).toBeInTheDocument();
    expect(
      screen.getByText("A model cannot be published with these relations"),
    ).toBeInTheDocument();
  });

  it("words every kind in four languages", async () => {
    const seen = new Set<string>();
    for (const locale of ["en-GB", "de-DE", "fr-FR", "es-ES"]) {
      const shown = show(shop([]), [], locale);
      await waitFor(() => expect(rows()).toHaveLength(KINDS.length));
      for (const [words] of rows()) {
        expect(words).not.toMatch(/[{}_]/);
        seen.add(words!);
      }
      shown.unmount();
    }
    expect(seen.size).toBe(4 * KINDS.length);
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
    "€29.00 per period with 1000 reading included, then €0.02 per reading",
  );
  expect(text("de-DE", { capMinor: 9900, taxBasis: "net" })).toBe(
    "29,00 € je Zeitraum inklusive 1000 reading, danach 0,02 € je reading, höchstens 99,00 € je Zeitraum, zuzüglich Steuer",
  );
  expect(text("en-GB", { currency: "JPY" })).toContain("JP¥2,900 per period");
});
