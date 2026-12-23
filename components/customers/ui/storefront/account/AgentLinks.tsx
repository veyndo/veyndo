/** Shoppers link personal agents with explicit per-scope consent, set spending limits and the approval mode, approve or decline waiting purchases, revoke access and delete an agent profile. */
import { useEffect, useState } from "react";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useAgentLinkText, type AgentLinkWord } from "./agent-links-i18n";
import {
  useAgentLinks,
  type AgentLink,
  type AgentScope,
  type ApprovalMode,
  type LinkControls,
  type Period,
} from "./useAgentLinks";
import "./agent-links.css";

const scopeWords: Record<AgentScope, AgentLinkWord> = {
  catalog: "scopeCatalog",
  cart: "scopeCart",
  purchase: "scopePurchase",
  orders: "scopeOrders",
  profile: "scopeProfile",
};
const modeWords: Record<ApprovalMode, AgentLinkWord> = {
  always: "modeAlways",
  over_limit: "modeOverLimit",
  never: "modeNever",
};
const periods: Period[] = ["day", "week", "month"];
const spentWords: Record<Period, AgentLinkWord> = {
  day: "spentDay",
  week: "spentWeek",
  month: "spentMonth",
};

/** Minor units of a currency, from the platform's currency data. */
function digits(currency: string) {
  return (
    new Intl.NumberFormat("en", {
      style: "currency",
      currency,
    }).resolvedOptions().maximumFractionDigits ?? 2
  );
}

function useMoney() {
  const { locale } = useLocale();
  return (minor: number, currency: string) =>
    new Intl.NumberFormat(locale, { style: "currency", currency }).format(
      minor / 10 ** digits(currency),
    );
}

/** Spending limits and approval mode, entered in major units of the link currency. */
function ControlsForm({
  value,
  onChange,
}: {
  value: LinkControls;
  onChange: (next: LinkControls) => void;
}) {
  const t = useAgentLinkText();
  const currency = value.currency ?? "EUR";
  const scale = 10 ** digits(currency);
  const amount = (minor: number | null) =>
    minor === null ? "" : String(minor / scale);
  const minor = (text: string) =>
    text.trim() === "" ? null : Math.max(0, Math.round(Number(text) * scale));
  // The typed text stays as entered ("75." on the way to "75.50"); only its minor-unit value is reported.
  const [typed, setTyped] = useState({
    order: amount(value.orderLimitMinor),
    period: amount(value.periodLimitMinor),
  });
  useEffect(() => {
    setTyped((v) => ({
      order:
        minor(v.order) === value.orderLimitMinor
          ? v.order
          : amount(value.orderLimitMinor),
      period:
        minor(v.period) === value.periodLimitMinor
          ? v.period
          : amount(value.periodLimitMinor),
    }));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [value.orderLimitMinor, value.periodLimitMinor, scale]);
  return (
    <div className="agent-link-controls">
      <fieldset>
        <legend>{t("approvalMode")}</legend>
        {(Object.keys(modeWords) as ApprovalMode[]).map((mode) => (
          <label key={mode}>
            <input
              type="radio"
              checked={value.approvalMode === mode}
              onChange={() => onChange({ ...value, approvalMode: mode })}
            />
            {t(modeWords[mode])}
          </label>
        ))}
      </fieldset>
      <label>
        {t("orderLimit", { currency })}
        <input
          inputMode="decimal"
          placeholder={t("noLimit")}
          value={typed.order}
          onChange={(e) => {
            setTyped({ ...typed, order: e.target.value });
            onChange({ ...value, orderLimitMinor: minor(e.target.value) });
          }}
        />
      </label>
      <label>
        {t("periodLimit", { currency })}
        <input
          inputMode="decimal"
          placeholder={t("noLimit")}
          value={typed.period}
          onChange={(e) => {
            setTyped({ ...typed, period: e.target.value });
            onChange({ ...value, periodLimitMinor: minor(e.target.value) });
          }}
        />
      </label>
      <label>
        {t("period")}
        <select
          value={value.period}
          onChange={(e) =>
            onChange({ ...value, period: e.target.value as Period })
          }
        >
          {periods.map((p) => (
            <option key={p} value={p}>
              {t(p)}
            </option>
          ))}
        </select>
      </label>
    </div>
  );
}

/** Only the spending controls of a link, as the save request sends them. */
function linkControls(link: AgentLink): LinkControls {
  return {
    orderLimitMinor: link.orderLimitMinor,
    period: link.period,
    periodLimitMinor: link.periodLimitMinor,
    currency: link.currency,
    approvalMode: link.approvalMode,
  };
}

function LinkCard({
  link,
  busy,
  onSave,
  onRevoke,
  onRemove,
}: {
  link: AgentLink;
  busy: boolean;
  onSave: (controls: LinkControls) => void;
  onRevoke: () => void;
  onRemove: () => void;
}) {
  const t = useAgentLinkText(),
    money = useMoney();
  const { locale } = useLocale();
  const [controls, setControls] = useState<LinkControls>(() =>
    linkControls(link),
  );
  useEffect(() => setControls(linkControls(link)), [link]);
  const currency = link.currency ?? "EUR";
  return (
    <article className="agent-link-card">
      <header>
        <strong>{link.agentName}</strong>
        <small>{t(link.status === "active" ? "active" : "revoked")}</small>
      </header>
      <ul>
        {link.scopes.map((s) => (
          <li key={s}>{t(scopeWords[s])}</li>
        ))}
      </ul>
      <p className="account-muted agent-link-facts">
        <span>{t("purchases", { count: link.purchases })}</span>
        {typeof link.spentMinor === "number" && (
          <span>
            {t(spentWords[link.period], {
              amount: money(link.spentMinor, currency),
            })}
          </span>
        )}
        {typeof link.leftMinor === "number" && link.status === "active" && (
          <span>{t("left", { amount: money(link.leftMinor, currency) })}</span>
        )}
        {link.lastUsedAt && (
          <span>
            {t("lastUsed", {
              date: new Date(link.lastUsedAt * 1000).toLocaleDateString(locale),
            })}
          </span>
        )}
      </p>
      {link.status === "active" && (
        <>
          <ControlsForm value={controls} onChange={setControls} />
          <div className="agent-link-actions">
            <button
              type="button"
              className="shop-primary"
              disabled={busy}
              onClick={() => onSave({ ...controls, currency })}
            >
              {t("save")}
            </button>
            <button
              type="button"
              className="shop-secondary"
              disabled={busy}
              onClick={onRevoke}
            >
              {t("revoke")}
            </button>
          </div>
        </>
      )}
      <p className="account-muted">{t("removeHint")}</p>
      <button
        type="button"
        className="shop-secondary"
        disabled={busy}
        onClick={onRemove}
      >
        {t("remove")}
      </button>
    </article>
  );
}

export default function AgentLinks({
  customerId,
  currency,
}: {
  customerId: string;
  currency: string;
}) {
  const t = useAgentLinkText(),
    money = useMoney();
  const s = useAgentLinks(customerId);
  const [granted, setGranted] = useState<AgentScope[]>([]);
  const [controls, setControls] = useState<LinkControls>({
    orderLimitMinor: null,
    period: "month",
    periodLimitMinor: null,
    currency,
    approvalMode: "always",
  });
  useEffect(() => setGranted(s.request?.requestedScopes ?? []), [s.request]);
  const toggle = (scope: AgentScope) =>
    setGranted((v) =>
      v.includes(scope) ? v.filter((x) => x !== scope) : [...v, scope],
    );
  const status: Record<string, AgentLinkWord> = {
    awaiting_approval: "waiting",
    approved: "approved",
    declined: "declined",
    placed: "placed",
    released: "released",
  };
  return (
    <section className="agent-links">
      {s.request && (
        <form
          className="agent-link-consent"
          onSubmit={(e) => {
            e.preventDefault();
            void s.answer(true, granted, controls);
          }}
        >
          <h3>{t("consentTitle", { agent: s.request.agentName })}</h3>
          <p>{t("consentIntro")}</p>
          {!s.request.agentBound && (
            <p role="note" className="agent-link-warning">
              {t("unbound")}
            </p>
          )}
          <fieldset>
            {s.request.requestedScopes.map((scope) => (
              <label key={scope}>
                <input
                  type="checkbox"
                  checked={granted.includes(scope)}
                  onChange={() => toggle(scope)}
                />
                {t(scopeWords[scope])}
              </label>
            ))}
          </fieldset>
          {granted.includes("purchase") && (
            <ControlsForm value={controls} onChange={setControls} />
          )}
          {!granted.length && <p role="alert">{t("pickOne")}</p>}
          <div className="agent-link-actions">
            <button
              type="submit"
              className="shop-primary"
              disabled={s.busy || !granted.length}
            >
              {t("allow")}
            </button>
            <button
              type="button"
              className="shop-secondary"
              disabled={s.busy}
              onClick={() => void s.answer(false, [], controls)}
            >
              {t("deny")}
            </button>
          </div>
        </form>
      )}
      {s.requestGone && <p role="alert">{t("requestGone")}</p>}
      <h3>{t("nav")}</h3>
      <p className="account-muted">{t("intro")}</p>
      {s.failed && <p role="alert">{t("failed")}</p>}
      {!s.links.length && <p>{t("none")}</p>}
      {s.links.map((link) => (
        <LinkCard
          key={link.id}
          link={link}
          busy={s.busy}
          onSave={(c) => void s.save(link, c)}
          onRevoke={() => void s.revoke(link.id)}
          onRemove={() => void s.remove(link.id)}
        />
      ))}
      {!!s.purchases.length && (
        <>
          <h3>{t("approvals")}</h3>
          {s.purchases.map((p) => (
            <article className="agent-link-purchase" key={p.id}>
              <header>
                <strong>{p.agentName}</strong>
                <span>{money(p.amountMinor, p.currency)}</span>
                <small>{t(status[p.status] ?? "waiting")}</small>
              </header>
              <ul>
                {p.summary.map((line, i) => (
                  <li key={i}>
                    {t("line", { quantity: line.quantity, label: line.label })}
                  </li>
                ))}
              </ul>
              {p.status === "awaiting_approval" && (
                <div className="agent-link-actions">
                  <button
                    type="button"
                    className="shop-primary"
                    disabled={s.busy}
                    onClick={() => void s.decide(p.id, true)}
                  >
                    {t("approve")}
                  </button>
                  <button
                    type="button"
                    className="shop-secondary"
                    disabled={s.busy}
                    onClick={() => void s.decide(p.id, false)}
                  >
                    {t("decline")}
                  </button>
                </div>
              )}
            </article>
          ))}
        </>
      )}
    </section>
  );
}
