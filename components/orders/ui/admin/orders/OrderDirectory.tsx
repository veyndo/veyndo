/** Native server-paged order directory supplies the reusable grid with fulfillment columns and current rights. */
import type { GridQueryState } from "../../../../../frontend/src/shared/grid/types";
import AgenticGrid from "../../../../../frontend/src/shared/grid/AgenticGrid";
import { useGridPage } from "../../../../../frontend/src/shared/grid/useGridPage";
import { useGridText } from "../../../../../frontend/src/shared/grid/grid-i18n";
import { useOperationsText } from "../../../../../frontend/src/shared/i18n/operations-i18n";
import { useOrderColumns } from "./order-columns";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
export default function OrderDirectory({
  request,
  queryState,
  rights,
  onOpen,
}: {
  request: RequestFn;
  queryState?: GridQueryState;
  rights: string[];
  onOpen: (id: string) => void;
}) {
  const { o } = useOperationsText();
  const { g } = useGridText();
  const { columns, states, stateName, progressName } = useOrderColumns(
    request,
    onOpen,
  );
  const page = useGridPage(request, "/api/merchant/orders", {}, queryState);
  const options = (values: string[]) =>
    values.map((value) => ({ value, label: progressName(value) }));
  return (
    <AgenticGrid
      id="orders"
      title={o("orders")}
      {...page}
      onRow={(row) => onOpen(row.id)}
      rowKey={(r) => r.id}
      agent={{
        entity: "orders",
        request,
        enabled:
          rights.includes("assistant.use") &&
          rights.includes("orders.read") &&
          rights.includes("customers.pii"),
      }}
      filters={[
        { key: "customer", label: g("customer") },
        {
          key: "state",
          label: o("state"),
          options: states.map((s) => ({ value: s.id, label: stateName(s.id) })),
        },
        {
          key: "paymentState",
          label: g("payment"),
          options: options([
            "pending",
            "authorized",
            "paid",
            "partially_captured",
            "captured",
            "failed",
            "partially_refunded",
            "refunded",
          ]),
        },
        {
          key: "deliveryState",
          label: g("delivery"),
          options: options([
            "open",
            "shipped",
            "delivered",
            "withdrawn",
            "returned",
            "cancelled",
          ]),
        },
        { key: "channelId", label: g("channel") },
        { key: "from", label: g("from"), type: "date" },
        { key: "to", label: g("to"), type: "date" },
      ]}
      columns={columns}
    />
  );
}
