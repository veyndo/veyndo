/** onX partner connections: connect with a scoped key shown once, pause, revoke, and read or replay each partner's event log. */
import {
  Badge,
  Button,
  Card,
  Checkbox,
  Field,
  Notice,
  Select,
  TextInput,
  VisuallyHidden,
} from "../../../../../frontend/src/kit/ui";
import { useEffect, useRef, useState } from "react";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import {
  useRead,
  useSetRead,
} from "../../../../../frontend/src/admin/shell/useRead";
import ConfirmDialog from "../../../../../frontend/src/shared/ui/ConfirmDialog";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { contentText } from "../../../../../frontend/src/shared/i18n/content-language";
import { useOnxPartnerText, type OnxPartnerWord } from "./onx-partners-i18n";

type Capability = "read" | "fulfill" | "capture";
type Partner = {
  id: string;
  name: string;
  capabilities: Capability[];
  events: string[];
  salesChannelId: string | null;
  locale: string | null;
  active: boolean;
  revision: number;
  pendingEvents: number;
  createdAt: string;
};
type Partners = {
  partners: Partner[];
  eventTypes: string[];
  capabilities: Capability[];
};
type Channel = {
  id: string;
  data: {
    name: Record<string, string>;
    kind: string;
    active: boolean;
    locales: string[];
  };
};
type Delivery = {
  eventId: string;
  type: string;
  orderId: string | null;
  state: "pending" | "delivered" | "acknowledged";
  attempts: number;
  occurredAt: string;
};
const PATH = "/api/onx/partners";
const STATE_WORD: Record<Delivery["state"], OnxPartnerWord> = {
  pending: "statePending",
  delivered: "stateDelivered",
  acknowledged: "stateAcknowledged",
};

/** One partner's event log, newest first, with paging and redelivery. */
function EventLog({
  partner,
  request,
}: {
  partner: Partner;
  request: RequestFn;
}) {
  const t = useOnxPartnerText();
  const { locale } = useLocale();
  const [events, setEvents] = useState<Delivery[]>([]),
    [next, setNext] = useState<string | null>(null),
    [error, setError] = useState(""),
    [notice, setNotice] = useState(false);
  const id = encodeURIComponent(partner.id);
  const load = async (before?: string) => {
    setError("");
    try {
      const page = await request(
        before
          ? `/api/onx/partners/${id}/events?before=${encodeURIComponent(before)}`
          : `/api/onx/partners/${id}/events`,
      );
      setEvents((current) =>
        before ? [...current, ...page.events] : page.events,
      );
      setNext(page.next);
    } catch (e) {
      setError((e as Error).message);
    }
  };
  useEffect(() => {
    void load();
    // The log reloads when another partner is opened.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [partner.id]);
  const redeliver = async (event: Delivery) => {
    setError("");
    setNotice(false);
    try {
      await request(
        `/api/onx/partners/${id}/events/${encodeURIComponent(event.eventId)}/redeliver`,
        {},
        "POST",
      );
      setNotice(true);
      await load();
    } catch (e) {
      setError((e as Error).message);
    }
  };
  return (
    <section className="onx-event-log">
      <h3>
        {t("log")} · {partner.name}
      </h3>
      {!events.length && <p>{t("noEvents")}</p>}
      {events.length > 0 && (
        <table>
          <thead>
            <tr>
              <th scope="col">{t("event")}</th>
              <th scope="col">{t("order")}</th>
              <th scope="col">{t("state")}</th>
              <th scope="col">{t("attempts")}</th>
              <th scope="col">{t("time")}</th>
              <th scope="col">
                <VisuallyHidden>{t("redeliver")}</VisuallyHidden>
              </th>
            </tr>
          </thead>
          <tbody>
            {events.map((e) => (
              <tr key={e.eventId}>
                <td>
                  <code>{e.type}</code>
                </td>
                <td>
                  <code>{e.orderId}</code>
                </td>
                <td>{t(STATE_WORD[e.state])}</td>
                <td>{e.attempts}</td>
                <td>
                  <time dateTime={e.occurredAt}>
                    {new Date(e.occurredAt).toLocaleString(locale)}
                  </time>
                </td>
                <td>
                  {e.state !== "pending" && (
                    <Button tone="secondary" onClick={() => void redeliver(e)}>
                      {t("redeliver")}
                    </Button>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {next && (
        <Button tone="secondary" onClick={() => void load(next)}>
          {t("more")}
        </Button>
      )}
      {notice && <p role="status">{t("queued")}</p>}
      {error && <Notice tone="danger">{error}</Notice>}
    </section>
  );
}

export default function OnxPartners({ request }: { request: RequestFn }) {
  const t = useOnxPartnerText();
  const { locale } = useLocale();
  const current = useRef(request);
  current.current = request;
  const accessRead = useRead(request, "/api/auth/access");
  const access: string[] = accessRead.data?.permissions ?? [];
  const manage = access.includes("team.manage");
  const list = useRead<Partners>(request, manage ? PATH : null);
  const automation = useRead(
    request,
    manage && access.includes("settings.read") ? "/api/automation" : null,
  );
  const setRead = useSetRead(request);
  const channels: Channel[] = (automation.data?.channels ?? []).filter(
    (c: Channel) => c.data.kind === "marketplace" && c.data.active,
  );
  const partners = list.data?.partners ?? [];
  const eventTypes = list.data?.eventTypes ?? [];
  const [name, setName] = useState(""),
    [capabilities, setCapabilities] = useState<Capability[]>(["read"]),
    [events, setEvents] = useState<string[]>([]),
    [channel, setChannel] = useState(""),
    [language, setLanguage] = useState(""),
    [days, setDays] = useState(90),
    [created, setCreated] = useState<{
      key: string;
      workspace: string;
      endpoint: string;
    } | null>(null),
    [busy, setBusy] = useState(false),
    [actionError, setError] = useState(""),
    [revoke, setRevoke] = useState<Partner | null>(null),
    [open, setOpen] = useState<Partner | null>(null);
  const error =
    actionError ||
    (list.error as Error | undefined)?.message ||
    (automation.error as Error | undefined)?.message ||
    "";
  const capture = capabilities.includes("capture");
  const selected = channels.find((c) => c.id === channel);
  useEffect(() => {
    setCreated(null);
    setOpen(null);
    setRevoke(null);
    setError("");
  }, [request]);
  const reload = async () => setRead(PATH, await request(PATH));
  const toggle = <T,>(list: T[], value: T, on: boolean) =>
    on ? [...list, value] : list.filter((v) => v !== value);
  const connect = async () => {
    setBusy(true);
    setError("");
    setCreated(null);
    try {
      const result = await request(
        PATH,
        {
          name: name.trim(),
          capabilities,
          events,
          expiresInDays: days,
          ...(capture ? { salesChannelId: channel, locale: language } : {}),
        },
        "POST",
      );
      if (current.current !== request) return;
      setCreated({
        key: result.key,
        workspace: result.workspace,
        endpoint: result.endpoint,
      });
      setName("");
      await reload();
    } catch (e) {
      if (current.current === request) setError((e as Error).message);
    } finally {
      if (current.current === request) setBusy(false);
    }
  };
  const save = async (p: Partner, change: Partial<Partner>) => {
    setError("");
    try {
      await request(
        `${PATH}/${encodeURIComponent(p.id)}`,
        { revision: p.revision, ...change },
        "PUT",
      );
      await reload();
    } catch (e) {
      setError((e as Error).message);
    }
  };
  const revokeNow = async (p: Partner) => {
    setError("");
    try {
      await request(`${PATH}/${encodeURIComponent(p.id)}`, undefined, "DELETE");
      setRevoke(null);
      await reload();
    } catch (e) {
      setError((e as Error).message);
    }
  };
  if (!manage) return null;
  return (
    <Card className="api-key-panel onx-partners">
      <h2>{t("title")}</h2>
      <p>{t("intro")}</p>
      <p>{t("manageHint")}</p>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void connect();
        }}
      >
        <fieldset disabled={busy}>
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
                required
                type="number"
                min={1}
                max={90}
                step={1}
                value={Number.isFinite(days) ? days : ""}
                onChange={(e) => setDays(e.target.valueAsNumber)}
              />
            </Field>
          </div>
          <fieldset>
            <legend>{t("capabilities")}</legend>
            {(list.data?.capabilities ?? []).map((c) => (
              <Checkbox
                key={c}
                label={t(c)}
                checked={capabilities.includes(c)}
                onChange={(e) =>
                  setCapabilities(toggle(capabilities, c, e.target.checked))
                }
              />
            ))}
          </fieldset>
          {capture && (
            <div className="api-key-fields">
              <Field label={t("channel")}>
                <Select
                  required
                  value={channel}
                  onChange={(e) => {
                    setChannel(e.target.value);
                    setLanguage("");
                  }}
                >
                  <option value="" />
                  {channels.map((c) => (
                    <option key={c.id} value={c.id}>
                      {contentText(c.data.name, locale, locale) || c.id}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label={t("language")}>
                <Select
                  required
                  value={language}
                  onChange={(e) => setLanguage(e.target.value)}
                >
                  <option value="" />
                  {(selected?.data.locales ?? []).map((l) => (
                    <option key={l} value={l}>
                      {l}
                    </option>
                  ))}
                </Select>
              </Field>
              {!channels.length && (
                <Notice tone="warning">{t("noChannel")}</Notice>
              )}
            </div>
          )}
          <fieldset>
            <legend>{t("events")}</legend>
            <p>{t("eventsHint")}</p>
            {eventTypes.map((type) => (
              <Checkbox
                key={type}
                label={type}
                checked={events.includes(type)}
                onChange={(e) =>
                  setEvents(toggle(events, type, e.target.checked))
                }
              />
            ))}
          </fieldset>
          <Button
            tone="primary"
            type="submit"
            disabled={
              !name.trim() ||
              !capabilities.length ||
              (capture && (!channel || !language)) ||
              !Number.isInteger(days) ||
              days < 1 ||
              days > 90
            }
          >
            {t("connect")}
          </Button>
        </fieldset>
      </form>
      {created && (
        <div className="api-key-secret" role="status">
          <p>{t("keyOnce")}</p>
          <code>{created.key}</code>
          <dl>
            <dt>{t("endpoint")}</dt>
            <dd>
              <code>{created.endpoint}</code>
            </dd>
            <dt>{t("workspace")}</dt>
            <dd>
              <code>{created.workspace}</code>
            </dd>
          </dl>
          <Button tone="secondary" onClick={() => setCreated(null)}>
            {t("clearKey")}
          </Button>
        </div>
      )}
      {!partners.length && <p>{t("none")}</p>}
      {partners.map((p) => (
        <div className="app-access-key" key={p.id}>
          <strong>{p.name}</strong>
          <Badge tone={p.active ? "positive" : "neutral"}>
            {t(p.active ? "active" : "paused")}
          </Badge>
          <small>{p.capabilities.map((c) => t(c)).join(" · ")}</small>
          {p.salesChannelId && <code>{p.salesChannelId}</code>}
          <small>
            {t("pending")}: {p.pendingEvents}
          </small>
          <Button
            tone="secondary"
            onClick={() => setOpen(open?.id === p.id ? null : p)}
          >
            {t(open?.id === p.id ? "hideLog" : "log")}
          </Button>
          <Button
            tone="secondary"
            onClick={() => void save(p, { active: !p.active })}
          >
            {t(p.active ? "pause" : "resume")}
          </Button>
          <Button tone="danger" onClick={() => setRevoke(p)}>
            {t("revoke")}
          </Button>
        </div>
      ))}
      {open && <EventLog partner={open} request={request} />}
      {error && <Notice tone="danger">{error}</Notice>}
      {revoke && (
        <ConfirmDialog
          title={t("revoke")}
          confirmLabel={t("revoke")}
          onCancel={() => setRevoke(null)}
          onConfirm={() => void revokeNow(revoke)}
        >
          <p>{t("revokeHint")}</p>
        </ConfirmDialog>
      )}
    </Card>
  );
}
