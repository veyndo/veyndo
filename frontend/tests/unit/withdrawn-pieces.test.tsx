/** The pieces a reviewer can choose for a partial withdrawal are those the order still has. */
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import WithdrawnPieces from "../../../components/shop/ui/admin/legal/WithdrawnPieces";
import { QueryProvider } from "../../src/kit/query";
import { LocaleProvider } from "../../src/shared/i18n/i18n";

afterEach(cleanup);

const lineItems = ["mug", "guide", "loan"].map((id) => ({
  id,
  label: `The ${id}`,
  quantity: 3,
}));
const promised = ["shipment", "shipment", "rental_handover"].map((kind) => ({
  fulfilment: { kind },
}));
const parts = (...ids: string[]) => ids.map((id) => ({ id, quantity: 3 }));

async function offered(order: object) {
  const request = vi.fn(async (path: string) =>
    path.includes("?")
      ? { elements: [{ id: "o", orderNumber: "V-1" }] }
      : { id: "o", lineItems, obligations: promised, ...order },
  );
  render(
    <QueryProvider scope={JSON.stringify(order)}>
      <LocaleProvider>
        <WithdrawnPieces
          request={request as any}
          reference="V-1"
          value={{}}
          disabled={false}
          onChange={() => undefined}
        />
      </LocaleProvider>
    </QueryProvider>,
  );
  await vi.waitFor(() => expect(request).toHaveBeenCalledTimes(2));
  await new Promise((done) => setTimeout(done, 20));
  return screen
    .queryAllByRole("spinbutton")
    .map((field) => (field as HTMLInputElement).labels?.[0]?.textContent);
}

it.each([
  [
    "goods of a parcel and a digital article, but no loan",
    { deliveries: [{ state: "open", positions: parts("mug", "loan") }] },
    ["The mug (≤ 3)", "The guide (≤ 3)"],
  ],
  [
    "the goods of a marketplace parcel that lists none",
    { deliveries: [{ state: "open" }] },
    ["The mug (≤ 3)", "The guide (≤ 3)"],
  ],
  [
    "only what earlier withdrawals left",
    {
      deliveries: [{ state: "shipped", positions: parts("mug") }],
      returns: [
        {
          positions: [
            { id: "guide", quantity: 3 },
            { id: "mug", quantity: 1 },
          ],
          coming: [{ deliveryIndex: 0, id: "mug", quantity: 1 }],
        },
      ],
    },
    ["The mug (≤ 2)"],
  ],
  [
    "nothing after the whole order was withdrawn",
    {
      deliveries: [{ state: "withdrawn", positions: parts("mug") }],
      returns: [{ whole: true, positions: parts("mug") }],
    },
    [],
  ],
])("offers %s", async (_, order, labels) => {
  expect(await offered(order)).toEqual(labels);
});
