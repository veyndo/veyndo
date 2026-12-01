/** Fraud and risk: the review queue (open reviews first), one assessment with its signals, sources, guarantee and dispute outcome, the merchant's approve/decline decision, and the risk policy with its Rule Builder rules. */
import { useEffect, useState } from "react";
import { useQuery } from "../../../../../frontend/src/kit/query";
import {
  Badge,
  Button,
  Card,
  Checkbox,
  Dialog,
  EmptyState,
  Field,
  Notice,
  Select,
  Spinner,
  Stack,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { formatMinor } from "./merchant-money";
import { type RiskWord, riskWordOr, useRiskText } from "./risk-i18n";

type Verdict = {
  source: string;
  score?: number | null;
  decision?: string | null;
  failed?: boolean;
  error?: string | null;
};
type Assessment = {
  id: string;
  orderId: string;
  orderNumber?: string | null;
  status: string;
  decision?: string | null;
  review?: string | null;
  action?: string | null;
  score?: number | null;
  reasons: string[];
  sources: Verdict[];
  signals: {
    agent?: { present?: boolean; verified?: boolean; mandate?: boolean };
    velocity?: Record<string, number>;
  };
  guarantee?: { amountMinor: number; reference?: string | null } | null;
  outcome?: string | null;
  claim?: { status?: string } | null;
  amountMinor: number;
  currency: string;
  currencyScale: number;
  revision: number;
  createdAt: string;
  hold: boolean;
  canReview: boolean;
};
type Clause = {
  type: string;
  config: {
    operator?: string;
    amount?: number;
    renderedField?: { name: string; type: string };
    renderedFieldValue?: unknown;
    children?: Clause[];
  };
};
type Rule = {
  id: string;
  name?: Record<string, string>;
  active: boolean;
  condition: Clause;
  decision: "approve" | "review" | "decline";
  reason: string;
};
type Policy = {
  enabled: boolean;
  providers: string[];
  paymentSignals: boolean;
  thresholds: { review: number; decline: number };
  failure: "review" | "decline";
  velocityHours: number;
  rules: Rule[];
};
type Settings = {
  policy: Policy;
  revision: number;
  signals: { name: string; type: string }[];
};

const decisionTone = (d?: string | null) =>
  d === "approve"
    ? "positive"
    : d === "decline"
      ? "danger"
      : d === "review"
        ? "warning"
        : "neutral";
const decisionWord = (d?: string | null): RiskWord =>
  d === "approve"
    ? "approveDecision"
    : d === "review"
      ? "reviewDecision"
      : d === "decline"
        ? "declineDecision"
        : "pendingDecision";
const NUMBER_OPERATORS = [">=", ">", "=", "<", "<=", "!="];
const BOOLEAN_OPERATORS = ["=", "!="];
const AMOUNT = "cartCartAmount";

/** The clauses of a rule the simple editor shows; `undefined` for a nested condition. */
function clauses(c: Clause): Clause[] | undefined {
  const list = c.type === "andContainer" ? (c.config.children ?? []) : [c];
  return list.every((x) => x.type === AMOUNT || x.type === "orderCustomField")
    ? list
    : undefined;
}

function signalClause(name: string, type: string): Clause {
  return {
    type: "orderCustomField",
    config: {
      renderedField: { name, type },
      operator: type === "bool" ? "=" : ">=",
      renderedFieldValue: type === "bool" ? true : type === "int" ? 1 : "",
    },
  };
}

export default function RiskView({
  request,
  onOrder,
}: {
  request: RequestFn;
  onOrder: (id: string) => void;
}) {
  const t = useRiskText();
  const { locale } = useLocale();
  const [filter, setFilter] = useState<"open" | "all">("open");
  const [open, setOpen] = useState<Assessment>();
  const [confirm, setConfirm] = useState<"approve" | "decline">();
  const [draft, setDraft] = useState<Policy>();
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const money = (minor: number, a: Assessment) =>
    formatMinor(locale, minor, a.currency, a.currencyScale);

  const query = useQuery<{ assessments: Assessment[]; open: number }>(
    ["payments", "risk", filter],
    () =>
      request(`/api/payments/risk${filter === "open" ? "?filter=open" : ""}`),
  );
  const settings = useQuery<Settings>(["payments", "risk", "settings"], () =>
    request("/api/payments/risk/settings"),
  );
  useEffect(() => {
    if (settings.data && !draft) setDraft(settings.data.policy);
  }, [settings.data, draft]);

  const show = async (id: string) => {
    setError("");
    setMessage("");
    try {
      setOpen(await request(`/api/payments/risk/${encodeURIComponent(id)}`));
    } catch (e) {
      setError((e as Error).message);
    }
  };

  const decide = async (decision: "approve" | "decline") => {
    if (!open) return;
    setBusy(true);
    setError("");
    setConfirm(undefined);
    try {
      await request(
        `/api/payments/risk/${encodeURIComponent(open.id)}/review`,
        { decision, revision: open.revision },
        "POST",
      );
      setMessage(t("decided"));
      await show(open.id);
      await query.refetch();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };

  const save = async () => {
    if (!draft || !settings.data) return;
    setBusy(true);
    setError("");
    try {
      await request(
        "/api/payments/risk/settings",
        { revision: settings.data.revision, policy: draft },
        "PUT",
      );
      setMessage(t("saved"));
      await settings.refetch();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };

  if (open) {
    const agent = open.signals.agent ?? {};
    const velocity = open.signals.velocity ?? {};
    return (
      <Stack gap="4">
        <Stack direction="row" gap="2" wrap>
          <Button tone="ghost" onClick={() => setOpen(undefined)}>
            {t("back")}
          </Button>
          <Button tone="ghost" onClick={() => onOrder(open.orderId)}>
            {`${t("order")} ${open.orderNumber ?? open.orderId}`}
          </Button>
        </Stack>
        {error && <Notice tone="danger">{error}</Notice>}
        {message && <Notice tone="positive">{message}</Notice>}
        <Card title={`${t("risk")} · ${t(decisionWord(open.decision))}`}>
          <dl className="merchant-payments-facts">
            <dt>{t("decision")}</dt>
            <dd>
              <Badge tone={decisionTone(open.decision)}>
                {t(decisionWord(open.decision))}
              </Badge>
            </dd>
            <dt>{t("score")}</dt>
            <dd>{open.score ?? t("none")}</dd>
            <dt>{t("amount")}</dt>
            <dd>{money(open.amountMinor, open)}</dd>
            <dt>{t("action")}</dt>
            <dd>{open.action ?? t("none")}</dd>
            <dt>{t("hold")}</dt>
            <dd>{open.hold ? t("hold") : t("released")}</dd>
            <dt>{t("agent")}</dt>
            <dd>
              {`${agent.present ? (agent.verified ? t("verifiedAgent") : t("unverifiedAgent")) : t("noAgent")} · ${agent.mandate ? t("mandate") : t("noMandate")}`}
            </dd>
            <dt>{t("velocity")}</dt>
            <dd>
              {t("velocityValues", {
                agent: velocity.agent ?? 0,
                instrument: velocity.instrument ?? 0,
                customer: velocity.customer ?? 0,
                chargebacks: velocity.chargebacks ?? 0,
              })}
            </dd>
            <dt>{t("guarantee")}</dt>
            <dd>
              {open.guarantee
                ? money(open.guarantee.amountMinor, open)
                : t("noGuarantee")}
            </dd>
            <dt>{t("outcome")}</dt>
            <dd>{open.outcome ?? t("none")}</dd>
            <dt>{t("claim")}</dt>
            <dd>{open.claim?.status ?? t("none")}</dd>
          </dl>
        </Card>
        <Card title={t("reasons")}>
          <ul className="merchant-payments-documents">
            {open.reasons.map((r) => (
              <li key={r}>{r}</li>
            ))}
          </ul>
        </Card>
        <Card title={t("sources")}>
          <ul className="merchant-payments-documents">
            {open.sources.map((s) => (
              <li key={s.source}>
                {`${s.source} · ${s.failed ? t("failed") : `${s.score ?? t("none")} · ${t(decisionWord(s.decision))}`}`}
              </li>
            ))}
          </ul>
        </Card>
        {open.canReview && (
          <Stack direction="row" gap="2" wrap>
            <Button
              tone="primary"
              disabled={busy}
              onClick={() => setConfirm("approve")}
            >
              {t("approve")}
            </Button>
            <Button
              tone="danger"
              disabled={busy}
              onClick={() => setConfirm("decline")}
            >
              {t("decline")}
            </Button>
          </Stack>
        )}
        {confirm && (
          <Dialog
            title={confirm === "approve" ? t("approve") : t("decline")}
            onClose={() => setConfirm(undefined)}
            footer={
              <Stack direction="row" gap="2">
                <Button tone="ghost" onClick={() => setConfirm(undefined)}>
                  {t("dismiss")}
                </Button>
                <Button
                  tone={confirm === "decline" ? "danger" : "primary"}
                  onClick={() => void decide(confirm)}
                >
                  {t("confirm")}
                </Button>
              </Stack>
            }
          >
            {confirm === "decline" ? t("declineConfirm") : t("approveConfirm")}
          </Dialog>
        )}
      </Stack>
    );
  }

  const list = query.data;
  const signals = settings.data?.signals ?? [];
  const setRule = (i: number, rule: Rule) =>
    draft &&
    setDraft({
      ...draft,
      rules: draft.rules.map((r, j) => (j === i ? rule : r)),
    });
  const setClauses = (i: number, rule: Rule, list: Clause[]) =>
    setRule(i, {
      ...rule,
      condition: { type: "andContainer", config: { children: list } },
    });

  return (
    <Stack gap="4">
      <Notice>{t("intro")}</Notice>
      {error && <Notice tone="danger">{error}</Notice>}
      {message && <Notice tone="positive">{message}</Notice>}
      <Card
        title={t("queue")}
        actions={
          <Stack direction="row" gap="2">
            <Select
              aria-label={t("queue")}
              value={filter}
              onChange={(e) => setFilter(e.target.value as "open" | "all")}
            >
              <option value="open">{t("openOnly")}</option>
              <option value="all">{t("all")}</option>
            </Select>
            <Button tone="secondary" onClick={() => void query.refetch()}>
              {t("refresh")}
            </Button>
          </Stack>
        }
      >
        {!list ? (
          <Spinner label={t("loading")} />
        ) : list.assessments.length === 0 ? (
          <EmptyState title={t("noAssessments")} />
        ) : (
          <div
            className="assistant-markdown-table"
            role="region"
            aria-label={t("queue")}
            tabIndex={0}
          >
            <table>
              <thead>
                <tr>
                  <th scope="col">{t("order")}</th>
                  <th scope="col">{t("score")}</th>
                  <th scope="col">{t("decision")}</th>
                  <th scope="col">{t("amount")}</th>
                  <th scope="col">{t("created")}</th>
                  <th scope="col">{t("open")}</th>
                </tr>
              </thead>
              <tbody>
                {list.assessments.map((a) => (
                  <tr key={a.id}>
                    <td>{a.orderNumber ?? a.orderId}</td>
                    <td>{a.score ?? t("none")}</td>
                    <td>
                      <Badge tone={decisionTone(a.decision)}>
                        {t(decisionWord(a.decision))}
                      </Badge>
                    </td>
                    <td>{money(a.amountMinor, a)}</td>
                    <td>{new Date(a.createdAt).toLocaleString(locale)}</td>
                    <td>
                      <Button tone="ghost" onClick={() => void show(a.id)}>
                        {t("open")}
                      </Button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </Card>
      {draft && (
        <Card title={t("policy")}>
          <Stack gap="3">
            <Checkbox
              label={t("enabled")}
              checked={draft.enabled}
              onChange={(e) =>
                setDraft({ ...draft, enabled: e.target.checked })
              }
            />
            <Field label={t("providers")}>
              <TextInput
                value={draft.providers.join(", ")}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    providers: e.target.value
                      .split(",")
                      .map((s) => s.trim())
                      .filter(Boolean),
                  })
                }
              />
            </Field>
            <Checkbox
              label={t("paymentSignals")}
              checked={draft.paymentSignals}
              onChange={(e) =>
                setDraft({ ...draft, paymentSignals: e.target.checked })
              }
            />
            <Stack direction="row" gap="3" wrap>
              <Field label={t("reviewAt")}>
                <TextInput
                  type="number"
                  min={1}
                  max={100}
                  value={draft.thresholds.review}
                  onChange={(e) =>
                    setDraft({
                      ...draft,
                      thresholds: {
                        ...draft.thresholds,
                        review: Number(e.target.value),
                      },
                    })
                  }
                />
              </Field>
              <Field label={t("declineAt")}>
                <TextInput
                  type="number"
                  min={1}
                  max={100}
                  value={draft.thresholds.decline}
                  onChange={(e) =>
                    setDraft({
                      ...draft,
                      thresholds: {
                        ...draft.thresholds,
                        decline: Number(e.target.value),
                      },
                    })
                  }
                />
              </Field>
              <Field label={t("failure")}>
                <Select
                  value={draft.failure}
                  onChange={(e) =>
                    setDraft({
                      ...draft,
                      failure: e.target.value as Policy["failure"],
                    })
                  }
                >
                  <option value="review">{t("reviewDecision")}</option>
                  <option value="decline">{t("declineDecision")}</option>
                </Select>
              </Field>
              <Field label={t("velocityHours")}>
                <TextInput
                  type="number"
                  min={1}
                  max={720}
                  value={draft.velocityHours}
                  onChange={(e) =>
                    setDraft({
                      ...draft,
                      velocityHours: Number(e.target.value),
                    })
                  }
                />
              </Field>
            </Stack>
            <h3>{t("rules")}</h3>
            <Notice>{t("rulesHint")}</Notice>
            {draft.rules.map((rule, i) => {
              const parts = clauses(rule.condition);
              return (
                <Card key={i} title={rule.reason || t("rules")}>
                  <Stack gap="2">
                    <Stack direction="row" gap="2" wrap>
                      <Field label={t("reason")}>
                        <TextInput
                          value={rule.reason}
                          onChange={(e) =>
                            setRule(i, {
                              ...rule,
                              reason: e.target.value,
                              id: e.target.value,
                            })
                          }
                        />
                      </Field>
                      <Field label={t("decision")}>
                        <Select
                          value={rule.decision}
                          onChange={(e) =>
                            setRule(i, {
                              ...rule,
                              decision: e.target.value as Rule["decision"],
                            })
                          }
                        >
                          <option value="review">{t("reviewDecision")}</option>
                          <option value="decline">
                            {t("declineDecision")}
                          </option>
                          <option value="approve">
                            {t("approveDecision")}
                          </option>
                        </Select>
                      </Field>
                    </Stack>
                    {!parts ? (
                      <Notice>{t("advanced")}</Notice>
                    ) : (
                      parts.map((c, k) => {
                        const name =
                          c.type === AMOUNT
                            ? AMOUNT
                            : (c.config.renderedField?.name ?? "");
                        const kind =
                          c.type === AMOUNT
                            ? "float"
                            : (c.config.renderedField?.type ?? "bool");
                        const replace = (next: Clause) =>
                          setClauses(
                            i,
                            rule,
                            parts.map((x, j) => (j === k ? next : x)),
                          );
                        return (
                          <Stack key={k} direction="row" gap="2" wrap>
                            <Field label={t("condition")}>
                              <Select
                                value={name}
                                onChange={(e) => {
                                  const v = e.target.value;
                                  const s = signals.find((x) => x.name === v);
                                  replace(
                                    v === AMOUNT
                                      ? {
                                          type: AMOUNT,
                                          config: { operator: ">", amount: 0 },
                                        }
                                      : signalClause(v, s?.type ?? "bool"),
                                  );
                                }}
                              >
                                <option value={AMOUNT}>
                                  {t("amountOver")}
                                </option>
                                {signals.map((s) => (
                                  <option key={s.name} value={s.name}>
                                    {riskWordOr(t, s.name)}
                                  </option>
                                ))}
                              </Select>
                            </Field>
                            <Field label={t("operator")}>
                              <Select
                                value={c.config.operator ?? "="}
                                onChange={(e) =>
                                  replace({
                                    ...c,
                                    config: {
                                      ...c.config,
                                      operator: e.target.value,
                                    },
                                  })
                                }
                              >
                                {(kind === "bool" || kind === "text"
                                  ? BOOLEAN_OPERATORS
                                  : NUMBER_OPERATORS
                                ).map((op) => (
                                  <option key={op} value={op}>
                                    {op}
                                  </option>
                                ))}
                              </Select>
                            </Field>
                            <Field label={t("value")}>
                              {kind === "bool" ? (
                                <Select
                                  value={String(
                                    c.config.renderedFieldValue === true,
                                  )}
                                  onChange={(e) =>
                                    replace({
                                      ...c,
                                      config: {
                                        ...c.config,
                                        renderedFieldValue:
                                          e.target.value === "true",
                                      },
                                    })
                                  }
                                >
                                  <option value="true">{t("yes")}</option>
                                  <option value="false">{t("no")}</option>
                                </Select>
                              ) : (
                                <TextInput
                                  type={kind === "text" ? "text" : "number"}
                                  value={String(
                                    c.type === AMOUNT
                                      ? (c.config.amount ?? 0)
                                      : (c.config.renderedFieldValue ?? ""),
                                  )}
                                  onChange={(e) =>
                                    replace(
                                      c.type === AMOUNT
                                        ? {
                                            ...c,
                                            config: {
                                              ...c.config,
                                              amount: Number(e.target.value),
                                            },
                                          }
                                        : {
                                            ...c,
                                            config: {
                                              ...c.config,
                                              renderedFieldValue:
                                                kind === "text"
                                                  ? e.target.value
                                                  : Number(e.target.value),
                                            },
                                          },
                                    )
                                  }
                                />
                              )}
                            </Field>
                            <Button
                              tone="ghost"
                              onClick={() =>
                                setClauses(
                                  i,
                                  rule,
                                  parts.filter((_, j) => j !== k),
                                )
                              }
                            >
                              {t("removeCondition")}
                            </Button>
                          </Stack>
                        );
                      })
                    )}
                    <Stack direction="row" gap="2" wrap>
                      {parts && (
                        <Button
                          tone="secondary"
                          onClick={() =>
                            setClauses(i, rule, [
                              ...parts,
                              signalClause("risk_agent_present", "bool"),
                            ])
                          }
                        >
                          {t("addCondition")}
                        </Button>
                      )}
                      <Button
                        tone="ghost"
                        onClick={() =>
                          setDraft({
                            ...draft,
                            rules: draft.rules.filter((_, j) => j !== i),
                          })
                        }
                      >
                        {t("removeRule")}
                      </Button>
                    </Stack>
                  </Stack>
                </Card>
              );
            })}
            <Stack direction="row" gap="2" wrap>
              <Button
                tone="secondary"
                onClick={() =>
                  setDraft({
                    ...draft,
                    rules: [
                      ...draft.rules,
                      {
                        id: `rule_${draft.rules.length + 1}`,
                        active: true,
                        condition: {
                          type: "andContainer",
                          config: {
                            children: [
                              signalClause("risk_agent_present", "bool"),
                            ],
                          },
                        },
                        decision: "review",
                        reason: `rule_${draft.rules.length + 1}`,
                      },
                    ],
                  })
                }
              >
                {t("addRule")}
              </Button>
              <Button
                tone="primary"
                disabled={busy}
                onClick={() => void save()}
              >
                {t("save")}
              </Button>
            </Stack>
          </Stack>
        </Card>
      )}
    </Stack>
  );
}
