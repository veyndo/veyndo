/** The recorded details of an operator action in words: the change, what it reaches and why it was made. */
import { useLocale } from "../shared/i18n/i18n";
import { useMoveText } from "../shared/i18n/move-i18n";
import {
  usePlatformOperationsText,
  type PlatformOperationsWord,
} from "../shared/i18n/platform-operations-i18n";
import { limitFields, limitSurfaces, purgeScopes } from "./limit-words";
import { providerNames } from "./platform-api";
import { useShopStatusText } from "./ShopStatus";

/** The details in the order they are read, with their word. */
const NAMED: [string, PlatformOperationsWord][] = [
  ["scope", "detail.scope"],
  ["id", "detail.id"],
  ["plan", "plan"],
  ["overrides", "override"],
  ["overridesExpireAt", "overrideExpires"],
  ["dailyAi", "dailyAi"],
  ["importRows", "importRows"],
  ["eventId", "detail.event"],
  ["released", "detail.released"],
  ["seedCatalog", "detail.seedCatalog"],
  ["defaultProvider", "detail.defaultProvider"],
  ["sovereign", "detail.sovereign"],
  ["shops", "detail.shops"],
  ["tables", "detail.tables"],
  ["objectCopies", "detail.objectCopies"],
  ["rowsLeft", "detail.rowsLeft"],
  ["retentionDays", "detail.retentionDays"],
  ["state", "detail.state"],
  ["move", "detail.move"],
  ["archive", "detail.archive"],
  ["targetKey", "detail.targetKey"],
  ["reason", "detail.reason"],
];
/** `tag` repeats the scope in the form of the cache, `revision` only orders the changes. */
const SILENT = ["before", "after", "tag", "revision"];
type Details = Record<string, unknown>;

export function useProtocolDetails() {
  const o = usePlatformOperationsText(),
    status = useShopStatusText(),
    { stateOf } = useMoveText(),
    { number, date } = useLocale();
  const value = (key: string, v: unknown): string => {
    if (key === "scope") {
      const word = purgeScopes.find(([scope]) => scope === v)?.[1];
      return word ? o(word) : String(v);
    }
    if (key === "overrides" && typeof v === "object")
      return limitSurfaces
        .flatMap(([surface, name]) => {
          const limits = (v as Record<string, Details | undefined>)[surface];
          const said = limitFields
            .filter(([field]) => limits?.[field] !== undefined)
            .map(([field, word]) => `${o(word)} ${limits![field]}`);
          return said.length ? [`${o(name)} (${said.join(", ")})`] : [];
        })
        .join(", ");
    if (key === "overridesExpireAt") return date(String(v));
    if (key === "state") return stateOf(String(v));
    if (key === "defaultProvider")
      return (providerNames as Record<string, string>)[String(v)] ?? String(v);
    // How many rows went from each table; the sum says how much was deleted.
    if (key === "tables" && typeof v === "object")
      return number(
        Object.values(v as Record<string, number>).reduce(
          (sum, rows) => sum + rows,
          0,
        ),
      );
    if (Array.isArray(v)) return v.map(String).join(", ");
    if (typeof v === "boolean") return o(v ? "yes" : "no");
    if (typeof v === "number") return number(v);
    return typeof v === "object" ? JSON.stringify(v) : String(v);
  };
  return (details: Details): string => {
    const known = NAMED.map(([key]) => key);
    const rest = Object.keys(details).filter(
      (key) => !known.includes(key) && !SILENT.includes(key),
    );
    return [
      details.before && details.after
        ? `${status(String(details.before))} → ${status(String(details.after))}`
        : "",
      ...[
        ...NAMED,
        ...rest.map((key): [string, undefined] => [key, undefined]),
      ].map(([key, word]) => {
        const v = details[key];
        if (v === null || v === undefined || v === "") return "";
        const said = value(key, v);
        return said && `${word ? o(word) : key}: ${said}`;
      }),
    ]
      .filter(Boolean)
      .join(" · ");
  };
}
