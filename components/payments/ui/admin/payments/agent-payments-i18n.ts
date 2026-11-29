/** Agent payments vocabulary: one four-language catalogue (EN/DE/FR/ES) with the Studio locale. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";

export const agentPaymentWords = {
  title: [
    "Agent payments",
    "Agenten-Zahlungen",
    "Paiements d'agents",
    "Pagos de agentes",
  ],
  intro: [
    "Shopping agents can pay with a credential they were given: a Shared Payment Token, a network token or an AP2 payment mandate. Your rules below apply before any provider is called.",
    "Einkaufsagenten können mit einem ihnen übertragenen Zahlungsmittel bezahlen: einem Shared Payment Token, einem Netzwerk-Token oder einem AP2-Zahlungsmandat. Deine Regeln gelten, bevor ein Anbieter aufgerufen wird.",
    "Les agents d'achat peuvent payer avec un moyen qui leur a été confié : un Shared Payment Token, un jeton réseau ou un mandat de paiement AP2. Vos règles s'appliquent avant tout appel au prestataire.",
    "Los agentes de compra pueden pagar con una credencial que se les ha dado: un Shared Payment Token, un token de red o un mandato de pago AP2. Tus reglas se aplican antes de llamar a cualquier proveedor.",
  ],
  methods: [
    "Payment methods that accept agent credentials",
    "Zahlungsarten, die Agenten-Zahlungsmittel annehmen",
    "Moyens de paiement acceptant les identifiants d'agents",
    "Métodos de pago que aceptan credenciales de agentes",
  ],
  noMethods: [
    "No connected payment method accepts agent credentials yet. Connect a provider that declares delegated credentials in Apps.",
    "Noch keine verbundene Zahlungsart nimmt Agenten-Zahlungsmittel an. Verbinde unter Apps einen Anbieter, der delegierte Zahlungsmittel unterstützt.",
    "Aucun moyen de paiement connecté n'accepte encore d'identifiants d'agents. Connectez dans Apps un prestataire qui prend en charge les identifiants délégués.",
    "Ningún método de pago conectado acepta aún credenciales de agentes. Conecta en Apps un proveedor que admita credenciales delegadas.",
  ],
  policies: ["Rules", "Regeln", "Règles", "Reglas"],
  policyFor: ["Applies to", "Gilt für", "S'applique à", "Se aplica a"],
  everyAgent: [
    "Every agent (shop default)",
    "Alle Agenten (Shop-Standard)",
    "Tous les agents (par défaut)",
    "Todos los agentes (predeterminado)",
  ],
  unverifiedAgents: [
    "Agents without a verified identity",
    "Agenten ohne geprüfte Identität",
    "Agents sans identité vérifiée",
    "Agentes sin identidad verificada",
  ],
  allowed: [
    "Accept purchases",
    "Käufe annehmen",
    "Accepter les achats",
    "Aceptar compras",
  ],
  maxOrder: [
    "Maximum per order (minor units)",
    "Höchstbetrag pro Bestellung (kleinste Einheit)",
    "Maximum par commande (unités mineures)",
    "Máximo por pedido (unidades menores)",
  ],
  maxDay: [
    "Maximum per day (minor units)",
    "Höchstbetrag pro Tag (kleinste Einheit)",
    "Maximum par jour (unités mineures)",
    "Máximo por día (unidades menores)",
  ],
  amountHint: [
    "5000 means 50.00 in a currency with two decimals. Empty means no limit.",
    "5000 bedeutet 50,00 in einer Währung mit zwei Nachkommastellen. Leer bedeutet kein Limit.",
    "5000 signifie 50,00 dans une devise à deux décimales. Vide signifie sans limite.",
    "5000 significa 50,00 en una moneda con dos decimales. Vacío significa sin límite.",
  ],
  threshold: [
    "Your approval needed from (minor units)",
    "Deine Freigabe nötig ab (kleinste Einheit)",
    "Votre approbation requise à partir de (unités mineures)",
    "Tu aprobación necesaria desde (unidades menores)",
  ],
  mandateRequired: [
    "Require a signed AP2 mandate for autonomous purchases",
    "Für autonome Käufe ein signiertes AP2-Mandat verlangen",
    "Exiger un mandat AP2 signé pour les achats autonomes",
    "Exigir un mandato AP2 firmado para compras autónomas",
  ],
  blocked: [
    "Blocked category IDs (comma separated)",
    "Gesperrte Kategorie-IDs (durch Komma getrennt)",
    "ID de catégories bloquées (séparées par des virgules)",
    "ID de categorías bloqueadas (separadas por comas)",
  ],
  save: [
    "Save rule",
    "Regel speichern",
    "Enregistrer la règle",
    "Guardar regla",
  ],
  remove: ["Remove", "Entfernen", "Supprimer", "Eliminar"],
  saved: ["Saved.", "Gespeichert.", "Enregistré.", "Guardado."],
  noLimit: ["No limit", "Kein Limit", "Sans limite", "Sin límite"],
  yes: ["Yes", "Ja", "Oui", "Sí"],
  no: ["No", "Nein", "Non", "No"],
  agents: [
    "Recognised agents",
    "Erkannte Agenten",
    "Agents reconnus",
    "Agentes reconocidos",
  ],
  agentsIntro: [
    "A Visa Trusted Agent Protocol signature is verified against the public key registered here. AP2 issuer keys verify checkout and payment mandates.",
    "Eine Signatur nach dem Visa Trusted Agent Protocol wird gegen den hier hinterlegten öffentlichen Schlüssel geprüft. AP2-Ausstellerschlüssel prüfen Checkout- und Zahlungsmandate.",
    "Une signature Visa Trusted Agent Protocol est vérifiée avec la clé publique enregistrée ici. Les clés d'émetteur AP2 vérifient les mandats de commande et de paiement.",
    "Una firma del Visa Trusted Agent Protocol se verifica con la clave pública registrada aquí. Las claves de emisor AP2 verifican los mandatos de compra y de pago.",
  ],
  scheme: ["Scheme", "Verfahren", "Schéma", "Esquema"],
  schemeTap: [
    "Visa Trusted Agent Protocol",
    "Visa Trusted Agent Protocol",
    "Visa Trusted Agent Protocol",
    "Visa Trusted Agent Protocol",
  ],
  schemeBot: ["Web Bot Auth", "Web Bot Auth", "Web Bot Auth", "Web Bot Auth"],
  schemeAp2: [
    "AP2 mandate issuer",
    "AP2-Mandatsaussteller",
    "Émetteur de mandats AP2",
    "Emisor de mandatos AP2",
  ],
  keyId: ["Key ID", "Schlüssel-ID", "ID de clé", "ID de clave"],
  name: ["Name", "Name", "Nom", "Nombre"],
  publicKey: [
    "Public key (JWK)",
    "Öffentlicher Schlüssel (JWK)",
    "Clé publique (JWK)",
    "Clave pública (JWK)",
  ],
  publicKeyHint: [
    "Ed25519, P-256 or RSA public key. Private key fields are refused.",
    "Öffentlicher Ed25519-, P-256- oder RSA-Schlüssel. Felder privater Schlüssel werden abgelehnt.",
    "Clé publique Ed25519, P-256 ou RSA. Les champs de clé privée sont refusés.",
    "Clave pública Ed25519, P-256 o RSA. Los campos de clave privada se rechazan.",
  ],
  invalidKey: [
    "The public key is not valid JSON.",
    "Der öffentliche Schlüssel ist kein gültiges JSON.",
    "La clé publique n'est pas un JSON valide.",
    "La clave pública no es un JSON válido.",
  ],
  active: ["Active", "Aktiv", "Actif", "Activo"],
  addAgent: [
    "Register key",
    "Schlüssel hinterlegen",
    "Enregistrer la clé",
    "Registrar clave",
  ],
  deactivate: ["Deactivate", "Deaktivieren", "Désactiver", "Desactivar"],
  activate: ["Activate", "Aktivieren", "Activer", "Activar"],
  noAgents: [
    "No agent keys registered.",
    "Keine Agentenschlüssel hinterlegt.",
    "Aucune clé d'agent enregistrée.",
    "No hay claves de agentes registradas.",
  ],
  approvals: [
    "Purchases waiting for you",
    "Käufe, die auf dich warten",
    "Achats en attente de votre décision",
    "Compras que esperan tu decisión",
  ],
  noApprovals: [
    "No purchase is waiting for approval.",
    "Kein Kauf wartet auf Freigabe.",
    "Aucun achat n'attend d'approbation.",
    "Ninguna compra espera aprobación.",
  ],
  approve: ["Approve", "Freigeben", "Approuver", "Aprobar"],
  deny: ["Deny", "Ablehnen", "Refuser", "Rechazar"],
  approvalHint: [
    "The agent retries the same cart after your decision; an approval is used once.",
    "Der Agent wiederholt nach deiner Entscheidung denselben Warenkorb; eine Freigabe gilt einmal.",
    "L'agent réessaie le même panier après votre décision ; une approbation ne sert qu'une fois.",
    "El agente reintenta el mismo carrito tras tu decisión; una aprobación se usa una sola vez.",
  ],
  recent: [
    "Recent agent payments",
    "Letzte Agenten-Zahlungen",
    "Paiements d'agents récents",
    "Pagos de agentes recientes",
  ],
  noPayments: [
    "No agent has paid yet.",
    "Noch hat kein Agent bezahlt.",
    "Aucun agent n'a encore payé.",
    "Ningún agente ha pagado todavía.",
  ],
  when: ["When", "Wann", "Quand", "Cuándo"],
  agent: ["Agent", "Agent", "Agent", "Agente"],
  protocol: ["Protocol", "Protokoll", "Protocole", "Protocolo"],
  amount: ["Amount", "Betrag", "Montant", "Importe"],
  credential: ["Credential", "Zahlungsmittel", "Identifiant", "Credencial"],
  state: ["State", "Status", "État", "Estado"],
  payment: ["Payment", "Zahlung", "Paiement", "Pago"],
  verified: ["Verified", "Geprüft", "Vérifié", "Verificado"],
  unverified: ["Unverified", "Ungeprüft", "Non vérifié", "No verificado"],
  evidence: ["Evidence", "Nachweis", "Preuve", "Evidencia"],
  evidenceHint: [
    "Tokens are never stored; the digest, limits and verified mandates are.",
    "Tokens werden nie gespeichert, wohl aber Prüfsumme, Limits und geprüfte Mandate.",
    "Les jetons ne sont jamais conservés ; l'empreinte, les limites et les mandats vérifiés le sont.",
    "Los tokens nunca se guardan; sí la huella, los límites y los mandatos verificados.",
  ],
  stateBound: [
    "Sent to provider",
    "An Anbieter übergeben",
    "Transmis au prestataire",
    "Enviado al proveedor",
  ],
  stateConsumed: ["Charged", "Belastet", "Débité", "Cobrado"],
  stateRefused: ["Refused", "Abgelehnt", "Refusé", "Rechazado"],
  statePlaced: ["Placed", "Aufgegeben", "Passée", "Realizado"],
  statePending: ["Pending", "Offen", "En attente", "Pendiente"],
  stateApproved: ["Approved", "Freigegeben", "Approuvé", "Aprobado"],
  stateDenied: ["Denied", "Abgelehnt", "Refusé", "Rechazado"],
  stateUsed: ["Used", "Verwendet", "Utilisé", "Usado"],
  loading: ["Loading…", "Wird geladen…", "Chargement…", "Cargando…"],
  readOnly: [
    "You can view agent payments. Changing rules needs the right to manage payments.",
    "Du kannst Agenten-Zahlungen ansehen. Zum Ändern der Regeln brauchst du das Recht, Zahlungen zu verwalten.",
    "Vous pouvez consulter les paiements d'agents. Modifier les règles exige le droit de gérer les paiements.",
    "Puedes ver los pagos de agentes. Cambiar las reglas requiere el permiso de gestionar pagos.",
  ],
} as const;
export type AgentPaymentWord = keyof typeof agentPaymentWords;
export function useAgentPaymentText() {
  const { locale } = useLocale();
  const i = locale.startsWith("de")
    ? 1
    : locale.startsWith("fr")
      ? 2
      : locale.startsWith("es")
        ? 3
        : 0;
  return (key: AgentPaymentWord) => agentPaymentWords[key][i];
}
