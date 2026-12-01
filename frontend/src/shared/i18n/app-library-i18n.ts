/** App library vocabulary and built-in summaries; no inferred connection or payment readiness. */
import { useLocale } from "./i18n";
export const libraryWords = {
  importPackage: [
    "Import app package",
    "App Paket importieren",
    "Importer une app",
    "Importar app",
  ],
  invalidPackage: [
    "Choose a JSON app manifest up to 48 KB with an ID and version.",
    "Wähle eine JSON App Definition bis 48 KB mit ID und Version.",
    "Choisissez une définition JSON de 48 Ko maximum avec un identifiant et une version.",
    "Elige una definición JSON de hasta 48 KB con ID y versión.",
  ],
  advancedConnection: [
    "Advanced connection & diagnostics",
    "Erweiterte Verbindung & Diagnose",
    "Connexion avancée et diagnostic",
    "Conexión avanzada y diagnóstico",
  ],
  advancedConnectionHint: [
    "These keys connect the app service to Veyndo. Configure the provider credential in the connection form above.",
    "Diese Schlüssel verbinden den App-Dienst mit Veyndo. Den Anbieterzugang konfigurierst du oben im Verbindungsformular.",
    "Ces clés relient le service à Veyndo. Configurez l’accès fournisseur dans le formulaire ci-dessus.",
    "Estas claves conectan el servicio con Veyndo. Configura la clave del proveedor en el formulario superior.",
  ],
  vercel: [
    "Connect your headless frontend and request a new deployment through a private Deploy Hook.",
    "Verbinde dein Headless-Frontend und fordere über einen privaten Deploy-Hook eine Bereitstellung an.",
    "Connectez votre frontend et demandez un déploiement via un Deploy Hook privé.",
    "Conecta tu frontend y solicita un despliegue con un Deploy Hook privado.",
  ],
  klaviyo: [
    "Send explicit events without subscribing customers to marketing.",
    "Übertrage gezielte Ereignisse, ohne Kunden für Marketing anzumelden.",
    "Envoyez des événements sans inscrire les clients au marketing.",
    "Envía eventos sin suscribir clientes a marketing.",
  ],
  hubspot: [
    "Create or update an explicitly selected CRM contact with protected customer-data permissions.",
    "Lege gezielt CRM-Kontakte an oder aktualisiere sie mit geschützten Kundendatenrechten.",
    "Créez ou modifiez des contacts CRM avec des droits protégés.",
    "Crea o actualiza contactos CRM con permisos de datos protegidos.",
  ],
  contentful: [
    "Read published content into shop knowledge in bounded pages. Storefront publishing remains separate.",
    "Übernimm veröffentlichte Inhalte seitenweise ins Shopwissen. Die Shop-Veröffentlichung bleibt ein eigener Schritt.",
    "Importez les contenus publiés dans les connaissances. La publication boutique reste séparée.",
    "Importa contenidos publicados al conocimiento. La publicación en la tienda es independiente.",
  ],
  algolia: [
    "Send bounded catalogue projections to search. Veyndo still calculates prices, inventory and checkout.",
    "Übertrage begrenzte Katalogdaten zur Suche. Preise, Bestand und Checkout berechnet weiter Veyndo.",
    "Envoyez le catalogue à la recherche. Veyndo conserve les prix, stocks et commandes.",
    "Envía el catálogo al buscador. Veyndo conserva precios, existencias y compra.",
  ],
  google_merchant: [
    "Publish your product feed to Google Merchant Center and see item issues. Veyndo keeps prices, stock and checkout.",
    "Veröffentliche deinen Produktfeed im Google Merchant Center und sieh Artikelprobleme. Preise, Bestand und Checkout bleiben bei Veyndo.",
    "Publiez votre flux produits dans Google Merchant Center et consultez les problèmes. Veyndo garde prix, stock et paiement.",
    "Publica tu feed de productos en Google Merchant Center y revisa los problemas. Veyndo conserva precios, existencias y compra.",
  ],
  meta_catalog: [
    "Publish your product feed to a Meta catalog (Facebook, Instagram and Meta AI shopping). Veyndo keeps prices, stock and checkout.",
    "Veröffentliche deinen Produktfeed in einem Meta-Katalog (Facebook, Instagram und Meta-KI-Shopping). Preise, Bestand und Checkout bleiben bei Veyndo.",
    "Publiez votre flux produits dans un catalogue Meta (Facebook, Instagram, achats Meta AI). Veyndo garde prix, stock et paiement.",
    "Publica tu feed de productos en un catálogo de Meta (Facebook, Instagram y compras con Meta AI). Veyndo conserva precios, existencias y compra.",
  ],
  openai_feed: [
    "Offer your product feed to ChatGPT shopping through a signed feed URL. Veyndo keeps prices, stock and checkout.",
    "Stelle deinen Produktfeed über eine signierte Feed-URL für das Einkaufen in ChatGPT bereit. Preise, Bestand und Checkout bleiben bei Veyndo.",
    "Proposez votre flux produits aux achats ChatGPT via une URL signée. Veyndo garde prix, stock et paiement.",
    "Ofrece tu feed de productos a las compras en ChatGPT mediante una URL firmada. Veyndo conserva precios, existencias y compra.",
  ],

  marketplaces: [
    "Amazon, eBay and Kaufland: dedicated channels, custom offers, field mapping and native order import.",
    "Amazon, eBay und Kaufland: eigene Kanäle, angepasste Angebote, Feldzuordnung und Bestellimport.",
    "Amazon, eBay et Kaufland : canaux, offres adaptées, mappage et commandes natives.",
    "Amazon, eBay y Kaufland: canales, ofertas propias, mapeo y pedidos nativos.",
  ],
  heading: [
    "Make your shop do more",
    "Mehr Möglichkeiten für deinen Shop",
    "Plus de possibilités pour votre boutique",
    "Más posibilidades para tu tienda",
  ],
  intro: [
    "Find the right tools. Connect services, shape experiences and manage every app in one place.",
    "Finde die passenden Werkzeuge. Verbinde Dienste, gestalte Erlebnisse und verwalte jede App an einem Ort.",
    "Trouvez les bons outils. Connectez des services et gérez chaque app au même endroit.",
    "Encuentra las herramientas adecuadas. Conecta servicios y gestiona cada app en un solo lugar.",
  ],
  installed: ["Installed", "Installiert", "Installées", "Instaladas"],
  discover: ["Discover", "Entdecken", "Découvrir", "Descubrir"],
  search: ["Search apps", "Apps suchen", "Rechercher des apps", "Buscar apps"],
  enabled: ["Enabled", "Aktiviert", "Activées", "Activadas"],
  disabled: ["Disabled", "Deaktiviert", "Désactivées", "Desactivadas"],
  allStatuses: [
    "All statuses",
    "Alle Status",
    "Tous les statuts",
    "Todos los estados",
  ],
  available: [
    "Available to install",
    "Zum Installieren verfügbar",
    "Disponible à installer",
    "Disponible para instalar",
  ],
  empty: [
    "No matching apps",
    "Keine passenden Apps",
    "Aucune app correspondante",
    "No hay apps coincidentes",
  ],
  reset: [
    "Reset filters",
    "Filter zurücksetzen",
    "Réinitialiser les filtres",
    "Restablecer filtros",
  ],
  loading: [
    "Loading your apps…",
    "Deine Apps werden geladen…",
    "Chargement de vos apps…",
    "Cargando tus apps…",
  ],
  retry: ["Try again", "Erneut versuchen", "Réessayer", "Reintentar"],
  permissions: [
    "App permissions",
    "App-Berechtigungen",
    "Autorisations de l’app",
    "Permisos de la app",
  ],
  disabledHint: [
    "Enable this app to use its interface and data. Existing data is retained.",
    "Aktiviere diese App, um Oberfläche und Daten zu nutzen. Vorhandene Daten bleiben erhalten.",
    "Activez cette app pour utiliser son interface. Les données sont conservées.",
    "Activa esta app para usar su interfaz. Los datos se conservan.",
  ],
  noInterface: [
    "This app has no standalone admin page. Use its settings or data tabs.",
    "Diese App hat keine eigene Admin-Seite. Nutze ihre Einstellungen oder den Datenbereich.",
    "Cette app n’a pas de page admin dédiée. Utilisez ses paramètres ou ses données.",
    "Esta app no tiene página de administración propia. Usa sus ajustes o datos.",
  ],
  noData: [
    "This app does not define editable data collections.",
    "Diese App definiert keine bearbeitbaren Datensammlungen.",
    "Cette app ne définit pas de collections modifiables.",
    "Esta app no define colecciones editables.",
  ],
  generic: [
    "Extend your shop with dedicated features, data and actions.",
    "Erweitere deinen Shop um eigene Funktionen, Daten und Aktionen.",
    "Étendez votre boutique avec des fonctions, données et actions dédiées.",
    "Amplía tu tienda con funciones, datos y acciones propias.",
  ],
  engraving: [
    "Personal messages on products, with server-calculated surcharges.",
    "Persönliche Botschaften auf Produkten mit serverseitig berechneten Aufpreisen.",
    "Messages personnalisés sur les produits avec suppléments calculés côté serveur.",
    "Mensajes personalizados en productos con recargos calculados en el servidor.",
  ],
  paypal: [
    "Connect PayPal. Account configuration and environment determine checkout availability.",
    "Verbinde PayPal. Kontoeinrichtung und Umgebung bestimmen die Verfügbarkeit im Checkout.",
    "Connectez PayPal. Le compte et l’environnement déterminent la disponibilité au paiement.",
    "Conecta PayPal. La cuenta y el entorno determinan su disponibilidad en el checkout.",
  ],
  stripe: [
    "Connect a Stripe account for cards, wallets and local payment methods. The operator runs the Stripe service.",
    "Verbinde ein Stripe-Konto für Karten, Wallets und lokale Zahlarten. Der Betreiber stellt den Stripe-Dienst bereit.",
    "Connectez un compte Stripe pour les cartes, portefeuilles et moyens de paiement locaux. L’opérateur fournit le service Stripe.",
    "Conecta una cuenta de Stripe para tarjetas, monederos y métodos de pago locales. El operador proporciona el servicio de Stripe.",
  ],
  shopware_payments: [
    "Integration contract for Shopware Payments. The official connector is still required.",
    "Integrationsvertrag für Shopware Payments. Der offizielle Anschluss wird weiterhin benötigt.",
    "Contrat d’intégration Shopware Payments. Le connecteur officiel reste nécessaire.",
    "Contrato de integración Shopware Payments. Aún se necesita el conector oficial.",
  ],
  storyfront: [
    "Connect your catalogue and checkout to conversational shopping experiences.",
    "Verbinde Katalog und Checkout mit dialogbasierten Shopping-Erlebnissen.",
    "Connectez votre catalogue et paiement à des expériences d’achat conversationnelles.",
    "Conecta catálogo y checkout con experiencias de compra conversacionales.",
  ],
  google_analytics: [
    "Consent-based storefront tracking and analytics for shop intelligence.",
    "Consent-basiertes Tracking im Shop und Analysedaten für die Shop-Intelligenz.",
    "Suivi avec consentement et données analytiques pour l’intelligence de la boutique.",
    "Seguimiento con consentimiento y analítica para la inteligencia de la tienda.",
  ],
  gmail: [
    "Bring support conversations into your shop’s knowledge with a configured Gmail connection.",
    "Integriere Support-Gespräche über einen eingerichteten Gmail-Anschluss in dein Shopwissen.",
    "Intégrez les conversations de support aux connaissances via une connexion Gmail configurée.",
    "Integra conversaciones de soporte mediante una conexión Gmail configurada.",
  ],
  slack: [
    "Send flow notifications to a configured Slack destination.",
    "Sende Flow-Benachrichtigungen an ein eingerichtetes Slack-Ziel.",
    "Envoyez des notifications de flux vers une destination Slack configurée.",
    "Envía notificaciones de flujos a un destino Slack configurado.",
  ],
  email: [
    "Transactional email through SMTP, Resend or SendGrid, with delivery history.",
    "Transaktions-E-Mails über SMTP, Resend oder SendGrid mit Versandhistorie.",
    "E-mails transactionnels via SMTP, Resend ou SendGrid avec historique.",
    "Correos transaccionales mediante SMTP, Resend o SendGrid con historial.",
  ],
  care: [
    "Maintain product care guides and display them in your storefront.",
    "Pflege Produkthinweise und zeige sie direkt im Storefront an.",
    "Gérez les conseils d’entretien et affichez-les dans votre boutique.",
    "Gestiona guías de cuidado y muéstralas en tu tienda.",
  ],
  entities: [
    "Data collections",
    "Datensammlungen",
    "Collections",
    "Colecciones",
  ],
  actions: [
    "API & agent actions",
    "API- & Agent-Aktionen",
    "Actions API et agents",
    "Acciones API y agentes",
  ],
  surfaces: ["Interfaces", "Oberflächen", "Interfaces", "Interfaces"],
  events: [
    "Event subscriptions",
    "Event-Abonnements",
    "Abonnements aux événements",
    "Suscripciones a eventos",
  ],
  noEvents: [
    "No event subscriptions",
    "Keine Event-Abonnements",
    "Aucun abonnement aux événements",
    "Sin suscripciones a eventos",
  ],
  revision: ["Revision", "Revision", "Révision", "Revisión"],
  runtime: ["Runtime", "Laufzeit", "Exécution", "Ejecución"],
  configure: ["Manage app", "App verwalten", "Gérer l’app", "Gestionar app"],
  pauseTitle: [
    "Disable this app?",
    "Diese App deaktivieren?",
    "Désactiver cette app ?",
    "¿Desactivar esta app?",
  ],
  pauseHint: [
    "Its interfaces and actions become unavailable. Data is retained; reactivation is possible.",
    "Ihre Oberflächen und Aktionen sind danach nicht verfügbar. Daten bleiben erhalten; du kannst sie wieder aktivieren.",
    "Ses interfaces et actions deviennent indisponibles. Les données sont conservées.",
    "Sus interfaces y acciones dejan de estar disponibles. Los datos se conservan.",
  ],
} as const;
export type LibraryKey = keyof typeof libraryWords;
export function useLibraryText() {
  const { locale } = useLocale();
  const index = locale.startsWith("de")
    ? 1
    : locale.startsWith("fr")
      ? 2
      : locale.startsWith("es")
        ? 3
        : 0;
  return (key: LibraryKey) => libraryWords[key][index];
}
