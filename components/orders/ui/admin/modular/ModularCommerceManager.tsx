/** Modular commerce operator console: TaskSpec surface generation, model composition, live PostgreSQL operations, design preview and release checks. */
import { TaskCollection } from "@veyndo/ui-patterns";
import type { Surface } from "@veyndo/ui-headless";
import { taskDispatch } from "../../../../../frontend/src/kit/storefront";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import { useMemo, useState } from "react";
import { Button, Notice, TextInput } from "../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import {
  useModularText,
  type ChannelOptionId,
  type ProfileOptionId,
} from "./modular-i18n";

const CHANNELS: ChannelOptionId[] = ["storefront", "admin", "agent", "embed"];

type DiscoverView = {
  tools: Array<{ name: string; description: string }>;
};

type DesignView = {
  directions: Array<{
    id: string;
    label: string;
    rhythm: string;
    tokens: { displayFont: string; contrastRatioBody: number };
  }>;
  audits: Array<{ passed: boolean; openDecisions: string[] }>;
};

type OverviewData = {
  models: Array<{ modelId: string; version: string; compiledDigest: string }>;
  agreements: Array<{
    agreementId: string;
    modelId: string;
    modelVersion: string;
    status: string;
    openObligations: number;
  }>;
  pools: Array<{ resourceKey: string; totalCapacity: number; unit: string }>;
  entitlements: Array<{
    id: string;
    orderId: string;
    subjectId: string;
    holderId: string;
    state: string;
    usedCount: number;
    maxUses?: number | null;
  }>;
  rentals: Array<{
    id: string;
    orderId: string;
    resourceKey: string;
    state: string;
    depositMinor: number;
  }>;
  splits: Array<{
    orderId: string;
    currency: string;
    grossMinor: number;
    releasedParties: unknown[];
  }>;
  periodRatings: Array<{
    subscriptionId: string;
    periodKey: string;
    totalUnits: number;
    totalMinor: number;
    currency: string;
  }>;
};

export default function ModularCommerceManager({
  request,
}: {
  request: RequestFn;
  headers?: Record<string, string>;
}) {
  const { m, locale, profileName, channelName } = useModularText();
  const [selection, setProfile] = useState("");
  const [channel, setChannel] = useState<ChannelOptionId>("admin");
  const [keyword, setKeyword] = useState("commerce");
  const [brandName, setBrandName] = useState("");
  const [capacity, setCapacity] = useState("");
  const [resourceKey, setResourceKey] = useState("");
  const [unit, setUnit] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [summary, setSummary] = useState("");
  const [tasks, setTasks] = useState<Surface | null>(null);
  const [tools, setTools] = useState<DiscoverView | null>(null);
  const [design, setDesign] = useState<DesignView | null>(null);
  const [customJson, setCustomJson] = useState("");
  const { data: overview, refetch: loadOverview } = useRead<OverviewData>(
    request,
    "/api/merchant/commerce/overview",
  );
  const list = useRead<{ models: { id: string; title: string }[] }>(
    request,
    "/store-api/commerce/models",
    { version: overview?.models.length },
  );
  const models = list.data?.models ?? [];
  const profile = models.some((item) => item.id === selection)
    ? selection
    : (models[0]?.id ?? "");
  const dispatch = useMemo(
    () =>
      tasks &&
      taskDispatch(tasks, async (body) => {
        const result = await request(
          "/api/merchant/commerce/tasks/invoke",
          body,
        );
        if (result?.status === "ok") void loadOverview();
        return result;
      }),
    [tasks, request, loadOverview],
  );

  async function run<T>(fn: () => Promise<T>, onOk: (val: T) => void) {
    setBusy(true);
    setError("");
    try {
      const val = await fn();
      onOk(val);
      void loadOverview();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="studio-page workbench operations">
      <div className="page-intro">
        <h1>{m("title")}</h1>
        <p>{m("subtitle")}</p>
      </div>

      {error && <Notice tone="danger">{error}</Notice>}
      {summary && <Notice tone="neutral">{summary}</Notice>}

      <section className="panel" aria-label={m("profileLabel")}>
        <div className="field-row">
          <label>
            <span>{m("profileLabel")}</span>
            <select
              value={profile}
              onChange={(e) => {
                setProfile(e.target.value);
                setTasks(null);
                setDesign(null);
              }}
            >
              {models.map(({ id, title }) => (
                <option key={id} value={id}>
                  {profileName(id as ProfileOptionId) ?? title}
                </option>
              ))}
            </select>
          </label>
          <label>
            <span>{m("channelLabel")}</span>
            <select
              value={channel}
              onChange={(e) => {
                setChannel(e.target.value as ChannelOptionId);
                setTasks(null);
              }}
            >
              {CHANNELS.map((ch) => (
                <option key={ch} value={ch}>
                  {channelName(ch)}
                </option>
              ))}
            </select>
          </label>
          <Button
            type="button"
            tone="primary"
            disabled={busy || !profile}
            onClick={() =>
              run(
                () =>
                  request(
                    `/api/merchant/commerce/tasks/${encodeURIComponent(profile)}/${encodeURIComponent(channel)}`,
                  ) as Promise<Surface>,
                (plan) => {
                  if (!plan.missingBindings.length) setTasks(plan);
                  setSummary(
                    `${plan.profileId} · ${plan.channel} (${plan.tasks.length})`,
                  );
                },
              )
            }
          >
            {busy ? m("statusBusy") : m("loadTasks")}
          </Button>
          <Button
            type="button"
            tone="secondary"
            disabled={busy}
            onClick={() =>
              run(
                () =>
                  request("/api/merchant/commerce/release/status") as Promise<{
                    operationsCount: number;
                    modulesCount: number;
                  }>,
                (rel) =>
                  setSummary(`${rel.operationsCount} / ${rel.modulesCount}`),
              )
            }
          >
            {m("checkRelease")}
          </Button>
        </div>

        <div className="field-row">
          <label>
            <span>{m("searchQueryLabel")}</span>
            <TextInput
              value={keyword}
              onChange={(e) => setKeyword(e.target.value)}
            />
          </label>
          <Button
            type="button"
            tone="secondary"
            disabled={busy}
            onClick={() =>
              run(
                () =>
                  request(
                    `/api/merchant/commerce/tools/discover?q=${encodeURIComponent(keyword)}`,
                  ) as Promise<DiscoverView>,
                (res) => setTools(res),
              )
            }
          >
            {m("discoverTools")}
          </Button>
          <label>
            <span>{m("brandLabel")}</span>
            <TextInput
              value={brandName}
              onChange={(e) => setBrandName(e.target.value)}
            />
          </label>
          <Button
            type="button"
            tone="secondary"
            disabled={busy || !brandName.trim() || !profile}
            onClick={() =>
              run(
                () =>
                  request("/api/merchant/commerce/design/plan", {
                    profileId: profile,
                    brandName,
                  }) as Promise<DesignView>,
                (res) => setDesign(res),
              )
            }
          >
            {m("previewDesign")}
          </Button>
        </div>
      </section>

      <section className="panel" aria-label={m("opsHeading")}>
        <h2>{m("opsHeading")}</h2>
        <div className="field-row">
          <label>
            <span>{m("resourceKey")}</span>
            <TextInput
              value={resourceKey}
              onChange={(e) => setResourceKey(e.target.value)}
            />
          </label>
          <label>
            <span>{m("capacityCount")}</span>
            <TextInput
              type="number"
              value={capacity}
              onChange={(e) => setCapacity(e.target.value)}
            />
          </label>
          <label>
            <span>{m("unit")}</span>
            <TextInput
              value={unit}
              onChange={(event) => setUnit(event.target.value)}
            />
          </label>
          <Button
            type="button"
            tone="secondary"
            disabled={
              busy ||
              !unit.trim() ||
              !resourceKey.trim() ||
              !Number.isSafeInteger(Number(capacity)) ||
              Number(capacity) < 1
            }
            onClick={() =>
              run(
                () =>
                  request("/api/merchant/commerce/capacity/pools", {
                    resourceKey,
                    totalCapacity: Number(capacity),
                    unit,
                  }),
                () => setSummary(`${resourceKey} (${capacity})`),
              )
            }
          >
            {m("savePool")}
          </Button>
        </div>

        <div className="field-row">
          <Button
            type="button"
            disabled={busy}
            onClick={() =>
              run(
                () => loadOverview(),
                (ov) => {
                  if (!ov) return;
                  setSummary(
                    `${ov.models.length} / ${ov.agreements.length} / ${ov.pools.length}`,
                  );
                },
              )
            }
          >
            {m("overviewRefresh")}
          </Button>
        </div>
      </section>

      <section className="panel" aria-label={m("customJsonHeading")}>
        <h2>{m("customJsonHeading")}</h2>
        <div className="field-row">
          <label style={{ width: "100%" }}>
            <span>{m("customJsonLabel")}</span>
            <textarea
              rows={8}
              value={customJson}
              onChange={(e) => setCustomJson(e.target.value)}
              style={{ width: "100%", fontFamily: "monospace" }}
            />
          </label>
        </div>
        <div className="field-row">
          <Button
            type="button"
            tone="secondary"
            disabled={busy}
            onClick={() =>
              run(
                async () => {
                  let parsed: unknown;
                  try {
                    parsed = JSON.parse(customJson);
                  } catch {
                    throw new Error(m("invalidJsonErr"));
                  }
                  return (await request(
                    "/api/merchant/commerce/models/compile",
                    parsed,
                  )) as {
                    rootId: string;
                    digest: string;
                  };
                },
                (compiled) =>
                  setSummary(
                    `${compiled.rootId} · ${compiled.digest.slice(0, 12)}`,
                  ),
              )
            }
          >
            {m("compileCustomBtn")}
          </Button>
        </div>
      </section>

      {overview && (
        <section className="panel" aria-label={m("overviewHeading")}>
          <h2>{m("overviewHeading")}</h2>
          {overview.models.length > 0 && (
            <>
              <h3>{m("modelsHeading")}</h3>
              <ul>
                {overview.models.map((mod) => (
                  <li key={`${mod.modelId}@${mod.version}`}>
                    <strong>{mod.modelId}</strong>@{mod.version} ·{" "}
                    <code>{mod.compiledDigest.slice(0, 12)}</code>{" "}
                    <Button
                      type="button"
                      tone="secondary"
                      onClick={() => {
                        setProfile(mod.modelId);
                        setTasks(null);
                        setDesign(null);
                      }}
                    >
                      {m("selectRowBtn")}
                    </Button>
                  </li>
                ))}
              </ul>
            </>
          )}
          {overview.agreements.length > 0 && (
            <>
              <h3>{m("agreementsHeading")}</h3>
              <ul>
                {overview.agreements.map((agr) => (
                  <li key={agr.agreementId}>
                    <strong>{agr.agreementId}</strong> · {agr.modelId}@
                    {agr.modelVersion} · {agr.status} ({agr.openObligations})
                  </li>
                ))}
              </ul>
            </>
          )}
          {overview.pools.length > 0 && (
            <>
              <h3>{m("poolsHeading")}</h3>
              <ul>
                {overview.pools.map((pool) => (
                  <li key={pool.resourceKey}>
                    <strong>{pool.resourceKey}</strong> · {pool.totalCapacity} (
                    {pool.unit}){" "}
                    <Button
                      type="button"
                      tone="secondary"
                      onClick={() => {
                        setResourceKey(pool.resourceKey);
                        setCapacity(String(pool.totalCapacity));
                        setUnit(pool.unit);
                      }}
                    >
                      {m("selectRowBtn")}
                    </Button>
                  </li>
                ))}
              </ul>
            </>
          )}
          {(overview.entitlements.length > 0 ||
            overview.rentals.length > 0) && (
            <>
              <h3>{m("entitlementsHeading")}</h3>
              <ul>
                {overview.entitlements.map((ent) => (
                  <li key={ent.id}>
                    <strong>{ent.subjectId}</strong> · {ent.orderId} (
                    {ent.state}) · {ent.usedCount}/{ent.maxUses ?? "∞"}{" "}
                  </li>
                ))}
                {overview.rentals.map((rent) => (
                  <li key={rent.id}>
                    <strong>{rent.resourceKey}</strong> · {rent.orderId} (
                    {rent.state} · {rent.depositMinor}){" "}
                  </li>
                ))}
              </ul>
            </>
          )}
          {(overview.splits.length > 0 ||
            overview.periodRatings.length > 0) && (
            <>
              <h3>{m("splitsHeading")}</h3>
              <ul>
                {overview.splits.map((sp) => (
                  <li key={sp.orderId}>
                    <strong>{sp.orderId}</strong> · {sp.grossMinor}{" "}
                    {sp.currency} ({sp.releasedParties.length}){" "}
                  </li>
                ))}
                {overview.periodRatings.map((rt) => (
                  <li key={`${rt.subscriptionId}:${rt.periodKey}`}>
                    <strong>{rt.subscriptionId}</strong> · {rt.periodKey} ·{" "}
                    {rt.totalUnits} → {rt.totalMinor} {rt.currency}{" "}
                  </li>
                ))}
              </ul>
            </>
          )}
        </section>
      )}

      {tasks &&
        dispatch &&
        tasks.profileId === profile &&
        tasks.channel === channel && (
          <section className="panel" aria-label={m("tasksHeading")}>
            <h2>{m("tasksHeading")}</h2>
            <TaskCollection
              key={JSON.stringify([profile, channel])}
              surface={tasks}
              dispatch={dispatch}
              locale={locale}
            />
          </section>
        )}

      {tools && (
        <section className="panel" aria-label={m("toolsHeading")}>
          <h2>{m("toolsHeading")}</h2>
          <ul>
            {tools.tools.map((tool) => (
              <li key={tool.name}>
                <code>{tool.name}</code>
              </li>
            ))}
          </ul>
        </section>
      )}

      {design && (
        <section className="panel" aria-label={m("designHeading")}>
          <h2>{m("designHeading")}</h2>
          <ul>
            {design.directions.map((dir) => (
              <li key={dir.id}>
                <strong>{dir.label}</strong> ({dir.rhythm} ·{" "}
                {dir.tokens.displayFont})
              </li>
            ))}
          </ul>
        </section>
      )}
    </div>
  );
}
