/** Fraud and risk vocabulary of the Studio payments area: one four-language catalogue (EN/DE/FR/ES) with the Studio locale. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";

export const riskWords = {
  risk: ["Risk", "Risiko", "Risque", "Riesgo"],
  intro: [
    "Every payment is assessed before Core captures it: risk providers, the payment provider's own signals and your rules. Orders under review keep their money uncaptured and their shipments on hold until you decide.",
    "Jede Zahlung wird bewertet, bevor Core sie einzieht: Risikoanbieter, die Signale des Zahlungsanbieters und deine Regeln. Bestellungen in Prüfung bleiben uneingezogen und ihr Versand angehalten, bis du entscheidest.",
    "Chaque paiement est évalué avant sa capture : prestataires de risque, signaux du prestataire de paiement et vos règles. Les commandes en contrôle restent non capturées et leur expédition bloquée jusqu’à votre décision.",
    "Cada pago se evalúa antes de capturarlo: proveedores de riesgo, las señales del proveedor de pago y tus reglas. Los pedidos en revisión no se cobran y su envío queda retenido hasta que decidas.",
  ],
  queue: ["Review queue", "Prüfliste", "File de contrôle", "Cola de revisión"],
  all: [
    "All assessments",
    "Alle Bewertungen",
    "Toutes les évaluations",
    "Todas las evaluaciones",
  ],
  openOnly: [
    "Waiting for you",
    "Wartet auf dich",
    "En attente de vous",
    "Esperando tu decisión",
  ],
  noAssessments: [
    "No risk assessments yet.",
    "Noch keine Risikobewertungen.",
    "Aucune évaluation de risque pour l’instant.",
    "Todavía no hay evaluaciones de riesgo.",
  ],
  order: ["Order", "Bestellung", "Commande", "Pedido"],
  score: ["Score", "Wert", "Score", "Puntuación"],
  decision: ["Decision", "Entscheidung", "Décision", "Decisión"],
  action: [
    "Payment action",
    "Zahlungsaktion",
    "Action de paiement",
    "Acción de pago",
  ],
  amount: ["Amount", "Betrag", "Montant", "Importe"],
  created: ["Created", "Erstellt", "Créé", "Creado"],
  open: ["Open", "Öffnen", "Ouvrir", "Abrir"],
  back: ["Back", "Zurück", "Retour", "Volver"],
  refresh: ["Refresh", "Aktualisieren", "Actualiser", "Actualizar"],
  loading: ["Loading…", "Wird geladen…", "Chargement…", "Cargando…"],
  reasons: ["Reasons", "Gründe", "Raisons", "Motivos"],
  sources: ["Sources", "Quellen", "Sources", "Fuentes"],
  failed: ["failed", "fehlgeschlagen", "échec", "falló"],
  signals: ["Signals", "Signale", "Signaux", "Señales"],
  agent: ["Agent", "Agent", "Agent", "Agente"],
  verifiedAgent: [
    "verified agent",
    "geprüfter Agent",
    "agent vérifié",
    "agente verificado",
  ],
  unverifiedAgent: [
    "unverified agent",
    "ungeprüfter Agent",
    "agent non vérifié",
    "agente no verificado",
  ],
  noAgent: ["no agent", "kein Agent", "aucun agent", "sin agente"],
  mandate: ["mandate", "Mandat", "mandat", "mandato"],
  noMandate: ["no mandate", "kein Mandat", "aucun mandat", "sin mandato"],
  velocity: ["Velocity", "Häufigkeit", "Vélocité", "Velocidad"],
  velocityValues: [
    "agent {agent} · card {instrument} · customer {customer} · chargebacks {chargebacks}",
    "Agent {agent} · Karte {instrument} · Kunde {customer} · Rückbuchungen {chargebacks}",
    "agent {agent} · carte {instrument} · client {customer} · rétrofacturations {chargebacks}",
    "agente {agent} · tarjeta {instrument} · cliente {customer} · contracargos {chargebacks}",
  ],
  guarantee: ["Guarantee", "Garantie", "Garantie", "Garantía"],
  noGuarantee: [
    "No guarantee",
    "Keine Garantie",
    "Aucune garantie",
    "Sin garantía",
  ],
  outcome: [
    "Dispute outcome",
    "Ergebnis der Streitigkeit",
    "Issue du litige",
    "Resultado de la disputa",
  ],
  claim: [
    "Guarantee claim",
    "Garantieanspruch",
    "Demande de garantie",
    "Reclamación de garantía",
  ],
  hold: [
    "Fulfillment on hold",
    "Versand angehalten",
    "Expédition bloquée",
    "Envío retenido",
  ],
  released: [
    "Fulfillment released",
    "Versand freigegeben",
    "Expédition libérée",
    "Envío liberado",
  ],
  approve: ["Approve", "Freigeben", "Approuver", "Aprobar"],
  decline: ["Decline", "Ablehnen", "Refuser", "Rechazar"],
  declineConfirm: [
    "Decline this order? Core cancels, voids or refunds the payment through the provider. This cannot be undone.",
    "Diese Bestellung ablehnen? Core storniert, gibt frei oder erstattet die Zahlung über den Anbieter. Das lässt sich nicht rückgängig machen.",
    "Refuser cette commande ? Core annule ou rembourse le paiement via le prestataire. Action irréversible.",
    "¿Rechazar este pedido? Core cancela, anula o reembolsa el pago a través del proveedor. No se puede deshacer.",
  ],
  approveConfirm: [
    "Approve this order? Core captures the held payment and releases fulfillment.",
    "Diese Bestellung freigeben? Core zieht die angehaltene Zahlung ein und gibt den Versand frei.",
    "Approuver cette commande ? Core capture le paiement retenu et libère l’expédition.",
    "¿Aprobar este pedido? Core captura el pago retenido y libera el envío.",
  ],
  confirm: ["Confirm", "Bestätigen", "Confirmer", "Confirmar"],
  dismiss: ["Cancel", "Abbrechen", "Annuler", "Cancelar"],
  decided: [
    "Decision saved.",
    "Entscheidung gespeichert.",
    "Décision enregistrée.",
    "Decisión guardada.",
  ],
  policy: [
    "Risk policy",
    "Risikorichtlinie",
    "Politique de risque",
    "Política de riesgo",
  ],
  enabled: [
    "Assess payments",
    "Zahlungen bewerten",
    "Évaluer les paiements",
    "Evaluar pagos",
  ],
  providers: [
    "Risk provider apps (IDs, comma separated)",
    "Risikoanbieter-Apps (IDs, durch Komma getrennt)",
    "Apps de risque (identifiants séparés par des virgules)",
    "Apps de riesgo (ID separados por comas)",
  ],
  paymentSignals: [
    "Use the payment provider's risk signals",
    "Risikosignale des Zahlungsanbieters nutzen",
    "Utiliser les signaux de risque du prestataire de paiement",
    "Usar las señales de riesgo del proveedor de pago",
  ],
  reviewAt: [
    "Review from score",
    "Prüfen ab Wert",
    "Contrôler à partir de",
    "Revisar desde",
  ],
  declineAt: [
    "Decline from score",
    "Ablehnen ab Wert",
    "Refuser à partir de",
    "Rechazar desde",
  ],
  failure: [
    "When a provider fails",
    "Wenn ein Anbieter ausfällt",
    "Si un prestataire échoue",
    "Si un proveedor falla",
  ],
  velocityHours: [
    "Velocity window (hours)",
    "Zeitfenster Häufigkeit (Stunden)",
    "Fenêtre de vélocité (heures)",
    "Ventana de velocidad (horas)",
  ],
  rules: ["Rules", "Regeln", "Règles", "Reglas"],
  rulesHint: [
    "A rule matches when all its conditions hold. The strictest result of providers, scores and rules decides.",
    "Eine Regel greift, wenn alle Bedingungen zutreffen. Das strengste Ergebnis aus Anbietern, Werten und Regeln entscheidet.",
    "Une règle s’applique quand toutes ses conditions sont remplies. Le résultat le plus strict l’emporte.",
    "Una regla se aplica cuando se cumplen todas sus condiciones. Decide el resultado más estricto.",
  ],
  reason: ["Reason code", "Grundcode", "Code de raison", "Código de motivo"],
  addRule: [
    "Add rule",
    "Regel hinzufügen",
    "Ajouter une règle",
    "Añadir regla",
  ],
  removeRule: [
    "Remove rule",
    "Regel entfernen",
    "Supprimer la règle",
    "Eliminar regla",
  ],
  addCondition: [
    "Add condition",
    "Bedingung hinzufügen",
    "Ajouter une condition",
    "Añadir condición",
  ],
  removeCondition: [
    "Remove condition",
    "Bedingung entfernen",
    "Supprimer la condition",
    "Eliminar condición",
  ],
  condition: ["Condition", "Bedingung", "Condition", "Condición"],
  operator: ["Operator", "Operator", "Opérateur", "Operador"],
  value: ["Value", "Wert", "Valeur", "Valor"],
  advanced: [
    "This rule uses a nested Rule Builder condition; edit it through the API.",
    "Diese Regel nutzt eine verschachtelte Rule-Builder-Bedingung; bearbeite sie über die API.",
    "Cette règle utilise une condition imbriquée ; modifiez-la via l’API.",
    "Esta regla usa una condición anidada; edítala mediante la API.",
  ],
  save: [
    "Save policy",
    "Richtlinie speichern",
    "Enregistrer la politique",
    "Guardar política",
  ],
  saved: [
    "Policy saved.",
    "Richtlinie gespeichert.",
    "Politique enregistrée.",
    "Política guardada.",
  ],
  approveDecision: ["Approve", "Freigeben", "Approuver", "Aprobar"],
  reviewDecision: ["Review", "Prüfen", "Contrôler", "Revisar"],
  declineDecision: ["Decline", "Ablehnen", "Refuser", "Rechazar"],
  pendingDecision: ["Pending", "Ausstehend", "En attente", "Pendiente"],
  amountOver: [
    "Order amount",
    "Bestellbetrag",
    "Montant de la commande",
    "Importe del pedido",
  ],
  risk_agent_present: [
    "Agent purchase",
    "Agentenkauf",
    "Achat par agent",
    "Compra de agente",
  ],
  risk_agent_verified: [
    "Agent verified",
    "Agent geprüft",
    "Agent vérifié",
    "Agente verificado",
  ],
  risk_mandate_present: [
    "Signed mandate",
    "Signiertes Mandat",
    "Mandat signé",
    "Mandato firmado",
  ],
  risk_credential_present: [
    "Agent pays with a credential",
    "Agent zahlt mit Zahlungsmittel",
    "L’agent paie avec un identifiant",
    "El agente paga con credencial",
  ],
  risk_agent_linked: [
    "Agent linked to the customer",
    "Agent mit Kunde verknüpft",
    "Agent lié au client",
    "Agente vinculado al cliente",
  ],
  risk_device_present: [
    "Device reference present",
    "Gerätereferenz vorhanden",
    "Référence d’appareil présente",
    "Referencia de dispositivo presente",
  ],
  risk_address_mismatch: [
    "Billing and shipping country differ",
    "Rechnungs- und Lieferland verschieden",
    "Pays de facturation et de livraison différents",
    "País de facturación y envío distintos",
  ],
  risk_score: [
    "Highest provider score",
    "Höchster Anbieterwert",
    "Score maximal des prestataires",
    "Puntuación máxima de proveedores",
  ],
  risk_account_age_days: [
    "Customer account age (days)",
    "Alter des Kundenkontos (Tage)",
    "Ancienneté du compte (jours)",
    "Antigüedad de la cuenta (días)",
  ],
  risk_velocity_agent: [
    "Recent orders by this agent",
    "Letzte Bestellungen dieses Agenten",
    "Commandes récentes de cet agent",
    "Pedidos recientes de este agente",
  ],
  risk_velocity_instrument: [
    "Recent orders with this card",
    "Letzte Bestellungen mit dieser Karte",
    "Commandes récentes avec cette carte",
    "Pedidos recientes con esta tarjeta",
  ],
  risk_velocity_customer: [
    "Recent orders by this customer",
    "Letzte Bestellungen dieses Kunden",
    "Commandes récentes de ce client",
    "Pedidos recientes de este cliente",
  ],
  risk_prior_chargebacks: [
    "Earlier chargebacks",
    "Frühere Rückbuchungen",
    "Rétrofacturations antérieures",
    "Contracargos anteriores",
  ],
  risk_provider_decision: [
    "Provider decision",
    "Anbieterentscheidung",
    "Décision du prestataire",
    "Decisión del proveedor",
  ],
  yes: ["yes", "ja", "oui", "sí"],
  no: ["no", "nein", "non", "no"],
  none: ["—", "—", "—", "—"],
} as const;

export type RiskWord = keyof typeof riskWords;

/** The text of one key in the Studio language, with `{parameter}` values filled in. */
export function useRiskText() {
  const { locale } = useLocale();
  const n = locale.startsWith("de")
    ? 1
    : locale.startsWith("fr")
      ? 2
      : locale.startsWith("es")
        ? 3
        : 0;
  return (key: RiskWord, values: Record<string, string | number> = {}) =>
    riskWords[key][n].replace(/\{(\w+)\}/g, (_, name: string) =>
      String(values[name] ?? ""),
    );
}

/** The label of a signal or decision code, or the code itself when the vocabulary has none. */
export function riskWordOr(t: ReturnType<typeof useRiskText>, code: string) {
  return code in riskWords ? t(code as RiskWord) : code;
}
