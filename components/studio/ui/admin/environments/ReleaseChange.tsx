/** One reviewed change of a sandbox: what it is, what the live shop changed meanwhile, which agreements stay on their terms, what has to be released with it and the exact values. */
import {
  Badge,
  Button,
  Checkbox,
  Notice,
  Stack,
} from "../../../../../frontend/src/kit/ui";
import { useWorkbenchText } from "../../../../../frontend/src/shared/i18n/workbench-i18n";
import { useReleaseText } from "./release-units-i18n";
import { modelsOnSale, type Change } from "./release-units";
import UnitPlaces from "./UnitPlaces";
import UnitValues, { listedValues, UnitStates } from "./UnitValues";
import { useUnitNames } from "./useUnitNames";
import type { ShopTerms } from "./useValueText";

export default function ReleaseChange({
  change,
  names,
  shop,
  selected,
  missing,
  accept,
  disabled,
  onSelect,
  onSelectNeeds,
  onChoose,
}: {
  change: Change;
  names: ReturnType<typeof useUnitNames>;
  shop: ShopTerms;
  selected: boolean;
  /** The changes this one needs that are not selected yet, by name. */
  missing: string[];
  /** The places given to the sandbox. */
  accept: string[];
  disabled: boolean;
  onSelect: (selected: boolean) => void;
  onSelectNeeds: () => void;
  onChoose: (pointers: string[], sandbox: boolean) => void;
}) {
  const { w } = useWorkbenchText();
  const { r, number } = useReleaseText();
  const before = change.before ?? change.replaces?.value;
  const places = change.merge?.conflicts.length ?? 0;
  // Somebody who may not see both sides cannot decide about them.
  const hidden = change.conflict && !change.merge;
  const sold = modelsOnSale(change.after);
  const sells =
    change.key === "settings" &&
    JSON.stringify(sold) !== JSON.stringify(modelsOnSale(change.before));
  const name = names.name(change.key, change.after ?? change.before);
  const kind = names.kind(change.key);
  return (
    <Stack as="article" gap="2" className="release-change">
      <Stack direction="row" align="center" gap="2" wrap>
        <Checkbox
          checked={selected}
          disabled={hidden || disabled}
          onChange={(e) => onSelect(e.target.checked)}
          label={<strong>{name}</strong>}
        />
        {kind !== name && <Badge>{kind}</Badge>}
      </Stack>
      {hidden && <Notice tone="danger">{w("conflict")}</Notice>}
      {change.merge && places === 0 && <Notice>{r("bothStay")}</Notice>}
      {change.merge && places > 0 && (
        <UnitPlaces
          met={change.merge}
          accept={accept}
          sides="live"
          shop={shop}
          disabled={disabled}
          onChoose={onChoose}
        />
      )}
      {change.taken && (
        <Notice tone="danger">
          {r("numberTaken", {
            number: change.taken.number,
            name: change.taken.by.replace(/^product:/, ""),
          })}
        </Notice>
      )}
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
      {change.replaces &&
        listedValues(change.key, before, change.after).length > 0 && (
          <p className="muted">
            {r("comparedWith", {
              name: names.name(change.replaces.key, change.replaces.value),
            })}
          </p>
        )}
      <UnitValues
        unit={change.key}
        before={before}
        after={change.after}
        shop={shop}
      />
      <UnitStates
        unit={change.key}
        before={change.before}
        after={change.after}
      />
    </Stack>
  );
}
