/** A metered unit reads in the number and the language of its reader, whatever language the tariff was written in. */
import { expect, it } from "vitest";
import { meterUnitName } from "../../src/shared/i18n/meter-units-i18n";

it.each([
  ["en-GB", "hour", "hours", "hours"],
  ["de-DE", "Stunde", "Stunden", "Stunden"],
  // French counts nothing as one.
  ["fr-FR", "heure", "heures", "heure"],
  ["es-ES", "hora", "horas", "horas"],
  // An interface language without words of its own reads the English ones.
  ["it-IT", "hour", "hours", "hours"],
])("names a unit after its count in %s", (locale, one, many, none) => {
  for (const written of ["hour", "Hours", " Stunde ", "horas"]) {
    expect(meterUnitName(1, written, locale)).toBe(one);
    expect(meterUnitName(31, written, locale)).toBe(many);
    expect(meterUnitName(0, written, locale)).toBe(none);
  }
});

it("leaves a symbol and a word of the shop as they are", () => {
  for (const unit of ["kWh", "GB", "m²", "wash cycle"])
    for (const count of [0, 1, 2])
      expect(meterUnitName(count, unit, "de-DE")).toBe(unit);
});
