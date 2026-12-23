/** A mandate as the server lists it, the form an editor fills in, and what a change of its terms means before it is saved. */
import {
  formatMinorUnits,
  minorUnitDigits,
  type ApiRoutePath,
} from "../../../../../frontend/src/kit/api";
import {
  localTime,
  minorAmount,
  typedAmount,
} from "../../../../../frontend/src/shared/money/typed-values";

export const MANDATES: ApiRoutePath = "/api/merchant/commerce/mandates";

/** Every action, also those a later release adds. */
export const EVERYTHING = "*";

/** The place of the empty form in the address. */
export const NEW_MANDATE = "new";

export type Ended = "revoked" | "expired" | "holder" | "origin";

/** The terms somebody can change. */
export type Terms = {
  principalId: string;
  allowedActions: string[];
  budgetCeilingMinor: number | null;
  budgetUnit: string | null;
  approvalThresholdMinor: number | null;
  delegatedFrom: string | null;
  expiresAtEpochSecs: number | null;
  active: boolean;
};

export type Mandate = Terms & {
  id: string;
  revision: number;
  spentMinor: number;
  /** Why it permits nothing now. */
  ended: Ended | null;
  /** What it may still bind, also under the mandates it rests on; none without a limit. */
  leftMinor: number | null;
  approvalAboveMinor: number | null;
  approvers: string[];
  /** Whether the reader's own rights rest on it. */
  own: boolean;
};

export type Holder = {
  principalId: string;
  /** None for the access without a person. */
  name: string | null;
  active: boolean;
};

export type MandateList = {
  elements: Mandate[];
  nextCursor: string | null;
  holders: Holder[];
  actions: { verb: string; bindsMoney: boolean }[];
  you: string;
};

export type MandateUse = {
  id: string;
  verb: string;
  subject: string;
  unit: string;
  amountMinor: number;
  recordedAtEpochSecs: number;
  underMandateId: string | null;
  approverPrincipalId: string | null;
};

export type MandateDetail = {
  mandate: Mandate;
  uses: MandateUse[];
  nextCursor: string | null;
};

/** The form: amounts and the end as the person typed them. */
export type Draft = Omit<
  Terms,
  | "budgetCeilingMinor"
  | "budgetUnit"
  | "approvalThresholdMinor"
  | "expiresAtEpochSecs"
> & {
  /** Empty: no limit. */
  limit: string;
  currency: string;
  /** Empty: nobody has to approve. */
  approvalAbove: string;
  /** Empty: no end. */
  until: string;
};

export function emptyDraft(currency: string): Draft {
  return {
    principalId: "",
    allowedActions: [],
    delegatedFrom: null,
    active: true,
    limit: "",
    currency,
    approvalAbove: "",
    until: "",
  };
}

export function draftOf(mandate: Mandate, currency: string): Draft {
  const unit = mandate.budgetUnit ?? currency;
  const typed = (minor: number | null) =>
    minor === null ? "" : typedAmount(minor, minorUnitDigits(unit));
  return {
    principalId: mandate.principalId,
    allowedActions: mandate.allowedActions,
    delegatedFrom: mandate.delegatedFrom,
    active: mandate.active,
    limit: typed(mandate.budgetCeilingMinor),
    currency: unit,
    approvalAbove: typed(mandate.approvalThresholdMinor),
    until:
      mandate.expiresAtEpochSecs === null
        ? ""
        : localTime(mandate.expiresAtEpochSecs),
  };
}

/** The fields of the form that cannot be sent as they are. */
export type Missing = "holder" | "actions" | "limit" | "approvalAbove";

/** The end behind the form; one nobody touched keeps the second it was saved with. */
function endOf(until: string, before?: Mandate) {
  if (!until) return null;
  const saved = before?.expiresAtEpochSecs ?? null;
  if (saved !== null && localTime(saved) === until) return saved;
  return Math.floor(new Date(until).getTime() / 1000);
}

/** The terms behind the form, or the fields that still need something. */
export function termsOf(
  draft: Draft,
  before?: Mandate,
): { terms?: Terms; missing: Missing[] } {
  const digits = minorUnitDigits(draft.currency);
  const amount = (text: string) =>
    text.trim() ? minorAmount(text, digits) : null;
  const limit = amount(draft.limit);
  const approvalAbove = amount(draft.approvalAbove);
  const missing: Missing[] = [
    ...(draft.principalId ? [] : (["holder"] as const)),
    ...(draft.allowedActions.length ? [] : (["actions"] as const)),
    ...(limit === undefined ? (["limit"] as const) : []),
    ...(approvalAbove === undefined ? (["approvalAbove"] as const) : []),
  ];
  if (missing.length || limit === undefined || approvalAbove === undefined)
    return { missing };
  return {
    missing,
    terms: {
      principalId: draft.principalId,
      allowedActions: draft.allowedActions,
      budgetCeilingMinor: limit,
      budgetUnit:
        limit === null && approvalAbove === null ? null : draft.currency,
      approvalThresholdMinor: approvalAbove,
      delegatedFrom: draft.delegatedFrom,
      expiresAtEpochSecs: endOf(draft.until, before),
      active: draft.active,
    },
  };
}

/** A term a change concerns. */
export type Term =
  "limit" | "actions" | "approvalAbove" | "until" | "origin" | "active";

const sameSet = (a: string[], b: string[]) =>
  a.length === b.length && a.every((one) => b.includes(one));

/** The terms that differ from the saved ones; a new mandate states every one of them. */
export function changedTerms(before: Terms | undefined, after: Terms): Term[] {
  if (!before)
    return ["limit", "actions", "approvalAbove", "until", "origin", "active"];
  const differs: Record<Term, boolean> = {
    limit:
      before.budgetCeilingMinor !== after.budgetCeilingMinor ||
      (after.budgetCeilingMinor !== null &&
        before.budgetUnit !== after.budgetUnit),
    actions: !sameSet(before.allowedActions, after.allowedActions),
    approvalAbove:
      before.approvalThresholdMinor !== after.approvalThresholdMinor ||
      (after.approvalThresholdMinor !== null &&
        before.budgetUnit !== after.budgetUnit),
    until: before.expiresAtEpochSecs !== after.expiresAtEpochSecs,
    origin: before.delegatedFrom !== after.delegatedFrom,
    active: before.active !== after.active,
  };
  return (Object.keys(differs) as Term[]).filter((term) => differs[term]);
}

/** What the new limit leaves: an amount counted in another currency does not count against it. */
export function leftAfter(before: Mandate | undefined, after: Terms) {
  if (after.budgetCeilingMinor === null) return null;
  const spent =
    before && before.budgetUnit === after.budgetUnit ? before.spentMinor : 0;
  return { spent, left: Math.max(0, after.budgetCeilingMinor - spent) };
}

/** Whether the change lets the holder bind more than before. */
export function raisesLimit(before: Mandate | undefined, after: Terms) {
  if (!before || before.budgetCeilingMinor === null) return false;
  return (
    after.budgetCeilingMinor === null ||
    before.budgetUnit !== after.budgetUnit ||
    after.budgetCeilingMinor > before.budgetCeilingMinor
  );
}

/** An amount of a mandate; without a unit it is counted in whatever currency an action has. */
export const amountText = (
  minor: number,
  unit: string | null,
  locale: string,
) => formatMinorUnits(minor, unit ?? "", locale).trim();
