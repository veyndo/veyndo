/** Four-language vocabulary of merchant webhooks: endpoint, event kinds, signing secret, test delivery, delivery log and replay. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
const words = {
  title: ["Webhooks", "Webhooks", "Webhooks", "Webhooks"],
  intro: [
    "Send signed events to your own HTTPS endpoint without an app. Each request carries a Veyndo-Signature header (HMAC-SHA256 over timestamp and body); failed deliveries retry with backoff and stay in the log for replay.",
    "Senden Sie signierte Ereignisse ohne App an Ihren eigenen HTTPS-Endpunkt. Jede Anfrage trägt einen Veyndo-Signature-Header (HMAC-SHA256 über Zeitstempel und Inhalt); fehlgeschlagene Zustellungen werden mit Backoff wiederholt und bleiben zum erneuten Senden im Protokoll.",
    "Envoyez des événements signés vers votre propre point HTTPS sans application. Chaque requête porte un en-tête Veyndo-Signature (HMAC-SHA256 sur l’horodatage et le corps) ; les envois échoués sont réessayés avec délai croissant et restent dans le journal pour être rejoués.",
    "Envíe eventos firmados a su propio endpoint HTTPS sin una app. Cada solicitud lleva una cabecera Veyndo-Signature (HMAC-SHA256 sobre marca de tiempo y cuerpo); las entregas fallidas se reintentan con espera creciente y quedan en el registro para reenviarlas.",
  ],
  manageHint: [
    "Managing webhooks requires developer.manage; each event family also needs your read rights for it.",
    "Webhooks verwalten erfordert developer.manage; jede Ereignisfamilie braucht zusätzlich Ihre Leserechte dafür.",
    "Gérer les webhooks exige developer.manage ; chaque famille d’événements exige aussi vos droits de lecture.",
    "Gestionar webhooks requiere developer.manage; cada familia de eventos requiere además sus derechos de lectura.",
  ],
  name: ["Name", "Name", "Nom", "Nombre"],
  url: [
    "Endpoint URL",
    "Endpunkt-URL",
    "URL du point de terminaison",
    "URL del endpoint",
  ],
  events: [
    "Event kinds (comma separated, for example order.placed or order.*)",
    "Ereignisarten (durch Komma getrennt, zum Beispiel order.placed oder order.*)",
    "Types d’événements (séparés par des virgules, par exemple order.placed ou order.*)",
    "Tipos de eventos (separados por comas, por ejemplo order.placed u order.*)",
  ],
  create: [
    "Add webhook",
    "Webhook hinzufügen",
    "Ajouter le webhook",
    "Añadir webhook",
  ],
  once: [
    "Copy the signing secret now. It is shown only once.",
    "Kopieren Sie das Signaturgeheimnis jetzt. Es wird nur einmal angezeigt.",
    "Copiez le secret de signature maintenant. Il n’est affiché qu’une fois.",
    "Copie ahora el secreto de firma. Solo se muestra una vez.",
  ],
  secret: [
    "Signing secret",
    "Signaturgeheimnis",
    "Secret de signature",
    "Secreto de firma",
  ],
  hide: [
    "Hide secret",
    "Geheimnis ausblenden",
    "Masquer le secret",
    "Ocultar secreto",
  ],
  test: ["Send test", "Test senden", "Envoyer un test", "Enviar prueba"],
  testQueued: [
    "A signed webhook.test delivery is queued.",
    "Eine signierte webhook.test-Zustellung ist eingeplant.",
    "Un envoi signé webhook.test est en file d’attente.",
    "Se ha programado una entrega firmada webhook.test.",
  ],
  rotate: [
    "Rotate secret",
    "Geheimnis erneuern",
    "Renouveler le secret",
    "Renovar secreto",
  ],
  pause: ["Pause", "Pausieren", "Suspendre", "Pausar"],
  resume: ["Resume", "Fortsetzen", "Reprendre", "Reanudar"],
  remove: ["Delete", "Löschen", "Supprimer", "Eliminar"],
  removeTitle: [
    "Delete this webhook?",
    "Diesen Webhook löschen?",
    "Supprimer ce webhook ?",
    "¿Eliminar este webhook?",
  ],
  removeBody: [
    "No further events are sent to this endpoint.",
    "An diesen Endpunkt werden keine weiteren Ereignisse gesendet.",
    "Plus aucun événement n’est envoyé à ce point.",
    "No se enviarán más eventos a este endpoint.",
  ],
  log: [
    "Delivery log",
    "Zustellprotokoll",
    "Journal des envois",
    "Registro de entregas",
  ],
  event: ["Event", "Ereignis", "Événement", "Evento"],
  state: ["State", "Status", "État", "Estado"],
  attempts: ["Attempts", "Versuche", "Tentatives", "Intentos"],
  replay: ["Replay", "Erneut senden", "Rejouer", "Reenviar"],
  replayed: [
    "The event is queued again.",
    "Das Ereignis ist erneut eingeplant.",
    "L’événement est de nouveau en file d’attente.",
    "El evento vuelve a estar en cola.",
  ],
  noDeliveries: [
    "No deliveries yet.",
    "Noch keine Zustellungen.",
    "Aucun envoi pour l’instant.",
    "Aún no hay entregas.",
  ],
  paused: ["Paused", "Pausiert", "Suspendu", "En pausa"],
  queued: ["Queued", "Eingeplant", "En attente", "En cola"],
  running: ["Handing off", "Wird übergeben", "Transmission", "Entregando"],
  handed_off: [
    "Handed to delivery",
    "An Zustellung übergeben",
    "Transmis à l’envoi",
    "Entregado al envío",
  ],
  skipped: ["Skipped", "Übersprungen", "Ignoré", "Omitido"],
  failed: ["Failed", "Fehlgeschlagen", "Échoué", "Fallido"],
  completed: ["Delivered", "Zugestellt", "Livré", "Entregado"],
  uncertain: [
    "Outcome unknown",
    "Ergebnis unbekannt",
    "Résultat inconnu",
    "Resultado desconocido",
  ],
  attemptsLog: [
    "Send attempts",
    "Sendeversuche",
    "Tentatives d’envoi",
    "Intentos de envío",
  ],
} as const;
export type WebhookWord = keyof typeof words;
export function useWebhookText() {
  const { locale } = useLocale();
  const index = locale.startsWith("de")
    ? 1
    : locale.startsWith("fr")
      ? 2
      : locale.startsWith("es")
        ? 3
        : 0;
  return (key: WebhookWord) => words[key][index];
}
