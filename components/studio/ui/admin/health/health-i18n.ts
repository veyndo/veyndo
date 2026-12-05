/** Vocabulary of the merchant shop health page (measured requests, limits, quotas, background work and warnings). Tuples are English, German, Spanish, French. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
const rows = {
  title: [
    "Shop health",
    "Shop-Zustand",
    "Estado de la tienda",
    "Santé de la boutique",
  ],
  hint: [
    "Measured requests to your shop, your limits and what runs in the background.",
    "Gemessene Anfragen an deinen Shop, deine Grenzen und was im Hintergrund läuft.",
    "Solicitudes medidas a tu tienda, tus límites y lo que se ejecuta en segundo plano.",
    "Requêtes mesurées vers votre boutique, vos limites et ce qui tourne en arrière-plan.",
  ],
  loading: ["Loading…", "Wird geladen…", "Cargando…", "Chargement…"],
  loadFailed: [
    "Shop health could not be loaded.",
    "Der Shop-Zustand konnte nicht geladen werden.",
    "No se pudo cargar el estado de la tienda.",
    "La santé de la boutique n’a pas pu être chargée.",
  ],
  retry: ["Try again", "Erneut versuchen", "Reintentar", "Réessayer"],
  window: ["Timeline", "Verlauf", "Evolución", "Évolution"],
  lastDay: [
    "Last 24 hours",
    "Letzte 24 Stunden",
    "Últimas 24 horas",
    "Dernières 24 heures",
  ],
  lastWeek: [
    "Last 7 days",
    "Letzte 7 Tage",
    "Últimos 7 días",
    "7 derniers jours",
  ],
  status: ["Status", "Status", "Estado", "État"],
  lightIdle: [
    "Too little traffic to judge",
    "Zu wenig Verkehr für eine Aussage",
    "Muy poco tráfico para valorar",
    "Trop peu de trafic pour juger",
  ],
  lightHealthy: [
    "Within objectives",
    "Innerhalb der Ziele",
    "Dentro de los objetivos",
    "Dans les objectifs",
  ],
  lightDegraded: ["Degraded", "Beeinträchtigt", "Degradado", "Dégradé"],
  lightBreach: [
    "Objective missed",
    "Ziel verfehlt",
    "Objetivo incumplido",
    "Objectif manqué",
  ],
  objectivesHint: [
    "Compares the share of server errors (amber above {errorWarn}, red above {errorBreach}) and the mean time to response headers (amber above {latencyWarn} ms, red above {latencyBreach} ms) of the last 24 hours. Fewer than {minCalls} requests give no judgement.",
    "Vergleicht den Anteil der Serverfehler (gelb über {errorWarn}, rot über {errorBreach}) und die mittlere Zeit bis zu den Antwort-Headern (gelb über {latencyWarn} ms, rot über {latencyBreach} ms) der letzten 24 Stunden. Unter {minCalls} Anfragen gibt es keine Aussage.",
    "Compara la proporción de errores del servidor (ámbar por encima de {errorWarn}, rojo por encima de {errorBreach}) y el tiempo medio hasta las cabeceras de respuesta (ámbar por encima de {latencyWarn} ms, rojo por encima de {latencyBreach} ms) de las últimas 24 horas. Con menos de {minCalls} solicitudes no hay valoración.",
    "Compare la part d’erreurs serveur (orange au-dessus de {errorWarn}, rouge au-dessus de {errorBreach}) et le temps moyen jusqu’aux en-têtes de réponse (orange au-dessus de {latencyWarn} ms, rouge au-dessus de {latencyBreach} ms) des dernières 24 heures. En dessous de {minCalls} requêtes, aucun jugement.",
  ],
  scope: [
    "Counts HTTP requests your shop received (storefront, APIs, MCP and Studio, tests included), not visitors. Times are server times to response headers, not page load times in a browser.",
    "Zählt HTTP-Anfragen an deinen Shop (Storefront, APIs, MCP und Studio, Tests eingeschlossen), keine Besucher. Zeiten sind Serverzeiten bis zu den Antwort-Headern, keine Ladezeiten im Browser.",
    "Cuenta las solicitudes HTTP que recibió tu tienda (storefront, API, MCP y Studio, pruebas incluidas), no visitantes. Los tiempos son del servidor hasta las cabeceras de respuesta, no tiempos de carga en el navegador.",
    "Compte les requêtes HTTP reçues par votre boutique (vitrine, API, MCP et Studio, tests compris), pas les visiteurs. Les temps sont ceux du serveur jusqu’aux en-têtes de réponse, pas des temps de chargement dans le navigateur.",
  ],
  requestsDay: [
    "Requests, 24 h",
    "Anfragen, 24 h",
    "Solicitudes, 24 h",
    "Requêtes, 24 h",
  ],
  requestsMonth: [
    "Requests, 30 days",
    "Anfragen, 30 Tage",
    "Solicitudes, 30 días",
    "Requêtes, 30 jours",
  ],
  serverErrors: [
    "Server errors",
    "Serverfehler",
    "Errores del servidor",
    "Erreurs serveur",
  ],
  meanLatency: [
    "Mean server time",
    "Mittlere Serverzeit",
    "Tiempo medio del servidor",
    "Temps serveur moyen",
  ],
  maxLatency: ["Slowest", "Langsamste", "Más lenta", "La plus lente"],
  throttled: [
    "Refused by rate limit",
    "Durch Anfragelimit abgewiesen",
    "Rechazadas por límite",
    "Refusées par la limite",
  ],
  timeline: [
    "Requests per hour",
    "Anfragen pro Stunde",
    "Solicitudes por hora",
    "Requêtes par heure",
  ],
  channel: ["Channel", "Kanal", "Canal", "Canal"],
  requests: ["Requests", "Anfragen", "Solicitudes", "Requêtes"],
  failures: ["4xx and 5xx", "4xx und 5xx", "4xx y 5xx", "4xx et 5xx"],
  noTraffic: [
    "No requests recorded in this window.",
    "In diesem Zeitraum keine Anfragen erfasst.",
    "No hay solicitudes registradas en este periodo.",
    "Aucune requête enregistrée sur cette période.",
  ],
  limits: [
    "Rate limits",
    "Anfragelimits",
    "Límites de solicitudes",
    "Limites de requêtes",
  ],
  plan: ["Plan", "Tarif", "Plan", "Formule"],
  surface: ["Interface", "Schnittstelle", "Interfaz", "Interface"],
  surfaceStore: ["Store API", "Store API", "Store API", "Store API"],
  surfaceAdmin: ["Admin API", "Admin API", "Admin API", "Admin API"],
  surfaceMcp: ["MCP", "MCP", "MCP", "MCP"],
  perSecond: ["Per second", "Pro Sekunde", "Por segundo", "Par seconde"],
  burst: ["Burst", "Spitze", "Ráfaga", "Pointe"],
  limitsUntil: [
    "Temporary limits until {date}",
    "Vorübergehende Limits bis {date}",
    "Límites temporales hasta {date}",
    "Limites temporaires jusqu’au {date}",
  ],
  ai: [
    "AI attempts today",
    "KI-Versuche heute",
    "Intentos de IA hoy",
    "Tentatives IA aujourd’hui",
  ],
  aiLine: [
    "{used} of {limit} (UTC day)",
    "{used} von {limit} (UTC-Tag)",
    "{used} de {limit} (día UTC)",
    "{used} sur {limit} (jour UTC)",
  ],
  imports: [
    "Catalogue imports",
    "Katalogimporte",
    "Importaciones de catálogo",
    "Imports de catalogue",
  ],
  importLine: [
    "{active} running · {failed} failed · at most {limit} rows each",
    "{active} laufend · {failed} fehlgeschlagen · höchstens {limit} Zeilen je Import",
    "{active} en curso · {failed} fallidas · como máximo {limit} filas cada una",
    "{active} en cours · {failed} en échec · au plus {limit} lignes chacun",
  ],
  background: [
    "Background events",
    "Hintergrundereignisse",
    "Eventos en segundo plano",
    "Événements en arrière-plan",
  ],
  backgroundLine: [
    "{pending} pending · {retrying} retrying · {quarantined} stopped",
    "{pending} offen · {retrying} in Wiederholung · {quarantined} angehalten",
    "{pending} pendientes · {retrying} reintentando · {quarantined} detenidos",
    "{pending} en attente · {retrying} en reprise · {quarantined} arrêtés",
  ],
  warnings: ["Warnings", "Hinweise", "Avisos", "Avertissements"],
  noWarnings: [
    "No limit is close and nothing needs attention.",
    "Keine Grenze ist nah und nichts braucht Aufmerksamkeit.",
    "Ningún límite está cerca y nada requiere atención.",
    "Aucune limite n’est proche et rien ne demande d’attention.",
  ],
  aiQuota: [
    "AI attempts: {value} of {limit} used today.",
    "KI-Versuche: {value} von {limit} heute verbraucht.",
    "Intentos de IA: {value} de {limit} usados hoy.",
    "Tentatives IA : {value} sur {limit} utilisées aujourd’hui.",
  ],
  rateLimited: [
    "{value} of {limit} requests in the last 24 hours were refused by the rate limit.",
    "{value} von {limit} Anfragen der letzten 24 Stunden wurden durch das Anfragelimit abgewiesen.",
    "{value} de {limit} solicitudes de las últimas 24 horas fueron rechazadas por el límite.",
    "{value} sur {limit} requêtes des dernières 24 heures ont été refusées par la limite.",
  ],
  objectives: [
    "Server errors or server time exceeded the objectives in the last 24 hours.",
    "Serverfehler oder Serverzeit lagen in den letzten 24 Stunden über den Zielen.",
    "Los errores o el tiempo del servidor superaron los objetivos en las últimas 24 horas.",
    "Les erreurs ou le temps serveur ont dépassé les objectifs sur les dernières 24 heures.",
  ],
  quarantine: [
    "{value} background events were stopped after repeated failures; the platform operator can release them.",
    "{value} Hintergrundereignisse wurden nach wiederholten Fehlern angehalten; der Plattformbetrieb kann sie freigeben.",
    "{value} eventos se detuvieron tras fallos repetidos; el operador de la plataforma puede liberarlos.",
    "{value} événements ont été arrêtés après des échecs répétés ; l’opérateur de la plateforme peut les libérer.",
  ],
  importFailed: [
    "{value} of your recent imports failed. Open the import centre for the error rows.",
    "{value} deiner letzten Importe sind fehlgeschlagen. Die Fehlerzeilen stehen im Importcenter.",
    "{value} de tus importaciones recientes fallaron. Abre el centro de importación para ver las filas con error.",
    "{value} de vos imports récents ont échoué. Ouvrez le centre d’import pour les lignes en erreur.",
  ],
} as const satisfies Record<string, readonly [string, string, string, string]>;
export type HealthWord = keyof typeof rows;
export function useHealthText() {
  const { locale } = useLocale();
  const index = { "en-GB": 0, "de-DE": 1, "es-ES": 2, "fr-FR": 3 }[locale];
  return (key: HealthWord, values: Record<string, string | number> = {}) =>
    Object.entries(values).reduce<string>(
      (s, [k, v]) => s.replaceAll(`{${k}}`, String(v)),
      rows[key][index],
    );
}
