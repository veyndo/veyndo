/** Names of metered units next to a number, in the singular or the plural its language asks for. A unit that is a symbol
 * or a word of the shop's own stays as the readings state it. */
import { useLocale } from "./i18n";

type Forms = readonly [one: string, other: string];
type Unit = readonly [en: Forms, de: Forms, fr: Forms, es: Forms];

const same = (word: string): Forms => [word, word];

/** The known units with their names in English, German, French and Spanish, for one and for several. */
export const meterUnits = {
  second: [
    ["second", "seconds"],
    ["Sekunde", "Sekunden"],
    ["seconde", "secondes"],
    ["segundo", "segundos"],
  ],
  minute: [
    ["minute", "minutes"],
    ["Minute", "Minuten"],
    ["minute", "minutes"],
    ["minuto", "minutos"],
  ],
  hour: [
    ["hour", "hours"],
    ["Stunde", "Stunden"],
    ["heure", "heures"],
    ["hora", "horas"],
  ],
  day: [
    ["day", "days"],
    ["Tag", "Tage"],
    ["jour", "jours"],
    ["día", "días"],
  ],
  week: [
    ["week", "weeks"],
    ["Woche", "Wochen"],
    ["semaine", "semaines"],
    ["semana", "semanas"],
  ],
  month: [
    ["month", "months"],
    ["Monat", "Monate"],
    same("mois"),
    ["mes", "meses"],
  ],
  call: [
    ["call", "calls"],
    ["Aufruf", "Aufrufe"],
    ["appel", "appels"],
    ["llamada", "llamadas"],
  ],
  request: [
    ["request", "requests"],
    ["Anfrage", "Anfragen"],
    ["requête", "requêtes"],
    ["solicitud", "solicitudes"],
  ],
  reading: [
    ["reading", "readings"],
    ["Messwert", "Messwerte"],
    ["relevé", "relevés"],
    ["lectura", "lecturas"],
  ],
  message: [
    ["message", "messages"],
    ["Nachricht", "Nachrichten"],
    ["message", "messages"],
    ["mensaje", "mensajes"],
  ],
  page: [
    ["page", "pages"],
    ["Seite", "Seiten"],
    ["page", "pages"],
    ["página", "páginas"],
  ],
  document: [
    ["document", "documents"],
    ["Dokument", "Dokumente"],
    ["document", "documents"],
    ["documento", "documentos"],
  ],
  device: [
    ["device", "devices"],
    ["Gerät", "Geräte"],
    ["appareil", "appareils"],
    ["dispositivo", "dispositivos"],
  ],
  user: [
    ["user", "users"],
    ["Benutzer", "Benutzer"],
    ["utilisateur", "utilisateurs"],
    ["usuario", "usuarios"],
  ],
  seat: [
    ["seat", "seats"],
    ["Platz", "Plätze"],
    ["place", "places"],
    ["plaza", "plazas"],
  ],
  piece: [
    ["piece", "pieces"],
    ["Stück", "Stück"],
    ["pièce", "pièces"],
    ["pieza", "piezas"],
  ],
  unit: [
    ["unit", "units"],
    ["Einheit", "Einheiten"],
    ["unité", "unités"],
    ["unidad", "unidades"],
  ],
  trip: [
    ["trip", "trips"],
    ["Fahrt", "Fahrten"],
    ["trajet", "trajets"],
    ["viaje", "viajes"],
  ],
} as const satisfies Record<string, Unit>;

/** Every known form in every language, so that a tariff written in one of them reads right in all of them. */
const known = new Map<string, Unit>();
for (const unit of Object.values(meterUnits))
  for (const forms of unit)
    for (const form of forms)
      if (!known.has(form.toLowerCase())) known.set(form.toLowerCase(), unit);

const languages = ["en", "de", "fr", "es"] as const;

/** `unit` as it reads after `count` in the language of `locale`. */
export function meterUnitName(count: number, unit: string, locale: string) {
  const words = known.get(unit.trim().toLowerCase());
  if (!words) return unit;
  const at = languages.findIndex((language) => locale.startsWith(language));
  const language = languages[at] ?? "en";
  const one = new Intl.PluralRules(language).select(count) === "one";
  return words[languages.indexOf(language)][one ? 0 : 1];
}

/** A count with its unit: "1 hour", "31 hours", "12 kWh". The two stay on one line. */
export function useMeteredAmount() {
  const { locale, number } = useLocale();
  return (count: number, unit: string) =>
    `${number(count)}\u00a0${meterUnitName(count, unit, locale)}`;
}
