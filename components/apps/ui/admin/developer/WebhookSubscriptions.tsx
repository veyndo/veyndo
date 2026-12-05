/** Merchant webhooks without an app: add an endpoint with event kinds (secret shown once), pause, rotate, delete, send a test and read or replay the delivery log. */
import {
  Badge,
  Button,
  Card,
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
import ConfirmDialog from "../../../../../frontend/src/shared/ui/ConfirmDialog";
import { useWebhookText, type WebhookWord } from "./webhooks-i18n";

type Webhook = {
  id: string;
  name: string;
  url: string;
  events: string[];
  active: boolean;
  revision: number;
  secretFingerprint: string;
};
type Handoff = {
  eventId: number;
  kind: string;
  state: string;
  attempts: number;
  error: string | null;
};
type Attempt = { id: string; state: string; attempts: number; result: unknown };
const PATH = "/api/merchant/webhooks";
const hookPath = (id: string): `/api/merchant/webhooks/${string}` =>
  `/api/merchant/webhooks/${encodeURIComponent(id)}`;
const STATES = [
  "queued",
  "running",
  "handed_off",
  "skipped",
  "failed",
  "completed",
  "uncertain",
];
const stateWord = (s: string) =>
  STATES.includes(s) ? (s as WebhookWord) : "queued";

function DeliveryLog({ hook, request }: { hook: Webhook; request: RequestFn }) {
  const t = useWebhookText();
  const [log, setLog] = useState<{
      handoffs: Handoff[];
      deliveries: Attempt[] | null;
    }>({ handoffs: [], deliveries: [] }),
    [notice, setNotice] = useState(""),
    [error, setError] = useState("");
  const base = hookPath(hook.id);
  const load = async () => {
    try {
      setLog(await request(`${base}/deliveries`));
    } catch (e) {
      setError((e as Error).message);
    }
  };
  useEffect(() => {
    void load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [hook.id]);
  return (
    <section className="onx-event-log">
      <h3>
        {t("log")} · {hook.name}
      </h3>
      {!log.handoffs.length && <p>{t("noDeliveries")}</p>}
      {log.handoffs.length > 0 && (
        <table>
          <thead>
            <tr>
              <th scope="col">{t("event")}</th>
              <th scope="col">{t("state")}</th>
              <th scope="col">{t("attempts")}</th>
              <th scope="col">{t("replay")}</th>
            </tr>
          </thead>
          <tbody>
            {log.handoffs.map((h) => (
              <tr key={h.eventId}>
                <td>
                  <code>{h.kind}</code> #{h.eventId}
                </td>
                <td>{t(stateWord(h.state))}</td>
                <td>{h.attempts}</td>
                <td>
                  {["handed_off", "failed", "skipped"].includes(h.state) && (
                    <Button
                      tone="secondary"
                      onClick={async () => {
                        setError("");
                        try {
                          await request(
                            `${base}/deliveries/${h.eventId}/replay`,
                            {},
                            "POST",
                          );
                          setNotice(t("replayed"));
                          await load();
                        } catch (e) {
                          setError((e as Error).message);
                        }
                      }}
                    >
                      {t("replay")}
                    </Button>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {!!log.deliveries?.length && (
        <>
          <h4>{t("attemptsLog")}</h4>
          <ul>
            {log.deliveries.map((d) => (
              <li key={d.id}>
                <code>{d.id}</code> · {t(stateWord(d.state))} · {d.attempts}
              </li>
            ))}
          </ul>
        </>
      )}
      {notice && <p role="status">{notice}</p>}
      {error && <Notice tone="danger">{error}</Notice>}
    </section>
  );
}

export default function WebhookSubscriptions({
  request,
}: {
  request: RequestFn;
}) {
  const t = useWebhookText();
  const current = useRef(request);
  current.current = request;
  const accessRead = useRead(request, "/api/auth/access");
  const access: string[] = accessRead.data?.permissions ?? [];
  const read = access.includes("developer.read");
  const manage = access.includes("developer.manage");
  const list = useRead(request, read ? PATH : null);
  const setRead = useSetRead(request);
  const hooks: Webhook[] = list.data?.elements ?? [];
  const [name, setName] = useState(""),
    [url, setUrl] = useState(""),
    [events, setEvents] = useState("order.placed"),
    [secret, setSecret] = useState(""),
    [open, setOpen] = useState<Webhook | null>(null),
    [remove, setRemove] = useState<Webhook | null>(null),
    [notice, setNotice] = useState(""),
    [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  useEffect(() => {
    setSecret("");
    setOpen(null);
  }, [request]);
  const run = async (work: () => Promise<void>) => {
    setBusy(true);
    setError("");
    setNotice("");
    try {
      await work();
      setRead(PATH, await request(PATH));
    } catch (e) {
      if (current.current === request) setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  const base = (h: Webhook) => hookPath(h.id);
  if (!read) return null;
  return (
    <Card className="api-key-panel">
      <h2>{t("title")}</h2>
      <p>{t("intro")}</p>
      {!manage && <p>{t("manageHint")}</p>}
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void run(async () => {
            const kinds = events
              .split(",")
              .map((s) => s.trim())
              .filter(Boolean);
            const r = await request(
              PATH,
              { name: name.trim(), url: url.trim(), events: kinds },
              "POST",
            );
            setSecret(r.secret);
            setName("");
            setUrl("");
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
            <Field label={t("url")}>
              <TextInput
                required
                type="url"
                maxLength={2000}
                value={url}
                onChange={(e) => setUrl(e.target.value)}
              />
            </Field>
            <Field label={t("events")}>
              <TextInput
                required
                value={events}
                onChange={(e) => setEvents(e.target.value)}
              />
            </Field>
          </div>
          <Button
            tone="primary"
            type="submit"
            disabled={!name.trim() || !url.trim()}
          >
            {t("create")}
          </Button>
        </fieldset>
      </form>
      {secret && (
        <div className="api-secret">
          <p>{t("once")}</p>
          <Field label={t("secret")}>
            <TextInput
              readOnly
              type="password"
              autoComplete="off"
              value={secret}
            />
          </Field>
          <Button onClick={() => setSecret("")}>{t("hide")}</Button>
        </div>
      )}
      {hooks.map((h) => (
        <article className="api-key-row" key={h.id}>
          <div>
            <strong>{h.name}</strong>{" "}
            {!h.active && <Badge>{t("paused")}</Badge>}
            <p>
              <code>{h.url}</code> · {h.events.join(", ")}
            </p>
          </div>
          <div>
            <Button onClick={() => setOpen(open?.id === h.id ? null : h)}>
              {t("log")}
            </Button>
            {manage && (
              <>
                <Button
                  disabled={busy}
                  onClick={() =>
                    void run(async () => {
                      await request(`${base(h)}/test`, {}, "POST");
                      setNotice(t("testQueued"));
                    })
                  }
                >
                  {t("test")}
                </Button>
                <Button
                  disabled={busy}
                  onClick={() =>
                    void run(async () => {
                      await request(
                        base(h),
                        {
                          name: h.name,
                          url: h.url,
                          events: h.events,
                          active: !h.active,
                          revision: h.revision,
                        },
                        "PUT",
                      );
                    })
                  }
                >
                  {t(h.active ? "pause" : "resume")}
                </Button>
                <Button
                  disabled={busy}
                  onClick={() =>
                    void run(async () => {
                      const r = await request(
                        `${base(h)}/rotate-secret`,
                        { revision: h.revision, graceSeconds: 3600 },
                        "POST",
                      );
                      setSecret(r.secret);
                    })
                  }
                >
                  {t("rotate")}
                </Button>
                <Button
                  tone="danger"
                  disabled={busy}
                  onClick={() => setRemove(h)}
                >
                  {t("remove")}
                </Button>
              </>
            )}
          </div>
        </article>
      ))}
      {open && <DeliveryLog hook={open} request={request} />}
      {remove && (
        <ConfirmDialog
          title={t("removeTitle")}
          confirmLabel={t("remove")}
          onCancel={() => setRemove(null)}
          onConfirm={() => {
            const target = remove;
            setRemove(null);
            void run(async () => {
              await request(
                `${base(target)}?revision=${target.revision}`,
                undefined,
                "DELETE",
              );
            });
          }}
        >
          <p>{t("removeBody")}</p>
        </ConfirmDialog>
      )}
      {notice && <p role="status">{notice}</p>}
      {error && <Notice tone="danger">{error}</Notice>}
    </Card>
  );
}
