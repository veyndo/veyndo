/** The places of one unit both sides changed, with languages by name instead of the ids texts are stored under. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import MergeConflicts, {
  type Sides,
} from "../../../../../frontend/src/shared/merge/MergeConflicts";
import type { Met } from "../../../../../frontend/src/shared/merge/merge";
import type { ShopTerms } from "./useValueText";

export default function UnitPlaces({
  met,
  accept,
  sides,
  shop,
  disabled,
  onChoose,
}: {
  met: Met;
  /** The places given to the other side. */
  accept: string[];
  sides: Sides;
  shop: ShopTerms;
  disabled: boolean;
  onChoose: (pointers: string[], other: boolean) => void;
}) {
  const { locale } = useLocale();
  const language = (element: string) => {
    const code = shop.languages?.[element];
    return code
      ? new Intl.DisplayNames([locale], { type: "language" }).of(code)
      : undefined;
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
    />
  );
}
