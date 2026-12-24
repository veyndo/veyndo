/** Four-language vocabulary for a brief that needs no build and for the rule modes of the assistant. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";

type Words = readonly [string, string, string, string];
const words = {
  exists: [
    "Your shop can already do this",
    "Dein Shop kann das bereits",
    "Votre boutique sait déjà le faire",
    "Tu tienda ya puede hacerlo",
  ],
  existsHint: [
    "{name} covers the request. Nothing was built.",
    "{name} deckt den Wunsch ab. Es wurde nichts gebaut.",
    "{name} répond à la demande. Rien n’a été créé.",
    "{name} cubre la petición. No se ha creado nada.",
  ],
  inactive: [
    "It is installed but switched off. Switch it on under Apps.",
    "Es ist installiert, aber ausgeschaltet. Schalte es unter Apps ein.",
    "Elle est installée mais désactivée. Activez-la sous Apps.",
    "Está instalada pero desactivada. Actívala en Apps.",
  ],
  installable: [
    "It is ready to install under Apps.",
    "Es kann unter Apps installiert werden.",
    "Elle peut être installée sous Apps.",
    "Se puede instalar en Apps.",
  ],
  offered: [
    "Another shop already built this",
    "Ein anderer Shop hat das schon gebaut",
    "Une autre boutique l’a déjà créé",
    "Otra tienda ya lo ha creado",
  ],
  sharedHint: [
    "It was reviewed and is offered to the shops of this installation. You can take over a private copy.",
    "Es wurde geprüft und wird den Shops dieser Installation angeboten. Du kannst eine private Kopie übernehmen.",
    "Elle a été contrôlée et est proposée aux boutiques de cette installation. Vous pouvez en reprendre une copie privée.",
    "Ha sido revisado y se ofrece a las tiendas de esta instalación. Puedes adoptar una copia privada.",
  ],
  openOffer: [
    "Look at the offer",
    "Angebot ansehen",
    "Examiner l’offre",
    "Examinar la oferta",
  ],
  regardless: [
    "Build an own app anyway",
    "Trotzdem eine eigene App bauen",
    "Créer quand même ma propre app",
    "Crear una app propia igualmente",
  ],
  notPossible: [
    "App Studio cannot build this",
    "App Studio kann das nicht bauen",
    "App Studio ne peut pas créer cela",
    "App Studio no puede crear esto",
  ],
  notPossibleHint: [
    "Nothing was built. Change the request and try again.",
    "Es wurde nichts gebaut. Ändere den Wunsch und versuche es erneut.",
    "Rien n’a été créé. Modifiez la demande et réessayez.",
    "No se ha creado nada. Cambia la petición e inténtalo de nuevo.",
  ],
  dismiss: ["Close", "Schließen", "Fermer", "Cerrar"],
  hookMode: [
    "Write a rule for checkout",
    "Eine Regel für den Checkout schreiben",
    "Écrire une règle pour le paiement",
    "Escribir una regla para el pago",
  ],
  programMode: [
    "Only rewrite the program, keep all examples",
    "Nur das Programm neu schreiben, alle Beispiele behalten",
    "Réécrire seulement le programme, garder les exemples",
    "Reescribir solo el programa y conservar los ejemplos",
  ],
  hookModeHint: [
    "The AI first fixes examples with the decision each cart must get, then writes the program. It is built in a container without network access and has to meet every example.",
    "Die KI legt zuerst Beispiele mit der Entscheidung für jeden Warenkorb fest und schreibt dann das Programm. Es wird in einem Container ohne Netzwerkzugang gebaut und muss jedes Beispiel erfüllen.",
    "L’IA fixe d’abord des exemples avec la décision attendue pour chaque panier, puis écrit le programme. Il est créé dans un conteneur sans accès réseau et doit respecter chaque exemple.",
    "La IA fija primero ejemplos con la decisión para cada cesta y después escribe el programa. Se crea en un contenedor sin acceso a la red y debe cumplir todos los ejemplos.",
  ],
} as const satisfies Record<string, Words>;
const column = { "en-GB": 0, "de-DE": 1, "fr-FR": 2, "es-ES": 3 } as const;
export function useBriefAnswerText() {
  const { locale } = useLocale();
  const i = column[locale];
  return (key: keyof typeof words, values: Record<string, string> = {}) =>
    Object.entries(values).reduce<string>(
      (text, [name, value]) => text.replace(`{${name}}`, value),
      words[key][i],
    );
}
