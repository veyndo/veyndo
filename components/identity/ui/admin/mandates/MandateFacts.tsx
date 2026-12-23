/** What a mandate says in words: who holds it, what is left, what it is for, until when and who approves above an amount. */
import { Badge, Notice, Stack } from "../../../../../frontend/src/kit/ui";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { usePermissionText } from "../team/permission-i18n";
import {
  amountText,
  EVERYTHING,
  type Mandate,
  type MandateList,
  type Terms,
} from "./mandate-model";
import { useMandateText } from "./mandates-i18n";

/** The names of the people and terms of a page of mandates. */
export function useMandateNames(list: Pick<MandateList, "holders" | "you">) {
  const { m, verbName } = useMandateText();
  const { locale } = useLocale();
  const person = (id: string) => {
    const known = list.holders.find((holder) => holder.principalId === id);
    // A principal of the kernel that is no member keeps its reference.
    const name = known ? (known.name ?? m("access")) : id;
    if (id === list.you) return m("you", { name });
    return known && !known.active ? m("resting", { name }) : name;
  };
  const amount = (minor: number, unit: string | null) =>
    amountText(minor, unit, locale);
  return {
    person,
    amount,
    moment: (seconds: number) =>
      new Date(seconds * 1000).toLocaleString(locale, {
        dateStyle: "medium",
        timeStyle: "short",
      }),
    limit: (terms: Pick<Terms, "budgetCeilingMinor" | "budgetUnit">) =>
      terms.budgetCeilingMinor === null
        ? m("noLimit")
        : amount(terms.budgetCeilingMinor, terms.budgetUnit),
    actions: (verbs: string[]) =>
      verbs.includes(EVERYTHING)
        ? m("everything")
        : verbs.map(verbName).join(", "),
  };
}

export default function MandateFacts({
  mandate,
  list,
}: {
  mandate: Mandate;
  list: MandateList;
}) {
  const { m, ending } = useMandateText();
  const right = usePermissionText();
  const names = useMandateNames(list);
  const { budgetCeilingMinor, budgetUnit, leftMinor, approvalAboveMinor } =
    mandate;
  const used = names.amount(mandate.spentMinor, budgetUnit);
  const own =
    budgetCeilingMinor === null
      ? null
      : Math.max(0, budgetCeilingMinor - mandate.spentMinor);
  return (
    <Stack gap="2">
      <Stack direction="row" gap="2" wrap>
        <Badge tone={mandate.ended ? "warning" : "accent"}>
          {mandate.ended ? ending(mandate.ended) : m("state")}
        </Badge>
        <span>
          {mandate.expiresAtEpochSecs === null
            ? m("noEnd")
            : `${m("until")} ${names.moment(mandate.expiresAtEpochSecs)}`}
        </span>
      </Stack>
      <p>
        {own === null
          ? m("usedOpen", { used })
          : m("used", {
              used,
              limit: names.limit(mandate),
              left: names.amount(own, budgetUnit),
            })}
        {leftMinor !== null && (own === null || leftMinor < own) && (
          <>
            {" · "}
            {m("leftUnder", { left: names.amount(leftMinor, budgetUnit) })}
          </>
        )}
      </p>
      <p>{names.actions(mandate.allowedActions)}</p>
      {approvalAboveMinor !== null && !!mandate.approvers.length && (
        <p>
          {m("approvedBy", {
            amount: names.amount(approvalAboveMinor, budgetUnit),
            people: mandate.approvers.map(names.person).join(", "),
          })}
        </p>
      )}
      {approvalAboveMinor !== null &&
        !mandate.approvers.length &&
        !mandate.ended && (
          <Notice tone="warning">
            {m("noApprover", { right: right("b2b.manage") })}
          </Notice>
        )}
      {mandate.own && <Notice>{m("ownNote")}</Notice>}
    </Stack>
  );
}
