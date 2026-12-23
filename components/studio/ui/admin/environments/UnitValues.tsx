/** The single values a change of a unit sets, in words, and both states in full on request. */
import { useWorkbenchText } from "../../../../../frontend/src/shared/i18n/workbench-i18n";
import { useReleaseText } from "./release-units-i18n";
import { changedValues } from "./release-values";
import { useValueText, type ShopTerms } from "./useValueText";

/** More single values than this are read in the full comparison. */
const LISTED = 25;
/** Kinds that consist of single values, not of a page, a program or a file. */
const LISTED_KINDS =
  /^(model|offer|pool|product|category|promotion|channel):|^settings$/;

/** The values that differ; none for a unit one of the two states does not have. */
export const listedValues = (key: string, before: unknown, after: unknown) =>
  LISTED_KINDS.test(key) && before && after
    ? changedValues(key, before, after)
    : [];

export default function UnitValues({
  unit,
  before,
  after,
  shop,
}: {
  unit: string;
  before: unknown;
  after: unknown;
  shop: ShopTerms;
}) {
  const { r } = useReleaseText();
  const text = useValueText(unit, before, after, shop);
  const values = listedValues(unit, before, after);
  if (!values.length || values.length > LISTED) return null;
  return (
    <dl className="release-values" aria-label={r("values")}>
      {values.map((one) => (
        <div key={one.path.map((step) => step.name).join("/")}>
          <dt>{text.field(one)}</dt>
          <dd>
            <del>{text.value(one, "before")}</del>{" "}
            <ins>{text.value(one, "after")}</ins>
          </dd>
        </div>
      ))}
    </dl>
  );
}

export function UnitStates({
  unit,
  before,
  after,
}: {
  unit: string;
  before: unknown;
  after: unknown;
}) {
  const { w } = useWorkbenchText();
  return (
    <details>
      <summary>{w("details")}</summary>
      <code>{unit}</code>
      <div className="diff-columns">
        <div>
          <b>{w("before")}</b>
          <pre>{JSON.stringify(before ?? null, null, 2)}</pre>
        </div>
        <div>
          <b>{w("after")}</b>
          <pre>{JSON.stringify(after ?? null, null, 2)}</pre>
        </div>
      </div>
    </details>
  );
}
