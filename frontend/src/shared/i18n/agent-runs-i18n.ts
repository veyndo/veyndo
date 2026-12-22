/** Durable run states and explicit ambiguous-call continuation, in the shared interface language. */
import { useLocale } from "./i18n";
export const agentRunWords = {
  workUncertain: [
    "Operation interrupted · review before continuing",
    "Aktion unterbrochen · vor Fortsetzung prüfen",
    "Opération interrompue · vérifier avant de continuer",
    "Operación interrumpida · revisar antes de continuar",
  ],
  workAmbiguous: [
    "A step was interrupted before its completion was confirmed. Check its result before continuing; confirmed steps will not be repeated.",
    "Ein Schritt wurde unterbrochen, bevor sein Abschluss bestätigt war. Prüfe das Ergebnis vor der Fortsetzung; bestätigte Schritte werden nicht wiederholt.",
    "Une étape a été interrompue avant confirmation. Vérifiez son résultat avant de continuer ; les étapes confirmées ne seront pas répétées.",
    "Un paso se interrumpió antes de confirmar su finalización. Revisa el resultado antes de continuar; los pasos confirmados no se repetirán.",
  ],
  workError: [
    "An approved operation stopped. Confirmed steps are saved; see the task progress and error details below.",
    "Eine freigegebene Aktion wurde angehalten. Bestätigte Schritte sind gespeichert; prüfe den Auftragsfortschritt und die Fehlerdetails unten.",
    "Une opération approuvée s’est arrêtée. Les étapes confirmées sont conservées ; consultez la progression et les détails de l’erreur ci-dessous.",
    "Una operación aprobada se detuvo. Los pasos confirmados están guardados; consulta el progreso y los detalles del error abajo.",
  ],
  preparingDrafts: [
    "Preparing translation drafts · progress is saved",
    "Übersetzungsentwürfe entstehen · Fortschritt ist gespeichert",
    "Traductions en préparation · progression enregistrée",
    "Preparando traducciones · progreso guardado",
  ],
  workReady: [
    "Approved work completed",
    "Freigegebener Auftrag erledigt",
    "Travail approuvé terminé",
    "Trabajo aprobado completado",
  ],
  workHint: [
    "The approved steps run in your private workspace. Open the existing editors to inspect their results.",
    "Die freigegebenen Schritte laufen in deiner privaten Arbeitsumgebung. Ihre Ergebnisse findest du in den vorhandenen Editoren.",
    "Les étapes approuvées s’exécutent dans votre espace privé. Consultez leurs résultats dans les éditeurs existants.",
    "Los pasos aprobados se ejecutan en tu espacio privado. Revisa sus resultados en los editores existentes.",
  ],
  workSteps: [
    "Completed operations: {count}",
    "Abgeschlossene Aktionen: {count}",
    "Opérations terminées : {count}",
    "Operaciones completadas: {count}",
  ],
  authority: [
    "Access changed. Sign in with the original account and check its permissions before continuing.",
    "Der Zugriff hat sich geändert. Melde dich mit dem ursprünglichen Konto an und prüfe dessen Rechte vor der Fortsetzung.",
    "L’accès a changé. Reconnectez le compte initial et vérifiez ses droits avant de continuer.",
    "El acceso ha cambiado. Inicia sesión con la cuenta original y revisa sus permisos antes de continuar.",
  ],
  capacity: [
    "The model capacity is busy. Your saved progress is kept; continue when capacity is available.",
    "Die Modellkapazität ist ausgelastet. Dein Fortschritt bleibt gespeichert; setze den Auftrag später fort.",
    "La capacité du modèle est occupée. La progression est conservée ; reprenez plus tard.",
    "La capacidad del modelo está ocupada. El progreso se conserva; continúa más tarde.",
  ],
  queued: [
    "Saved · waiting for a worker",
    "Gespeichert · wartet auf einen Worker",
    "Enregistré · en attente",
    "Guardado · esperando un proceso",
  ],
  running: [
    "Working · progress is saved",
    "In Arbeit · Fortschritt wird gespeichert",
    "En cours · progression enregistrée",
    "En curso · progreso guardado",
  ],
  pausing: [
    "Pausing · the current step finishes and is saved first",
    "Wird pausiert · der laufende Schritt wird erst beendet und gespeichert",
    "Mise en pause · l’étape en cours se termine et est enregistrée d’abord",
    "Pausando · el paso actual termina y se guarda primero",
  ],
  paused: [
    "Paused · completed steps are saved",
    "Pausiert · abgeschlossene Schritte sind gespeichert",
    "En pause · étapes terminées conservées",
    "En pausa · pasos completados guardados",
  ],
  pausedHint: [
    "Nothing runs until you continue. Access and sources are checked again first; saved results are reused.",
    "Bis zur Fortsetzung läuft nichts. Zugriff und Quellen werden dann erneut geprüft; gespeicherte Ergebnisse werden wiederverwendet.",
    "Rien ne s’exécute avant la reprise. L’accès et les sources sont alors vérifiés de nouveau ; les résultats enregistrés sont réutilisés.",
    "No se ejecuta nada hasta que continúes. Entonces se comprueban de nuevo el acceso y las fuentes; se reutilizan los resultados guardados.",
  ],
  pause: [
    "Pause run",
    "Auftrag pausieren",
    "Mettre en pause",
    "Pausar ejecución",
  ],
  ready: [
    "Proposal ready for review",
    "Vorschlag bereit zur Prüfung",
    "Proposition prête à examiner",
    "Propuesta lista para revisar",
  ],
  failed: [
    "Stopped · completed steps are saved",
    "Angehalten · abgeschlossene Schritte sind gespeichert",
    "Arrêté · étapes terminées conservées",
    "Detenido · pasos completados guardados",
  ],
  uncertain: [
    "Interrupted model call · review before continuing",
    "Modellaufruf unterbrochen · vor Fortsetzung prüfen",
    "Appel du modèle interrompu · vérifier avant de continuer",
    "Llamada al modelo interrumpida · revisar antes de continuar",
  ],
  cancelled: [
    "Run cancelled",
    "Auftrag abgebrochen",
    "Exécution annulée",
    "Ejecución cancelada",
  ],
  hint: [
    "You can leave this page. A proposal never changes your shop without approval.",
    "Du kannst diese Seite verlassen. Ein Vorschlag ändert deinen Shop erst nach Freigabe.",
    "Vous pouvez quitter cette page. Une proposition ne modifie la boutique qu’après validation.",
    "Puedes salir de esta página. Una propuesta solo modifica la tienda tras su aprobación.",
  ],
  ambiguous: [
    "The last model call may already have been processed or charged. Continuing explicitly allows that unfinished call again; saved results are reused.",
    "Der letzte Modellaufruf könnte bereits verarbeitet oder berechnet worden sein. Mit der Fortsetzung erlaubst du diesen unvollständigen Aufruf erneut; gespeicherte Ergebnisse werden wiederverwendet.",
    "Le dernier appel peut avoir été traité ou facturé. Continuer autorise explicitement cet appel inachevé ; les résultats enregistrés sont réutilisés.",
    "La última llamada podría haberse procesado o cobrado. Continuar permite repetir esa llamada incompleta; se reutilizan los resultados guardados.",
  ],
  resume: [
    "Continue saved run",
    "Gespeicherten Auftrag fortsetzen",
    "Reprendre l’exécution",
    "Continuar ejecución guardada",
  ],
  cancel: [
    "Cancel run",
    "Auftrag abbrechen",
    "Annuler l’exécution",
    "Cancelar ejecución",
  ],
  steps: [
    "Completed model steps: {count}",
    "Abgeschlossene Modellschritte: {count}",
    "Étapes du modèle terminées : {count}",
    "Pasos del modelo completados: {count}",
  ],
  loadError: [
    "The saved progress could not be loaded. Reopen the conversation to try again.",
    "Der gespeicherte Fortschritt konnte nicht geladen werden. Öffne das Gespräch erneut.",
    "La progression n’a pas pu être chargée. Rouvrez la conversation.",
    "No se pudo cargar el progreso. Vuelve a abrir la conversación.",
  ],
} as const;
export function useAgentRunText() {
  const { locale } = useLocale();
  const index =
    locale === "de-DE"
      ? 1
      : locale === "fr-FR"
        ? 2
        : locale === "es-ES"
          ? 3
          : 0;
  return (key: keyof typeof agentRunWords) => agentRunWords[key][index];
}
