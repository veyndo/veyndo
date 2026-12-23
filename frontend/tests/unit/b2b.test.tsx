/** Native UI controls preserve language inheritance, explicit destructive confirmation and current grants. */
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { it, expect, vi } from "vitest";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import CompanyLists from "../../../components/customers/ui/storefront/account/CompanyLists";
import CompanyPurchasing from "../../../components/customers/ui/storefront/account/CompanyPurchasing";
import UnitCatalog from "../../../components/b2b/ui/admin/b2b/UnitCatalog";
import UnitMethods from "../../../components/b2b/ui/admin/b2b/UnitMethods";
import Members from "../../../components/b2b/ui/admin/b2b/Members";
vi.mock("../../src/shared/apps/AppSurfaces", () => ({
  AppSurfaceSlot: () => null,
}));
vi.mock("../../src/shared/api/shop-api", async (original) => ({
  ...(await original<object>()),
  shopApi: (...args: unknown[]) => api(...args),
}));
const api = vi.fn(),
  run = async (fn: () => Promise<void>) => fn(),
  wrapper = LocaleProvider;
const unit: any = {
  name: { "de-DE": "Einkauf" },
  active: true,
  currency: "EUR",
  allowedShipping: ["pickup"],
  allowedPayments: [],
  budgetMinor: null,
  budgetPeriod: "month",
  costCenter: "IT",
  approvalAboveMinor: null,
  restrictedCatalog: false,
  requirePurchaseOrder: false,
};
const cart: any = {
  id: "cart",
  token: "synthetic",
  revision: 3,
  status: "open",
  b2b: {
    unitId: "it",
    purchaseOrder: "PO-REOPEN-7",
    approvalRequired: false,
    budgetAvailable: true,
  },
  lineItems: [{ id: "lamp", label: "Lampe", quantity: 2 }],
  price: { totalPrice: 10, currency: "EUR" },
};
it("keeps one field, a German main name and a fifth-language translation", async () => {
  const command = vi.fn(async () => ({})),
    user = userEvent.setup();
  render(
    <CompanyLists
      lists={[]}
      cart={cart}
      unit="it"
      customerId="buyer"
      busy={false}
      run={run}
      command={command as any}
      reload={async () => {}}
      onCart={() => {}}
      mainLocale="de-DE"
      locales={["en-GB", "de-DE", "es-ES", "fr-FR", "it-IT"]}
    />,
    { wrapper },
  );
  const picker = screen.getByRole("combobox");
  await user.selectOptions(picker, "de-DE");
  await user.type(screen.getByLabelText("Name your order list"), "Lampen");
  await user.selectOptions(picker, "it-IT");
  expect(screen.getAllByRole("textbox")).toHaveLength(1);
  expect(screen.getByLabelText("Name your order list")).toHaveAttribute(
    "placeholder",
    "Lampen",
  );
  await user.type(screen.getByLabelText("Name your order list"), "Lampade");
  await user.click(
    screen.getByRole("button", { name: "Save current cart as a list" }),
  );
  await waitFor(() =>
    expect(command).toHaveBeenCalledWith(
      "list.save",
      expect.objectContaining({
        revision: 0,
        unitId: "it",
        data: {
          name: { "de-DE": "Lampen", "it-IT": "Lampade" },
          shared: false,
          items: [{ id: "lamp", quantity: 2 }],
        },
      }),
    ),
  );
});
it("keeps the offers of the cart in the saved list", async () => {
  const command = vi.fn(async () => ({})),
    user = userEvent.setup();
  const offer = {
    lineId: "digital-access:digital-unlock",
    offerId: "offer:studio-pass@1.0.0",
    offerVersion: 3,
    name: "Studiopass",
  };
  render(
    <CompanyLists
      lists={[]}
      cart={{
        ...cart,
        lineItems: [{ id: "lamp", label: "Studiopass", quantity: 1, offer }],
      }}
      unit="it"
      customerId="buyer"
      busy={false}
      run={run}
      command={command as any}
      reload={async () => {}}
      onCart={() => {}}
      mainLocale="de-DE"
      locales={["de-DE"]}
    />,
    { wrapper },
  );
  await user.type(screen.getByLabelText("Name your order list"), "Pass");
  await user.click(
    screen.getByRole("button", { name: "Save current cart as a list" }),
  );
  await waitFor(() =>
    expect(command).toHaveBeenCalledWith(
      "list.save",
      expect.objectContaining({
        data: expect.objectContaining({
          items: [
            {
              id: "lamp",
              quantity: 1,
              offer: { lineId: offer.lineId, offerId: offer.offerId },
            },
          ],
        }),
      }),
    ),
  );
});
it("confirms deletion; a peer list cannot be deleted", async () => {
  const command = vi.fn(async () => ({})),
    user = userEvent.setup();
  const lists = [
    {
      id: "mine",
      ownerId: "buyer",
      revision: 7,
      data: { name: { "en-GB": "Mine" }, shared: false, items: [] },
    },
    {
      id: "peer",
      ownerId: "other",
      revision: 2,
      data: { name: { "en-GB": "Peer" }, shared: true, items: [] },
    },
  ];
  render(
    <CompanyLists
      lists={lists}
      unit="it"
      customerId="buyer"
      busy={false}
      run={run}
      command={command as any}
      reload={async () => {}}
      onCart={() => {}}
      mainLocale="en-GB"
      locales={["en-GB"]}
    />,
    { wrapper },
  );
  expect(screen.getAllByRole("button", { name: "Delete list" })).toHaveLength(
    1,
  );
  await user.click(screen.getByRole("button", { name: "Delete list" }));
  expect(command).not.toHaveBeenCalled();
  await user.click(
    within(screen.getByRole("dialog")).getByRole("button", {
      name: "Delete list",
    }),
  );
  await waitFor(() =>
    expect(command).toHaveBeenCalledWith("list.delete", {
      id: "mine",
      unitId: "it",
      revision: 7,
    }),
  );
});
it("uses actual product search and translated native method names", async () => {
  const request = vi.fn(async (_path: string) => ({
      elements: [{ id: "lamp", name: "Studio lamp", productNumber: "SKU-1" }],
    })),
    change = vi.fn(),
    user = userEvent.setup();
  const view = render(
    <UnitCatalog
      request={request}
      ids={[]}
      onChange={change}
      disabled={false}
    />,
    { wrapper },
  );
  await user.type(screen.getByRole("searchbox"), "lamp");
  await user.click(
    await screen.findByRole("button", { name: "Studio lamp · SKU-1" }),
  );
  expect(change).toHaveBeenCalledWith(["lamp"]);
  expect(request.mock.calls.at(-1)?.[0]).toContain("/api/merchant/products?");
  view.unmount();
  render(
    <UnitMethods
      data={unit}
      config={{
        mainLocale: "de-DE",
        shipping: [
          {
            id: "pickup",
            name: "pickup",
            translations: { "de-DE": { name: "Abholung" } },
          },
        ],
        payments: [{ id: "bank", name: "Bank transfer", translations: {} }],
      }}
      onChange={change}
      disabled={false}
    />,
    { wrapper },
  );
  await user.click(screen.getByRole("button", { name: "Abholung" }));
  expect(change).toHaveBeenCalledWith({ allowedShipping: [] });
  await user.click(screen.getByRole("button", { name: "Bank transfer" }));
  expect(change).toHaveBeenCalledWith({ allowedPayments: ["bank"] });
});
it("names every chosen product, whatever the search shows", async () => {
  const stored = Array.from({ length: 150 }, (_, i) => `p-${i}`);
  const asked: string[][] = [];
  const request = vi.fn(async (path: string) => {
    const query = new URLSearchParams(path.split("?")[1]);
    const ids = query.get("ids")?.split(",");
    if (!ids) return { elements: [{ id: "lamp", name: "Studio lamp" }] };
    asked.push(ids);
    return {
      elements: ids
        .filter((id) => id !== "p-149")
        .map((id) => ({ id, name: `Name ${id}`, productNumber: `N-${id}` })),
    };
  });
  function Unit() {
    const [ids, setIds] = useState(stored);
    return (
      <UnitCatalog
        request={request}
        ids={ids}
        onChange={setIds}
        disabled={false}
      />
    );
  }
  const user = userEvent.setup();
  render(<Unit />, { wrapper });
  // One the catalogue does not have is said to be missing instead of passing its ID off as a name.
  await screen.findByRole("button", { name: "Not in the catalog (p-149) ×" });
  expect(
    screen.getByRole("button", { name: "Name p-0 · N-p-0 ×" }),
  ).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: /^p-/ })).toBeNull();
  expect(asked.map((ids) => ids.length)).toEqual([100, 50]);
  // A product chosen from the search keeps the name it was chosen by.
  await user.click(await screen.findByRole("button", { name: "Studio lamp" }));
  expect(
    screen.getByRole("button", { name: "Studio lamp ×" }),
  ).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Name p-0 · N-p-0 ×" }));
  expect(screen.queryByRole("button", { name: /Name p-0 / })).toBeNull();
  expect(asked).toHaveLength(2);
});
it("reads the names again each time the catalogue is opened", async () => {
  let name = "Studio lamp";
  const request = vi.fn(async (path: string) => ({
    elements: path.includes("&ids=") ? [{ id: "lamp", name }] : [],
  }));
  const catalogue = (
    <UnitCatalog
      request={request}
      ids={["lamp"]}
      onChange={() => {}}
      disabled={false}
    />
  );
  const { unmount } = render(catalogue, { wrapper });
  await screen.findByRole("button", { name: "Studio lamp ×" });
  unmount();
  name = "Desk lamp";
  render(catalogue, { wrapper });
  expect(
    await screen.findByRole("button", { name: "Desk lamp ×" }),
  ).toBeInTheDocument();
});
it("says that the names could not be read and reads them again on request", async () => {
  let refused = true;
  const request = vi.fn(async (path: string) => {
    if (!path.includes("&ids=")) return { elements: [] };
    if (refused) throw new Error("no");
    return { elements: [{ id: "lamp", name: "Studio lamp" }] };
  });
  render(
    <UnitCatalog
      request={request}
      ids={["lamp"]}
      onChange={() => {}}
      disabled={false}
    />,
    { wrapper },
  );
  expect(
    await screen.findByText(
      "The names of the chosen products could not be read.",
    ),
  ).toBeInTheDocument();
  refused = false;
  await userEvent.click(screen.getByRole("button", { name: "Try again" }));
  expect(
    await screen.findByRole("button", { name: "Studio lamp ×" }),
  ).toBeInTheDocument();
});
it("restores the actual unit and PO while its parent mutation wrapper is busy", async () => {
  api.mockImplementation(async (path: string) =>
    path.endsWith("/contexts")
      ? {
          mainLocale: "de-DE",
          locales: ["de-DE", "it-IT"],
          elements: [
            {
              id: "other",
              companyId: "firm",
              company: { name: { "de-DE": "Firma" } },
              data: { ...unit, name: { "de-DE": "Vertrieb" } },
              member: { permissions: [] },
            },
            {
              id: "it",
              companyId: "firm",
              company: { name: { "de-DE": "Firma" } },
              data: unit,
              member: { permissions: [] },
            },
          ],
        }
      : { elements: [] },
  );
  const mutation = vi.fn();
  render(
    <CompanyPurchasing
      cart={cart}
      onCart={() => {}}
      customerId="buyer"
      busy={true}
      run={mutation}
    />,
    { wrapper },
  );
  await screen.findByRole("option", { name: "Firma · Einkauf" });
  await waitFor(() => {
    expect(screen.getByLabelText("Purchasing unit")).toHaveValue("it");
    expect(screen.getByLabelText("Purchase-order reference")).toHaveValue(
      "PO-REOPEN-7",
    );
  });
  expect(mutation).not.toHaveBeenCalled();
  expect(api).toHaveBeenCalledWith("/store-api/b2b/contexts", {});
});
it("shows lookup errors and loads existing member grants", async () => {
  const request = vi.fn(async () => {
      throw new Error("Customer lookup unavailable");
    }),
    user = userEvent.setup();
  render(
    <Members
      request={request}
      unit="it"
      members={[
        {
          unitId: "it",
          customerId: "buyer",
          revision: 2,
          email: "buyer@example.test",
          data: {
            active: true,
            permissions: ["approve"],
            approvalAboveMinor: 4000,
          },
        },
      ]}
      busy={false}
      run={run}
      refresh={async () => {}}
    />,
    { wrapper },
  );
  await screen.findByRole("alert");
  await user.click(
    screen.getAllByRole("button", { name: "Grant unit access" })[1],
  );
  expect(screen.getByLabelText("Approve purchases")).toBeChecked();
  expect(screen.getByLabelText("Purchase")).not.toBeChecked();
  expect(screen.getByLabelText("Approval above (minor units)")).toHaveValue(
    4000,
  );
});

it("lets a separate approver inspect the frozen configuration before deciding", async () => {
  const user = userEvent.setup();
  api.mockClear();
  api.mockImplementation(async (path: string) => {
    if (path.endsWith("/contexts"))
      return {
        mainLocale: "it-IT",
        locales: ["it-IT", "en-GB"],
        elements: [
          {
            id: "it",
            companyId: "firm",
            company: { name: { "it-IT": "Impresa" } },
            data: unit,
            member: { permissions: ["approve"] },
          },
        ],
      };
    if (path.endsWith("/approvals"))
      return {
        elements: [
          {
            id: "approval",
            revision: 4,
            buyerId: "buyer",
            state: "pending",
            data: {
              quote: {
                ...cart,
                lineItems: [
                  {
                    ...cart.lineItems[0],
                    appConfigurations: [
                      {
                        app: "furniture",
                        appVersion: "1.0.0",
                        ruleRevision: 1,
                        fields: { material: "internal-reference" },
                        feeMinor: 6800,
                        currency: "EUR",
                        presentation: {
                          title: { "it-IT": "Configurazione richiesta" },
                          mainLocale: "it-IT",
                          fields: [
                            {
                              label: { "it-IT": "Materiale" },
                              value: { "it-IT": "Noce originale" },
                            },
                            { label: { "it-IT": "Larghezza" }, value: 260 },
                          ],
                        },
                      },
                    ],
                  },
                ],
              },
            },
          },
        ],
      };
    return { elements: [] };
  });
  render(
    <CompanyPurchasing
      onCart={() => {}}
      customerId="approver"
      busy={false}
      run={run}
    />,
    { wrapper },
  );
  expect(await screen.findByText("Noce originale")).toBeVisible();
  expect(screen.getByText("260")).toBeVisible();
  expect(screen.getByText(/68\.00/)).toBeVisible();
  expect(screen.queryByText("internal-reference")).toBeNull();
  expect(
    api.mock.calls.every(([path]) => !String(path).includes("/apps/")),
  ).toBe(true);
  await user.click(screen.getByRole("button", { name: "Approve purchases" }));
  await waitFor(() =>
    expect(api).toHaveBeenCalledWith(
      "/store-api/b2b/approval.decide",
      {
        id: "approval",
        revision: 4,
        state: "approved",
      },
      undefined,
    ),
  );
});
