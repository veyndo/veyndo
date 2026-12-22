/** Four-language vocabulary of the price rules an app brings along. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";

type Words = readonly [string, string, string, string];
const words = {
  title: [
    "Price rules of this app",
    "Preisregeln dieser App",
    "Règles de prix de cette app",
    "Reglas de precio de esta app",
  ],
  hint: [
    "Each rule is registered for this shop when the app is installed and retired when it is switched off. A changed rule needs a new version.",
    "Jede Regel wird beim Installieren der App für diesen Shop angemeldet und beim Ausschalten zurückgezogen. Eine geänderte Regel braucht eine neue Version.",
    "Chaque règle est enregistrée pour cette boutique à l’installation de l’app et retirée quand elle est désactivée. Une règle modifiée demande une nouvelle version.",
    "Cada regla se registra para esta tienda al instalar la app y se retira al desactivarla. Una regla modificada necesita una versión nueva.",
  ],
  case: [
    "{quantity} × {unit}, tax {tax} %",
    "{quantity} × {unit}, Steuer {tax} %",
    "{quantity} × {unit}, taxe {tax} %",
    "{quantity} × {unit}, impuesto {tax} %",
  ],
  answer: [
    "{total} including {tax} tax",
    "{total} inklusive {tax} Steuer",
    "{total} dont {tax} de taxe",
    "{total} con {tax} de impuesto",
  ],
  refuses: [
    "No price ({reason})",
    "Kein Preis ({reason})",
    "Pas de prix ({reason})",
    "Sin precio ({reason})",
  ],
} as const satisfies Record<string, Words>;
const column = { "en-GB": 0, "de-DE": 1, "fr-FR": 2, "es-ES": 3 } as const;
export function usePriceRulesText() {
  const { locale } = useLocale();
  const i = column[locale];
  return (key: keyof typeof words, values: Record<string, string> = {}) =>
    Object.entries(values).reduce<string>(
      (text, [name, value]) => text.replace(`{${name}}`, value),
      words[key][i],
    );
}
