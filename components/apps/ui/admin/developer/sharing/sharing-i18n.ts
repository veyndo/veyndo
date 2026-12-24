/** Four-language vocabulary of capabilities shops of one installation share: finding, offering, deciding, taking over and withdrawing. */
import { useLocale } from "../../../../../../frontend/src/shared/i18n/i18n";
import { useShopInputText } from "../../../../../marketing/ui/admin/automation/shop-inputs-i18n";
import type { Reason, SharedKind } from "./sharing-model";

type Words = readonly [string, string, string, string];
const words = {
  tab: ["Shared", "Geteilt", "Partagé", "Compartido"],
  title: [
    "Shared between shops",
    "Zwischen Shops geteilt",
    "Partagé entre boutiques",
    "Compartido entre tiendas",
  ],
  intro: [
    "Apps, flows and business models that shops of this installation built, reviewed and offer to each other. Nothing leaves the installation, and nobody sees which shop offers something beyond the name it chose.",
    "Apps, Abläufe und Geschäftsmodelle, die Shops dieser Installation gebaut und geprüft haben und einander anbieten. Nichts verlässt die Installation, und außer dem gewählten Namen erfährt niemand, welcher Shop etwas anbietet.",
    "Apps, automatisations et modèles commerciaux que des boutiques de cette installation ont créés, contrôlés et se proposent entre elles. Rien ne quitte l’installation, et personne ne voit quelle boutique propose quoi, à part le nom qu’elle a choisi.",
    "Apps, flujos y modelos de negocio que tiendas de esta instalación han creado y revisado y se ofrecen entre sí. Nada sale de la instalación, y nadie ve qué tienda ofrece algo más allá del nombre que eligió.",
  ],
  loading: ["Loading…", "Lädt…", "Chargement…", "Cargando…"],
  retry: ["Try again", "Erneut versuchen", "Réessayer", "Reintentar"],
  back: ["Back", "Zurück", "Retour", "Volver"],
  offers: [
    "From other shops",
    "Von anderen Shops",
    "D’autres boutiques",
    "De otras tiendas",
  ],
  need: [
    "What should the shop be able to do?",
    "Was soll der Shop können?",
    "Que doit pouvoir faire la boutique ?",
    "¿Qué debe poder hacer la tienda?",
  ],
  find: ["Find", "Finden", "Chercher", "Buscar"],
  showAll: ["Show all", "Alle anzeigen", "Tout afficher", "Mostrar todo"],
  noOffers: [
    "No other shop offers anything in the main language of this shop yet.",
    "Noch bietet kein anderer Shop etwas in der Hauptsprache dieses Shops an.",
    "Aucune autre boutique ne propose encore quelque chose dans la langue principale de cette boutique.",
    "Todavía ninguna otra tienda ofrece algo en el idioma principal de esta tienda.",
  ],
  noMatch: [
    "No offer of another shop meets this need.",
    "Kein Angebot eines anderen Shops erfüllt diesen Bedarf.",
    "Aucune offre d’une autre boutique ne répond à ce besoin.",
    "Ninguna oferta de otra tienda cubre esta necesidad.",
  ],
  open: ["Look at it", "Ansehen", "Examiner", "Examinar"],
  by: ["by {name}", "von {name}", "par {name}", "de {name}"],
  license: ["Licence", "Lizenz", "Licence", "Licencia"],
  version: ["Version", "Version", "Version", "Versión"],
  digest: ["Fingerprint", "Fingerabdruck", "Empreinte", "Huella"],
  languages: ["Languages", "Sprachen", "Langues", "Idiomas"],
  definition: [
    "Complete definition",
    "Vollständige Definition",
    "Définition complète",
    "Definición completa",
  ],
  take: ["Take over", "Übernehmen", "Reprendre", "Adoptar"],
  takeHint: [
    "You get a private copy of exactly this version. It starts in the sandbox you choose and goes through your own test, reviews and release. No code is written for it.",
    "Du erhältst eine private Kopie genau dieser Version. Sie beginnt in der gewählten Sandbox und durchläuft deinen eigenen Test, deine Prüfungen und deine Freigabe. Dafür wird kein Code geschrieben.",
    "Vous recevez une copie privée de cette version exacte. Elle commence dans l’espace de test choisi et passe par vos propres essais, contrôles et publication. Aucun code n’est écrit pour cela.",
    "Recibes una copia privada de exactamente esta versión. Empieza en el entorno de pruebas que elijas y pasa por tu propia prueba, tus revisiones y tu publicación. No se escribe código para ello.",
  ],
  sandbox: ["Sandbox", "Sandbox", "Espace de test", "Entorno de pruebas"],
  noSandbox: [
    "Create a private sandbox first.",
    "Lege zuerst eine private Sandbox an.",
    "Créez d’abord un espace de test privé.",
    "Crea primero un entorno de pruebas privado.",
  ],
  takeDenied: [
    "Your account may look at offers but not take them over.",
    "Dein Konto darf Angebote ansehen, aber nicht übernehmen.",
    "Votre compte peut consulter les offres, mais pas les reprendre.",
    "Tu cuenta puede ver las ofertas, pero no adoptarlas.",
  ],
  inputs: [
    "Values of your shop",
    "Werte deines Shops",
    "Valeurs de votre boutique",
    "Valores de tu tienda",
  ],
  inputHint: [
    "Id of an existing record in the sandbox",
    "ID eines vorhandenen Datensatzes in der Sandbox",
    "Identifiant d’un enregistrement existant dans l’espace de test",
    "ID de un registro existente en el entorno de pruebas",
  ],
  shareHint: [
    "Gets {share} of every payment for {model} as {role}. Name a partner of your own; the publisher does not tell theirs.",
    "Bekommt {share} jeder Zahlung für {model} als {role}. Nenn einen eigenen Partner; der Herausgeber verrät seinen nicht.",
    "Reçoit {share} de chaque paiement pour {model} en tant que {role}. Indiquez un partenaire à vous ; l’éditeur ne dit pas le sien.",
    "Recibe {share} de cada pago por {model} como {role}. Indica un socio tuyo; el editor no revela el suyo.",
  ],
  choose: ["Choose…", "Auswählen…", "Choisir…", "Elegir…"],
  arrived_app: [
    "The version is now a draft in App Studio. Review it, test it in the sandbox and release it.",
    "Die Version liegt jetzt als Entwurf im App Studio. Prüfe sie, teste sie in der Sandbox und gib sie frei.",
    "La version est maintenant un brouillon dans App Studio. Contrôlez-la, essayez-la dans l’espace de test et publiez-la.",
    "La versión es ahora un borrador en App Studio. Revísala, pruébala en el entorno de pruebas y publícala.",
  ],
  arrived_flow: [
    "The flow is now in the sandbox, switched off. Test it there, switch it on and release it.",
    "Der Ablauf liegt jetzt ausgeschaltet in der Sandbox. Teste ihn dort, schalte ihn ein und gib ihn frei.",
    "L’automatisation est maintenant dans l’espace de test, désactivée. Essayez-la, activez-la et publiez-la.",
    "El flujo está ahora en el entorno de pruebas, desactivado. Pruébalo allí, actívalo y publícalo.",
  ],
  arrived_model: [
    "The model is now published in the sandbox. Test it there before you use it in the live shop.",
    "Das Modell ist jetzt in der Sandbox veröffentlicht. Teste es dort, bevor du es im Live-Shop verwendest.",
    "Le modèle est maintenant publié dans l’espace de test. Essayez-le avant de l’utiliser dans la boutique en ligne.",
    "El modelo está ahora publicado en el entorno de pruebas. Pruébalo allí antes de usarlo en la tienda en vivo.",
  ],
  openInputs: [
    "Still to set or check: {names}",
    "Noch einzutragen oder zu prüfen: {names}",
    "Reste à définir ou à vérifier : {names}",
    "Falta definir o comprobar: {names}",
  ],
  openBuild: [
    "Open the version",
    "Version öffnen",
    "Ouvrir la version",
    "Abrir la versión",
  ],
  taken: [
    "Taken over by this shop",
    "Von diesem Shop übernommen",
    "Repris par cette boutique",
    "Adoptado por esta tienda",
  ],
  noTaken: [
    "This shop has taken nothing over.",
    "Dieser Shop hat nichts übernommen.",
    "Cette boutique n’a rien repris.",
    "Esta tienda no ha adoptado nada.",
  ],
  withdrawnNotice: [
    "The shop that offered this version withdrew it. Yours keeps working; look for a replacement or maintain it yourself.",
    "Der anbietende Shop hat diese Version zurückgezogen. Deine funktioniert weiter; suche Ersatz oder pflege sie selbst.",
    "La boutique qui proposait cette version l’a retirée. La vôtre continue de fonctionner ; cherchez un remplacement ou entretenez-la vous-même.",
    "La tienda que ofrecía esta versión la ha retirado. La tuya sigue funcionando; busca un reemplazo o mantenla tú.",
  ],
  origin: [
    "Taken over from {publisher}, version {version}, licence {license}",
    "Übernommen von {publisher}, Version {version}, Lizenz {license}",
    "Repris de {publisher}, version {version}, licence {license}",
    "Adoptado de {publisher}, versión {version}, licencia {license}",
  ],
  own: [
    "Offered by this shop",
    "Von diesem Shop angeboten",
    "Proposé par cette boutique",
    "Ofrecido por esta tienda",
  ],
  noOwn: [
    "This shop offers nothing.",
    "Dieser Shop bietet nichts an.",
    "Cette boutique ne propose rien.",
    "Esta tienda no ofrece nada.",
  ],
  state_shared: ["Offered", "Angeboten", "Proposé", "Ofrecido"],
  state_withdrawn: ["Withdrawn", "Zurückgezogen", "Retiré", "Retirado"],
  withdraw: ["Withdraw", "Zurückziehen", "Retirer", "Retirar"],
  withdrawTitle: [
    "Withdraw this version?",
    "Diese Version zurückziehen?",
    "Retirer cette version ?",
    "¿Retirar esta versión?",
  ],
  withdrawHint: [
    "No other shop can take it over any more. Shops that already use it are told and keep their copy.",
    "Kein anderer Shop kann sie mehr übernehmen. Shops, die sie schon nutzen, werden informiert und behalten ihre Kopie.",
    "Aucune autre boutique ne pourra plus la reprendre. Celles qui l’utilisent déjà sont prévenues et gardent leur copie.",
    "Ninguna otra tienda podrá adoptarla. Las que ya la usan reciben un aviso y conservan su copia.",
  ],
  offerTitle: [
    "Offer a version",
    "Eine Version anbieten",
    "Proposer une version",
    "Ofrecer una versión",
  ],
  offerHint: [
    "Choose what this shop built. You then see every field that would leave the shop and decide about each place that needs it.",
    "Wähle, was dieser Shop gebaut hat. Danach siehst du jedes Feld, das den Shop verlassen würde, und entscheidest über jede Stelle, die es braucht.",
    "Choisissez ce que cette boutique a créé. Vous voyez ensuite chaque champ qui quitterait la boutique et décidez de chaque endroit qui l’exige.",
    "Elige lo que ha creado esta tienda. Después verás cada campo que saldría de la tienda y decidirás sobre cada lugar que lo necesite.",
  ],
  source: [
    "Version to offer",
    "Anzubietende Version",
    "Version à proposer",
    "Versión que ofreces",
  ],
  noSources: [
    "This shop has not built anything it could offer yet.",
    "Dieser Shop hat noch nichts gebaut, was er anbieten könnte.",
    "Cette boutique n’a encore rien créé qu’elle puisse proposer.",
    "Esta tienda todavía no ha creado nada que pueda ofrecer.",
  ],
  cardTitle: ["Title", "Titel", "Titre", "Título"],
  cardDescription: [
    "What it does, in words another shop would use",
    "Was es leistet, in Worten eines anderen Shops",
    "Ce que cela fait, avec les mots d’une autre boutique",
    "Qué hace, con las palabras de otra tienda",
  ],
  publisher: [
    "Name other shops see",
    "Name, den andere Shops sehen",
    "Nom visible par les autres boutiques",
    "Nombre que ven las otras tiendas",
  ],
  publisherHint: [
    "Choose it freely. It is the only hint at who offers this.",
    "Frei wählbar. Nur dieser Name deutet an, wer das anbietet.",
    "À choisir librement. C’est la seule indication sur l’auteur de l’offre.",
    "Elígelo libremente. Es la única pista sobre quién lo ofrece.",
  ],
  licenseHint: [
    "SPDX expression, for example MIT. If the definition states a licence, use the same one.",
    "SPDX-Ausdruck, zum Beispiel MIT. Nennt die Definition eine Lizenz, gilt dieselbe.",
    "Expression SPDX, par exemple MIT. Si la définition indique une licence, reprenez la même.",
    "Expresión SPDX, por ejemplo MIT. Si la definición indica una licencia, usa la misma.",
  ],
  look: [
    "Show what would leave the shop",
    "Zeigen, was den Shop verlassen würde",
    "Afficher ce qui quitterait la boutique",
    "Mostrar lo que saldría de la tienda",
  ],
  open_count: [
    "Places without a decision: {count}. Nothing can be offered before each has one.",
    "Stellen ohne Entscheidung: {count}. Vorher lässt sich nichts anbieten.",
    "Endroits sans décision : {count}. Rien ne peut être proposé avant.",
    "Lugares sin decisión: {count}. Antes no se puede ofrecer nada.",
  ],
  allDecided: [
    "Every place has a decision.",
    "Jede Stelle hat eine Entscheidung.",
    "Chaque endroit a une décision.",
    "Cada lugar tiene una decisión.",
  ],
  decision: [
    "Decision for {place}",
    "Entscheidung für {place}",
    "Décision pour {place}",
    "Decisión sobre {place}",
  ],
  undecided: ["Undecided", "Nicht entschieden", "Non décidé", "Sin decidir"],
  release: [
    "May leave as it is",
    "Darf so gehen",
    "Peut partir tel quel",
    "Puede salir tal cual",
  ],
  asInput: [
    "Ask the other shop: {name}",
    "Vom anderen Shop erfragen: {name}",
    "Demander à l’autre boutique : {name}",
    "Pedir a la otra tienda: {name}",
  ],
  releaseAll: [
    "I read these {count}; all may leave",
    "Diese {count} gelesen; alle dürfen gehen",
    "J’ai lu ces {count} ; tous peuvent partir",
    "He leído estos {count}; todos pueden salir",
  ],
  mustChange: [
    "Cannot leave. Change the version and look again.",
    "Darf nicht gehen. Ändere die Version und sieh erneut nach.",
    "Ne peut pas partir. Modifiez la version et vérifiez à nouveau.",
    "No puede salir. Cambia la versión y vuelve a mirar.",
  ],
  leaving: [
    "Fields that leave the shop ({count})",
    "Felder, die den Shop verlassen ({count})",
    "Champs qui quittent la boutique ({count})",
    "Campos que salen de la tienda ({count})",
  ],
  stays: [
    "Stays in the shop: {names}",
    "Bleibt im Shop: {names}",
    "Reste dans la boutique : {names}",
    "Se queda en la tienda: {names}",
  ],
  askedFor: [
    "The other shop states its own: {names}",
    "Der andere Shop gibt selbst an: {names}",
    "L’autre boutique indique elle-même : {names}",
    "La otra tienda indica por su cuenta: {names}",
  ],
  reach: [
    "Shops with one of these main languages can take it over: {names}",
    "Shops mit einer dieser Hauptsprachen können es übernehmen: {names}",
    "Les boutiques dont la langue principale est l’une de celles-ci peuvent le reprendre : {names}",
    "Pueden adoptarlo las tiendas con uno de estos idiomas principales: {names}",
  ],
  reachNone: [
    "The texts have no language in common. Complete one language in the version first.",
    "Die Texte haben keine gemeinsame Sprache. Vervollständige zuerst eine Sprache in der Version.",
    "Les textes n’ont aucune langue en commun. Complétez d’abord une langue dans la version.",
    "Los textos no tienen ningún idioma en común. Completa primero un idioma en la versión.",
  ],
  approve: [
    "I looked at every field above and offer exactly this version under this licence.",
    "Ich habe jedes Feld oben gesehen und biete genau diese Version unter dieser Lizenz an.",
    "J’ai examiné chaque champ ci-dessus et propose exactement cette version sous cette licence.",
    "He visto cada campo de arriba y ofrezco exactamente esta versión con esta licencia.",
  ],
  offer: [
    "Offer to the other shops",
    "Den anderen Shops anbieten",
    "Proposer aux autres boutiques",
    "Ofrecer a las otras tiendas",
  ],
  offered: [
    "The version is offered. Other shops find it when they describe such a need.",
    "Die Version ist angeboten. Andere Shops finden sie, wenn sie einen solchen Bedarf beschreiben.",
    "La version est proposée. Les autres boutiques la trouvent en décrivant un tel besoin.",
    "La versión está ofrecida. Las otras tiendas la encuentran al describir una necesidad así.",
  ],
} as const satisfies Record<string, Words>;

const kinds: Record<SharedKind, Words> = {
  app: ["App", "App", "App", "App"],
  flow: ["Flow", "Ablauf", "Automatisation", "Flujo"],
  model: [
    "Business model",
    "Geschäftsmodell",
    "Modèle commercial",
    "Modelo de negocio",
  ],
};
/** Why a place waits for the owner. */
const reasons: Record<Reason, Words> = {
  unknownField: [
    "Field nobody listed as shareable",
    "Feld, das nicht als teilbar vermerkt ist",
    "Champ qui n’est pas prévu pour le partage",
    "Campo que no figura como compartible",
  ],
  secret: [
    "Looks like a credential",
    "Sieht wie ein Zugangsgeheimnis aus",
    "Ressemble à un secret d’accès",
    "Parece una credencial",
  ],
  shopValue: [
    "Belongs to this shop only",
    "Gehört nur zu diesem Shop",
    "N’appartient qu’à cette boutique",
    "Pertenece solo a esta tienda",
  ],
  freeText: ["Free text", "Freier Text", "Texte libre", "Texto libre"],
  terms: [
    "Price or condition",
    "Preis oder Kondition",
    "Prix ou condition",
    "Precio o condición",
  ],
  webAddress: ["Web address", "Webadresse", "Adresse web", "Dirección web"],
  mailAddress: [
    "Mail address",
    "E-Mail-Adresse",
    "Adresse e-mail",
    "Dirección de correo",
  ],
  phoneNumber: [
    "Phone number",
    "Telefonnummer",
    "Numéro de téléphone",
    "Número de teléfono",
  ],
  accountNumber: [
    "Bank or card number",
    "Konto- oder Kartennummer",
    "Numéro de compte ou de carte",
    "Número de cuenta o tarjeta",
  ],
  randomValue: [
    "Long value nobody typed",
    "Langer Wert, den niemand getippt hat",
    "Longue valeur que personne n’a saisie",
    "Valor largo que nadie ha escrito",
  ],
  person: [
    "Name of a customer, company or colleague",
    "Name eines Kunden, einer Firma oder aus dem Team",
    "Nom d’un client, d’une entreprise ou d’un collègue",
    "Nombre de un cliente, una empresa o alguien del equipo",
  ],
  ownRecord: [
    "Number or id of a record of this shop",
    "Nummer oder ID eines Datensatzes dieses Shops",
    "Numéro ou identifiant d’un enregistrement de cette boutique",
    "Número o ID de un registro de esta tienda",
  ],
  shopName: [
    "Name or address of this shop",
    "Name oder Adresse dieses Shops",
    "Nom ou adresse de cette boutique",
    "Nombre o dirección de esta tienda",
  ],
  unreadable: [
    "Program nobody can read",
    "Programm, das niemand lesen kann",
    "Programme que personne ne peut lire",
    "Programa que nadie puede leer",
  ],
};
/** What a named input stands for. */
/** Kinds of values that only offers have; the inputs of a shop name the others. */
const inputs: Record<string, Words> = {
  rule: ["Rule", "Regel", "Règle", "Regla"],
  partner: ["Partner", "Partner", "Partenaire", "Socio"],
  resource: ["Resource", "Ressource", "Ressource", "Recurso"],
};
const column = { "en-GB": 0, "de-DE": 1, "fr-FR": 2, "es-ES": 3 } as const;
export type SharingWord = keyof typeof words;

export function useSharingText() {
  const { locale } = useLocale();
  const { kindName } = useShopInputText();
  const i = column[locale];
  return {
    locale,
    t: (key: SharingWord, values: Record<string, string | number> = {}) =>
      Object.entries(values).reduce<string>(
        (text, [name, value]) => text.replace(`{${name}}`, String(value)),
        words[key][i],
      ),
    kind: (kind: SharedKind) => kinds[kind][i],
    /** A reason of a newer server is shown by its name rather than hidden. */
    reason: (reason: Reason) => reasons[reason]?.[i] ?? reason,
    input: (kind: string) => inputs[kind]?.[i] ?? kindName(kind),
  };
}
/** Every reason with a sentence; a test compares it with the reasons of the server. */
export const knownReasons = Object.keys(reasons);
