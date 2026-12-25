/** The lines of a published offer in the merchant's words: what each promises, how it is charged and what it uses. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import type { DynamicOfferLine } from "./DynamicModelWorkspace";
import { useRecordText } from "./record-i18n";

type Words = Record<string, readonly [string, string, string, string]>;

const charges = {
  once: ["Once", "Einmalig", "Une seule fois", "Una sola vez"],
  recurring: ["Regularly", "Regelmäßig", "Régulièrement", "De forma periódica"],
  usage: ["By usage", "Nach Verbrauch", "Selon l’usage", "Según el consumo"],
  milestone: [
    "When the work is accepted",
    "Bei Abnahme der Leistung",
    "À la réception de la prestation",
    "Al aceptar el servicio",
  ],
} as const satisfies Words;

const periods = {
  day: ["daily", "täglich", "chaque jour", "cada día"],
  week: ["weekly", "wöchentlich", "chaque semaine", "cada semana"],
  month: ["monthly", "monatlich", "chaque mois", "cada mes"],
  quarter: [
    "quarterly",
    "vierteljährlich",
    "chaque trimestre",
    "cada trimestre",
  ],
  year: ["yearly", "jährlich", "chaque année", "cada año"],
} as const satisfies Words;

const timings = {
  advance: ["in advance", "im Voraus", "d’avance", "por adelantado"],
  arrears: [
    "after the period",
    "nach dem Zeitraum",
    "après la période",
    "después del periodo",
  ],
} as const satisfies Words;

const resources = {
  catalog_product: ["Product", "Produkt", "Produit", "Producto"],
  capacity_window: [
    "Booked time",
    "Gebuchte Zeit",
    "Créneau réservé",
    "Tiempo reservado",
  ],
  entitlement: [
    "Access right",
    "Zugangsrecht",
    "Droit d’accès",
    "Derecho de acceso",
  ],
  service_milestone: ["Service", "Leistung", "Prestation", "Servicio"],
  meter: ["Meter", "Zähler", "Compteur", "Contador"],
  agreement: ["Agreement", "Vereinbarung", "Accord", "Acuerdo"],
  none: ["None", "Keine", "Aucune", "Ninguno"],
} as const satisfies Words;

/** The terms of a line that take one of a few names, by the field that holds them. */
const terms = {
  charge: charges,
  period: periods,
  timing: timings,
  resourceType: resources,
} as const;
export type LineTerm = keyof typeof terms;
export const isLineTerm = (field: string): field is LineTerm =>
  Object.hasOwn(terms, field);

type Promised = Pick<DynamicOfferLine, "lineId" | "commitment">;

export function usePromiseText() {
  const { locale } = useLocale();
  const { dutyName } = useRecordText();
  const index =
    ({ en: 0, de: 1, fr: 2, es: 3 } as const)[locale.slice(0, 2) as "en"] ?? 0;
  /** The words for a name the server sends; one this release does not know stays readable as sent. */
  const named = (list: Words, name: string) => list[name]?.[index] ?? name;
  const promise = (commitment: string) => {
    const type = `veyndo:commitment:${commitment}`;
    const words = dutyName(type);
    return words === type ? commitment : words;
  };
  return {
    promise,
    /** One term of a line on its own. */
    term: (field: LineTerm, name: string) => named(terms[field], name),
    /** A line by what it promises. Its ID is added only where two lines of an offer promise the same. */
    lineName: (line: Promised, lines: Promised[]) =>
      lines.filter((other) => other.commitment === line.commitment).length > 1
        ? `${promise(line.commitment)} (${line.lineId})`
        : promise(line.commitment),
    /** How often and when a line is charged. */
    billing: ({
      charge,
      period,
      timing,
    }: Pick<DynamicOfferLine, "charge" | "period" | "timing">) =>
      [
        named(charges, charge),
        period && named(periods, period),
        timing && named(timings, timing),
      ]
        .filter(Boolean)
        .join(", "),
    /** What a line uses. A resource that is booked has the name the shop gave it; the key of any other is internal. */
    resource: (type: string, key?: string | null) =>
      key && type === "capacity_window"
        ? `${named(resources, type)}: ${key}`
        : named(resources, type),
  };
}
