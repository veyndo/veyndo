/** Shows what a mandate says before and after a change, the limit with what is used and left first, and saves only on confirmation. */
import {
  Button,
  Dialog,
  Notice,
  Stack,
} from "../../../../../frontend/src/kit/ui";
import { useMandateNames } from "./MandateFacts";
import {
  changedTerms,
  leftAfter,
  raisesLimit,
  type Mandate,
  type MandateList,
  type Term,
  type Terms,
} from "./mandate-model";
import { useMandateText, type MandateWord } from "./mandates-i18n";

const titles: Record<Term, MandateWord> = {
  limit: "limit",
  actions: "actions",
  approvalAbove: "approvalAbove",
  until: "until",
  origin: "origin",
  active: "active",
};

export default function ReviewDialog({
  before,
  after,
  list,
  busy,
  onSave,
  onClose,
}: {
  before?: Mandate;
  after: Terms;
  list: MandateList;
  busy: boolean;
  onSave: () => void;
  onClose: () => void;
}) {
  const { m } = useMandateText();
  const names = useMandateNames(list);
  const person = names.person(after.principalId);
  const changed = changedTerms(before, after);
  const left = leftAfter(before, after);
  const text = (term: Term, terms: Terms): string => {
    if (term === "limit") return names.limit(terms);
    if (term === "actions") return names.actions(terms.allowedActions);
    if (term === "active") return m(terms.active ? "yes" : "no");
    if (term === "until")
      return terms.expiresAtEpochSecs === null
        ? m("noEnd")
        : names.moment(terms.expiresAtEpochSecs);
    if (term === "approvalAbove")
      return terms.approvalThresholdMinor === null
        ? m("noApproval")
        : names.amount(terms.approvalThresholdMinor, terms.budgetUnit);
    const origin = list.elements.find((one) => one.id === terms.delegatedFrom);
    if (origin) return names.person(origin.principalId);
    return terms.delegatedFrom ?? m("noOrigin");
  };
  return (
    <Dialog
      title={m(before ? "review" : "reviewNew")}
      description={`${person} · ${m("reviewHint")}`}
      onClose={onClose}
      footer={
        <>
          <Button type="button" disabled={busy} onClick={onClose}>
            {m("back")}
          </Button>
          <Button
            type="button"
            tone="primary"
            busy={busy}
            disabled={!changed.length}
            onClick={onSave}
          >
            {m("save")}
          </Button>
        </>
      }
    >
      <Stack gap="3">
        {raisesLimit(before, after) && (
          <Notice tone="warning">{m("raises", { name: person })}</Notice>
        )}
        {changed.length ? (
          <div className="history-comparison">
            <table>
              <thead>
                <tr>
                  <th scope="col">{m("term")}</th>
                  {before && <th scope="col">{m("before")}</th>}
                  <th scope="col">{m(before ? "after" : "reviewNew")}</th>
                </tr>
              </thead>
              <tbody>
                {changed.map((term) => (
                  <tr key={term}>
                    <th scope="row">{m(titles[term])}</th>
                    {before && <td>{text(term, before)}</td>}
                    <td>{text(term, after)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : (
          <p>{m("unchanged")}</p>
        )}
        {changed.includes("limit") && (
          <p>
            {left
              ? m("leftNow", {
                  spent: names.amount(left.spent, after.budgetUnit),
                  left: names.amount(left.left, after.budgetUnit),
                })
              : m("leftOpen")}
          </p>
        )}
      </Stack>
    </Dialog>
  );
}
