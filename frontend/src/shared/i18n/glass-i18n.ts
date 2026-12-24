/** The words of the action workspace and of the generated pages, in the language of a merchant (EN/DE/ES/FR). */
import { useLocale, type Locale } from "./i18n";

const GLASS_MESSAGES = {
  en: {
    controlledTitle: "What can be done now",
    controlledSubtitle:
      "Every action the shop can run for this person or agreement, what is still owed, and the account of the agreement. No AI is involved.",
    trustedShellTitle: "Generated pages",
    trustedShellSubtitle:
      "Build a page from a published business model and put it online once it has passed the quality check. Sign-in, access keys and approvals stay in Studio; the page cannot read them.",
    refreshActionSpace: "Refresh",
    agreementFilterLabel: "Agreement (optional)",
    agreementFilterPlaceholder: "ID of an agreement",
    principalLabel: "Acting as",
    principalPlaceholder: "@self or the ID of a person",
    availableActionsHeading: "Available actions",
    blockedActionsHeading: "Not possible yet",
    executeActionButton: "Run this action",
    noActionsText: "No action can be run here.",
    noBlockedActionsText: "Nothing is blocked.",
    obligationDagHeading: "What the agreement still owes",
    noObligationsText:
      "Nothing is open. Enter an agreement to see what it still owes.",
    attestReadyButton: "Confirm as fulfilled",
    ledgerHeading: "Account of the agreement",
    conservedLabel: "Sum of all entries",
    mandateQueueHeading: "Waiting for approval",
    approveMandateButton: "Approve once",
    mandateHolderLabel: "Requested by",
    mandateApproverLabel: "Approved by",
    mandateUntilLabel: "Valid until",
    mandateWaitingText: "Waits for the approval of another person.",
    mandateApprovedText:
      "Approved. The requester can now run this action once.",
    mandateNeededText:
      "This action needs the approval of another person. It is listed under “Waiting for approval”. Run it again unchanged once it is approved.",
    receiptHeading: "Last result",
    promoteButton: "Put this version online",
    rollbackButton: "Back to the previous version",
    replaceLockedLabel: "Replace what is locked on the page that is online",
    buildExperienceButton: "Build the page",
    directionSelectLabel: "Visual direction",
    surfaceSelectLabel: "Shown in",
    surfaceStorefrontLabel: "Shop",
    surfaceAdminLabel: "Studio",
    surfaceEmbedLabel: "Another website",
    modelIdLabel: "ID of the business model",
    isolatedPreviewHeading: "The page that is online",
    iframeTitle: "Generated page",
    tenantBoundaryBadge: "Shop",
    llmFreeBadge: "Without AI",
    schemaArgsLabel: "Input as JSON",
    loadingLabel: "Working…",
    studioProposalHeading: "Change requested on the page",
    studioProposalRegionLabel: "Area",
    studioProposalProtectedBadge: "Locked areas stay as they are",
    studioProposalSendButton: "Hand over to the design agent",
    studioProposalDismissButton: "Dismiss",
    studioProposalAwaitingHost:
      "Nothing changes until you hand the request to the design agent.",
    directionEditorialLabel: "Editorial",
    directionUtilitarianLabel: "Utilitarian",
    directionExpressiveLabel: "Expressive",
    kpiActionsLabel: "Available actions",
    kpiBlockedLabel: "Not possible yet",
    kpiObligationsLabel: "Still owed",
    kpiLedgerLabel: "Currencies on the account",
    rawJsonLabel: "Advanced input",
    rawReceiptLabel: "Technical details",
    activeBundleLabel: "Version online",
    candidateBundleLabel: "New version",
    qualityWaitingText:
      "The quality check is waiting to start. It builds this version, opens it at three screen sizes and tests it with the keyboard. It can go live once the check has passed.",
    verifierMissingText:
      "This installation has no page verifier, so this version cannot go live. The operator has to set {setting} on the server and on the page verifier.",
    verifierSilentText:
      "The page verifier has not answered since {since}. This version cannot go live until the operator starts the page verifier again. The check then continues on its own.",
    qualityRunningText: "The quality check is running.",
    qualityPassedText:
      "The quality check has passed for exactly this version. It can go live.",
    qualityFailedText:
      "The quality check has failed. This version cannot go live.",
    rollbackBlockedText:
      "The previous version has no passed quality check, so it cannot go live again. Build it once more.",
  },
  de: {
    controlledTitle: "Was jetzt möglich ist",
    controlledSubtitle:
      "Alle Aktionen, die der Shop für diese Person oder Vereinbarung ausführen kann, was noch offen ist und das Konto der Vereinbarung. Dafür wird keine KI verwendet.",
    trustedShellTitle: "Generierte Seiten",
    trustedShellSubtitle:
      "Baue eine Seite aus einem veröffentlichten Geschäftsmodell und stelle sie online, sobald sie die Qualitätsprüfung bestanden hat. Anmeldung, Zugangsschlüssel und Freigaben bleiben in Studio; die Seite kann sie nicht lesen.",
    refreshActionSpace: "Aktualisieren",
    agreementFilterLabel: "Vereinbarung (optional)",
    agreementFilterPlaceholder: "ID einer Vereinbarung",
    principalLabel: "Handelt als",
    principalPlaceholder: "@self oder die ID einer Person",
    availableActionsHeading: "Verfügbare Aktionen",
    blockedActionsHeading: "Noch nicht möglich",
    executeActionButton: "Aktion ausführen",
    noActionsText: "Hier kann keine Aktion ausgeführt werden.",
    noBlockedActionsText: "Nichts ist blockiert.",
    obligationDagHeading: "Was die Vereinbarung noch schuldet",
    noObligationsText:
      "Nichts ist offen. Gib eine Vereinbarung an, um zu sehen, was sie noch schuldet.",
    attestReadyButton: "Als erfüllt bestätigen",
    ledgerHeading: "Konto der Vereinbarung",
    conservedLabel: "Summe aller Buchungen",
    mandateQueueHeading: "Wartet auf Freigabe",
    approveMandateButton: "Einmal freigeben",
    mandateHolderLabel: "Angefragt von",
    mandateApproverLabel: "Freigegeben von",
    mandateUntilLabel: "Gültig bis",
    mandateWaitingText: "Wartet auf die Freigabe einer anderen Person.",
    mandateApprovedText:
      "Freigegeben. Die Aktion kann jetzt einmal ausgeführt werden.",
    mandateNeededText:
      "Diese Aktion braucht die Freigabe einer anderen Person. Sie steht unter „Wartet auf Freigabe“. Führe sie nach der Freigabe unverändert noch einmal aus.",
    receiptHeading: "Letztes Ergebnis",
    promoteButton: "Diese Version online stellen",
    rollbackButton: "Zurück zur vorherigen Version",
    replaceLockedLabel:
      "Ersetzen, was auf der Seite gesperrt ist, die online ist",
    buildExperienceButton: "Seite bauen",
    directionSelectLabel: "Visuelle Richtung",
    surfaceSelectLabel: "Angezeigt in",
    surfaceStorefrontLabel: "Shop",
    surfaceAdminLabel: "Studio",
    surfaceEmbedLabel: "Andere Website",
    modelIdLabel: "ID des Geschäftsmodells",
    isolatedPreviewHeading: "Die Seite, die online ist",
    iframeTitle: "Generierte Seite",
    tenantBoundaryBadge: "Shop",
    llmFreeBadge: "Ohne KI",
    schemaArgsLabel: "Eingabe als JSON",
    loadingLabel: "Wird ausgeführt…",
    studioProposalHeading: "Änderungswunsch von der Seite",
    studioProposalRegionLabel: "Bereich",
    studioProposalProtectedBadge: "Gesperrte Bereiche bleiben unverändert",
    studioProposalSendButton: "An den Design-Agenten übergeben",
    studioProposalDismissButton: "Verwerfen",
    studioProposalAwaitingHost:
      "Nichts ändert sich, bis du den Wunsch an den Design-Agenten übergibst.",
    directionEditorialLabel: "Editorial",
    directionUtilitarianLabel: "Funktional",
    directionExpressiveLabel: "Expressiv",
    kpiActionsLabel: "Verfügbare Aktionen",
    kpiBlockedLabel: "Noch nicht möglich",
    kpiObligationsLabel: "Noch offen",
    kpiLedgerLabel: "Währungen auf dem Konto",
    rawJsonLabel: "Erweiterte Eingabe",
    rawReceiptLabel: "Technische Einzelheiten",
    activeBundleLabel: "Version online",
    candidateBundleLabel: "Neue Version",
    qualityWaitingText:
      "Die Qualitätsprüfung wartet auf den Start. Sie baut diese Version, öffnet sie in drei Bildschirmgrößen und bedient sie mit der Tastatur. Nach bestandener Prüfung kann sie live gehen.",
    verifierMissingText:
      "Diese Installation hat keinen Seitenprüfer. Diese Version kann deshalb nicht live gehen. Der Betreiber muss {setting} auf dem Server und beim Seitenprüfer setzen.",
    verifierSilentText:
      "Der Seitenprüfer antwortet seit {since} nicht. Diese Version kann erst live gehen, wenn der Betreiber den Seitenprüfer wieder startet. Die Prüfung läuft dann von selbst weiter.",
    qualityRunningText: "Die Qualitätsprüfung läuft.",
    qualityPassedText:
      "Genau diese Version hat die Qualitätsprüfung bestanden. Sie kann live gehen.",
    qualityFailedText:
      "Die Qualitätsprüfung ist fehlgeschlagen. Diese Version kann nicht live gehen.",
    rollbackBlockedText:
      "Für die vorherige Version gibt es keine bestandene Qualitätsprüfung. Sie kann deshalb nicht wieder live gehen. Baue sie neu.",
  },
  es: {
    controlledTitle: "Qué se puede hacer ahora",
    controlledSubtitle:
      "Todas las acciones que la tienda puede ejecutar para esta persona o este acuerdo, lo que queda pendiente y la cuenta del acuerdo. No interviene ninguna IA.",
    trustedShellTitle: "Páginas generadas",
    trustedShellSubtitle:
      "Crea una página a partir de un modelo de negocio publicado y ponla en línea cuando supere el control de calidad. El inicio de sesión, las claves de acceso y las aprobaciones se quedan en Studio; la página no puede leerlos.",
    refreshActionSpace: "Actualizar",
    agreementFilterLabel: "Acuerdo (opcional)",
    agreementFilterPlaceholder: "ID de un acuerdo",
    principalLabel: "Actúa como",
    principalPlaceholder: "@self o el ID de una persona",
    availableActionsHeading: "Acciones disponibles",
    blockedActionsHeading: "Todavía no es posible",
    executeActionButton: "Ejecutar la acción",
    noActionsText: "Aquí no se puede ejecutar ninguna acción.",
    noBlockedActionsText: "No hay nada bloqueado.",
    obligationDagHeading: "Lo que el acuerdo aún debe cumplir",
    noObligationsText:
      "No hay nada pendiente. Indica un acuerdo para ver lo que aún debe cumplir.",
    attestReadyButton: "Confirmar como cumplido",
    ledgerHeading: "Cuenta del acuerdo",
    conservedLabel: "Suma de todos los apuntes",
    mandateQueueHeading: "Pendiente de aprobación",
    approveMandateButton: "Aprobar una vez",
    mandateHolderLabel: "Solicitado por",
    mandateApproverLabel: "Aprobado por",
    mandateUntilLabel: "Válido hasta",
    mandateWaitingText: "Espera la aprobación de otra persona.",
    mandateApprovedText: "Aprobado. La acción ya puede ejecutarse una vez.",
    mandateNeededText:
      "Esta acción necesita la aprobación de otra persona. Está en «Pendiente de aprobación». Ejecútala de nuevo sin cambios cuando esté aprobada.",
    receiptHeading: "Último resultado",
    promoteButton: "Poner esta versión en línea",
    rollbackButton: "Volver a la versión anterior",
    replaceLockedLabel: "Sustituir lo que está bloqueado en la página en línea",
    buildExperienceButton: "Crear la página",
    directionSelectLabel: "Dirección visual",
    surfaceSelectLabel: "Se muestra en",
    surfaceStorefrontLabel: "Tienda",
    surfaceAdminLabel: "Studio",
    surfaceEmbedLabel: "Otro sitio web",
    modelIdLabel: "ID del modelo de negocio",
    isolatedPreviewHeading: "La página que está en línea",
    iframeTitle: "Página generada",
    tenantBoundaryBadge: "Tienda",
    llmFreeBadge: "Sin IA",
    schemaArgsLabel: "Datos como JSON",
    loadingLabel: "En curso…",
    studioProposalHeading: "Cambio solicitado en la página",
    studioProposalRegionLabel: "Área",
    studioProposalProtectedBadge: "Las áreas bloqueadas no cambian",
    studioProposalSendButton: "Pasar al agente de diseño",
    studioProposalDismissButton: "Descartar",
    studioProposalAwaitingHost:
      "Nada cambia hasta que pases la solicitud al agente de diseño.",
    directionEditorialLabel: "Editorial",
    directionUtilitarianLabel: "Utilitaria",
    directionExpressiveLabel: "Expresiva",
    kpiActionsLabel: "Acciones disponibles",
    kpiBlockedLabel: "Todavía no es posible",
    kpiObligationsLabel: "Pendiente",
    kpiLedgerLabel: "Monedas en la cuenta",
    rawJsonLabel: "Datos avanzados",
    rawReceiptLabel: "Detalles técnicos",
    activeBundleLabel: "Versión en línea",
    candidateBundleLabel: "Nueva versión",
    qualityWaitingText:
      "El control de calidad está a la espera. Compila esta versión, la abre en tres tamaños de pantalla y la prueba con el teclado. Podrá publicarse cuando lo supere.",
    verifierMissingText:
      "Esta instalación no tiene verificador de páginas, por eso esta versión no se puede publicar. El operador debe definir {setting} en el servidor y en el verificador de páginas.",
    verifierSilentText:
      "El verificador de páginas no responde desde {since}. Esta versión no se puede publicar hasta que el operador vuelva a iniciarlo. El control continúa entonces por sí solo.",
    qualityRunningText: "El control de calidad está en curso.",
    qualityPassedText:
      "Esta versión exacta ha superado el control de calidad. Se puede publicar.",
    qualityFailedText:
      "El control de calidad ha fallado. Esta versión no se puede publicar.",
    rollbackBlockedText:
      "La versión anterior no tiene un control de calidad superado y no se puede volver a publicar. Compílala de nuevo.",
  },
  fr: {
    controlledTitle: "Ce qui est possible maintenant",
    controlledSubtitle:
      "Toutes les actions que la boutique peut exécuter pour cette personne ou cet accord, ce qui reste dû et le compte de l’accord. Aucune IA n’intervient.",
    trustedShellTitle: "Pages générées",
    trustedShellSubtitle:
      "Créez une page à partir d’un modèle commercial publié et mettez-la en ligne une fois le contrôle qualité réussi. La connexion, les clés d’accès et les approbations restent dans Studio ; la page ne peut pas les lire.",
    refreshActionSpace: "Actualiser",
    agreementFilterLabel: "Accord (facultatif)",
    agreementFilterPlaceholder: "ID d’un accord",
    principalLabel: "Agit en tant que",
    principalPlaceholder: "@self ou l’ID d’une personne",
    availableActionsHeading: "Actions disponibles",
    blockedActionsHeading: "Pas encore possible",
    executeActionButton: "Exécuter l’action",
    noActionsText: "Aucune action ne peut être exécutée ici.",
    noBlockedActionsText: "Rien n’est bloqué.",
    obligationDagHeading: "Ce que l’accord doit encore",
    noObligationsText:
      "Rien n’est en attente. Indiquez un accord pour voir ce qu’il doit encore.",
    attestReadyButton: "Confirmer comme rempli",
    ledgerHeading: "Compte de l’accord",
    conservedLabel: "Somme de toutes les écritures",
    mandateQueueHeading: "En attente d’approbation",
    approveMandateButton: "Approuver une fois",
    mandateHolderLabel: "Demandé par",
    mandateApproverLabel: "Approuvé par",
    mandateUntilLabel: "Valable jusqu’au",
    mandateWaitingText: "En attente de l’approbation d’une autre personne.",
    mandateApprovedText:
      "Approuvé. L’action peut maintenant être exécutée une fois.",
    mandateNeededText:
      "Cette action nécessite l’approbation d’une autre personne. Elle figure sous « En attente d’approbation ». Relancez-la sans changement une fois approuvée.",
    receiptHeading: "Dernier résultat",
    promoteButton: "Mettre cette version en ligne",
    rollbackButton: "Revenir à la version précédente",
    replaceLockedLabel: "Remplacer ce qui est verrouillé sur la page en ligne",
    buildExperienceButton: "Créer la page",
    directionSelectLabel: "Direction visuelle",
    surfaceSelectLabel: "Affiché dans",
    surfaceStorefrontLabel: "Boutique",
    surfaceAdminLabel: "Studio",
    surfaceEmbedLabel: "Autre site web",
    modelIdLabel: "ID du modèle commercial",
    isolatedPreviewHeading: "La page en ligne",
    iframeTitle: "Page générée",
    tenantBoundaryBadge: "Boutique",
    llmFreeBadge: "Sans IA",
    schemaArgsLabel: "Données au format JSON",
    loadingLabel: "En cours…",
    studioProposalHeading: "Modification demandée sur la page",
    studioProposalRegionLabel: "Zone",
    studioProposalProtectedBadge: "Les zones verrouillées restent inchangées",
    studioProposalSendButton: "Transmettre à l’agent de design",
    studioProposalDismissButton: "Ignorer",
    studioProposalAwaitingHost:
      "Rien ne change tant que vous ne transmettez pas la demande à l’agent de design.",
    directionEditorialLabel: "Éditorial",
    directionUtilitarianLabel: "Utilitaire",
    directionExpressiveLabel: "Expressif",
    kpiActionsLabel: "Actions disponibles",
    kpiBlockedLabel: "Pas encore possible",
    kpiObligationsLabel: "Reste dû",
    kpiLedgerLabel: "Devises sur le compte",
    rawJsonLabel: "Saisie avancée",
    rawReceiptLabel: "Détails techniques",
    activeBundleLabel: "Version en ligne",
    candidateBundleLabel: "Nouvelle version",
    qualityWaitingText:
      "Le contrôle qualité attend de démarrer. Il construit cette version, l’ouvre dans trois tailles d’écran et la teste au clavier. Elle pourra être publiée une fois le contrôle réussi.",
    verifierMissingText:
      "Cette installation n’a pas de vérificateur de pages. Cette version ne peut donc pas être publiée. L’opérateur doit définir {setting} sur le serveur et sur le vérificateur de pages.",
    verifierSilentText:
      "Le vérificateur de pages ne répond plus depuis {since}. Cette version ne pourra être publiée que lorsque l’opérateur l’aura redémarré. Le contrôle reprendra alors de lui-même.",
    qualityRunningText: "Le contrôle qualité est en cours.",
    qualityPassedText:
      "Cette version précise a réussi le contrôle qualité. Elle peut être publiée.",
    qualityFailedText:
      "Le contrôle qualité a échoué. Cette version ne peut pas être publiée.",
    rollbackBlockedText:
      "La version précédente n’a pas de contrôle qualité réussi et ne peut pas être remise en ligne. Reconstruisez-la.",
  },
} as const;

export type GlassLocale = keyof typeof GLASS_MESSAGES;
export type GlassTextKey = keyof (typeof GLASS_MESSAGES)["en"];

/** Where a generated page is shown; the words of the selection. */
export const SURFACE_WORDS = {
  storefront: "surfaceStorefrontLabel",
  admin: "surfaceAdminLabel",
  embed: "surfaceEmbedLabel",
} as const satisfies Record<string, GlassTextKey>;
export type Surface = keyof typeof SURFACE_WORDS;
export const isSurface = (name: string): name is Surface =>
  Object.hasOwn(SURFACE_WORDS, name);

function resolveGlassLocale(
  locale: Locale | GlassLocale | string,
): GlassLocale {
  if (locale.startsWith("de")) return "de";
  if (locale.startsWith("es")) return "es";
  if (locale.startsWith("fr")) return "fr";
  return "en";
}

export function glassText(locale: Locale | GlassLocale | string) {
  const table = GLASS_MESSAGES[resolveGlassLocale(locale)];
  return (key: GlassTextKey): string => table[key];
}

export function useGlassText() {
  const { locale } = useLocale();
  return glassText(locale);
}
