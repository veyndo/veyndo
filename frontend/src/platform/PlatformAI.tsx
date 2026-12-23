/** Central inference editor: names why the default provider would fail, saves only typed overrides (deployment values stay inherited), tests connections and keeps keys write-only behind optimistic revisions. */
import { useEffect, useMemo, useState } from "react";
import { usePlatformText } from "../shared/i18n/platform-i18n";
import { useControlText } from "../shared/i18n/control-i18n";
import { useLocale } from "../shared/i18n/i18n";
import {
  usePlatformAIText,
  type PlatformAIWord,
} from "../shared/i18n/platform-ai-i18n";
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
  Switch,
  TextInput,
  type Tone,
} from "../kit/ui";
import {
  platformRequest as request,
  PlatformError,
  type AIIssue,
  type AIProbe,
  type AIProviderId,
  type AISettings,
} from "./platform-api";

const ids: AIProviderId[] = ["ollama", "openai", "anthropic"];
const providerNames: Record<AIProviderId, string> = {
  ollama: "Ollama",
  openai: "OpenAI",
  anthropic: "Claude",
};
const keyVariables: Record<AIProviderId, string> = {
  ollama: "OLLAMA_URL",
  openai: "OPENAI_API_KEY",
  anthropic: "ANTHROPIC_API_KEY",
};
const builtInOllama = "http://127.0.0.1:11434";
/** The values an operator typed; an empty field inherits the deployment value. */
type Route = { endpoint: string; model: string; enabled: boolean };
type Form = {
  defaultProvider: AIProviderId;
  sovereign: boolean;
  routes: Record<AIProviderId, Route>;
};

const trimmed = (value: string) => value.trim().replace(/\/+$/, "");
/** Mirrors the server: https, or loopback where the deployment admits it; no credentials, query or fragment. */
export function endpointAdmissible(value: string, loopback: boolean) {
  try {
    const url = new URL(value);
    const local = ["localhost", "127.0.0.1", "[::1]"].includes(url.hostname);
    return (
      (url.protocol === "https:" || (local && loopback)) &&
      !url.username &&
      !url.password &&
      !url.search &&
      !url.hash &&
      value.length <= 300
    );
  } catch {
    return false;
  }
}
/** Reads the saved overrides; a stored value equal to the deployment value is shown as inherited. */
function formOf(data: AISettings): Form {
  const environment = data.environment?.providers ?? {};
  const stored = data.stored?.providers ?? data.settings.providers;
  const own = (id: AIProviderId, field: "endpoint" | "model") => {
    const value = stored[id]?.[field];
    return typeof value === "string" &&
      trimmed(value) !== trimmed(environment[id]?.[field] ?? "")
      ? value
      : "";
  };
  const chosen = data.settings.defaultProvider;
  return {
    defaultProvider: ids.includes(chosen as AIProviderId)
      ? (chosen as AIProviderId)
      : "ollama",
    sovereign: data.settings.sovereign === true,
    routes: Object.fromEntries(
      ids.map((id) => [
        id,
        {
          endpoint: own(id, "endpoint"),
          model: own(id, "model"),
          enabled: data.settings.providers[id]?.enabled !== false,
        },
      ]),
    ) as Record<AIProviderId, Route>,
  };
}

export default function PlatformAI({ token }: { token: string }) {
  const t = usePlatformText(),
    c = useControlText(),
    a = usePlatformAIText(),
    { number } = useLocale();
  const [data, setData] = useState<AISettings>(),
    [form, setForm] = useState<Form>(),
    [keys, setKeys] = useState<Partial<Record<AIProviderId, string>>>({}),
    [clear, setClear] = useState<Partial<Record<AIProviderId, boolean>>>({}),
    [busy, setBusy] = useState(false),
    [loadFailed, setLoadFailed] = useState(false),
    [saved, setSaved] = useState(false),
    [failure, setFailure] = useState<
      | { kind: "conflict" }
      | { kind: "sovereign" }
      | { kind: "rejected"; detail: string }
      | { kind: "retry" }
    >(),
    [attempted, setAttempted] = useState(false),
    [tests, setTests] = useState<
      Partial<Record<AIProviderId, AIProbe | "running" | "failed">>
    >({});
  const load = (value: AISettings) => {
    setData(value);
    setForm(formOf(value));
    setKeys({});
    setClear({});
    setAttempted(false);
  };
  const fetchSettings = () => {
    setLoadFailed(false);
    return request<AISettings>(token, "/api/platform/ai");
  };
  useEffect(() => {
    let live = true;
    fetchSettings()
      .then((v) => {
        if (live) load(v);
      })
      .catch(() => {
        if (live) setLoadFailed(true);
      });
    return () => {
      live = false;
    };
  }, [token]);
  const environment = data?.environment;
  const loopback = environment?.loopbackAdmitted ?? false;
  const locked = !!data?.effective?.sovereignty?.lockedByDeployment;
  const inherited = (id: AIProviderId, field: "endpoint" | "model") =>
    environment?.providers[id]?.[field] ??
    data?.settings.providers[id]?.[field] ??
    "";
  /** What the form would leave the runtime with, before saving. */
  const pending = useMemo(() => {
    if (!form || !data) return undefined;
    const result = {} as Record<
      AIProviderId,
      { issues: AIIssue[]; endpoint: string; endpointError: boolean }
    >;
    for (const id of ids) {
      const route = form.routes[id];
      const typed = trimmed(route.endpoint);
      const endpoint = typed || inherited(id, "endpoint");
      const issues: AIIssue[] = [];
      if (!route.enabled) issues.push("disabled");
      if (
        id === "ollama" &&
        !environment?.ollama &&
        (!typed || (typed === builtInOllama && !loopback))
      )
        issues.push("notConfigured");
      if (
        id !== "ollama" &&
        !keys[id]?.trim() &&
        (!data.keyStored[id] || clear[id]) &&
        !environment?.keys[id]
      )
        issues.push("keyMissing");
      let host = "";
      try {
        host = new URL(endpoint).hostname;
      } catch {
        host = "";
      }
      // The built-in placeholder is already named by notConfigured.
      if (
        !issues.includes("notConfigured") &&
        !loopback &&
        (host === "localhost" ||
          host.endsWith(".localhost") ||
          host === "[::1]" ||
          /^127\./.test(host))
      )
        issues.push("loopback");
      result[id] = {
        issues,
        endpoint,
        endpointError:
          route.enabled && !!typed && !endpointAdmissible(typed, loopback),
      };
    }
    return result;
  }, [form, data, keys, clear]);
  if (loadFailed)
    return (
      <Notice
        tone="danger"
        action={
          <Button
            onClick={() =>
              void fetchSettings()
                .then(load)
                .catch(() => setLoadFailed(true))
            }
          >
            {a("reload")}
          </Button>
        }
      >
        {t("retry")}
      </Notice>
    );
  if (!data || !form || !pending)
    return (
      <div className="platform-loading">
        <Spinner label={t("loading")} />
      </div>
    );
  const update = (next: Partial<Form>) => {
    setSaved(false);
    setFailure(undefined);
    setForm({ ...form, ...next });
  };
  const route = (id: AIProviderId, next: Partial<Route>) =>
    update({
      routes: { ...form.routes, [id]: { ...form.routes[id], ...next } },
    });
  const chosen = form.defaultProvider;
  const blocking = pending[chosen].issues.filter(
    (issue) => issue === "keyMissing" || issue === "notConfigured",
  );
  const invalid = ids.some((id) => pending[id].endpointError);
  const describe = (id: AIProviderId, issue: AIIssue) => {
    const host = (() => {
      try {
        return new URL(pending[id].endpoint).host;
      } catch {
        return pending[id].endpoint;
      }
    })();
    return issue === "notConfigured"
      ? a("issueNotConfigured", { endpoint: builtInOllama })
      : issue === "keyMissing"
        ? a("issueKeyMissing", { variable: keyVariables[id] })
        : issue === "loopback"
          ? a("issueLoopback", { host })
          : a("issueDisabled");
  };
  const save = async () => {
    setAttempted(true);
    if (busy || blocking.length || invalid) return;
    setBusy(true);
    setSaved(false);
    setFailure(undefined);
    try {
      load(
        await request<AISettings>(
          token,
          "/api/platform/ai",
          {
            revision: data.revision,
            settings: {
              defaultProvider: chosen,
              sovereign: form.sovereign,
              providers: Object.fromEntries(
                ids.map((id) => [
                  id,
                  {
                    enabled: form.routes[id].enabled,
                    endpoint: trimmed(form.routes[id].endpoint),
                    model: form.routes[id].model.trim(),
                  },
                ]),
              ),
            },
            keys,
            clearKeys: clear,
          },
          "PUT",
        ),
      );
      setSaved(true);
      setTests({});
    } catch (e) {
      setFailure(
        e instanceof PlatformError && e.status === 409
          ? { kind: "conflict" }
          : e instanceof PlatformError &&
              e.status === 422 &&
              /sovereign/i.test(e.detail)
            ? { kind: "sovereign" }
            : e instanceof PlatformError && e.status < 500 && e.detail
              ? { kind: "rejected", detail: e.detail }
              : { kind: "retry" },
      );
    } finally {
      setBusy(false);
    }
  };
  const test = async (id: AIProviderId) => {
    setTests({ ...tests, [id]: "running" });
    try {
      const result = await request<AIProbe>(token, "/api/platform/ai/test", {
        provider: id,
        endpoint: pending[id].endpoint,
        model: form.routes[id].model.trim() || inherited(id, "model"),
        key: keys[id] ?? "",
      });
      setTests((current) => ({ ...current, [id]: result }));
    } catch {
      setTests((current) => ({ ...current, [id]: "failed" }));
    }
  };
  const status = (id: AIProviderId): { tone: Tone; word: PlatformAIWord } => {
    const issues = pending[id].issues;
    if (issues.includes("disabled"))
      return { tone: "neutral", word: "disabled" };
    if (issues.includes("notConfigured"))
      return { tone: "warning", word: "notConfigured" };
    if (issues.includes("keyMissing"))
      return { tone: "warning", word: "keyMissing" };
    if (issues.includes("loopback"))
      return { tone: "warning", word: "loopback" };
    return { tone: "positive", word: "ready" };
  };
  const outcome = (id: AIProviderId) => {
    const result = tests[id];
    if (!result) return null;
    if (result === "running") return <Spinner label={a("test")} />;
    if (result === "failed")
      return <Notice tone="danger">{a("testFailed")}</Notice>;
    const host = result.host ?? pending[id].endpoint;
    const ms = number(result.latencyMs ?? 0);
    const [tone, text]: [Tone, string] =
      result.reason === "ok"
        ? result.modelAvailable
          ? ["positive", a("testOk", { ms })]
          : ["positive", a("testOkUnknown", { ms })]
        : result.reason === "modelMissing"
          ? ["warning", a("testModelMissing", { model: result.model })]
          : result.reason === "unauthorized"
            ? ["danger", a("testUnauthorized")]
            : result.reason === "notFound"
              ? ["danger", a("testNotFound", { host })]
              : result.reason === "httpError"
                ? ["danger", a("testHttpError", { status: result.status ?? 0 })]
                : result.reason === "timeout"
                  ? ["danger", a("testTimeout", { host })]
                  : result.reason === "keyMissing"
                    ? ["warning", a("testKeyMissing")]
                    : result.reason === "sovereignRefused"
                      ? ["warning", a("testSovereign")]
                      : ["danger", a("testUnreachable", { host })];
    return <Notice tone={tone}>{text}</Notice>;
  };
  const activeModel =
    form.routes[chosen].model.trim() || inherited(chosen, "model");
  return (
    <form
      className="platform-ai"
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
    >
      {blocking.length ? (
        <Notice tone="warning" title={a("aiBlocked")}>
          {blocking.map((issue) => describe(chosen, issue)).join(" ")}
        </Notice>
      ) : pending[chosen].issues.includes("loopback") ? (
        <Notice tone="warning" title={a("aiBlocked")}>
          {describe(chosen, "loopback")}
        </Notice>
      ) : (
        <Notice tone="positive">
          {a("aiReady", {
            provider: providerNames[chosen],
            model: activeModel,
          })}
        </Notice>
      )}
      {!data.encryptedStorageReady && (
        <Notice tone="warning">{c("encryptionMissing")}</Notice>
      )}
      <Card title={a("routing")} level={2}>
        <p className="platform-muted">{c("inherited")}</p>
        <div className="platform-form-grid">
          <Field label={c("defaultProvider")} hint={a("defaultHint")}>
            <Select
              value={chosen}
              onChange={(e) =>
                update({ defaultProvider: e.target.value as AIProviderId })
              }
            >
              {ids.map((id) => (
                <option key={id} value={id} disabled={!form.routes[id].enabled}>
                  {form.routes[id].enabled
                    ? providerNames[id]
                    : `${providerNames[id]} (${a("disabled")})`}
                </option>
              ))}
            </Select>
          </Field>
          <Stack gap="2">
            <Switch
              label={c("sovereign")}
              checked={form.sovereign || locked}
              disabled={locked}
              onChange={(on) => update({ sovereign: on })}
            />
            <p className="platform-muted">
              {c(locked ? "sovereignLocked" : "sovereignHint")}
            </p>
          </Stack>
        </div>
      </Card>
      <section aria-labelledby="platform-ai-providers">
        <h2 id="platform-ai-providers" className="platform-section-title">
          {a("providers")}
        </h2>
        <div className="platform-provider-grid">
          {ids.map((id) => {
            const r = form.routes[id];
            const state = status(id);
            const isDefault = id === chosen;
            // The default provider's problems are named once, at the top of the page.
            const issues = isDefault
              ? []
              : pending[id].issues.filter((issue) => issue !== "disabled");
            return (
              <Card
                key={id}
                level={3}
                className="platform-provider"
                data-enabled={r.enabled || undefined}
                title={providerNames[id]}
                actions={
                  <span className="platform-badges">
                    {isDefault && <Badge tone="accent">{a("isDefault")}</Badge>}
                    <Badge tone={state.tone}>{a(state.word)}</Badge>
                  </span>
                }
              >
                <Stack gap="4">
                  <Stack gap="1">
                    <Switch
                      label={c("enabled")}
                      checked={r.enabled}
                      disabled={isDefault && r.enabled}
                      onChange={(on) => route(id, { enabled: on })}
                    />
                    <p className="platform-muted">
                      {isDefault
                        ? a("defaultStaysActive")
                        : r.enabled
                          ? null
                          : a("issueDisabled")}
                    </p>
                  </Stack>
                  {r.enabled &&
                    issues.map((issue) => (
                      <Notice
                        key={issue}
                        tone={issue === "loopback" ? "warning" : "neutral"}
                      >
                        {describe(id, issue)}
                      </Notice>
                    ))}
                  <Field
                    label={c("endpoint")}
                    hint={a("inheritHint", {
                      value: inherited(id, "endpoint") || "—",
                    })}
                    error={
                      pending[id].endpointError
                        ? a("endpointInvalid")
                        : attempted &&
                            isDefault &&
                            blocking.includes("notConfigured")
                          ? a("defaultNeedsEndpoint")
                          : undefined
                    }
                  >
                    <TextInput
                      type="url"
                      inputMode="url"
                      spellCheck={false}
                      placeholder={inherited(id, "endpoint")}
                      value={r.endpoint}
                      onChange={(e) => route(id, { endpoint: e.target.value })}
                    />
                  </Field>
                  <Field
                    label={c("model")}
                    hint={a("inheritHint", {
                      value: inherited(id, "model") || "—",
                    })}
                  >
                    <TextInput
                      maxLength={128}
                      spellCheck={false}
                      placeholder={inherited(id, "model")}
                      value={r.model}
                      onChange={(e) => route(id, { model: e.target.value })}
                    />
                  </Field>
                  <Field
                    label={c("key")}
                    hint={
                      data.keyStored[id] && !clear[id]
                        ? c("keySaved")
                        : id !== "ollama" && environment?.keys[id]
                          ? a("keyFromEnvironment")
                          : id === "ollama"
                            ? a("keyOptional")
                            : a("keyNone")
                    }
                    error={
                      attempted && isDefault && blocking.includes("keyMissing")
                        ? a("defaultNeedsKey", { provider: providerNames[id] })
                        : undefined
                    }
                  >
                    <TextInput
                      type="password"
                      autoComplete="new-password"
                      disabled={!data.encryptedStorageReady}
                      value={keys[id] ?? ""}
                      onChange={(e) => {
                        setSaved(false);
                        setKeys({ ...keys, [id]: e.target.value });
                      }}
                    />
                  </Field>
                  {data.keyStored[id] && (
                    <Checkbox
                      label={c("keyRemove")}
                      checked={clear[id] ?? false}
                      onChange={(e) => {
                        setSaved(false);
                        setClear({ ...clear, [id]: e.target.checked });
                      }}
                    />
                  )}
                  <Stack gap="2">
                    <div>
                      <Button
                        size="sm"
                        busy={tests[id] === "running"}
                        disabled={pending[id].endpointError}
                        onClick={() => void test(id)}
                      >
                        {a("test")}
                      </Button>
                    </div>
                    {outcome(id) ?? (
                      <p className="platform-muted">{a("testHint")}</p>
                    )}
                  </Stack>
                </Stack>
              </Card>
            );
          })}
        </div>
      </section>
      <p className="platform-muted">{c("keyHint")}</p>
      {saved && <Notice tone="positive">{c("saved")}</Notice>}
      {failure?.kind === "conflict" && (
        <Notice
          tone="danger"
          action={
            <Button
              onClick={() =>
                void fetchSettings()
                  .then((v) => {
                    load(v);
                    setFailure(undefined);
                  })
                  .catch(() => setLoadFailed(true))
              }
            >
              {a("reload")}
            </Button>
          }
        >
          {a("conflict")}
        </Notice>
      )}
      {failure?.kind === "sovereign" && (
        <Notice tone="danger">{c("sovereignRefused")}</Notice>
      )}
      {failure?.kind === "rejected" && (
        <Notice tone="danger" title={a("rejected")}>
          {failure.detail}
        </Notice>
      )}
      {failure?.kind === "retry" && <Notice tone="danger">{t("retry")}</Notice>}
      <div className="platform-form-actions">
        <Button tone="primary" type="submit" busy={busy}>
          {c("apply")}
        </Button>
      </div>
    </form>
  );
}
