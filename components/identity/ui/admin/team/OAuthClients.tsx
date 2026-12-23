/** OAuth 2.0 client credentials: create a scoped machine client (secret shown once), rotate its secret with a one-hour overlap and revoke it. */
import {
  Badge,
  Button,
  Card,
  Checkbox,
  Field,
  Notice,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import { useEffect, useRef, useState } from "react";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import {
  useRead,
  useSetRead,
} from "../../../../../frontend/src/admin/shell/useRead";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import ConfirmDialog from "../../../../../frontend/src/shared/ui/ConfirmDialog";
import PermissionPicker from "./PermissionPicker";
import { usePermissionText } from "./permission-i18n";
import { useOAuthClientText } from "./oauth-clients-i18n";

type Client = {
  id: string;
  name: string;
  scopes: string[];
  tokenLifetimeSeconds: number;
  expiresAt: string;
  revokedAt: string | null;
  revision: number;
  lastUsedAt: string | null;
};
const PATH = "/api/workspace/oauth-clients";

export default function OAuthClients({ request }: { request: RequestFn }) {
  const t = useOAuthClientText();
  const { locale } = useLocale();
  const pt = usePermissionText();
  const current = useRef(request);
  current.current = request;
  const accessRead = useRead(request, "/api/auth/access");
  const access: string[] = accessRead.data?.permissions ?? [];
  const manage =
    access.includes("team.manage") && accessRead.data?.personalSession === true;
  const list = useRead(request, manage ? PATH : null);
  const setRead = useSetRead(request);
  const clients: Client[] = list.data?.elements ?? [];
  const [name, setName] = useState(""),
    [days, setDays] = useState(90),
    [lifetime, setLifetime] = useState(3600),
    [scopes, setScopes] = useState<string[]>([]),
    [grace, setGrace] = useState(true),
    [shown, setShown] = useState<{ id: string; secret: string } | null>(null),
    [revoke, setRevoke] = useState<Client | null>(null),
    [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  useEffect(() => {
    setShown(null);
    setError("");
  }, [request]);
  const reload = async () => setRead(PATH, await request(PATH));
  const run = async (work: () => Promise<void>) => {
    setBusy(true);
    setError("");
    try {
      await work();
      await reload();
    } catch (e) {
      if (current.current === request) setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  return (
    <Card className="api-key-panel">
      <h2>{t("title")}</h2>
      <p>{t("intro")}</p>
      {!manage && <p>{t("personalHint")}</p>}
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void run(async () => {
            const r = await request(
              PATH,
              {
                name: name.trim(),
                scopes,
                expiresInDays: days,
                tokenLifetimeSeconds: lifetime,
              },
              "POST",
            );
            setShown({ id: r.clientId, secret: r.clientSecret });
            setName("");
            setScopes([]);
          });
        }}
      >
        <fieldset disabled={!manage || busy}>
          <div className="api-key-fields">
            <Field label={t("name")}>
              <TextInput
                required
                maxLength={100}
                value={name}
                onChange={(e) => setName(e.target.value)}
              />
            </Field>
            <Field label={t("days")}>
              <TextInput
                type="number"
                min={1}
                max={365}
                value={days}
                onChange={(e) => setDays(e.target.valueAsNumber)}
              />
            </Field>
            <Field label={t("lifetime")}>
              <TextInput
                type="number"
                min={60}
                max={86400}
                value={lifetime}
                onChange={(e) => setLifetime(e.target.valueAsNumber)}
              />
            </Field>
          </div>
          <h3>{t("scopes")}</h3>
          <PermissionPicker
            available={access.filter((p) => p !== "*")}
            value={scopes}
            onChange={setScopes}
          />
          <Button
            tone="primary"
            type="submit"
            disabled={!name.trim() || !scopes.length}
          >
            {t("create")}
          </Button>
        </fieldset>
      </form>
      {shown && (
        <div className="api-secret">
          <p>{t("once")}</p>
          <Field label={t("clientId")}>
            <TextInput readOnly value={shown.id} />
          </Field>
          <Field label={t("secret")}>
            <TextInput
              readOnly
              type="password"
              autoComplete="off"
              value={shown.secret}
            />
          </Field>
          <Button onClick={() => setShown(null)}>{t("clear")}</Button>
        </div>
      )}
      <Checkbox
        label={t("grace")}
        checked={grace}
        onChange={(e) => setGrace(e.target.checked)}
      />
      {clients.map((c) => (
        <article className="api-key-row" key={c.id}>
          <div>
            <strong>{c.name}</strong> <code>{c.id}</code>{" "}
            {c.revokedAt && <Badge tone="danger">{t("revoked")}</Badge>}
            <p>{c.scopes.map((p) => `${pt(p)} (${p})`).join(" · ")}</p>
            <small>
              {t("expires")}: {new Date(c.expiresAt).toLocaleString(locale)} ·{" "}
              {t("lastUsed")}:{" "}
              {c.lastUsedAt
                ? new Date(c.lastUsedAt).toLocaleString(locale)
                : t("never")}
            </small>
          </div>
          {!c.revokedAt && (
            <div>
              <Button
                disabled={busy}
                onClick={() =>
                  void run(async () => {
                    const r = await request(
                      `${PATH}/${encodeURIComponent(c.id)}/rotate`,
                      { graceSeconds: grace ? 3600 : 0 },
                      "POST",
                    );
                    setShown({ id: c.id, secret: r.clientSecret });
                  })
                }
              >
                {t("rotate")}
              </Button>
              <Button
                tone="danger"
                disabled={busy}
                onClick={() => setRevoke(c)}
              >
                {t("revoke")}
              </Button>
            </div>
          )}
        </article>
      ))}
      {revoke && (
        <ConfirmDialog
          title={t("revokeTitle")}
          confirmLabel={t("revoke")}
          onCancel={() => setRevoke(null)}
          onConfirm={() => {
            const target = revoke;
            setRevoke(null);
            void run(async () => {
              await request(
                `${PATH}/${encodeURIComponent(target.id)}`,
                undefined,
                "DELETE",
              );
            });
          }}
        >
          <p>{t("revokeBody")}</p>
        </ConfirmDialog>
      )}
      {error && <Notice tone="danger">{error}</Notice>}
    </Card>
  );
}
