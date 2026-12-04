/** Four-language vocabulary of bulk exports and custom types in the developer console. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
const words = {
  exports: [
    "Bulk exports",
    "Massenexporte",
    "Exports en masse",
    "Exportaciones masivas",
  ],
  exportsIntro: [
    "Export products, variants, categories, customers or orders as NDJSON or CSV. The export runs in bounded batches in the background and resumes after a restart; download it once it is complete.",
    "Exportieren Sie Produkte, Varianten, Kategorien, Kunden oder Bestellungen als NDJSON oder CSV. Der Export läuft in begrenzten Stapeln im Hintergrund und setzt nach einem Neustart fort; laden Sie ihn herunter, sobald er fertig ist.",
    "Exportez produits, variantes, catégories, clients ou commandes en NDJSON ou CSV. L’export s’exécute par lots limités en arrière-plan et reprend après un redémarrage ; téléchargez-le une fois terminé.",
    "Exporte productos, variantes, categorías, clientes o pedidos como NDJSON o CSV. La exportación se ejecuta en lotes limitados en segundo plano y continúa tras un reinicio; descárguela cuando termine.",
  ],
  resource: ["Data", "Daten", "Données", "Datos"],
  products: ["Products", "Produkte", "Produits", "Productos"],
  variants: ["Variants", "Varianten", "Variantes", "Variantes"],
  categories: ["Categories", "Kategorien", "Catégories", "Categorías"],
  customers: ["Customers", "Kunden", "Clients", "Clientes"],
  orders: ["Orders", "Bestellungen", "Commandes", "Pedidos"],
  format: ["Format", "Format", "Format", "Formato"],
  start: [
    "Start export",
    "Export starten",
    "Lancer l’export",
    "Iniciar exportación",
  ],
  rows: ["rows", "Zeilen", "lignes", "filas"],
  download: ["Download", "Herunterladen", "Télécharger", "Descargar"],
  cancel: ["Cancel", "Abbrechen", "Annuler", "Cancelar"],
  refresh: ["Refresh", "Aktualisieren", "Actualiser", "Actualizar"],
  queued: ["Queued", "Eingeplant", "En attente", "En cola"],
  running: ["Running", "Läuft", "En cours", "En curso"],
  completed: ["Complete", "Fertig", "Terminé", "Completada"],
  failed: ["Failed", "Fehlgeschlagen", "Échoué", "Fallida"],
  cancelled: ["Cancelled", "Abgebrochen", "Annulé", "Cancelada"],
  types: [
    "Custom types",
    "Eigene Typen",
    "Types personnalisés",
    "Tipos personalizados",
  ],
  typesIntro: [
    "Add your own validated fields to products, variants, categories, customers, carts, line items and orders. Indexed fields can be searched and filtered; public fields become storefront filters.",
    "Fügen Sie Produkten, Varianten, Kategorien, Kunden, Warenkörben, Positionen und Bestellungen eigene geprüfte Felder hinzu. Indizierte Felder sind durchsuch- und filterbar; öffentliche Felder werden zu Shopfiltern.",
    "Ajoutez vos propres champs validés aux produits, variantes, catégories, clients, paniers, lignes et commandes. Les champs indexés sont recherchables et filtrables ; les champs publics deviennent des filtres de boutique.",
    "Añada campos propios validados a productos, variantes, categorías, clientes, carritos, líneas y pedidos. Los campos indexados se pueden buscar y filtrar; los públicos se convierten en filtros de la tienda.",
  ],
  typeId: ["Type ID", "Typ-ID", "ID du type", "ID del tipo"],
  typeLabel: ["Type name", "Typname", "Nom du type", "Nombre del tipo"],
  appliesTo: ["Applies to", "Gilt für", "S’applique à", "Se aplica a"],
  product: ["Product", "Produkt", "Produit", "Producto"],
  variant: ["Variant", "Variante", "Variante", "Variante"],
  category: ["Category", "Kategorie", "Catégorie", "Categoría"],
  customer: ["Customer", "Kunde", "Client", "Cliente"],
  cart: ["Cart", "Warenkorb", "Panier", "Carrito"],
  "line-item": ["Line item", "Position", "Ligne", "Línea"],
  order: ["Order", "Bestellung", "Commande", "Pedido"],
  fieldName: ["Field key", "Feldschlüssel", "Clé du champ", "Clave del campo"],
  fieldLabel: [
    "Field label",
    "Feldbezeichnung",
    "Libellé du champ",
    "Etiqueta del campo",
  ],
  kind: ["Kind", "Art", "Type", "Tipo"],
  string: ["Short text", "Kurztext", "Texte court", "Texto corto"],
  text: [
    "Translatable text",
    "Übersetzbarer Text",
    "Texte traduisible",
    "Texto traducible",
  ],
  integer: ["Whole number", "Ganzzahl", "Nombre entier", "Número entero"],
  number: ["Number", "Zahl", "Nombre", "Número"],
  boolean: ["Yes/no", "Ja/Nein", "Oui/non", "Sí/no"],
  date: ["Date", "Datum", "Date", "Fecha"],
  dateTime: [
    "Date and time",
    "Datum und Uhrzeit",
    "Date et heure",
    "Fecha y hora",
  ],
  enum: ["Choice", "Auswahl", "Choix", "Opción"],
  choices: [
    "Choices (comma separated)",
    "Auswahlwerte (durch Komma getrennt)",
    "Valeurs (séparées par des virgules)",
    "Valores (separados por comas)",
  ],
  indexed: [
    "Searchable and filterable",
    "Durchsuch- und filterbar",
    "Recherchable et filtrable",
    "Buscable y filtrable",
  ],
  public: [
    "Storefront filter",
    "Shopfilter",
    "Filtre de boutique",
    "Filtro de tienda",
  ],
  required: ["Required", "Pflichtfeld", "Obligatoire", "Obligatorio"],
  addField: [
    "Add field",
    "Feld hinzufügen",
    "Ajouter un champ",
    "Añadir campo",
  ],
  removeField: [
    "Remove field",
    "Feld entfernen",
    "Retirer le champ",
    "Quitar campo",
  ],
  save: ["Save type", "Typ speichern", "Enregistrer le type", "Guardar tipo"],
  remove: ["Delete type", "Typ löschen", "Supprimer le type", "Eliminar tipo"],
  fields: ["fields", "Felder", "champs", "campos"],
  appTypes: [
    "Defined by apps",
    "Von Apps definiert",
    "Définis par des apps",
    "Definidos por apps",
  ],
  manageHint: [
    "Defining types requires developer.manage.",
    "Typen definieren erfordert developer.manage.",
    "Définir des types exige developer.manage.",
    "Definir tipos requiere developer.manage.",
  ],
} as const;
export type ExtensibilityWord = keyof typeof words;
export function useExtensibilityText() {
  const { locale } = useLocale();
  const index = locale.startsWith("de")
    ? 1
    : locale.startsWith("fr")
      ? 2
      : locale.startsWith("es")
        ? 3
        : 0;
  return (key: ExtensibilityWord) => words[key][index];
}
