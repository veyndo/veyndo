/** A refused build or release says in each language what to do next instead of asking for a refresh. */
import { expect, it } from "vitest";
import { responseError } from "../../src/shared/i18n/errors-i18n";

it.each([
  [
    "en-GB",
    "five passed reviews",
    "nothing was saved",
    "Ask the operator",
    "still building",
  ],
  [
    "de-DE",
    "fünf bestandene Prüfungen",
    "nichts gespeichert",
    "Bitte den Betreiber",
    "baut dieses Programm noch",
  ],
  [
    "fr-FR",
    "cinq contrôles",
    "rien n’a été enregistré",
    "Demandez à l’exploitant",
    "construit encore",
  ],
  [
    "es-ES",
    "cinco revisiones",
    "no se guardó nada",
    "Pide al operador",
    "aún está compilando",
  ],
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
  // A program the verifier already builds is no reason to ask the operator.
  const building = said(
    503,
    "temporarily_unavailable",
    "/commerceHooks/program/build",
  );
  expect(building).toContain(parts[3]);
  expect(building).not.toContain(parts[2]);
  // One wrong example still names the example, and an unknown part keeps the general guidance.
  expect(
    said(400, "validation_error", "/capability/examples/1/expected"),
  ).toContain("2");
  expect(said(409, "conflict", "/elsewhere")).toBe(
    responseError("Server detail", 409).message,
  );
});
