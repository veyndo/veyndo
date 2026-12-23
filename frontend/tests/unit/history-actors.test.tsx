/** Who acted, on every screen that shows a history: a name or a plain word in the language of the interface, never the number of an account, and a time a person reads. */
import { fireEvent, render, renderHook, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import AppActivity from "../../../components/apps/ui/admin/apps/AppActivity";
import OrderDetail from "../../../components/orders/ui/admin/orders/OrderDetail";
import PageHistory from "../../../extensions/apps/site-builder/studio/PageHistory";
import { createStudioRequest } from "../../src/admin/shell/requests";
import EntityHistory from "../../src/shared/history/EntityHistory";
import { useActorName } from "../../src/shared/history/actor-name";
import { LocaleScope, type Locale } from "../../src/shared/i18n/i18n";

const ACCOUNT = "9f1c2d3e-4b5a-4c6d-8e7f-0a1b2c3d4e5f";
afterEach(() => vi.unstubAllGlobals());

it.each([
  [
    "en-GB",
    "System / unknown author",
    "Payment provider stripe",
    "Erased customer",
    "Without Studio sign-in",
  ],
  [
    "de-DE",
    "System / Autor nicht bekannt",
    "Zahlungsanbieter stripe",
    "Gelöschter Kunde",
    "Ohne Studio-Anmeldung",
  ],
  [
    "fr-FR",
    "Système / auteur inconnu",
    "Prestataire de paiement stripe",
    "Client supprimé",
    "Sans connexion à Studio",
  ],
  [
    "es-ES",
    "Sistema / autor desconocido",
    "Proveedor de pago stripe",
    "Cliente eliminado",
    "Sin sesión de Studio",
  ],
] as [Locale, string, string, string, string][])(
  "names an actor in %s",
  (locale, unknown, provider, erased, anonymous) => {
    const { result } = renderHook(() => useActorName(), {
      wrapper: ({ children }) => (
        <LocaleScope locale={locale}>{children}</LocaleScope>
      ),
    });
    expect(result.current(ACCOUNT, "Mia Berg")).toBe("Mia Berg");
    expect(result.current(ACCOUNT, null)).toBe(unknown);
    expect(result.current(null)).toBe(unknown);
    expect(result.current("payment:stripe")).toBe(provider);
    expect(result.current("customer:ana@example.test")).toBe(
      "ana@example.test",
    );
    expect(result.current(`customer:${ACCOUNT}`)).toBe(erased);
    expect(result.current("anonymous", null)).toBe(anonymous);
  },
);

it("names the person behind each step of an order", async () => {
  const step = { kind: "note", createdAt: "2026-12-20T10:00:00Z" };
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string) =>
      Response.json(
        url.endsWith("/orders/order-1")
          ? {
              id: "order-1",
              orderNumber: "10023",
              revision: 3,
              createdAt: "2026-12-20T10:00:00Z",
              cart: {
                price: { currency: "EUR", totalPrice: 25 },
                lineItems: [],
              },
              deliveries: [],
              payment: { state: "paid" },
              workflow: { states: [], actions: [], openObligations: [] },
              activity: [
                {
                  ...step,
                  id: 2,
                  actor: ACCOUNT,
                  actorName: "Mia Berg",
                  data: { text: "Called the customer" },
                },
                {
                  ...step,
                  id: 1,
                  actor: "payment:stripe",
                  actorName: null,
                  data: { text: "Paid" },
                },
              ],
            }
          : { elements: [] },
      ),
    ),
  );
  render(
    <LocaleScope locale="en-GB">
      <OrderDetail
        id="order-1"
        request={createStudioRequest("token", "shop-a", "en-GB")}
        rights={["orders.read"]}
        onBack={() => {}}
        download={async () => {}}
      />
    </LocaleScope>,
  );
  expect(await screen.findByText(/Mia Berg/)).toBeInTheDocument();
  expect(screen.getByText(/Payment provider stripe/)).toBeInTheDocument();
  expect(document.body.textContent).not.toContain(ACCOUNT);
});

it("names who called an app, when and how long it took", async () => {
  const at = "2026-12-20T10:00:00Z";
  const call = { action: "erp.stock", status: 200, at };
  render(
    <LocaleScope locale="de-DE">
      <AppActivity
        app="erp"
        request={
          (async () => ({
            calls: [
              {
                ...call,
                id: 3,
                actor: ACCOUNT,
                actorName: "Mia Berg",
                durationMs: 1234,
              },
              {
                ...call,
                id: 2,
                actor: ACCOUNT,
                actorName: null,
                durationMs: 8,
              },
              {
                ...call,
                id: 1,
                actor: "anonymous",
                actorName: null,
                durationMs: 9,
              },
            ],
            deliveries: [],
            storage: null,
          })) as any
        }
      />
    </LocaleScope>,
  );
  await screen.findByText(/Mia Berg/);
  const rows = [...document.querySelectorAll("details p")]
    .map((row) => row.textContent!.replace(/[\u00a0\u202f]/g, " "))
    .filter((row) => row.includes("erp.stock"));
  const time = new Date(at).toLocaleString("de-DE");
  expect(rows).toEqual([
    expect.stringMatching(/1\.234 ms.*Mia Berg/),
    expect.stringMatching(/8 ms.*System \/ Autor nicht bekannt/),
    expect.stringMatching(/9 ms.*Ohne Studio-Anmeldung/),
  ]);
  for (const row of rows) expect(row).toContain(time);
  expect(document.body.textContent).not.toContain(ACCOUNT);
});

it("names the person and the time of each version of a design", async () => {
  const createdAt = "2026-12-20 10:00:00.123456+00";
  const page = { id: "home", revision: 4, content: { blocks: [] } } as any;
  const version = { fields: page, source: "staff", createdAt, label: null };
  render(
    <LocaleScope locale="de-DE">
      <PageHistory
        page={page}
        selected=""
        disabled={false}
        onRestore={() => {}}
        request={
          (async () => ({
            versions: [
              {
                ...version,
                revision: 3,
                actor: ACCOUNT,
                actorName: "Mia Berg",
              },
              { ...version, revision: 2, actor: ACCOUNT, actorName: null },
            ],
          })) as any
        }
      />
    </LocaleScope>,
  );
  const history = document.querySelector("details")!;
  history.open = true;
  fireEvent(history, new Event("toggle"));
  const at = new Date(createdAt).toLocaleString("de-DE");
  expect(await screen.findByText(`${at} · Mia Berg`)).toBeInTheDocument();
  expect(
    screen.getByText(`${at} · System / Autor nicht bekannt`),
  ).toBeInTheDocument();
  expect(document.body.textContent).not.toContain(ACCOUNT);
  expect(document.body.textContent).not.toContain(createdAt);
});

it("names the person behind each version of a record", async () => {
  const version = {
    actor: ACCOUNT,
    source: "merchant",
    reason: null,
    createdAt: "2026-12-20T10:00:00Z",
    hasPrevious: true,
  };
  render(
    <LocaleScope locale="de-DE">
      <EntityHistory
        entity="product"
        id="mug"
        revision={3}
        onRestored={async () => {}}
        request={
          (async () => ({
            elements: [
              { ...version, id: 3, revision: 3, actorLabel: "Mia Berg" },
              { ...version, id: 2, revision: 2, actorLabel: ACCOUNT },
            ],
            canRestore: false,
            nextCursor: null,
          })) as any
        }
      />
    </LocaleScope>,
  );
  fireEvent.click(screen.getByRole("button", { name: /Versionshistorie/ }));
  expect(await screen.findByText(/Mia Berg/)).toBeInTheDocument();
  expect(screen.getByText(/System \/ Autor nicht bekannt/)).toBeInTheDocument();
  expect(document.body.textContent).not.toContain(ACCOUNT);
});
