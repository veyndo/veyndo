/** Connected shop dossier and reversible lifecycle controls; confirmations are explicit and revision guarded. */
import { useState } from "react";
import { useControlText } from "../shared/i18n/control-i18n";
import { usePlatformText } from "../shared/i18n/platform-i18n";
import { useCompanyText, type CompanyWord } from "../shared/i18n/company-i18n";
import { useLocale } from "../shared/i18n/i18n";
import {
  platformRequest as request,
  type ShopDetail,
  type Shop,
} from "./platform-api";
import { TrafficTable } from "./PlatformInfrastructure";
import { movesNow, ShopStatusBadge } from "./ShopStatus";
import { usePlatformOperationsText } from "../shared/i18n/platform-operations-i18n";
import { usePlatformAIText } from "../shared/i18n/platform-ai-i18n";
import {
  Badge,
  Button,
  Card,
  Field,
  LinkButton,
  Notice,
  TextInput,
} from "../kit/ui";
import Icon from "../shared/ui/Icon";
export default function PlatformShopDetail({
  data,
  token,
  onChanged,
}: {
  data: ShopDetail;
  token: string;
  onChanged: () => void;
}) {
  const { co } = useCompanyText();
  const o = usePlatformOperationsText(),
    c = useControlText(),
    t = usePlatformText(),
    a = usePlatformAIText(),
    { date, locale } = useLocale();
  const [action, setAction] = useState<Shop["status"]>(),
    [reason, setReason] = useState(""),
    [confirm, setConfirm] = useState(""),
    [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  const change = async () => {
    if (busy) return;
    setBusy(true);
    setError("");
    try {
      await request(token, `/api/platform/shops/${data.id}/status`, {
        status: action,
        revision: data.statusRevision,
        reason,
        confirmShopId: confirm,
      });
      setAction(undefined);
      setReason("");
      setConfirm("");
      onChanged();
    } catch {
      setError(t("retry"));
    } finally {
      setBusy(false);
    }
  };
  const business = Object.entries(data.business).filter(
    ([, v]) => typeof v === "string" && v,
  );
  return (
    <>
      <Card className="platform-dossier">
        <div className="platform-shop-heading">
          <span className="platform-shop-icon" aria-hidden="true">
            {data.name.slice(0, 1).toUpperCase()}
          </span>
          <div>
            <h2>{data.name}</h2>
            <code>{data.id}</code>
          </div>
          <ShopStatusBadge status={data.status} />
        </div>
        <dl className="platform-shop-stats">
          <div>
            <dt>{t("created")}</dt>
            <dd>{date(data.createdAt)}</dd>
          </div>
          {(["products", "customers", "apps"] as const).map((k) => (
            <div key={k}>
              <dt>{t(k)}</dt>
              <dd>{data.counts[k]}</dd>
            </div>
          ))}
        </dl>
        <div className="platform-shop-actions">
          <LinkButton
            size="sm"
            href={data.urls.storefrontUrl}
            target="_blank"
            rel="noreferrer"
          >
            {t("open")}
            <Icon name="arrow" size={14} />
          </LinkButton>
          <LinkButton
            size="sm"
            href={data.urls.studioUrl}
            target="_blank"
            rel="noreferrer"
          >
            {t("studio")}
            <Icon name="arrow" size={14} />
          </LinkButton>
        </div>
      </Card>
      <Card title={a("lifecycle")} level={2}>
        <p className="platform-muted">
          {movesNow(data.status) ? o("statusMoves") : c("lifecycleHint")}
        </p>
        {!movesNow(data.status) && (
          <div className="platform-form-actions platform-start">
            {data.status === "active" ? (
              <Button onClick={() => setAction("paused")}>{c("pause")}</Button>
            ) : (
              <Button onClick={() => setAction("active")}>
                {c("restore")}
              </Button>
            )}
            {data.status !== "archived" && (
              <Button tone="danger" onClick={() => setAction("archived")}>
                {c("trash")}
              </Button>
            )}
          </div>
        )}
        {action && (
          <form
            className="platform-lifecycle"
            onSubmit={(e) => {
              e.preventDefault();
              void change();
            }}
          >
            <h3>
              {c(
                action === "active"
                  ? "restore"
                  : action === "paused"
                    ? "pause"
                    : "trash",
              )}
            </h3>
            <Field label={c("reason")}>
              <TextInput
                autoFocus
                required
                maxLength={500}
                value={reason}
                onChange={(e) => setReason(e.target.value)}
              />
            </Field>
            {action === "archived" && (
              <Field label={c("confirmId")} hint={data.id}>
                <TextInput
                  required
                  value={confirm}
                  onChange={(e) => setConfirm(e.target.value)}
                />
              </Field>
            )}
            {error && <Notice tone="danger">{error}</Notice>}
            <div className="platform-form-actions">
              <Button disabled={busy} onClick={() => setAction(undefined)}>
                {t("cancel")}
              </Button>
              <Button
                type="submit"
                tone={action === "archived" ? "danger" : "primary"}
                busy={busy}
                disabled={action === "archived" && confirm !== data.id}
              >
                {c("apply")}
              </Button>
            </div>
          </form>
        )}
      </Card>
      <Card title={c("business")} level={2}>
        {business.length ? (
          <dl className="platform-facts">
            {business.map(([k, v]) => (
              <div key={k}>
                <dt>{co(k as CompanyWord) ?? k}</dt>
                <dd>{v}</dd>
              </div>
            ))}
          </dl>
        ) : (
          <p className="platform-empty-line">{a("noBusiness")}</p>
        )}
        <h3>{t("team")}</h3>
        {data.members.length ? (
          <div className="platform-table-scroll">
            <table className="platform-table">
              <tbody>
                {data.members.map((m) => (
                  <tr key={m.email}>
                    <td>{m.name}</td>
                    <td>{m.email}</td>
                    <td>{m.role}</td>
                    <td>
                      <Badge tone={m.active ? "positive" : "neutral"}>
                        {m.active ? c("active") : c("paused")}
                      </Badge>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : (
          <p className="platform-empty-line">{a("noMembers")}</p>
        )}
      </Card>
      <Card title={t("channels")} level={2}>
        {data.salesChannels.length ? (
          <div className="platform-channel-grid">
            {data.salesChannels.map((s) => {
              const names = s.configuration.name as
                Record<string, string> | undefined;
              const label =
                names?.[locale] ??
                names?.["en-GB"] ??
                Object.values(names ?? {})[0] ??
                s.id;
              const url = new URL(data.urls.storefrontUrl);
              url.searchParams.set("channel", s.id);
              return (
                <article className="platform-channel-card" key={s.id}>
                  <div className="platform-channel-head">
                    <h3>{label}</h3>
                    <Badge
                      tone={s.configuration.active ? "positive" : "neutral"}
                    >
                      {s.configuration.active ? c("active") : c("paused")}
                    </Badge>
                  </div>
                  <p className="platform-muted">
                    <code>{s.id}</code> {String(s.configuration.kind ?? "")}
                  </p>
                  <LinkButton
                    size="sm"
                    tone="ghost"
                    href={url.href}
                    target="_blank"
                    rel="noreferrer"
                  >
                    {t("open")}
                    <Icon name="arrow" size={14} />
                  </LinkButton>
                  <details className="platform-details">
                    <summary>{c("channelConfiguration")}</summary>
                    <pre>{JSON.stringify(s.configuration, null, 2)}</pre>
                  </details>
                </article>
              );
            })}
          </div>
        ) : (
          <p className="platform-empty-line">{a("noChannels")}</p>
        )}
      </Card>
      <Card title={t("traffic")} level={2}>
        <p className="platform-muted">{t("trafficNote")}</p>
        {data.traffic.length ? (
          <TrafficTable rows={data.traffic} />
        ) : (
          <p className="platform-empty-line">{a("noTraffic")}</p>
        )}
      </Card>
    </>
  );
}
