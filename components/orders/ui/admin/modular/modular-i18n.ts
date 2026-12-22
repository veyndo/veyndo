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
  composeTariff: {
    en: "Usage tariff",
    de: "Verbrauchstarif",
    fr: "Tarif de consommation",
    es: "Tarifa de consumo",
  },
  composeTariffHint: {
    en: "Amounts are in the smallest currency unit, such as cents, and include tax. Agreements on this version keep the tariff.",
    de: "Beträge stehen in der kleinsten Währungseinheit, etwa Cent, und enthalten die Steuer. Verträge auf diese Version behalten den Tarif.",
    fr: "Les montants sont dans la plus petite unité monétaire, par exemple en centimes, taxe comprise. Les contrats sur cette version gardent le tarif.",
    es: "Los importes están en la unidad monetaria más pequeña, como céntimos, con impuestos incluidos. Los contratos de esta versión conservan la tarifa.",
  },
  tariffUnit: {
    en: "Metered unit",
    de: "Gemessene Einheit",
    fr: "Unité mesurée",
    es: "Unidad medida",
  },
  tariffBase: {
    en: "Base fee per period",
    de: "Grundgebühr je Zeitraum",
    fr: "Abonnement par période",
    es: "Cuota fija por periodo",
  },
  tariffIncluded: {
    en: "Included units",
    de: "Enthaltene Einheiten",
    fr: "Unités incluses",
    es: "Unidades incluidas",
  },
  tariffPrice: {
    en: "Price per further unit",
    de: "Preis je weitere Einheit",
    fr: "Prix par unité supplémentaire",
    es: "Precio por unidad adicional",
  },
  tariffCap: {
    en: "Highest amount per period (optional)",
    de: "Höchstbetrag je Zeitraum (optional)",
    fr: "Montant maximal par période (facultatif)",
    es: "Importe máximo por periodo (opcional)",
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
  meterUnitLabel: {
    en: "Unit, as the tariff names it",
    de: "Einheit, wie der Tarif sie nennt",
    fr: "Unité, telle que nommée par le tarif",
    es: "Unidad, como la nombra la tarifa",
  },
  meterPeriodLabel: {
    en: "Billing period",
    de: "Abrechnungszeitraum",
    fr: "Période de facturation",
    es: "Periodo de facturación",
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
  overviewFailed: {
    en: "The business overview could not be loaded",
    de: "Die Geschäftsübersicht konnte nicht geladen werden",
    fr: "La vue d’ensemble n’a pas pu être chargée",
    es: "No se pudo cargar el resumen del negocio",
  },
  overviewWithheld: {
    en: "Your role does not include every list, so some records are not shown here.",
    de: "Deine Rolle umfasst nicht alle Listen. Einige Einträge werden hier nicht angezeigt.",
    fr: "Votre rôle n’inclut pas toutes les listes ; certaines entrées ne sont pas affichées ici.",
    es: "Tu rol no incluye todas las listas; algunos registros no se muestran aquí.",
  },
  recordsWithheld: {
    en: "Not visible to your role",
    de: "Für deine Rolle nicht sichtbar",
    fr: "Non visible pour votre rôle",
    es: "No visible para tu rol",
  },
  recordsUnavailable: {
    en: "Not loaded",
    de: "Nicht geladen",
    fr: "Non chargé",
    es: "No cargado",
  },
  retry: {
    en: "Try again",
    de: "Erneut versuchen",
    fr: "Réessayer",
    es: "Reintentar",
  },
  loading: {
    en: "Loading records …",
    de: "Einträge werden geladen …",
    fr: "Chargement des entrées …",
    es: "Cargando registros …",
  },
  openWorkspace: {
    en: "Open the full workspace",
    de: "Gesamten Arbeitsbereich öffnen",
    fr: "Ouvrir l’espace complet",
    es: "Abrir el espacio completo",
  },
  latestRecords: {
    en: "The latest 25 records of each list.",
    de: "Die neuesten 25 Einträge jeder Liste.",
    fr: "Les 25 dernières entrées de chaque liste.",
    es: "Los 25 registros más recientes de cada lista.",
  },
  noRecords: {
    en: "No records yet.",
    de: "Noch keine Einträge.",
    fr: "Aucune entrée pour le moment.",
    es: "Aún no hay registros.",
  },
  activeHeading: {
    en: "Active business models",
    de: "Aktive Geschäftsmodelle",
    fr: "Modèles économiques actifs",
    es: "Modelos de negocio activos",
  },
  activeHint: {
    en: "Choose what your shop runs. Every member then finds the matching areas first in the navigation.",
    de: "Wähle aus, was dein Shop betreibt. Alle im Team finden die passenden Bereiche dann ganz oben in der Navigation.",
    fr: "Choisissez les activités de votre boutique. Toute l’équipe trouve alors les espaces correspondants en tête de la navigation.",
    es: "Elige qué opera tu tienda. Todo el equipo encontrará las áreas correspondientes al principio de la navegación.",
  },
  activeSave: {
    en: "Save active models",
    de: "Aktive Modelle speichern",
    fr: "Enregistrer les modèles actifs",
    es: "Guardar modelos activos",
  },
  activeSaved: {
    en: "Active business models saved.",
    de: "Aktive Geschäftsmodelle gespeichert.",
    fr: "Modèles économiques actifs enregistrés.",
    es: "Modelos de negocio activos guardados.",
  },
  activeReadOnly: {
    en: "Your role can view this choice but not change it.",
    de: "Deine Rolle darf diese Auswahl ansehen, aber nicht ändern.",
    fr: "Votre rôle permet de consulter ce choix, pas de le modifier.",
    es: "Tu rol permite ver esta selección, pero no cambiarla.",
  },
  activeReload: {
    en: "Load the current choice",
    de: "Aktuelle Auswahl laden",
    fr: "Charger le choix actuel",
    es: "Cargar la selección actual",
  },
  activeUpgrade: {
    en: "Switch to version {version}",
    de: "Auf Version {version} wechseln",
    fr: "Passer à la version {version}",
    es: "Cambiar a la versión {version}",
  },
  activeMissing: {
    en: "No longer published",
    de: "Nicht mehr veröffentlicht",
    fr: "N’est plus publié",
    es: "Ya no está publicado",
  },
  machine: { en: "Machine", de: "Maschine", fr: "Machine", es: "Máquina" },
  machines: { en: "Machines", de: "Maschinen", fr: "Machines", es: "Máquinas" },
  capacityColumn: {
    en: "Capacity",
    de: "Kapazität",
    fr: "Capacité",
    es: "Capacidad",
  },
  reservations: {
    en: "Reservations",
    de: "Reservierungen",
    fr: "Réservations",
    es: "Reservas",
  },
  from: { en: "From", de: "Von", fr: "Du", es: "Desde" },
  until: { en: "Until", de: "Bis", fr: "Au", es: "Hasta" },
  quantity: { en: "Quantity", de: "Menge", fr: "Quantité", es: "Cantidad" },
  orderColumn: { en: "Order", de: "Bestellung", fr: "Commande", es: "Pedido" },
  noOrder: {
    en: "Not ordered yet",
    de: "Noch ohne Bestellung",
    fr: "Pas encore commandé",
    es: "Aún sin pedido",
  },
  rentalsHeading: {
    en: "Handovers and returns",
    de: "Übergaben und Rückgaben",
    fr: "Remises et retours",
    es: "Entregas y devoluciones",
  },
  status: { en: "Status", de: "Status", fr: "Statut", es: "Estado" },
  usageHeading: {
    en: "Metered periods",
    de: "Abgerechnete Messperioden",
    fr: "Périodes mesurées",
    es: "Periodos medidos",
  },
  meter: {
    en: "Meter or subscription",
    de: "Zähler oder Abo",
    fr: "Compteur ou abonnement",
    es: "Contador o suscripción",
  },
  period: { en: "Period", de: "Zeitraum", fr: "Période", es: "Periodo" },
  consumption: {
    en: "Usage",
    de: "Verbrauch",
    fr: "Consommation",
    es: "Consumo",
  },
  amount: { en: "Amount", de: "Betrag", fr: "Montant", es: "Importe" },
  accessHeading: {
    en: "Access rights",
    de: "Zugangsrechte",
    fr: "Droits d’accès",
    es: "Derechos de acceso",
  },
  accessSubject: {
    en: "Access to",
    de: "Zugang zu",
    fr: "Accès à",
    es: "Acceso a",
  },
  uses: { en: "Uses", de: "Nutzungen", fr: "Utilisations", es: "Usos" },
  contractsHeading: {
    en: "Contracts",
    de: "Verträge",
    fr: "Contrats",
    es: "Contratos",
  },
  contract: { en: "Contract", de: "Vertrag", fr: "Contrat", es: "Contrato" },
  modelColumn: {
    en: "Business model",
    de: "Geschäftsmodell",
    fr: "Modèle économique",
    es: "Modelo de negocio",
  },
  openSteps: {
    en: "Open steps",
    de: "Offene Schritte",
    fr: "Étapes ouvertes",
    es: "Pasos abiertos",
  },
  tradersHeading: {
    en: "Traders and payouts",
    de: "Händler und Auszahlungen",
    fr: "Vendeurs et versements",
    es: "Vendedores y pagos",
  },
  trader: {
    en: "Trader or partner",
    de: "Händler oder Partner",
    fr: "Vendeur ou partenaire",
    es: "Vendedor o socio",
  },
  share: { en: "Share", de: "Anteil", fr: "Part", es: "Parte" },
  payout: { en: "Payout", de: "Auszahlung", fr: "Versement", es: "Pago" },
  payoutReleased: {
    en: "Released",
    de: "Freigegeben",
    fr: "Libéré",
    es: "Liberado",
  },
  payoutOpen: { en: "Open", de: "Offen", fr: "En attente", es: "Pendiente" },
  views: {
    reservations: {
      en: "Machines & reservations",
      de: "Maschinen & Reservierungen",
      fr: "Machines et réservations",
      es: "Máquinas y reservas",
    },
    metering: {
      en: "Meters & usage",
      de: "Zähler & Verbrauch",
      fr: "Compteurs et consommation",
      es: "Contadores y consumo",
    },
    access: {
      en: "Access & memberships",
      de: "Zugänge & Mitgliedschaften",
      fr: "Accès et adhésions",
      es: "Accesos y membresías",
    },
    agreements: {
      en: "Contracts & services",
      de: "Verträge & Leistungen",
      fr: "Contrats et prestations",
      es: "Contratos y servicios",
    },
    settlements: {
      en: "Traders & payouts",
      de: "Händler & Auszahlungen",
      fr: "Vendeurs et versements",
      es: "Vendedores y pagos",
    },
  },
  viewHints: {
    reservations: {
      en: "What you lend or book out, when it is reserved and what has been handed over.",
      de: "Was du verleihst oder verbuchst, wann es reserviert ist und was übergeben wurde.",
      fr: "Ce que vous louez ou réservez, les créneaux pris et ce qui a été remis.",
      es: "Lo que alquilas o reservas, cuándo está ocupado y qué se ha entregado.",
    },
    metering: {
      en: "What is metered and the usage of each billing period.",
      de: "Was gemessen wird und der Verbrauch je Abrechnungszeitraum.",
      fr: "Ce qui est mesuré et la consommation de chaque période de facturation.",
      es: "Qué se mide y el consumo de cada periodo de facturación.",
    },
    access: {
      en: "Who may use which service and how often it was used.",
      de: "Wer welche Leistung nutzen darf und wie oft sie genutzt wurde.",
      fr: "Qui peut utiliser quel service et combien de fois il l’a été.",
      es: "Quién puede usar cada servicio y cuántas veces se ha usado.",
    },
    agreements: {
      en: "Agreed contracts with the steps that are still open.",
      de: "Geschlossene Verträge mit den noch offenen Schritten.",
      fr: "Les contrats conclus et les étapes encore ouvertes.",
      es: "Contratos acordados con los pasos aún abiertos.",
    },
    settlements: {
      en: "How each order is divided between traders and which payouts are released.",
      de: "Wie jede Bestellung auf Händler aufgeteilt wird und welche Auszahlungen freigegeben sind.",
      fr: "La répartition de chaque commande entre vendeurs et les versements libérés.",
      es: "Cómo se reparte cada pedido entre vendedores y qué pagos están liberados.",
    },
  },
  states: {
    reserved: {
      en: "Reserved",
      de: "Reserviert",
      fr: "Réservé",
      es: "Reservado",
    },
    handed_over: {
      en: "Handed over",
      de: "Übergeben",
      fr: "Remis",
      es: "Entregado",
    },
    returned: {
      en: "Returned",
      de: "Zurückgegeben",
      fr: "Rendu",
      es: "Devuelto",
    },
    closed: { en: "Closed", de: "Abgeschlossen", fr: "Clôturé", es: "Cerrado" },
    damaged: { en: "Damaged", de: "Beschädigt", fr: "Endommagé", es: "Dañado" },
    pending: {
      en: "Pending",
      de: "Ausstehend",
      fr: "En attente",
      es: "Pendiente",
    },
    active: { en: "Active", de: "Aktiv", fr: "Actif", es: "Activo" },
    suspended: {
      en: "Suspended",
      de: "Pausiert",
      fr: "Suspendu",
      es: "Suspendido",
    },
    revoked: { en: "Revoked", de: "Widerrufen", fr: "Révoqué", es: "Revocado" },
    expired: { en: "Expired", de: "Abgelaufen", fr: "Expiré", es: "Caducado" },
    open: { en: "Open", de: "Offen", fr: "Ouvert", es: "Abierto" },
    settled: { en: "Settled", de: "Erledigt", fr: "Réglé", es: "Liquidado" },
    cancelled: {
      en: "Cancelled",
      de: "Storniert",
      fr: "Annulé",
      es: "Cancelado",
    },
  },
  profiles: {
    "dtc-retail": {
      en: "Own-brand retail",
      de: "Handel mit eigener Marke",
      fr: "Vente directe de sa marque",
      es: "Venta directa de marca propia",
    },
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

type Nested = "profiles" | "channels" | "views" | "viewHints" | "states";
export type ModularWord = Exclude<keyof typeof text, Nested>;
export type BusinessViewId = keyof typeof text.views;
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
    m: (key: ModularWord, values: Record<string, string> = {}) =>
      Object.entries(values).reduce<string>(
        (words, [name, value]) => words.replaceAll(`{${name}}`, value),
        text[key][lang],
      ),
    /** The sidebar and page name of a business view; the area's own name for an unknown one. */
    viewName: (id: string) =>
      id in text.views
        ? text.views[id as BusinessViewId][lang]
        : text.title[lang],
    viewHint: (id: BusinessViewId) => text.viewHints[id][lang],
    /** A record state in plain words; a state this release does not know stays readable as sent. */
    stateName: (state: string) =>
      state in text.states
        ? text.states[state as keyof typeof text.states][lang]
        : state,
    profileName: (id: ProfileOptionId) => text.profiles[id][lang],
    /** A bundled model by its translated name; a shop's own model by the title it was published with. */
    modelName: (id: string, title?: string) =>
      id in text.profiles
        ? text.profiles[id as ProfileOptionId][lang]
        : title || id,
    channelName: (id: ChannelOptionId) => text.channels[id][lang],
  };
}
