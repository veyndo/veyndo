/** Operator controls of one shop: rate plan with expiring overrides, AI and import quotas, targeted cache purge, a timed throttle and the release of quarantined events; every change is confirmed and recorded by the server. */
import { useEffect, useState } from "react";
import {
  Badge,
  Button,
  Card,
  EmptyState,
  Field,
  Notice,
  Select,
  TextInput,
} from "../kit/ui";
import { useLocale } from "../shared/i18n/i18n";
import {
  usePlatformOperationsText,
  type PlatformOperationsWord,
} from "../shared/i18n/platform-operations-i18n";
import ConfirmAction, { type Confirmation } from "./ConfirmAction";
import {
  usePlatformResource,
  type Quarantined,
  type Quotas,
  type RateLimits,
  type Rule,
  type Surface,
} from "./operations-api";
import { PlatformError, platformRequest as request } from "./platform-api";
import { ResourceState } from "./PlatformOperations";

const surfaces: [Surface, PlatformOperationsWord][] = [
  ["store", "surfaceStore"],
  ["admin", "surfaceAdmin"],
  ["mcp", "surfaceMcp"],
];
const fields: [keyof Rule, PlatformOperationsWord][] = [
  ["rate", "rate"],
  ["burst", "burst"],
  ["clientRate", "clientRate"],
  ["clientBurst", "clientBurst"],
];
const scopes: [string, PlatformOperationsWord][] = [
  ["shop", "purgeShop"],
  ["channel", "purgeChannel"],
  ["lists", "purgeLists"],
  ["details", "purgeDetails"],
  ["navigation", "purgeNavigation"],
  ["apps", "purgeApps"],
  ["product", "purgeProduct"],
];
type Overrides = Partial<Record<Surface, Partial<Record<keyof Rule, string>>>>;
type Pending = {
  action: PlatformOperationsWord;
  run: (c: Confirmation) => Promise<string>;
};

/** A datetime-local value (local time) as an RFC 3339 instant, or null. */
export function localToInstant(value: string): string | null {
  if (!value) return null;
  const at = new Date(value);
  return Number.isNaN(at.getTime()) ? null : at.toISOString();
}
/** An RFC 3339 instant as a datetime-local value in local time. */
export function instantToLocal(value: string | null): string {
  if (!value) return "";
  const at = new Date(value);
  if (Number.isNaN(at.getTime())) return "";
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${at.getFullYear()}-${pad(at.getMonth() + 1)}-${pad(at.getDate())}T${pad(at.getHours())}:${pad(at.getMinutes())}`;
}
/** The overrides of a share of the plan for every surface; burst stays at least the rate. */
export function throttleOverrides(
  plan: Record<Surface, Rule>,
  percent: number,
): Record<Surface, Rule> {
  const f = percent / 100;
  const scale = (n: number) => Math.max(0.1, Math.round(n * f * 10) / 10);
  const out = {} as Record<Surface, Rule>;
  for (const [s] of surfaces) {
    const r = plan[s];
    const rate = scale(r.rate),
      clientRate = scale(r.clientRate);
    out[s] = {
      rate,
      burst: Math.max(rate, scale(r.burst)),
      clientRate,
      clientBurst: Math.max(clientRate, scale(r.clientBurst)),
    };
  }
  return out;
}
function toText(o: RateLimits["overrides"]): Overrides {
  const out: Overrides = {};
  for (const [s] of surfaces)
    for (const [f] of fields) {
      const v = o[s]?.[f];
      if (v !== undefined) out[s] = { ...out[s], [f]: String(v) };
    }
  return out;
}
function fromText(o: Overrides): Record<string, Record<string, number>> {
  const out: Record<string, Record<string, number>> = {};
  for (const [s] of surfaces)
    for (const [f] of fields) {
      const v = o[s]?.[f]?.trim();
      if (v) out[s] = { ...out[s], [f]: Number(v) };
    }
  return out;
}

export default function PlatformShopControls({
  token,
  shop,
  onChanged,
}: {
  token: string;
  shop: string;
  onChanged?: () => void;
}) {
  const o = usePlatformOperationsText(),
    { number, date } = useLocale();
  const limits = usePlatformResource<RateLimits>(
    token,
    `/api/platform/shops/${shop}/rate-limits`,
  );
  const quotas = usePlatformResource<Quotas>(
    token,
    `/api/platform/shops/${shop}/quotas`,
  );
  const quarantine = usePlatformResource<{ quarantined: Quarantined[] }>(
    token,
    `/api/platform/outbox?shop=${encodeURIComponent(shop)}&limit=50`,
  );
  const [plan, setPlan] = useState(""),
    [overrides, setOverrides] = useState<Overrides>({}),
    [expires, setExpires] = useState(""),
    [dailyAi, setDailyAi] = useState(""),
    [importRows, setImportRows] = useState(""),
    [scope, setScope] = useState("shop"),
    [target, setTarget] = useState(""),
    [throttleHours, setThrottleHours] = useState(1),
    [throttlePercent, setThrottlePercent] = useState(25),
    [pending, setPending] = useState<Pending>(),
    [failure, setFailure] = useState(""),
    [done, setDone] = useState("");
  useEffect(() => {
    if (!limits.data) return;
    setPlan(limits.data.plan);
    setOverrides(toText(limits.data.savedOverrides ?? limits.data.overrides));
    setExpires(instantToLocal(limits.data.overridesExpireAt));
  }, [limits.data]);
  useEffect(() => {
    if (!quotas.data) return;
    setDailyAi(
      String(quotas.data.dailyAi ?? quotas.data.defaults.dailyAiQuotaDefault),
    );
    setImportRows(
      quotas.data.importRows === null ? "" : String(quotas.data.importRows),
    );
  }, [quotas.data]);
  const explain = (e: unknown) =>
    e instanceof PlatformError && e.status === 409
      ? o("conflict")
      : o("invalid", {
          detail: e instanceof PlatformError ? e.detail || e.status : "—",
        });
  const confirm = async (c: Confirmation) => {
    if (!pending) return;
    setFailure("");
    try {
      const message = await pending.run(c);
      setPending(undefined);
      setDone(message);
      onChanged?.();
    } catch (e) {
      setFailure(explain(e));
    }
  };
  const ask = (action: PlatformOperationsWord, run: Pending["run"]) => {
    setDone("");
    setFailure("");
    setPending({ action, run });
  };
  const saveLimits = (c: Confirmation, body: object) =>
    request(
      token,
      `/api/platform/shops/${shop}/rate-limits`,
      {
        ...body,
        revision: limits.data?.revision,
        reason: c.reason,
      },
      "PUT",
    );
  const plans = limits.data ? Object.keys(limits.data.plans) : [];
  const quarantined = quarantine.data?.quarantined ?? [];
  return (
    <>
      {done && <Notice tone="positive">{done}</Notice>}
      <Card level={2} title={o("plans")} data-testid="shop-plans">
        <p className="platform-muted">{o("plansHint")}</p>
        <ResourceState
          loading={limits.loading || quotas.loading}
          error={limits.error || quotas.error}
          hasData={!!limits.data && !!quotas.data}
          onRetry={() => {
            limits.reload();
            quotas.reload();
          }}
        />
        {limits.data && (
          <>
            <div className="platform-filters">
              <Field label={o("plan")}>
                <Select value={plan} onChange={(e) => setPlan(e.target.value)}>
                  {plans.map((p) => (
                    <option key={p} value={p}>
                      {p}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label={o("overrideExpires")}>
                <TextInput
                  type="datetime-local"
                  value={expires}
                  onChange={(e) => setExpires(e.target.value)}
                />
              </Field>
              <Badge tone="neutral">{`${o("mode")}: ${limits.data.mode}`}</Badge>
            </div>
            {limits.data.overridesExpired && (
              <Notice tone="warning">{o("overrideExpired")}</Notice>
            )}
            {!expires && <p className="platform-muted">{o("noExpiry")}</p>}
            <div className="platform-table-scroll">
              <table className="platform-table" data-testid="rate-table">
                <thead>
                  <tr>
                    <th>{o("surface")}</th>
                    {fields.map(([f, w]) => (
                      <th key={f}>{o(w)}</th>
                    ))}
                  </tr>
                </thead>
                <tbody>
                  {surfaces.map(([s, w]) => (
                    <tr key={s}>
                      <td>{o(w)}</td>
                      {fields.map(([f, label]) => (
                        <td key={f}>
                          <TextInput
                            inputMode="decimal"
                            aria-label={`${o(w)} ${o(label)} ${o("override")}`}
                            placeholder={String(
                              limits.data!.plans[plan]?.[s]?.[f] ?? "",
                            )}
                            value={overrides[s]?.[f] ?? ""}
                            onChange={(e) =>
                              setOverrides({
                                ...overrides,
                                [s]: { ...overrides[s], [f]: e.target.value },
                              })
                            }
                          />
                          <small className="platform-muted">
                            {`${o("effective")}: ${limits.data!.effective[s][f]}`}
                          </small>
                        </td>
                      ))}
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </>
        )}
        {quotas.data && (
          <div className="platform-filters">
            <Field
              label={o("dailyAi")}
              hint={`${o("usedToday")}: ${number(quotas.data.usedToday)}`}
            >
              <TextInput
                inputMode="numeric"
                value={dailyAi}
                onChange={(e) => setDailyAi(e.target.value)}
              />
            </Field>
            <Field
              label={o("importRows")}
              hint={o("inheritDefault", {
                value: number(quotas.data.defaultImportRows),
              })}
            >
              <TextInput
                inputMode="numeric"
                value={importRows}
                placeholder={String(quotas.data.defaultImportRows)}
                onChange={(e) => setImportRows(e.target.value)}
              />
            </Field>
          </div>
        )}
        {limits.data && quotas.data && (
          <Button
            tone="primary"
            data-testid="save-limits"
            onClick={() =>
              ask("saveLimits", async (c) => {
                await saveLimits(c, {
                  plan,
                  overrides: fromText(overrides),
                  overridesExpireAt: localToInstant(expires),
                });
                await request(
                  token,
                  `/api/platform/shops/${shop}/quotas`,
                  {
                    dailyAi: Number(dailyAi),
                    importRows: importRows.trim() ? Number(importRows) : null,
                    revision: quotas.data!.revision,
                    reason: c.reason,
                  },
                  "PUT",
                );
                limits.reload();
                quotas.reload();
                return o("saved");
              })
            }
          >
            {o("saveLimits")}
          </Button>
        )}
      </Card>
      <Card level={2} title={o("cacheControls")}>
        <p className="platform-muted">{o("cacheControlsHint")}</p>
        <div className="platform-filters">
          <Field label={o("purgeScope")}>
            <Select
              value={scope}
              data-testid="purge-scope"
              onChange={(e) => {
                setScope(e.target.value);
                setTarget("");
              }}
            >
              {scopes.map(([k, w]) => (
                <option key={k} value={k}>
                  {o(w)}
                </option>
              ))}
            </Select>
          </Field>
          {(scope === "channel" || scope === "product") && (
            <Field label={o(scope === "channel" ? "channelId" : "productId")}>
              <TextInput
                value={target}
                onChange={(e) => setTarget(e.target.value)}
              />
            </Field>
          )}
          <Button
            data-testid="purge"
            disabled={
              (scope === "channel" || scope === "product") && !target.trim()
            }
            onClick={() =>
              ask("purge", async (c) => {
                await request(
                  token,
                  `/api/platform/shops/${shop}/cache/purge`,
                  {
                    scope,
                    ...(target.trim() ? { id: target.trim() } : {}),
                    ...c,
                  },
                );
                return o("purged");
              })
            }
          >
            {o("purge")}
          </Button>
        </div>
      </Card>
      <Card level={2} title={o("incident")}>
        <p className="platform-muted">{o("incidentHint")}</p>
        {limits.data && (
          <div className="platform-filters">
            <Field label={o("throttleFor")}>
              <Select
                value={throttleHours}
                onChange={(e) => setThrottleHours(Number(e.target.value))}
              >
                {[1, 4, 24, 72].map((h) => (
                  <option key={h} value={h}>
                    {o("hours", { count: h })}
                  </option>
                ))}
              </Select>
            </Field>
            <Field label={o("throttleShare")}>
              <Select
                value={throttlePercent}
                onChange={(e) => setThrottlePercent(Number(e.target.value))}
              >
                {[50, 25, 10, 1].map((p) => (
                  <option key={p} value={p}>
                    {o("percent", { count: p })}
                  </option>
                ))}
              </Select>
            </Field>
            <Button
              tone="danger"
              data-testid="throttle"
              onClick={() =>
                ask("throttle", async (c) => {
                  const base = limits.data!.plans[limits.data!.plan];
                  await saveLimits(c, {
                    plan: limits.data!.plan,
                    overrides: throttleOverrides(base, throttlePercent),
                    overridesExpireAt: new Date(
                      Date.now() + throttleHours * 3_600_000,
                    ).toISOString(),
                  });
                  limits.reload();
                  return o("throttleApplied");
                })
              }
            >
              {o("throttle")}
            </Button>
          </div>
        )}
        <h3 className="platform-section-title">{o("quarantine")}</h3>
        <ResourceState
          loading={quarantine.loading}
          error={quarantine.error}
          hasData={!!quarantine.data}
          onRetry={quarantine.reload}
        />
        {quarantine.data &&
          (quarantined.length ? (
            <>
              <div className="platform-table-scroll">
                <table
                  className="platform-table"
                  data-testid="quarantine-table"
                >
                  <thead>
                    <tr>
                      <th>{o("event")}</th>
                      <th>{o("kind")}</th>
                      <th>{o("lane")}</th>
                      <th>{o("attempts")}</th>
                      <th>{o("started")}</th>
                      <th />
                    </tr>
                  </thead>
                  <tbody>
                    {quarantined.map((e) => (
                      <tr key={`${e.eventId}-${e.subscriber ?? ""}`}>
                        <td>{e.eventId}</td>
                        <td>
                          <code>{e.kind}</code>
                        </td>
                        <td>{e.subscriber ?? "—"}</td>
                        <td>{e.attempts}</td>
                        <td>{date(e.quarantinedAt ?? e.createdAt)}</td>
                        <td>
                          <Button
                            size="sm"
                            onClick={() =>
                              ask("replay", async () => {
                                await request(
                                  token,
                                  `/api/platform/outbox/${shop}/${e.eventId}/replay`,
                                  {},
                                );
                                quarantine.reload();
                                return o("replayed", { count: 1 });
                              })
                            }
                          >
                            {o("replay")}
                          </Button>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
              <Button
                tone="danger"
                data-testid="replay-all"
                onClick={() =>
                  ask("replayAll", async (c) => {
                    const r = await request<{
                      released: number;
                      more: boolean;
                    }>(token, `/api/platform/outbox/${shop}/replay`, c);
                    quarantine.reload();
                    return `${o("replayed", { count: r.released })}${r.more ? ` ${o("replayMore")}` : ""}`;
                  })
                }
              >
                {o("replayAll")}
              </Button>
            </>
          ) : (
            <EmptyState title={o("noQuarantine")} />
          ))}
      </Card>
      {pending && (
        <ConfirmAction
          action={o(pending.action)}
          shop={shop}
          error={failure}
          onConfirm={confirm}
          onClose={() => {
            setPending(undefined);
            setFailure("");
          }}
        />
      )}
    </>
  );
}
