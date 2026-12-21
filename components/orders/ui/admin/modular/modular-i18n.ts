/** Localized operator vocabulary for the Modular Commerce Admin workspace (EN/DE/FR/ES). */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";

const text = {
  composeTitle: {
    en: "Combine business models",
    de: "Geschäftsmodelle kombinieren",
    fr: "Combiner des modèles économiques",
    es: "Combinar modelos de negocio",
  },
  composeHint: {
    en: "Select the offers to publish together. This creates a versioned offer in this workspace.",
    de: "Wähle die Leistungen aus, die gemeinsam angeboten werden sollen. Die neue Version wird in diesem Arbeitsbereich veröffentlicht.",
    fr: "Sélectionnez les prestations à publier ensemble dans cet espace de travail.",
    es: "Selecciona las prestaciones que se publicarán juntas en este espacio.",
  },
  composeProduct: {
    en: "Storefront price product ID",
    de: "Produkt-ID für den Verkaufspreis",
    fr: "Identifiant du produit tarifaire",
    es: "ID del producto para el precio",
  },
  composeResource: {
    en: "Capacity pool",
    de: "Kapazitätspool",
    fr: "Réserve de capacité",
    es: "Grupo de capacidad",
  },
  composeId: {
    en: "Model ID",
    de: "Modell-ID",
    fr: "Identifiant du modèle",
    es: "ID del modelo",
  },
  composeVersion: {
    en: "Version",
    de: "Version",
    fr: "Version",
    es: "Versión",
  },
  composePreview: {
    en: "Generate and review",
    de: "Erstellen und prüfen",
    fr: "Générer et vérifier",
    es: "Generar y revisar",
  },
  composeSave: {
    en: "Publish combined offer",
    de: "Gemeinsames Angebot veröffentlichen",
    fr: "Publier l’offre combinée",
    es: "Publicar oferta combinada",
  },
  title: {
    en: "Business Models",
    de: "Geschäftsmodelle",
    fr: "Modèles économiques",
    es: "Modelos de negocio",
  },
  subtitle: {
    en: "Compose atomic commerce modules, inspect generated TaskSpec flows, manage live capacity/entitlements/rentals/metering/splits and preview brand designs.",
    de: "Atomare Bausteine kombinieren, generierte TaskSpec-Oberflächen prüfen, Kapazitäten/Rechte/Mieten/Verbrauch/Splits steuern und Designpläne testen.",
    fr: "Composez les modules atomiques, inspectez les flux TaskSpec, pilotez capacités/droits/locations/consommation/répartitions et aperçus design.",
    es: "Compón módulos atómicos, inspecciona flujos TaskSpec, gestiona capacidad/accesos/alquileres/consumo/repartos y previsualiza diseños.",
  },
  profileLabel: {
    en: "Business model profile",
    de: "Geschäftsmodell-Profil",
    fr: "Profil économique",
    es: "Perfil de negocio",
  },
  channelLabel: {
    en: "Surface channel",
    de: "Oberflächenkanal",
    fr: "Canal de surface",
    es: "Canal de superficie",
  },
  loadTasks: {
    en: "Generate TaskSpec plan",
    de: "TaskSpec-Plan erzeugen",
    fr: "Générer le plan TaskSpec",
    es: "Generar plan TaskSpec",
  },
  compileDemoModel: {
    en: "Compile & store combined model",
    de: "Kombiniertes Modell kompilieren",
    fr: "Compiler et enregistrer le modèle",
    es: "Compilar y guardar modelo",
  },
  discoverTools: {
    en: "Discover permitted tools",
    de: "Zulässige Werkzeuge finden",
    fr: "Découvrir les outils autorisés",
    es: "Descubrir herramientas permitidas",
  },
  previewDesign: {
    en: "Generate 3 brand directions",
    de: "3 Design-Richtungen erzeugen",
    fr: "Générer 3 directions design",
    es: "Generar 3 direcciones de diseño",
  },
  checkRelease: {
    en: "Inspect release gates",
    de: "Freigabe-Tore prüfen",
    fr: "Vérifier les critères de publication",
    es: "Revisar puertas de publicación",
  },
  opsHeading: {
    en: "Live PostgreSQL operations",
    de: "Produktive PostgreSQL-Operationen",
    fr: "Opérations PostgreSQL en direct",
    es: "Operaciones PostgreSQL en vivo",
  },
  resourceKey: {
    en: "Capacity resource key",
    de: "Kapazitäts-Ressource",
    fr: "Clé de ressource",
    es: "Clave de recurso",
  },
  capacityCount: {
    en: "Total capacity",
    de: "Gesamtkapazität",
    fr: "Capacité totale",
    es: "Capacidad total",
  },
  savePool: {
    en: "Upsert capacity pool",
    de: "Kapazitäts-Pool speichern",
    fr: "Enregistrer le pool",
    es: "Guardar grupo de capacidad",
  },
  orderIdLabel: {
    en: "Order ID",
    de: "Auftrags-ID",
    fr: "ID de commande",
    es: "ID de pedido",
  },
  reconcileBtn: {
    en: "Reconcile obligations",
    de: "Pflichten abgleichen",
    fr: "Réconcilier les obligations",
    es: "Conciliar obligaciones",
  },
  meterSubLabel: {
    en: "Subscription / meter ID",
    de: "Abo- / Zähler-ID",
    fr: "ID d’abonnement / compteur",
    es: "ID de suscripción / medidor",
  },
  meterQtyLabel: {
    en: "Meter quantity (units)",
    de: "Verbrauchsmenge (Einheiten)",
    fr: "Quantité mesurée",
    es: "Cantidad medida",
  },
  recordAndRate: {
    en: "Record & rate Messdienst period",
    de: "Messwert erfassen & bewerten",
    fr: "Enregistrer et tarifer la période",
    es: "Registrar y tarificar periodo",
  },
  tasksHeading: {
    en: "Generated tasks",
    de: "Erzeugte Aufgaben",
    fr: "Tâches générées",
    es: "Tareas generadas",
  },
  workspaceHeading: {
    en: "Generated model workspace",
    de: "Generierter Modell-Arbeitsbereich",
    fr: "Espace de travail du modèle",
    es: "Espacio de trabajo del modelo",
  },
  workspaceHint: {
    en: "Operational modules and live counts derived directly from the selected model offerPlan.",
    de: "Betriebsmodule und Live-Kennzahlen direkt aus dem kompilierten offerPlan des gewählten Modells.",
    fr: "Modules opérationnels et compteurs dérivés directement de l’offerPlan compilé.",
    es: "Módulos operativos y conteos en vivo derivados directamente del offerPlan compilado.",
  },
  workspaceEmpty: {
    en: "No declared offerPlan lines are available for this model yet.",
    de: "Für dieses Modell sind noch keine deklarierten offerPlan-Zeilen verfügbar.",
    fr: "Aucune ligne offerPlan déclarée n’est encore disponible pour ce modèle.",
    es: "Aún no hay líneas offerPlan declaradas para este modelo.",
  },
  workspaceCommitment: {
    en: "Commitment",
    de: "Verpflichtung",
    fr: "Engagement",
    es: "Compromiso",
  },
  workspaceCharge: {
    en: "Billing",
    de: "Abrechnung",
    fr: "Facturation",
    es: "Facturación",
  },
  workspaceResource: {
    en: "Resource",
    de: "Ressource",
    fr: "Ressource",
    es: "Recurso",
  },
  workspaceSlotRequired: {
    en: "Requires time-window allocation",
    de: "Erfordert Zeitfenster-Reservierung",
    fr: "Nécessite une réservation de créneau",
    es: "Requiere reserva de franja horaria",
  },
  workspaceLiveRecords: {
    en: "Live records",
    de: "Live-Einträge",
    fr: "Enregistrements actifs",
    es: "Registros activos",
  },
  workspaceFocusAction: {
    en: "Focus operations",
    de: "Bereich fokussieren",
    fr: "Ouvrir l’opération",
    es: "Enfocar operación",
  },
  toolsHeading: {
    en: "Admitted tools",
    de: "Zulässige Werkzeuge",
    fr: "Outils admis",
    es: "Herramientas admitidas",
  },
  designHeading: {
    en: "Design & WCAG audit",
    de: "Design- & WCAG-Prüfung",
    fr: "Design et audit WCAG",
    es: "Diseño y auditoría WCAG",
  },
  statusReady: {
    en: "Ready",
    de: "Bereit",
    fr: "Prêt",
    es: "Listo",
  },
  statusBusy: {
    en: "Executing …",
    de: "Wird ausgeführt …",
    fr: "Exécution …",
    es: "Ejecutando …",
  },
  searchQueryLabel: {
    en: "Tool filter keyword",
    de: "Werkzeug-Suchbegriff",
    fr: "Mot-clé d’outil",
    es: "Palabra clave",
  },
  brandLabel: {
    en: "Brand name",
    de: "Markenname",
    fr: "Nom de marque",
    es: "Nombre de marca",
  },
  subModelLabel: {
    en: "Linked sub-model capability",
    de: "Verknüpfte Untermodell-Fähigkeit",
    fr: "Sous-modèle associé",
    es: "Submodelo vinculado",
  },
  bindAgreementBtn: {
    en: "Bind versioned agreement",
    de: "Versionierte Vereinbarung binden",
    fr: "Lier l’accord versionné",
    es: "Vincular acuerdo versionado",
  },
  subjectLabel: {
    en: "Entitlement / resource subject",
    de: "Rechte- / Verleih-Ressource",
    fr: "Objet du droit / location",
    es: "Sujeto de derecho / alquiler",
  },
  grantEntitlementBtn: {
    en: "Grant access pass",
    de: "Zugangsrecht erteilen",
    fr: "Accorder le droit",
    es: "Conceder acceso",
  },
  createRentalBtn: {
    en: "Create & handover rental",
    de: "Miete anlegen & übergeben",
    fr: "Créer et remettre la location",
    es: "Crear y entregar alquiler",
  },
  partnerLabel: {
    en: "Partner / provider ID",
    de: "Partner- / Anbieter-ID",
    fr: "ID du partenaire",
    es: "ID de proveedor socio",
  },
  splitBtn: {
    en: "Record split & verify payout",
    de: "Multi-Party Split & Payout freigeben",
    fr: "Enregistrer répartition et payer",
    es: "Registrar reparto y liberar pago",
  },
  overviewRefresh: {
    en: "Refresh live PostgreSQL state",
    de: "Live-Bestand aus PostgreSQL laden",
    fr: "Actualiser l’état PostgreSQL",
    es: "Actualizar estado en PostgreSQL",
  },
  overviewHeading: {
    en: "Persisted PostgreSQL models, agreements & ledgers",
    de: "Gespeicherte PostgreSQL-Modelle, Verträge & Bestände",
    fr: "Modèles, accords et registres PostgreSQL",
    es: "Modelos, acuerdos y registros en PostgreSQL",
  },
  modelsHeading: {
    en: "Compiled models",
    de: "Kompilierte Modelle",
    fr: "Modèles compilés",
    es: "Modelos compilados",
  },
  agreementsHeading: {
    en: "Version-pinned agreements",
    de: "Versionierte Abschlüsse",
    fr: "Accords versionnés",
    es: "Acuerdos versionados",
  },
  poolsHeading: {
    en: "Capacity pools",
    de: "Kapazitäts-Pools",
    fr: "Pools de capacité",
    es: "Grupos de capacidad",
  },
  entitlementsHeading: {
    en: "Entitlements & rentals",
    de: "Rechte & Mieten",
    fr: "Droits et locations",
    es: "Accesos y alquileres",
  },
  splitsHeading: {
    en: "Splits & rated metering periods",
    de: "Splits & bewertete Messperioden",
    fr: "Répartitions et périodes tarifées",
    es: "Repartos y periodos tarificados",
  },
  selectRowBtn: {
    en: "Load into workbench",
    de: "Übernehmen",
    fr: "Charger",
    es: "Cargar",
  },
  customJsonHeading: {
    en: "Custom recursive ModelDefinition compiler",
    de: "Eigener rekursiver Modell-Compiler (JSON)",
    fr: "Compilateur de modèle JSON récursif",
    es: "Compilador personalizado de modelos (JSON)",
  },
  customJsonLabel: {
    en: "Recursive model bundle JSON",
    de: "Rekursive Modelldefinition (JSON)",
    fr: "Définition JSON du modèle récursif",
    es: "Definición JSON del modelo recursivo",
  },
  compileCustomBtn: {
    en: "Compile & persist custom JSON",
    de: "Eigenes JSON kompilieren & speichern",
    fr: "Compiler et enregistrer le JSON",
    es: "Compilar y guardar JSON",
  },
  invalidJsonErr: {
    en: "Invalid JSON model bundle",
    de: "Ungültiges JSON-Modellbündel",
    fr: "Bundle JSON invalide",
    es: "JSON de modelo inválido",
  },
  runTaskActionBtn: {
    en: "Execute via MCP",
    de: "Über MCP ausführen",
    fr: "Exécuter via MCP",
    es: "Ejecutar vía MCP",
  },
  profiles: {
    "physical-goods": {
      en: "Physical goods",
      de: "Warenverkauf",
      fr: "Biens physiques",
      es: "Bienes físicos",
    },
    "digital-access": {
      en: "Digital access & entitlements",
      de: "Digitale Leistung & Rechte",
      fr: "Accès numériques",
      es: "Acceso digital",
    },
    rental: {
      en: "Rental & handover",
      de: "Miete & Überlassung",
      fr: "Location et remise",
      es: "Alquiler y entrega",
    },
    subscription: {
      en: "Subscription cycles",
      de: "Abonnement",
      fr: "Abonnement",
      es: "Suscripción",
    },
    "usage-billing": {
      en: "Metered usage billing",
      de: "Verbrauchsabrechnung",
      fr: "Facturation à l’usage",
      es: "Facturación por consumo",
    },
    "combined-messdienst": {
      en: "Combined business model (Hardware + Sub + Usage + Splits)",
      de: "Kombiniertes Geschäftsmodell (Hardware + Abo + Verbrauch + Splits)",
      fr: "Modèle combiné",
      es: "Modelo combinado",
    },
    "booking-capacity": {
      en: "Booking & time-slot capacity",
      de: "Termin- & Kapazitätsbuchung",
      fr: "Réservation de capacité",
      es: "Reserva de capacidad",
    },
    services: {
      en: "Services & SLA",
      de: "Dienstleistungen",
      fr: "Services",
      es: "Servicios",
    },
    "membership-access": {
      en: "Membership access",
      de: "Mitgliedschaft",
      fr: "Adhésion",
      es: "Membresía",
    },
    "b2b-contract": {
      en: "B2B contract",
      de: "B2B-Rahmenvertrag",
      fr: "Contrat B2B",
      es: "Contrato B2B",
    },
    "negotiated-deal": {
      en: "Negotiated deal / Quote",
      de: "Verhandeltes Angebot",
      fr: "Devis négocié",
      es: "Acuerdo negociado",
    },
    marketplace: {
      en: "Multi-party marketplace",
      de: "Marktplatz (Splits & Payouts)",
      fr: "Place de marché",
      es: "Mercado multiparte",
    },
  },
  channels: {
    agent: { en: "Agent", de: "Agent", fr: "Agent", es: "Agente" },
    storefront: {
      en: "Storefront",
      de: "Storefront",
      fr: "Boutique",
      es: "Tienda",
    },
    admin: { en: "Admin", de: "Admin", fr: "Admin", es: "Admin" },
    embed: { en: "Embed", de: "Einbettung", fr: "Intégré", es: "Incrustado" },
  },
} as const;

export type ModularWord = Exclude<keyof typeof text, "profiles" | "channels">;
export type ProfileOptionId = keyof typeof text.profiles;
export type ChannelOptionId = keyof typeof text.channels;

export function useModularText() {
  const { locale } = useLocale();
  const lang = locale.startsWith("de")
    ? "de"
    : locale.startsWith("fr")
      ? "fr"
      : locale.startsWith("es")
        ? "es"
        : "en";
  return {
    m: (key: ModularWord) => text[key][lang],
    profileName: (id: ProfileOptionId) => text.profiles[id][lang],
    channelName: (id: ChannelOptionId) => text.channels[id][lang],
  };
}
