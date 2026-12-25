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
    en: "What is in this offer",
    de: "Was in diesem Angebot steckt",
    fr: "Ce que contient cette offre",
    es: "Qué incluye esta oferta",
  },
  workspaceHint: {
    en: "Everything your customers get with it, and how many entries your shop has for it.",
    de: "Alles, was deine Kunden damit bekommen, und wie viele Einträge es dazu gibt.",
    fr: "Tout ce que vos clients reçoivent avec elle, et le nombre d’entrées correspondantes.",
    es: "Todo lo que reciben tus clientes con ella y cuántos registros hay.",
  },
  workspaceEmpty: {
    en: "There is no published offer here yet.",
    de: "Hier gibt es noch kein veröffentlichtes Angebot.",
    fr: "Il n’y a pas encore d’offre publiée ici.",
    es: "Aquí todavía no hay ninguna oferta publicada.",
  },
  workspaceCharge: {
    en: "Billing",
    de: "Abrechnung",
    fr: "Facturation",
    es: "Facturación",
  },
  workspaceResource: {
    en: "What it is about",
    de: "Worum es geht",
    fr: "De quoi il s’agit",
    es: "De qué se trata",
  },
  workspaceSlotRequired: {
    en: "Needs a booked time",
    de: "Braucht einen Termin",
    fr: "Nécessite un créneau réservé",
    es: "Necesita un horario reservado",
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
  machine: { en: "What", de: "Was", fr: "Quoi", es: "Qué" },
  machines: {
    en: "To lend and to book",
    de: "Zum Verleihen und Buchen",
    fr: "À prêter et à réserver",
    es: "Para prestar y reservar",
  },
  capacityColumn: {
    en: "How many",
    de: "Anzahl",
    fr: "Combien",
    es: "Cuántos",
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
    en: "Usage and bills",
    de: "Verbrauch und Rechnungen",
    fr: "Consommation et factures",
    es: "Consumo y facturas",
  },
  meter: { en: "Belongs to", de: "Gehört zu", fr: "Pour", es: "Corresponde a" },
  period: { en: "Period", de: "Zeitraum", fr: "Période", es: "Periodo" },
  consumption: {
    en: "Usage",
    de: "Verbrauch",
    fr: "Consommation",
    es: "Consumo",
  },
  amount: { en: "Amount", de: "Betrag", fr: "Montant", es: "Importe" },
  accessHeading: {
    en: "Who has access",
    de: "Wer Zugang hat",
    fr: "Qui a accès",
    es: "Quién tiene acceso",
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
  modelColumn: { en: "Offer", de: "Angebot", fr: "Offre", es: "Oferta" },
  openSteps: {
    en: "Open steps",
    de: "Offene Schritte",
    fr: "Étapes ouvertes",
    es: "Pasos abiertos",
  },
  tradersHeading: {
    en: "Partners and payouts",
    de: "Partner und Auszahlungen",
    fr: "Partenaires et versements",
    es: "Socios y pagos",
  },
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
    en: "Work to do",
    de: "Zu erledigen",
    fr: "Travaux à faire",
    es: "Trabajos por hacer",
  },
  staffNothing: {
    en: "Your offers have nothing to hand over, nobody to let in and no work to do.",
    de: "Bei deinen Angeboten gibt es nichts zu übergeben, niemanden einzulassen und nichts zu erledigen.",
    fr: "Vos offres ne prévoient rien à remettre, personne à accueillir et aucun travail à faire.",
    es: "Tus ofertas no tienen nada que entregar, nadie a quien dejar entrar ni trabajo pendiente.",
  },
  views: {
    staff: {
      en: "Staff tasks",
      de: "Aufgaben im Team",
      fr: "Tâches de l’équipe",
      es: "Tareas del equipo",
    },
    reservations: {
      en: "Lent & reserved",
      de: "Verliehen & reserviert",
      fr: "Prêts et réservations",
      es: "Préstamos y reservas",
    },
    metering: {
      en: "Usage & bills",
      de: "Verbrauch & Rechnungen",
      fr: "Consommation et factures",
      es: "Consumo y facturas",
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
      en: "Partners & payouts",
      de: "Partner & Auszahlungen",
      fr: "Partenaires et versements",
      es: "Socios y pagos",
    },
  },
  viewHints: {
    staff: {
      en: "What to hand over, what comes back, who may come in and what work is waiting. You see the steps your role allows.",
      de: "Was du übergibst, was zurückkommt, wer hereindarf und welche Arbeit ansteht. Du siehst die Schritte, die deine Rolle erlaubt.",
      fr: "Ce qu’il faut remettre, ce qui revient, qui peut entrer et quel travail attend. Vous voyez les étapes que votre rôle permet.",
      es: "Qué hay que entregar, qué vuelve, quién puede entrar y qué trabajo espera. Ves los pasos que permite tu rol.",
    },
    reservations: {
      en: "What is reserved and when, what customers have with them and what is due back.",
      de: "Was wann reserviert ist, was gerade bei Kunden ist und was zurückkommen soll.",
      fr: "Ce qui est réservé et quand, ce que les clients ont chez eux et ce qui doit revenir.",
      es: "Qué está reservado y cuándo, qué tienen los clientes y qué tiene que volver.",
    },
    metering: {
      en: "What your customers have used and what you bill them for it.",
      de: "Was deine Kunden verbraucht haben und was du ihnen dafür berechnest.",
      fr: "Ce que vos clients ont consommé et ce que vous leur facturez.",
      es: "Lo que han consumido tus clientes y lo que les facturas.",
    },
    access: {
      en: "Who may use what, until when and how often they already did.",
      de: "Wer was nutzen darf, bis wann und wie oft es schon genutzt wurde.",
      fr: "Qui peut utiliser quoi, jusqu’à quand et combien de fois c’est déjà fait.",
      es: "Quién puede usar qué, hasta cuándo y cuántas veces lo ha hecho.",
    },
    agreements: {
      en: "What you have agreed with customers and what is still to do.",
      de: "Was du mit Kunden vereinbart hast und was davon noch zu tun ist.",
      fr: "Ce que vous avez convenu avec vos clients et ce qu’il reste à faire.",
      es: "Lo que has acordado con tus clientes y lo que falta por hacer.",
    },
    settlements: {
      en: "Who gets which share of an order and what has already been paid out.",
      de: "Wer welchen Anteil an einer Bestellung bekommt und was schon ausgezahlt ist.",
      fr: "Qui reçoit quelle part d’une commande et ce qui a déjà été versé.",
      es: "Quién recibe qué parte de un pedido y qué se ha pagado ya.",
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
    to_recover: {
      en: "Paid out, refund to recover",
      de: "Ausgezahlt, Erstattung zurückzuholen",
      fr: "Versé, remboursement à récupérer",
      es: "Pagado, reembolso por recuperar",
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
  const modelName = (id: string, title?: string) =>
    id in text.profiles
      ? text.profiles[id as ProfileOptionId][lang]
      : title || id;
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
    modelName,
    /** A part of a composition; a part of an offer inside of it is called by both names. */
    partName: (
      id: string,
      titleOf: (model: string) => string | undefined = () => undefined,
    ) =>
      id
        .split(":")
        .map((model) => modelName(model, titleOf(model)))
        .join(" · "),
    channelName: (id: ChannelOptionId) => text.channels[id][lang],
  };
}
