/** Operator protocol: the audit trail of control-plane actions, filtered by action and shop on the server, paged by ID, with the recorded details of consequential actions. */
import { useEffect, useState } from "react";
import {
  Button,
  Card,
  EmptyState,
  Field,
  Notice,
  Select,
  Spinner,
  TextInput,
} from "../kit/ui";
import { useLocale } from "../shared/i18n/i18n";
import { usePlatformText } from "../shared/i18n/platform-i18n";
import {
  isPlatformAction,
  usePlatformOperationsText,
  type PlatformOperationsWord,
} from "../shared/i18n/platform-operations-i18n";
import type { AuditEntry } from "./operations-api";
import { platformRequest as request } from "./platform-api";

const filters: [string, PlatformOperationsWord][] = [
  ["", "allActions"],
  ["cache.", "actionCache"],
  ["shop.rate_limits_changed", "action.shop.rate_limits_changed"],
  ["shop.quota_changed", "action.shop.quota_changed"],
  ["shop.status_changed", "actionLifecycle"],
  ["outbox.", "actionOutbox"],
];
type Page = { elements: AuditEntry[]; nextBefore: number | null };

/** The query of one protocol page. */
export function protocolPath(action: string, shop: string, before?: number) {
  const q = new URLSearchParams({ limit: "50" });
  if (action) q.set("action", action);
  if (shop.trim()) q.set("shop", shop.trim());
  if (before) q.set("before", String(before));
  return `/api/platform/audit?${q}` as const;
}

/** The recorded details as short key/value text; nested values stay JSON. */
export function detailText(details: Record<string, unknown> | null): string {
  if (!details) return "";
  return Object.entries(details)
    .filter(([, v]) => v !== null && v !== "" && v !== undefined)
    .map(
      ([k, v]) =>
        `${k}: ${typeof v === "object" ? JSON.stringify(v) : String(v)}`,
    )
    .join(" · ");
}

export default function PlatformProtocol({ token }: { token: string }) {
  const o = usePlatformOperationsText(),
    t = usePlatformText(),
    { date } = useLocale();
  const [action, setAction] = useState(""),
    [shop, setShop] = useState(""),
    [query, setQuery] = useState(""),
    [page, setPage] = useState<Page>(),
    [loading, setLoading] = useState(false),
    [error, setError] = useState(false),
    [attempt, setAttempt] = useState(0);
  useEffect(() => {
    let live = true;
    setLoading(true);
    setError(false);
    request<Page>(token, protocolPath(action, query))
      .then((p) => live && setPage(p))
      .catch(() => live && setError(true))
      .finally(() => live && setLoading(false));
    return () => {
      live = false;
    };
  }, [token, action, query, attempt]);
  const more = async () => {
    if (!page?.nextBefore) return;
    setLoading(true);
    try {
      const next = await request<Page>(
        token,
        protocolPath(action, query, page.nextBefore),
      );
      setPage({ ...next, elements: [...page.elements, ...next.elements] });
    } catch {
      setError(true);
    } finally {
      setLoading(false);
    }
  };
  const label = (a: string) =>
    isPlatformAction(a)
      ? o(`action.${a}`)
      : (
          {
            "shop.created": t("shopCreated"),
            "operator.grant": t("operatorGranted"),
            "operator.revoke": t("operatorRevoked"),
            "operator.bootstrap": t("operatorBootstrap"),
          } as Record<string, string>
        )[a] || a;
  return (
    <>
      <form
        className="platform-filters"
        onSubmit={(e) => {
          e.preventDefault();
          setQuery(shop);
        }}
      >
        <Field label={o("protocol")}>
          <Select
            value={action}
            data-testid="protocol-action"
            onChange={(e) => setAction(e.target.value)}
          >
            {filters.map(([k, w]) => (
              <option key={k} value={k}>
                {o(w)}
              </option>
            ))}
          </Select>
        </Field>
        <Field label={o("filterShop")}>
          <TextInput
            value={shop}
            onChange={(e) => setShop(e.target.value)}
            onBlur={() => setQuery(shop)}
          />
        </Field>
        {loading && <Spinner label={o("loading")} />}
      </form>
      {error && (
        <Notice
          tone="danger"
          action={
            <Button onClick={() => setAttempt((x) => x + 1)}>
              {o("retry")}
            </Button>
          }
        >
          {o("loadFailed")}
        </Notice>
      )}
      {page &&
        (page.elements.length ? (
          <Card>
            <div className="platform-table-scroll">
              <table className="platform-table" data-testid="protocol-table">
                <thead>
                  <tr>
                    <th>{t("created")}</th>
                    <th>{o("action")}</th>
                    <th>{o("shop")}</th>
                    <th>{o("actor")}</th>
                    <th>{o("details")}</th>
                  </tr>
                </thead>
                <tbody>
                  {page.elements.map((e) => (
                    <tr key={e.id}>
                      <td>{date(e.time)}</td>
                      <td>{label(e.action)}</td>
                      <td>{e.shop ? <code>{e.shop}</code> : "—"}</td>
                      <td>{e.actorName ?? e.actor ?? "—"}</td>
                      <td className="platform-statement">
                        <small>{detailText(e.details) || "—"}</small>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            {page.nextBefore && (
              <Button disabled={loading} onClick={() => void more()}>
                {o("more")}
              </Button>
            )}
          </Card>
        ) : (
          <EmptyState title={o("noProtocol")} />
        ))}
      {!page && loading && (
        <div className="platform-loading">
          <Spinner label={o("loading")} />
        </div>
      )}
    </>
  );
}
