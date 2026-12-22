/** Four-language vocabulary of the native Rust modules: contract, contract test, coding task and handed-in descriptors. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import type { CheckKind, DescriptorState } from "./native-modules-model";

type Words = readonly [string, string, string, string];
const words = {
  title: [
    "Native modules ({count})",
    "Native Module ({count})",
    "Modules natifs ({count})",
    "Módulos nativos ({count})",
  ],
  hint: [
    "These modules are compiled into the server. You can read their contract, test it here and hand a task to a developer or coding agent. Only an operator installs a changed module.",
    "Diese Module sind in den Server einkompiliert. Du kannst ihren Vertrag lesen, ihn hier testen und einer Entwicklerin oder einem Coding-Agenten eine Aufgabe geben. Ein geändertes Modul installiert nur ein Betreiber.",
    "Ces modules sont compilés dans le serveur. Vous pouvez lire leur contrat, le tester ici et confier une tâche à un développeur ou à un agent de code. Seul un exploitant installe un module modifié.",
    "Estos módulos están compilados en el servidor. Puedes leer su contrato, probarlo aquí y dar una tarea a un desarrollador o a un agente de código. Solo un operador instala un módulo modificado.",
  ],
  contract: ["Contract", "Vertrag", "Contrat", "Contrato"],
  test: [
    "Test the contract",
    "Vertrag testen",
    "Tester le contrat",
    "Probar el contrato",
  ],
  passed: [
    "The running server meets all {count} points of this contract.",
    "Der laufende Server erfüllt alle {count} Punkte dieses Vertrags.",
    "Le serveur respecte les {count} points de ce contrat.",
    "El servidor cumple los {count} puntos de este contrato.",
  ],
  notObserved: [
    "{count} public addresses have no permission to compare and are not part of this test.",
    "{count} öffentliche Adressen haben kein Recht zum Vergleichen und gehören nicht zu diesem Test.",
    "{count} adresses publiques n’ont pas de droit à comparer et ne font pas partie de ce test.",
    "{count} direcciones públicas no tienen un permiso que comparar y no forman parte de esta prueba.",
  ],
  failed: [
    "{count} points differ from this contract:",
    "{count} Punkte weichen von diesem Vertrag ab:",
    "{count} points diffèrent de ce contrat :",
    "{count} puntos difieren de este contrato:",
  ],
  prompt: [
    "What should change in this module?",
    "Was soll sich an diesem Modul ändern?",
    "Que faut-il changer dans ce module ?",
    "¿Qué debe cambiar en este módulo?",
  ],
  task: [
    "Create a coding task",
    "Coding-Aufgabe erstellen",
    "Créer une tâche de code",
    "Crear una tarea de código",
  ],
  descriptors: [
    "Handed-in modules",
    "Eingereichte Module",
    "Modules remis",
    "Módulos entregados",
  ],
  descriptorsHint: [
    "A module counts as installed only while its source is the one the running server was built from.",
    "Ein Modul gilt nur als installiert, solange sein Quelltext der ist, aus dem der laufende Server gebaut wurde.",
    "Un module n’est installé que si sa source est celle dont est issu le serveur en cours.",
    "Un módulo solo cuenta como instalado si su código es el del servidor en ejecución.",
  ],
} as const satisfies Record<string, Words>;
const kinds: Record<CheckKind, Words> = {
  operation: ["Operation", "Operation", "Opération", "Operación"],
  route: ["Address", "Adresse", "Adresse", "Dirección"],
  table: ["Table", "Tabelle", "Table", "Tabla"],
  capability: ["Capability", "Fähigkeit", "Capacité", "Capacidad"],
};
const states: Record<DescriptorState, Words> = {
  installed: ["Installed", "Installiert", "Installé", "Instalado"],
  not_installed: [
    "Not installed",
    "Nicht installiert",
    "Non installé",
    "No instalado",
  ],
};
const column = { "en-GB": 0, "de-DE": 1, "fr-FR": 2, "es-ES": 3 } as const;
export function useNativeModulesText() {
  const { locale } = useLocale();
  const i = column[locale];
  return {
    t: (
      key: keyof typeof words,
      values: Record<string, string | number> = {},
    ) =>
      Object.entries(values).reduce<string>(
        (text, [name, value]) => text.replace(`{${name}}`, String(value)),
        words[key][i],
      ),
    check: (kind: CheckKind) => kinds[kind][i],
    state: (state: DescriptorState) => states[state][i],
  };
}
