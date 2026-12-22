/** The columns of a product list, shared by the catalogue directory and saved views. */
import type { GridColumn } from "../../../../../frontend/src/shared/grid/types";
import { useCatalogText } from "../../../../../frontend/src/shared/i18n/catalog-i18n";
import { mediaImage } from "../../../../../frontend/src/shared/media/product-media";
import Icon from "../../../../../frontend/src/shared/ui/Icon";

export function useProductColumns(
  /** The name of a category; nothing for one that is not known. */
  categoryName: (id: string) => string | undefined,
  onOpen: (id: string) => void,
): GridColumn<any>[] {
  const { c, money } = useCatalogText();
  return [
    {
      id: "name",
      label: c("name"),
      sort: "name",
      render: (p) => (
        <button
          type="button"
          className="agent-grid-link"
          onClick={() => onOpen(p.id)}
        >
          {mediaImage(p.media) ? (
            <img src={mediaImage(p.media)} alt="" />
          ) : (
            <span className="agent-grid-avatar">
              <Icon name="box" />
            </span>
          )}
          <span>
            <strong>{p.name}</strong>
            <small>
              {(p.categoryIds ?? [])
                .map(categoryName)
                .filter(Boolean)
                .join(" · ") || "—"}
            </small>
          </span>
        </button>
      ),
    },
    {
      id: "number",
      label: c("number"),
      sort: "number",
      render: (p) => p.productNumber,
    },
    {
      id: "active",
      label: c("status"),
      render: (p) => (
        <span className="agent-grid-tag">
          {c(p.active ? "active" : "inactive")}
        </span>
      ),
    },
    {
      id: "price",
      label: c("price"),
      sort: "price",
      align: "end",
      render: (p) => money(p.price),
    },
    {
      id: "stock",
      label: c("stock"),
      sort: "stock",
      align: "end",
      render: (p) => (
        <span className={p.stock <= 5 ? "catalog-low" : ""}>{p.stock}</span>
      ),
    },
    {
      id: "variants",
      label: c("variants"),
      align: "end",
      render: (p) => p.variantCount,
    },
  ];
}
