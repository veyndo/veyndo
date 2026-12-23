/** Vocabulary for experiment suggestions and automation in EN/DE/FR/ES; figures are parameters. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
const words = {
  suggestTitle: [
    "Suggest an experiment",
    "Experiment vorschlagen",
    "Proposer une expérience",
    "Proponer un experimento",
  ],
  suggestIntro: [
    "Counts what your shop observed in the last 30 days and prefills the form when an experiment could answer it. Nothing is saved until you register the experiment.",
    "Zählt, was dein Shop in den letzten 30 Tagen beobachtet hat, und füllt das Formular aus, wenn ein Experiment darauf antworten kann. Gespeichert wird erst, wenn du das Experiment registrierst.",
    "Compte ce que votre boutique a observé sur 30 jours et préremplit le formulaire si une expérience peut y répondre. Rien n’est enregistré avant que vous n’enregistriez l’expérience.",
    "Cuenta lo que tu tienda observó en los últimos 30 días y rellena el formulario si un experimento puede responderlo. No se guarda nada hasta que registres el experimento.",
  ],
  suggestButton: [
    "Suggest from shop figures",
    "Aus Shop-Zahlen vorschlagen",
    "Proposer à partir des chiffres",
    "Proponer con las cifras de la tienda",
  ],
  suggestBasis: [
    "Basis: {count} live payments in 30 days, 95 % of them up to {amount}. Current layout mode: {mode}.",
    "Grundlage: {count} echte Zahlungen in 30 Tagen, 95 % davon bis {amount}. Aktueller Layout-Modus: {mode}.",
    "Base : {count} paiements réels en 30 jours, 95 % jusqu’à {amount}. Mode de mise en page actuel : {mode}.",
    "Base: {count} pagos reales en 30 días, el 95 % hasta {amount}. Modo de diseño actual: {mode}.",
  ],
  suggestUsed: [
    "The form below is prefilled. Check it, then register.",
    "Das Formular unten ist vorausgefüllt. Prüfe es und registriere dann.",
    "Le formulaire ci-dessous est prérempli. Vérifiez-le, puis enregistrez.",
    "El formulario de abajo está relleno. Revísalo y regístralo.",
  ],
  suggestedName: [
    "Layout comparison",
    "Layout-Vergleich",
    "Comparaison de mises en page",
    "Comparación de diseños",
  ],
  warnNoLivePayments: [
    "Your shop has no live payments in the last 30 days. An experiment would run, but its readout would stay empty because only real payments count.",
    "Dein Shop hat in den letzten 30 Tagen keine echten Zahlungen. Ein Experiment würde laufen, seine Auswertung bliebe aber leer, weil nur echte Zahlungen zählen.",
    "Votre boutique n’a aucun paiement réel sur 30 jours. L’expérience tournerait, mais son résultat resterait vide car seuls les paiements réels comptent.",
    "Tu tienda no tiene pagos reales en los últimos 30 días. El experimento se ejecutaría, pero su resultado quedaría vacío porque solo cuentan los pagos reales.",
  ],
  warnLowVolume: [
    "Fewer than 200 live payments in 30 days. Each layout needs at least 100 participants, so the result may stay undecided.",
    "Weniger als 200 echte Zahlungen in 30 Tagen. Jedes Layout braucht mindestens 100 Teilnehmer, das Ergebnis kann daher offen bleiben.",
    "Moins de 200 paiements réels en 30 jours. Chaque mise en page exige au moins 100 participants ; le résultat peut rester indécis.",
    "Menos de 200 pagos reales en 30 días. Cada diseño necesita al menos 100 participantes, así que el resultado puede quedar sin decidir.",
  ],
  warnAlreadyRunning: [
    "An experiment is already running in this sales channel. A second one can only start after it ends.",
    "In diesem Verkaufskanal läuft bereits ein Experiment. Ein zweites kann erst danach starten.",
    "Une expérience est déjà en cours dans ce canal. Une seconde ne peut démarrer qu’après.",
    "Ya hay un experimento en marcha en este canal. Otro solo puede empezar después.",
  ],
  autoFinish: [
    "Finish and read out by itself",
    "Von selbst abschließen und auswerten",
    "Clôturer et analyser automatiquement",
    "Finalizar y evaluar por sí solo",
  ],
  autoFinishHint: [
    "After you start it, the experiment ends at its horizon and the final readout is saved after the settlement period, without further clicks.",
    "Nach deinem Start endet das Experiment zum festgelegten Zeitpunkt, und die Endauswertung wird nach der Abrechnungsfrist gespeichert, ohne weitere Klicks.",
    "Après votre démarrage, l’expérience se termine à l’échéance et le résultat final est enregistré après le délai de règlement, sans autre clic.",
    "Tras iniciarlo, el experimento termina en su plazo y el resultado final se guarda tras el periodo de liquidación, sin más clics.",
  ],
  autoApply: [
    "Adopt a proved layout by itself",
    "Bewiesenes Layout von selbst übernehmen",
    "Adopter automatiquement une mise en page prouvée",
    "Adoptar por sí solo un diseño demostrado",
  ],
  autoApplyHint: [
    "Needs a goal. Only if the final readout proves an uplift and the goal’s budget covers it, the tested layout becomes the fixed layout of the shop and is watched. Otherwise the shop stays as it is.",
    "Braucht ein Ziel. Nur wenn die Endauswertung einen Zuwachs beweist und das Budget des Ziels reicht, wird das getestete Layout zum festen Layout des Shops und danach beobachtet. Sonst bleibt der Shop, wie er ist.",
    "Nécessite un objectif. Seulement si le résultat final prouve un gain et si le budget de l’objectif suffit, la mise en page testée devient celle de la boutique, puis elle est surveillée. Sinon rien ne change.",
    "Necesita un objetivo. Solo si el resultado final demuestra una mejora y el presupuesto del objetivo alcanza, el diseño probado pasa a ser el de la tienda y después se vigila. Si no, la tienda queda como está.",
  ],
  badgeAuto: [
    "Runs by itself",
    "Läuft von selbst",
    "Automatique",
    "Funciona solo",
  ],
  badgeApply: [
    "Adopts a proved layout",
    "Übernimmt bewiesenes Layout",
    "Adopte une mise en page prouvée",
    "Adopta un diseño demostrado",
  ],
  decisionPublished: [
    "Decided by itself: the tested layout was adopted.",
    "Von selbst entschieden: Das getestete Layout wurde übernommen.",
    "Décidé automatiquement : la mise en page testée a été adoptée.",
    "Decidido por sí solo: se adoptó el diseño probado.",
  ],
  decisionKept: [
    "Decided by itself: no proved uplift, the shop stays as it was.",
    "Von selbst entschieden: kein bewiesener Zuwachs, der Shop bleibt, wie er war.",
    "Décidé automatiquement : aucun gain prouvé, la boutique reste inchangée.",
    "Decidido por sí solo: sin mejora demostrada, la tienda queda como estaba.",
  ],
} as const;
export type ExperimentAutomationWord = keyof typeof words;
export function useExperimentAutomationText() {
  const { locale } = useLocale();
  const index =
    ({ en: 0, de: 1, fr: 2, es: 3 } as Record<string, number>)[
      locale.slice(0, 2)
    ] ?? 0;
  return (
    key: ExperimentAutomationWord,
    values: Record<string, string | number> = {},
  ) =>
    Object.entries(values).reduce<string>(
      (text, [name, value]) => text.replace(`{${name}}`, String(value)),
      words[key][index],
    );
}
