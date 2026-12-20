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
    approveMandateButton: "Approve Mandate",
    receiptHeading: "Latest Server OperationReceipt",
    promoteButton: "Promote Artifact (CAS)",
    rollbackButton: "Rollback UI Only",
    buildExperienceButton: "Build Signed Experience Artifact",
    directionSelectLabel: "Visual Direction",
    modelIdLabel: "Model Lock ID",
    isolatedPreviewHeading:
      "Isolated Origin Experience Frame (No Secrets / No Parent DOM Access)",
    iframeTitle: "Isolated Generative Glass Preview",
    tenantBoundaryBadge: "Tenant Boundary Enforced",
    llmFreeBadge: "LLM-Free Deterministic Runtime",
    schemaArgsLabel: "Action JSON Payload",
    loadingLabel: "Executing server verb...",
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
    approveMandateButton: "Mandat freigeben",
    receiptHeading: "Letzter Server-OperationReceipt",
    promoteButton: "Artefakt per CAS freischalten",
    rollbackButton: "Nur UI zurücksetzen",
    buildExperienceButton: "Signiertes Experience-Artefakt bauen",
    directionSelectLabel: "Visuelle Richtung",
    modelIdLabel: "Model-Lock-ID",
    isolatedPreviewHeading:
      "Isolierter Origin-Container (Keine Secrets / Kein Parent-DOM)",
    iframeTitle: "Isolierte Generative-Glass-Vorschau",
    tenantBoundaryBadge: "Mandantengrenze aktiv",
    llmFreeBadge: "LLM-freie deterministische Laufzeit",
    schemaArgsLabel: "Aktions-Payload (JSON)",
    loadingLabel: "Server-Verb wird ausgeführt...",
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
    approveMandateButton: "Aprobar Mandato",
    receiptHeading: "Último OperationReceipt del Servidor",
    promoteButton: "Promover Artefacto (CAS)",
    rollbackButton: "Revertir Solo UI",
    buildExperienceButton: "Compilar Artefacto Firmado",
    directionSelectLabel: "Dirección Visual",
    modelIdLabel: "Model Lock ID",
    isolatedPreviewHeading:
      "Marco de Origen Aislado (Sin Secretos / Sin Acceso DOM)",
    iframeTitle: "Vista Previa Aislada de Glass",
    tenantBoundaryBadge: "Límite de Inquilino Activo",
    llmFreeBadge: "Ejecución Determinista sin LLM",
    schemaArgsLabel: "Carga útil JSON de acción",
    loadingLabel: "Ejecutando verbo en el servidor...",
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
    approveMandateButton: "Approuver le Mandat",
    receiptHeading: "Dernier OperationReceipt Serveur",
    promoteButton: "Promouvoir l'Artefact (CAS)",
    rollbackButton: "Revenir UI Uniquement",
    buildExperienceButton: "Construire un Artefact Signé",
    directionSelectLabel: "Direction Visuelle",
    modelIdLabel: "Model Lock ID",
    isolatedPreviewHeading:
      "Cadre d'Origine Isolée (Sans Secrets / Sans Accès DOM)",
    iframeTitle: "Aperçu Isolé Generative Glass",
    tenantBoundaryBadge: "Frontière Locataire Active",
    llmFreeBadge: "Exécution Déterministe sans LLM",
    schemaArgsLabel: "Charge utile JSON d'action",
    loadingLabel: "Exécution serveur en cours...",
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
