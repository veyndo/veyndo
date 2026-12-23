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
    en: "Product that sets the price (ID or number)",
    de: "Produkt, das den Preis bestimmt (ID oder Nummer)",
    fr: "Produit qui fixe le prix (ID ou référence)",
    es: "Producto que fija el precio (ID o número)",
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
    en: "Amounts are in {currency} and include tax. Agreements on this version keep the tariff.",
    de: "Beträge stehen in {currency} und enthalten die Steuer. Verträge auf diese Version behalten den Tarif.",
    fr: "Les montants sont en {currency}, taxe comprise. Les contrats sur cette version gardent le tarif.",
    es: "Los importes están en {currency}, con impuestos incluidos. Los contratos de esta versión conservan la tarifa.",
  },
  tariffAmountInvalid: {
    en: "Enter an exact amount in {currency}, for example {example}.",
    de: "Gib einen genauen Betrag in {currency} ein, zum Beispiel {example}.",
    fr: "Saisissez un montant exact en {currency}, par exemple {example}.",
    es: "Introduce un importe exacto en {currency}, por ejemplo {example}.",
  },
  tariffCountInvalid: {
    en: "Enter a whole number.",
    de: "Gib eine ganze Zahl ein.",
    fr: "Saisissez un nombre entier.",
    es: "Introduce un número entero.",
  },
  currencyUnread: {
    en: "The currency of the shop could not be read, so no tariff can be entered.",
    de: "Die Währung des Shops konnte nicht gelesen werden, deshalb lässt sich kein Tarif eingeben.",
    fr: "La devise de la boutique n’a pas pu être lue ; aucun tarif ne peut être saisi.",
    es: "No se pudo leer la moneda de la tienda, por eso no se puede introducir ninguna tarifa.",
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
  relationsHint: {
    en: "The obligations of a model that starts after another one become ready once everything the other one promises is fulfilled. Without a choice the models do not wait for each other.",
    de: "Die Pflichten eines Modells, das nach einem anderen beginnt, sind erst an der Reihe, wenn alles erfüllt ist, was das andere zusagt. Ohne Auswahl warten die Modelle nicht aufeinander.",
    fr: "Les obligations d’un modèle qui commence après un autre deviennent exécutables une fois que tout ce que l’autre promet est rempli. Sans choix, les modèles ne s’attendent pas.",
    es: "Las obligaciones de un modelo que empieza después de otro quedan listas cuando se ha cumplido todo lo que el otro promete. Sin selección, los modelos no se esperan entre sí.",
  },
  startsAfter: {
    en: "{model} starts after",
    de: "{model} beginnt nach",
    fr: "{model} commence après",
    es: "{model} empieza después de",
  },
  billedPeriod: {
    en: "Billing period",
    de: "Abrechnungszeitraum",
    fr: "Période de facturation",
    es: "Periodo de facturación",
  },
  billedByHand: {
    en: "I close periods myself",
    de: "Ich schließe Zeiträume selbst ab",
    fr: "Je clôture les périodes moi-même",
    es: "Cierro los periodos yo mismo",
  },
  billedDaily: {
    en: "Daily, closed by the shop",
    de: "Täglich, der Shop schließt ab",
    fr: "Chaque jour, clôture par la boutique",
    es: "Diario, lo cierra la tienda",
  },
  billedWeekly: {
    en: "Weekly, closed by the shop",
    de: "Wöchentlich, der Shop schließt ab",
    fr: "Chaque semaine, clôture par la boutique",
    es: "Semanal, lo cierra la tienda",
  },
  billedMonthly: {
    en: "Monthly, closed by the shop",
    de: "Monatlich, der Shop schließt ab",
    fr: "Chaque mois, clôture par la boutique",
    es: "Mensual, lo cierra la tienda",
  },
  billedQuarterly: {
    en: "Quarterly, closed by the shop",
    de: "Vierteljährlich, der Shop schließt ab",
    fr: "Chaque trimestre, clôture par la boutique",
    es: "Trimestral, lo cierra la tienda",
  },
  billedYearly: {
    en: "Yearly, closed by the shop",
    de: "Jährlich, der Shop schließt ab",
    fr: "Chaque année, clôture par la boutique",
    es: "Anual, lo cierra la tienda",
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
    en: "Choose the business models your shop runs, open their records, and combine and publish your own.",
    de: "Wähle die Geschäftsmodelle deines Shops, öffne ihre Einträge und kombiniere und veröffentliche eigene.",
    fr: "Choisissez les modèles économiques de votre boutique, ouvrez leurs entrées, combinez et publiez les vôtres.",
    es: "Elige los modelos de negocio de tu tienda, abre sus registros y combina y publica los tuyos.",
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
  tasksHeading: {
    en: "Generated tasks",
    de: "Erzeugte Aufgaben",
    fr: "Tâches générées",
    es: "Tareas generadas",
  },
  workspaceHeading: {
    en: "What the model promises",
    de: "Was das Modell zusagt",
    fr: "Ce que le modèle promet",
    es: "Lo que promete el modelo",
  },
  workspaceHint: {
    en: "Each promise of the published offer, with the number of records your shop has for it.",
    de: "Jede Zusage des veröffentlichten Angebots mit der Zahl der Einträge deines Shops.",
    fr: "Chaque engagement de l’offre publiée avec le nombre d’entrées de votre boutique.",
    es: "Cada compromiso de la oferta publicada con el número de registros de tu tienda.",
  },
  workspaceEmpty: {
    en: "This model has no published offer yet.",
    de: "Dieses Modell hat noch kein veröffentlichtes Angebot.",
    fr: "Ce modèle n’a pas encore d’offre publiée.",
    es: "Este modelo aún no tiene una oferta publicada.",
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
  statusFailed: {
    en: "Check not passed",
    de: "Prüfung nicht bestanden",
    fr: "Contrôle non réussi",
    es: "Comprobación no superada",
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
  overviewHeading: {
    en: "Records of your shop",
    de: "Einträge deines Shops",
    fr: "Entrées de votre boutique",
    es: "Registros de tu tienda",
  },
  overviewHint: {
    en: "Open a list to see each record and what you can do next with it.",
    de: "Öffne eine Liste, um jeden Eintrag und die nächsten Schritte zu sehen.",
    fr: "Ouvrez une liste pour voir chaque entrée et les étapes suivantes.",
    es: "Abre una lista para ver cada registro y los siguientes pasos.",
  },
  previewModel: {
    en: "Preview",
    de: "Vorschau",
    fr: "Aperçu",
    es: "Vista previa",
  },
  workspaceOpenRecords: {
    en: "Open the list",
    de: "Liste öffnen",
    fr: "Ouvrir la liste",
    es: "Abrir la lista",
  },
  activeFailed: {
    en: "The active business models could not be loaded",
    de: "Die aktiven Geschäftsmodelle konnten nicht geladen werden",
    fr: "Les modèles économiques actifs n’ont pas pu être chargés",
    es: "No se pudieron cargar los modelos de negocio activos",
  },
  modelsHeading: {
    en: "Compiled models",
    de: "Kompilierte Modelle",
    fr: "Modèles compilés",
    es: "Modelos compilados",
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
  overviewFailed: {
    en: "The business overview could not be loaded",
    de: "Die Geschäftsübersicht konnte nicht geladen werden",
    fr: "La vue d’ensemble n’a pas pu être chargée",
    es: "No se pudo cargar el resumen del negocio",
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
    de: "Messperioden",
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
  payoutReleased: {
    en: "Released",
    de: "Freigegeben",
    fr: "Libéré",
    es: "Liberado",
  },
  payoutOpen: { en: "Open", de: "Offen", fr: "En attente", es: "Pendiente" },
  staffHandOver: {
    en: "To hand over",
    de: "Zu übergeben",
    fr: "À remettre",
    es: "Por entregar",
  },
  staffTakeBack: {
    en: "To take back",
    de: "Zurückzunehmen",
    fr: "À reprendre",
    es: "Por recoger",
  },
  staffArrivals: {
    en: "Booked times",
    de: "Gebuchte Zeiten",
    fr: "Créneaux réservés",
    es: "Horas reservadas",
  },
  staffAccess: {
    en: "Who may come in",
    de: "Wer Zutritt hat",
    fr: "Qui peut entrer",
    es: "Quién puede entrar",
  },
  staffServices: {
    en: "Services to perform",
    de: "Zu erbringende Leistungen",
    fr: "Prestations à effectuer",
    es: "Servicios por realizar",
  },
  staffNothing: {
    en: "The published offers leave nothing to hand over, let in or perform.",
    de: "Aus den veröffentlichten Angeboten ergibt sich nichts zu übergeben, einzulassen oder zu leisten.",
    fr: "Les offres publiées ne demandent ni remise, ni accès, ni prestation.",
    es: "Las ofertas publicadas no requieren entregas, accesos ni servicios.",
  },
  views: {
    staff: {
      en: "Staff tasks",
      de: "Aufgaben im Team",
      fr: "Tâches de l’équipe",
      es: "Tareas del equipo",
    },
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
    staff: {
      en: "What is to be handed over, taken back, let in or performed. You see the steps your role may take.",
      de: "Was zu übergeben, zurückzunehmen, einzulassen oder zu leisten ist. Du siehst die Schritte, die deine Rolle erlaubt.",
      fr: "Ce qui est à remettre, à reprendre, à laisser entrer ou à effectuer. Vous voyez les étapes que votre rôle permet.",
      es: "Lo que hay que entregar, recoger, dejar entrar o realizar. Ves los pasos que permite tu rol.",
    },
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
    tentative: { en: "Held", de: "Vorgemerkt", fr: "Bloqué", es: "Retenido" },
    committed: {
      en: "Booked",
      de: "Gebucht",
      fr: "Réservé",
      es: "Reservado",
    },
    consumed: { en: "Used", de: "Genutzt", fr: "Utilisé", es: "Utilizado" },
    released: {
      en: "Released",
      de: "Freigegeben",
      fr: "Libéré",
      es: "Liberado",
    },
    refunded: {
      en: "Refunded",
      de: "Erstattet",
      fr: "Remboursé",
      es: "Reembolsado",
    },
    rated: { en: "Billed", de: "Abgerechnet", fr: "Facturé", es: "Facturado" },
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
      en: "Combined business model (device, installation, usage and access)",
      de: "Kombiniertes Geschäftsmodell (Gerät, Einbau, Verbrauch und Zugang)",
      fr: "Modèle combiné (appareil, installation, consommation et accès)",
      es: "Modelo combinado (equipo, instalación, consumo y acceso)",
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
