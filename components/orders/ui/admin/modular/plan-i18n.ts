/** Four-language vocabulary for why a business model has no plan in this shop, what it cannot offer and which apps it is bound to. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";

type Words = readonly [string, string, string, string];
const words = {
  refused: [
    "This model cannot run in this shop yet",
    "Dieses Modell kann in diesem Shop noch nicht laufen",
    "Ce modèle ne peut pas encore fonctionner dans cette boutique",
    "Este modelo todavía no puede funcionar en esta tienda",
  ],
  requiredBy: [
    "Needed by {capability}.",
    "Benötigt von {capability}.",
    "Nécessaire à {capability}.",
    "Lo necesita {capability}.",
  ],
  notOffered: [
    "Not offered, because nothing in this shop can run it: {operations}",
    "Nicht angeboten, weil in diesem Shop nichts es ausführen kann: {operations}",
    "Non proposé, car rien dans cette boutique ne peut l’exécuter : {operations}",
    "No se ofrece porque nada en esta tienda puede ejecutarlo: {operations}",
  ],
  bindApps: [
    "Apps that belong to this model",
    "Apps, die zu diesem Modell gehören",
    "Apps qui font partie de ce modèle",
    "Apps que forman parte de este modelo",
  ],
  bindAppsHint: [
    "Only the apps you choose here become part of the offer. Other installed apps stay out of it.",
    "Nur die hier gewählten Apps gehören zum Angebot. Andere installierte Apps bleiben draußen.",
    "Seules les apps choisies ici font partie de l’offre. Les autres apps installées en restent exclues.",
    "Solo las apps que elijas aquí forman parte de la oferta. Las demás apps instaladas quedan fuera.",
  ],
  noApps: [
    "No app is installed in this shop.",
    "In diesem Shop ist keine App installiert.",
    "Aucune app n’est installée dans cette boutique.",
    "No hay ninguna app instalada en esta tienda.",
  ],
  appsUnread: [
    "The installed apps could not be read, so none can be chosen.",
    "Die installierten Apps konnten nicht gelesen werden, deshalb ist keine wählbar.",
    "Les apps installées n’ont pas pu être lues ; aucune ne peut être choisie.",
    "No se han podido leer las apps instaladas, por eso no se puede elegir ninguna.",
  ],
  inactiveApp: [
    "{app} (inactive)",
    "{app} (inaktiv)",
    "{app} (inactive)",
    "{app} (inactiva)",
  ],
} as const satisfies Record<string, Words>;

/** The conflict codes of the plan resolver. */
const reasons: Record<string, Words> = {
  missing_capability: [
    "{capability} is not available here. Install or switch on what provides it.",
    "{capability} ist hier nicht verfügbar. Installiere oder aktiviere, was es bereitstellt.",
    "{capability} n’est pas disponible ici. Installez ou activez ce qui le fournit.",
    "{capability} no está disponible aquí. Instala o activa lo que lo proporciona.",
  ],
  version_conflict: [
    "{capability} is available only in a version this model does not accept.",
    "{capability} ist nur in einer Version vorhanden, die dieses Modell nicht akzeptiert.",
    "{capability} n’existe que dans une version que ce modèle n’accepte pas.",
    "{capability} solo está disponible en una versión que este modelo no acepta.",
  ],
  preferred_provider_unavailable: [
    "The chosen provider of {capability} is not available.",
    "Der gewählte Anbieter von {capability} ist nicht verfügbar.",
    "Le fournisseur choisi pour {capability} n’est pas disponible.",
    "El proveedor elegido para {capability} no está disponible.",
  ],
  invalid_version_req: [
    "The version required of {capability} cannot be read.",
    "Die geforderte Version von {capability} ist nicht lesbar.",
    "La version exigée de {capability} est illisible.",
    "No se puede leer la versión exigida de {capability}.",
  ],
  dependency_cycle: [
    "{capability} needs itself through something else.",
    "{capability} benötigt sich über Umwege selbst.",
    "{capability} dépend indirectement de lui-même.",
    "{capability} se necesita a sí mismo de forma indirecta.",
  ],
  ring_violation: [
    "{capability} may not use one of its dependencies.",
    "{capability} darf eine seiner Abhängigkeiten nicht nutzen.",
    "{capability} ne peut pas utiliser l’une de ses dépendances.",
    "{capability} no puede usar una de sus dependencias.",
  ],
  invalid_task_spec: [
    "{capability} describes a step that cannot be shown.",
    "{capability} beschreibt einen Schritt, der sich nicht darstellen lässt.",
    "{capability} décrit une étape qui ne peut pas être affichée.",
    "{capability} describe un paso que no se puede mostrar.",
  ],
  invalid_model: [
    "The model {capability} itself is not valid.",
    "Das Modell {capability} selbst ist nicht gültig.",
    "Le modèle {capability} lui-même n’est pas valide.",
    "El modelo {capability} en sí no es válido.",
  ],
};
const unknownReason: Words = [
  "{capability} prevents this plan.",
  "{capability} verhindert diesen Plan.",
  "{capability} empêche ce plan.",
  "{capability} impide este plan.",
];
const column = { "en-GB": 0, "de-DE": 1, "fr-FR": 2, "es-ES": 3 } as const;
const fill = (text: string, values: Record<string, string>) =>
  Object.entries(values).reduce(
    (filled, [name, value]) => filled.replace(`{${name}}`, value),
    text,
  );

export function usePlanText() {
  const { locale } = useLocale();
  const i = column[locale];
  return {
    locale,
    p: (key: keyof typeof words, values: Record<string, string> = {}) =>
      fill(words[key][i], values),
    reason: (code: string, capability: string) =>
      fill((reasons[code] ?? unknownReason)[i], { capability }),
  };
}
