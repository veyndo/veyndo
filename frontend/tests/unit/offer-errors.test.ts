/** An offer whose access would end before it begins names the time a booking has to be longer than, in each language. */
import { expect, it } from "vitest";
import { responseError } from "../../src/shared/i18n/errors-i18n";

const told = (locale: string, minutes: number) => {
  localStorage.setItem("rac-locale", locale);
  return responseError("Server detail", 409, {
    kind: "conflict",
    pointer: `/offer/bookLonger/${minutes}`,
  }).message;
};

it.each([
  ["en-GB", 120, "longer than 2 hours"],
  ["de-DE", 120, "länger als 2 Stunden"],
  ["de-DE", 1440, "länger als 1 Tag "],
  ["fr-FR", 90, "plus de 90 minutes"],
  ["es-ES", 4320, "más de 3 días"],
])("names the time in %s for %i minutes", (locale, minutes, time) => {
  expect(told(locale, minutes)).toContain(time);
});

it("keeps the general sentence for a pointer without a time", () => {
  localStorage.setItem("rac-locale", "en-GB");
  const plain = responseError("Server detail", 409).message;
  const other = { kind: "conflict", pointer: "/offer/bookLonger/soon" };
  expect(responseError("Server detail", 409, other).message).toBe(plain);
});
