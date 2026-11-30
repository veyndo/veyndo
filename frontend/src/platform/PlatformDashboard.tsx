/** Aggregate statistics from PostgreSQL; recorded orders and confirmed money remain visibly separate. */
import HTTPResponses from "./HTTPResponses";
import { Card, EmptyState } from "../kit/ui";
import Icon, { type IconName } from "../shared/ui/Icon";
import { useLocale } from "../shared/i18n/i18n";
import { usePlatformText } from "../shared/i18n/platform-i18n";
import { usePlatformAIText } from "../shared/i18n/platform-ai-i18n";
import type { Amount, Overview, ShopDetail } from "./platform-api";
export function Amounts({ amounts }: { amounts: Amount[] }) {
  const t = usePlatformText(),
    { locale } = useLocale();
  const money = (value: string, currency: string) => {
    try {
      return new Intl.NumberFormat(locale, {
        style: "currency",
        currency,
      }).format(Number(value));
    } catch {
      return `${value} ${currency}`;
    }
  };
  return (
    <Card title={t("booked")} level={2}>
      {amounts.length ? (
        <div className="platform-money-list">
          {amounts.map((a) => (
            <div className="platform-money" key={a.currency}>
              <strong>{a.currency}</strong>
              <div>
                <small>{t("booked")}</small>
                <b>{money(a.booked, a.currency)}</b>
              </div>
              <div>
                <small>{t("simulated")}</small>
                <b>{money(a.simulated, a.currency)}</b>
              </div>
              <div>
                <small>{t("captured")}</small>
                <b>{money(a.captured, a.currency)}</b>
              </div>
            </div>
          ))}
        </div>
      ) : (
        <p className="platform-empty-line">{t("noMoney")}</p>
      )}
      <p className="platform-muted">{t("moneyNote")}</p>
    </Card>
  );
}
export default function PlatformDashboard({
  data,
  detail,
}: {
  data: Overview;
  detail?: ShopDetail;
}) {
  const t = usePlatformText(),
    a = usePlatformAIText(),
    { number } = useLocale();
  if (detail) {
    const max = Math.max(1, ...detail.timeline.map((x) => x.orders));
    return (
      <>
        <Amounts amounts={detail.amounts} />
        <Card title={t("volume")} level={2}>
          <div className="platform-bars" aria-hidden="true">
            {detail.timeline.map((x) => (
              <div
                key={x.day}
                title={`${x.day}: ${x.orders}`}
                style={{ height: `${Math.max(2, (x.orders / max) * 100)}%` }}
              />
            ))}
          </div>
          <details className="platform-details">
            <summary>{t("orders")}</summary>
            <div className="platform-table-scroll">
              <table className="platform-table">
                <thead>
                  <tr>
                    <th>{t("created")}</th>
                    <th>{t("orders")}</th>
                  </tr>
                </thead>
                <tbody>
                  {detail.timeline.map((x) => (
                    <tr key={x.day}>
                      <td>{x.day}</td>
                      <td>{number(x.orders)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </details>
        </Card>
      </>
    );
  }
  const cards: [Parameters<typeof t>[0], number, IconName][] = [
    ["shops", data.shops, "building"],
    ["orders", data.orders, "box"],
    ["customers", data.customers, "people"],
    ["products", data.products, "layers"],
    ["users", data.merchantUsers, "agents"],
    ["sandboxes", data.sandboxes, "frame"],
    ["events", data.pendingEvents, "pulse"],
  ];
  return (
    <>
      <div className="platform-stats">
        {cards.map(([key, value, icon]) => (
          <div key={key} className="platform-stat">
            <span className="platform-stat-icon" aria-hidden="true">
              <Icon name={icon} size={18} />
            </span>
            <span>{t(key)}</span>
            <strong>{number(value)}</strong>
          </div>
        ))}
      </div>
      <p className="platform-muted">{t("windowNote")}</p>
      <Amounts amounts={data.amounts} />
      <Card title={t("traffic")} level={2}>
        {data.channels.length ? (
          <div className="platform-channel-list">
            {data.channels.map((c) => (
              <div key={c.channel}>
                <span className="platform-channel-name">{c.channel}</span>
                <b>{number(c.calls)}</b>
                <HTTPResponses traffic={c} />
              </div>
            ))}
          </div>
        ) : (
          <EmptyState title={a("noTraffic")} />
        )}
        <p className="platform-muted">{t("trafficNote")}</p>
      </Card>
    </>
  );
}
