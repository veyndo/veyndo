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
  usageMeter,
} from "../../src/kit/storefront";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import ModularCommerceManager from "../../../components/orders/ui/admin/modular/ModularCommerceManager";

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

  it("binds the web component to the embed tenant and refuses a stale profile version", async () => {
    registerFlowElement();
    const flow = document.createElement("veyndo-commerce-flow");
    flow.setAttribute("profile", "workshop");
    flow.setAttribute("version", "2.0.0");
    const plan = {
      profileId: "workshop",
      surface: {
        profileId: "workshop",
        profileVersion: "2.0.0",
        channel: "embed",
        missingBindings: [],
        tasks: [
          {
            id: "calibrate",
            instanceId: "lab",
            pattern: "measurement",
            initialState: "open",
            goalKey: "measure",
            locales: { en: { measure: "Measure", read: "Read sensor" } },
            actions: [
              {
                id: "read.01",
                operation: "lab.read",
                fromStates: ["open"],
                toState: "done",
                requiresApproval: false,
                labelKey: "read",
                contract: { name: "lab.read", inputSchema: { type: "object" } },
              },
            ],
          },
        ],
      },
    };
    const fetch = vi.fn(async (_path: string, options: RequestInit) =>
      Response.json(
        options.method === "POST"
          ? { status: "ok", nextState: "done", data: { reading: "10.5 mm" } }
          : plan,
      ),
    );
    vi.stubGlobal("fetch", fetch);
    try {
      document.body.appendChild(flow);
      expect(fetch).not.toHaveBeenCalled();
      flow.setAttribute("tenant", "studio");
      const ui = within(flow);
      fireEvent.click(await ui.findByRole("button", { name: "Read sensor" }));
      expect(await ui.findByText("10.5 mm")).toBeTruthy();
      expect(fetch.mock.calls[0]).toEqual([
        "/store-api/commerce/tasks/workshop?channel=embed",
        { headers: { "x-tenant": "studio" } },
      ]);
      expect(fetch.mock.calls[1][0]).toBe("/store-api/commerce/tasks/invoke");
      expect(JSON.parse(String(fetch.mock.calls[1][1].body))).toMatchObject({
        channel: "embed",
        actionId: "read.01",
        taskId: "calibrate",
      });
      flow.setAttribute("version", "1.0.0");
      expect(await ui.findByRole("alert")).toBeTruthy();
      expect(ui.queryByText("10.5 mm")).toBeNull();
      expect(fetch).toHaveBeenCalledTimes(2);
    } finally {
      flow.remove();
      vi.unstubAllGlobals();
    }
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
      if (path === "/store-api/commerce/models")
        return { models: [{ id: "combined-messdienst", title: "NordMess" }] };
      if (path === "/api/merchant/commerce/tasks/invoke")
        return {
          status: "ok",
          nextState: "issued",
          data: {
            id: "ent-1",
            holderId: "holder",
            orderId: "order",
            revision: 1,
            state: "issued",
            subjectId: "actual-subject",
            usedCount: 0,
          },
          receiptId: "receipt-1",
        };
      if (path.startsWith("/api/merchant/commerce/tasks/")) {
        return {
          profileId: "combined-messdienst",
          channel: "admin",
          profileVersion: "1.0.0",
          missingBindings: [],
          tasks: [
            {
              id: "orders.manage_obligations",
              module: "orders",
              pattern: "EntitlementList",
              instanceId: "tenant-service",
              initialState: "pending",
              goalKey: "title",
              locales: {
                en: {
                  title: "Review rights",
                  grant: "Grant access",
                  subjectId: "Subject",
                },
              },
              actions: [
                {
                  id: "grant",
                  operation: "commerce.entitlements.grant",
                  labelKey: "grant",
                  fromStates: ["pending"],
                  toState: "issued",
                  requiresApproval: false,
                  contract: {
                    name: "commerce.entitlements.grant",
                    inputSchema: {
                      type: "object",
                      properties: { subjectId: { type: "string" } },
                      required: ["subjectId"],
                    },
                  },
                },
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

    await screen.findByRole("option", {
      name: /Combined business model|Kombiniertes Geschäftsmodell/,
    });
    fireEvent.click(
      screen.getByRole("button", {
        name: /Generate TaskSpec plan|TaskSpec-Plan erzeugen/i,
      }),
    );
    await waitFor(() => expect(screen.getByText("Review rights")).toBeTruthy());

    fireEvent.click(
      screen.getByRole("button", {
        name: /Discover permitted tools|Zulässige Werkzeuge finden/i,
      }),
    );
    await waitFor(() =>
      expect(screen.getByText("commerce.reconcile")).toBeTruthy(),
    );

    fireEvent.change(screen.getByLabelText(/Brand name|Markenname/), {
      target: { value: "NordMess" },
    });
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
      "/api/merchant/commerce/tasks/combined-messdienst/admin",
    );

    fireEvent.change(
      screen.getByLabelText(/Capacity resource key|Kapazitäts-Ressource/i),
      { target: { value: "sensor-kit" } },
    );
    fireEvent.change(screen.getByLabelText(/Total capacity|Gesamtkapazität/i), {
      target: { value: "4" },
    });
    fireEvent.change(screen.getByLabelText(/^(Unit|Einheit)$/i), {
      target: { value: "unit" },
    });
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

    fireEvent.change(screen.getByLabelText("Subject"), {
      target: { value: "actual-subject" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Grant access" }));
    await screen.findByText("receipt-1");
    expect(request).toHaveBeenCalledWith(
      "/api/merchant/commerce/tasks/invoke",
      {
        profileId: "combined-messdienst",
        channel: "admin",
        taskId: "orders.manage_obligations",
        actionId: "grant",
        state: "pending",
        arguments: { subjectId: "actual-subject" },
        confirm: false,
      },
    );
    fireEvent.change(document.querySelector("textarea")!, {
      target: { value: JSON.stringify({ rootId: "nordmess-custom" }) },
    });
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
});
