/** Studio "Agent payments": the shop's rules for agent purchases, the agent and AP2 issuer keys it recognises, purchases waiting for approval and recent agent payments with their credential and mandate evidence. */
import { useCallback, useEffect, useState } from "react";
import {
  Badge,
  Button,
  Card,
  Checkbox,
  Field,
  Notice,
  Select,
  Spinner,
  Stack,
  TextArea,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import { useStudio } from "../../../../../frontend/src/admin/shell/StudioContext";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import {
  useAgentPaymentText,
  type AgentPaymentWord,
} from "./agent-payments-i18n";

type Policy = {
  agent: string;
  allowed: boolean;
  maxOrderMinor: number | null;
  maxDayMinor: number | null;
  mandateRequired: boolean;
  approvalThresholdMinor: number | null;
  blockedCategories: string[];
  revision: number;
};
type AgentKey = {
  scheme: string;
  keyId: string;
  name: string;
  jwk: Record<string, unknown>;
  active: boolean;
  revision: number;
};
type AgentPayment = {
  id: string;
  orderId: string;
  agent: string;
  identity: { verified?: boolean; name?: string } | null;
  protocol: string;
  amountMinor: number;
  currency: string;
  credentialKind: string | null;
  tokenDigest: string | null;
  constraints: Record<string, unknown> | null;
  mandates: Record<string, unknown> | null;
  state: string;
  refusal: string | null;
  providerRef: string | null;
  paymentState: string | null;
  createdAt: number;
};
type Approval = {
  id: string;
  agent: string;
  amountMinor: number;
  currency: string;
  state: string;
  requestedAt: number;
};
type Overview = {
  policies: Policy[];
  agents: AgentKey[];
  payments: AgentPayment[];
  approvals: Approval[];
  credentialMethods: {
    provider: string;
    method: string;
    credentialKinds: string[];
  }[];
};

const DEFAULT = "*";
const UNVERIFIED = "unverified";
const STATES: Record<string, AgentPaymentWord> = {
  bound: "stateBound",
  consumed: "stateConsumed",
  refused: "stateRefused",
  placed: "statePlaced",
  pending: "statePending",
  approved: "stateApproved",
  denied: "stateDenied",
  used: "stateUsed",
};

const emptyPolicy = (agent: string): Policy => ({
  agent,
  allowed: true,
  maxOrderMinor: null,
  maxDayMinor: null,
  mandateRequired: false,
  approvalThresholdMinor: null,
  blockedCategories: [],
  revision: 0,
});

/** An optional non-negative integer of minor units; empty means none. */
const minor = (text: string): number | null => {
  const t = text.trim();
  if (!t) return null;
  const n = Number(t);
  return Number.isSafeInteger(n) && n >= 0 ? n : null;
};

export default function AgentPaymentsRoute() {
  const { request, access } = useStudio();
  const a = useAgentPaymentText();
  const { locale } = useLocale();
  const manage = access.includes("payments.manage");
  const [data, setData] = useState<Overview>();
  const [error, setError] = useState("");
  const [status, setStatus] = useState("");
  const [busy, setBusy] = useState(false);
  const [target, setTarget] = useState(DEFAULT);
  const [draft, setDraft] = useState<Policy>(emptyPolicy(DEFAULT));
  const [limits, setLimits] = useState({
    order: "",
    day: "",
    threshold: "",
    blocked: "",
  });
  const [key, setKey] = useState({
    scheme: "visa_tap",
    keyId: "",
    name: "",
    jwk: "",
  });

  const load = useCallback(async () => {
    try {
      setData(await request("/api/agent-payments"));
    } catch (e) {
      setError((e as Error).message);
    }
  }, [request]);
  useEffect(() => {
    void load();
  }, [load]);
  useEffect(() => {
    const p =
      data?.policies.find((x) => x.agent === target) ?? emptyPolicy(target);
    setDraft(p);
    setLimits({
      order: p.maxOrderMinor?.toString() ?? "",
      day: p.maxDayMinor?.toString() ?? "",
      threshold: p.approvalThresholdMinor?.toString() ?? "",
      blocked: p.blockedCategories.join(", "),
    });
  }, [data, target]);

  const run = async (action: () => Promise<unknown>) => {
    setBusy(true);
    setError("");
    setStatus("");
    try {
      await action();
      setStatus(a("saved"));
      await load();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  const money = (amount: number, currency: string) => {
    const digits =
      new Intl.NumberFormat(locale, {
        style: "currency",
        currency,
      }).resolvedOptions().maximumFractionDigits ?? 2;
    return new Intl.NumberFormat(locale, {
      style: "currency",
      currency,
    }).format(amount / 10 ** digits);
  };
  const when = (seconds: number) =>
    new Intl.DateTimeFormat(locale, {
      dateStyle: "short",
      timeStyle: "short",
    }).format(new Date(seconds * 1000));
  const label = (agent: string) =>
    agent === DEFAULT
      ? a("everyAgent")
      : agent === UNVERIFIED
        ? a("unverifiedAgents")
        : (data?.agents.find((k) => `${k.scheme}:${k.keyId}` === agent)?.name ??
          agent);
  const schemeLabel = (scheme: string) =>
    scheme === "visa_tap"
      ? a("schemeTap")
      : scheme === "ap2_platform"
        ? a("schemeAp2")
        : a("schemeBot");

  if (!data)
    return (
      <Stack as="section" gap="4" className="studio-page" aria-busy={!error}>
        <div className="page-intro">
          <h1>{a("title")}</h1>
        </div>
        {error ? (
          <Notice tone="danger">{error}</Notice>
        ) : (
          <p role="status">
            <Spinner decorative /> {a("loading")}
          </p>
        )}
      </Stack>
    );

  const targets = [
    DEFAULT,
    UNVERIFIED,
    ...data.agents
      .filter((k) => k.scheme !== "ap2_platform")
      .map((k) => `${k.scheme}:${k.keyId}`),
  ];
  const savePolicy = () =>
    run(() =>
      request(
        `/api/agent-payments/policies/${encodeURIComponent(target)}`,
        {
          revision: draft.revision,
          allowed: draft.allowed,
          maxOrderMinor: minor(limits.order),
          maxDayMinor: minor(limits.day),
          mandateRequired: draft.mandateRequired,
          approvalThresholdMinor: minor(limits.threshold),
          blockedCategories: limits.blocked
            .split(",")
            .map((c) => c.trim())
            .filter(Boolean),
        },
        "PUT",
      ),
    );
  const removePolicy = () =>
    run(() =>
      request(
        `/api/agent-payments/policies/${encodeURIComponent(target)}`,
        { revision: draft.revision },
        "DELETE",
      ),
    );
  const saveKey = (k: AgentKey | undefined, active: boolean) => {
    let jwk: unknown = k?.jwk;
    if (!k) {
      try {
        jwk = JSON.parse(key.jwk);
      } catch {
        setError(a("invalidKey"));
        return;
      }
    }
    void run(() =>
      request(
        "/api/agent-payments/agents",
        {
          scheme: k?.scheme ?? key.scheme,
          keyId: k?.keyId ?? key.keyId.trim(),
          name: k?.name ?? key.name.trim(),
          jwk,
          active,
          revision: k?.revision ?? 0,
        },
        "PUT",
      ),
    );
  };
  const decide = (id: string, approve: boolean) =>
    run(() =>
      request(`/api/agent-payments/approvals/${encodeURIComponent(id)}`, {
        approve,
      }),
    );
  const pending = data.approvals.filter((x) => x.state === "pending");

  return (
    <Stack as="section" gap="4" className="studio-page">
      <div className="page-intro">
        <h1>{a("title")}</h1>
        <p>{a("intro")}</p>
      </div>
      {!manage && <Notice>{a("readOnly")}</Notice>}
      {error && <Notice tone="danger">{error}</Notice>}
      {status && <p role="status">{status}</p>}

      <Card title={a("methods")}>
        {data.credentialMethods.length ? (
          <ul className="agent-payments__methods">
            {data.credentialMethods.map((m) => (
              <li key={`${m.provider}.${m.method}`}>
                <code>{`${m.provider} · ${m.method}`}</code>{" "}
                {m.credentialKinds.map((k) => (
                  <Badge key={k} tone="accent">
                    {k}
                  </Badge>
                ))}
              </li>
            ))}
          </ul>
        ) : (
          <p>{a("noMethods")}</p>
        )}
      </Card>

      <Card title={a("approvals")}>
        <p className="vy-field-hint">{a("approvalHint")}</p>
        {pending.length ? (
          <ul className="agent-payments__list">
            {pending.map((x) => (
              <li key={x.id}>
                <span>
                  {label(x.agent)} · {money(x.amountMinor, x.currency)} ·{" "}
                  {when(x.requestedAt)}
                </span>
                {manage && (
                  <Stack direction="row" gap="2">
                    <Button
                      disabled={busy}
                      onClick={() => void decide(x.id, true)}
                    >
                      {a("approve")}
                    </Button>
                    <Button
                      tone="secondary"
                      disabled={busy}
                      onClick={() => void decide(x.id, false)}
                    >
                      {a("deny")}
                    </Button>
                  </Stack>
                )}
              </li>
            ))}
          </ul>
        ) : (
          <p>{a("noApprovals")}</p>
        )}
      </Card>

      <Card title={a("policies")}>
        <form
          className="agent-payments__form"
          onSubmit={(e) => {
            e.preventDefault();
            void savePolicy();
          }}
        >
          <Field label={a("policyFor")}>
            <Select value={target} onChange={(e) => setTarget(e.target.value)}>
              {targets.map((t) => (
                <option key={t} value={t}>
                  {label(t)}
                </option>
              ))}
            </Select>
          </Field>
          <Checkbox
            label={a("allowed")}
            checked={draft.allowed}
            disabled={!manage}
            onChange={(e) => setDraft({ ...draft, allowed: e.target.checked })}
          />
          <Field label={a("maxOrder")} hint={a("amountHint")}>
            <TextInput
              inputMode="numeric"
              value={limits.order}
              disabled={!manage}
              onChange={(e) => setLimits({ ...limits, order: e.target.value })}
            />
          </Field>
          <Field label={a("maxDay")}>
            <TextInput
              inputMode="numeric"
              value={limits.day}
              disabled={!manage}
              onChange={(e) => setLimits({ ...limits, day: e.target.value })}
            />
          </Field>
          <Field label={a("threshold")}>
            <TextInput
              inputMode="numeric"
              value={limits.threshold}
              disabled={!manage}
              onChange={(e) =>
                setLimits({ ...limits, threshold: e.target.value })
              }
            />
          </Field>
          <Checkbox
            label={a("mandateRequired")}
            checked={draft.mandateRequired}
            disabled={!manage}
            onChange={(e) =>
              setDraft({ ...draft, mandateRequired: e.target.checked })
            }
          />
          <Field label={a("blocked")}>
            <TextInput
              value={limits.blocked}
              disabled={!manage}
              onChange={(e) =>
                setLimits({ ...limits, blocked: e.target.value })
              }
            />
          </Field>
          {manage && (
            <Stack direction="row" gap="2">
              <Button type="submit" disabled={busy}>
                {a("save")}
              </Button>
              {draft.revision > 0 && target !== DEFAULT && (
                <Button
                  tone="secondary"
                  disabled={busy}
                  onClick={() => void removePolicy()}
                >
                  {a("remove")}
                </Button>
              )}
            </Stack>
          )}
        </form>
        <table className="agent-payments__table">
          <thead>
            <tr>
              <th>{a("policyFor")}</th>
              <th>{a("allowed")}</th>
              <th>{a("maxOrder")}</th>
              <th>{a("maxDay")}</th>
              <th>{a("threshold")}</th>
              <th>{a("mandateRequired")}</th>
            </tr>
          </thead>
          <tbody>
            {data.policies.map((p) => (
              <tr key={p.agent}>
                <td>{label(p.agent)}</td>
                <td>{p.allowed ? a("yes") : a("no")}</td>
                <td>{p.maxOrderMinor ?? a("noLimit")}</td>
                <td>{p.maxDayMinor ?? a("noLimit")}</td>
                <td>{p.approvalThresholdMinor ?? a("noLimit")}</td>
                <td>{p.mandateRequired ? a("yes") : a("no")}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </Card>

      <Card title={a("agents")}>
        <p className="vy-field-hint">{a("agentsIntro")}</p>
        {data.agents.length ? (
          <ul className="agent-payments__list">
            {data.agents.map((k) => (
              <li key={`${k.scheme}:${k.keyId}`}>
                <span>
                  {k.name} · {schemeLabel(k.scheme)} · <code>{k.keyId}</code>{" "}
                  <Badge tone={k.active ? "positive" : "neutral"}>
                    {k.active ? a("active") : a("deactivate")}
                  </Badge>
                </span>
                {manage && (
                  <Button
                    tone="secondary"
                    disabled={busy}
                    onClick={() => saveKey(k, !k.active)}
                  >
                    {k.active ? a("deactivate") : a("activate")}
                  </Button>
                )}
              </li>
            ))}
          </ul>
        ) : (
          <p>{a("noAgents")}</p>
        )}
        {manage && (
          <form
            className="agent-payments__form"
            onSubmit={(e) => {
              e.preventDefault();
              saveKey(undefined, true);
            }}
          >
            <Field label={a("scheme")}>
              <Select
                value={key.scheme}
                onChange={(e) => setKey({ ...key, scheme: e.target.value })}
              >
                <option value="visa_tap">{a("schemeTap")}</option>
                <option value="web_bot_auth">{a("schemeBot")}</option>
                <option value="ap2_platform">{a("schemeAp2")}</option>
              </Select>
            </Field>
            <Field label={a("keyId")}>
              <TextInput
                value={key.keyId}
                onChange={(e) => setKey({ ...key, keyId: e.target.value })}
                required
              />
            </Field>
            <Field label={a("name")}>
              <TextInput
                value={key.name}
                onChange={(e) => setKey({ ...key, name: e.target.value })}
                required
              />
            </Field>
            <Field label={a("publicKey")} hint={a("publicKeyHint")}>
              <TextArea
                rows={4}
                value={key.jwk}
                onChange={(e) => setKey({ ...key, jwk: e.target.value })}
                required
              />
            </Field>
            <Button type="submit" disabled={busy}>
              {a("addAgent")}
            </Button>
          </form>
        )}
      </Card>

      <Card title={a("recent")}>
        <p className="vy-field-hint">{a("evidenceHint")}</p>
        {data.payments.length ? (
          <div style={{ overflowX: "auto" }}>
            <table className="agent-payments__table">
              <thead>
                <tr>
                  <th>{a("when")}</th>
                  <th>{a("agent")}</th>
                  <th>{a("protocol")}</th>
                  <th>{a("amount")}</th>
                  <th>{a("credential")}</th>
                  <th>{a("state")}</th>
                  <th>{a("payment")}</th>
                  <th>{a("evidence")}</th>
                </tr>
              </thead>
              <tbody>
                {data.payments.map((p) => (
                  <tr key={p.id}>
                    <td>{when(p.createdAt)}</td>
                    <td>
                      {label(p.agent)}{" "}
                      <Badge
                        tone={p.identity?.verified ? "positive" : "warning"}
                      >
                        {p.identity?.verified ? a("verified") : a("unverified")}
                      </Badge>
                    </td>
                    <td>{p.protocol.toUpperCase()}</td>
                    <td>{money(p.amountMinor, p.currency)}</td>
                    <td>{p.credentialKind ?? "—"}</td>
                    <td>
                      <Badge
                        tone={
                          p.state === "refused"
                            ? "danger"
                            : p.state === "consumed"
                              ? "positive"
                              : "neutral"
                        }
                      >
                        {a(STATES[p.state] ?? "statePlaced")}
                      </Badge>
                      {p.refusal && <code> {p.refusal}</code>}
                    </td>
                    <td>{p.paymentState ?? "—"}</td>
                    <td>
                      <details>
                        <summary>{a("evidence")}</summary>
                        <pre>
                          {JSON.stringify(
                            {
                              order: p.orderId,
                              tokenDigest: p.tokenDigest,
                              providerRef: p.providerRef,
                              constraints: p.constraints,
                              mandates: p.mandates,
                            },
                            null,
                            2,
                          )}
                        </pre>
                      </details>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : (
          <p>{a("noPayments")}</p>
        )}
      </Card>
    </Stack>
  );
}
