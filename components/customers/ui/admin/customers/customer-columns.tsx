/** The columns of a customer list, shared by the customer directory and saved views. */
import { useGridText } from "../../../../../frontend/src/shared/grid/grid-i18n";
import type { GridColumn } from "../../../../../frontend/src/shared/grid/types";
import { useOperationsText } from "../../../../../frontend/src/shared/i18n/operations-i18n";

export function useCustomerColumns(
  groupName: (id: string) => string,
  onOpen: (email: string) => void,
): GridColumn<any>[] {
  const { o } = useOperationsText();
  const { g, locale } = useGridText();
  return [
    {
      id: "name",
      label: g("customer"),
      sort: "name",
      render: (r) => (
        <button
          type="button"
          className="agent-grid-link"
          onClick={() => onOpen(r.email)}
        >
          <span className="agent-grid-avatar">
            {String(r.profile?.name || r.email)
              .slice(0, 2)
              .toUpperCase()}
          </span>
          <span>
            <strong>{r.profile?.name || r.email}</strong>
            <small>{r.email}</small>
          </span>
        </button>
      ),
    },
    {
      id: "email",
      label: g("email"),
      sort: "email",
      render: (r) => r.email,
    },
    {
      id: "number",
      label: g("number"),
      sort: "number",
      render: (r) => r.customerNumber ?? "—",
    },
    {
      id: "group",
      label: o("group"),
      render: (r) => (
        <span className="agent-grid-tag">
          {r.guest ? g("guest") : groupName(r.customerGroup)}
        </span>
      ),
    },
    { id: "company", label: g("company"), render: (r) => r.company || "—" },
    {
      id: "created",
      label: g("created"),
      sort: "created",
      hidden: true,
      render: (r) =>
        r.createdAt ? new Date(r.createdAt).toLocaleDateString(locale) : "—",
    },
  ];
}
