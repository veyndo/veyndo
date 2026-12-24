/** The places of one unit both sides changed, with languages by name instead of the ids texts are stored under and amounts in their currency. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import MergeConflicts, {
  type Sides,
} from "../../../../../frontend/src/shared/merge/MergeConflicts";
import {
  pointerParts,
  type Met,
} from "../../../../../frontend/src/shared/merge/merge";
import { useValueText, type ShopTerms } from "./useValueText";

export default function UnitPlaces({
  met,
  accept,
  sides,
  shop,
  unit = met.document,
  disabled,
  onChoose,
}: {
  met: Met;
  /** The unit the places belong to: what stands beside an amount says which currency it is in. */
  unit?: unknown;
  /** The places given to the other side. */
  accept: string[];
  sides: Sides;
  shop: ShopTerms;
  disabled: boolean;
  onChoose: (pointers: string[], other: boolean) => void;
}) {
  const { locale } = useLocale();
  const words = useValueText(met.key, unit, unit, shop);
  const language = (element: string) => {
    const code = shop.languages?.[element];
    return code
      ? new Intl.DisplayNames([locale], { type: "language" }).of(code)
      : undefined;
  };
  /** Numbers and switches in words. A text stays as its author wrote it, and so does a number of a unit nobody knows. */
  const value = (pointer: string, one: unknown) => {
    if (!unit || (typeof one !== "number" && typeof one !== "boolean"))
      return undefined;
    const names = pointerParts(pointer);
    const around = names
      .slice(0, -1)
      .reduce<unknown>(
        (inner, name) => (inner as Record<string, unknown> | null)?.[name],
        unit,
      );
    const beside = (around ?? {}) as Record<string, unknown>;
    // The exact price of a product has the words of its price.
    const path = names.map((name) => ({ name: name.replace(/_decimal$/, "") }));
    return words.value(
      { path, before: one, after: one, beside: [beside, beside] },
      "after",
    );
  };
  return (
    <MergeConflicts
      kind={met.kind}
      conflicts={met.conflicts}
      accept={accept}
      disabled={disabled}
      onChoose={onChoose}
      sides={sides}
      name={language}
      value={value}
    />
  );
}
