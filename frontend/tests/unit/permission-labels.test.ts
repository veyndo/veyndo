/** A permission and the area it opens carry the same name, in every language of the interface. */
import { expect, it } from "vitest";
import { permissionWords } from "../../../components/identity/ui/admin/team/permission-labels";
import { de } from "../../src/shared/i18n/locales/de";
import { en } from "../../src/shared/i18n/locales/en";
import { es } from "../../src/shared/i18n/locales/es";
import { fr } from "../../src/shared/i18n/locales/fr";

it("calls the permissions of an area as the navigation calls the area", () => {
  // Tuples are English, German, French, Spanish.
  [en, de, fr, es].forEach((words, at) => {
    const area = words.knowledge.toLowerCase();
    for (const key of ["knowledge.read", "knowledge.write"] as const)
      expect(permissionWords[key][at].toLowerCase()).toContain(area);
  });
});
