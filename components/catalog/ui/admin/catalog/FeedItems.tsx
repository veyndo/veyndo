/** Item preview of one feed: search, findings filter, localized validation/mapping/surface findings, per-product inclusion, search and checkout switches, and selection for reviewed enrichment. */
import { useEffect, useState } from "react";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import {
  Badge,
  Button,
  Checkbox,
  Field,
  Notice,
  Stack,
  TextInput,
  VisuallyHidden,
} from "../../../../../frontend/src/kit/ui";
import { findingKey, useFeedText, isFeedWord } from "./feeds-i18n";
import type { Decision, Finding, StoredItem } from "./feeds-model";

export default function FeedItems({
  request,
  feedId,
  canWrite,
  onSuggested,
}: {
  request: RequestFn;
  feedId: string;
  canWrite: boolean;
  onSuggested: () => void;
}) {
  const t = useFeedText();
  const [search, setSearch] = useState("");
  const [problems, setProblems] = useState(false);
  const [items, setItems] = useState<StoredItem[]>([]);
  const [next, setNext] = useState<string | null>(null);
  const [decisions, setDecisions] = useState<Record<string, Decision>>({});
  const [picked, setPicked] = useState<string[]>([]);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [busy, setBusy] = useState(false);
  async function load(cursor = "") {
    setError("");
    try {
      const query = new URLSearchParams({
        cursor,
        problems: String(problems),
        search,
      });
      const page = await request(
        `/api/merchant/feeds/${feedId}/items?${query}`,
      );
      const rows: StoredItem[] = page.items;
      setItems((old) => (cursor ? [...old, ...rows] : rows));
      setNext(page.nextCursor ?? null);
      const ids = [...new Set(rows.map((r) => r.productId))];
      if (ids.length) {
        const found = await request(
          `/api/merchant/feeds/${feedId}/products?ids=${encodeURIComponent(ids.join(","))}`,
        );
        setDecisions((old) => ({
          ...old,
          ...Object.fromEntries(
            (found.decisions as Decision[]).map((d) => [d.productId, d]),
          ),
        }));
      }
    } catch (e) {
      setError((e as Error).message);
    }
  }
  useEffect(() => {
    void load();
    // A new filter starts from the first page.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [feedId, problems]);
  async function decide(productId: string, patch: Partial<Decision>) {
    const current = decisions[productId];
    setBusy(true);
    setError("");
    try {
      await request(
        `/api/merchant/feeds/${feedId}/products`,
        {
          decisions: [
            {
              productId,
              included: current?.included ?? null,
              enableSearch: current?.enableSearch ?? null,
              enableCheckout: current?.enableCheckout ?? null,
              attributes: current?.attributes ?? {},
              revision: current?.revision ?? null,
              ...patch,
            },
          ],
        },
        "PUT",
      );
      const found = await request(
        `/api/merchant/feeds/${feedId}/products?ids=${encodeURIComponent(productId)}`,
      );
      setDecisions((old) => ({
        ...old,
        ...Object.fromEntries(
          (found.decisions as Decision[]).map((d) => [d.productId, d]),
        ),
      }));
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  }
  async function enrich() {
    setBusy(true);
    setError("");
    try {
      const result = await request(`/api/merchant/feeds/${feedId}/enrich`, {
        productIds: picked,
      });
      setNotice(t("enriched", { count: result.suggested }));
      setPicked([]);
      if (result.suggested) onSuggested();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  }
  const label = (f: Finding) => {
    const key = findingKey(f.code);
    return key === "error_unknown" && f.message ? f.message : t(key);
  };
  return (
    <Stack gap="3">
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void load();
        }}
      >
        <Field label={t("search")}>
          <TextInput
            type="search"
            value={search}
            maxLength={200}
            onChange={(e) => setSearch(e.target.value)}
          />
        </Field>
        <Checkbox
          label={t("problems")}
          checked={problems}
          onChange={(e) => setProblems(e.target.checked)}
        />
        {canWrite && (
          <Button
            type="button"
            tone="secondary"
            disabled={busy || !picked.length}
            onClick={() => void enrich()}
          >
            {t("enrich")}
          </Button>
        )}
      </form>
      <p>{t("enrichHint")}</p>
      {error && <Notice tone="danger">{error}</Notice>}
      {notice && <Notice tone="positive">{notice}</Notice>}
      <div style={{ overflowX: "auto" }}>
        <table>
          <thead>
            <tr>
              <th scope="col">{t("select")}</th>
              <th scope="col">{t("item")}</th>
              <th scope="col">{t("price")}</th>
              <th scope="col">{t("availability")}</th>
              <th scope="col">{t("findings")}</th>
              <th scope="col">{t("include")}</th>
              <th scope="col">{t("enableSearch")}</th>
              <th scope="col">{t("enableCheckout")}</th>
            </tr>
          </thead>
          <tbody>
            {items.map((row) => {
              const findings = [
                ...row.errors,
                ...row.mappedErrors,
                ...row.issues,
              ];
              const d = decisions[row.productId];
              return (
                <tr key={row.itemId}>
                  <td>
                    <Checkbox
                      label={<VisuallyHidden>{t("select")}</VisuallyHidden>}
                      checked={picked.includes(row.productId)}
                      disabled={
                        !picked.includes(row.productId) && picked.length >= 10
                      }
                      onChange={(e) =>
                        setPicked((old) =>
                          e.target.checked
                            ? [...new Set([...old, row.productId])]
                            : old.filter((id) => id !== row.productId),
                        )
                      }
                    />
                  </td>
                  <td>
                    <strong>{row.item.title}</strong>
                    <small>{row.itemId}</small>
                  </td>
                  <td>
                    {row.item.price.amount} {row.item.price.currency}
                  </td>
                  <td>
                    {isFeedWord(row.item.availability)
                      ? t(row.item.availability)
                      : row.item.availability}
                  </td>
                  <td>
                    {findings.length ? (
                      <Stack as="ul" direction="row" wrap gap="1">
                        {findings.map((f, i) => (
                          <li key={i}>
                            <Badge
                              tone={
                                f.severity === "error"
                                  ? "danger"
                                  : f.severity === "warning"
                                    ? "warning"
                                    : "neutral"
                              }
                            >
                              {label(f)}
                            </Badge>
                          </li>
                        ))}
                      </Stack>
                    ) : (
                      t("none")
                    )}
                  </td>
                  {(
                    [
                      ["included", true],
                      ["enableSearch", row.item.enableSearch],
                      ["enableCheckout", row.item.enableCheckout],
                    ] as const
                  ).map(([key, effective]) => (
                    <td key={key}>
                      <Checkbox
                        label={
                          <VisuallyHidden>
                            {t(key === "included" ? "include" : key)}
                          </VisuallyHidden>
                        }
                        checked={d?.[key] ?? effective}
                        disabled={!canWrite || busy}
                        onChange={(e) =>
                          void decide(row.productId, {
                            [key]: e.target.checked,
                          })
                        }
                      />
                    </td>
                  ))}
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      {next && (
        <Button type="button" tone="secondary" onClick={() => void load(next)}>
          {t("more")}
        </Button>
      )}
    </Stack>
  );
}
