/** Review views of one feed: enrichment suggestions with their evidence to approve or reject, and the latest publication and diagnostics runs. */
import {
  useInvalidateRead,
  useRead,
} from "../../../../../frontend/src/admin/shell/useRead";
import { useState } from "react";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import {
  Badge,
  Button,
  EmptyState,
  Notice,
  Stack,
} from "../../../../../frontend/src/kit/ui";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useFeedText, isFeedWord } from "./feeds-i18n";
import type { Run, Suggestion } from "./feeds-model";

export function FeedSuggestions({
  request,
  feedId,
  canWrite,
  onChanged,
}: {
  request: RequestFn;
  feedId: string;
  canWrite: boolean;
  onChanged: () => void;
}) {
  const t = useFeedText();
  const path = `/api/merchant/feeds/${feedId}/suggestions` as const;
  const read = useRead<{ suggestions: Suggestion[] }>(request, path);
  const invalidate = useInvalidateRead(request);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const rows = read.data?.suggestions ?? [];
  async function decide(s: Suggestion, approve: boolean) {
    setBusy(true);
    setError("");
    try {
      await request(
        path,
        { productId: s.productId, field: s.field, approve },
        "PUT",
      );
      invalidate(path);
      onChanged();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  }
  if (read.data && !rows.length)
    return <EmptyState title={t("noSuggestions")} />;
  return (
    <div style={{ overflowX: "auto" }}>
      {error && <Notice tone="danger">{error}</Notice>}
      <table>
        <thead>
          <tr>
            <th scope="col">{t("item")}</th>
            <th scope="col">{t("field")}</th>
            <th scope="col">{t("value")}</th>
            <th scope="col">{t("evidence")}</th>
            <th scope="col">{t("status")}</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((s) => (
            <tr key={`${s.productId}:${s.field}`}>
              <td>{s.productId}</td>
              <td>{isFeedWord(s.field) ? t(s.field) : s.field}</td>
              <td>
                <strong>{s.value}</strong>
                <small>{s.source}</small>
              </td>
              <td>{s.evidence && <q>{s.evidence}</q>}</td>
              <td>
                {s.status === "pending" && canWrite ? (
                  <Stack direction="row" wrap gap="2">
                    <Button
                      type="button"
                      tone="primary"
                      disabled={busy}
                      onClick={() => void decide(s, true)}
                    >
                      {t("approve")}
                    </Button>
                    <Button
                      type="button"
                      tone="ghost"
                      disabled={busy}
                      onClick={() => void decide(s, false)}
                    >
                      {t("reject")}
                    </Button>
                  </Stack>
                ) : (
                  <Badge
                    tone={s.status === "approved" ? "positive" : "neutral"}
                  >
                    {isFeedWord(s.status) ? t(s.status) : s.status}
                  </Badge>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export function FeedRuns({
  request,
  feedId,
}: {
  request: RequestFn;
  feedId: string;
}) {
  const t = useFeedText();
  const { locale } = useLocale();
  const read = useRead<{ runs: Run[] }>(
    request,
    `/api/merchant/feeds/${feedId}`,
  );
  const runs = read.data?.runs ?? [];
  if (read.data && !runs.length) return <EmptyState title={t("noRuns")} />;
  return (
    <div style={{ overflowX: "auto" }}>
      <table>
        <thead>
          <tr>
            <th scope="col">{t("started")}</th>
            <th scope="col">{t("kind")}</th>
            <th scope="col">{t("status")}</th>
            <th scope="col">{t("items")}</th>
          </tr>
        </thead>
        <tbody>
          {runs.map((r) => (
            <tr key={r.id}>
              <td>{new Date(r.startedAt).toLocaleString(locale)}</td>
              <td>{isFeedWord(r.kind) ? t(r.kind) : r.kind}</td>
              <td>
                <Badge
                  tone={
                    r.status === "failed"
                      ? "danger"
                      : r.status === "skipped"
                        ? "neutral"
                        : "positive"
                  }
                >
                  {isFeedWord(r.status) ? t(r.status) : r.status}
                </Badge>
                {r.message && <small>{r.message}</small>}
              </td>
              <td>
                {Object.entries(r.counts)
                  .map(([k, v]) => `${k}: ${v}`)
                  .join(" · ")}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
