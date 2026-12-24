/** Names release units the way the rest of Studio names them: kind, name and version of a business model. */
import { useModularText } from "../../../../orders/ui/admin/modular/modular-i18n";
import {
  SURFACE_WORDS,
  isSurface,
  useGlassText,
} from "../../../../../frontend/src/shared/i18n/glass-i18n";
import { useReleaseText } from "./release-units-i18n";
import { unitKind, unitModel, unitName, type ModelRef } from "./release-units";

export function useUnitNames(mainLocale: string) {
  const { locale, r, kindName, number } = useReleaseText();
  const { modelName } = useModularText();
  const glass = useGlassText();
  const model = ({ id, version }: ModelRef) =>
    `${modelName(id)}, ${r("version", { version })}`;
  /** The kind in the merchant's words; the start of the key for a kind this release does not know. */
  const kind = (key: string) => {
    const known = unitKind(key);
    return known ? kindName(known) : key.split(":", 1)[0];
  };
  /** Where a generated page is shown. */
  const surfaceName = (name: string) =>
    isSurface(name) ? glass(SURFACE_WORDS[name]) : name;
  /** The unit's own name; the kind for a unit a shop has only one of, the key for an unknown kind. */
  const name = (key: string, value: unknown) => {
    const known = unitKind(key);
    if (!known) return key;
    if (known === "sells") return modelName(key.slice("sells:".length));
    if (known === "surface") return surfaceName(key.slice("surface:".length));
    const sold = unitModel(key, value);
    if (sold) return model(sold);
    const own = unitName(key, value, locale, mainLocale) || kindName(known);
    const pool = value as { totalCapacity?: number; unit?: string } | null;
    return known === "pool" && typeof pool?.totalCapacity === "number"
      ? `${own} (${number(pool.totalCapacity)} ${pool.unit ?? ""})`
      : own;
  };
  return {
    model,
    modelName,
    kind,
    name,
    /** Kind and name in one line. */
    full: (key: string, value: unknown) => {
      const [of, own] = [kind(key), name(key, value)];
      return of === own ? of : `${of}: ${own}`;
    },
  };
}
