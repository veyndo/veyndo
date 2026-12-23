/** Vocabulary of the merchant import centre (staged catalogue imports with progress, error rows, resume and cancel). Tuples are English, German, Spanish, French. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
const rows = {
  title: [
    "Import centre",
    "Importcenter",
    "Centro de importación",
    "Centre d’import",
  ],
  hint: [
    "Upload product documents, review the validation and publish only the valid rows. Rows are product editor documents as JSON array or one JSON object per line.",
    "Lade Produktdokumente hoch, prüfe die Validierung und veröffentliche nur gültige Zeilen. Zeilen sind Dokumente des Produkteditors als JSON-Array oder ein JSON-Objekt pro Zeile.",
    "Sube documentos de producto, revisa la validación y publica solo las filas válidas. Las filas son documentos del editor de productos como array JSON o un objeto JSON por línea.",
    "Téléversez des documents produit, vérifiez la validation et ne publiez que les lignes valides. Les lignes sont des documents de l’éditeur produit en tableau JSON ou un objet JSON par ligne.",
  ],
  limits: [
    "At most {limit} rows per import, uploaded in chunks of {chunk}. Scheduled imports and exports are not available yet.",
    "Höchstens {limit} Zeilen je Import, hochgeladen in Paketen zu {chunk}. Geplante Importe und Exporte gibt es noch nicht.",
    "Como máximo {limit} filas por importación, subidas en bloques de {chunk}. Las importaciones programadas y las exportaciones aún no están disponibles.",
    "Au plus {limit} lignes par import, téléversées par lots de {chunk}. Les imports planifiés et les exports ne sont pas encore disponibles.",
  ],
  loading: ["Loading…", "Wird geladen…", "Cargando…", "Chargement…"],
  loadFailed: [
    "The imports could not be loaded.",
    "Die Importe konnten nicht geladen werden.",
    "No se pudieron cargar las importaciones.",
    "Les imports n’ont pas pu être chargés.",
  ],
  retry: ["Try again", "Erneut versuchen", "Reintentar", "Réessayer"],
  newImport: [
    "New import",
    "Neuer Import",
    "Nueva importación",
    "Nouvel import",
  ],
  file: [
    "File (JSON or NDJSON)",
    "Datei (JSON oder NDJSON)",
    "Archivo (JSON o NDJSON)",
    "Fichier (JSON ou NDJSON)",
  ],
  start: ["Upload", "Hochladen", "Subir", "Téléverser"],
  parseFailed: [
    "Line {line} is not a JSON product object.",
    "Zeile {line} ist kein JSON-Produktobjekt.",
    "La línea {line} no es un objeto de producto JSON.",
    "La ligne {line} n’est pas un objet produit JSON.",
  ],
  tooMany: [
    "The file has {count} rows; this shop allows {limit} per import.",
    "Die Datei hat {count} Zeilen; dieser Shop erlaubt {limit} je Import.",
    "El archivo tiene {count} filas; esta tienda permite {limit} por importación.",
    "Le fichier contient {count} lignes ; cette boutique en autorise {limit} par import.",
  ],
  uploading: [
    "Uploading {done} of {total} rows…",
    "Lade {done} von {total} Zeilen hoch…",
    "Subiendo {done} de {total} filas…",
    "Téléversement de {done} sur {total} lignes…",
  ],
  jobs: ["Imports", "Importe", "Importaciones", "Imports"],
  noJobs: [
    "No imports yet.",
    "Noch keine Importe.",
    "Aún no hay importaciones.",
    "Aucun import pour l’instant.",
  ],
  noJobsHint: [
    "Choose a file above to start the first import.",
    "Wähle oben eine Datei, um den ersten Import zu starten.",
    "Elige un archivo arriba para empezar la primera importación.",
    "Choisissez un fichier ci-dessus pour lancer le premier import.",
  ],
  source: ["Source", "Quelle", "Origen", "Source"],
  state: ["State", "Zustand", "Estado", "État"],
  progress: ["Progress", "Fortschritt", "Progreso", "Progression"],
  rowsLine: [
    "{total} uploaded · {valid} valid · {invalid} rejected · {published} published",
    "{total} hochgeladen · {valid} gültig · {invalid} abgelehnt · {published} veröffentlicht",
    "{total} subidas · {valid} válidas · {invalid} rechazadas · {published} publicadas",
    "{total} téléversées · {valid} valides · {invalid} rejetées · {published} publiées",
  ],
  created: ["Created", "Erstellt", "Creada", "Créé"],
  approvedBy: [
    "Approved by {name}",
    "Freigegeben von {name}",
    "Aprobada por {name}",
    "Approuvé par {name}",
  ],
  approvedByYou: [
    "Approved by you",
    "Von dir freigegeben",
    "Aprobada por ti",
    "Approuvé par vous",
  ],
  approvedByTeam: [
    "Approved by a member of the team",
    "Von einem Mitglied des Teams freigegeben",
    "Aprobada por un miembro del equipo",
    "Approuvé par un membre de l’équipe",
  ],
  "state.uploading": [
    "Uploading",
    "Wird hochgeladen",
    "Subiendo",
    "Téléversement",
  ],
  "state.validating": ["Validating", "Wird geprüft", "Validando", "Validation"],
  "state.prepared": [
    "Ready to publish",
    "Bereit zur Veröffentlichung",
    "Lista para publicar",
    "Prêt à publier",
  ],
  "state.publishing": [
    "Publishing",
    "Wird veröffentlicht",
    "Publicando",
    "Publication",
  ],
  "state.published": ["Published", "Veröffentlicht", "Publicada", "Publié"],
  "state.failed": ["Failed", "Fehlgeschlagen", "Fallida", "Échec"],
  "state.cancelled": ["Cancelled", "Abgebrochen", "Cancelada", "Annulé"],
  validate: ["Validate", "Prüfen", "Validar", "Valider"],
  publish: [
    "Publish valid rows",
    "Gültige Zeilen veröffentlichen",
    "Publicar filas válidas",
    "Publier les lignes valides",
  ],
  publishConfirm: [
    "Publish {count} valid rows as new products? Rejected rows stay in the error report.",
    "{count} gültige Zeilen als neue Produkte veröffentlichen? Abgelehnte Zeilen bleiben im Fehlerbericht.",
    "¿Publicar {count} filas válidas como productos nuevos? Las filas rechazadas quedan en el informe de errores.",
    "Publier {count} lignes valides comme nouveaux produits ? Les lignes rejetées restent dans le rapport d’erreurs.",
  ],
  cancelImport: [
    "Cancel import",
    "Import abbrechen",
    "Cancelar importación",
    "Annuler l’import",
  ],
  cancelConfirm: [
    "Stop this import? Rows published before stay in the catalogue.",
    "Diesen Import anhalten? Bereits veröffentlichte Zeilen bleiben im Katalog.",
    "¿Detener esta importación? Las filas ya publicadas permanecen en el catálogo.",
    "Arrêter cet import ? Les lignes déjà publiées restent dans le catalogue.",
  ],
  confirm: ["Confirm", "Bestätigen", "Confirmar", "Confirmer"],
  back: ["Back", "Zurück", "Volver", "Retour"],
  resume: [
    "Resume upload",
    "Upload fortsetzen",
    "Reanudar subida",
    "Reprendre le téléversement",
  ],
  resumeHint: [
    "Choose the same file again; the upload continues after row {from}.",
    "Wähle dieselbe Datei erneut; der Upload setzt nach Zeile {from} fort.",
    "Elige el mismo archivo otra vez; la subida continúa tras la fila {from}.",
    "Choisissez à nouveau le même fichier ; le téléversement reprend après la ligne {from}.",
  ],
  errors: [
    "Rejected rows",
    "Abgelehnte Zeilen",
    "Filas rechazadas",
    "Lignes rejetées",
  ],
  noErrors: [
    "No rejected rows.",
    "Keine abgelehnten Zeilen.",
    "No hay filas rechazadas.",
    "Aucune ligne rejetée.",
  ],
  row: ["Row", "Zeile", "Fila", "Ligne"],
  productNumber: [
    "Product number",
    "Produktnummer",
    "Número de producto",
    "Référence produit",
  ],
  messages: ["Errors", "Fehler", "Errores", "Erreurs"],
  moreErrors: ["Load more", "Mehr laden", "Cargar más", "Charger plus"],
  download: [
    "Download error rows (CSV)",
    "Fehlerzeilen herunterladen (CSV)",
    "Descargar filas con error (CSV)",
    "Télécharger les lignes en erreur (CSV)",
  ],
  actionFailed: [
    "The import could not be changed: {detail}",
    "Der Import konnte nicht geändert werden: {detail}",
    "No se pudo cambiar la importación: {detail}",
    "L’import n’a pas pu être modifié : {detail}",
  ],
  readOnly: [
    "You can follow imports; starting or changing one needs catalogue write access.",
    "Du kannst Importe verfolgen; Starten oder Ändern braucht Schreibrechte für den Katalog.",
    "Puedes seguir las importaciones; iniciarlas o cambiarlas requiere permiso de escritura del catálogo.",
    "Vous pouvez suivre les imports ; en lancer ou en modifier exige le droit d’écriture du catalogue.",
  ],
} as const satisfies Record<string, readonly [string, string, string, string]>;
export type ImportWord = keyof typeof rows;
export function useImportText() {
  const { locale } = useLocale();
  const index = { "en-GB": 0, "de-DE": 1, "es-ES": 2, "fr-FR": 3 }[locale];
  return (key: ImportWord, values: Record<string, string | number> = {}) =>
    Object.entries(values).reduce<string>(
      (s, [k, v]) => s.replaceAll(`{${k}}`, String(v)),
      rows[key][index],
    );
}
