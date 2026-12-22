/** Review of a proposed app version: decisions between a person and the AI, and the names of every part of an app definition. */
import { useLocale } from "./i18n";
export const appReviewWords = {
  conflicts: [
    "Your changes and the AI differ here",
    "Hier unterscheiden sich deine Änderungen und die KI",
    "Ici, vos modifications et l’IA diffèrent",
    "Aquí difieren tus cambios y la IA",
  ],
  conflictsHint: [
    "Your version stays unless you choose the AI version.",
    "Deine Fassung bleibt, solange du nicht die Fassung der KI wählst.",
    "Votre version est conservée, sauf si vous choisissez celle de l’IA.",
    "Se conserva tu versión salvo que elijas la de la IA.",
  ],
  mine: ["Your version", "Deine Fassung", "Votre version", "Tu versión"],
  ai: ["AI version", "Fassung der KI", "Version de l’IA", "Versión de la IA"],
  allMine: [
    "Keep all of mine",
    "Alle meine behalten",
    "Garder toutes les miennes",
    "Conservar todas las mías",
  ],
  allAi: [
    "Use all from the AI",
    "Alle von der KI übernehmen",
    "Prendre toutes celles de l’IA",
    "Usar todas las de la IA",
  ],
  conflictChanged: [
    "You both changed this.",
    "Ihr habt das beide geändert.",
    "Vous l’avez modifié tous les deux.",
    "Ambos lo habéis cambiado.",
  ],
  conflictRemoved: [
    "The AI left out something you wrote.",
    "Die KI hat etwas weggelassen, das von dir stammt.",
    "L’IA a omis quelque chose que vous avez écrit.",
    "La IA omitió algo que escribiste.",
  ],
  conflictRestored: [
    "The AI brings back something you deleted.",
    "Die KI bringt etwas zurück, das du gelöscht hast.",
    "L’IA rétablit quelque chose que vous avez supprimé.",
    "La IA recupera algo que eliminaste.",
  ],
  conflictOrder: [
    "You and the AI chose a different order.",
    "Du und die KI habt eine andere Reihenfolge gewählt.",
    "Vous et l’IA avez choisi un ordre différent.",
    "Tú y la IA elegisteis un orden distinto.",
  ],
  stale: [
    "The draft changed after this proposal was made. Merge again to add it to your current version. Your edits stay.",
    "Der Entwurf wurde nach diesem Vorschlag geändert. Führe ihn erneut mit deiner aktuellen Fassung zusammen. Deine Änderungen bleiben erhalten.",
    "Le brouillon a changé depuis cette proposition. Fusionnez à nouveau avec votre version actuelle. Vos modifications sont conservées.",
    "El borrador cambió después de esta propuesta. Combínala de nuevo con tu versión actual. Tus cambios se conservan.",
  ],
  merge: [
    "Merge again",
    "Erneut zusammenführen",
    "Fusionner à nouveau",
    "Combinar de nuevo",
  ],
  details: [
    "About the app",
    "Über die App",
    "À propos de l’app",
    "Sobre la app",
  ],
  code: [
    "Rules and source code",
    "Regeln und Quellcode",
    "Règles et code source",
    "Reglas y código fuente",
  ],
  moved: ["Reordered", "Neu geordnet", "Réordonné", "Reordenado"],
  before: ["Before", "Vorher", "Avant", "Antes"],
  after: ["After", "Nachher", "Après", "Después"],
  nothing: ["Not set", "Nicht gesetzt", "Non défini", "Sin definir"],
  showValues: [
    "Show values",
    "Werte anzeigen",
    "Afficher les valeurs",
    "Mostrar valores",
  ],
  sourceChanges: [
    "Changed source lines",
    "Geänderte Quellzeilen",
    "Lignes de code modifiées",
    "Líneas de código modificadas",
  ],
  unchangedLines: [
    "{count} unchanged lines",
    "{count} unveränderte Zeilen",
    "{count} lignes inchangées",
    "{count} líneas sin cambios",
  ],
} as const;
/** Members of an app definition as a reviewer reads them; anything else keeps its technical name. */
export const manifestWords = {
  id: ["App ID", "App-ID", "ID de l’app", "ID de la app"],
  version: ["Version", "Version", "Version", "Versión"],
  coreApi: [
    "Platform interface",
    "Plattform-Schnittstelle",
    "Interface de la plateforme",
    "Interfaz de la plataforma",
  ],
  runtime: ["Runtime", "Laufzeit", "Exécution", "Ejecución"],
  name: ["Name", "Name", "Nom", "Nombre"],
  category: ["Category", "Kategorie", "Catégorie", "Categoría"],
  license: ["Licence", "Lizenz", "Licence", "Licencia"],
  origin: ["Origin", "Herkunft", "Origine", "Origen"],
  presentation: ["Presentation", "Darstellung", "Présentation", "Presentación"],
  distribution: ["Publisher", "Herausgeber", "Éditeur", "Editor"],
  settings: ["Settings", "Einstellungen", "Paramètres", "Ajustes"],
  capability: [
    "Goal and examples",
    "Ziel und Beispiele",
    "Objectif et exemples",
    "Objetivo y ejemplos",
  ],
  entities: [
    "Data models",
    "Datenmodelle",
    "Modèles de données",
    "Modelos de datos",
  ],
  schemaMigrations: [
    "Data migration",
    "Datenübernahme",
    "Migration des données",
    "Migración de datos",
  ],
  views: ["Views", "Ansichten", "Vues", "Vistas"],
  surfaces: ["Placements", "Platzierungen", "Emplacements", "Ubicaciones"],
  slots: ["Page areas", "Seitenbereiche", "Zones de page", "Zonas de página"],
  lifecycles: ["Workflows", "Abläufe", "Processus", "Procesos"],
  events: ["Events", "Ereignisse", "Événements", "Eventos"],
  eventFilters: [
    "Event filters",
    "Ereignisfilter",
    "Filtres d’événements",
    "Filtros de eventos",
  ],
  eventDelivery: [
    "Event delivery",
    "Ereigniszustellung",
    "Livraison des événements",
    "Entrega de eventos",
  ],
  schedules: ["Schedules", "Zeitpläne", "Planifications", "Programaciones"],
  webhooks: ["Webhooks", "Webhooks", "Webhooks", "Webhooks"],
  commerceHooks: [
    "Commerce rules",
    "Commerce-Regeln",
    "Règles commerciales",
    "Reglas comerciales",
  ],
  configuration: [
    "Product configuration",
    "Produktkonfiguration",
    "Configuration du produit",
    "Configuración del producto",
  ],
  permissions: ["Permissions", "Berechtigungen", "Droits", "Permisos"],
  actions: ["Actions", "Aktionen", "Actions", "Acciones"],
  apiRoutes: ["API routes", "API-Routen", "Routes d’API", "Rutas de API"],
  intelligence: ["AI access", "KI-Zugriff", "Accès IA", "Acceso de IA"],
  paymentProvider: [
    "Payment provider",
    "Zahlungsanbieter",
    "Prestataire de paiement",
    "Proveedor de pago",
  ],
  blocks: ["Elements", "Elemente", "Éléments", "Elementos"],
  fields: ["Fields", "Felder", "Champs", "Campos"],
  choices: ["Choices", "Auswahl", "Choix", "Opciones"],
  label: ["Label", "Beschriftung", "Libellé", "Etiqueta"],
  title: ["Title", "Titel", "Titre", "Título"],
  text: ["Text", "Text", "Texte", "Texto"],
  description: ["Description", "Beschreibung", "Description", "Descripción"],
  layout: ["Layout", "Layout", "Disposition", "Diseño"],
  geometry: [
    "Position and size",
    "Position und Größe",
    "Position et taille",
    "Posición y tamaño",
  ],
  source: ["Source code", "Quellcode", "Code source", "Código fuente"],
  wasmSource: ["Source code", "Quellcode", "Code source", "Código fuente"],
  examples: ["Examples", "Beispiele", "Exemples", "Ejemplos"],
  publicRead: [
    "Public read access",
    "Öffentlich lesbar",
    "Lecture publique",
    "Lectura pública",
  ],
} as const;
export type AppReviewKey = keyof typeof appReviewWords;
const index = (locale: string) =>
  locale.startsWith("de")
    ? 1
    : locale.startsWith("fr")
      ? 2
      : locale.startsWith("es")
        ? 3
        : 0;
export function useAppReviewText() {
  const { locale } = useLocale();
  const i = index(locale);
  return {
    r: (key: AppReviewKey) => appReviewWords[key][i],
    /** The reader's word for a member, or undefined for a technical name. */
    member: (name: string): string | undefined =>
      Object.hasOwn(manifestWords, name)
        ? manifestWords[name as keyof typeof manifestWords][i]
        : undefined,
  };
}
