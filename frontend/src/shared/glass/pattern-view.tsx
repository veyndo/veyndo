/** What every interface pattern shares: its records, the choices made on the surface, how an action is run, and the states without records. */
import { createContext, useContext, type ReactNode } from "react";
import { Notice, Spinner } from "../../kit/ui";
import {
  formatMinorUnits,
  type HeadlessActionEntry,
  type HeadlessOperationReceipt,
} from "../../kit/api";
import type { Period } from "../commerce/capacity";
import type { Amount, OfferSummary } from "../commerce/offer-summary";
import { usePatternText, type PatternTextKey } from "../i18n/pattern-i18n";
import type { PatternData, RecordKind, Source } from "./pattern-data";
import type { UniversalPatternId } from "./pattern-catalog";

/** How an attempt to run an action ended. Only `done` carries a receipt. */
export type ActionOutcome =
  | { state: "done"; receipt: HeadlessOperationReceipt }
  /** Another person has to approve it first. */
  | { state: "waiting" }
  | { state: "refused"; reason: string };

export type PatternView = {
  shows: (pattern: UniversalPatternId) => boolean;
  data: PatternData;
  actions: readonly HeadlessActionEntry[];
  busy: boolean;
  /** The offers the search and the filters leave. */
  offers: OfferSummary[];
  query: string;
  search: (query: string) => void;
  facets: ReadonlySet<string>;
  toggleFacet: (facet: string) => void;
  offer?: OfferSummary;
  chooseOffer: (id: string) => void;
  chooseProduct: (id: string) => void;
  quantity: number;
  setQuantity: (quantity: number) => void;
  kind: RecordKind;
  setKind: (kind: RecordKind) => void;
  consents: ReadonlySet<string>;
  setConsent: (subject: string, given: boolean) => void;
  openAgreement: (id: string) => void;
  run: (
    action: HeadlessActionEntry,
    args?: Record<string, unknown>,
  ) => Promise<ActionOutcome>;
  addComment: (text: string) => Promise<void>;
};

const View = createContext<PatternView | null>(null);
export const PatternViewProvider = View.Provider;
export function usePatternView(): PatternView {
  const view = useContext(View);
  if (!view) throw Error("An interface pattern needs its surface");
  return view;
}

/** Formats of the reader's language. */
export function usePatternFormat() {
  const text = usePatternText();
  const { locale } = text;
  const time = (seconds: number) =>
    new Date(seconds * 1000).toLocaleString(locale, {
      dateStyle: "short",
      timeStyle: "short",
    });
  return {
    ...text,
    money: (amount: Amount) =>
      formatMinorUnits(amount.minor, amount.unit, locale),
    time,
    span: ({ startsAt, endsAt }: Partial<Period>) =>
      [startsAt, endsAt]
        .map((at) => (at === undefined ? "" : time(at)))
        .join(" – ")
        .trim(),
  };
}

export function Empty({
  text,
  values,
}: {
  text: PatternTextKey;
  values?: Record<string, string | number>;
}) {
  const { t } = usePatternText();
  return (
    <p className="vy-glass-action-desc" data-pattern-state="empty">
      {t(text, values)}
    </p>
  );
}

/**
 * Shows a source: its records, or why there are none. `empty` names the text for records that exist but are none;
 * `isEmpty` decides that, an empty list by default.
 */
export function Shown<T>({
  source,
  empty,
  isEmpty = (value) => Array.isArray(value) && value.length === 0,
  children,
}: {
  source: Source<T>;
  empty: PatternTextKey;
  isEmpty?: (value: T) => boolean;
  children: (value: T) => ReactNode;
}) {
  const { t } = usePatternText();
  switch (source.state) {
    case "loading":
      return (
        <div data-pattern-state="loading">
          <Spinner label={t("loading")} />
        </div>
      );
    case "failed":
      return (
        <div data-pattern-state="failed">
          <Notice tone="danger">
            {t("failed", { reason: source.reason })}
          </Notice>
        </div>
      );
    case "withheld":
    case "unchosen":
      return (
        <p className="vy-glass-action-desc" data-pattern-state={source.state}>
          {t(source.state)}
        </p>
      );
    case "ready":
      return isEmpty(source.value) ? (
        <Empty text={empty} />
      ) : (
        <>{children(source.value)}</>
      );
  }
}

/** Says that a list shows only some of the records; nothing when it shows them all. */
export function Remainder({
  shown,
  total,
  text = "latest",
}: {
  shown: number;
  total: number;
  text?: "latest" | "firstByName";
}) {
  const { t } = usePatternText();
  return total > shown ? (
    <p className="vy-glass-action-desc" data-pattern-state="part">
      {t(text, { shown, total })}
    </p>
  ) : null;
}

/** A table whose first column names the row. */
export function PatternTable({
  label,
  head,
  rows,
}: {
  label: string;
  head: ReactNode[];
  rows: { id: string; cells: ReactNode[] }[];
}) {
  return (
    <div className="vy-pat-scroll">
      <table className="vy-pat-table" aria-label={label}>
        <thead>
          <tr>
            {head.map((cell, i) => (
              <th key={i} scope="col">
                {cell}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={row.id} data-row={row.id}>
              {row.cells.map((cell, i) =>
                i === 0 ? (
                  <th key={i} scope="row">
                    {cell}
                  </th>
                ) : (
                  <td key={i}>{cell}</td>
                ),
              )}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export function PatternValues({
  rows,
}: {
  rows: { label: ReactNode; value: ReactNode }[];
}) {
  return (
    <dl className="vy-pat-kv">
      {rows.map((row, i) => (
        <div key={i}>
          <dt>{row.label}</dt>
          <dd>{row.value}</dd>
        </div>
      ))}
    </dl>
  );
}

/** A share of a whole; without a whole there is nothing to compare, and no bar. */
export function Meter({
  label,
  value,
  max,
}: {
  label: string;
  value: number;
  max: number;
}) {
  const share = max > 0 ? Math.min(100, (value / max) * 100) : 0;
  return (
    <div
      className="vy-pat-meter"
      role="meter"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={max}
      aria-valuenow={Math.min(value, max)}
    >
      <span style={{ width: `${share}%` }} />
    </div>
  );
}
