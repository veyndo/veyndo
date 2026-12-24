/** Feeds & shopping surfaces: the shop's feeds with item counts and last sync, and one feed's settings, item preview, suggestions and runs. */
import { useState } from "react";
import {
  useInvalidateRead,
  useRead,
} from "../../../../../frontend/src/admin/shell/useRead";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import {
  Badge,
  Button,
  Card,
  EmptyState,
  Notice,
  Stack,
} from "../../../../../frontend/src/kit/ui";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useFeedText, isFeedWord } from "./feeds-i18n";
import { draftFeed, type FeedSummary, type Shop } from "./feeds-model";
import type { Category } from "./catalog-model";
import FeedEditor from "./FeedEditor";
import FeedItems from "./FeedItems";
import { FeedRuns, FeedSuggestions } from "./FeedReview";

type View = "settings" | "items" | "suggestions" | "runs";

export default function FeedsWorkspace({
  request,
  categories,
  canWrite,
}: {
  request: RequestFn;
  categories: Category[];
  canWrite: boolean;
}) {
  const t = useFeedText();
  const { locale } = useLocale();
  const read = useRead<{ feeds: FeedSummary[]; shop: Shop }>(
    request,
    "/api/merchant/feeds",
  );
  const invalidate = useInvalidateRead(request);
  const refresh = () => invalidate("/api/merchant/feeds");
  const [selected, setSelected] = useState<string | null>(null);
  const [view, setView] = useState<View>("settings");
  const error = (read.error as Error | undefined)?.message;
  const feeds = read.data?.feeds ?? [];
  const shop = read.data?.shop;
  if (selected !== null && shop) {
    const current = feeds.find((f) => f.feed.id === selected);
    const summary: FeedSummary = current ?? {
      feed: draftFeed(shop),
      fileUrl: "",
      counts: {
        valid: 0,
        invalid: 0,
        deleted: 0,
        mapped: 0,
        surfaceErrors: 0,
        pendingSuggestions: 0,
      },
    };
    const id = summary.feed.id;
    return (
      <Stack as="section" gap="4" aria-label={t("tab")}>
        <Stack direction="row" wrap gap="3" align="center">
          <Button type="button" tone="ghost" onClick={() => setSelected(null)}>
            ← {t("back")}
          </Button>
          <h2>{summary.feed.name || t("newFeed")}</h2>
        </Stack>
        {id && (
          <div className="catalog-tabs" role="tablist">
            {(["settings", "items", "suggestions", "runs"] as View[]).map(
              (key) => (
                <button
                  key={key}
                  role="tab"
                  aria-selected={view === key}
                  onClick={() => setView(key)}
                >
                  {t(key)}
                </button>
              ),
            )}
          </div>
        )}
        {view === "settings" || !id ? (
          <FeedEditor
            key={id || "new"}
            request={request}
            summary={summary}
            shop={shop}
            categories={categories}
            canWrite={canWrite}
            onSaved={(saved) => {
              refresh();
              setSelected(saved);
            }}
            onDeleted={() => {
              refresh();
              setSelected(null);
            }}
          />
        ) : view === "items" ? (
          <FeedItems
            request={request}
            feedId={id}
            canWrite={canWrite}
            onSuggested={() => {
              refresh();
              setView("suggestions");
            }}
          />
        ) : view === "suggestions" ? (
          <FeedSuggestions
            request={request}
            feedId={id}
            canWrite={canWrite}
            onChanged={refresh}
          />
        ) : (
          <FeedRuns request={request} feedId={id} />
        )}
      </Stack>
    );
  }
  return (
    <Stack as="section" gap="4" aria-label={t("tab")}>
      <Stack direction="row" wrap gap="3" align="center">
        <p>{t("intro")}</p>
        {canWrite && shop && (
          <Button
            type="button"
            tone="primary"
            onClick={() => {
              setView("settings");
              setSelected("");
            }}
          >
            + {t("newFeed")}
          </Button>
        )}
      </Stack>
      {error && <Notice tone="danger">{error}</Notice>}
      {read.data && !feeds.length && <EmptyState title={t("empty")} />}
      <Stack gap="3">
        {feeds.map(({ feed, counts }) => (
          <Card
            key={feed.id}
            title={feed.name}
            actions={
              <Button
                type="button"
                tone="secondary"
                onClick={() => {
                  setView("settings");
                  setSelected(feed.id);
                }}
              >
                {t("settings")}
              </Button>
            }
          >
            <Stack gap="2">
              <span>
                {[
                  isFeedWord(feed.surface) ? t(feed.surface) : feed.surface,
                  feed.config.country,
                  feed.config.currency,
                  feed.config.language,
                ].join(" · ")}
              </span>
              <Stack direction="row" wrap gap="2">
                <Badge tone={feed.enabled ? "positive" : "neutral"}>
                  {t(feed.enabled ? "active" : "paused")}
                </Badge>
                <Badge tone={feed.status === "ready" ? "neutral" : "accent"}>
                  {t(feed.status === "ready" ? "ready" : "building")}
                </Badge>
                <Badge tone="neutral">
                  {t("valid")}: {counts.valid}
                </Badge>
                <Badge tone={counts.invalid ? "warning" : "neutral"}>
                  {t("invalid")}: {counts.invalid}
                </Badge>
                <Badge tone={counts.surfaceErrors ? "danger" : "neutral"}>
                  {t("surfaceErrors")}: {counts.surfaceErrors}
                </Badge>
                <Badge tone={counts.pendingSuggestions ? "accent" : "neutral"}>
                  {t("pending")}: {counts.pendingSuggestions}
                </Badge>
              </Stack>
              <span>
                {t("lastSync")}:{" "}
                {feed.lastDeltaAt
                  ? new Date(feed.lastDeltaAt).toLocaleString(locale)
                  : t("never")}
              </span>
              {feed.lastError && (
                <Notice tone="warning">
                  {t("lastError")}: {feed.lastError}
                </Notice>
              )}
            </Stack>
          </Card>
        ))}
      </Stack>
    </Stack>
  );
}
