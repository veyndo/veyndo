/** The recorded details of an operator action in words: the change, what it reaches and why it was made. */
import { useLocale } from "../shared/i18n/i18n";
import {
  usePlatformOperationsText,
  type PlatformOperationsWord,
} from "../shared/i18n/platform-operations-i18n";
import { limitFields, limitSurfaces, purgeScopes } from "./limit-words";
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
  ["reason", "detail.reason"],
];
/** `tag` repeats the scope in the form of the cache, `revision` only orders the changes. */
const SILENT = ["before", "after", "tag", "revision"];
type Details = Record<string, unknown>;

export function useProtocolDetails() {
  const o = usePlatformOperationsText(),
    status = useShopStatusText(),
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
