/** Four-language vocabulary of the mandates: their terms, the actions they permit and why one permits nothing. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import type { Ended } from "./mandate-model";

type Words = Record<string, readonly [string, string, string, string]>;

const words = {
  title: [
    "Mandates & budgets",
    "Mandate & Budgets",
    "Mandats et budgets",
    "Mandatos y presupuestos",
  ],
  hint: [
    "A mandate says who may spend how much on what, until when, and from which amount another person approves. It also holds for the agents and keys of that person.",
    "Ein Mandat legt fest, wer wie viel wofür und bis wann ausgeben darf und ab welchem Betrag eine andere Person zustimmt. Es gilt auch für die Agenten und Schlüssel dieser Person.",
    "Un mandat fixe qui peut dépenser combien, pour quoi, jusqu’à quand, et à partir de quel montant une autre personne approuve. Il vaut aussi pour les agents et les clés de cette personne.",
    "Un mandato fija quién puede gastar cuánto, en qué y hasta cuándo, y a partir de qué importe aprueba otra persona. También vale para los agentes y las claves de esa persona.",
  ],
  create: [
    "Give a mandate",
    "Mandat erteilen",
    "Donner un mandat",
    "Dar un mandato",
  ],
  editTitle: [
    "Change the mandate",
    "Mandat ändern",
    "Modifier le mandat",
    "Cambiar el mandato",
  ],
  all: [
    "All mandates",
    "Alle Mandate",
    "Tous les mandats",
    "Todos los mandatos",
  ],
  empty: [
    "Nobody holds a mandate yet",
    "Noch hat niemand ein Mandat",
    "Personne n’a encore de mandat",
    "Todavía nadie tiene un mandato",
  ],
  emptyHint: [
    "Without a mandate, a person acts on the rights of their role alone and no amount is counted.",
    "Ohne Mandat handelt eine Person allein nach den Rechten ihrer Rolle, und kein Betrag wird gezählt.",
    "Sans mandat, une personne agit selon les seuls droits de son rôle et aucun montant n’est compté.",
    "Sin mandato, una persona actúa solo con los permisos de su rol y no se cuenta ningún importe.",
  ],
  loading: [
    "Mandates are loading",
    "Mandate werden geladen",
    "Chargement des mandats",
    "Cargando los mandatos",
  ],
  failed: [
    "The mandates could not be loaded.",
    "Die Mandate konnten nicht geladen werden.",
    "Les mandats n’ont pas pu être chargés.",
    "No se pudieron cargar los mandatos.",
  ],
  retry: ["Try again", "Erneut versuchen", "Réessayer", "Reintentar"],
  more: ["Show more", "Mehr anzeigen", "Afficher plus", "Mostrar más"],
  you: ["{name} (you)", "{name} (du)", "{name} (vous)", "{name} (tú)"],
  access: [
    "Access without a person",
    "Zugang ohne Person",
    "Accès sans personne",
    "Acceso sin persona",
  ],
  resting: [
    "{name} (inactive)",
    "{name} (inaktiv)",
    "{name} (inactif)",
    "{name} (inactivo)",
  ],
  holder: ["Who", "Wer", "Qui", "Quién"],
  holderHint: [
    "A mandate stays with this person. Give a new one to somebody else.",
    "Ein Mandat bleibt bei dieser Person. Erteile einer anderen ein neues.",
    "Un mandat reste attaché à cette personne. Donnez-en un nouveau à une autre.",
    "Un mandato se queda con esta persona. Da uno nuevo a otra.",
  ],
  choose: [
    "Choose a person",
    "Person auswählen",
    "Choisir une personne",
    "Elegir una persona",
  ],
  chooseMissing: [
    "Choose who gets the mandate.",
    "Wähle, wer das Mandat bekommt.",
    "Choisissez qui reçoit le mandat.",
    "Elige quién recibe el mandato.",
  ],
  actions: ["What for", "Wofür", "Pour quoi", "Para qué"],
  everything: [
    "Everything, also what a later version adds",
    "Alles, auch was eine spätere Version hinzufügt",
    "Tout, y compris ce qu’ajoutera une version ultérieure",
    "Todo, también lo que añada una versión posterior",
  ],
  money: [
    "Binds money and counts against the limit",
    "Bindet Geld und zählt gegen die Grenze",
    "Engage de l’argent et compte dans la limite",
    "Compromete dinero y cuenta para el límite",
  ],
  noMoney: [
    "Binds no money",
    "Bindet kein Geld",
    "N’engage pas d’argent",
    "No compromete dinero",
  ],
  actionsMissing: [
    "Choose at least one action.",
    "Wähle mindestens eine Handlung.",
    "Choisissez au moins une action.",
    "Elige al menos una acción.",
  ],
  limit: [
    "Limit in total",
    "Grenze insgesamt",
    "Limite au total",
    "Límite en total",
  ],
  limitHint: [
    "Counts everything together until you raise it. Leave it empty for no limit.",
    "Zählt alles zusammen, bis du sie erhöhst. Leer heißt: keine Grenze.",
    "Compte l’ensemble jusqu’à ce que vous l’augmentiez. Vide : aucune limite.",
    "Cuenta todo junto hasta que lo subas. Vacío: sin límite.",
  ],
  currency: ["Currency", "Währung", "Devise", "Moneda"],
  approvalAbove: [
    "Another person approves above",
    "Zustimmung einer anderen Person über",
    "Approbation d’une autre personne au-delà de",
    "Aprueba otra persona por encima de",
  ],
  approvalHint: [
    "Holds for a single action. Leave it empty if nobody has to approve.",
    "Gilt für eine einzelne Handlung. Leer heißt: Niemand muss zustimmen.",
    "Vaut pour une seule action. Vide : aucune approbation nécessaire.",
    "Vale para una sola acción. Vacío: nadie tiene que aprobar.",
  ],
  approvalAnyCurrency: [
    "Without a limit, this amount counts alike in every currency.",
    "Ohne Grenze zählt dieser Betrag in jeder Währung gleich.",
    "Sans limite, ce montant compte de la même façon dans toutes les devises.",
    "Sin límite, este importe cuenta igual en todas las monedas.",
  ],
  amountWrong: [
    "Enter an amount with at most the decimals of the currency.",
    "Gib einen Betrag mit höchstens so vielen Nachkommastellen ein, wie die Währung hat.",
    "Saisissez un montant avec au plus les décimales de la devise.",
    "Introduce un importe con los decimales de la moneda como máximo.",
  ],
  until: ["Until", "Bis", "Jusqu’au", "Hasta"],
  untilHint: [
    "Leave it empty for no end.",
    "Leer heißt: ohne Ende.",
    "Vide : sans fin.",
    "Vacío: sin fin.",
  ],
  origin: [
    "Within the mandate of",
    "Innerhalb des Mandats von",
    "Dans le cadre du mandat de",
    "Dentro del mandato de",
  ],
  originHint: [
    "What is spent here then counts there as well, and it ends together with that one.",
    "Was hier ausgegeben wird, zählt dann auch dort, und es endet zusammen mit jenem.",
    "Ce qui est dépensé ici compte alors aussi là-bas, et il prend fin avec lui.",
    "Lo que se gasta aquí cuenta entonces también allí, y termina junto con aquel.",
  ],
  originNamed: [
    "{name}: {limit}",
    "{name}: {limit}",
    "{name} : {limit}",
    "{name}: {limit}",
  ],
  noOrigin: [
    "No other mandate",
    "Kein anderes Mandat",
    "Aucun autre mandat",
    "Ningún otro mandato",
  ],
  active: [
    "The mandate is in force",
    "Das Mandat gilt",
    "Le mandat est en vigueur",
    "El mandato está en vigor",
  ],
  state: ["In force", "Gültig", "En vigueur", "En vigor"],
  yes: ["Yes", "Ja", "Oui", "Sí"],
  no: ["No", "Nein", "Non", "No"],
  noLimit: ["No limit", "Keine Grenze", "Aucune limite", "Sin límite"],
  noApproval: [
    "Nobody has to approve",
    "Niemand muss zustimmen",
    "Aucune approbation nécessaire",
    "Nadie tiene que aprobar",
  ],
  noEnd: ["No end", "Ohne Ende", "Sans fin", "Sin fin"],
  used: [
    "Used {used} of {limit}, {left} left",
    "{used} von {limit} genutzt, {left} frei",
    "{used} utilisés sur {limit}, {left} restants",
    "{used} de {limit} usados, quedan {left}",
  ],
  usedOpen: [
    "Used {used}, no limit of its own",
    "{used} genutzt, keine eigene Grenze",
    "{used} utilisés, sans limite propre",
    "{used} usados, sin límite propio",
  ],
  leftUnder: [
    "{left} left under the mandate it rests on",
    "{left} frei unter dem Mandat, in dem es steht",
    "{left} restants dans le mandat dont il dépend",
    "quedan {left} en el mandato del que depende",
  ],
  approvedBy: [
    "Above {amount}: {people}",
    "Über {amount}: {people}",
    "Au-delà de {amount} : {people}",
    "Por encima de {amount}: {people}",
  ],
  noApprover: [
    "Nobody can approve right now. Give another person a mandate for approvals; their role also needs the right “{right}”.",
    "Zurzeit kann niemand zustimmen. Gib einer anderen Person ein Mandat für Zustimmungen; ihre Rolle braucht außerdem das Recht „{right}“.",
    "Personne ne peut approuver pour le moment. Donnez à une autre personne un mandat pour les approbations ; son rôle doit aussi avoir le droit « {right} ».",
    "Ahora nadie puede aprobar. Da a otra persona un mandato para aprobaciones; su rol necesita además el permiso «{right}».",
  ],
  uses: [
    "What it was used for",
    "Wofür es genutzt wurde",
    "À quoi il a servi",
    "Para qué se usó",
  ],
  noUses: [
    "Nothing has been spent yet.",
    "Noch wurde nichts ausgegeben.",
    "Rien n’a encore été dépensé.",
    "Todavía no se ha gastado nada.",
  ],
  when: ["When", "Wann", "Quand", "Cuándo"],
  subject: ["About", "Worum", "Objet", "Sobre qué"],
  amount: ["Amount", "Betrag", "Montant", "Importe"],
  usedBy: ["Used by", "Genutzt von", "Utilisé par", "Usado por"],
  approvedWith: [
    "Approved by",
    "Zugestimmt von",
    "Approuvé par",
    "Aprobado por",
  ],
  edit: ["Change", "Ändern", "Modifier", "Cambiar"],
  review: [
    "Check the change",
    "Änderung prüfen",
    "Vérifier la modification",
    "Revisar el cambio",
  ],
  reviewNew: [
    "Check the mandate",
    "Mandat prüfen",
    "Vérifier le mandat",
    "Revisar el mandato",
  ],
  reviewHint: [
    "Nothing is saved yet.",
    "Noch ist nichts gespeichert.",
    "Rien n’est encore enregistré.",
    "Todavía no se ha guardado nada.",
  ],
  term: ["Term", "Punkt", "Point", "Punto"],
  before: ["So far", "Bisher", "Jusqu’ici", "Hasta ahora"],
  after: ["New", "Neu", "Nouveau", "Nuevo"],
  leftNow: [
    "Used so far: {spent}. After the change {left} are left.",
    "Bisher genutzt: {spent}. Nach der Änderung sind {left} frei.",
    "Utilisé jusqu’ici : {spent}. Après la modification, il reste {left}.",
    "Usado hasta ahora: {spent}. Tras el cambio quedan {left}.",
  ],
  leftOpen: [
    "After the change nothing limits the total.",
    "Nach der Änderung begrenzt nichts mehr die Summe.",
    "Après la modification, rien ne limite plus le total.",
    "Tras el cambio nada limita el total.",
  ],
  raises: [
    "This raises what {name} can spend.",
    "Damit kann {name} mehr ausgeben als bisher.",
    "{name} pourra ainsi dépenser plus qu’avant.",
    "Con esto, {name} puede gastar más que antes.",
  ],
  unchanged: [
    "Nothing has changed yet.",
    "Noch hat sich nichts geändert.",
    "Rien n’a encore changé.",
    "Todavía no ha cambiado nada.",
  ],
  save: ["Save", "Speichern", "Enregistrer", "Guardar"],
  cancel: ["Cancel", "Abbrechen", "Annuler", "Cancelar"],
  back: [
    "Back to the form",
    "Zurück zum Formular",
    "Retour au formulaire",
    "Volver al formulario",
  ],
  saveFailed: [
    "The mandate was not saved",
    "Das Mandat wurde nicht gespeichert",
    "Le mandat n’a pas été enregistré",
    "El mandato no se guardó",
  ],
  ownNote: [
    "Your own rights rest on this mandate. You can narrow or end it; another person has to widen it.",
    "Deine eigenen Rechte beruhen auf diesem Mandat. Du kannst es enger fassen oder beenden; erweitern muss es eine andere Person.",
    "Vos propres droits reposent sur ce mandat. Vous pouvez le restreindre ou y mettre fin ; une autre personne doit l’élargir.",
    "Tus propios permisos dependen de este mandato. Puedes limitarlo o terminarlo; ampliarlo le corresponde a otra persona.",
  ],
  ownRefused: [
    "This would give you more rights than you have. Another person has to save it.",
    "Damit hättest du mehr Rechte als bisher. Eine andere Person muss das speichern.",
    "Vous auriez ainsi plus de droits qu’aujourd’hui. Une autre personne doit l’enregistrer.",
    "Así tendrías más permisos que ahora. Tiene que guardarlo otra persona.",
  ],
  stale: [
    "Somebody changed this mandate meanwhile. Load it again and check your change.",
    "Jemand hat dieses Mandat inzwischen geändert. Lade es neu und prüfe deine Änderung.",
    "Ce mandat a été modifié entre-temps. Rechargez-le et vérifiez votre modification.",
    "Alguien ha cambiado este mandato mientras tanto. Vuelve a cargarlo y revisa tu cambio.",
  ],
  reload: ["Load again", "Neu laden", "Recharger", "Volver a cargar"],
} as const satisfies Words;

/** Why a mandate permits nothing now. */
const endings = {
  revoked: ["Ended", "Beendet", "Terminé", "Terminado"],
  expired: ["Expired", "Abgelaufen", "Expiré", "Caducado"],
  holder: [
    "Paused: this person may not act in the shop",
    "Ruht: Diese Person darf im Shop nicht handeln",
    "En pause : cette personne ne peut pas agir dans la boutique",
    "En pausa: esta persona no puede actuar en la tienda",
  ],
  origin: [
    "Paused: the mandate it rests on is not in force",
    "Ruht: Das Mandat, in dem es steht, gilt nicht",
    "En pause : le mandat dont il dépend n’est pas en vigueur",
    "En pausa: el mandato del que depende no está en vigor",
  ],
} as const satisfies Words;

/** The actions a mandate can permit, by the verb of the server. */
const verbs = {
  commit_agreement: [
    "Make a quote binding",
    "Ein Angebot verbindlich machen",
    "Rendre une offre ferme",
    "Hacer vinculante una oferta",
  ],
  propose_amendment: [
    "Propose a change to an agreement",
    "Eine Vertragsänderung vorschlagen",
    "Proposer une modification de contrat",
    "Proponer un cambio de contrato",
  ],
  accept_amendment: [
    "Accept a change to an agreement",
    "Eine Vertragsänderung annehmen",
    "Accepter une modification de contrat",
    "Aceptar un cambio de contrato",
  ],
  submit_attestation: [
    "Confirm a delivery or service and start its payment",
    "Eine Leistung bestätigen und ihre Zahlung auslösen",
    "Confirmer une prestation et déclencher son paiement",
    "Confirmar una prestación e iniciar su pago",
  ],
  close_billing_period: [
    "Bill a metered period",
    "Eine Verbrauchsperiode abrechnen",
    "Facturer une période de consommation",
    "Facturar un periodo de consumo",
  ],
  request_quote: [
    "Ask for a quote",
    "Ein Angebot einholen",
    "Demander une offre",
    "Pedir una oferta",
  ],
  reserve_allocation: [
    "Hold capacity for a while",
    "Kapazität vorläufig halten",
    "Retenir une capacité un moment",
    "Retener capacidad un tiempo",
  ],
  record_meter_reading: [
    "Record usage",
    "Verbrauch erfassen",
    "Enregistrer une consommation",
    "Registrar consumo",
  ],
  approve_mandate_action: [
    "Approve what other people want to spend",
    "Ausgaben anderer Personen zustimmen",
    "Approuver les dépenses d’autres personnes",
    "Aprobar gastos de otras personas",
  ],
  reconcile_effect: [
    "Clear up the outcome of a payment",
    "Den Ausgang einer Zahlung klären",
    "Clarifier l’issue d’un paiement",
    "Aclarar el resultado de un pago",
  ],
  start_experiment: [
    "Start an experiment",
    "Ein Experiment starten",
    "Lancer une expérience",
    "Iniciar un experimento",
  ],
  publish_experiment: [
    "Publish what an experiment proved",
    "Das Ergebnis eines Experiments veröffentlichen",
    "Publier le résultat d’une expérience",
    "Publicar el resultado de un experimento",
  ],
  discover_offers: [
    "See offers",
    "Angebote ansehen",
    "Voir les offres",
    "Ver ofertas",
  ],
  inspect_action_space: [
    "See the next possible steps",
    "Mögliche nächste Schritte ansehen",
    "Voir les prochaines étapes possibles",
    "Ver los próximos pasos posibles",
  ],
  read_ledger_statement: [
    "Read postings",
    "Buchungen lesen",
    "Lire les écritures",
    "Leer los asientos",
  ],
  inspect_project_lock: [
    "See the installed rules and versions",
    "Installierte Regeln und Versionen ansehen",
    "Voir les règles et versions installées",
    "Ver las reglas y versiones instaladas",
  ],
} as const satisfies Words;

export type MandateWord = keyof typeof words;

/** The words of the mandates in the language of the interface. */
export function useMandateText() {
  const { locale } = useLocale();
  const index =
    ({ en: 0, de: 1, fr: 2, es: 3 } as const)[locale.slice(0, 2) as "en"] ?? 0;
  return {
    m: (key: MandateWord, values: Record<string, string> = {}) =>
      Object.entries(values).reduce(
        (all, [name, value]) => all.replaceAll(`{${name}}`, value),
        words[key][index] as string,
      ),
    ending: (ended: Ended) => endings[ended][index],
    /** An action of a later server release keeps its own name. */
    verbName: (verb: string) => (verbs as Words)[verb]?.[index] ?? verb,
  };
}
