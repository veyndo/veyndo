/** Studio "Personal agents": the shop's registry of personal agents shoppers may link (OAuth clients with an optional required signature identity) and every shopper link with its scopes, approval mode and purchases; customer emails only with PII permission. */
import { useCallback, useEffect, useState } from "react";
import {
  Badge,
  Button,
  Card,
  Checkbox,
  Field,
  Notice,
  Spinner,
  Stack,
  Switch,
  TextArea,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import { useStudio } from "../../../../../frontend/src/admin/shell/StudioContext";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { usePersonalAgentText } from "./personal-agents-i18n";

type Agent = {
  id: string;
  name: string;
  clientId: string;
  redirectUris: string[];
  identity: string | null;
  active: boolean;
  revision: number;
};
type Link = {
  id: string;
  agentName: string;
  agentBound: boolean;
  status: "active" | "revoked";
  scopes: (keyof typeof scopeWords)[];
  approvalMode: keyof typeof modeWords;
  customerId?: string;
  customerEmail?: string;
  purchases: number;
  period: "day" | "week" | "month";
  /** What counts against the shopper's limit in the current period, and what is left of it; null where nothing is counted. */
  spentMinor: number | null;
  leftMinor: number | null;
  currency: string | null;
  lastUsedAt: number | null;
};
type Overview = {
  linking: { enabled: boolean; revision: number };
  agents: Agent[];
  links: Link[];
};
const scopeWords = {
  catalog: "scopeCatalog",
  cart: "scopeCart",
  purchase: "scopePurchase",
  orders: "scopeOrders",
  profile: "scopeProfile",
} as const;
const modeWords = {
  always: "modeAlways",
  over_limit: "modeOverLimit",
  never: "modeNever",
} as const;
const spentWords = {
  day: "spentDay",
  week: "spentWeek",
  month: "spentMonth",
} as const;
const blank = {
  id: "",
  name: "",
  clientId: "",
  redirects: "",
  identity: "",
  active: true,
  revision: 0,
};

export default function PersonalAgentsRoute() {
  const { request, access } = useStudio();
  const t = usePersonalAgentText();
  const { locale } = useLocale();
  const manage = access.includes("customers.write");
  const [data, setData] = useState<Overview>();
  const [error, setError] = useState("");
  const [status, setStatus] = useState("");
  const [busy, setBusy] = useState(false);
  const [draft, setDraft] = useState(blank);
  const load = useCallback(async () => {
    try {
      setData(await request("/api/personal-agents"));
    } catch (e) {
      setError(t("failed", { message: String(e) }));
    }
  }, [request, t]);
  useEffect(() => {
    void load();
  }, [load]);
  const run = async (work: () => Promise<unknown>) => {
    setBusy(true);
    setError("");
    setStatus("");
    try {
      await work();
      setStatus(t("saved"));
      await load();
    } catch (e) {
      setError(t("failed", { message: String(e) }));
    } finally {
      setBusy(false);
    }
  };
  const save = () =>
    run(async () => {
      await request(
        `/api/personal-agents/${encodeURIComponent(draft.id)}`,
        {
          name: draft.name,
          clientId: draft.clientId,
          redirectUris: draft.redirects
            .split("\n")
            .map((v) => v.trim())
            .filter(Boolean),
          identity: draft.identity.trim() || null,
          active: draft.active,
          revision: draft.revision,
        },
        "PUT",
      );
      setDraft(blank);
    });
  const money = (minor: number, currency: string | null) => {
    const format = new Intl.NumberFormat(locale, {
      style: "currency",
      currency: currency ?? "EUR",
    });
    const digits = format.resolvedOptions().maximumFractionDigits ?? 2;
    return format.format(minor / 10 ** digits);
  };
  if (!data && !error)
    return (
      <div className="studio-page">
        <Spinner label={t("loading")} />
      </div>
    );
  return (
    <Stack gap="4" className="studio-page">
      <div className="page-intro">
        <h1>{t("title")}</h1>
        <p>{t("intro")}</p>
      </div>
      {!manage && <Notice>{t("readOnly")}</Notice>}
      {error && <Notice tone="danger">{error}</Notice>}
      {status && <Notice tone="positive">{status}</Notice>}
      <Card title={t("linking")}>
        <p>{t("linkingHint")}</p>
        <Switch
          label={t("linkingSwitch")}
          checked={data?.linking.enabled ?? false}
          disabled={!manage || busy || !data}
          onChange={(enabled) =>
            void run(() =>
              request(
                "/api/personal-agents/settings",
                { enabled, revision: data?.linking.revision ?? 0 },
                "PUT",
              ),
            )
          }
        />
      </Card>
      <Card title={t("agents")}>
        {data?.agents.length ? (
          <Stack as="ul" gap="2" className="personal-agents__list">
            {data.agents.map((agent) => (
              <Stack as="li" direction="row" gap="2" wrap key={agent.id}>
                <span>
                  <strong>{agent.name}</strong> {agent.clientId}
                </span>
                <Stack direction="row" gap="2" wrap>
                  <Badge tone={agent.active ? "positive" : "neutral"}>
                    {t(agent.active ? "active" : "inactive")}
                  </Badge>
                  <Badge tone={agent.identity ? "accent" : "warning"}>
                    {agent.identity ?? t("unbound")}
                  </Badge>
                  {manage && (
                    <Button
                      tone="secondary"
                      disabled={busy}
                      onClick={() =>
                        setDraft({
                          id: agent.id,
                          name: agent.name,
                          clientId: agent.clientId,
                          redirects: agent.redirectUris.join("\n"),
                          identity: agent.identity ?? "",
                          active: agent.active,
                          revision: agent.revision,
                        })
                      }
                    >
                      {t("edit", { agent: agent.name })}
                    </Button>
                  )}
                </Stack>
              </Stack>
            ))}
          </Stack>
        ) : (
          <p>{t("noAgents")}</p>
        )}
        {manage && (
          <Stack
            as="form"
            gap="3"
            onSubmit={(e) => {
              e.preventDefault();
              void save();
            }}
          >
            <Field label={t("id")}>
              <TextInput
                value={draft.id}
                disabled={draft.revision > 0}
                onChange={(e) => setDraft({ ...draft, id: e.target.value })}
              />
            </Field>
            <Field label={t("name")}>
              <TextInput
                value={draft.name}
                onChange={(e) => setDraft({ ...draft, name: e.target.value })}
              />
            </Field>
            <Field label={t("clientId")}>
              <TextInput
                value={draft.clientId}
                onChange={(e) =>
                  setDraft({ ...draft, clientId: e.target.value })
                }
              />
            </Field>
            <Field label={t("redirects")}>
              <TextArea
                value={draft.redirects}
                onChange={(e) =>
                  setDraft({ ...draft, redirects: e.target.value })
                }
              />
            </Field>
            <Field label={t("identity")} hint={t("identityHint")}>
              <TextInput
                value={draft.identity}
                onChange={(e) =>
                  setDraft({ ...draft, identity: e.target.value })
                }
              />
            </Field>
            <Checkbox
              label={t("active")}
              checked={draft.active}
              onChange={(e) => setDraft({ ...draft, active: e.target.checked })}
            />
            <Button type="submit" disabled={busy || !draft.id || !draft.name}>
              {t("save")}
            </Button>
          </Stack>
        )}
      </Card>
      <Card title={t("links")}>
        {data?.links.length ? (
          <Stack as="ul" gap="3">
            {data.links.map((link) => (
              <Stack as="li" gap="1" key={link.id}>
                <Stack direction="row" gap="2" wrap>
                  <strong>{link.agentName}</strong>
                  <span>{link.customerEmail ?? link.customerId}</span>
                  <Badge
                    tone={link.status === "active" ? "positive" : "neutral"}
                  >
                    {t(link.status)}
                  </Badge>
                  {!link.agentBound && (
                    <Badge tone="warning">{t("unbound")}</Badge>
                  )}
                </Stack>
                <span>
                  {t("scopes")}:{" "}
                  {link.scopes.map((scope) => t(scopeWords[scope])).join(", ")}{" "}
                  · {t(modeWords[link.approvalMode])}
                </span>
                <span>
                  {t("purchases", { count: link.purchases })}
                  {typeof link.spentMinor === "number" && (
                    <>
                      {" "}
                      ·{" "}
                      {t(spentWords[link.period], {
                        amount: money(link.spentMinor, link.currency),
                      })}
                    </>
                  )}
                  {typeof link.leftMinor === "number" &&
                    link.status === "active" && (
                      <>
                        {" "}
                        ·{" "}
                        {t("left", {
                          amount: money(link.leftMinor, link.currency),
                        })}
                      </>
                    )}
                </span>
                {manage && link.status === "active" && (
                  <Button
                    tone="secondary"
                    disabled={busy}
                    onClick={() =>
                      void run(() =>
                        request(
                          `/api/personal-agents/links/${encodeURIComponent(link.id)}/revoke`,
                          {},
                        ),
                      )
                    }
                  >
                    {t("revoke")}
                  </Button>
                )}
              </Stack>
            ))}
          </Stack>
        ) : (
          <p>{t("noLinks")}</p>
        )}
      </Card>
    </Stack>
  );
}
