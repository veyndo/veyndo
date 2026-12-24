/** The order list filters by every state a parcel and a payment can have, also by the ones a withdrawal or a refund of a part leaves behind. */
import { render } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { QueryProvider } from "../../src/kit/query";
import { LocaleProvider } from "../../src/shared/i18n/i18n";
import OrderDirectory from "../../../components/orders/ui/admin/orders/OrderDirectory";

type Filter = { key: string; options?: { value: string; label: string }[] };
const grid = vi.hoisted(() => ({ filters: [] as Filter[] }));
vi.mock("../../src/shared/grid/AgenticGrid", () => ({
  default: (props: { filters: Filter[] }) => {
    grid.filters = props.filters;
    return null;
  },
}));

const names = (key: string) =>
  Object.fromEntries(
    (grid.filters.find((filter) => filter.key === key)?.options ?? []).map(
      (option) => [option.value, option.label],
    ),
  );

it.each([
  ["en-GB", "Withdrawn", "Partially refunded"],
  ["de-DE", "Widerrufen", "Teilweise erstattet"],
  ["fr-FR", "Rétracté", "Partiellement remboursé"],
  ["es-ES", "Desistido", "Reembolso parcial"],
])(
  "offers withdrawn parcels and partial refunds in %s",
  (locale, parcel, payment) => {
    localStorage.setItem("rac-locale", locale);
    render(
      <QueryProvider scope={`orders:${locale}`}>
        <LocaleProvider>
          <OrderDirectory
            request={vi.fn(async () => ({ elements: [] })) as never}
            rights={["orders.read"]}
            onOpen={() => {}}
          />
        </LocaleProvider>
      </QueryProvider>,
    );
    expect(names("deliveryState").withdrawn).toBe(parcel);
    expect(names("paymentState").partially_refunded).toBe(payment);
    localStorage.removeItem("rac-locale");
  },
);
