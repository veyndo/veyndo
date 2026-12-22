/** Readable names for what a run recorded: products, orders, obligations and ledger accounts. */
import { useLocale } from "../../../../../../frontend/src/shared/i18n/i18n";
import { useBusinessName, useBusinessText } from "./business-i18n";
import type { Change, Settings } from "./business-types";

/** An amount of the run's currency in the language of the screen. */
export function useAmount({
  currency,
  scale,
}: Pick<Settings, "currency" | "scale">) {
  const { locale } = useLocale();
  const format = new Intl.NumberFormat(locale, { style: "currency", currency });
  return (minor: number) => format.format(minor / 10 ** scale);
}

export function useRecordNames(settings: Pick<Settings, "currency" | "scale">) {
  const t = useBusinessText();
  const word = useBusinessName();
  const amount = useAmount(settings);
  /** `order-2/partner` becomes "Order 2 · Partner". */
  const thing = (name: string): string =>
    name
      .split("/")
      .map((part) => {
        const [, kind, n] = /^(offer|order|quote)[-_](\d+)/.exec(part) ?? [];
        if (kind === "offer") return t("thingOffer", { n });
        if (kind === "order") return t("thingOrder", { n });
        if (kind === "quote") return t("thingQuote", { n });
        if (part === "account") return t("thingAccount");
        if (part === "company") return t("thingCompany");
        return word(part);
      })
      .join(" · ");
  /** `capacity_1_provide` becomes "Provide the period"; an unknown obligation keeps its name. */
  const duty = (node: string) => {
    const key = node.replace(/_\d+_/, "_");
    const text = word(key, "duty_");
    return text === key ? node : text;
  };
  /** `acct:party:partner:EUR` becomes "Owed to Partner". */
  const account = (name: string) => {
    const [, kind = name, holder = ""] = name.split(":");
    return [word(kind, "account_"), holder && thing(holder)]
      .filter(Boolean)
      .join(kind === "party" || kind === "settled" ? " " : " · ");
  };
  const value = (state: Change["to"]) =>
    typeof state === "number"
      ? amount(state)
      : state === null
        ? t("nothing")
        : word(state, "state_");
  const subject = (change: Change) => {
    if (change.record === "account") return account(change.name);
    if (change.record === "obligation") {
      const [order, node = ""] = change.name.split("/");
      return `${thing(order)} · ${duty(node)}`;
    }
    return `${word(change.record, "record_")} · ${thing(change.name)}`;
  };
  return { thing, duty, account, value, subject, amount };
}
