/** What a release consists of, in the words of the merchant: the kinds of units, the agreements a change leaves on their terms and the contents of a past release. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";

/** The kinds a unit key can start with. */
const kinds = {
  model: [
    "Business model",
    "Geschäftsmodell",
    "Modèle commercial",
    "Modelo de negocio",
  ],
  offer: ["Offer", "Angebot", "Offre", "Oferta"],
  pool: [
    "Capacity pool",
    "Kapazitätspool",
    "Pool de capacité",
    "Grupo de capacidad",
  ],
  settings: [
    "Shop settings",
    "Shop-Einstellungen",
    "Paramètres de la boutique",
    "Ajustes de la tienda",
  ],
  "settings-channel": [
    "Channel settings",
    "Kanaleinstellungen",
    "Paramètres du canal",
    "Ajustes del canal",
  ],
  company: [
    "Company details",
    "Firmendaten",
    "Données de l’entreprise",
    "Datos de la empresa",
  ],
  "company-channel": [
    "Company details of a channel",
    "Firmendaten eines Kanals",
    "Données de l’entreprise d’un canal",
    "Datos de la empresa de un canal",
  ],
  experience: [
    "Shop design",
    "Shop-Design",
    "Design de la boutique",
    "Diseño de la tienda",
  ],
  "order-workflow": [
    "Order workflow",
    "Bestellablauf",
    "Flux des commandes",
    "Flujo de pedidos",
  ],
  page: ["Page", "Seite", "Page", "Página"],
  surface: [
    "Generated page",
    "Generierte Seite",
    "Page générée",
    "Página generada",
  ],
  appdata: ["App data", "App-Daten", "Données d’app", "Datos de app"],
  app: ["App", "App", "App", "App"],
  flow: ["Flow", "Flow", "Flow", "Flow"],
  rule: ["Rule", "Regel", "Règle", "Regla"],
  promotion: ["Promotion", "Aktion", "Promotion", "Promoción"],
  channel: [
    "Sales channel",
    "Verkaufskanal",
    "Canal de vente",
    "Canal de venta",
  ],
  "price-rule": [
    "Price rule",
    "Preisregel",
    "Règle de prix",
    "Regla de precio",
  ],
  business: [
    "Imported business",
    "Übernommenes Geschäft",
    "Activité reprise",
    "Negocio adoptado",
  ],
  input: [
    "Value of this shop",
    "Wert dieses Shops",
    "Valeur de cette boutique",
    "Valor de esta tienda",
  ],
  sells: [
    "What the shop sells",
    "Was der Shop verkauft",
    "Ce que vend la boutique",
    "Lo que vende la tienda",
  ],
  product: ["Product", "Produkt", "Produit", "Producto"],
  category: ["Category", "Kategorie", "Catégorie", "Categoría"],
  asset: [
    "Product image",
    "Produktbild",
    "Image de produit",
    "Imagen de producto",
  ],
  sitemedia: ["Page image", "Seitenbild", "Image de page", "Imagen de página"],
  document: [
    "Knowledge source",
    "Wissensquelle",
    "Source de connaissances",
    "Fuente de conocimiento",
  ],
  experiment: ["Page test", "Seitentest", "Test de page", "Prueba de página"],
  "b2b-company": [
    "Business customer",
    "Geschäftskunde",
    "Client professionnel",
    "Cliente empresarial",
  ],
  "b2b-unit": [
    "Business unit",
    "Organisationseinheit",
    "Unité d’organisation",
    "Unidad organizativa",
  ],
} as const;

const words = {
  version: [
    "version {version}",
    "Version {version}",
    "version {version}",
    "versión {version}",
  ],
  openNone: [
    "No agreement is open on {name}, version {version}.",
    "Auf {name}, Version {version}, ist keine Vereinbarung offen.",
    "Aucun accord n’est ouvert sur {name}, version {version}.",
    "No hay acuerdos abiertos sobre {name}, versión {version}.",
  ],
  openOne: [
    "1 open agreement stays on {name}, version {version}, and keeps its terms.",
    "1 offene Vereinbarung bleibt auf {name}, Version {version}, und behält ihre Bedingungen.",
    "1 accord ouvert reste sur {name}, version {version}, et conserve ses conditions.",
    "1 acuerdo abierto permanece en {name}, versión {version}, y conserva sus condiciones.",
  ],
  openMany: [
    "{count} open agreements stay on {name}, version {version}, and keep their terms.",
    "{count} offene Vereinbarungen bleiben auf {name}, Version {version}, und behalten ihre Bedingungen.",
    "{count} accords ouverts restent sur {name}, version {version}, et conservent leurs conditions.",
    "{count} acuerdos abiertos permanecen en {name}, versión {version}, y conservan sus condiciones.",
  ],
  onSale: [
    "On sale after the release: {names}",
    "Nach der Veröffentlichung im Verkauf: {names}",
    "En vente après la publication : {names}",
    "A la venta tras la publicación: {names}",
  ],
  nothingOnSale: [
    "After the release no business model is chosen.",
    "Nach der Veröffentlichung ist kein Geschäftsmodell gewählt.",
    "Après la publication, aucun modèle commercial n’est choisi.",
    "Tras la publicación no hay ningún modelo de negocio elegido.",
  ],
  needs: [
    "Can only be released together with: {names}",
    "Lässt sich nur zusammen veröffentlichen mit: {names}",
    "Publication possible uniquement avec : {names}",
    "Solo se puede publicar junto con: {names}",
  ],
  bothStay: [
    "The live shop changed another part of it meanwhile. Both changes stay.",
    "Der Live-Shop hat inzwischen einen anderen Teil davon geändert. Beide Änderungen bleiben.",
    "La boutique en ligne en a modifié une autre partie entre-temps. Les deux modifications restent.",
    "La tienda en vivo cambió otra parte entretanto. Se conservan ambos cambios.",
  ],
  numberTaken: [
    "The product number {number} already belongs to the product {name} of the live shop.",
    "Die Produktnummer {number} gehört im Live-Shop schon zum Produkt {name}.",
    "Le numéro de produit {number} appartient déjà au produit {name} de la boutique en ligne.",
    "El número de producto {number} ya pertenece al producto {name} de la tienda en vivo.",
  ],
  selectNeeds: [
    "Select these too",
    "Diese auch auswählen",
    "Les sélectionner aussi",
    "Seleccionarlos también",
  ],
  selectAll: [
    "Select all",
    "Alle auswählen",
    "Tout sélectionner",
    "Seleccionar todo",
  ],
  limit: [
    "A release publishes at most {limit} changes. Release the catalogue in parts and everything that belongs together in one release.",
    "Eine Veröffentlichung umfasst höchstens {limit} Änderungen. Veröffentliche den Katalog in Teilen und alles, was zusammengehört, in einem Schritt.",
    "Une publication comprend au plus {limit} modifications. Publiez le catalogue en plusieurs parties et ce qui va ensemble en une seule publication.",
    "Una publicación incluye como máximo {limit} cambios. Publica el catálogo por partes y lo que va junto en una sola publicación.",
  ],
  values: [
    "Changed values",
    "Geänderte Werte",
    "Valeurs modifiées",
    "Valores modificados",
  ],
  comparedWith: [
    "Compared with {name}:",
    "Im Vergleich zu {name}:",
    "Par rapport à {name} :",
    "En comparación con {name}:",
  ],
  contents: [
    "Show contents",
    "Inhalt anzeigen",
    "Afficher le contenu",
    "Mostrar contenido",
  ],
  hide: [
    "Hide contents",
    "Inhalt ausblenden",
    "Masquer le contenu",
    "Ocultar contenido",
  ],
  contentsOf: [
    "Contents of the release of {date}",
    "Inhalt der Veröffentlichung vom {date}",
    "Contenu de la publication du {date}",
    "Contenido de la publicación del {date}",
  ],
  recorded: [
    "Recorded state of {date}",
    "Festgehaltener Stand vom {date}",
    "État enregistré le {date}",
    "Estado registrado el {date}",
  ],
  notRecorded: [
    "The contents of this release were not recorded.",
    "Der Inhalt dieser Veröffentlichung wurde nicht festgehalten.",
    "Le contenu de cette publication n’a pas été enregistré.",
    "El contenido de esta publicación no se registró.",
  ],
  record: [
    "Record the current state",
    "Aktuellen Stand festhalten",
    "Enregistrer l’état actuel",
    "Registrar el estado actual",
  ],
  recordHint: [
    "Every release records what the live shop consists of. You can also do this at any time.",
    "Jede Veröffentlichung hält fest, woraus der Live-Shop besteht. Das geht auch jederzeit ohne Veröffentlichung.",
    "Chaque publication enregistre de quoi se compose la boutique en ligne. Vous pouvez aussi le faire à tout moment.",
    "Cada publicación registra de qué se compone la tienda en vivo. También puedes hacerlo en cualquier momento.",
  ],
  size: [
    "{count} parts",
    "{count} Bestandteile",
    "{count} éléments",
    "{count} elementos",
  ],
  software: [
    "Software version {version}",
    "Softwareversion {version}",
    "Version du logiciel {version}",
    "Versión del software {version}",
  ],
  requires: [
    "The models on sale need: {names}",
    "Die verkauften Modelle brauchen: {names}",
    "Les modèles en vente nécessitent : {names}",
    "Los modelos a la venta necesitan: {names}",
  ],
  changedHeading: [
    "New and changed",
    "Neu und geändert",
    "Nouveau et modifié",
    "Nuevo y modificado",
  ],
  unchanged: [
    "Nothing changed since the record before.",
    "Seit dem Stand davor hat sich nichts geändert.",
    "Rien n’a changé depuis l’enregistrement précédent.",
    "Nada ha cambiado desde el registro anterior.",
  ],
  first: [
    "This is the first record of this shop.",
    "Das ist der erste festgehaltene Stand dieses Shops.",
    "C’est le premier enregistrement de cette boutique.",
    "Este es el primer registro de esta tienda.",
  ],
  everything: [
    "Everything the shop consisted of",
    "Alles, woraus der Shop bestand",
    "Tout ce qui composait la boutique",
    "Todo lo que componía la tienda",
  ],
  added: ["New", "Neu", "Nouveau", "Nuevo"],
  changed: ["Changed", "Geändert", "Modifié", "Modificado"],
  removed: ["Removed", "Entfernt", "Supprimé", "Eliminado"],
  loading: [
    "Loading the contents…",
    "Inhalt wird geladen …",
    "Chargement du contenu…",
    "Cargando el contenido…",
  ],
} as const;

export type ReleaseWord = keyof typeof words;
export type UnitKind = keyof typeof kinds;

export const isUnitKind = (kind: string): kind is UnitKind =>
  Object.hasOwn(kinds, kind);

export function useReleaseText() {
  const context = useLocale();
  const i = { "en-GB": 0, "de-DE": 1, "fr-FR": 2, "es-ES": 3 }[context.locale];
  return {
    ...context,
    r: (key: ReleaseWord, values: Record<string, string> = {}) =>
      Object.entries(values).reduce<string>(
        (text, [name, value]) => text.replaceAll(`{${name}}`, value),
        words[key][i],
      ),
    kindName: (kind: UnitKind) => kinds[kind][i],
  };
}
