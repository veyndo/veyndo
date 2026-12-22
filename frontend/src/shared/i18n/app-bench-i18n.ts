/** Test bench and configuration module of an app: situations, expected and observed results, inputs and library. */
import { useLocale } from "./i18n";
export const appBenchWords = {
  bench: ["Test bench", "Prüfstand", "Banc d’essai", "Banco de pruebas"],
  run: [
    "Run the test situations",
    "Testsituationen ausführen",
    "Exécuter les cas de test",
    "Ejecutar las situaciones de prueba",
  ],
  running: ["Running…", "Läuft …", "Exécution…", "Ejecutando…"],
  allPassed: [
    "Every situation gives its expected result.",
    "Jede Situation liefert ihr erwartetes Ergebnis.",
    "Chaque cas donne le résultat attendu.",
    "Cada situación da el resultado esperado.",
  ],
  someFailed: [
    "{count} of {total} situations give another result. The app cannot be saved until they match.",
    "{count} von {total} Situationen liefern ein anderes Ergebnis. Die App lässt sich erst speichern, wenn sie übereinstimmen.",
    "{count} cas sur {total} donnent un autre résultat. L’app ne peut être enregistrée tant qu’ils diffèrent.",
    "{count} de {total} situaciones dan otro resultado. La app no se puede guardar hasta que coincidan.",
  ],
  outdated: [
    "The app changed since the last run. Run the situations again.",
    "Die App wurde seit dem letzten Lauf geändert. Führe die Situationen erneut aus.",
    "L’app a changé depuis la dernière exécution. Relancez les cas.",
    "La app cambió desde la última ejecución. Vuelve a ejecutar las situaciones.",
  ],
  synthetic: [
    "Situations run in the real module and store nothing. Use invented data only.",
    "Die Situationen laufen im echten Modul und speichern nichts. Verwende nur erfundene Daten.",
    "Les cas s’exécutent dans le module réel et n’enregistrent rien. N’utilisez que des données fictives.",
    "Las situaciones se ejecutan en el módulo real y no guardan nada. Usa solo datos inventados.",
  ],
  sourceFails: [
    "The module source cannot run:",
    "Der Modulquelltext läuft nicht:",
    "La source du module ne peut pas s’exécuter :",
    "El código del módulo no se puede ejecutar:",
  ],
  passed: ["Matches", "Stimmt überein", "Conforme", "Coincide"],
  failed: ["Differs", "Weicht ab", "Différent", "Difiere"],
  expected: ["Expected", "Erwartet", "Attendu", "Esperado"],
  observed: ["Observed", "Beobachtet", "Observé", "Observado"],
  result: ["Result", "Ergebnis", "Résultat", "Resultado"],
  noAnswer: [
    "No answer: {reason}",
    "Keine Antwort: {reason}",
    "Aucune réponse : {reason}",
    "Sin respuesta: {reason}",
  ],
  adopt: [
    "Use the observed result as expected",
    "Beobachtetes Ergebnis als erwartet übernehmen",
    "Utiliser le résultat observé comme attendu",
    "Usar el resultado observado como esperado",
  ],
  situation: [
    "Test situation",
    "Testsituation",
    "Cas de test",
    "Situación de prueba",
  ],
  addSituation: [
    "Add a test situation",
    "Testsituation hinzufügen",
    "Ajouter un cas de test",
    "Añadir una situación de prueba",
  ],
  removeSituation: [
    "Remove this situation",
    "Diese Situation entfernen",
    "Supprimer ce cas",
    "Eliminar esta situación",
  ],
  title: ["Title", "Titel", "Titre", "Título"],
  decision: ["Decision", "Entscheidung", "Décision", "Decisión"],
  subtotal: ["Cart total", "Warenwert", "Total du panier", "Total del carrito"],
  currency: ["Currency", "Währung", "Devise", "Moneda"],
  moreData: [
    "Further data of the situation",
    "Weitere Daten der Situation",
    "Autres données du cas",
    "Más datos de la situación",
  ],
  moreDataHint: [
    "Cart items, products and app records the module may read, and the context it receives.",
    "Positionen, Produkte und App-Datensätze, die das Modul lesen darf, und der Kontext, den es erhält.",
    "Articles, produits et enregistrements que le module peut lire, et le contexte reçu.",
    "Artículos, productos y registros que el módulo puede leer, y el contexto que recibe.",
  ],
  invalidData: [
    "This is not a valid JSON object. The previous data stays in use.",
    "Das ist kein gültiges JSON-Objekt. Die vorherigen Daten bleiben in Gebrauch.",
    "Ce n’est pas un objet JSON valide. Les données précédentes restent utilisées.",
    "No es un objeto JSON válido. Se siguen usando los datos anteriores.",
  ],
  adjustment: ["Adjustment", "Anpassung", "Ajustement", "Ajuste"],
  accepts: [
    "The cart is accepted",
    "Der Warenkorb wird angenommen",
    "Le panier est accepté",
    "El carrito se acepta",
  ],
  accepted: ["accepted", "angenommen", "accepté", "aceptado"],
  refused: ["refused", "abgelehnt", "refusé", "rechazado"],
  reason: ["Reason code", "Grundcode", "Code de motif", "Código de motivo"],
  recordFee: [
    "Surcharge of the chosen record",
    "Zuschlag des gewählten Datensatzes",
    "Supplément de l’enregistrement choisi",
    "Recargo del registro elegido",
  ],
  fee: ["Surcharge", "Zuschlag", "Supplément", "Recargo"],
  refuses: [
    "The input is refused",
    "Die Eingabe wird abgelehnt",
    "La saisie est refusée",
    "La entrada se rechaza",
  ],
  moduleTitle: [
    "Product configuration",
    "Produktkonfiguration",
    "Configuration du produit",
    "Configuración del producto",
  ],
  moduleHint: [
    "Shoppers enter these values on the product. An isolated module turns them into a surcharge or refuses them. The shop keeps currency, tax and stock.",
    "Kunden geben diese Werte am Produkt ein. Ein abgeschirmtes Modul macht daraus einen Zuschlag oder lehnt sie ab. Währung, Steuer und Bestand bleiben beim Shop.",
    "Les clients saisissent ces valeurs sur le produit. Un module isolé en déduit un supplément ou les refuse. Devise, taxes et stock restent à la boutique.",
    "Los clientes introducen estos valores en el producto. Un módulo aislado los convierte en un recargo o los rechaza. Moneda, impuestos y stock siguen en la tienda.",
  ],
  enableModule: [
    "Shoppers can configure products with this app",
    "Kunden können Produkte mit dieser App konfigurieren",
    "Les clients peuvent configurer des produits avec cette app",
    "Los clientes pueden configurar productos con esta app",
  ],
  moduleNeedsModel: [
    "First add a data model with a whole-number field for the surcharge.",
    "Lege zuerst ein Datenmodell mit einem Ganzzahl-Feld für den Zuschlag an.",
    "Ajoutez d’abord un modèle avec un champ entier pour le supplément.",
    "Añade primero un modelo con un campo de número entero para el recargo.",
  ],
  reviewedModule: [
    "This configuration uses the older single text input. Declare inputs to edit and save it here; a reviewed package keeps the old form.",
    "Diese Konfiguration nutzt die ältere einzelne Texteingabe. Lege Eingaben an, um sie hier zu bearbeiten und zu speichern; ein geprüftes Paket behält die alte Form.",
    "Cette configuration utilise l’ancienne saisie de texte unique. Déclarez des saisies pour la modifier et l’enregistrer ici ; un paquet vérifié garde l’ancienne forme.",
    "Esta configuración usa la antigua entrada de texto única. Declara entradas para editarla y guardarla aquí; un paquete revisado conserva la forma antigua.",
  ],
  declareInputs: [
    "Declare inputs",
    "Eingaben anlegen",
    "Déclarer des saisies",
    "Declarar entradas",
  ],
  library: [
    "Data model with the surcharges",
    "Datenmodell mit den Zuschlägen",
    "Modèle contenant les suppléments",
    "Modelo con los recargos",
  ],
  priceField: [
    "Field with the surcharge",
    "Feld mit dem Zuschlag",
    "Champ du supplément",
    "Campo del recargo",
  ],
  defaultRecord: [
    "Default record",
    "Standard-Datensatz",
    "Enregistrement par défaut",
    "Registro predeterminado",
  ],
  label: [
    "Heading for shoppers",
    "Überschrift für Kunden",
    "Titre pour les clients",
    "Título para clientes",
  ],
  hint: [
    "Hint for shoppers",
    "Hinweis für Kunden",
    "Indication pour les clients",
    "Indicación para clientes",
  ],
  inputs: ["Inputs", "Eingaben", "Saisies", "Entradas"],
  addInput: [
    "Add an input",
    "Eingabe hinzufügen",
    "Ajouter une saisie",
    "Añadir una entrada",
  ],
  removeInput: [
    "Remove this input",
    "Diese Eingabe entfernen",
    "Supprimer cette saisie",
    "Eliminar esta entrada",
  ],
  inputLabel: ["Label", "Beschriftung", "Libellé", "Etiqueta"],
  inputKind: ["Type", "Typ", "Type", "Tipo"],
  integer: ["Whole number", "Ganzzahl", "Nombre entier", "Número entero"],
  boolean: ["Yes / no", "Ja / nein", "Oui / non", "Sí / no"],
  string: ["Text", "Text", "Texte", "Texto"],
  libraryChoice: [
    "Choice from the data model",
    "Auswahl aus dem Datenmodell",
    "Choix dans le modèle",
    "Selección del modelo",
  ],
  minimum: [
    "Lowest value",
    "Kleinster Wert",
    "Valeur minimale",
    "Valor mínimo",
  ],
  maximum: ["Highest value", "Größter Wert", "Valeur maximale", "Valor máximo"],
  argument: [
    "Passed to the module",
    "Wird an das Modul übergeben",
    "Transmise au module",
    "Se pasa al módulo",
  ],
  argumentAt: [
    "Passed to the module as number {number}",
    "Wird als Zahl {number} an das Modul übergeben",
    "Transmise au module comme nombre {number}",
    "Se pasa al módulo como número {number}",
  ],
  inputName: [
    "Lower-case letters, digits and underscores, starting with a letter. Every input needs its own name.",
    "Kleinbuchstaben, Ziffern und Unterstriche, beginnend mit einem Buchstaben. Jede Eingabe braucht einen eigenen Namen.",
    "Minuscules, chiffres et tirets bas, en commençant par une lettre. Chaque saisie a son propre nom.",
    "Minúsculas, dígitos y guiones bajos, empezando por una letra. Cada entrada necesita su propio nombre.",
  ],
  source: [
    "Module source",
    "Modulquelltext",
    "Source du module",
    "Código del módulo",
  ],
  sourceHint: [
    "Exports validate_fee and configuration_fee. The numbers arrive after the surcharge in the stated order. A negative result refuses the input. At most 32 KiB.",
    "Exportiert validate_fee und configuration_fee. Die Zahlen folgen auf den Zuschlag in der genannten Reihenfolge. Ein negatives Ergebnis lehnt die Eingabe ab. Höchstens 32 KiB.",
    "Exporte validate_fee et configuration_fee. Les nombres suivent le supplément dans l’ordre indiqué. Un résultat négatif refuse la saisie. 32 Kio maximum.",
    "Exporta validate_fee y configuration_fee. Los números siguen al recargo en el orden indicado. Un resultado negativo rechaza la entrada. Máximo 32 KiB.",
  ],
} as const;
export type AppBenchKey = keyof typeof appBenchWords;
/** The same words in all four languages, as the initial text of a new part of an app. */
export function benchText(key: AppBenchKey) {
  const [en, de, fr, es] = appBenchWords[key];
  return { en, de, fr, es };
}
export function useAppBenchText() {
  const { locale } = useLocale();
  const index = locale.startsWith("de")
    ? 1
    : locale.startsWith("fr")
      ? 2
      : locale.startsWith("es")
        ? 3
        : 0;
  return (key: AppBenchKey) => appBenchWords[key][index];
}
