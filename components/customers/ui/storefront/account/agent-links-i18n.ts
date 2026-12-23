/** Personal agents vocabulary: one four-language catalogue (EN/DE/FR/ES) for linking, consent, limits, approvals and revocation. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";

export const agentLinkWords = {
  nav: [
    "Personal agents",
    "Persönliche Agenten",
    "Agents personnels",
    "Agentes personales",
  ],
  intro: [
    "Assistants you linked to your account. Each one can only do what you allowed, within the limits you set.",
    "Assistenten, die du mit deinem Konto verbunden hast. Jeder darf nur, was du erlaubt hast, und nur innerhalb deiner Grenzen.",
    "Les assistants que vous avez liés à votre compte. Chacun ne peut faire que ce que vous avez autorisé, dans vos limites.",
    "Asistentes que vinculaste a tu cuenta. Cada uno solo puede hacer lo que permitiste, dentro de tus límites.",
  ],
  none: [
    "No agent is linked to your account.",
    "Kein Agent ist mit deinem Konto verbunden.",
    "Aucun agent n'est lié à votre compte.",
    "Ningún agente está vinculado a tu cuenta.",
  ],
  consentTitle: [
    "{agent} wants to shop for you",
    "{agent} möchte für dich einkaufen",
    "{agent} souhaite faire vos achats",
    "{agent} quiere comprar por ti",
  ],
  consentIntro: [
    "Choose what this agent may do. You can change the limits, revoke access or delete the agent profile at any time.",
    "Wähle aus, was dieser Agent darf. Du kannst die Grenzen jederzeit ändern, den Zugriff widerrufen oder das Agentenprofil löschen.",
    "Choisissez ce que cet agent peut faire. Vous pouvez modifier les limites, révoquer l'accès ou supprimer le profil à tout moment.",
    "Elige lo que puede hacer este agente. Puedes cambiar los límites, revocar el acceso o eliminar el perfil en cualquier momento.",
  ],
  unbound: [
    "This agent does not prove its identity with a signature. Only link it if you trust the app you started from.",
    "Dieser Agent weist sich nicht per Signatur aus. Verbinde ihn nur, wenn du der App vertraust, aus der du kommst.",
    "Cet agent ne prouve pas son identité par une signature. Ne le liez que si vous faites confiance à l'application d'origine.",
    "Este agente no demuestra su identidad con una firma. Vincúlalo solo si confías en la aplicación de origen.",
  ],
  scopeCatalog: [
    "Search products and see your prices",
    "Produkte suchen und deine Preise sehen",
    "Rechercher des produits et voir vos prix",
    "Buscar productos y ver tus precios",
  ],
  scopeCart: [
    "Build a cart in your account",
    "Einen Warenkorb in deinem Konto anlegen",
    "Préparer un panier dans votre compte",
    "Crear un carrito en tu cuenta",
  ],
  scopePurchase: [
    "Buy with your saved details, within your limits",
    "Mit deinen gespeicherten Daten kaufen, innerhalb deiner Grenzen",
    "Acheter avec vos données enregistrées, dans vos limites",
    "Comprar con tus datos guardados, dentro de tus límites",
  ],
  scopeOrders: [
    "See your order history and reorder",
    "Deine Bestellhistorie sehen und nachbestellen",
    "Voir votre historique de commandes et recommander",
    "Ver tu historial de pedidos y volver a pedir",
  ],
  scopeProfile: [
    "See your name, email and addresses",
    "Deinen Namen, deine E-Mail und Adressen sehen",
    "Voir votre nom, e-mail et adresses",
    "Ver tu nombre, correo y direcciones",
  ],
  approvalMode: [
    "Purchase approval",
    "Kauffreigabe",
    "Validation des achats",
    "Aprobación de compras",
  ],
  modeAlways: [
    "Ask me before every purchase",
    "Vor jedem Kauf fragen",
    "Me demander avant chaque achat",
    "Preguntarme antes de cada compra",
  ],
  modeOverLimit: [
    "Ask me only above my limits",
    "Nur oberhalb meiner Grenzen fragen",
    "Me demander seulement au-delà de mes limites",
    "Preguntarme solo por encima de mis límites",
  ],
  modeNever: [
    "Never ask; refuse purchases above my limits",
    "Nie fragen; Käufe über meinen Grenzen ablehnen",
    "Ne jamais demander ; refuser au-delà de mes limites",
    "No preguntar nunca; rechazar compras por encima de mis límites",
  ],
  orderLimit: [
    "Limit per order ({currency})",
    "Grenze pro Bestellung ({currency})",
    "Limite par commande ({currency})",
    "Límite por pedido ({currency})",
  ],
  periodLimit: [
    "Limit per period ({currency})",
    "Grenze pro Zeitraum ({currency})",
    "Limite par période ({currency})",
    "Límite por período ({currency})",
  ],
  period: ["Period", "Zeitraum", "Période", "Período"],
  day: ["Day", "Tag", "Jour", "Día"],
  week: ["Week", "Woche", "Semaine", "Semana"],
  month: ["Month", "Monat", "Mois", "Mes"],
  noLimit: ["No limit", "Keine Grenze", "Aucune limite", "Sin límite"],
  allow: ["Allow", "Erlauben", "Autoriser", "Permitir"],
  deny: ["Deny", "Ablehnen", "Refuser", "Denegar"],
  requestGone: [
    "This request has expired or was already answered. Start again in the agent's app.",
    "Diese Anfrage ist abgelaufen oder wurde schon beantwortet. Starte erneut in der App des Agenten.",
    "Cette demande a expiré ou a déjà reçu une réponse. Recommencez dans l'application de l'agent.",
    "Esta solicitud ha caducado o ya fue respondida. Vuelve a empezar en la aplicación del agente.",
  ],
  pickOne: [
    "Allow at least one permission.",
    "Erlaube mindestens eine Berechtigung.",
    "Autorisez au moins une permission.",
    "Permite al menos un permiso.",
  ],
  active: ["Active", "Aktiv", "Actif", "Activo"],
  revoked: ["Revoked", "Widerrufen", "Révoqué", "Revocado"],
  lastUsed: [
    "Last used {date}",
    "Zuletzt genutzt am {date}",
    "Dernière utilisation le {date}",
    "Último uso el {date}",
  ],
  line: [
    "{quantity} × {label}",
    "{quantity} × {label}",
    "{quantity} × {label}",
    "{quantity} × {label}",
  ],
  purchases: [
    "Purchases: {count}",
    "Käufe: {count}",
    "Achats : {count}",
    "Compras: {count}",
  ],
  spentDay: [
    "Spent today: {amount}",
    "Heute ausgegeben: {amount}",
    "Dépensé aujourd'hui : {amount}",
    "Gastado hoy: {amount}",
  ],
  spentWeek: [
    "Spent this week: {amount}",
    "Diese Woche ausgegeben: {amount}",
    "Dépensé cette semaine : {amount}",
    "Gastado esta semana: {amount}",
  ],
  spentMonth: [
    "Spent this month: {amount}",
    "Diesen Monat ausgegeben: {amount}",
    "Dépensé ce mois-ci : {amount}",
    "Gastado este mes: {amount}",
  ],
  left: [
    "{amount} left",
    "{amount} noch frei",
    "Reste {amount}",
    "Quedan {amount}",
  ],
  save: ["Save limits", "Grenzen speichern", "Enregistrer", "Guardar límites"],
  revoke: [
    "Revoke access",
    "Zugriff widerrufen",
    "Révoquer l'accès",
    "Revocar acceso",
  ],
  remove: [
    "Delete agent profile",
    "Agentenprofil löschen",
    "Supprimer le profil",
    "Eliminar perfil del agente",
  ],
  removeHint: [
    "Deletes the link and its approval records. Your orders stay in your order history.",
    "Löscht die Verbindung und ihre Freigaben. Deine Bestellungen bleiben in deiner Bestellhistorie.",
    "Supprime le lien et ses validations. Vos commandes restent dans votre historique.",
    "Elimina el vínculo y sus aprobaciones. Tus pedidos permanecen en tu historial.",
  ],
  approvals: [
    "Purchases by your agents",
    "Käufe deiner Agenten",
    "Achats de vos agents",
    "Compras de tus agentes",
  ],
  waiting: [
    "Waiting for you",
    "Wartet auf dich",
    "En attente",
    "Esperando tu respuesta",
  ],
  approved: ["Approved", "Freigegeben", "Validé", "Aprobada"],
  declined: ["Declined", "Abgelehnt", "Refusé", "Rechazada"],
  placed: ["Ordered", "Bestellt", "Commandé", "Pedida"],
  released: [
    "Order ended, amount free again",
    "Bestellung beendet, Betrag wieder frei",
    "Commande terminée, montant de nouveau disponible",
    "Pedido terminado, importe disponible de nuevo",
  ],
  approve: ["Approve", "Freigeben", "Valider", "Aprobar"],
  decline: ["Decline", "Ablehnen", "Refuser", "Rechazar"],
  failed: [
    "That did not work. Please try again.",
    "Das hat nicht geklappt. Bitte versuche es erneut.",
    "Cela n'a pas fonctionné. Veuillez réessayer.",
    "No ha funcionado. Inténtalo de nuevo.",
  ],
} as const;
export type AgentLinkWord = keyof typeof agentLinkWords;
export function useAgentLinkText() {
  const { locale } = useLocale();
  const i = locale.startsWith("de")
    ? 1
    : locale.startsWith("fr")
      ? 2
      : locale.startsWith("es")
        ? 3
        : 0;
  return (key: AgentLinkWord, values?: Record<string, string | number>) =>
    agentLinkWords[key][i].replace(/\{(\w+)\}/g, (_, k: string) =>
      String(values?.[k] ?? `{${k}}`),
    );
}
