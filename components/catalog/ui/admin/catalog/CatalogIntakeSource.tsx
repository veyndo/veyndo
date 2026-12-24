/** Source-specific input remains a compact part of the existing reviewed catalogue intake. */
import { useEffect, useRef } from "react";
import { Field, TextInput } from "../../../../../frontend/src/kit/ui";
import { useCatalogIntakeText } from "../../../../../frontend/src/shared/i18n/catalog-intake-i18n";
import { csvTemplate, type IntakeMode } from "./catalog-intake-model";
export default function CatalogIntakeSource({
  mode,
  busy,
  source,
  setSource,
  file,
  chosen,
  shopDomain,
  setShopDomain,
  count,
  setCount,
}: {
  mode: IntakeMode;
  busy: boolean;
  source: string;
  setSource: (value: string) => void;
  file: (file?: File) => Promise<void>;
  chosen?: File;
  shopDomain: string;
  setShopDomain: (value: string) => void;
  count: number;
  setCount: (value: number) => void;
}) {
  const c = useCatalogIntakeText();
  const field = useRef<HTMLInputElement>(null);
  // The field names the file that was read, also one that came with a message or stays after a choice was called off.
  useEffect(() => {
    const input = field.current;
    if (!input) return;
    const show = () => {
      if (!chosen) input.value = "";
      else if (input.files?.[0] !== chosen && "DataTransfer" in window) {
        const held = new DataTransfer();
        held.items.add(chosen);
        input.files = held.files;
      }
    };
    show();
    input.addEventListener("cancel", show);
    return () => input.removeEventListener("cancel", show);
  }, [chosen, mode]);
  return (
    <>
      {mode === "csv" || mode === "shopify_csv" ? (
        <section className="catalog-intake-source">
          <label>
            {c(mode)}
            <input
              ref={field}
              type="file"
              accept=".csv,text/csv"
              disabled={busy}
              // An empty field lets the same file be chosen again after it was corrected.
              onClick={(e) => (e.currentTarget.value = "")}
              onChange={(e) => void file(e.target.files?.[0])}
            />
          </label>
          <p>{c(mode === "shopify_csv" ? "shopifyHint" : "csvHint")}</p>
          {mode === "csv" && (
            <a
              download="products.csv"
              href={`data:text/csv;charset=utf-8,${encodeURIComponent(csvTemplate)}`}
            >
              {c("template")}
            </a>
          )}
          {chosen && <p role="status">{chosen.name}</p>}
        </section>
      ) : (
        <section className="catalog-intake-source">
          <label>
            {c(
              mode === "demo"
                ? "brief"
                : mode === "shop_mcp"
                  ? "supplierQuery"
                  : "source",
            )}
            {mode === "url" || mode === "shop_mcp" ? (
              <input
                type={mode === "url" ? "url" : "search"}
                value={source}
                maxLength={2000}
                placeholder={c(
                  mode === "url" ? "urlPlaceholder" : "supplierPlaceholder",
                )}
                disabled={busy}
                onChange={(e) => setSource(e.target.value)}
              />
            ) : (
              <textarea
                rows={4}
                value={source}
                maxLength={8000}
                placeholder={c("briefPlaceholder")}
                disabled={busy}
                onChange={(e) => setSource(e.target.value)}
              />
            )}
          </label>
          <p>
            {c(
              mode === "demo"
                ? "demoHint"
                : mode === "shop_mcp"
                  ? "supplierHint"
                  : "urlHint",
            )}
          </p>
          {mode === "shop_mcp" && (
            <Field label={c("supplierShop")}>
              <TextInput
                value={shopDomain}
                maxLength={253}
                disabled={busy}
                onChange={(e) => setShopDomain(e.target.value)}
              />
            </Field>
          )}
          <Field label={c("count")}>
            <TextInput
              type="number"
              min="1"
              max="10"
              value={count}
              disabled={busy}
              onChange={(e) => setCount(Number(e.target.value))}
            />
          </Field>
        </section>
      )}
    </>
  );
}
