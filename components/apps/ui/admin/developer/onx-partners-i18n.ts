/** Four-language vocabulary of onX partner connections: connecting, capabilities, events, the key and the event log. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
const words = {
  title: ["onX partners", "onX-Partner", "Partenaires onX", "Socios onX"],
  intro: [
    "Connect an OMS, a fulfilment provider, a back office or another selling channel through the onX Order Network eXchange (MCP endpoint /onx/mcp). Each partner gets its own key with only the rights of its capabilities.",
    "Verbinden Sie ein OMS, einen Fulfillment-Dienstleister, ein Backoffice oder einen anderen Verkaufskanal über onX, den Order Network eXchange (MCP-Endpunkt /onx/mcp). Jeder Partner erhält einen eigenen Schlüssel mit genau den Rechten seiner Fähigkeiten.",
    "Connectez un OMS, un prestataire logistique, un back-office ou un autre canal de vente via onX, l’Order Network eXchange (point MCP /onx/mcp). Chaque partenaire reçoit sa propre clé, limitée aux droits de ses capacités.",
    "Conecte un OMS, un proveedor logístico, un back office u otro canal de venta mediante onX, el Order Network eXchange (punto MCP /onx/mcp). Cada socio recibe su propia clave con solo los derechos de sus capacidades.",
  ],
  manageHint: [
    "Connecting partners requires team.manage; the key never exceeds your own rights.",
    "Partner verbinden erfordert team.manage; der Schlüssel hat nie mehr Rechte als Sie selbst.",
    "Connecter des partenaires exige team.manage ; la clé n’a jamais plus de droits que vous.",
    "Conectar socios requiere team.manage; la clave nunca supera sus propios derechos.",
  ],
  name: [
    "Partner name",
    "Partnername",
    "Nom du partenaire",
    "Nombre del socio",
  ],
  capabilities: ["Capabilities", "Fähigkeiten", "Capacités", "Capacidades"],
  read: [
    "Read orders, shipments, returns, stock and events",
    "Bestellungen, Sendungen, Retouren, Bestand und Ereignisse lesen",
    "Lire commandes, expéditions, retours, stock et événements",
    "Leer pedidos, envíos, devoluciones, stock y eventos",
  ],
  fulfill: [
    "Report shipments, cancellations and returns",
    "Versand, Stornos und Retouren melden",
    "Déclarer expéditions, annulations et retours",
    "Informar envíos, cancelaciones y devoluciones",
  ],
  capture: [
    "Capture paid orders from its selling channel",
    "Bezahlte Bestellungen aus seinem Verkaufskanal übernehmen",
    "Intégrer les commandes payées de son canal de vente",
    "Registrar pedidos pagados de su canal de venta",
  ],
  channel: [
    "Marketplace sales channel for captured orders",
    "Marktplatz-Verkaufskanal für übernommene Bestellungen",
    "Canal marketplace des commandes intégrées",
    "Canal marketplace para pedidos registrados",
  ],
  noChannel: [
    "Create an active marketplace sales channel first.",
    "Legen Sie zuerst einen aktiven Marktplatz-Verkaufskanal an.",
    "Créez d’abord un canal marketplace actif.",
    "Cree primero un canal marketplace activo.",
  ],
  language: [
    "Order language",
    "Bestellsprache",
    "Langue des commandes",
    "Idioma de los pedidos",
  ],
  events: [
    "Subscribed order events",
    "Abonnierte Bestellereignisse",
    "Événements de commande suivis",
    "Eventos de pedido suscritos",
  ],
  eventsHint: [
    "onX 1.0.0 defines no events; the partner fetches these with x-veyndo-get-events and confirms them with x-veyndo-ack-events.",
    "onX 1.0.0 definiert keine Ereignisse; der Partner holt sie mit x-veyndo-get-events ab und bestätigt sie mit x-veyndo-ack-events.",
    "onX 1.0.0 ne définit aucun événement ; le partenaire les récupère avec x-veyndo-get-events et les confirme avec x-veyndo-ack-events.",
    "onX 1.0.0 no define eventos; el socio los obtiene con x-veyndo-get-events y los confirma con x-veyndo-ack-events.",
  ],
  days: [
    "Key validity in days (1–90)",
    "Gültigkeit des Schlüssels in Tagen (1–90)",
    "Validité de la clé en jours (1–90)",
    "Validez de la clave en días (1–90)",
  ],
  connect: [
    "Connect partner",
    "Partner verbinden",
    "Connecter le partenaire",
    "Conectar socio",
  ],
  keyOnce: [
    "Give this key to the partner now. It is shown only once.",
    "Geben Sie diesen Schlüssel jetzt an den Partner weiter. Er wird nur einmal angezeigt.",
    "Transmettez cette clé au partenaire maintenant. Elle n’est affichée qu’une fois.",
    "Entregue esta clave al socio ahora. Solo se muestra una vez.",
  ],
  endpoint: ["Endpoint", "Endpunkt", "Point d’accès", "Punto de acceso"],
  workspace: [
    "Shop (x-tenant)",
    "Shop (x-tenant)",
    "Boutique (x-tenant)",
    "Tienda (x-tenant)",
  ],
  clearKey: [
    "Hide key",
    "Schlüssel ausblenden",
    "Masquer la clé",
    "Ocultar clave",
  ],
  none: [
    "No onX partner is connected.",
    "Kein onX-Partner verbunden.",
    "Aucun partenaire onX connecté.",
    "Ningún socio onX conectado.",
  ],
  active: ["Active", "Aktiv", "Actif", "Activo"],
  paused: ["Paused", "Pausiert", "En pause", "En pausa"],
  pause: ["Pause", "Pausieren", "Mettre en pause", "Pausar"],
  resume: ["Resume", "Fortsetzen", "Reprendre", "Reanudar"],
  revoke: [
    "Revoke key",
    "Schlüssel widerrufen",
    "Révoquer la clé",
    "Revocar clave",
  ],
  revokeHint: [
    "The partner can no longer call onX. Its event log stays readable. This cannot be undone; connect the partner again to issue a new key.",
    "Der Partner kann onX nicht mehr aufrufen. Sein Ereignisprotokoll bleibt lesbar. Das lässt sich nicht rückgängig machen; verbinden Sie den Partner neu, um einen neuen Schlüssel auszustellen.",
    "Le partenaire ne peut plus appeler onX. Son journal reste lisible. C’est irréversible ; reconnectez le partenaire pour obtenir une nouvelle clé.",
    "El socio ya no puede llamar a onX. Su registro de eventos sigue disponible. No se puede deshacer; vuelva a conectar al socio para emitir una nueva clave.",
  ],
  pending: [
    "Unconfirmed events",
    "Unbestätigte Ereignisse",
    "Événements non confirmés",
    "Eventos sin confirmar",
  ],
  log: [
    "Event log",
    "Ereignisprotokoll",
    "Journal des événements",
    "Registro de eventos",
  ],
  hideLog: [
    "Close log",
    "Protokoll schließen",
    "Fermer le journal",
    "Cerrar registro",
  ],
  noEvents: [
    "No events yet.",
    "Noch keine Ereignisse.",
    "Aucun événement.",
    "Aún no hay eventos.",
  ],
  event: ["Event", "Ereignis", "Événement", "Evento"],
  order: ["Order", "Bestellung", "Commande", "Pedido"],
  state: ["State", "Status", "État", "Estado"],
  attempts: ["Hand-outs", "Abholungen", "Remises", "Entregas"],
  time: ["Occurred", "Zeitpunkt", "Date", "Fecha"],
  statePending: ["Waiting", "Wartet", "En attente", "En espera"],
  stateDelivered: [
    "Fetched, not confirmed",
    "Abgeholt, nicht bestätigt",
    "Récupéré, non confirmé",
    "Obtenido, sin confirmar",
  ],
  stateAcknowledged: ["Confirmed", "Bestätigt", "Confirmé", "Confirmado"],
  redeliver: [
    "Deliver again",
    "Erneut zustellen",
    "Renvoyer",
    "Volver a entregar",
  ],
  more: [
    "Older events",
    "Ältere Ereignisse",
    "Événements plus anciens",
    "Eventos anteriores",
  ],
  queued: [
    "The event is queued for the partner again.",
    "Das Ereignis steht für den Partner wieder bereit.",
    "L’événement est de nouveau en attente pour le partenaire.",
    "El evento vuelve a estar disponible para el socio.",
  ],
} as const;
export type OnxPartnerWord = keyof typeof words;
export function useOnxPartnerText() {
  const { locale } = useLocale();
  const index = locale.startsWith("de")
    ? 1
    : locale.startsWith("fr")
      ? 2
      : locale.startsWith("es")
        ? 3
        : 0;
  return (key: OnxPartnerWord) => words[key][index];
}
