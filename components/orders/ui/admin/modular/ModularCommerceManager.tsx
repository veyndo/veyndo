/** Modular commerce operator console: TaskSpec surface generation, model composition, live PostgreSQL operations, design preview and release checks. */
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { Button, Notice, TextInput } from "../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import {
  ControlledWorkspaceRenderer,
  derivePatternsFromTasks,
  TrustedHostShell,
  type StudioProposal,
} from "../../../../../frontend/src/shared/glass";
import {
  useModularText,
  type ChannelOptionId,
  type ProfileOptionId,
} from "./modular-i18n";
import {
  DynamicModelWorkspace,
  type DynamicModelSummary,
} from "./DynamicModelWorkspace";
import { overviewCounts, type OverviewData } from "./business-overview";

const PROFILES: ProfileOptionId[] = [
  "physical-goods",
  "digital-access",
  "rental",
  "subscription",
  "usage-billing",
  "combined-messdienst",
  "booking-capacity",
  "services",
  "membership-access",
  "b2b-contract",
  "negotiated-deal",
  "marketplace",
];

const CHANNELS: ChannelOptionId[] = ["storefront", "admin", "agent", "embed"];

type TaskPlanView = {
  profileId: string;
  channel: string;
  tasks: Array<{
    id: string;
    module?: string;
    pattern?: string;
    capability?: string;
    goal?: string;
    state?: string;
    actions?: Array<{ id: string; operation: string }>;
  }>;
};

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

const DEFAULT_CUSTOM_MODEL = JSON.stringify(
  {
    rootId: "nordmess-custom",
    versionReq: "^1.0.0",
    definitions: [
      {
        id: "nordmess-metering-sub",
        version: "1.0.0",
        parameters: {},
        entries: [
          {
            kind: "capability",
            entryId: "metering",
            capability: "pricing.metering",
            version: "^1.0.0",
          },
        ],
        exports: ["metering"],
      },
      {
        id: "nordmess-custom",
        version: "1.0.0",
        parameters: {},
        entries: [
          {
            kind: "capability",
            entryId: "fulfilment",
            capability: "orders.fulfilment",
            version: "^1.0.0",
          },
          {
            kind: "sub_model",
            instanceId: "usage",
            modelId: "nordmess-metering-sub",
            version: "^1.0.0",
            bindings: {},
          },
        ],
        exports: ["fulfilment", "usage.metering"],
      },
    ],
  },
  null,
  2,
);

const TARIFF_FIELDS = [
  "tariffUnit",
  "tariffBase",
  "tariffIncluded",
  "tariffPrice",
  "tariffCap",
] as const;
type TariffDraft = Partial<Record<(typeof TARIFF_FIELDS)[number], string>>;

/** The tariff to publish for a usage line, or nothing while no field is filled. The server checks what it states. */
function publishedTariff(draft?: TariffDraft) {
  const stated = (field: (typeof TARIFF_FIELDS)[number]) =>
    draft?.[field]?.trim() || undefined;
  if (!TARIFF_FIELDS.some(stated)) return undefined;
  const amount = (field: (typeof TARIFF_FIELDS)[number]) => {
    const value = stated(field);
    return value === undefined ? undefined : Number(value);
  };
  return {
    unit: stated("tariffUnit"),
    baseMinor: amount("tariffBase"),
    includedUnits: amount("tariffIncluded"),
    minorPerUnit: amount("tariffPrice"),
    capMinor: amount("tariffCap"),
  };
}

export default function ModularCommerceManager({
  request,
  headers,
  onStudioProposal,
  focusedModelId,
  selectBusinessModel,
  activeModels,
}: {
  request: RequestFn;
  /** The saved choice of business models, rendered from the published ones. */
  activeModels?: (published: DynamicModelSummary[]) => ReactNode;
  headers?: Record<string, string>;
  focusedModelId?: string;
  selectBusinessModel?: (id: string, reload?: boolean) => void;
  onStudioProposal?: (proposal: StudioProposal) => void;
}) {
  const { m, profileName, channelName } = useModularText();
  const [profile, setProfile] = useState<string>(
    focusedModelId ?? "combined-messdienst",
  );
  const [selection, setSelection] = useState<string[]>([]);
  const [compositionId, setCompositionId] = useState("");
  const [compositionVersion, setCompositionVersion] = useState("1.0.0");
  function focusModel(id: string, reload = false) {
    setProfile(id);
    setTasks(null);
    setDesign(null);
    selectBusinessModel?.(id, reload);
  }
  const [channel, setChannel] = useState<ChannelOptionId>("storefront");
  const [keyword, setKeyword] = useState("commerce");
  const [brandName, setBrandName] = useState("NordMess");
  const [resourceKey, setResourceKey] = useState("sensor-kit");
  const [capacity, setCapacity] = useState("4");
  const [orderId, setOrderId] = useState("ord-1");
  const [subId, setSubId] = useState("sub-1");
  const [meterQty, setMeterQty] = useState("150");
  const [meterUnit, setMeterUnit] = useState("unit");
  const [meterPeriod, setMeterPeriod] = useState(() =>
    new Date().toISOString().slice(0, 7),
  );
  const [subCapability, setSubCapability] = useState("pricing.metering");
  const [subjectKey, setSubjectKey] = useState("portal-pro");
  const [partnerId, setPartnerId] = useState("partner-installer");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [summary, setSummary] = useState("");
  const [tasks, setTasks] = useState<TaskPlanView | null>(null);
  const [tools, setTools] = useState<DiscoverView | null>(null);
  const [design, setDesign] = useState<DesignView | null>(null);
  const [overview, setOverview] = useState<OverviewData | null>(null);
  const [loadError, setLoadError] = useState("");
  const [modelsList, setModelsList] = useState<DynamicModelSummary[]>([]);
  const [customJson, setCustomJson] = useState(DEFAULT_CUSTOM_MODEL);

  const loadOverview = useCallback(async () => {
    const failures: string[] = [];
    const failed = (e: unknown) =>
      failures.push(e instanceof Error ? e.message : String(e));
    try {
      const ov = (await request("/api/merchant/commerce/overview")) as
        OverviewData | undefined;
      if (ov && typeof ov === "object" && Array.isArray(ov.models)) {
        setOverview(ov);
      }
    } catch (e) {
      setOverview(null);
      failed(e);
    }
    try {
      const payload = (await request("/store-api/commerce/models")) as
        { models?: DynamicModelSummary[] } | undefined;
      if (Array.isArray(payload?.models)) {
        setModelsList(payload.models);
      }
    } catch (e) {
      failed(e);
    }
    setLoadError([...new Set(failures)].join(" "));
  }, [request]);

  useEffect(() => {
    void loadOverview();
  }, [loadOverview]);

  const mcpArgsForOperation = (op: string): Record<string, unknown> => {
    switch (op) {
      case "catalog.search":
      case "merchant.products":
        return { limit: 5 };
      case "commerce.capacity.reserve":
        return { resourceKey, startsAt: 9000, endsAt: 9720, quantity: 1 };
      case "commerce.capacity.release":
        return { id: "alloc-1" };
      case "commerce.metering.record":
        return {
          subscriptionId: subId,
          externalEventId: `adm-task-${Date.now()}`,
          source: "studio-task",
          meterUnit,
          quantity: Math.max(0, Number.parseInt(meterQty, 10) || 1),
          periodKey: meterPeriod,
        };
      case "commerce.metering.rate":
        return { subscriptionId: subId, periodKey: meterPeriod };
      case "commerce.entitlements.grant":
        return {
          orderId,
          subjectId: subjectKey,
          holderId: orderId,
          paid: true,
          maxUses: 5,
        };
      case "commerce.reconcile":
        return { orderId, openBalanceMinor: 0 };
      case "commerce.splits.record":
        return {
          orderId,
          split: {
            currency: "EUR",
            currencyScale: 2,
            grossMinor: 10000,
            shares: [
              {
                partyId: partnerId,
                role: "service",
                obligationId: "ob-svc",
                shareMinor: 2500,
                providerVerified: true,
              },
              {
                partyId: "platform",
                role: "executor",
                obligationId: "ob-main",
                shareMinor: 7500,
                providerVerified: true,
              },
            ],
          },
        };
      case "commerce.splits.release":
        return { orderId, partyId: partnerId, revision: 1 };
      default:
        return {};
    }
  };

  const [bindings, setBindings] = useState<Record<string, string>>({});
  const [priceProducts, setPriceProducts] = useState<Record<string, string>>(
    {},
  );
  const [tariffs, setTariffs] = useState<Record<string, TariffDraft>>({});
  const modelLines = (id: string) =>
    modelsList.find((m) => m.id === id)?.offerPlan?.lines ?? [];
  const capacityLines = (id: string) =>
    modelsList
      .find((model) => model.id === id)
      ?.offerPlan?.lines?.filter((l) => l.resourceType === "capacity_window") ??
    [];
  const composition = {
    rootId: compositionId,
    versionReq: "=" + compositionVersion,
    definitions: [],
    composeProfiles: selection.map((id) => ({
      id,
      version: modelsList.find((m) => m.id === id)?.version,
      products: Object.fromEntries(
        modelLines(id).flatMap((line) => {
          const product = priceProducts[id + ":" + line.lineId]?.trim();
          return product ? [[line.lineId, product]] : [];
        }),
      ),
      tariffs: Object.fromEntries(
        modelLines(id).flatMap((line) => {
          const tariff = publishedTariff(tariffs[id + ":" + line.lineId]);
          return tariff ? [[line.lineId, tariff]] : [];
        }),
      ),
      resources: capacityLines(id).flatMap((line) => {
        const resourceKey = bindings[id + ":" + line.lineId]?.trim();
        return resourceKey ? [{ lineId: line.lineId, resourceKey }] : [];
      }),
    })),
  };
  const compositionKey = JSON.stringify(composition);
  type Review = { reviewedDigest: string; surfaces: TaskPlanView[] };
  const [review, setReview] = useState<{ key: string; data: Review }>();
  const preview = review?.key === compositionKey ? review.data : undefined;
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
      {loadError && (
        <Notice
          tone="danger"
          title={m("overviewFailed")}
          action={
            <Button type="button" onClick={() => void loadOverview()}>
              {m("retry")}
            </Button>
          }
        >
          {loadError}
        </Notice>
      )}
      {activeModels?.(modelsList)}

      <section className="panel" aria-label={m("profileLabel")}>
        <div className="field-row">
          <label>
            <span>{m("profileLabel")}</span>
            <select
              value={profile}
              onChange={(e) => focusModel(e.target.value)}
            >
              {PROFILES.map((id) => (
                <option key={id} value={id}>
                  {profileName(id)}
                </option>
              ))}
              {Array.from(
                new Set([
                  ...modelsList.map((m) => m.id),
                  ...(overview?.models ?? []).map((m) => m.modelId),
                ]),
              )
                .filter((id) => !PROFILES.includes(id as ProfileOptionId))
                .map((id) => (
                  <option key={id} value={id}>
                    {id}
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
            disabled={busy}
            onClick={() =>
              run(
                () =>
                  request(
                    `/api/merchant/commerce/tasks/${encodeURIComponent(profile)}/${encodeURIComponent(channel)}` as never,
                  ) as Promise<TaskPlanView>,
                (plan) => {
                  setTasks(plan);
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
                async () => {
                  const compiled = (await request(
                    "/api/merchant/commerce/models/compile",
                    {
                      rootId: profile,
                      versionReq: "^1.0.0",
                      definitions: [
                        {
                          id: `${profile}-sub`,
                          version: "1.0.0",
                          parameters: {},
                          entries: [
                            {
                              kind: "capability",
                              entryId: "linked",
                              capability: subCapability,
                              version: "^1.0.0",
                            },
                          ],
                          exports: ["linked"],
                        },
                        {
                          id: profile,
                          version: "1.0.0",
                          parameters: {},
                          entries: [
                            {
                              kind: "capability",
                              entryId: "core",
                              capability: "orders.fulfilment",
                              version: "^1.0.0",
                            },
                            {
                              kind: "sub_model",
                              instanceId: "sub",
                              modelId: `${profile}-sub`,
                              version: "^1.0.0",
                              bindings: {},
                            },
                          ],
                          exports: ["core", "sub.linked"],
                        },
                      ],
                    },
                  )) as { digest: string };
                  await request("/api/merchant/commerce/agreements", {
                    agreementId: `agr-${profile}-${Date.now()}`,
                    modelId: profile,
                    modelVersion: "1.0.0",
                    compiledDigest: compiled.digest,
                    providers: { [subCapability]: "1.0.0" },
                    obligations: [{ id: "ob-1", kind: "entitlement" }],
                    openObligations: 1,
                  });
                  return compiled;
                },
                (compiled) =>
                  setSummary(
                    `${profile} + ${subCapability} · ${compiled.digest.slice(0, 12)}`,
                  ),
              )
            }
          >
            {m("compileDemoModel")}
          </Button>
          <label>
            <span>{m("subModelLabel")}</span>
            <TextInput
              value={subCapability}
              onChange={(e) => setSubCapability(e.target.value)}
            />
          </label>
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
                    `/api/merchant/commerce/tools/discover?q=${encodeURIComponent(keyword)}` as never,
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
            disabled={busy}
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
          <Button
            type="button"
            tone="secondary"
            disabled={busy}
            onClick={() =>
              run(
                () =>
                  request("/api/merchant/commerce/capacity/pools", {
                    resourceKey,
                    totalCapacity: Math.max(
                      1,
                      Number.parseInt(capacity, 10) || 1,
                    ),
                    unit: "unit",
                  }),
                () => setSummary(`${resourceKey} (${capacity})`),
              )
            }
          >
            {m("savePool")}
          </Button>
        </div>

        <div className="field-row">
          <label>
            <span>{m("meterSubLabel")}</span>
            <TextInput
              value={subId}
              onChange={(e) => setSubId(e.target.value)}
            />
          </label>
          <label>
            <span>{m("meterQtyLabel")}</span>
            <TextInput
              type="number"
              value={meterQty}
              onChange={(e) => setMeterQty(e.target.value)}
            />
          </label>
          <label>
            <span>{m("meterUnitLabel")}</span>
            <TextInput
              value={meterUnit}
              onChange={(e) => setMeterUnit(e.target.value)}
            />
          </label>
          <label>
            <span>{m("meterPeriodLabel")}</span>
            <TextInput
              value={meterPeriod}
              onChange={(e) => setMeterPeriod(e.target.value)}
            />
          </label>
          <Button
            type="button"
            tone="secondary"
            disabled={busy}
            onClick={() =>
              run(
                async () => {
                  const qty = Math.max(0, Number.parseInt(meterQty, 10) || 0);
                  await request("/api/merchant/commerce/metering/record", {
                    subscriptionId: subId,
                    externalEventId: `adm-${Date.now()}`,
                    source: "admin-console",
                    meterUnit,
                    quantity: qty,
                    periodKey: meterPeriod,
                  });
                  return (await request(
                    "/api/merchant/commerce/metering/rate",
                    { subscriptionId: subId, periodKey: meterPeriod },
                  )) as { totalUnits: number; rated: { totalMinor: number } };
                },
                (rated) =>
                  setSummary(
                    `${subId}: ${rated.rated.totalMinor} (${rated.totalUnits})`,
                  ),
              )
            }
          >
            {m("recordAndRate")}
          </Button>
        </div>

        <div className="field-row">
          <label>
            <span>{m("orderIdLabel")}</span>
            <TextInput
              value={orderId}
              onChange={(e) => setOrderId(e.target.value)}
            />
          </label>
          <label>
            <span>{m("subjectLabel")}</span>
            <TextInput
              value={subjectKey}
              onChange={(e) => setSubjectKey(e.target.value)}
            />
          </label>
          <Button
            type="button"
            tone="secondary"
            disabled={busy}
            onClick={() =>
              run(
                () =>
                  request("/api/merchant/commerce/entitlements", {
                    orderId,
                    subjectId: subjectKey,
                    holderId: orderId,
                    paid: true,
                    maxUses: 5,
                  }) as Promise<{ id: string; state: string }>,
                (ent) => setSummary(`${ent.id} (${ent.state})`),
              )
            }
          >
            {m("grantEntitlementBtn")}
          </Button>
          <Button
            type="button"
            tone="secondary"
            disabled={busy}
            onClick={() =>
              run(
                async () => {
                  const created = (await request(
                    "/api/merchant/commerce/rentals",
                    {
                      orderId,
                      resourceKey,
                      depositMinor: 5000,
                    },
                  )) as { id: string; revision: number };
                  return (await request(
                    "/api/merchant/commerce/rentals/transition",
                    {
                      id: created.id,
                      action: "handover",
                      revision: created.revision,
                    },
                  )) as { rental: { id: string; state: string } };
                },
                (res) => setSummary(`${res.rental.id} (${res.rental.state})`),
              )
            }
          >
            {m("createRentalBtn")}
          </Button>
          <label>
            <span>{m("partnerLabel")}</span>
            <TextInput
              value={partnerId}
              onChange={(e) => setPartnerId(e.target.value)}
            />
          </label>
          <Button
            type="button"
            tone="secondary"
            disabled={busy}
            onClick={() =>
              run(
                async () => {
                  const split = (await request(
                    "/api/merchant/commerce/splits",
                    {
                      orderId,
                      split: {
                        currency: "EUR",
                        currencyScale: 2,
                        grossMinor: 10000,
                        shares: [
                          {
                            partyId: partnerId,
                            role: "service",
                            obligationId: "ob-svc",
                            shareMinor: 2500,
                            providerVerified: true,
                          },
                          {
                            partyId: "platform",
                            role: "executor",
                            obligationId: "ob-main",
                            shareMinor: 7500,
                            providerVerified: true,
                          },
                        ],
                      },
                    },
                  )) as { revision: number };
                  return (await request(
                    "/api/merchant/commerce/splits/release",
                    {
                      orderId,
                      partyId: partnerId,
                      revision: split.revision,
                    },
                  )) as { releasedMinor: number };
                },
                (rel) => setSummary(`${partnerId}: ${rel.releasedMinor}`),
              )
            }
          >
            {m("splitBtn")}
          </Button>
          <Button
            type="button"
            tone="secondary"
            disabled={busy}
            onClick={() =>
              run(
                () =>
                  request(
                    "/api/merchant/commerce/overview",
                  ) as Promise<OverviewData>,
                (ov) => {
                  setOverview(ov);
                  setSummary(
                    `${ov.models.length} / ${ov.agreements.length} / ${ov.pools.length}`,
                  );
                },
              )
            }
          >
            {m("overviewRefresh")}
          </Button>
          <Button
            type="button"
            tone="secondary"
            disabled={busy}
            onClick={() =>
              run(
                () =>
                  request("/api/merchant/commerce/reconcile", {
                    orderId,
                    openBalanceMinor: 0,
                  }) as Promise<{ settled: boolean; openObligations: number }>,
                (rec) =>
                  setSummary(
                    `${orderId} · ${rec.openObligations} · ${String(rec.settled)}`,
                  ),
              )
            }
          >
            {m("reconcileBtn")}
          </Button>
        </div>
      </section>

      <section className="panel" aria-label={m("composeTitle")}>
        <h2>{m("composeTitle")}</h2>
        <p>{m("composeHint")}</p>
        <div className="dynamic-model-workspace-grid">
          {modelsList
            .filter(
              (item) =>
                item.version &&
                item.offerPlan?.authority === "declared_model" &&
                item.offerPlan.lines?.length,
            )
            .map((item) => (
              <label key={item.id}>
                <input
                  type="checkbox"
                  checked={selection.includes(item.id)}
                  disabled={busy}
                  onChange={(e) =>
                    setSelection(
                      e.target.checked
                        ? [...selection, item.id]
                        : selection.filter((id) => id !== item.id),
                    )
                  }
                />
                {PROFILES.includes(item.id as ProfileOptionId)
                  ? profileName(item.id as ProfileOptionId)
                  : (item.title ?? item.id)}{" "}
                · {item.version}
                <small>
                  {item.offerPlan?.lines
                    ?.map((line) => line.commitment)
                    .join(" + ")}
                </small>
              </label>
            ))}
        </div>
        {selection.map((id) =>
          modelLines(id).map((line) => {
            const key = id + ":" + line.lineId;
            return (
              <label key={key}>
                {m("composeProduct")} · {key}
                <TextInput
                  value={priceProducts[key] ?? ""}
                  onChange={(event) =>
                    setPriceProducts({
                      ...priceProducts,
                      [key]: event.target.value,
                    })
                  }
                />
              </label>
            );
          }),
        )}
        {selection.map((id) =>
          modelLines(id)
            .filter((line) => line.charge === "usage")
            .map((line) => {
              const key = id + ":" + line.lineId;
              return (
                <fieldset key={key} className="field-row">
                  <legend>
                    {m("composeTariff")} · {key}
                  </legend>
                  <p>{m("composeTariffHint")}</p>
                  {TARIFF_FIELDS.map((field) => (
                    <label key={field}>
                      {m(field)}
                      <TextInput
                        type={field === "tariffUnit" ? "text" : "number"}
                        min={field === "tariffUnit" ? undefined : 0}
                        value={tariffs[key]?.[field] ?? ""}
                        onChange={(event) =>
                          setTariffs({
                            ...tariffs,
                            [key]: {
                              ...tariffs[key],
                              [field]: event.target.value,
                            },
                          })
                        }
                      />
                    </label>
                  ))}
                </fieldset>
              );
            }),
        )}
        {selection.map((id) =>
          capacityLines(id).map((line) => {
            const key = id + ":" + line.lineId;
            return (
              <label key={key}>
                {m("composeResource")} · {key}
                <TextInput
                  value={bindings[key] ?? ""}
                  placeholder={line.resourceKey ?? id}
                  onChange={(event) =>
                    setBindings({ ...bindings, [key]: event.target.value })
                  }
                />
              </label>
            );
          }),
        )}
        <div className="field-row">
          <label>
            {m("composeId")}
            <TextInput
              value={compositionId}
              onChange={(e) => setCompositionId(e.target.value)}
            />
          </label>
          <label>
            {m("composeVersion")}
            <TextInput
              value={compositionVersion}
              onChange={(e) => setCompositionVersion(e.target.value)}
            />
          </label>
          <Button
            type="button"
            disabled={
              busy ||
              !selection.length ||
              !/^[a-z0-9][a-z0-9_.-]*$/.test(compositionId) ||
              !compositionVersion
            }
            onClick={() =>
              run(
                async () =>
                  (await request("/api/merchant/commerce/models/compile", {
                    ...composition,
                    previewOnly: true,
                  })) as Review,
                (data) => setReview({ key: compositionKey, data }),
              )
            }
          >
            {m("composePreview")}
          </Button>
        </div>
        {preview && (
          <div>
            {preview.surfaces.map((surface) => (
              <details key={surface.channel}>
                <summary>
                  {channelName(surface.channel as ChannelOptionId)} ·{" "}
                  {surface.tasks.length}
                </summary>
                <ul>
                  {surface.tasks.map((task) => (
                    <li key={task.id}>
                      {task.id} · {task.pattern}{" "}
                      <code>
                        {task.actions?.map((a) => a.operation).join(", ")}
                      </code>
                    </li>
                  ))}
                </ul>
              </details>
            ))}
            <Button
              type="button"
              disabled={busy}
              onClick={() =>
                run(
                  async () =>
                    (await request("/api/merchant/commerce/models/compile", {
                      ...composition,
                      reviewedDigest: preview.reviewedDigest,
                    })) as { rootId: string; digest: string },
                  (result) => {
                    focusModel(result.rootId, true);
                    setTasks(
                      preview.surfaces.find(
                        (plan) => plan.channel === channel,
                      ) ?? null,
                    );
                    setSummary(
                      result.rootId + " · " + result.digest.slice(0, 12),
                    );
                    setSelection([]);
                    setBindings({});
                    setPriceProducts({});
                    setReview(undefined);
                  },
                )
              }
            >
              {m("composeSave")}
            </Button>
          </div>
        )}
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

      <DynamicModelWorkspace
        model={modelsList.find((item) => item.id === profile)}
        counts={overviewCounts(overview)}
        onFocusCommitment={(commitment, key) => {
          if (key) setResourceKey(key);
          if (commitment === "meter_usage") {
            setSubCapability("pricing.metering");
          } else if (commitment === "grant_access" && key) {
            setSubjectKey(key);
          } else if (commitment === "split_settlement" && key) {
            setPartnerId(key);
          }
          setSummary(commitment);
        }}
      />

      {overview && (
        <section className="panel" aria-label={m("overviewHeading")}>
          <h2>{m("overviewHeading")}</h2>
          {!!overview.withheld?.length && <p>{m("overviewWithheld")}</p>}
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
                      onClick={() => focusModel(mod.modelId)}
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
                    <Button
                      type="button"
                      tone="secondary"
                      onClick={() => {
                        setOrderId(ent.orderId);
                        setSubjectKey(ent.subjectId);
                      }}
                    >
                      {m("selectRowBtn")}
                    </Button>
                  </li>
                ))}
                {overview.rentals.map((rent) => (
                  <li key={rent.id}>
                    <strong>{rent.resourceKey}</strong> · {rent.orderId} (
                    {rent.state} · {rent.depositMinor}){" "}
                    <Button
                      type="button"
                      tone="secondary"
                      onClick={() => {
                        setOrderId(rent.orderId);
                        setResourceKey(rent.resourceKey);
                      }}
                    >
                      {m("selectRowBtn")}
                    </Button>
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
                    <Button
                      type="button"
                      tone="secondary"
                      onClick={() => setOrderId(sp.orderId)}
                    >
                      {m("selectRowBtn")}
                    </Button>
                  </li>
                ))}
                {overview.periodRatings.map((rt) => (
                  <li key={`${rt.subscriptionId}:${rt.periodKey}`}>
                    <strong>{rt.subscriptionId}</strong> · {rt.periodKey} ·{" "}
                    {rt.totalUnits} → {rt.totalMinor} {rt.currency}{" "}
                    <Button
                      type="button"
                      tone="secondary"
                      onClick={() => setSubId(rt.subscriptionId)}
                    >
                      {m("selectRowBtn")}
                    </Button>
                  </li>
                ))}
              </ul>
            </>
          )}
        </section>
      )}

      {tasks && (
        <section className="panel" aria-label={m("tasksHeading")}>
          <h2>{m("tasksHeading")}</h2>
          <ul>
            {tasks.tasks.map((task) => {
              const title = task.goal ?? task.id;
              const mod = task.capability ?? task.module ?? "";
              const badge = task.pattern ?? task.state ?? "";
              const actions = task.actions ?? [];
              return (
                <li key={task.id}>
                  <strong>{title}</strong> · {mod} ({badge})
                  {actions.length > 0 && (
                    <span className="field-row">
                      {actions.map((act) => (
                        <Button
                          key={act.id}
                          type="button"
                          tone="secondary"
                          disabled={busy}
                          onClick={() =>
                            run(
                              () =>
                                request("/mcp" as never, {
                                  jsonrpc: "2.0",
                                  id: Date.now(),
                                  method: "tools/call",
                                  params: {
                                    name: act.operation,
                                    arguments: mcpArgsForOperation(
                                      act.operation,
                                    ),
                                  },
                                }) as Promise<{
                                  result?: {
                                    isError?: boolean;
                                    content?: Array<{ text?: string }>;
                                  };
                                }>,
                              (rpc) => {
                                const failed = rpc?.result?.isError;
                                const text =
                                  rpc?.result?.content?.[0]?.text ?? "";
                                if (failed) {
                                  setError(
                                    `${act.operation}: ${text.slice(0, 140)}`,
                                  );
                                } else {
                                  setSummary(
                                    `${act.operation} · ${text.slice(0, 80)}`,
                                  );
                                }
                              },
                            )
                          }
                        >
                          {m("runTaskActionBtn")}: {act.operation}
                        </Button>
                      ))}
                    </span>
                  )}
                </li>
              );
            })}
          </ul>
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
            {design.directions.map((dir, i) => (
              <li key={dir.id}>
                <strong>{dir.label}</strong> ({dir.rhythm} ·{" "}
                {dir.tokens.displayFont} ·{" "}
                {dir.tokens.contrastRatioBody.toFixed(1)}:1) ·{" "}
                {design.audits[i]?.passed ? m("statusReady") : m("statusBusy")}
              </li>
            ))}
          </ul>
        </section>
      )}

      <ControlledWorkspaceRenderer
        request={(path, body, method) => request(path as never, body, method)}
        patterns={derivePatternsFromTasks(tasks?.tasks ?? [])}
      />

      <TrustedHostShell
        request={(path, body, method) => request(path as never, body, method)}
        tenant={headers?.["x-tenant"] ?? ""}
        surface="admin"
        mode="merchant"
        onStudioProposal={onStudioProposal}
      />
    </div>
  );
}
