/** The order workspace names what an order still owes and confirms the steps nothing else records; what a withdrawal takes back is recorded there, and its review sends the order and the pieces it is about. */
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
    screen.getByText("Something is still to be done for this order."),
  ).toBeInTheDocument();
});

it("hands a hire over in one step and takes it back in the other", () => {
  const loan = "rental:asset-loan";
  const kind = "veyndo:commitment:loan_and_return";
  const handOver = {
    nodeKey: `${loan}:hand_over`,
    obligation: "veyndo:rental:handover",
    line: loan,
    state: "ready",
    recorded: false,
    confirm: { kind: "rental", id: "r", action: "handover", revision: 1 },
  };
  const hire = (action?: string) => ({
    nodeKey: loan,
    obligation: kind,
    state: "ready",
    recorded: false,
    ...(action
      ? { confirm: { kind: "rental", id: "r", action, revision: 1 } }
      : {}),
  });
  const words = (openObligations: object[]) => {
    workflow("en-GB", {
      ...order,
      workflow: { ...order.workflow, openObligations },
    });
    const lists = screen.getAllByRole("list", { name: "Still open" });
    return Array.from(
      lists.at(-1)!.querySelectorAll("li"),
      (row) => row.textContent,
    );
  };
  expect(words([handOver, hire()])).toEqual([
    "Hand over Confirm",
    "Take it back",
  ]);
  expect(words([hire("return_clean")])).toEqual(["Take it back Confirm"]);
  expect(words([hire("handover")])).toEqual(["Lend and take back Confirm"]);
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
    "Something is still to be done for this order.",
  );
});

it.each([
  ["en-GB", "Confirm: Do the work", "Confirm: Hand over"],
  ["de-DE", "Bestätigen: Arbeit erledigen", "Bestätigen: Übergeben"],
  ["fr-FR", "Confirmer: Faire le travail", "Confirmer: Remettre"],
  ["es-ES", "Confirmar: Hacer el trabajo", "Confirmar: Entregar"],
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

const withdrawnOrder = {
  id: "order-1",
  orderNumber: "10023",
  revision: 5,
  state: "in_progress",
  createdAt: "2026-12-20T10:00:00Z",
  cart: { price: { currency: "EUR", totalPrice: 75 }, lineItems: [] },
  lineItems: [
    { id: "mug", referencedId: "mug", label: "Blue mug", quantity: 3 },
  ],
  payment: { state: "paid" },
  activity: [],
  deliveries: [
    {
      state: "delivered",
      shippingMethod: { name: "Parcel" },
      positions: [{ id: "mug", quantity: 2 }],
    },
    {
      state: "withdrawn",
      shippingMethod: { name: "Parcel" },
      positions: [{ id: "mug", quantity: 1 }],
    },
  ],
  returns: [
    {
      id: "w-1",
      state: "expected",
      whole: false,
      positions: [{ id: "mug", quantity: 2 }],
      coming: [{ deliveryIndex: 0, id: "mug", quantity: 1 }],
      creditMinor: 0,
      refundMinor: 5000,
    },
  ],
  workflow: {
    states: order.workflow.states,
    actions: [
      {
        id: "return_w-1_received",
        kind: "return",
        state: "received",
        from: "expected",
        returnId: "w-1",
        enabled: true,
      },
      {
        id: "record_refund",
        kind: "payment",
        state: "refunded",
        from: "paid",
        amountMinor: 7500,
        enabled: true,
      },
    ],
    openObligations: [
      {
        nodeKey: "return_1_refund",
        obligation: "veyndo:return:refund",
        state: "ready",
        recorded: false,
        owed: { amountMinor: 4900, currency: "EUR" },
      },
    ],
  },
};

it.each([
  ["en-GB", "Goods are back", "Record the refund", /Refund the return €49\.00/],
  [
    "de-DE",
    "Ware ist zurück",
    "Erstattung eintragen",
    /Rücksendung erstatten 49,00\s€/,
  ],
  [
    "fr-FR",
    "Marchandise reçue",
    "Enregistrer le remboursement",
    /Rembourser le retour 49,00\s€/,
  ],
  [
    "es-ES",
    "Mercancía recibida",
    "Registrar el reembolso",
    /Reembolsar la devolución 49,00\s€/,
  ],
] as const)(
  "records what came back and what was paid back in %s",
  async (locale, arrived, refunded, owed) => {
    const posted: any[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn(async (url: string, init?: RequestInit) => {
        if (init?.method === "POST") posted.push(JSON.parse(String(init.body)));
        return Response.json(
          url.includes("/orders/order-1") ? withdrawnOrder : { elements: [] },
        );
      }),
    );
    const { container } = render(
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
    const arrival = await screen.findByRole("button", { name: arrived });
    expect(container.textContent).toMatch(owed);
    expect(container.textContent).not.toMatch(/withdrawn|expected|record_/);
    fireEvent.click(arrival);
    await waitFor(() => expect(posted).toHaveLength(1));
    expect(posted[0]).toMatchObject({
      kind: "return",
      state: "received",
      returnId: "w-1",
      revision: 5,
    });
    const record = screen.getByRole("button", { name: refunded });
    await waitFor(() => expect(record).toBeEnabled());
    const amount = screen.getByDisplayValue("75.00");
    // More than the buyer paid, or no amount, is not sent.
    for (const wrong of ["75.01", "0", "ten"]) {
      fireEvent.change(amount, { target: { value: wrong } });
      expect(record).toBeDisabled();
    }
    fireEvent.change(amount, { target: { value: "49,00" } });
    fireEvent.click(record);
    await waitFor(() => expect(posted).toHaveLength(2));
    expect(posted[1]).toMatchObject({
      kind: "payment",
      state: "refunded",
      amountMinor: 4900,
    });
  },
);

it("accepts a withdrawal of single pieces that are still part of the order", async () => {
  const request = vi.fn(async (path: string, _body?: any, _method?: string) => {
    if (path.includes("/api/merchant/orders?"))
      return {
        elements: [
          { id: "order-1", orderNumber: "10023" },
          { id: "order-2", orderNumber: "100234" },
        ],
      };
    if (path.endsWith("/orders/order-1")) return withdrawnOrder;
    return { elements: [{ ...filed, kind: "withdrawal" }] };
  });
  render(
    <LocaleScope locale="en-GB">
      <ConsumerRequests request={request as any} canWrite />
    </LocaleScope>,
  );
  fireEvent.click(await screen.findByRole("button", { name: /Ada Buyer/ }));
  fireEvent.change(screen.getByLabelText("Review note"), {
    target: { value: "Checked" },
  });
  fireEvent.change(screen.getByLabelText("Order number of this withdrawal"), {
    target: { value: "10023" },
  });
  // Only an accepted withdrawal takes goods out of its order.
  expect(screen.queryByLabelText("Only some of the articles")).toBeNull();
  fireEvent.change(screen.getByRole("combobox"), {
    target: { value: "completed" },
  });
  fireEvent.click(screen.getByLabelText("Only some of the articles"));
  const save = screen.getByRole("button", { name: "Save review" });
  expect(save).toBeDisabled();
  // Two were delivered and one of them is on its way back already.
  const pieces = await screen.findByLabelText("Blue mug (≤ 1)");
  fireEvent.change(pieces, { target: { value: "1" } });
  fireEvent.click(screen.getByLabelText("The shipped goods are back already"));
  fireEvent.click(save);
  await waitFor(() => expect(sent(request)).toBeTruthy());
  expect(sent(request)).toMatchObject({
    state: "completed",
    orderReference: "10023",
    positions: [{ id: "mug", quantity: 1 }],
    goodsReceived: true,
  });
});

const sale = {
  ...withdrawnOrder,
  revision: 7,
  state: "completed",
  payment: { state: "paid", provider: "cash" },
  lineItems: [
    { id: "mug", referencedId: "mug", label: "Blue mug", quantity: 3 },
    { id: "card", referencedId: "card", label: "Gift card", quantity: 1 },
  ],
  deliveries: [
    {
      state: "delivered",
      shippingMethod: { name: "Pickup" },
      positions: [{ id: "mug", quantity: 3 }],
    },
  ],
  returns: [] as any[],
  activity: [
    {
      id: "a1",
      kind: "return",
      actorName: "Grace",
      createdAt: "2026-12-20T10:00:00Z",
      data: {
        kind: "return",
        state: "received",
        positions: [],
        coming: [{ id: "mug", quantity: 2 }],
        restocked: [{ id: "mug", quantity: 1 }],
      },
    },
  ],
  workflow: {
    states: order.workflow.states,
    atRegister: true,
    openObligations: [],
    actions: [
      {
        id: "goods_back",
        kind: "return",
        state: "received",
        from: "delivered",
        positions: [
          { id: "mug", quantity: 3, restock: 3 },
          { id: "card", quantity: 1, restock: 0 },
        ],
        refunds: ["paid", "owed"],
        enabled: true,
      },
    ],
  },
};

const price = (body: any) => 1000 * body.positions[0].quantity;

/** The order page over a server that answers a preview with the price of the named pieces and what of it is still owed. */
async function page(
  stored: any,
  locale: "en-GB" | "de-DE" | "fr-FR" | "es-ES",
) {
  const posted: any[] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init?: RequestInit) => {
      const body = init?.method === "POST" && JSON.parse(String(init.body));
      if (body) posted.push(body);
      if (body?.preview)
        return Response.json({
          ...stored,
          returns: [{ refundMinor: price(body), creditMinor: 0 }],
          workflow: {
            ...stored.workflow,
            openObligations: [
              ...stored.workflow.openObligations,
              {
                nodeKey: "return_9_refund",
                obligation: "veyndo:return:refund",
                state: "ready",
                recorded: false,
                owed: {
                  amountMinor:
                    price(body) - (stored.payment.refundedMinor ?? 0),
                  currency: "EUR",
                },
              },
            ],
          },
        });
      return Response.json(
        url.includes("/orders/order-1") ? stored : { elements: [] },
      );
    }),
  );
  const { container } = render(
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
  await screen.findByRole("heading", { name: "10023" });
  return { posted, container };
}

it.each([
  ["en-GB", "Goods came back", "Record the return", "Refund", "€20.00"],
  [
    "de-DE",
    "Ware kam zurück",
    "Rückgabe eintragen",
    "Erstattung",
    "20,00\u00a0€",
  ],
  [
    "fr-FR",
    "Marchandise rapportée",
    "Enregistrer le retour",
    "Remboursement",
    "20,00\u00a0€",
  ],
  [
    "es-ES",
    "La mercancía volvió",
    "Registrar la devolución",
    "Reembolso",
    "20,00\u00a0€",
  ],
] as const)(
  "records what the buyer brought back, what the stock gets and the refund in %s",
  async (locale, opens, records, refunds, amount) => {
    const { posted, container } = await page(sale, locale);
    fireEvent.click(screen.getByRole("button", { name: opens }));
    const record = screen.getByRole("button", { name: records });
    expect(record).toBeDisabled();
    // Three numbers: mugs back, mugs into the stock, and gift cards back; the stock never held the cards.
    const [back, stock, cards] = screen.getAllByRole("spinbutton");
    expect(screen.getAllByRole("spinbutton")).toHaveLength(3);
    expect(cards).toHaveValue(0);
    for (const wrong of ["4", "-1", "1.5"]) {
      fireEvent.change(back, { target: { value: wrong } });
      expect(record).toBeDisabled();
    }
    fireEvent.change(back, { target: { value: "2" } });
    // What is back goes into the stock unless somebody leaves it out.
    expect(stock).toHaveValue(2);
    expect(record).toBeEnabled();
    fireEvent.change(stock, { target: { value: "3" } });
    expect(record).toBeDisabled();
    fireEvent.change(stock, { target: { value: "1" } });
    fireEvent.change(screen.getByLabelText(refunds), {
      target: { value: "paid" },
    });
    await waitFor(() =>
      expect(container.textContent?.replace(/\u202f/g, "\u00a0")).toContain(
        amount,
      ),
    );
    expect(posted).toEqual([
      expect.objectContaining({
        preview: true,
        revision: 7,
        positions: [{ id: "mug", quantity: 2 }],
      }),
    ]);
    fireEvent.click(record);
    await waitFor(() => expect(posted).toHaveLength(2));
    expect(posted[1]).toMatchObject({
      kind: "return",
      state: "received",
      revision: 7,
      positions: [{ id: "mug", quantity: 2 }],
      restock: [{ id: "mug", quantity: 1 }],
      refund: "paid",
    });
    expect(posted[1]).not.toHaveProperty("preview");
    expect(posted[1].requestKey).toBeTruthy();
    // The history names the pieces, those the stock has again, and the person.
    expect(container.textContent).toMatch(/: 2 · .*: 1/);
    expect(container.textContent).toContain("Grace");
  },
);

it("shows only what is still to be paid for goods that are back when money went back before", async () => {
  const owed = { amountMinor: 700, currency: "EUR" };
  const { container } = await page(
    {
      ...sale,
      payment: { ...sale.payment, refundedMinor: 500 },
      workflow: {
        ...sale.workflow,
        openObligations: [
          {
            nodeKey: "return_1_refund",
            obligation: "veyndo:return:refund",
            state: "ready",
            recorded: false,
            owed,
          },
        ],
      },
    },
    "en-GB",
  );
  fireEvent.click(screen.getByRole("button", { name: "Goods came back" }));
  fireEvent.change(screen.getAllByRole("spinbutton")[0], {
    target: { value: "2" },
  });
  fireEvent.change(screen.getByLabelText("Refund"), {
    target: { value: "paid" },
  });
  // Two pieces cost 20 euros, 5 of them were paid back before. What another return is owed is not part of it.
  await waitFor(() =>
    expect(container.querySelector('[role="status"]')?.textContent).toBe(
      "To be paid back: €15.00",
    ),
  );
});

it("does not say that a refund is still to be paid once the money went back", async () => {
  const { container } = await page(
    {
      ...sale,
      payment: {
        ...sale.payment,
        state: "partially_refunded",
        refundedMinor: 2000,
      },
      returns: [
        {
          id: "b-1",
          state: "received",
          whole: false,
          positions: [{ id: "mug", quantity: 2 }],
          coming: [{ deliveryIndex: 0, id: "mug", quantity: 2 }],
          creditMinor: 0,
          refundMinor: 2000,
          restocked: [],
        },
      ],
    },
    "en-GB",
  );
  expect(container.textContent).toContain("Refund: €20.00");
  expect(container.textContent).not.toContain("To be paid back");
});

it("asks once which goods of a return go into the stock and shows the answer", async () => {
  const entry = {
    id: "b-1",
    state: "received",
    whole: false,
    positions: [],
    coming: [{ deliveryIndex: 0, id: "mug", quantity: 2 }],
    creditMinor: 0,
    refundMinor: 0,
  };
  const step = {
    id: "return_b-1_restocked",
    kind: "return",
    state: "restocked",
    from: "received",
    returnId: "b-1",
    positions: [{ id: "mug", quantity: 2, restock: 2 }],
    enabled: true,
  };
  const { posted } = await page(
    {
      ...sale,
      returns: [entry],
      workflow: { ...sale.workflow, actions: [step] },
    },
    "en-GB",
  );
  // Goods that came back beside their contract show their pieces.
  expect(screen.getAllByText("× 2").length).toBeGreaterThan(0);
  fireEvent.change(screen.getByLabelText("Of these into the stock (≤ 2)"), {
    target: { value: "0" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Save the decision" }));
  await waitFor(() => expect(posted).toHaveLength(1));
  expect(posted[0]).toMatchObject({
    state: "restocked",
    returnId: "b-1",
    restock: [],
  });
  expect(posted[0]).not.toHaveProperty("positions");
});

it.each([
  [
    "en-GB",
    "The buyer took the goods along",
    "Hand over the goods",
    /ship|parcel|package|track/i,
  ],
  [
    "de-DE",
    "Der Käufer hat die Ware mitgenommen",
    "Ware übergeben",
    /versend|paket|sendung|lieferadresse/i,
  ],
  [
    "fr-FR",
    "L’acheteur a emporté la marchandise",
    "Remettre la marchandise",
    /expédi|colis|suivi|adresse de livraison/i,
  ],
  [
    "es-ES",
    "El comprador se llevó la mercancía",
    "Entregar la mercancía",
    /envi|paquete|seguimiento|dirección de entrega/i,
  ],
] as const)(
  "hands over a sale that was paid at the register and asks for no shipping in %s",
  async (locale, handsOver, open, shipping) => {
    const { posted, container } = await page(
      {
        ...sale,
        state: "in_progress",
        activity: [],
        deliveries: [{ ...sale.deliveries[0], state: "open" }],
        workflow: {
          ...sale.workflow,
          actions: [
            {
              id: "hand_over",
              kind: "delivery",
              state: "delivered",
              from: "open",
              enabled: true,
            },
          ],
          shipmentSplits: [{ deliveryIndex: 0, enabled: false }],
          openObligations: [
            {
              nodeKey: "attest_delivery",
              obligation: "veyndo:attest:delivery",
              state: "pending",
              recorded: false,
            },
          ],
        },
      },
      locale,
    );
    expect(container.textContent).toContain(open);
    expect(container.textContent).not.toMatch(shipping);
    fireEvent.click(screen.getByRole("button", { name: handsOver }));
    await waitFor(() => expect(posted).toHaveLength(1));
    expect(posted[0]).toMatchObject({
      kind: "delivery",
      state: "delivered",
      action: "hand_over",
      revision: 7,
    });
  },
);
