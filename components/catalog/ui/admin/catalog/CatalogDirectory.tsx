/** Product columns and native catalog criteria over the shared grid; media/price/content stay domain-owned. */
import { Button } from "../../../../../frontend/src/kit/ui";
import type { GridQueryState } from "../../../../../frontend/src/shared/grid/types";
import AgenticGrid from "../../../../../frontend/src/shared/grid/AgenticGrid";
import { useGridPage } from "../../../../../frontend/src/shared/grid/useGridPage";
import { useGridAccess } from "../../../../../frontend/src/shared/grid/useGridAccess";
import { useCatalogText } from "../../../../../frontend/src/shared/i18n/catalog-i18n";
import { inheritedText } from "../../../../../frontend/src/shared/geography/geography-types";
import type { Category } from "./catalog-model";
import { useProductColumns } from "./product-columns";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
export default function CatalogDirectory({
  request,
  queryState,
  categories,
  mainLocale,
  onOpen,
  onNew,
  canWrite,
}: {
  request: RequestFn;
  queryState?: GridQueryState;
  categories: Category[];
  mainLocale: string;
  onOpen: (id: string) => void;
  onNew: () => void;
  canWrite: boolean;
}) {
  const { c, locale } = useCatalogText();
  const page = useGridPage(request, "/api/merchant/products", {}, queryState);
  const rights = useGridAccess(request);
  const categoryName = (cat: Category) =>
    inheritedText(cat.data.translations, locale, mainLocale, "name");
  const columns = useProductColumns((id) => {
    const found = categories.find((cat) => cat.id === id);
    return found && categoryName(found);
  }, onOpen);
  return (
    <AgenticGrid
      id="products"
      title={c("products")}
      {...page}
      searchKey="search"
      onRow={(row) => onOpen(row.id)}
      rowKey={(p) => p.id}
      agent={{
        entity: "products",
        request,
        enabled:
          rights.includes("assistant.use") && rights.includes("catalog.read"),
      }}
      emptyAction={
        canWrite && (
          <Button tone="primary" type="button" onClick={onNew}>
            {c("newProduct")}
          </Button>
        )
      }
      filters={[
        {
          key: "active",
          label: c("status"),
          options: [
            { value: "true", label: c("active") },
            { value: "false", label: c("inactive") },
          ],
        },
        {
          key: "categoryId",
          label: c("categories"),
          options: categories.map((cat) => ({
            value: cat.id,
            label: categoryName(cat),
          })),
        },
        {
          key: "lowStock",
          label: c("stock"),
          options: [{ value: "true", label: c("lowStock") }],
        },
      ]}
      columns={columns}
    />
  );
}
