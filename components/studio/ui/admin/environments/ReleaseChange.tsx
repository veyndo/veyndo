/** One reviewed change of a sandbox: what it is, which agreements stay on their terms, what has to be released with it and the exact values. */
import { Badge, Button, Notice } from "../../../../../frontend/src/kit/ui";
import { useWorkbenchText } from "../../../../../frontend/src/shared/i18n/workbench-i18n";
import { useReleaseText } from "./release-units-i18n";
import { changedValues, modelsOnSale, type Change } from "./release-units";
import { useUnitNames } from "./useUnitNames";

/** More single values than this are read in the full comparison. */
const LISTED = 25;
/** Kinds whose content is published by the business and not written as a page or product. */
const LISTED_KINDS = /^(model|offer|pool):|^settings$/;

export default function ReleaseChange({
  change,
  names,
  selected,
  missing,
  disabled,
  onSelect,
  onSelectNeeds,
}: {
  change: Change;
  names: ReturnType<typeof useUnitNames>;
  selected: boolean;
  /** The changes this one needs that are not selected yet, by name. */
  missing: string[];
  disabled: boolean;
  onSelect: (selected: boolean) => void;
  onSelectNeeds: () => void;
}) {
  const { w } = useWorkbenchText();
  const { r, number } = useReleaseText();
  const before = change.before ?? change.replaces?.value;
  const values =
    LISTED_KINDS.test(change.key) && before
      ? changedValues(change.key, before, change.after)
      : [];
  const sold = modelsOnSale(change.after);
  const sells =
    change.key === "settings" &&
    JSON.stringify(sold) !== JSON.stringify(modelsOnSale(change.before));
  const name = names.name(change.key, change.after ?? change.before);
  const kind = names.kind(change.key);
  return (
    <article className="release-change">
      <label>
        <input
          type="checkbox"
          checked={selected}
          disabled={change.conflict || disabled}
          onChange={(e) => onSelect(e.target.checked)}
        />
        <strong>{name}</strong>
      </label>
      {kind !== name && <Badge>{kind}</Badge>}
      {change.conflict && <Notice tone="danger">{w("conflict")}</Notice>}
      {sells && (
        <p>
          {sold.length
            ? r("onSale", { names: sold.map(names.model).join("; ") })
            : r("nothingOnSale")}
        </p>
      )}
      {(change.agreements ?? []).map(({ model, version, open }) => (
        <p key={`${model}@${version}`}>
          {r(open === 0 ? "openNone" : open === 1 ? "openOne" : "openMany", {
            count: number(open),
            name: names.modelName(model),
            version,
          })}
        </p>
      ))}
      {missing.length > 0 && (
        <Notice
          action={
            <Button type="button" disabled={disabled} onClick={onSelectNeeds}>
              {r("selectNeeds")}
            </Button>
          }
        >
          {r("needs", { names: missing.join("; ") })}
        </Notice>
      )}
      {change.replaces && values.length > 0 && (
        <p className="muted">
          {r("comparedWith", {
            name: names.name(change.replaces.key, change.replaces.value),
          })}
        </p>
      )}
      {values.length > 0 && values.length <= LISTED && (
        <dl className="release-values" aria-label={r("values")}>
          {values.map(({ path, before, after }) => (
            <div key={path}>
              <dt>{path}</dt>
              <dd>
                <del>{before ?? r("none")}</del> <ins>{after ?? r("none")}</ins>
              </dd>
            </div>
          ))}
        </dl>
      )}
      <details>
        <summary>{w("details")}</summary>
        <code>{change.key}</code>
        <div className="diff-columns">
          <div>
            <b>{w("before")}</b>
            <pre>{JSON.stringify(change.before, null, 2)}</pre>
          </div>
          <div>
            <b>{w("after")}</b>
            <pre>{JSON.stringify(change.after, null, 2)}</pre>
          </div>
        </div>
      </details>
    </article>
  );
}
