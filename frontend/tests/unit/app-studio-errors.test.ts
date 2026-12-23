/** A refused build or release says in each language what to do next instead of asking for a refresh. */
import { expect, it } from "vitest";
import { responseError } from "../../src/shared/i18n/errors-i18n";

it.each([
  ["en-GB", "five passed reviews", "nothing was saved", "page verifier"],
  ["de-DE", "fünf bestandene Prüfungen", "nichts gespeichert", "Seitenprüfer"],
  ["fr-FR", "cinq contrôles", "rien n’a été enregistré", "exploitant"],
  ["es-ES", "cinco revisiones", "no se guardó nada", "verificador de páginas"],
])("explains reviews, examples and the runner in %s", (locale, ...parts) => {
  localStorage.setItem("rac-locale", locale);
  const said = (status: number, kind: string, pointer: string) =>
    responseError("Server detail", status, { kind, pointer }).message;
  expect(said(409, "conflict", "/reviews")).toContain(parts[0]);
  expect(said(400, "validation_error", "/capability/examples")).toContain(
    parts[1],
  );
  expect(
    said(503, "temporarily_unavailable", "/commerceHooks/program"),
  ).toContain(parts[2]);
  // One wrong example still names the example, and an unknown part keeps the general guidance.
  expect(
    said(400, "validation_error", "/capability/examples/1/expected"),
  ).toContain("2");
  expect(said(409, "conflict", "/elsewhere")).toBe(
    responseError("Server detail", 409).message,
  );
});
