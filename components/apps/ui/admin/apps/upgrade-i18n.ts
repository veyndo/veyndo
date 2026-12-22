/** Upgrade admission vocabulary shared by installed package consent and App Studio. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
const words = {
  diagnostic: [
    "Technical diagnostic",
    "Technische Diagnose",
    "Diagnostic technique",
    "Diagnóstico técnico",
  ],
  title: [
    "Upgrade check",
    "Upgrade-Prüfung",
    "Vérification de mise à jour",
    "Comprobación de actualización",
  ],
  check: [
    "Check before installing",
    "Vor Installation prüfen",
    "Vérifier avant installation",
    "Comprobar antes de instalar",
  ],
  checking: [
    "Checking stored data…",
    "Gespeicherte Daten werden geprüft…",
    "Vérification des données…",
    "Comprobando los datos…",
  ],
  ready: [
    "Ready for installation",
    "Bereit zur Installation",
    "Installation possible",
    "Lista para instalar",
  ],
  blocked: [
    "Resolve this before installing",
    "Vor der Installation beheben",
    "À résoudre avant installation",
    "Resuelve esto antes de instalar",
  ],
  hint: [
    "Checks the actual installer without saving changes. Installation checks the current data again.",
    "Prüft die echte Installation, ohne Änderungen zu speichern. Bei der Installation werden die aktuellen Daten erneut geprüft.",
    "Vérifie l’installation réelle sans enregistrer de modifications. Les données sont vérifiées à nouveau lors de l’installation.",
    "Comprueba la instalación real sin guardar cambios. Los datos se comprueban otra vez al instalar.",
  ],
  migration: [
    "Data migration required",
    "Datenmigration erforderlich",
    "Migration des données nécessaire",
    "Se requiere migración de datos",
  ],
  steps: [
    "Declared migration steps",
    "Definierte Migrationsschritte",
    "Étapes de migration déclarées",
    "Pasos de migración declarados",
  ],
  records: [
    "Stored records",
    "Gespeicherte Datensätze",
    "Enregistrements existants",
    "Registros guardados",
  ],
  refused: [
    "What would stop working",
    "Was nicht mehr funktionieren würde",
    "Ce qui ne fonctionnerait plus",
    "Lo que dejaría de funcionar",
  ],
  announced: [
    "Changed by the new major version",
    "Durch die neue Hauptversion geändert",
    "Modifié par la nouvelle version majeure",
    "Cambios de la nueva versión principal",
  ],
  announcedHint: [
    "Check flows, agents and other apps that use these functions before you install.",
    "Prüfe vor der Installation Flows, Agenten und andere Apps, die diese Funktionen nutzen.",
    "Avant l’installation, vérifiez les workflows, agents et autres apps qui utilisent ces fonctions.",
    "Antes de instalar, revisa los flujos, agentes y otras apps que usan estas funciones.",
  ],
  usedBy: [
    "used by {app}",
    "genutzt von {app}",
    "utilisé par {app}",
    "utilizado por {app}",
  ],
  any: ["any value", "beliebig", "toute valeur", "cualquier valor"],
};
/** What each broken rule means for whoever uses the operation; the server names the rules. */
const breaks = {
  capability_removed: [
    "This function is removed.",
    "Diese Funktion entfällt.",
    "Cette fonction est supprimée.",
    "Esta función se elimina.",
  ],
  input_required: [
    "{subject} becomes a required input.",
    "{subject} wird zur Pflichtangabe.",
    "{subject} devient une donnée obligatoire.",
    "{subject} pasa a ser un dato obligatorio.",
  ],
  output_optional: [
    "{subject} is no longer always returned.",
    "{subject} wird nicht mehr in jedem Fall geliefert.",
    "{subject} n’est plus toujours renvoyé.",
    "{subject} ya no se devuelve siempre.",
  ],
  field_removed: [
    "{subject} is removed.",
    "{subject} entfällt.",
    "{subject} est supprimé.",
    "{subject} se elimina.",
  ],
  type_changed: [
    "{subject} changes its type from {from} to {to}.",
    "{subject} ändert den Typ von {from} zu {to}.",
    "{subject} change de type : {from} devient {to}.",
    "{subject} cambia de tipo: de {from} a {to}.",
  ],
  unit_changed: [
    "{subject} changes its unit from {from} to {to}.",
    "{subject} ändert die Einheit von {from} zu {to}.",
    "{subject} change d’unité : {from} devient {to}.",
    "{subject} cambia de unidad: de {from} a {to}.",
  ],
  values_narrowed: [
    "{subject} accepts fewer values: {from} → {to}.",
    "{subject} akzeptiert weniger Werte: {from} → {to}.",
    "{subject} accepte moins de valeurs : {from} → {to}.",
    "{subject} acepta menos valores: {from} → {to}.",
  ],
  values_widened: [
    "{subject} can return new values: {from} → {to}.",
    "{subject} kann neue Werte liefern: {from} → {to}.",
    "{subject} peut renvoyer de nouvelles valeurs : {from} → {to}.",
    "{subject} puede devolver valores nuevos: {from} → {to}.",
  ],
  limit_tightened: [
    "{subject} has a stricter limit: {from} → {to}.",
    "{subject} hat eine engere Grenze: {from} → {to}.",
    "{subject} a une limite plus stricte : {from} → {to}.",
    "{subject} tiene un límite más estricto: {from} → {to}.",
  ],
  limit_loosened: [
    "{subject} can exceed its former limit: {from} → {to}.",
    "{subject} kann die bisherige Grenze überschreiten: {from} → {to}.",
    "{subject} peut dépasser l’ancienne limite : {from} → {to}.",
    "{subject} puede superar el límite anterior: {from} → {to}.",
  ],
  extra_input_refused: [
    "{subject} no longer accepts additional fields.",
    "{subject} akzeptiert keine zusätzlichen Felder mehr.",
    "{subject} n’accepte plus de champs supplémentaires.",
    "{subject} ya no acepta campos adicionales.",
  ],
  initial_state_changed: [
    "The process starts with {to} instead of {from}.",
    "Der Ablauf beginnt mit {to} statt mit {from}.",
    "Le processus commence par {to} au lieu de {from}.",
    "El proceso empieza con {to} en lugar de {from}.",
  ],
  state_removed: [
    "The state {subject} is removed.",
    "Der Status {subject} entfällt.",
    "L’état {subject} est supprimé.",
    "Se elimina el estado {subject}.",
  ],
  transition_removed: [
    "The step {subject} is removed.",
    "Der Schritt {subject} entfällt.",
    "L’étape {subject} est supprimée.",
    "Se elimina el paso {subject}.",
  ],
  transition_target_changed: [
    "The step {subject} leads to {to} instead of {from}.",
    "Der Schritt {subject} führt zu {to} statt zu {from}.",
    "L’étape {subject} mène à {to} au lieu de {from}.",
    "El paso {subject} lleva a {to} en lugar de {from}.",
  ],
  transition_source_removed: [
    "The step {subject} is no longer possible from {from}.",
    "Der Schritt {subject} ist ab {from} nicht mehr möglich.",
    "L’étape {subject} n’est plus possible depuis {from}.",
    "El paso {subject} ya no es posible desde {from}.",
  ],
  approval_added: [
    "{subject} now needs an approval.",
    "{subject} braucht jetzt eine Freigabe.",
    "{subject} nécessite désormais une approbation.",
    "{subject} necesita ahora una aprobación.",
  ],
  approval_removed: [
    "{subject} runs without the approval it needed before.",
    "{subject} läuft ohne die bisher nötige Freigabe.",
    "{subject} s’exécute sans l’approbation requise jusqu’ici.",
    "{subject} se ejecuta sin la aprobación que necesitaba.",
  ],
  permission_added: [
    "The permission {subject} is now required.",
    "Das Recht {subject} ist jetzt erforderlich.",
    "Le droit {subject} est désormais requis.",
    "Ahora se necesita el permiso {subject}.",
  ],
  channel_removed: [
    "The app no longer appears here: {subject}.",
    "Die App erscheint hier nicht mehr: {subject}.",
    "L’app n’apparaît plus ici : {subject}.",
    "La app ya no aparece aquí: {subject}.",
  ],
};
export type UpgradeBreak = {
  /** The operation or port that changes. */
  capability: string;
  /** The app that uses the port; none for the package's own operations. */
  consumer: string | null;
  kind: string;
  subject: string;
  from: string | null;
  to: string | null;
  reason: string;
  fromVersion: string;
  toVersion: string;
  announced: boolean;
};
const fill = (text: string, values: Record<string, string>) =>
  text.replace(/\{(\w+)\}/g, (all, name: string) => values[name] ?? all);
export function useUpgradeText() {
  const { locale } = useLocale();
  const index = Math.max(
    0,
    ["en-GB", "de-DE", "fr-FR", "es-ES"].indexOf(locale),
  );
  const t = (key: keyof typeof words, values: Record<string, string> = {}) =>
    fill(words[key][index], values);
  /** One difference in the reader's language; a rule this Studio does not know keeps the server's sentence. */
  const explain = (b: UpgradeBreak) => {
    const text = Object.entries(breaks).find(([kind]) => kind === b.kind)?.[1];
    const value = (v: string | null) => (!v || v === "*" ? t("any") : v);
    return text
      ? fill(text[index], {
          subject: b.subject,
          from: value(b.from),
          to: value(b.to),
        })
      : b.reason;
  };
  return { t, explain };
}
