/** Localized UI labels for Controlled Workspace Renderer, Trusted Host Shell, and Glass experiences (EN/DE/ES/FR). */
import { useLocale, type Locale } from "./i18n";

const GLASS_MESSAGES = {
  en: {
    controlledTitle: "Controlled EIS Workspace Renderer",
    controlledSubtitle:
      "Deterministic operator surface generated directly from ActionSpace, Obligation DAG, and Ledger (zero LLM calls).",
    trustedShellTitle: "Trusted Host Shell & Experience Lifecycle",
    trustedShellSubtitle:
      "Auth, tenant boundary, provider secrets, mandate approvals, and atomic CAS release promotion remain isolated from generated Glass.",
    refreshActionSpace: "Refresh ActionSpace",
    agreementFilterLabel: "Agreement ID (optional)",
    agreementFilterPlaceholder: "Enter agreement ID to inspect DAG and Ledger",
    principalLabel: "Acting Principal ID",
    principalPlaceholder: "@self or operator principal",
    availableActionsHeading: "Available EIS Actions",
    blockedActionsHeading: "Blocked / Precondition-Gated Actions",
    executeActionButton: "Execute Verb",
    noActionsText: "No executable actions in this scope.",
    noBlockedActionsText: "No blocked actions.",
    obligationDagHeading: "Obligation DAG Nodes",
    noObligationsText:
      "Select or commit an agreement to inspect bilateral obligation nodes.",
    attestReadyButton: "Attest Ready Obligation",
    ledgerHeading: "Conserved Multi-Asset Ledger",
    conservedLabel: "Conserved Net",
    mandateQueueHeading: "Mandate Approval Queue",
    approveMandateButton: "Approve once",
    mandateHolderLabel: "Requested by",
    mandateApproverLabel: "Approved by",
    mandateUntilLabel: "Valid until",
    mandateWaitingText: "Waits for the approval of another person.",
    mandateApprovedText:
      "Approved. The requester can now run this action once.",
    mandateNeededText:
      "This action needs the approval of another person. It is in the mandate approval queue. Run it again unchanged once it is approved.",
    receiptHeading: "Latest Server OperationReceipt",
    promoteButton: "Promote Artifact (CAS)",
    rollbackButton: "Rollback UI Only",
    buildExperienceButton: "Build Signed Experience Artifact",
    directionSelectLabel: "Visual Direction",
    surfaceSelectLabel: "Shown in",
    surfaceStorefrontLabel: "Shop",
    surfaceAdminLabel: "Studio",
    surfaceEmbedLabel: "Another website",
    modelIdLabel: "Model Lock ID",
    isolatedPreviewHeading:
      "Isolated Origin Experience Frame (No Secrets / No Parent DOM Access)",
    iframeTitle: "Isolated Generative Glass Preview",
    tenantBoundaryBadge: "Tenant Boundary Enforced",
    llmFreeBadge: "LLM-Free Deterministic Runtime",
    schemaArgsLabel: "Action JSON Payload",
    loadingLabel: "Executing server verb...",
    studioProposalHeading: "Pending Glass Studio Proposal",
    studioProposalRegionLabel: "Target region",
    studioProposalProtectedBadge: "Locked regions preserved",
    studioProposalSendButton: "Send to Design Agent",
    studioProposalDismissButton: "Dismiss",
    studioProposalAwaitingHost:
      "Awaiting explicit Design Agent handoff — active bundle unchanged.",
    directionEditorialLabel: "Editorial",
    directionUtilitarianLabel: "Utilitarian",
    directionExpressiveLabel: "Expressive",
    kpiActionsLabel: "Executable actions",
    kpiBlockedLabel: "Blocked gates",
    kpiObligationsLabel: "Obligation nodes",
    kpiLedgerLabel: "Ledger currencies",
    rawJsonLabel: "Advanced JSON payload",
    rawReceiptLabel: "Raw receipt JSON",
    activeBundleLabel: "Active digest",
    candidateBundleLabel: "Candidate digest",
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
    controlledTitle: "Kontrollierter EIS-Workspace-Renderer",
    controlledSubtitle:
      "Deterministische Bedienoberfläche direkt aus ActionSpace, Obligation-DAG und Ledger ohne LLM-Aufruf.",
    trustedShellTitle: "Trusted Host Shell & Experience-Lifecycle",
    trustedShellSubtitle:
      "Auth, Mandantengrenze, Provider-Secrets, Freigaben und atomare CAS-Promotion bleiben vom generierten Code isoliert.",
    refreshActionSpace: "ActionSpace aktualisieren",
    agreementFilterLabel: "Vertrags-ID (optional)",
    agreementFilterPlaceholder: "Agreement-ID für DAG und Ledger eingeben",
    principalLabel: "Handelnder Principal",
    principalPlaceholder: "@self oder Operator-Principal",
    availableActionsHeading: "Verfügbare EIS-Aktionen",
    blockedActionsHeading: "Blockierte Aktionen (Vorbedingungen)",
    executeActionButton: "Verb ausführen",
    noActionsText: "Keine ausführbaren Aktionen in diesem Kontext.",
    noBlockedActionsText: "Keine blockierten Aktionen.",
    obligationDagHeading: "Obligation-DAG-Knoten",
    noObligationsText:
      "Vertrag auswählen oder abschließen, um Verpflichtungs-Knoten zu prüfen.",
    attestReadyButton: "Offene Obligation nachweisen",
    ledgerHeading: "Erhaltender Multi-Asset-Ledger",
    conservedLabel: "Erhaltungs-Saldo",
    mandateQueueHeading: "Mandats-Freigaben",
    approveMandateButton: "Einmal freigeben",
    mandateHolderLabel: "Angefragt von",
    mandateApproverLabel: "Freigegeben von",
    mandateUntilLabel: "Gültig bis",
    mandateWaitingText: "Wartet auf die Freigabe einer anderen Person.",
    mandateApprovedText:
      "Freigegeben. Die Aktion kann jetzt einmal ausgeführt werden.",
    mandateNeededText:
      "Diese Aktion braucht die Freigabe einer anderen Person. Sie steht unter den Mandats-Freigaben. Führe sie nach der Freigabe unverändert noch einmal aus.",
    receiptHeading: "Letzter Server-OperationReceipt",
    promoteButton: "Artefakt per CAS freischalten",
    rollbackButton: "Nur UI zurücksetzen",
    buildExperienceButton: "Signiertes Experience-Artefakt bauen",
    directionSelectLabel: "Visuelle Richtung",
    surfaceSelectLabel: "Angezeigt in",
    surfaceStorefrontLabel: "Shop",
    surfaceAdminLabel: "Studio",
    surfaceEmbedLabel: "Andere Website",
    modelIdLabel: "Model-Lock-ID",
    isolatedPreviewHeading:
      "Isolierter Origin-Container (Keine Secrets / Kein Parent-DOM)",
    iframeTitle: "Isolierte Generative-Glass-Vorschau",
    tenantBoundaryBadge: "Mandantengrenze aktiv",
    llmFreeBadge: "LLM-freie deterministische Laufzeit",
    schemaArgsLabel: "Aktions-Payload (JSON)",
    loadingLabel: "Server-Verb wird ausgeführt...",
    studioProposalHeading: "Offener Glass-Studio-Vorschlag",
    studioProposalRegionLabel: "Zielbereich",
    studioProposalProtectedBadge: "Gesperrte Bereiche geschützt",
    studioProposalSendButton: "An Design-Agent senden",
    studioProposalDismissButton: "Verwerfen",
    studioProposalAwaitingHost:
      "Wartet auf explizite Übergabe an den Design-Agenten — aktives Artefakt unverändert.",
    directionEditorialLabel: "Editorial",
    directionUtilitarianLabel: "Funktional",
    directionExpressiveLabel: "Expressiv",
    kpiActionsLabel: "Ausführbare Aktionen",
    kpiBlockedLabel: "Blockierte Bedingungen",
    kpiObligationsLabel: "Obligation-Knoten",
    kpiLedgerLabel: "Ledger-Währungen",
    rawJsonLabel: "Erweiterte JSON-Daten",
    rawReceiptLabel: "Rohes Quittungs-JSON",
    activeBundleLabel: "Aktiver Digest",
    candidateBundleLabel: "Kandidaten-Digest",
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
      "Für die vorherige Version gibt es keine bestandene Qualitätsprüfung. Sie kann deshalb nicht wieder live gehen. Bauen Sie sie neu.",
  },
  es: {
    controlledTitle: "Renderizador Controlado de EIS",
    controlledSubtitle:
      "Interfaz determinista generada directamente desde ActionSpace, DAG de obligaciones y libro mayor sin LLM.",
    trustedShellTitle: "Shell Anfitrión Confiable y Ciclo de Experiencia",
    trustedShellSubtitle:
      "Autenticación, aislamiento de inquilino, secretos y promoción atómica CAS aislados del código generado.",
    refreshActionSpace: "Actualizar ActionSpace",
    agreementFilterLabel: "ID de Acuerdo (opcional)",
    agreementFilterPlaceholder:
      "Introduce ID de acuerdo para ver DAG y libro mayor",
    principalLabel: "Principal Actuante",
    principalPlaceholder: "@self o operador",
    availableActionsHeading: "Acciones EIS Disponibles",
    blockedActionsHeading: "Acciones Bloqueadas",
    executeActionButton: "Ejecutar Verbo",
    noActionsText: "Sin acciones ejecutables en este ámbito.",
    noBlockedActionsText: "Sin acciones bloqueadas.",
    obligationDagHeading: "Nodos DAG de Obligaciones",
    noObligationsText:
      "Selecciona un acuerdo para inspeccionar sus obligaciones.",
    attestReadyButton: "Atestiguar Obligación Lista",
    ledgerHeading: "Libro Mayor Conservado",
    conservedLabel: "Saldo Neto",
    mandateQueueHeading: "Cola de Aprobación de Mandatos",
    approveMandateButton: "Aprobar una vez",
    mandateHolderLabel: "Solicitado por",
    mandateApproverLabel: "Aprobado por",
    mandateUntilLabel: "Válido hasta",
    mandateWaitingText: "Espera la aprobación de otra persona.",
    mandateApprovedText: "Aprobado. La acción ya puede ejecutarse una vez.",
    mandateNeededText:
      "Esta acción necesita la aprobación de otra persona. Está en la cola de aprobación de mandatos. Ejecútala de nuevo sin cambios cuando esté aprobada.",
    receiptHeading: "Último OperationReceipt del Servidor",
    promoteButton: "Promover Artefacto (CAS)",
    rollbackButton: "Revertir Solo UI",
    buildExperienceButton: "Compilar Artefacto Firmado",
    directionSelectLabel: "Dirección Visual",
    surfaceSelectLabel: "Se muestra en",
    surfaceStorefrontLabel: "Tienda",
    surfaceAdminLabel: "Studio",
    surfaceEmbedLabel: "Otro sitio web",
    modelIdLabel: "Model Lock ID",
    isolatedPreviewHeading:
      "Marco de Origen Aislado (Sin Secretos / Sin Acceso DOM)",
    iframeTitle: "Vista Previa Aislada de Glass",
    tenantBoundaryBadge: "Límite de Inquilino Activo",
    llmFreeBadge: "Ejecución Determinista sin LLM",
    schemaArgsLabel: "Carga útil JSON de acción",
    loadingLabel: "Ejecutando verbo en el servidor...",
    studioProposalHeading: "Propuesta Pendiente de Glass Studio",
    studioProposalRegionLabel: "Región objetivo",
    studioProposalProtectedBadge: "Regiones bloqueadas protegidas",
    studioProposalSendButton: "Enviar al Agente de Diseño",
    studioProposalDismissButton: "Descartar",
    studioProposalAwaitingHost:
      "Esperando entrega explícita al agente de diseño — artefacto activo sin cambios.",
    directionEditorialLabel: "Editorial",
    directionUtilitarianLabel: "Utilitaria",
    directionExpressiveLabel: "Expresiva",
    kpiActionsLabel: "Acciones ejecutables",
    kpiBlockedLabel: "Bloqueos activos",
    kpiObligationsLabel: "Nodos de obligación",
    kpiLedgerLabel: "Divisas del libro mayor",
    rawJsonLabel: "Carga JSON avanzada",
    rawReceiptLabel: "JSON bruto del recibo",
    activeBundleLabel: "Digest activo",
    candidateBundleLabel: "Digest candidato",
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
    controlledTitle: "Moteur de Rendu EIS Contrôlé",
    controlledSubtitle:
      "Interface déterministe générée depuis ActionSpace, DAG d'obligations et grand livre sans appel LLM.",
    trustedShellTitle: "Shell Hôte de Confiance et Cycle d'Expérience",
    trustedShellSubtitle:
      "Authentification, isolation locataire, secrets et promotion atomique CAS isolés du code généré.",
    refreshActionSpace: "Actualiser ActionSpace",
    agreementFilterLabel: "ID d'Accord (optionnel)",
    agreementFilterPlaceholder:
      "Saisir l'ID d'accord pour le DAG et le grand livre",
    principalLabel: "Principal Actif",
    principalPlaceholder: "@self ou opérateur",
    availableActionsHeading: "Actions EIS Disponibles",
    blockedActionsHeading: "Actions Bloquées",
    executeActionButton: "Exécuter le Verbe",
    noActionsText: "Aucune action exécutable dans ce contexte.",
    noBlockedActionsText: "Aucune action bloquée.",
    obligationDagHeading: "Noeuds DAG d'Obligations",
    noObligationsText: "Sélectionnez un accord pour inspecter ses obligations.",
    attestReadyButton: "Attester l'Obligation Prête",
    ledgerHeading: "Grand Livre Conservé",
    conservedLabel: "Solde Net",
    mandateQueueHeading: "File d'Approbation de Mandat",
    approveMandateButton: "Approuver une fois",
    mandateHolderLabel: "Demandé par",
    mandateApproverLabel: "Approuvé par",
    mandateUntilLabel: "Valable jusqu’au",
    mandateWaitingText: "En attente de l’approbation d’une autre personne.",
    mandateApprovedText:
      "Approuvé. L’action peut maintenant être exécutée une fois.",
    mandateNeededText:
      "Cette action nécessite l’approbation d’une autre personne. Elle figure dans la file d’approbation de mandat. Relancez-la sans changement une fois approuvée.",
    receiptHeading: "Dernier OperationReceipt Serveur",
    promoteButton: "Promouvoir l'Artefact (CAS)",
    rollbackButton: "Revenir UI Uniquement",
    buildExperienceButton: "Construire un Artefact Signé",
    directionSelectLabel: "Direction Visuelle",
    surfaceSelectLabel: "Affiché dans",
    surfaceStorefrontLabel: "Boutique",
    surfaceAdminLabel: "Studio",
    surfaceEmbedLabel: "Autre site web",
    modelIdLabel: "Model Lock ID",
    isolatedPreviewHeading:
      "Cadre d'Origine Isolée (Sans Secrets / Sans Accès DOM)",
    iframeTitle: "Aperçu Isolé Generative Glass",
    tenantBoundaryBadge: "Frontière Locataire Active",
    llmFreeBadge: "Exécution Déterministe sans LLM",
    schemaArgsLabel: "Charge utile JSON d'action",
    loadingLabel: "Exécution serveur en cours...",
    studioProposalHeading: "Proposition Glass Studio en Attente",
    studioProposalRegionLabel: "Région cible",
    studioProposalProtectedBadge: "Régions verrouillées préservées",
    studioProposalSendButton: "Envoyer à l'Agent de Design",
    studioProposalDismissButton: "Ignorer",
    studioProposalAwaitingHost:
      "En attente de transfert explicite vers l'agent de design — artefact actif inchangé.",
    directionEditorialLabel: "Éditorial",
    directionUtilitarianLabel: "Utilitaire",
    directionExpressiveLabel: "Expressif",
    kpiActionsLabel: "Actions exécutables",
    kpiBlockedLabel: "Contraintes bloquées",
    kpiObligationsLabel: "Noeuds d'obligation",
    kpiLedgerLabel: "Devises du grand livre",
    rawJsonLabel: "Charge JSON avancée",
    rawReceiptLabel: "JSON brut du reçu",
    activeBundleLabel: "Empreinte active",
    candidateBundleLabel: "Empreinte candidate",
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
