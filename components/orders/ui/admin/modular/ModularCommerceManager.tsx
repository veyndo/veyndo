/** The business-model workspace: the records of the shop per kind, what each model promises, and composing, previewing and publishing models. */
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { Button, Notice, TextInput } from "../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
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
import ModelRelations, { between, type ModelRelation } from "./ModelRelations";
import RelationStates from "./RelationStates";
import { useRelationText } from "./relation-i18n";
import { recordKinds, type OverviewData } from "./business-overview";
import OffersPanel from "./OffersPanel";
import { useOfferText } from "./offer-i18n";
import { newTexts, useShopOffers } from "./shop-offers";
import TranslationFields from "../../../../../frontend/src/shared/geography/TranslationFields";
import type { TextMap } from "../../../../../frontend/src/shared/geography/geography-types";
import WriteAuthorityPanel from "./WriteAuthorityPanel";
import { useRecordText } from "./record-i18n";
import { recordHeading } from "./record-columns";
import type { RecordKind } from "./record-lists";
import AppBindings from "./AppBindings";
import {
  NotOffered,
  PlanReasons,
  planReasons,
  type PlanReason,
} from "./PlanReasons";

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
  /** Operations the model names and nothing in this shop can run. */
  missingBindings?: string[];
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

/** The records the operations of a task work with. */
const kindsOfOperations: [string, RecordKind][] = [
  ["commerce.rentals.", "rentals"],
  ["commerce.capacity.pool.", "pools"],
  ["commerce.capacity.", "reservations"],
  ["commerce.entitlements.", "entitlements"],
  ["commerce.metering.", "usage"],
  ["commerce.splits.", "splits"],
  ["commerce.agreements.", "agreements"],
];
const kindOfOperation = (operation: string) =>
  kindsOfOperations.find(([prefix]) => operation.startsWith(prefix))?.[1];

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

/** How often a usage line is billed, with the word for each. Without one the merchant closes its periods. */
const BILLING_PERIODS = [
  ["day", "billedDaily"],
  ["week", "billedWeekly"],
  ["month", "billedMonthly"],
  ["quarter", "billedQuarterly"],
  ["year", "billedYearly"],
] as const;

export default function ModularCommerceManager({
  request,
  headers,
  onStudioProposal,
  focusedModelId,
  selectBusinessModel,
  activeModels,
  settings,
  onOpenRecords,
}: {
  request: RequestFn;
  /** The member may read what the shop sells and how it writes its records, and change it when `write` is set. */
  settings?: { write: boolean };
  /** The saved choice of business models, rendered from the published ones. */
  activeModels?: (published: DynamicModelSummary[]) => ReactNode;
  headers?: Record<string, string>;
  focusedModelId?: string;
  selectBusinessModel?: (id: string, reload?: boolean) => void;
  onStudioProposal?: (proposal: StudioProposal) => void;
  /** Opens the list of a kind of record, for one model when it is named. */
  onOpenRecords?: (kind: RecordKind, model?: string) => void;
}) {
  const { m, profileName, channelName } = useModularText();
  const { t } = useRelationText();
  const { o } = useOfferText();
  const { r } = useRecordText();
  const { number } = useLocale();
  const [profile, setProfile] = useState<string>(
    focusedModelId ?? "physical-goods",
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
  const [keyword, setKeyword] = useState("");
  const [brandName, setBrandName] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [reasons, setReasons] = useState<PlanReason[]>([]);
  const [summary, setSummary] = useState("");
  const [tasks, setTasks] = useState<TaskPlanView | null>(null);
  const [tools, setTools] = useState<DiscoverView | null>(null);
  const [design, setDesign] = useState<DesignView | null>(null);
  const [overview, setOverview] = useState<OverviewData | null>(null);
  const [loadError, setLoadError] = useState("");
  const [modelsList, setModelsList] = useState<DynamicModelSummary[]>([]);
  const [published, setPublished] = useState(0);
  const [customJson, setCustomJson] = useState("");

  const loadOverview = useCallback(async () => {
    const failures: string[] = [];
    const failed = (e: unknown) =>
      failures.push(e instanceof Error ? e.message : String(e));
    try {
      const ov = (await request("/api/merchant/commerce/overview")) as
        OverviewData | undefined;
      if (ov && Array.isArray(ov.models) && ov.totals) setOverview(ov);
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

  const [bindings, setBindings] = useState<Record<string, string>>({});
  const [boundApps, setBoundApps] = useState<string[]>([]);
  const [priceProducts, setPriceProducts] = useState<Record<string, string>>(
    {},
  );
  const [tariffs, setTariffs] = useState<Record<string, TariffDraft>>({});
  const [billingPeriods, setBillingPeriods] = useState<Record<string, string>>(
    {},
  );
  const [relations, setRelations] = useState<ModelRelation[]>([]);
  const [texts, setTexts] = useState<TextMap>({});
  const languages = useShopOffers(request, published, !!settings).data;
  const modelLines = (id: string) =>
    modelsList.find((m) => m.id === id)?.offerPlan?.lines ?? [];
  const capacityLines = (id: string) =>
    modelsList
      .find((model) => model.id === id)
      ?.offerPlan?.lines?.filter((l) => l.resourceType === "capacity_window") ??
    [];
  const modelName = (id: string) =>
    PROFILES.includes(id as ProfileOptionId)
      ? profileName(id as ProfileOptionId)
      : (modelsList.find((item) => item.id === id)?.title ?? id);
  const selected = modelsList.find((item) => item.id === profile);
  const translations = newTexts(texts);
  const composition = {
    rootId: compositionId,
    versionReq: "=" + compositionVersion,
    definitions: [],
    ...(boundApps.length
      ? { bindApps: boundApps.map((app) => ({ app })) }
      : {}),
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
      billingPeriods: Object.fromEntries(
        modelLines(id).flatMap((line) => {
          const period = billingPeriods[id + ":" + line.lineId];
          return period ? [[line.lineId, period]] : [];
        }),
      ),
      resources: capacityLines(id).flatMap((line) => {
        const resourceKey = bindings[id + ":" + line.lineId]?.trim();
        return resourceKey ? [{ lineId: line.lineId, resourceKey }] : [];
      }),
    })),
    relations: between(relations, selection),
    ...(Object.keys(translations).length ? { translations } : {}),
  };
  const compositionKey = JSON.stringify(composition);
  type Review = {
    reviewedDigest: string;
    surfaces: TaskPlanView[];
    missingBindings?: string[];
  };
  const [review, setReview] = useState<{ key: string; data: Review }>();
  const preview = review?.key === compositionKey ? review.data : undefined;
  async function run<T>(fn: () => Promise<T>, onOk: (val: T) => void) {
    setBusy(true);
    setError("");
    setReasons([]);
    try {
      const val = await fn();
      onOk(val);
      setPublished((count) => count + 1);
      void loadOverview();
    } catch (e) {
      const stated = planReasons(e);
      setReasons(stated);
      // The reasons say what to do; the general sentence for a conflict would only hide them.
      if (!stated.length) setError(e instanceof Error ? e.message : String(e));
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
      <PlanReasons reasons={reasons} />
      <NotOffered operations={tasks?.missingBindings} />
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
      {settings && (
        <OffersPanel
          request={request}
          canWrite={settings.write}
          changed={published}
          onChanged={() => void loadOverview()}
        />
      )}

      {overview && (
        <section className="panel" aria-label={m("overviewHeading")}>
          <h2>{m("overviewHeading")}</h2>
          <p>{m("overviewHint")}</p>
          <ul>
            {recordKinds.map((kind) => {
              const total = overview.totals[kind];
              return (
                <li key={kind}>
                  {m(recordHeading[kind])}:{" "}
                  <strong>
                    {total === undefined ? m("recordsWithheld") : number(total)}
                  </strong>{" "}
                  {total !== undefined && onOpenRecords && (
                    <Button
                      type="button"
                      size="sm"
                      aria-label={r("about", {
                        step: r("openRecords"),
                        record: m(recordHeading[kind]),
                      })}
                      onClick={() => onOpenRecords(kind)}
                    >
                      {r("openRecords")}
                    </Button>
                  )}
                </li>
              );
            })}
          </ul>
        </section>
      )}

      {/* The longest name of a model may not make the page wider than a phone. */}
      <section
        className="panel"
        style={{ minWidth: 0 }}
        aria-label={m("profileLabel")}
      >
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
                    {modelName(id)}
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
            disabled={busy || !brandName.trim()}
            onClick={() =>
              run(
                () =>
                  request("/api/merchant/commerce/design/plan", {
                    profileId: profile,
                    brandName: brandName.trim(),
                  }) as Promise<DesignView>,
                (res) => setDesign(res),
              )
            }
          >
            {m("previewDesign")}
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
                {modelName(item.id)} · {item.version}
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
                  <label>
                    {m("billedPeriod")}
                    <select
                      value={billingPeriods[key] ?? ""}
                      onChange={(event) =>
                        setBillingPeriods({
                          ...billingPeriods,
                          [key]: event.target.value,
                        })
                      }
                    >
                      <option value="">{m("billedByHand")}</option>
                      {BILLING_PERIODS.map(([period, word]) => (
                        <option key={period} value={period}>
                          {m(word)}
                        </option>
                      ))}
                    </select>
                  </label>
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
        {selection.length > 0 && (
          <AppBindings
            request={request}
            bound={boundApps}
            onBound={setBoundApps}
          />
        )}
        <ModelRelations
          parts={selection.map((id) => ({ id, label: modelName(id) }))}
          relations={relations}
          disabled={busy}
          onChange={setRelations}
        />
        {selection.length > 1 && (
          <RelationStates
            request={request}
            relations={composition.relations}
            label={modelName}
          />
        )}
        {languages && selection.length > 0 && (
          <fieldset disabled={busy}>
            <legend>{o("shownToBuyers")}</legend>
            <p>{o("shownToBuyersHint")}</p>
            <TranslationFields
              value={texts}
              onChange={setTexts}
              locales={languages.locales}
              mainLocale={languages.mainLocale}
              required={false}
            />
          </fieldset>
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
            <NotOffered operations={preview.missingBindings} />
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
                    setBoundApps([]);
                    setPriceProducts({});
                    setRelations([]);
                    setTexts({});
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
            disabled={busy || !customJson.trim()}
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

      {settings && (
        <WriteAuthorityPanel request={request} canWrite={settings.write} />
      )}

      {selected && (
        <DynamicModelWorkspace
          models={[selected]}
          request={request}
          onOpen={onOpenRecords}
        />
      )}

      {!!selected?.parameters?.relations?.length && (
        <section className="panel" aria-label={t("heading")}>
          <h2>{t("heading")}</h2>
          <RelationStates
            request={request}
            relations={selected.parameters.relations}
            label={modelName}
          />
        </section>
      )}

      {overview && overview.models.length > 0 && (
        <section className="panel" aria-label={m("modelsHeading")}>
          <h2>{m("modelsHeading")}</h2>
          <ul>
            {overview.models.map((mod) => (
              <li key={`${mod.modelId}@${mod.version}`}>
                <strong>{modelName(mod.modelId)}</strong>
                {modelName(mod.modelId) !== mod.modelId && ` ${mod.modelId}`}@
                {mod.version} · <code>{mod.compiledDigest.slice(0, 12)}</code>{" "}
                <Button
                  type="button"
                  tone="secondary"
                  onClick={() => focusModel(mod.modelId)}
                >
                  {m("previewModel")}
                </Button>
              </li>
            ))}
          </ul>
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
                      {actions.map((act) => {
                        const kind = kindOfOperation(act.operation);
                        return (
                          <span key={act.id}>
                            <code>{act.operation}</code>{" "}
                            {kind && onOpenRecords && (
                              <Button
                                type="button"
                                size="sm"
                                aria-label={r("about", {
                                  step: r("openRecords"),
                                  record: m(recordHeading[kind]),
                                })}
                                onClick={() => onOpenRecords(kind)}
                              >
                                {r("openRecords")}
                              </Button>
                            )}
                          </span>
                        );
                      })}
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
        modelId={profile}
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
