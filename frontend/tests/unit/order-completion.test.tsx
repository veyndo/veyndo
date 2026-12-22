/** The order workspace names what an order still owes and confirms the steps nothing else records, and a withdrawal review sends the order it is about. */
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import ConsumerRequests from "../../../components/shop/ui/admin/legal/ConsumerRequests";
import OrderWorkflow from "../../../components/orders/ui/admin/orders/OrderWorkflow";
import OrderDetail from "../../../components/orders/ui/admin/orders/OrderDetail";
import { createStudioRequest } from "../../src/admin/shell/requests";
import { LocaleScope } from "../../src/shared/i18n/i18n";

afterEach(() => vi.unstubAllGlobals());

const label = { "en-GB": "Complete", "de-DE": "Abschließen" };
const order = {
  state: "in_progress",
  workflow: {
    states: [{ id: "in_progress", label: { "en-GB": "In progress" } }],
    actions: [
      {
        id: "complete",
        kind: "order",
        state: "completed",
        from: "in_progress",
        label,
        enabled: false,
        reason: "openObligations",
      },
    ],
    openObligations: [
      {
        nodeKey: "ship_parcel",
        obligation: "veyndo:obligation:shipment",
        state: "ready",
        recorded: false,
      },
      {
        nodeKey: "attest_delivery",
        obligation: "veyndo:attest:delivery",
        state: "pending",
        recorded: true,
      },
      {
        nodeKey: "calibration_1_run",
        obligation: "acme:calibration:run",
        state: "ready",
        recorded: false,
      },
    ],
  },
};

function workflow(locale: "en-GB" | "de-DE", value: unknown = order) {
  const onAction = vi.fn();
  render(
    <LocaleScope locale={locale}>
      <OrderWorkflow
        order={value}
        busy={false}
        canEdit
        onAction={onAction}
        onConfirm={vi.fn()}
      />
    </LocaleScope>,
  );
  return onAction;
}

it("lists every open obligation in words and keeps the order from being completed", () => {
  workflow("en-GB");
  const open = screen.getByRole("list", { name: "Still open" });
  expect(
    Array.from(open.querySelectorAll("li"), (row) => row.textContent),
  ).toEqual([
    "Ship the parcels",
    "Confirm the delivery · Done, waits for an earlier step",
    "calibration_1_run",
  ]);
  expect(screen.getByRole("button", { name: /Complete/ })).toBeDisabled();
  expect(
    screen.getByText("This order still has open obligations."),
  ).toBeInTheDocument();
});

it("speaks the language of the workspace and shows no list without open obligations", () => {
  workflow("de-DE");
  expect(screen.getByText("Pakete versenden")).toBeInTheDocument();
  const done = { ...order.workflow, openObligations: [] };
  workflow("en-GB", { ...order, workflow: done });
  expect(screen.queryByRole("list", { name: "Still open" })).toBeNull();
});

it("explains a completion the server refuses with the steps of the reloaded order", async () => {
  const stored = {
    ...order,
    id: "order-1",
    orderNumber: "10023",
    revision: 3,
    createdAt: "2026-12-20T10:00:00Z",
    cart: { price: { currency: "EUR", totalPrice: 25 }, lineItems: [] },
    deliveries: [],
    payment: { state: "paid" },
    activity: [],
    workflow: {
      ...order.workflow,
      actions: [
        { ...order.workflow.actions[0], enabled: true, reason: undefined },
      ],
      openObligations: [],
    },
  };
  let refused = false;
  const fetcher = vi.fn(async (url: string) => {
    if (url.endsWith("/transition")) {
      refused = true;
      const detail = "openObligations: ship_parcel, attest_delivery";
      const pointer = "/openObligations";
      return Response.json(
        { errors: [{ detail, pointer, kind: "conflict" }] },
        { status: 409 },
      );
    }
    if (url.endsWith("/orders/order-1"))
      return Response.json({
        ...stored,
        workflow: refused ? order.workflow : stored.workflow,
      });
    return Response.json({ elements: [] });
  });
  vi.stubGlobal("fetch", fetcher);
  render(
    <LocaleScope locale="en-GB">
      <OrderDetail
        id="order-1"
        request={createStudioRequest("token", "shop-a", "en-GB")}
        rights={["orders.read", "orders.write"]}
        onBack={() => {}}
        download={async () => {}}
      />
    </LocaleScope>,
  );
  fireEvent.click(await screen.findByRole("button", { name: /Complete/ }));
  expect(await screen.findByRole("list", { name: "Still open" })).toBeVisible();
  expect(screen.getByRole("alert")).toHaveTextContent(
    "This order still has open obligations.",
  );
});

it.each([
  [
    "en-GB",
    "Confirm: Perform the service",
    "Confirm: Hand over the rental item",
  ],
  [
    "de-DE",
    "Bestätigen: Leistung erbringen",
    "Bestätigen: Mietgegenstand übergeben",
  ],
  [
    "fr-FR",
    "Confirmer: Réaliser la prestation",
    "Confirmer: Remettre l’objet loué",
  ],
  [
    "es-ES",
    "Confirmar: Prestar el servicio",
    "Confirmar: Entregar el artículo de alquiler",
  ],
])(
  "confirms the steps nothing else records in %s",
  async (locale, service, rental) => {
    const step = { state: "ready", recorded: false };
    const openObligations = [
      { ...order.workflow.openObligations[0], ...step },
      {
        ...step,
        nodeKey: "service_1_perform",
        obligation: "veyndo:service:perform",
        confirm: { kind: "word" },
      },
      {
        ...step,
        nodeKey: "rental_1_hand_over",
        obligation: "veyndo:rental:handover",
        confirm: {
          kind: "rental",
          id: "rent-1",
          action: "handover",
          revision: 4,
        },
      },
    ];
    const stored = {
      ...order,
      id: "order-1",
      orderNumber: "10023",
      revision: 3,
      createdAt: "2026-12-20T10:00:00Z",
      cart: { price: { currency: "EUR", totalPrice: 25 }, lineItems: [] },
      deliveries: [],
      payment: { state: "paid" },
      activity: [],
      workflow: { ...order.workflow, openObligations },
    };
    const posted: [string, unknown][] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn(async (url: string, init?: RequestInit) => {
        if (init?.method === "POST")
          posted.push([url, JSON.parse(String(init.body))]);
        if (url.endsWith("/orders/order-1")) return Response.json(stored);
        if (url.endsWith("/agreements/order-1"))
          return Response.json({ revision: 7, settlementRevision: 9 });
        return Response.json({ elements: [] });
      }),
    );
    render(
      <LocaleScope locale={locale}>
        <OrderDetail
          id="order-1"
          request={createStudioRequest("token", "shop-a", locale)}
          rights={["orders.read", "orders.write"]}
          onBack={() => {}}
          download={async () => {}}
        />
      </LocaleScope>,
    );
    const buttons = await screen.findAllByRole("button", {
      name: new RegExp(`^${service.split(":")[0]}:`),
    });
    // The parcel has its own action and offers no confirmation.
    expect(buttons).toHaveLength(2);
    expect(buttons[0].getAttribute("aria-label")).toContain(service);
    expect(buttons[1].getAttribute("aria-label")).toContain(rental);
    fireEvent.click(buttons[0]);
    await waitFor(() => expect(posted).toHaveLength(1));
    await waitFor(() => expect(buttons[1]).toBeEnabled());
    fireEvent.click(buttons[1]);
    await waitFor(() => expect(posted).toHaveLength(2));
    expect(posted[0][0]).toContain("/api/merchant/commerce/agreements/settle");
    expect(posted[0][1]).toEqual({
      agreementId: "order-1",
      revision: 7,
      obligation: "service_1_perform",
    });
    expect(posted[1][0]).toContain("/api/merchant/commerce/rentals/transition");
    expect(posted[1][1]).toEqual({
      id: "rent-1",
      action: "handover",
      revision: 4,
    });
  },
);

const filed = {
  id: "request-1",
  state: "received",
  revision: 1,
  salesChannelId: "default",
  data: {
    name: "Ada Buyer",
    email: "ada@example.test",
    reference: "10023",
    message: "I withdraw.",
    receivedAt: "2026-12-20T10:00:00Z",
  },
};

async function review(kind: string, data = {}) {
  const row = { ...filed, kind, data: { ...filed.data, ...data } };
  const request = vi.fn(
    async (_path: string, _body?: any, _method?: string) => ({
      elements: [row],
    }),
  );
  render(
    <LocaleScope locale="en-GB">
      <ConsumerRequests request={request as any} canWrite />
    </LocaleScope>,
  );
  fireEvent.click(await screen.findByRole("button", { name: /Ada Buyer/ }));
  fireEvent.change(screen.getByLabelText("Review note"), {
    target: { value: "Checked" },
  });
  return request;
}

const sent = (request: { mock: { calls: any[][] } }) =>
  request.mock.calls.find((call) => call[2] === "PUT")?.[1];

it("sends the order a withdrawal belongs to only once the reviewer names it", async () => {
  const request = await review("withdrawal");
  const field = screen.getByLabelText("Order number of this withdrawal");
  // What the sender typed is a claim, not the order the shop acts on.
  expect(field).toHaveValue("");
  fireEvent.change(field, { target: { value: " 10023 " } });
  fireEvent.submit(field.closest("form")!);
  await waitFor(() => expect(sent(request)).toBeTruthy());
  expect(sent(request)).toEqual({
    revision: 1,
    state: "in_review",
    note: "Checked",
    orderReference: "10023",
  });
});

it("keeps a matched order and asks for none on other requests", async () => {
  const request = await review("withdrawal", { orderNumber: "10023" });
  expect(screen.getByLabelText("Order number of this withdrawal")).toHaveValue(
    "10023",
  );
  expect(sent(request)).toBeUndefined();
});

it("asks for no order on another kind of request", async () => {
  const request = await review("privacy");
  expect(screen.queryByLabelText("Order number of this withdrawal")).toBeNull();
  fireEvent.submit(screen.getByLabelText("Review note").closest("form")!);
  await waitFor(() => expect(sent(request)).toBeTruthy());
  expect(sent(request)).not.toHaveProperty("orderReference");
});
