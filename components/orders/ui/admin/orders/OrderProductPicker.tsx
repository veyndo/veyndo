/** Bounded, debounced native product/SKU lookup; prices are only committed through the reviewed checkout quote. */
import { useDebouncedValue } from "../../../../../frontend/src/kit/query";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import { Field, Notice, TextInput } from "../../../../../frontend/src/kit/ui";
import { optionText } from "../../../../../frontend/src/shared/content/option-labels";
import { mediaImage } from "../../../../../frontend/src/shared/media/product-media";
import { useState } from "react";
import type { ApiRequestFn as RequestFn } from "../../../../../frontend/src/shared/api/types";
import type { Product } from "../../../../../frontend/src/shared/api/shop-api";
import { useAdminCreationText } from "../../../../../frontend/src/shared/i18n/admin-creation-i18n";
/** `product_number` holds the ID of a product without a number; `productNumber` is empty then. */
type Listed = Product & { productNumber?: string | null };
export default function OrderProductPicker({
  request,
  onAdd,
  disabled,
}: {
  request: RequestFn;
  onAdd: (product: Product) => void;
  disabled: boolean;
}) {
  const { n } = useAdminCreationText();
  const [query, setQuery] = useState(""),
    term = useDebouncedValue(query, 250);
  const search = useRead(
    request,
    `/api/merchant/products?active=true&limit=20&search=${encodeURIComponent(term)}`,
  );
  const loading = query !== term || search.status === "idle" || search.fetching;
  const error = (search.error as Error | undefined)?.message ?? "";
  const products: Listed[] = search.error ? [] : (search.data?.elements ?? []);
  return (
    <div>
      <Field label={n("productSearch")}>
        <TextInput
          type="search"
          maxLength={200}
          disabled={disabled}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
      </Field>
      {error && <Notice tone="danger">{error}</Notice>}
      <div className="orders-product-results">
        {products.map((p) => (
          <button
            type="button"
            key={p.id}
            disabled={disabled || p.stock < 1}
            onClick={() => onAdd(p)}
          >
            {mediaImage(p.media) && <img src={mediaImage(p.media)} alt="" />}
            <span>
              <strong>{p.name}</strong>
              <small>
                {[p.productNumber, optionText(p)].filter(Boolean).join(" · ")}
              </small>
            </span>
            {n("add")}
          </button>
        ))}
      </div>
      <small role="status">
        {loading ? n("loading") : products.length ? null : n("noProducts")}
      </small>
    </div>
  );
}
