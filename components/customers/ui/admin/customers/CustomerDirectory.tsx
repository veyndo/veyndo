/** Registered and guest contacts share native directory filters and permission-aware grid controls. */
import type { GridQueryState } from "../../../../../frontend/src/shared/grid/types";
import AgenticGrid from "../../../../../frontend/src/shared/grid/AgenticGrid";
import { useGridPage } from "../../../../../frontend/src/shared/grid/useGridPage";
import { useGridAccess } from "../../../../../frontend/src/shared/grid/useGridAccess";
import { useGridText } from "../../../../../frontend/src/shared/grid/grid-i18n";
import { useOperationsText } from "../../../../../frontend/src/shared/i18n/operations-i18n";
import { useCustomerColumns } from "./customer-columns";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
export default function CustomerDirectory({
  request,
  queryState,
  groups,
  groupName,
  onOpen,
}: {
  request: RequestFn;
  queryState?: GridQueryState;
  groups: any[];
  groupName: (id: string) => string;
  onOpen: (email: string) => void;
}) {
  const { o } = useOperationsText(),
    { g } = useGridText();
  const columns = useCustomerColumns(groupName, onOpen);
  const page = useGridPage(request, "/api/merchant/customers", {}, queryState),
    rights = useGridAccess(request);
  return (
    <AgenticGrid
      id="customers"
      title={o("customers")}
      {...page}
      onRow={(row) => onOpen(row.email)}
      rowKey={(c) => c.email}
      agent={{
        entity: "customers",
        request,
        enabled:
          rights.includes("assistant.use") &&
          rights.includes("customers.read") &&
          rights.includes("customers.pii"),
      }}
      filters={[
        {
          key: "guest",
          label: g("customer"),
          options: [
            { value: "true", label: g("guest") },
            { value: "false", label: g("account") },
          ],
        },
        {
          key: "active",
          label: o("state"),
          options: [
            { value: "true", label: g("active") },
            { value: "false", label: g("inactive") },
          ],
        },
        {
          key: "group",
          label: o("group"),
          options: groups.map((g) => ({ value: g.id, label: groupName(g.id) })),
        },
      ]}
      columns={columns}
    />
  );
}
