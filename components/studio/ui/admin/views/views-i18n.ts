/** Four-language vocabulary of the saved views: their list, editor, filters and why a part is missing. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";

type Words = Record<string, readonly [string, string, string, string]>;

const words = {
  title: ["My views", "Meine Ansichten", "Mes vues", "Mis vistas"],
  hint: [
    "A view keeps what you want to see: the list, its filters, columns and steps. It is read anew every time you open it.",
    "Eine Ansicht merkt sich, was du sehen willst: die Liste, ihre Filter, Spalten und Schritte. Sie wird bei jedem Öffnen neu gelesen.",
    "Une vue garde ce que vous voulez voir : la liste, ses filtres, ses colonnes et ses étapes. Elle est relue à chaque ouverture.",
    "Una vista guarda lo que quieres ver: la lista, sus filtros, columnas y pasos. Se lee de nuevo cada vez que la abres.",
  ],
  manage: [
    "All views",
    "Alle Ansichten",
    "Toutes les vues",
    "Todas las vistas",
  ],
  describe: [
    "Describe what you want to see",
    "Beschreibe, was du sehen willst",
    "Décrivez ce que vous voulez voir",
    "Describe lo que quieres ver",
  ],
  describeExample: [
    "Every morning the rentals that are due back today and at risk, with the reason and what can be done",
    "Jeden Morgen die Mieten, die heute zurückkommen und gefährdet sind, mit Grund und möglichen Schritten",
    "Chaque matin, les locations à rendre aujourd’hui et à risque, avec la raison et ce qui peut être fait",
    "Cada mañana, los alquileres que se devuelven hoy y están en riesgo, con el motivo y lo que se puede hacer",
  ],
  describeSend: [
    "Ask the assistant for a draft",
    "Assistenten um einen Entwurf bitten",
    "Demander un brouillon à l’assistant",
    "Pedir un borrador al asistente",
  ],
  create: [
    "Build a view by hand",
    "Ansicht selbst zusammenstellen",
    "Composer une vue à la main",
    "Crear una vista a mano",
  ],
  empty: [
    "No view is saved yet",
    "Noch keine Ansicht gespeichert",
    "Aucune vue enregistrée",
    "Todavía no hay vistas guardadas",
  ],
  onlyYou: ["Only for you", "Nur für dich", "Pour vous seul", "Solo para ti"],
  shared: [
    "Shared with a role",
    "Mit einer Rolle geteilt",
    "Partagée avec un rôle",
    "Compartida con un rol",
  ],
  sharedWith: [
    "Shared with: {role}",
    "Geteilt mit: {role}",
    "Partagée avec : {role}",
    "Compartida con: {role}",
  ],
  loading: [
    "Views are loading",
    "Ansichten werden geladen",
    "Chargement des vues",
    "Cargando las vistas",
  ],
  failed: [
    "The views could not be loaded.",
    "Die Ansichten konnten nicht geladen werden.",
    "Les vues n’ont pas pu être chargées.",
    "No se pudieron cargar las vistas.",
  ],
  unavailable: [
    "This view cannot be opened",
    "Diese Ansicht lässt sich nicht öffnen",
    "Cette vue ne peut pas être ouverte",
    "No se puede abrir esta vista",
  ],
  retry: ["Try again", "Erneut versuchen", "Réessayer", "Reintentar"],
  edit: [
    "Change view",
    "Ansicht ändern",
    "Modifier la vue",
    "Cambiar la vista",
  ],
  remove: [
    "Delete view",
    "Ansicht löschen",
    "Supprimer la vue",
    "Eliminar la vista",
  ],
  removeOwn: [
    "Only the view is deleted. The records it shows stay as they are.",
    "Gelöscht wird nur die Ansicht. Die Einträge darin bleiben unverändert.",
    "Seule la vue est supprimée. Les entrées qu’elle montre restent inchangées.",
    "Solo se elimina la vista. Los registros que muestra no cambian.",
  ],
  removeShared: [
    "The view disappears for everybody it is shared with. The records it shows stay as they are.",
    "Die Ansicht verschwindet für alle, mit denen sie geteilt ist. Die Einträge darin bleiben unverändert.",
    "La vue disparaît pour toutes les personnes avec qui elle est partagée. Les entrées restent inchangées.",
    "La vista desaparece para todas las personas con quienes se comparte. Los registros no cambian.",
  ],
  cancel: ["Cancel", "Abbrechen", "Annuler", "Cancelar"],
  save: [
    "Save view",
    "Ansicht speichern",
    "Enregistrer la vue",
    "Guardar la vista",
  ],
  saveFailed: [
    "The view was not saved",
    "Die Ansicht wurde nicht gespeichert",
    "La vue n’a pas été enregistrée",
    "La vista no se guardó",
  ],
  newTitle: ["New view", "Neue Ansicht", "Nouvelle vue", "Vista nueva"],
  draftNote: [
    "This is a draft from your sentence. Check it, change what does not fit and save it.",
    "Das ist ein Entwurf aus deinem Satz. Prüfe ihn, ändere, was nicht passt, und speichere ihn.",
    "Ceci est un brouillon tiré de votre phrase. Vérifiez-le, modifiez ce qui ne convient pas et enregistrez-le.",
    "Este es un borrador a partir de tu frase. Revísalo, cambia lo que no encaje y guárdalo.",
  ],
  name: ["Name", "Name", "Nom", "Nombre"],
  nameMissing: [
    "Give the view a name.",
    "Gib der Ansicht einen Namen.",
    "Donnez un nom à la vue.",
    "Ponle un nombre a la vista.",
  ],
  list: [
    "What it lists",
    "Was sie auflistet",
    "Ce qu’elle liste",
    "Qué muestra",
  ],
  filters: ["Narrowed to", "Eingegrenzt auf", "Limitée à", "Limitada a"],
  everything: ["Everything", "Alles", "Tout", "Todo"],
  yes: ["Yes", "Ja", "Oui", "Sí"],
  no: ["No", "Nein", "Non", "No"],
  columns: ["Columns", "Spalten", "Colonnes", "Columnas"],
  columnsHint: [
    "Chosen columns appear from left to right in this order.",
    "Gewählte Spalten erscheinen in dieser Reihenfolge von links nach rechts.",
    "Les colonnes choisies apparaissent dans cet ordre, de gauche à droite.",
    "Las columnas elegidas aparecen en este orden, de izquierda a derecha.",
  ],
  columnMissing: [
    "Choose at least one column.",
    "Wähle mindestens eine Spalte.",
    "Choisissez au moins une colonne.",
    "Elige al menos una columna.",
  ],
  earlier: [
    "Move “{column}” to the left",
    "„{column}“ nach links",
    "Déplacer « {column} » vers la gauche",
    "Mover «{column}» a la izquierda",
  ],
  later: [
    "Move “{column}” to the right",
    "„{column}“ nach rechts",
    "Déplacer « {column} » vers la droite",
    "Mover «{column}» a la derecha",
  ],
  order: ["Order", "Reihenfolge", "Ordre", "Orden"],
  usualOrder: [
    "Usual order of the list",
    "Übliche Reihenfolge der Liste",
    "Ordre habituel de la liste",
    "Orden habitual de la lista",
  ],
  direction: ["Direction", "Richtung", "Sens", "Sentido"],
  ascending: [
    "Smallest or earliest first",
    "Kleinste oder früheste zuerst",
    "Plus petit ou plus ancien d’abord",
    "Primero lo menor o más antiguo",
  ],
  descending: [
    "Largest or latest first",
    "Größte oder späteste zuerst",
    "Plus grand ou plus récent d’abord",
    "Primero lo mayor o más reciente",
  ],
  steps: [
    "Steps next to each entry",
    "Schritte neben jedem Eintrag",
    "Étapes à côté de chaque entrée",
    "Pasos junto a cada registro",
  ],
  stepsHint: [
    "Everybody sees only the steps their role may take.",
    "Jede Person sieht nur die Schritte, die ihre Rolle ausführen darf.",
    "Chacun ne voit que les étapes que son rôle autorise.",
    "Cada persona ve solo los pasos que su rol permite.",
  ],
  openHint: [
    "Every entry opens its own page, where its steps are.",
    "Jeder Eintrag öffnet seine eigene Seite, dort stehen seine Schritte.",
    "Chaque entrée ouvre sa page, où se trouvent ses étapes.",
    "Cada registro abre su propia página, donde están sus pasos.",
  ],
  who: ["Who sees it", "Wer sie sieht", "Qui la voit", "Quién la ve"],
  whoHint: [
    "Sharing gives nobody a right: each person sees the columns, entries and steps their own role allows.",
    "Teilen vergibt keine Rechte: Jede Person sieht nur die Spalten, Einträge und Schritte, die ihre Rolle erlaubt.",
    "Partager ne donne aucun droit : chacun voit les colonnes, entrées et étapes que son rôle autorise.",
    "Compartir no concede permisos: cada persona ve las columnas, los registros y los pasos que permite su rol.",
  ],
  goneRole: [
    "A role that no longer exists",
    "Eine Rolle, die es nicht mehr gibt",
    "Un rôle qui n’existe plus",
    "Un rol que ya no existe",
  ],
  preview: ["Preview", "Vorschau", "Aperçu", "Vista previa"],
  check: [
    "Check and save the view",
    "Ansicht prüfen und speichern",
    "Vérifier et enregistrer la vue",
    "Revisar y guardar la vista",
  ],
  draft: [
    "Draft of a view: {title}",
    "Entwurf einer Ansicht: {title}",
    "Brouillon d’une vue : {title}",
    "Borrador de una vista: {title}",
  ],
  wider: [
    "Without this filter the list shows more entries than before.",
    "Ohne diesen Filter zeigt die Liste mehr Einträge als vorher.",
    "Sans ce filtre, la liste affiche plus d’entrées qu’avant.",
    "Sin este filtro, la lista muestra más entradas que antes.",
  ],
  lostTitle: [
    "Parts of this view are missing",
    "Teile dieser Ansicht fehlen",
    "Des parties de cette vue manquent",
    "Faltan partes de esta vista",
  ],
  changedTitle: [
    "Something this view relies on has changed",
    "Etwas, worauf diese Ansicht aufbaut, hat sich geändert",
    "Un élément dont dépend cette vue a changé",
    "Ha cambiado algo de lo que depende esta vista",
  ],
  takeOut: [
    "Take out {name}",
    "{name} herausnehmen",
    "Retirer {name}",
    "Quitar {name}",
  ],
  contains: ["Contains", "Enthält", "Contient", "Contiene"],
  guests: [
    "Ordered as a guest",
    "Als Gast bestellt",
    "Commande en invité",
    "Compra como invitado",
  ],
  active: ["Active", "Aktiv", "Actif", "Activo"],
  placed: ["Ordered", "Bestellt", "Commandé", "Pedido"],
  recorded: ["Recorded", "Erfasst", "Enregistré", "Registrado"],
  start: [
    "Agreed start",
    "Vereinbarter Beginn",
    "Début convenu",
    "Inicio acordado",
  ],
} as const satisfies Words;

/** Days a filter names in words. */
const days = {
  overdue: ["Already over", "Bereits vorbei", "Déjà passée", "Ya pasado"],
  today: ["Today", "Heute", "Aujourd’hui", "Hoy"],
  tomorrow: ["Tomorrow", "Morgen", "Demain", "Mañana"],
  yesterday: ["Yesterday", "Gestern", "Hier", "Ayer"],
  week: ["Seven days", "Sieben Tage", "Sept jours", "Siete días"],
  month: ["Thirty days", "Dreißig Tage", "Trente jours", "Treinta días"],
} as const satisfies Words;

/** The kind of part a view can lose. */
const parts = {
  source: ["List", "Liste", "Liste", "Lista"],
  filter: ["Filter", "Filter", "Filtre", "Filtro"],
  column: ["Column", "Spalte", "Colonne", "Columna"],
  order: ["Order", "Reihenfolge", "Ordre", "Orden"],
  action: ["Step", "Schritt", "Étape", "Paso"],
} as const satisfies Words;

/** Why a part is missing or changed. */
const reasons = {
  right: [
    "left out, because your role does not have the right “{about}”.",
    "fehlt, weil deine Rolle das Recht „{about}“ nicht hat.",
    "absent, car votre rôle n’a pas le droit « {about} ».",
    "falta porque tu rol no tiene el permiso «{about}».",
  ],
  appRight: [
    "left out, because your role may not read the entries of the app {about}.",
    "fehlt, weil deine Rolle die Einträge der App {about} nicht lesen darf.",
    "absent, car votre rôle ne peut pas lire les entrées de l’application {about}.",
    "falta porque tu rol no puede leer los registros de la aplicación {about}.",
  ],
  app: [
    "left out, because the app {about} is removed or switched off, or its version no longer has this field.",
    "fehlt, weil die App {about} entfernt oder abgeschaltet ist oder ihre Version das Feld nicht mehr hat.",
    "absent, car l’application {about} est retirée ou désactivée, ou sa version n’a plus ce champ.",
    "falta porque la aplicación {about} está eliminada o desactivada, o su versión ya no tiene este campo.",
  ],
  modelSource: [
    "no active business model adds entries here. The recorded ones are still shown.",
    "Kein aktives Geschäftsmodell legt hier neue Einträge an. Die erfassten werden weiter gezeigt.",
    "aucun modèle économique actif n’ajoute d’entrées ici. Celles enregistrées restent affichées.",
    "ningún modelo de negocio activo añade registros aquí. Los existentes se siguen mostrando.",
  ],
  modelFilter: [
    "“{about}” is no longer an active business model. Its entries are still shown.",
    "„{about}“ ist kein aktives Geschäftsmodell mehr. Seine Einträge werden weiter gezeigt.",
    "« {about} » n’est plus un modèle économique actif. Ses entrées restent affichées.",
    "«{about}» ya no es un modelo de negocio activo. Sus registros se siguen mostrando.",
  ],
  keptWord: [
    "“{about}” is no longer offered. Entries that carry it are still shown.",
    "„{about}“ gibt es nicht mehr zur Auswahl. Einträge damit werden weiter gezeigt.",
    "« {about} » n’est plus proposé. Les entrées concernées restent affichées.",
    "«{about}» ya no se ofrece. Los registros que lo llevan se siguen mostrando.",
  ],
  lostWord: [
    "“{about}” is not applied, because this shop does not have it any more.",
    "„{about}“ wirkt nicht mehr, weil es das in diesem Shop nicht mehr gibt.",
    "« {about} » n’est plus appliqué, car cette boutique ne l’a plus.",
    "«{about}» ya no se aplica porque esta tienda ya no lo tiene.",
  ],
  unknown: [
    "left out, because this shop does not have it any more.",
    "fehlt, weil es das in diesem Shop nicht mehr gibt.",
    "absent, car cette boutique ne l’a plus.",
    "falta porque esta tienda ya no lo tiene.",
  ],
  role: [
    "The role this view was shared with is gone or paused. Nobody else sees the view now.",
    "Die Rolle, mit der diese Ansicht geteilt war, gibt es nicht mehr oder sie pausiert. Sonst sieht sie jetzt niemand.",
    "Le rôle avec lequel cette vue était partagée a disparu ou est suspendu. Personne d’autre ne la voit.",
    "El rol con el que se compartía esta vista ya no existe o está pausado. Nadie más la ve ahora.",
  ],
  noAi: [
    "No AI is connected, so a view cannot be described in a sentence right now. Saved views and the editor work without one.",
    "Es ist keine KI verbunden. Eine Ansicht lässt sich deshalb gerade nicht in einem Satz beschreiben. Gespeicherte Ansichten und der Editor brauchen keine.",
    "Aucune IA n’est connectée : une vue ne peut pas être décrite en une phrase pour l’instant. Les vues enregistrées et l’éditeur s’en passent.",
    "No hay ninguna IA conectada, así que ahora no se puede describir una vista en una frase. Las vistas guardadas y el editor funcionan sin ella.",
  ],
  sentenceRight: [
    "Describing a view in a sentence needs the right “{about}”. Saved views and the editor work without it.",
    "Um eine Ansicht in einem Satz zu beschreiben, brauchst du das Recht „{about}“. Gespeicherte Ansichten und der Editor funktionieren ohne.",
    "Décrire une vue en une phrase demande le droit « {about} ». Les vues enregistrées et l’éditeur fonctionnent sans.",
    "Para describir una vista en una frase hace falta el permiso «{about}». Las vistas guardadas y el editor funcionan sin él.",
  ],
} as const satisfies Words;

export type ViewWord = keyof typeof words;
export type ViewReason = keyof typeof reasons;

function useWords() {
  const { locale } = useLocale();
  const index =
    ({ en: 0, de: 1, fr: 2, es: 3 } as const)[locale.slice(0, 2) as "en"] ?? 0;
  const fill = (text: string, values: Record<string, string>) =>
    Object.entries(values).reduce(
      (all, [name, value]) => all.replaceAll(`{${name}}`, value),
      text,
    );
  return { index, fill };
}

/** The words of the views themselves. */
export function useViewText() {
  const { index, fill } = useWords();
  return (key: ViewWord, values: Record<string, string> = {}) =>
    fill(words[key][index], values);
}

/** The words for a lost part. */
export function useLossText() {
  const { index, fill } = useWords();
  return {
    partName: (part: string) => (parts as Words)[part]?.[index] ?? part,
    reason: (key: ViewReason, values: Record<string, string> = {}) =>
      fill(reasons[key][index], values),
    dayName: (day: string) => (days as Words)[day]?.[index] ?? day,
  };
}
