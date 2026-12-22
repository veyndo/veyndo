/** Four-language vocabulary of the readable program behind a checkout rule. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";

type Words = readonly [string, string, string, string];
const words = {
  program: [
    "Program of the rule (TypeScript)",
    "Programm der Regel (TypeScript)",
    "Programme de la règle (TypeScript)",
    "Programa de la regla (TypeScript)",
  ],
  hint: [
    "It decides from the cart and the records of this app and reaches nothing else. The component below is built from it in a container without network access.",
    "Es entscheidet anhand des Warenkorbs und der Datensätze dieser App und erreicht sonst nichts. Die Komponente darunter wird daraus in einem Container ohne Netzwerkzugang gebaut.",
    "Il décide à partir du panier et des enregistrements de cette app et n’atteint rien d’autre. Le composant ci-dessous est créé à partir de lui dans un conteneur sans accès réseau.",
    "Decide con la cesta y los registros de esta app y no accede a nada más. El componente de abajo se crea a partir de él en un contenedor sin acceso a la red.",
  ],
  start: [
    "Write it as a program",
    "Als Programm schreiben",
    "Écrire sous forme de programme",
    "Escribir como programa",
  ],
  build: [
    "Build the program",
    "Programm bauen",
    "Créer le programme",
    "Crear el programa",
  ],
  building: ["Building…", "Wird gebaut…", "Création…", "Creando…"],
  unbuilt: [
    "The program changed. Build it before you save or test the rule.",
    "Das Programm hat sich geändert. Baue es, bevor du die Regel speicherst oder testest.",
    "Le programme a changé. Créez-le avant d’enregistrer ou de tester la règle.",
    "El programa ha cambiado. Créalo antes de guardar o probar la regla.",
  ],
  refused: [
    "The compiler refused the program",
    "Der Compiler hat das Programm abgelehnt",
    "Le compilateur a refusé le programme",
    "El compilador rechazó el programa",
  ],
} as const satisfies Record<string, Words>;
const column = { "en-GB": 0, "de-DE": 1, "fr-FR": 2, "es-ES": 3 } as const;
export function useHookProgramText() {
  const { locale } = useLocale();
  const i = column[locale];
  return (key: keyof typeof words) => words[key][i];
}
