/** The business-model workspace: the records of the shop per kind, what each model promises, and composing, previewing and publishing models. */
import {
  useCallback,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import {
  Button,
  Card,
  Checkbox,
  Field,
  Notice,
  Select,
  Stack,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import { minorUnitDigits } from "../../../../../frontend/src/kit/api";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import { useDebouncedValue } from "../../../../../frontend/src/kit/query";
import { typedAmount } from "../../../../../frontend/src/shared/money/typed-values";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useMeasures } from "../../../../../frontend/src/shared/i18n/measures";
import {
  ControlledWorkspaceRenderer,
  derivePatternsFromTasks,
  TrustedHostShell,
  type StudioProposal,
} from "../../../../../frontend/src/shared/glass";
import { useModularText, type ChannelOptionId } from "./modular-i18n";
import {
  DynamicModelWorkspace,
  type DynamicModelSummary,
  type DynamicOfferLine,
} from "./DynamicModelWorkspace";
import ModelRelations from "./ModelRelations";
import { between, type ModelRelation } from "./model-relation";
import RelationStates, {
  ImpliedEnds,
  relationReasons,
  useJudgement,
} from "./RelationStates";
import { useRelationText } from "./relation-i18n";
import { recordKinds, type OverviewData } from "./business-overview";
import { usePromiseText } from "./promise-i18n";
import {
  isAmount,
  publishedTariff,
  TARIFF_FIELDS,
  unusable,
  type TariffDraft,
} from "./tariff-draft";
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
import type { BuiltinModelId } from "../../../../../frontend/src/shared/i18n/business-model-names";
import "./modular.css";

const PROFILES: BuiltinModelId[] = [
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
  audits: Array<{ passed: boolean; findings?: string[] }>;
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
  const { m, channelName, partName } = useModularText();
  const { t, refusal } = useRelationText();
  const { o } = useOfferText();
  const { r } = useRecordText();
  const { promise, lineName } = usePromiseText();
  const { number } = useLocale();
  const { decimal } = useMeasures();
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
  const metered = selection.flatMap((id) =>
    modelLines(id)
      .filter((line) => line.charge === "usage")
      .map((line) => ({ id, line })),
  );
  // The server prices a tariff in the currency the shop calculates in, like its products.
  const money = useRead<{ baseCurrency?: string }>(
    request,
    metered.length ? "/store-api/currencies" : null,
  );
  const currency = money.data?.baseCurrency ?? "";
  const capacityLines = (id: string) =>
    modelsList
      .find((model) => model.id === id)
      ?.offerPlan?.lines?.filter((l) => l.resourceType === "capacity_window") ??
    [];
  /** A model the shop sells, or a part of one of them. */
  const modelName = (id: string) =>
    partName(id, (one) => modelsList.find((item) => item.id === one)?.title);
  /** A line of a chosen model: whose it is and what it promises. */
  const lineLabel = (id: string, line: DynamicOfferLine) =>
    `${modelName(id)} · ${lineName(line, modelLines(id))}`;
  const unusableTariff = metered.some(
    ({ id, line }) =>
      unusable(tariffs[id + ":" + line.lineId], currency).length > 0,
  );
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
          const tariff = publishedTariff(
            tariffs[id + ":" + line.lineId],
            currency,
          );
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
  const bookedPools = [
    ...new Set(
      composition.composeProfiles.flatMap(({ id, resources }) =>
        capacityLines(id).map(
          (line) =>
            resources.find((one) => one.lineId === line.lineId)?.resourceKey ??
            line.resourceKey ??
            id,
        ),
      ),
    ),
  ];
  const compositionKey = JSON.stringify(composition);
  // The shop is asked once the typing stops, and an answer about an earlier state is not shown beside this one.
  const asked = useDebouncedValue(compositionKey, 400);
  const checked = useMemo<typeof composition>(() => JSON.parse(asked), [asked]);
  const answer = useJudgement(
    request,
    checked.relations,
    checked.composeProfiles,
  );
  const { judgement, failure }: Partial<typeof answer> =
    asked === compositionKey ? answer : {};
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
      const related = relationReasons(e).map((one) => refusal(one, modelName));
      // The reasons say what to do; the general sentence for a conflict would only hide them.
      if (related.length) setError([...new Set(related)].join(". "));
      else if (!stated.length)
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
        <Card
          level={2}
          title={m("overviewHeading")}
          aria-label={m("overviewHeading")}
        >
          <p>{m("overviewHint")}</p>
          <ul className="model-list">
            {recordKinds.map((kind) => {
              const total = overview.totals[kind];
              return (
                <li key={kind} className="model-list-row">
                  <span>
                    {m(recordHeading[kind])}:{" "}
                    <strong>
                      {total === undefined
                        ? m("recordsWithheld")
                        : number(total)}
                    </strong>
                  </span>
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
        </Card>
      )}

      {/* The longest name of a model may not make the page wider than a phone. */}
      <Card style={{ minWidth: 0 }} aria-label={m("profileLabel")}>
        <div className="workbench-row">
          <label>
            <span>{m("profileLabel")}</span>
            <select
              value={profile}
              onChange={(e) => focusModel(e.target.value)}
            >
              {PROFILES.map((id) => (
                <option key={id} value={id}>
                  {modelName(id)}
                </option>
              ))}
              {Array.from(
                new Set([
                  ...modelsList.map((m) => m.id),
                  ...(overview?.models ?? []).map((m) => m.modelId),
                ]),
              )
                .filter((id) => !PROFILES.includes(id as BuiltinModelId))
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

        <div className="workbench-row">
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
        </div>

        <div className="workbench-row">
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
      </Card>

      <Card level={2} title={m("composeTitle")} aria-label={m("composeTitle")}>
        <p>{m("composeHint")}</p>
        <ul className="model-list">
          {modelsList
            .filter(
              (item) =>
                item.version &&
                item.offerPlan?.authority === "declared_model" &&
                item.offerPlan.lines?.length,
            )
            .map((item) => (
              <li key={item.id}>
                <Checkbox
                  className="model-choice"
                  label={
                    <>
                      {modelName(item.id)} · {item.version}{" "}
                      <small className="grid-secondary">
                        {[
                          ...new Set(
                            item.offerPlan?.lines?.map((line) =>
                              promise(line.commitment),
                            ),
                          ),
                        ].join(" · ")}
                      </small>
                    </>
                  }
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
              </li>
            ))}
        </ul>
        {selection.length > 0 && (
          <fieldset>
            <legend>{m("composeProduct")}</legend>
            <div className="model-fields">
              {selection.map((id) =>
                modelLines(id).map((line) => {
                  const key = id + ":" + line.lineId;
                  return (
                    <Field key={key} label={lineLabel(id, line)}>
                      <TextInput
                        value={priceProducts[key] ?? ""}
                        onChange={(event) =>
                          setPriceProducts({
                            ...priceProducts,
                            [key]: event.target.value,
                          })
                        }
                      />
                    </Field>
                  );
                }),
              )}
            </div>
          </fieldset>
        )}
        {metered.map(({ id, line }) => {
          const key = id + ":" + line.lineId;
          const wrong = unusable(tariffs[key], currency);
          return (
            <fieldset key={key} className="model-group" disabled={!currency}>
              <legend>
                {m("composeTariff")} · {lineLabel(id, line)}
              </legend>
              {money.status === "error" && (
                <Notice
                  tone="danger"
                  action={
                    <Button type="button" onClick={() => void money.refetch()}>
                      {m("retry")}
                    </Button>
                  }
                >
                  {m("currencyUnread")}
                </Notice>
              )}
              {currency && <p>{m("composeTariffHint", { currency })}</p>}
              <div className="model-fields">
                {TARIFF_FIELDS.map((field) => (
                  <Field
                    key={field}
                    label={
                      isAmount(field) && currency
                        ? `${m(field)} (${currency})`
                        : m(field)
                    }
                    error={
                      wrong.includes(field) &&
                      (isAmount(field)
                        ? m("tariffAmountInvalid", {
                            currency,
                            example: typedAmount(
                              1250,
                              minorUnitDigits(currency),
                            ),
                          })
                        : m("tariffCountInvalid"))
                    }
                  >
                    <TextInput
                      inputMode={
                        field === "tariffUnit"
                          ? undefined
                          : isAmount(field)
                            ? "decimal"
                            : "numeric"
                      }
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
                  </Field>
                ))}
                <Field label={m("billedPeriod")}>
                  <Select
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
                  </Select>
                </Field>
              </div>
            </fieldset>
          );
        })}
        {selection.some((id) => capacityLines(id).length > 0) && (
          <fieldset>
            <legend>{m("composeResource")}</legend>
            <div className="model-fields">
              {selection.map((id) =>
                capacityLines(id).map((line) => {
                  const key = id + ":" + line.lineId;
                  return (
                    <Field key={key} label={lineLabel(id, line)}>
                      <TextInput
                        value={bindings[key] ?? ""}
                        placeholder={line.resourceKey ?? id}
                        onChange={(event) =>
                          setBindings({
                            ...bindings,
                            [key]: event.target.value,
                          })
                        }
                      />
                    </Field>
                  );
                }),
              )}
            </div>
          </fieldset>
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
          relations={composition.relations}
          resources={bookedPools}
          judgement={judgement}
          disabled={busy}
          request={request}
          onChange={setRelations}
        />
        {failure && (
          <Notice tone="danger">{t("unread", { reason: failure })}</Notice>
        )}
        <ImpliedEnds implied={judgement?.implied} label={modelName} />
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
        <div className="workbench-row">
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
              unusableTariff ||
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
          <Stack gap="4">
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
                    setTariffs({});
                    setBillingPeriods({});
                    setRelations([]);
                    setTexts({});
                    setReview(undefined);
                  },
                )
              }
            >
              {m("composeSave")}
            </Button>
          </Stack>
        )}
      </Card>

      <Card
        level={2}
        title={m("customJsonHeading")}
        aria-label={m("customJsonHeading")}
      >
        <Stack gap="4">
          <label>
            <span>{m("customJsonLabel")}</span>
            <textarea
              rows={8}
              value={customJson}
              onChange={(e) => setCustomJson(e.target.value)}
              style={{ fontFamily: "monospace" }}
            />
          </label>
          <Button
            type="button"
            tone="secondary"
            style={{ alignSelf: "flex-start" }}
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
        </Stack>
      </Card>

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
        <Card
          level={2}
          title={m("modelsHeading")}
          aria-label={m("modelsHeading")}
        >
          <ul className="model-list">
            {overview.models.map((mod) => (
              <li
                key={`${mod.modelId}@${mod.version}`}
                className="model-list-row"
              >
                <span>
                  <strong>{modelName(mod.modelId)}</strong>
                  {modelName(mod.modelId) !== mod.modelId && ` ${mod.modelId}`}@
                  {mod.version} · <code>{mod.compiledDigest.slice(0, 12)}</code>
                </span>
                <Button
                  type="button"
                  size="sm"
                  tone="secondary"
                  onClick={() => focusModel(mod.modelId)}
                >
                  {m("previewModel")}
                </Button>
              </li>
            ))}
          </ul>
        </Card>
      )}

      {tasks && (
        <Card
          level={2}
          title={m("tasksHeading")}
          aria-label={m("tasksHeading")}
        >
          <ul className="model-list">
            {tasks.tasks.map((task) => {
              const title = task.goal ?? task.id;
              const mod = task.capability ?? task.module ?? "";
              const badge = task.pattern ?? task.state ?? "";
              const actions = task.actions ?? [];
              return (
                <li key={task.id}>
                  <span>
                    <strong>{title}</strong> · {mod} ({badge})
                  </span>
                  {actions.length > 0 && (
                    <span className="model-list-row">
                      {actions.map((act) => {
                        const kind = kindOfOperation(act.operation);
                        return (
                          <span key={act.id} className="model-list-row">
                            <code>{act.operation}</code>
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
        </Card>
      )}

      {tools && (
        <Card
          level={2}
          title={m("toolsHeading")}
          aria-label={m("toolsHeading")}
        >
          <ul className="model-list">
            {tools.tools.map((tool) => (
              <li key={tool.name}>
                <code>{tool.name}</code>
              </li>
            ))}
          </ul>
        </Card>
      )}

      {design && (
        <Card
          level={2}
          title={m("designHeading")}
          aria-label={m("designHeading")}
        >
          <ul className="model-list">
            {design.directions.map((dir, i) => (
              <li key={dir.id}>
                <span>
                  <strong>{dir.label}</strong> ({dir.rhythm} ·{" "}
                  {dir.tokens.displayFont} ·{" "}
                  {decimal(dir.tokens.contrastRatioBody, 1)}:1) ·{" "}
                  {m(design.audits[i]?.passed ? "statusReady" : "statusFailed")}
                </span>
                {design.audits[i]?.findings?.map((finding) => (
                  <small key={finding}>
                    <code>{finding}</code>
                  </small>
                ))}
              </li>
            ))}
          </ul>
        </Card>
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
