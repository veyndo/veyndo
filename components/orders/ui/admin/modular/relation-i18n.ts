/** Four-language vocabulary for the relations between the parts of a business model: how each reads as a sentence, what its fields are called and why the shop refuses one. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { measures } from "../../../../../frontend/src/shared/i18n/measures";
import type { ModelRelation, RelationKind } from "./model-relation";

type Words = readonly [string, string, string, string];

const words = {
  heading: [
    "How the parts belong together",
    "Wie die Teile zusammengehören",
    "Comment les parties vont ensemble",
    "Cómo se relacionan las partes",
  ],
  hint: [
    "Without a relation the parts do not wait for each other, and each is booked and ended by itself. What you state here is part of every order.",
    "Ohne Beziehung warten die Teile nicht aufeinander, und jeder wird für sich gebucht und beendet. Was du hier festlegst, gilt in jeder Bestellung.",
    "Sans relation, les parties ne s’attendent pas et chacune est réservée et terminée séparément. Ce que vous indiquez ici vaut pour chaque commande.",
    "Sin relación, las partes no se esperan entre sí y cada una se reserva y termina por separado. Lo que indiques aquí vale en cada pedido.",
  ],
  add: [
    "Add a relation",
    "Beziehung hinzufügen",
    "Ajouter une relation",
    "Añadir una relación",
  ],
  remove: ["Remove", "Entfernen", "Supprimer", "Quitar"],
  removeOne: [
    "Remove: {sentence}",
    "Entfernen: {sentence}",
    "Supprimer : {sentence}",
    "Quitar: {sentence}",
  ],
  first: ["First part", "Erster Teil", "Première partie", "Primera parte"],
  relation: ["Relation", "Beziehung", "Relation", "Relación"],
  second: ["Second part", "Zweiter Teil", "Deuxième partie", "Segunda parte"],
  conditionField: ["Condition", "Bedingung", "Condition", "Condición"],
  resourceField: [
    "Shared booking of",
    "Gemeinsame Buchung von",
    "Réservation commune de",
    "Reserva común de",
  ],
  policyField: [
    "What happens then",
    "Was dann geschieht",
    "Ce qui se passe alors",
    "Qué ocurre entonces",
  ],
  anchorField: ["Moment", "Zeitpunkt", "Moment", "Momento"],
  offsetField: ["Time between", "Abstand", "Écart", "Intervalo"],
  unitField: [
    "Unit of time",
    "Zeiteinheit",
    "Unité de temps",
    "Unidad de tiempo",
  ],
  percentField: [
    "Share in percent",
    "Anteil in Prozent",
    "Part en pourcentage",
    "Parte en porcentaje",
  ],
  sharesField: [
    "Partners who receive a share",
    "Partner, die einen Anteil erhalten",
    "Partenaires qui reçoivent une part",
    "Socios que reciben una parte",
  ],
  minutes: ["Minutes", "Minuten", "Minutes", "Minutos"],
  hours: ["Hours", "Stunden", "Heures", "Horas"],
  days: ["Days", "Tage", "Jours", "Días"],
  carriedOut: [
    "Carried out by this shop",
    "Wird in diesem Shop ausgeführt",
    "Appliqué par cette boutique",
    "Esta tienda lo aplica",
  ],
  refused: ["Not possible", "Nicht möglich", "Impossible", "No es posible"],
  unknown: [
    "Unknown until the part is sold here",
    "Offen, bis der Teil hier verkauft wird",
    "Inconnu tant que la partie n’est pas vendue ici",
    "Se sabrá cuando la parte se venda aquí",
  ],
  checking: [
    "Being checked …",
    "Wird geprüft …",
    "Vérification …",
    "Comprobando …",
  ],
  unread: [
    "The relations could not be checked: {reason}",
    "Die Beziehungen ließen sich nicht prüfen: {reason}",
    "Les relations n’ont pas pu être vérifiées : {reason}",
    "No se pudieron comprobar las relaciones: {reason}",
  ],
  follows: [
    "What follows from this",
    "Was daraus folgt",
    "Ce qui en découle",
    "Lo que se deriva",
  ],
  withdrawn: [
    "{part} is withdrawn as well if {from} is withdrawn before it starts.",
    "{part} wird mit zurückgenommen, wenn {from} vor dem Beginn zurückgenommen wird.",
    "{part} est aussi annulé si {from} est annulé avant de commencer.",
    "{part} también se retira si {from} se retira antes de empezar.",
  ],
  stays: [
    "{part} stays when the time of {from} runs out or its access is taken back by hand.",
    "{part} bleibt, wenn die Zeit von {from} abläuft oder der Zugang von Hand entzogen wird.",
    "{part} reste quand la durée de {from} s’achève ou que l’accès est retiré à la main.",
    "{part} continúa cuando vence el plazo de {from} o se retira el acceso a mano.",
  ],
} as const satisfies Record<string, Words>;

/** The relation between two parts as it is chosen: `[part] [relation] [part]`. */
const kinds: Record<RelationKind, Words> = {
  depends_on: ["comes before", "kommt vor", "vient avant", "va antes que"],
  parallel: [
    "runs side by side with",
    "läuft gleichzeitig mit",
    "avance en parallèle de",
    "va a la vez que",
  ],
  alternative: [
    "is the alternative to",
    "ist die Alternative zu",
    "est l’alternative à",
    "es la alternativa a",
  ],
  conditional: [
    "can add later",
    "bringt später hinzu",
    "peut ajouter plus tard",
    "puede añadir después",
  ],
  shared_resource: [
    "shares its booking with",
    "teilt die Buchung mit",
    "partage sa réservation avec",
    "comparte su reserva con",
  ],
  shared_settlement: [
    "is paid together with",
    "wird bezahlt zusammen mit",
    "est payé avec",
    "se paga junto con",
  ],
  compensates_with: [
    "decides at its end about",
    "bestimmt bei seinem Ende über",
    "décide à sa fin de",
    "decide al terminar sobre",
  ],
  temporal_coupling: [
    "sets the time of",
    "gibt den Zeitpunkt vor für",
    "fixe le moment de",
    "marca el momento de",
  ],
};

const conditions: Record<string, Words> = {
  started: ["started", "begonnen", "commencé", "iniciado"],
  returned: ["returned", "zurückgegeben", "rendu", "devuelto"],
  damaged: ["damaged", "beschädigt", "endommagé", "dañado"],
  fulfilled: ["fulfilled", "erfüllt", "rempli", "cumplido"],
};

/** What becomes of the second part, and the moments its time can depend on. */
const choices: Record<string, Words> = {
  terminate: [
    "The second part ends as well",
    "Der zweite Teil endet mit",
    "La deuxième partie se termine aussi",
    "La segunda parte también termina",
  ],
  cascade: [
    "It ends, and a withdrawal refunds it",
    "Er endet mit, ein Widerruf erstattet ihn",
    "Elle se termine, une rétractation la rembourse",
    "Termina, y un desistimiento la reembolsa",
  ],
  keep: [
    "The second part stays",
    "Der zweite Teil bleibt",
    "La deuxième partie reste",
    "La segunda parte continúa",
  ],
  after_start: [
    "Starts when the first part starts",
    "Beginnt, wenn der erste Teil beginnt",
    "Commence quand la première commence",
    "Empieza cuando empieza la primera",
  ],
  after_completion: [
    "Starts when the first part is completed",
    "Beginnt, wenn der erste Teil abgeschlossen ist",
    "Commence quand la première est achevée",
    "Empieza cuando la primera ha terminado",
  ],
  before_end: [
    "Ends before the agreed end of the first part",
    "Endet vor dem vereinbarten Ende des ersten Teils",
    "Se termine avant la fin convenue de la première",
    "Termina antes del final acordado de la primera",
  ],
};

const sentences = {
  depends_on: [
    "{to} starts after {from} is fulfilled",
    "{to} beginnt, wenn {from} erfüllt ist",
    "{to} commence une fois {from} rempli",
    "{to} empieza cuando se ha cumplido {from}",
  ],
  parallel: [
    "{from} and {to} do not wait for each other",
    "{from} und {to} warten nicht aufeinander",
    "{from} et {to} ne s’attendent pas",
    "{from} y {to} no se esperan entre sí",
  ],
  alternative: [
    "The customer takes either {from} or {to}",
    "Der Kunde nimmt entweder {from} oder {to}",
    "Le client prend soit {from}, soit {to}",
    "El cliente elige {from} o {to}",
  ],
  conditional: [
    "{to} is added when {from} is {condition}",
    "{to} kommt hinzu, wenn {from} {condition} ist",
    "{to} s’ajoute quand {from} est {condition}",
    "{to} se añade cuando {from} está {condition}",
  ],
  shared_resource: [
    "{from} and {to} use the same booking of {resource}",
    "{from} und {to} nutzen dieselbe Buchung von {resource}",
    "{from} et {to} utilisent la même réservation de {resource}",
    "{from} y {to} usan la misma reserva de {resource}",
  ],
  shared_settlement: [
    "{from} and {to} are paid as one amount",
    "{from} und {to} werden als ein Betrag bezahlt",
    "{from} et {to} sont payés en un seul montant",
    "{from} y {to} se pagan en un solo importe",
  ],
  share: [
    "{party} receives {percent} of what was really paid",
    "{party} erhält {percent} des wirklich Bezahlten",
    "{party} reçoit {percent} de ce qui a réellement été payé",
    "{party} recibe el {percent} de lo realmente pagado",
  ],
  terminate: [
    "{to} ends with {from}",
    "{to} endet mit {from}",
    "{to} se termine avec {from}",
    "{to} termina con {from}",
  ],
  cascade: [
    "{to} ends with {from} and is refunded if {from} is withdrawn",
    "{to} endet mit {from} und wird erstattet, wenn {from} widerrufen wird",
    "{to} se termine avec {from} et est remboursé en cas de rétractation de {from}",
    "{to} termina con {from} y se reembolsa si se desiste de {from}",
  ],
  keep: [
    "{to} stays when {from} ends",
    "{to} bleibt, wenn {from} endet",
    "{to} reste quand {from} se termine",
    "{to} continúa cuando termina {from}",
  ],
  after_start: [
    "{to} starts when {from} starts",
    "{to} beginnt, wenn {from} beginnt",
    "{to} commence quand {from} commence",
    "{to} empieza cuando empieza {from}",
  ],
  after_completion: [
    "{to} starts when {from} is completed",
    "{to} beginnt, wenn {from} abgeschlossen ist",
    "{to} commence quand {from} est achevé",
    "{to} empieza cuando {from} ha terminado",
  ],
  before_end: [
    "{to} ends before the agreed end of {from}",
    "{to} endet vor dem vereinbarten Ende von {from}",
    "{to} se termine avant la fin convenue de {from}",
    "{to} termina antes del final acordado de {from}",
  ],
  after_start_by: [
    "{to} starts {time} after {from} starts",
    "{to} beginnt mit einem Abstand von {time}, nachdem {from} begonnen hat",
    "{to} commence {time} après le début de {from}",
    "{to} empieza {time} después de que empiece {from}",
  ],
  after_completion_by: [
    "{to} starts {time} after {from} is completed",
    "{to} beginnt mit einem Abstand von {time}, nachdem {from} abgeschlossen ist",
    "{to} commence {time} après l’achèvement de {from}",
    "{to} empieza {time} después de que termine {from}",
  ],
  before_end_by: [
    "{to} ends {time} before the agreed end of {from}",
    "{to} endet mit einem Abstand von {time} vor dem vereinbarten Ende von {from}",
    "{to} se termine {time} avant la fin convenue de {from}",
    "{to} termina {time} antes del final acordado de {from}",
  ],
} as const satisfies Record<string, Words>;

/** Why the shop refuses a relation. */
const refusals = {
  waits: [
    "{to} would wait for {from}, which cannot come first",
    "{to} würde auf {from} warten, das nicht zuerst kommen kann",
    "{to} attendrait {from}, qui ne peut pas venir avant",
    "{to} esperaría a {from}, que no puede ir antes",
  ],
  parallel_waits: [
    "{from} and {to} are to run side by side, but one of them waits for the other",
    "{from} und {to} sollen gleichzeitig laufen, aber einer wartet auf den anderen",
    "{from} et {to} doivent avancer en parallèle, mais l’un attend l’autre",
    "{from} y {to} deben ir a la vez, pero una espera a la otra",
  ],
  choice: [
    "The buyer chooses between {from} and {to}; nothing else can join them",
    "Der Käufer wählt zwischen {from} und {to}; mehr kann die beiden nicht verbinden",
    "L’acheteur choisit entre {from} et {to} ; rien d’autre ne peut les lier",
    "El comprador elige entre {from} y {to}; nada más puede unirlas",
  ],
  later: [
    "Only a free service or free access can come later, and only after something {from} records",
    "Nur eine kostenlose Leistung oder ein kostenloser Zugang kann später kommen, und nur nach etwas, das {from} festhält",
    "Seul un service ou un accès gratuit peut s’ajouter plus tard, et seulement après un fait que {from} enregistre",
    "Solo un servicio o un acceso gratuitos pueden añadirse después, y solo tras algo que {from} registra",
  ],
  booking: [
    "{to} does not book {resource} together with {from}",
    "{to} bucht {resource} nicht gemeinsam mit {from}",
    "{to} ne réserve pas {resource} avec {from}",
    "{to} no reserva {resource} junto con {from}",
  ],
  oneBooking: [
    "{from} and {to} are one booking: one pool, one time and at most one loan",
    "{from} und {to} sind eine Buchung: ein Pool, eine Zeit und höchstens eine Leihe",
    "{from} et {to} sont une seule réservation : une réserve de capacité, une période et un prêt au plus",
    "{from} y {to} son una sola reserva: un grupo de capacidad, un periodo y como máximo un préstamo",
  ],
  sharesGroup: [
    "Shares cover one amount: put every paid part in one group",
    "Anteile gelten für einen Betrag: nimm jeden bezahlten Teil in eine Gruppe",
    "Les parts portent sur un seul montant : placez chaque partie payante dans un groupe",
    "Los repartos cubren un solo importe: incluye cada parte de pago en un grupo",
  ],
  invalid_shares: [
    "Each share needs a partner of its own and more than 0 percent, and together they are at most 100 percent",
    "Jeder Anteil braucht einen eigenen Partner und mehr als 0 Prozent, zusammen höchstens 100 Prozent",
    "Chaque part exige son propre partenaire et plus de 0 pour cent, 100 pour cent au plus en tout",
    "Cada reparto necesita su propio socio y más del 0 por ciento, y en total como máximo el 100 por ciento",
  ],
  needs_cascade: [
    "{to} is delivered once; state that its money goes back",
    "{to} wird einmal geleistet; lege fest, dass der Preis zurückgeht",
    "{to} est fourni une seule fois ; indiquez que son prix est remboursé",
    "{to} se presta una vez; indica que se devuelve su importe",
  ],
  time: [
    "{from} records no such moment for {to}",
    "{from} hält keinen solchen Zeitpunkt für {to} fest",
    "{from} n’enregistre pas ce moment pour {to}",
    "{from} no registra ese momento para {to}",
  ],
  offset_too_long: [
    "The time between {from} and {to} is too long; state at most 36500 days",
    "Die Zeit zwischen {from} und {to} ist zu lang; gib höchstens 36500 Tage an",
    "Le délai entre {from} et {to} est trop long ; indiquez au plus 36500 jours",
    "El tiempo entre {from} y {to} es demasiado largo; indica como máximo 36500 días",
  ],
  second_moment: [
    "{to} has two such times; keep one of them",
    "{to} hat zwei solche Zeitpunkte; behalte einen davon",
    "{to} a deux moments de ce type ; n’en gardez qu’un",
    "{to} tiene dos momentos de este tipo; conserva uno",
  ],
  second_policy: [
    "What becomes of {to} when {from} ends is stated twice and differently",
    "Was aus {to} wird, wenn {from} endet, steht zweimal und unterschiedlich da",
    "Le sort de {to} à la fin de {from} est indiqué deux fois, de façon différente",
    "Lo que pasa con {to} al terminar {from} se indica dos veces y de forma distinta",
  ],
  renews: [
    "A part of this offer renews by subscription, and its periods cannot repeat what holds between {from} and {to}; remove the plan or this relation",
    "Ein Teil dieses Angebots verlängert sich als Abo, und dessen Zeiträume können nicht wiederholen, was zwischen {from} und {to} gilt; entferne den Abo-Plan oder diese Beziehung",
    "Une partie de cette offre se renouvelle par abonnement, et ses périodes ne peuvent pas répéter ce qui vaut entre {from} et {to} ; retirez l’abonnement ou cette relation",
    "Una parte de esta oferta se renueva por suscripción y sus periodos no pueden repetir lo que vale entre {from} y {to}; quita la suscripción o esta relación",
  ],
  renews_kind: [
    "{to} promises more than goods, access or a service, and a subscription repeats nothing else; remove the plan or this part",
    "{to} verspricht mehr als Waren, Zugang oder eine Leistung, und etwas anderes wiederholt ein Abo nicht; entferne den Abo-Plan oder diesen Teil",
    "{to} promet plus que des marchandises, un accès ou un service, et un abonnement ne répète rien d’autre ; retirez l’abonnement ou cette partie",
    "{to} promete más que mercancías, acceso o un servicio, y una suscripción no repite nada más; quita la suscripción o esta parte",
  ],
  renews_alone: [
    "{to} has no subscription plan while another part renews; give every part a plan with the same interval",
    "{to} hat keinen Abo-Plan, während sich ein anderer Teil verlängert; gib jedem Teil einen Plan mit demselben Intervall",
    "{to} n’a pas d’abonnement alors qu’une autre partie se renouvelle ; donnez à chaque partie un abonnement au même intervalle",
    "{to} no tiene suscripción mientras otra parte se renueva; asigna a cada parte una suscripción con el mismo intervalo",
  ],
  same_product: [
    "Two parts are sold as the same product; give each its own",
    "Zwei Teile werden als dasselbe Produkt verkauft; gib jedem ein eigenes",
    "Deux parties sont vendues sous le même produit ; attribuez-en un à chacune",
    "Dos partes se venden como el mismo producto; asigna uno a cada una",
  ],
  choice_inside: [
    "{from} leaves the buyer a choice, so it can neither be chosen itself nor come later; choose its parts instead",
    "{from} lässt den Käufern eine Wahl und kann deshalb weder selbst zur Wahl stehen noch später dazukommen; wähle stattdessen seine Teile",
    "{from} laisse un choix à l’acheteur et ne peut donc ni être lui-même au choix ni arriver plus tard ; choisissez plutôt ses parties",
    "{from} deja elegir a quien compra, así que no puede ser una opción ni llegar más tarde; elige mejor sus partes",
  ],
  incomplete: [
    "This relation is not complete yet",
    "Diese Beziehung ist noch unvollständig",
    "Cette relation est encore incomplète",
    "Esta relación aún está incompleta",
  ],
} as const satisfies Record<string, Words>;

/** The text of each code the server refuses with; what has the same remedy reads the same. */
const texts: Record<string, keyof typeof refusals> = {
  circle: "waits",
  ends_before_start: "waits",
  cannot_keep: "waits",
  chain_open: "waits",
  parallel_waits: "parallel_waits",
  choice_only: "choice",
  choice_incomplete: "choice",
  later_priced: "later",
  later_kind: "later",
  later_only: "later",
  unknown_condition: "later",
  no_such_fact: "later",
  not_booked: "booking",
  one_loan: "booking",
  one_window: "booking",
  second_group: "sharesGroup",
  outside_group: "sharesGroup",
  split_twice: "sharesGroup",
  invalid_shares: "invalid_shares",
  needs_cascade: "needs_cascade",
  no_start: "time",
  no_agreed_end: "time",
  offset_access_only: "time",
  offset_negative: "time",
  offset_too_long: "offset_too_long",
  second_moment: "second_moment",
  second_policy: "second_policy",
  renews: "renews",
  renews_kind: "renews_kind",
  renews_alone: "renews_alone",
  same_product: "same_product",
  choice_inside: "choice_inside",
  missing_field: "incomplete",
  unknown_part: "incomplete",
};

export type RelationRefusal = {
  index?: number;
  code: string;
  from: string;
  to: string;
  /** The exact case in English, for a code this release does not know. */
  reason: string;
};

export function useRelationText() {
  const { locale } = useLocale();
  const index =
    ({ en: 0, de: 1, fr: 2, es: 3 } as const)[locale.slice(0, 2) as "en"] ?? 0;
  const fill = (text: string, values: Record<string, string>) =>
    Object.entries(values).reduce(
      (all, [name, value]) => all.replaceAll(`{${name}}`, () => value),
      text,
    );
  const t = (key: keyof typeof words, values: Record<string, string> = {}) =>
    fill(words[key][index], values);
  const { span } = measures(locale);
  const percent = (bps: number) =>
    new Intl.NumberFormat(locale, {
      style: "percent",
      maximumFractionDigits: 2,
    }).format(bps / 10_000);
  /** A relation in plain words; a kind this release does not know stays readable as sent. */
  const sentence = (one: ModelRelation, label: (part: string) => string) => {
    const by = one.offsetSecs ? "_by" : "";
    const key =
      one.kind === "compensates_with"
        ? (one.compensationPolicy ?? "terminate")
        : one.kind === "temporal_coupling"
          ? `${one.temporalAnchor ?? "after_start"}${by}`
          : one.kind;
    const [from, to] = [label(one.from), label(one.to)];
    if (!Object.hasOwn(sentences, key)) return `${one.kind}: ${from}, ${to}`;
    const text = fill(sentences[key as keyof typeof sentences][index], {
      from,
      to,
      condition: conditions[one.condition ?? ""]?.[index] ?? "…",
      resource: one.resourceKey || "…",
      time: span(one.offsetSecs ?? 0),
    });
    return [
      text,
      ...(one.shares ?? []).map((share) =>
        fill(sentences.share[index], {
          party: label(share.partyId) || "…",
          percent: percent(share.shareBps),
        }),
      ),
    ].join(". ");
  };
  return {
    t,
    sentence,
    kindName: (kind: RelationKind) => kinds[kind][index],
    conditionName: (name: string) => conditions[name]?.[index] ?? name,
    choiceName: (name: string) => choices[name]?.[index] ?? name,
    /** Why the shop refuses a relation, worded by its code. */
    refusal: (
      { code, from, to, reason }: RelationRefusal,
      label: (part: string) => string,
      resource = "",
    ) => {
      if (!Object.hasOwn(texts, code)) return reason;
      // What an offer among the parts states itself has no row here that would name its pool.
      const text =
        texts[code] === "booking" && !resource ? "oneBooking" : texts[code];
      return fill(refusals[text][index], {
        from: label(from),
        to: label(to),
        resource,
      });
    },
  };
}
