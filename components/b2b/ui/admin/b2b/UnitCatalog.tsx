/** Search the canonical merchant catalog; unit permissions persist through the native revision-bound catalog API. The chosen products are named whether or not the search finds them. */
import {
  Button,
  Field,
  Notice,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import { useEffect, useState } from "react";
import type { ApiRequestFn as RequestFn } from "../../../../../frontend/src/shared/api/types";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import { useDebouncedValue } from "../../../../../frontend/src/kit/query";
import { useB2BText } from "../../../../../frontend/src/shared/i18n/b2b-i18n";

type Row = { id: string; name: string; productNumber?: string };
/** As many products as the list of the catalogue returns on one page. */
const GROUP = 100;
const label = (p: Row) => [p.name, p.productNumber].filter(Boolean).join(" · ");

/** The names of these products by ID, read group by group; `null` stands for one the catalogue does not have. */
function useNames(request: RequestFn, ids: string[]) {
  const [names, setNames] = useState<Record<string, string | null>>({});
  // Studio keeps earlier answers; a name read before this screen opened may have changed since.
  const [opened] = useState(() => Date.now());
  const group = ids.filter((id) => !(id in names)).slice(0, GROUP);
  const read = useRead<{ elements?: Row[] }>(
    request,
    group.length
      ? `/api/merchant/products?limit=${GROUP}&ids=${encodeURIComponent(group.join(","))}`
      : null,
  );
  const current = (read.updatedAt ?? 0) >= opened;
  useEffect(() => {
    if (!read.data || !current) return;
    const found = (read.data.elements ?? []).map((p) => [p.id, label(p)]);
    setNames((prior) => ({
      ...prior,
      ...Object.fromEntries(group.map((id) => [id, null])),
      ...Object.fromEntries(found),
    }));
  }, [read.data, current]);
  return {
    names,
    failed: group.length > 0 && read.status === "error",
    retry: () => void read.refetch(),
    /** A product somebody sees by its name keeps it without another read. */
    learn: (p: Row) => setNames((prior) => ({ ...prior, [p.id]: label(p) })),
  };
}

export default function UnitCatalog({
  request,
  ids,
  onChange,
  disabled,
}: {
  request: RequestFn;
  ids: string[];
  onChange: (ids: string[]) => void;
  disabled: boolean;
}) {
  const t = useB2BText(),
    [query, setQuery] = useState(""),
    search = useDebouncedValue(query, 180);
  const products = useRead(
    request,
    `/api/merchant/products?limit=20&search=${encodeURIComponent(search)}`,
  );
  const rows: Row[] = products.data?.elements ?? [];
  const chosen = useNames(request, ids);
  const error = (products.error as Error | undefined)?.message ?? "";
  return (
    <section className="b2b-catalog">
      <h3>{t("catalog")}</h3>
      <Field label={t("searchProducts")}>
        <TextInput
          type="search"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
      </Field>
      {error && <Notice tone="danger">{error}</Notice>}
      <div className="b2b-unit-tabs">
        {rows.map((p) => (
          <button
            key={p.id}
            disabled={disabled || (!ids.includes(p.id) && ids.length >= 1000)}
            aria-pressed={ids.includes(p.id)}
            onClick={() => {
              chosen.learn(p);
              onChange(
                ids.includes(p.id)
                  ? ids.filter((id) => id !== p.id)
                  : [...ids, p.id],
              );
            }}
          >
            {label(p)}
          </button>
        ))}
      </div>
      <p>
        {t("selectedProducts")} · {ids.length}/1000
      </p>
      {chosen.failed && (
        <Notice
          tone="danger"
          action={
            <Button type="button" onClick={chosen.retry}>
              {t("again")}
            </Button>
          }
        >
          {t("namesFailed")}
        </Notice>
      )}
      <div className="b2b-unit-tabs">
        {ids.map((id) => {
          const name = chosen.names[id];
          return (
            <button
              key={id}
              disabled={disabled}
              onClick={() => onChange(ids.filter((x) => x !== id))}
            >
              {name ??
                (name === null
                  ? `${t("missingProduct")} (${id})`
                  : chosen.failed
                    ? id
                    : t("loading"))}{" "}
              ×
            </button>
          );
        })}
      </div>
    </section>
  );
}
