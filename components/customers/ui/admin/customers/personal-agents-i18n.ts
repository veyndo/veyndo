/** Personal agents vocabulary for Studio: one four-language catalogue (EN/DE/FR/ES) for the agent registry and the shoppers' links. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";

export const personalAgentWords = {
  title: [
    "Personal agents",
    "Persönliche Agenten",
    "Agents personnels",
    "Agentes personales",
  ],
  loading: [
    "Loading personal agents…",
    "Persönliche Agenten werden geladen…",
    "Chargement des agents personnels…",
    "Cargando agentes personales…",
  ],
  intro: [
    "Shoppers can link a registered personal agent to their account. Each link holds only the permissions the shopper granted, with their own spending limits and approval mode. Your agent payment rules still apply to every purchase.",
    "Kunden können einen registrierten persönlichen Agenten mit ihrem Konto verbinden. Jede Verbindung hat nur die Berechtigungen, die der Kunde erteilt hat, mit eigenen Ausgabengrenzen und Freigabemodus. Deine Regeln für Agenten-Zahlungen gelten weiterhin für jeden Kauf.",
    "Les clients peuvent lier un agent personnel enregistré à leur compte. Chaque lien ne détient que les permissions accordées, avec leurs propres limites et mode de validation. Vos règles de paiement des agents s'appliquent toujours.",
    "Los clientes pueden vincular un agente personal registrado a su cuenta. Cada vínculo solo tiene los permisos concedidos, con sus propios límites y modo de aprobación. Tus reglas de pagos de agentes siguen aplicándose.",
  ],
  linking: [
    "Account linking",
    "Kontoverknüpfung",
    "Liaison de compte",
    "Vinculación de cuentas",
  ],
  linkingHint: [
    "Off by default. While it is off, agents cannot start a link and existing links stop working until you switch it on again.",
    "Standardmäßig aus. Solange sie aus ist, können Agenten keine Verbindung starten und bestehende Verbindungen ruhen, bis du sie wieder einschaltest.",
    "Désactivée par défaut. Tant qu'elle est désactivée, les agents ne peuvent pas créer de lien et les liens existants sont suspendus jusqu'à sa réactivation.",
    "Desactivada por defecto. Mientras esté desactivada, los agentes no pueden iniciar un vínculo y los existentes quedan en pausa hasta que la vuelvas a activar.",
  ],
  linkingSwitch: [
    "Let shoppers link personal agents",
    "Kunden dürfen persönliche Agenten verbinden",
    "Autoriser les clients à lier des agents personnels",
    "Permitir que los clientes vinculen agentes personales",
  ],
  agents: [
    "Registered agents",
    "Registrierte Agenten",
    "Agents enregistrés",
    "Agentes registrados",
  ],
  noAgents: [
    "No personal agent is registered. Register the OAuth client of an agent you want shoppers to link.",
    "Kein persönlicher Agent ist registriert. Registriere den OAuth-Client eines Agenten, den Kunden verbinden sollen.",
    "Aucun agent personnel n'est enregistré. Enregistrez le client OAuth d'un agent que vos clients pourront lier.",
    "No hay agentes personales registrados. Registra el cliente OAuth de un agente que tus clientes puedan vincular.",
  ],
  id: ["Agent ID", "Agenten-ID", "ID de l'agent", "ID del agente"],
  name: ["Name", "Name", "Nom", "Nombre"],
  clientId: [
    "OAuth client ID",
    "OAuth-Client-ID",
    "ID client OAuth",
    "ID de cliente OAuth",
  ],
  redirects: [
    "Redirect URIs (one per line)",
    "Weiterleitungs-URIs (eine pro Zeile)",
    "URI de redirection (une par ligne)",
    "URI de redirección (una por línea)",
  ],
  identity: [
    "Required verified identity",
    "Verlangte verifizierte Identität",
    "Identité vérifiée exigée",
    "Identidad verificada exigida",
  ],
  identityHint: [
    "For example web_bot_auth:agent.example or visa_tap:key-id. Every request of a link must then carry this signature. Leave empty to rely on the token alone.",
    "Zum Beispiel web_bot_auth:agent.example oder visa_tap:key-id. Jede Anfrage einer Verbindung muss dann diese Signatur tragen. Leer lassen, um nur dem Token zu vertrauen.",
    "Par exemple web_bot_auth:agent.example ou visa_tap:key-id. Chaque requête d'un lien doit alors porter cette signature. Laissez vide pour vous fier au seul jeton.",
    "Por ejemplo web_bot_auth:agent.example o visa_tap:key-id. Cada solicitud de un vínculo debe llevar entonces esta firma. Déjalo vacío para confiar solo en el token.",
  ],
  active: ["Active", "Aktiv", "Actif", "Activo"],
  inactive: ["Switched off", "Ausgeschaltet", "Désactivé", "Desactivado"],
  revoked: ["Revoked", "Widerrufen", "Révoqué", "Revocado"],
  edit: [
    "Edit {agent}",
    "{agent} bearbeiten",
    "Modifier {agent}",
    "Editar {agent}",
  ],
  unbound: ["Token only", "Nur Token", "Jeton seul", "Solo token"],
  save: [
    "Save agent",
    "Agent speichern",
    "Enregistrer l'agent",
    "Guardar agente",
  ],
  links: [
    "Shopper links",
    "Kundenverbindungen",
    "Liens des clients",
    "Vínculos de clientes",
  ],
  noLinks: [
    "No shopper has linked an agent yet.",
    "Noch kein Kunde hat einen Agenten verbunden.",
    "Aucun client n'a encore lié d'agent.",
    "Ningún cliente ha vinculado un agente todavía.",
  ],
  customer: ["Customer", "Kunde", "Client", "Cliente"],
  scopes: ["Permissions", "Berechtigungen", "Permissions", "Permisos"],
  scopeCatalog: [
    "search products",
    "Produkte suchen",
    "chercher des produits",
    "buscar productos",
  ],
  scopeCart: [
    "build a cart",
    "Warenkorb anlegen",
    "préparer un panier",
    "crear un carrito",
  ],
  scopePurchase: ["buy", "kaufen", "acheter", "comprar"],
  scopeOrders: [
    "see orders",
    "Bestellungen sehen",
    "voir les commandes",
    "ver pedidos",
  ],
  scopeProfile: [
    "see name and addresses",
    "Name und Adressen sehen",
    "voir le nom et les adresses",
    "ver nombre y direcciones",
  ],
  modeAlways: [
    "Customer approves every purchase",
    "Kunde gibt jeden Kauf frei",
    "Le client valide chaque achat",
    "El cliente aprueba cada compra",
  ],
  modeOverLimit: [
    "Customer approves above the limits",
    "Kunde gibt Käufe über den Grenzen frei",
    "Le client valide au-delà des limites",
    "El cliente aprueba por encima de los límites",
  ],
  modeNever: [
    "Buys within the limits without asking",
    "Kauft innerhalb der Grenzen ohne Rückfrage",
    "Achète dans les limites sans demander",
    "Compra dentro de los límites sin preguntar",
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
  revoke: ["Revoke", "Widerrufen", "Révoquer", "Revocar"],
  saved: ["Saved.", "Gespeichert.", "Enregistré.", "Guardado."],
  failed: [
    "That did not work: {message}",
    "Das hat nicht geklappt: {message}",
    "Cela n'a pas fonctionné : {message}",
    "No ha funcionado: {message}",
  ],
  readOnly: [
    "You can see personal agents. Registering agents and revoking links requires the permission to edit customers.",
    "Du kannst persönliche Agenten sehen. Agenten registrieren und Verbindungen widerrufen erfordert das Recht, Kunden zu bearbeiten.",
    "Vous pouvez voir les agents personnels. Enregistrer des agents et révoquer des liens exige le droit de modifier les clients.",
    "Puedes ver los agentes personales. Registrar agentes y revocar vínculos requiere el permiso de editar clientes.",
  ],
} as const;
export type PersonalAgentWord = keyof typeof personalAgentWords;
export function usePersonalAgentText() {
  const { locale } = useLocale();
  const i = locale.startsWith("de")
    ? 1
    : locale.startsWith("fr")
      ? 2
      : locale.startsWith("es")
        ? 3
        : 0;
  return (key: PersonalAgentWord, values?: Record<string, string | number>) =>
    personalAgentWords[key][i].replace(/\{(\w+)\}/g, (_, k: string) =>
      String(values?.[k] ?? `{${k}}`),
    );
}
