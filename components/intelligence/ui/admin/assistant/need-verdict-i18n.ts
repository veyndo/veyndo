/** Typed vocabulary of verdicts, their next steps, development runs and what both cost, in all four interface languages. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
const words = {
  title: ["Verdict", "Ergebnis", "Verdict", "Resultado"],
  kind_use: [
    "Use what exists",
    "Vorhandenes verwenden",
    "Utiliser l’existant",
    "Usar lo existente",
  ],
  kind_combine: [
    "Combine what exists",
    "Vorhandenes kombinieren",
    "Combiner l’existant",
    "Combinar lo existente",
  ],
  kind_install: [
    "Install an app",
    "App installieren",
    "Installer une application",
    "Instalar una aplicación",
  ],
  kind_reuse: [
    "Take over from another shop",
    "Von einem anderen Shop übernehmen",
    "Reprendre d’une autre boutique",
    "Adoptar de otra tienda",
  ],
  kind_build: [
    "Build an extension",
    "Erweiterung bauen",
    "Développer une extension",
    "Desarrollar una extensión",
  ],
  kind_refuse: ["Not done", "Abgelehnt", "Refusé", "Rechazado"],
  refusal_notPossible: [
    "Neither the shop nor an extension can do this.",
    "Weder der Shop noch eine Erweiterung kann das leisten.",
    "Ni la boutique ni une extension ne peut le faire.",
    "Ni la tienda ni una extensión pueden hacerlo.",
  ],
  refusal_missingRight: [
    "Your account lacks a right this needs. Ask an administrator.",
    "Deinem Konto fehlt ein nötiges Recht. Wende dich an einen Administrator.",
    "Votre compte ne dispose pas du droit nécessaire. Contactez un administrateur.",
    "A tu cuenta le falta un permiso necesario. Consulta a un administrador.",
  ],
  refusal_unsafe: [
    "This would break a guardrail or put the shop at risk.",
    "Das würde eine Leitplanke verletzen oder den Shop gefährden.",
    "Cela enfreindrait une règle de sécurité ou mettrait la boutique en danger.",
    "Esto infringiría una regla de seguridad o pondría la tienda en riesgo.",
  ],
  refusal_unclear: [
    "Describe what should happen, and when.",
    "Beschreibe genauer, was wann passieren soll.",
    "Précisez ce qui doit se passer, et quand.",
    "Describe con más detalle qué debe ocurrir y cuándo.",
  ],
  refusal_outOfScope: [
    "This is not work of this shop.",
    "Das gehört nicht zu den Aufgaben dieses Shops.",
    "Cela ne relève pas de cette boutique.",
    "Esto no corresponde a esta tienda.",
  ],
  reason: [
    "Reason given by the model",
    "Begründung des Modells",
    "Raison donnée par le modèle",
    "Motivo indicado por el modelo",
  ],
  derived: [
    "Read from the proposed changes",
    "Aus den vorgeschlagenen Änderungen abgeleitet",
    "Déduit des modifications proposées",
    "Deducido de los cambios propuestos",
  ],
  entries: ["Based on", "Stützt sich auf", "Repose sur", "Se basa en"],
  availability_native: [
    "Part of the shop",
    "Teil des Shops",
    "Intégré à la boutique",
    "Parte de la tienda",
  ],
  availability_active: ["Active app", "Aktive App", "Active", "Activa"],
  availability_inactive: [
    "Switched off",
    "Ausgeschaltet",
    "Désactivée",
    "Desactivada",
  ],
  availability_installable: [
    "Can be installed",
    "Installierbar",
    "Installable",
    "Instalable",
  ],
  availability_shared: [
    "Offered by another shop",
    "Von einem anderen Shop angeboten",
    "Proposé par une autre boutique",
    "Ofrecido por otra tienda",
  ],
  brief: [
    "Development brief for {app}",
    "Entwicklungsauftrag für {app}",
    "Cahier des charges de {app}",
    "Encargo de desarrollo para {app}",
  ],
  step: ["Next step", "Nächster Schritt", "Étape suivante", "Siguiente paso"],
  step_review: [
    "Review the proposed changes below",
    "Vorgeschlagene Änderungen unten prüfen",
    "Vérifier les modifications proposées ci-dessous",
    "Revisar abajo los cambios propuestos",
  ],
  step_open: ["Open {area}", "{area} öffnen", "Ouvrir {area}", "Abrir {area}"],
  step_workspace: [
    "Repeat this in a private workspace, where the draft can be prepared",
    "In einer privaten Arbeitsumgebung wiederholen; dort kann der Entwurf entstehen",
    "Répéter dans un espace privé, où le brouillon peut être préparé",
    "Repetirlo en un espacio privado, donde se puede preparar el borrador",
  ],
  step_install: [
    "Review the installation of {app}",
    "Installation von {app} prüfen",
    "Vérifier l’installation de {app}",
    "Revisar la instalación de {app}",
  ],
  step_reuse: [
    "Look at the offer and take over a private copy",
    "Angebot ansehen und eine private Kopie übernehmen",
    "Examiner l’offre et en reprendre une copie privée",
    "Examinar la oferta y adoptar una copia privada",
  ],
  step_activate: [
    "Switch on {app}",
    "{app} einschalten",
    "Activer {app}",
    "Activar {app}",
  ],
  step_develop: [
    "Build {app} in a private workspace",
    "{app} in einer privaten Arbeitsumgebung bauen",
    "Développer {app} dans un espace privé",
    "Desarrollar {app} en un espacio privado",
  ],
  step_none: [
    "Nothing to do",
    "Nichts zu tun",
    "Rien à faire",
    "Nada que hacer",
  ],
  developBoundary: [
    "Each model call counts toward the daily AI limit. The result is a version to review; nothing is staged or released.",
    "Jeder Modellaufruf zählt zum täglichen KI-Limit. Das Ergebnis ist eine Version zur Prüfung; nichts wird bereitgestellt oder veröffentlicht.",
    "Chaque appel de modèle compte dans la limite IA quotidienne. Le résultat est une version à vérifier ; rien n’est déployé ni publié.",
    "Cada llamada al modelo cuenta para el límite diario de IA. El resultado es una versión para revisar; no se despliega ni publica nada.",
  ],
  workspace: [
    "Private workspace",
    "Private Arbeitsumgebung",
    "Espace privé",
    "Espacio privado",
  ],
  createWorkspace: [
    "Create a private workspace first",
    "Zuerst eine private Arbeitsumgebung anlegen",
    "Créer d’abord un espace privé",
    "Crear primero un espacio privado",
  ],
  openWorkspaces: [
    "Open private workspaces",
    "Private Arbeitsumgebungen öffnen",
    "Ouvrir les espaces privés",
    "Abrir los espacios privados",
  ],
  developDenied: [
    "Building needs the right to manage extensions.",
    "Zum Bauen ist das Recht nötig, Erweiterungen zu verwalten.",
    "Le développement nécessite le droit de gérer les extensions.",
    "Para desarrollar se necesita el permiso de gestionar extensiones.",
  ],
  cost: [
    "Cost so far: {calls} model calls, {input} input and {output} output tokens",
    "Bisherige Kosten: {calls} Modellaufrufe, {input} Eingabe- und {output} Ausgabe-Token",
    "Coût à ce stade : {calls} appels de modèle, {input} jetons en entrée et {output} en sortie",
    "Coste hasta ahora: {calls} llamadas al modelo, {input} tokens de entrada y {output} de salida",
  ],
  development_active: [
    "Building {app} · progress is saved",
    "{app} wird gebaut · Fortschritt wird gespeichert",
    "Développement de {app} · progression enregistrée",
    "Desarrollando {app} · progreso guardado",
  ],
  development_waiting: [
    "{app} has not been built yet",
    "{app} ist noch nicht gebaut",
    "{app} n’est pas encore développée",
    "{app} aún no se ha desarrollado",
  ],
  development_build: [
    "{app} {version} is ready for review",
    "{app} {version} ist bereit zur Prüfung",
    "{app} {version} est prête à être vérifiée",
    "{app} {version} está lista para revisar",
  ],
  development_exists: [
    "Nothing was built: {entry} already does this",
    "Nichts gebaut: {entry} leistet das bereits",
    "Rien n’a été développé : {entry} le fait déjà",
    "No se ha desarrollado nada: {entry} ya lo hace",
  ],
  development_notPossible: [
    "Nothing was built: this is not possible",
    "Nichts gebaut: Das ist nicht möglich",
    "Rien n’a été développé : ce n’est pas possible",
    "No se ha desarrollado nada: no es posible",
  ],
  development_reverted: [
    "{app} was taken back out of the live shop",
    "{app} wurde aus dem Live-Shop zurückgenommen",
    "{app} a été retirée de la boutique en ligne",
    "{app} se retiró de la tienda en vivo",
  ],
  developmentHint: [
    "The run builds in the private workspace. Staging and release stay separate decisions in App Studio.",
    "Der Auftrag baut in der privaten Arbeitsumgebung. Bereitstellen und Veröffentlichen entscheidest du getrennt im App Studio.",
    "L’exécution développe dans l’espace privé. Le déploiement et la publication restent des décisions distinctes dans App Studio.",
    "La ejecución desarrolla en el espacio privado. Desplegar y publicar siguen siendo decisiones aparte en App Studio.",
  ],
  developmentUncertain: [
    "The build was interrupted before its result was confirmed. Continuing first looks for a version it already saved.",
    "Der Bau wurde unterbrochen, bevor sein Ergebnis bestätigt war. Beim Fortsetzen wird zuerst nach einer bereits gespeicherten Version gesucht.",
    "Le développement a été interrompu avant confirmation. La reprise cherche d’abord une version déjà enregistrée.",
    "El desarrollo se interrumpió antes de confirmar el resultado. Al continuar se busca primero una versión ya guardada.",
  ],
  failedAttempts: [
    "Attempts without a version: {count}",
    "Versuche ohne Version: {count}",
    "Tentatives sans version : {count}",
    "Intentos sin versión: {count}",
  ],
  openBuild: [
    "Review in App Studio",
    "Im App Studio prüfen",
    "Vérifier dans App Studio",
    "Revisar en App Studio",
  ],
  openEntry: [
    "Open apps",
    "Apps öffnen",
    "Ouvrir les applications",
    "Abrir aplicaciones",
  ],
  takeBack: [
    "Take back the released version",
    "Veröffentlichte Version zurücknehmen",
    "Retirer la version publiée",
    "Retirar la versión publicada",
  ],
  restored: [
    "Version {version} runs again, as before this one.",
    "Version {version} läuft wieder, wie vor dieser.",
    "La version {version} est de nouveau active, comme avant celle-ci.",
    "La versión {version} vuelve a estar activa, como antes de esta.",
  ],
  kept_records_need_it: [
    "The earlier version cannot take over the current records, so this one stays. You can switch the app off under Apps.",
    "Die frühere Version kann die aktuellen Datensätze nicht übernehmen, daher bleibt diese. Du kannst die App unter Apps ausschalten.",
    "La version précédente ne peut pas reprendre les enregistrements actuels ; celle-ci reste donc en place. Vous pouvez désactiver l’application dans Applications.",
    "La versión anterior no puede usar los registros actuales, así que esta se mantiene. Puedes desactivar la aplicación en Aplicaciones.",
  ],
  kept_not_released: [
    "This version has not been released, so there is nothing to take back.",
    "Diese Version wurde nicht veröffentlicht; es gibt nichts zurückzunehmen.",
    "Cette version n’a pas été publiée ; il n’y a rien à retirer.",
    "Esta versión no se ha publicado; no hay nada que retirar.",
  ],
  kept_changed_since: [
    "Another version was released since. It stays.",
    "Inzwischen wurde eine andere Version veröffentlicht. Sie bleibt.",
    "Une autre version a été publiée depuis. Elle reste en place.",
    "Desde entonces se publicó otra versión. Se mantiene.",
  ],
  kept_already_off: [
    "The app is already switched off.",
    "Die App ist bereits ausgeschaltet.",
    "L’application est déjà désactivée.",
    "La aplicación ya está desactivada.",
  ],
} as const;
export type NeedVerdictWord = keyof typeof words;
export const needVerdictWords: Record<string, readonly string[]> = words;
export function useNeedVerdictText() {
  const { locale } = useLocale();
  const index =
    ({ en: 0, de: 1, fr: 2, es: 3 } as Record<string, number>)[
      locale.slice(0, 2)
    ] ?? 0;
  const fill = (text: string, values: Record<string, string>) =>
    Object.entries(values).reduce(
      (filled, [key, value]) => filled.replace(`{${key}}`, value),
      text,
    );
  const word = (key: NeedVerdictWord, values: Record<string, string> = {}) =>
    fill(words[key][index], values);
  /** A word for a stable server code, or the code itself when a newer server sends one this interface does not know. */
  const code = (
    prefix: string,
    value: string,
    values: Record<string, string> = {},
  ) =>
    `${prefix}_${value}` in words
      ? word(`${prefix}_${value}` as NeedVerdictWord, values)
      : value;
  const count = (value: number) => new Intl.NumberFormat(locale).format(value);
  return { word, code, count };
}
