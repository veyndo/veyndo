/** Four-language vocabulary of a business as files: packing it for another installation and taking one over. */
import { useLocale } from "../../../../../../frontend/src/shared/i18n/i18n";
import type { AskKind, PackedUnit, Preview, State } from "./package-model";

type Words = readonly [string, string, string, string];
const words = {
  title: [
    "Business as files",
    "Geschäft als Dateien",
    "Activité sous forme de fichiers",
    "Negocio en archivos",
  ],
  intro: [
    "Take what this shop does to a shop on another installation, or bring a business from there: models, offers, prices, apps, flows, rules and pages as signed files that also fit into a Git repository. Customers, orders, agreements, stock and credentials never leave the shop.",
    "Bring das Geschäft dieses Shops zu einem Shop in einer anderen Installation, oder hol eines von dort: Modelle, Angebote, Preise, Apps, Abläufe, Regeln und Seiten als signierte Dateien, die auch in ein Git-Repository passen. Kunden, Bestellungen, Vereinbarungen, Bestand und Zugangsdaten verlassen den Shop nie.",
    "Transférez l’activité de cette boutique vers une autre installation, ou reprenez-en une : modèles, offres, prix, apps, automatisations, règles et pages sous forme de fichiers signés, qui vont aussi dans un dépôt Git. Les clients, commandes, accords, stocks et identifiants ne quittent jamais la boutique.",
    "Lleva el negocio de esta tienda a otra instalación, o trae uno de allí: modelos, ofertas, precios, apps, flujos, reglas y páginas como archivos firmados que también caben en un repositorio Git. Los clientes, pedidos, acuerdos, existencias y credenciales nunca salen de la tienda.",
  ],
  known: [
    "Came from another installation: {name}, version {version}, by {publisher}",
    "Aus einer anderen Installation: {name}, Version {version}, von {publisher}",
    "Provient d’une autre installation : {name}, version {version}, par {publisher}",
    "Procede de otra instalación: {name}, versión {version}, de {publisher}",
  ],
  denied: [
    "Your account may not pack or take over a business.",
    "Dein Konto darf kein Geschäft packen oder übernehmen.",
    "Votre compte ne peut ni exporter ni reprendre une activité.",
    "Tu cuenta no puede exportar ni adoptar un negocio.",
  ],
  pack: ["Pack", "Packen", "Exporter", "Exportar"],
  take: ["Take over", "Übernehmen", "Reprendre", "Adoptar"],
  which: ["Business", "Geschäft", "Activité", "Negocio"],
  fresh: [
    "The business of this shop",
    "Das Geschäft dieses Shops",
    "L’activité de cette boutique",
    "El negocio de esta tienda",
  ],
  publisher: ["Publisher", "Herausgeber", "Éditeur", "Editor"],
  publisherHint: [
    "Small letters and digits. The other installation knows your public key under this name.",
    "Kleinbuchstaben und Ziffern. Unter diesem Namen kennt die andere Installation deinen öffentlichen Schlüssel.",
    "Minuscules et chiffres. L’autre installation connaît votre clé publique sous ce nom.",
    "Minúsculas y cifras. La otra instalación conoce tu clave pública con este nombre.",
  ],
  name: ["Short name", "Kurzname", "Nom court", "Nombre corto"],
  nameHint: [
    "Small letters, digits and hyphens. It stays the same in every version.",
    "Kleinbuchstaben, Ziffern und Bindestriche. Er bleibt in jeder Version gleich.",
    "Minuscules, chiffres et tirets. Il reste le même dans chaque version.",
    "Minúsculas, cifras y guiones. Es el mismo en todas las versiones.",
  ],
  version: ["Version", "Version", "Version", "Versión"],
  cardTitle: ["Title", "Titel", "Titre", "Título"],
  cardDescription: [
    "What the business does",
    "Was das Geschäft leistet",
    "Ce que fait l’activité",
    "Qué hace el negocio",
  ],
  license: ["Licence", "Lizenz", "Licence", "Licencia"],
  look: [
    "Show what would leave",
    "Zeigen, was gehen würde",
    "Afficher ce qui partirait",
    "Mostrar lo que saldría",
  ],
  lookAgain: [
    "The selection changed. Look again.",
    "Die Auswahl hat sich geändert. Sieh erneut nach.",
    "La sélection a changé. Vérifiez à nouveau.",
    "La selección ha cambiado. Vuelve a mirar.",
  ],
  open: [
    "Places without a decision: {count}. Nothing leaves before each has one.",
    "Stellen ohne Entscheidung: {count}. Vorher verlässt nichts den Shop.",
    "Endroits sans décision : {count}. Rien ne part avant.",
    "Lugares sin decisión: {count}. Antes no sale nada.",
  ],
  decided: [
    "Every place has a decision.",
    "Jede Stelle hat eine Entscheidung.",
    "Chaque endroit a une décision.",
    "Cada lugar tiene una decisión.",
  ],
  units: [
    "Parts that leave ({count})",
    "Bestandteile, die gehen ({count})",
    "Éléments qui partent ({count})",
    "Partes que salen ({count})",
  ],
  unitOpen: [
    "{count} open",
    "{count} offen",
    "{count} en attente",
    "{count} pendientes",
  ],
  neededBy: [
    "Goes along because of: {names}",
    "Geht mit wegen: {names}",
    "Part avec : {names}",
    "Sale por: {names}",
  ],
  stays: [
    "Stays in the shop: {names}",
    "Bleibt im Shop: {names}",
    "Reste dans la boutique : {names}",
    "Se queda en la tienda: {names}",
  ],
  nothingOpen: [
    "Nothing in it needs a decision.",
    "Darin braucht nichts eine Entscheidung.",
    "Rien n’y exige une décision.",
    "Nada en ella necesita una decisión.",
  ],
  leaveOut: ["Leave out", "Weglassen", "Retirer", "Dejar fuera"],
  left: [
    "Stays in the shop ({count})",
    "Bleibt im Shop ({count})",
    "Reste dans la boutique ({count})",
    "Se queda en la tienda ({count})",
  ],
  takeAlong: ["Take along", "Mitnehmen", "Emporter", "Incluir"],
  gone: [
    "No longer in this shop: {names}",
    "Nicht mehr in diesem Shop: {names}",
    "N’est plus dans cette boutique : {names}",
    "Ya no está en esta tienda: {names}",
  ],
  requires: [
    "The other installation needs: {names}",
    "Die andere Installation braucht: {names}",
    "L’autre installation a besoin de : {names}",
    "La otra instalación necesita: {names}",
  ],
  asksFor: [
    "The other shop states its own: {names}",
    "Der andere Shop gibt selbst an: {names}",
    "L’autre boutique indique elle-même : {names}",
    "La otra tienda indica por su cuenta: {names}",
  ],
  reach: [
    "Shops with one of these main languages can take it over: {names}. Prices are in {currency}.",
    "Shops mit einer dieser Hauptsprachen können es übernehmen: {names}. Die Preise sind in {currency}.",
    "Les boutiques dont la langue principale est l’une de celles-ci peuvent la reprendre : {names}. Les prix sont en {currency}.",
    "Pueden adoptarlo las tiendas con uno de estos idiomas principales: {names}. Los precios están en {currency}.",
  ],
  allTerms: [
    "I read the prices and conditions above; all may leave",
    "Preise und Konditionen oben gelesen; alle dürfen gehen",
    "J’ai lu les prix et conditions ci-dessus ; tous peuvent partir",
    "He leído los precios y condiciones de arriba; todos pueden salir",
  ],
  allTexts: [
    "I read the texts above; all may leave",
    "Texte oben gelesen; alle dürfen gehen",
    "J’ai lu les textes ci-dessus ; tous peuvent partir",
    "He leído los textos de arriba; todos pueden salir",
  ],
  approve: [
    "I looked at everything above and take exactly this out of the shop.",
    "Ich habe alles oben gesehen und nehme genau das aus dem Shop mit.",
    "J’ai examiné tout ce qui précède et je sors exactement cela de la boutique.",
    "He visto todo lo de arriba y saco exactamente esto de la tienda.",
  ],
  download: [
    "Download the files",
    "Dateien herunterladen",
    "Télécharger les fichiers",
    "Descargar los archivos",
  ],
  packed: [
    "{file} holds {count} files, unsigned. Unpack it, sign the folder where your private key is, with: {command}. Then keep it in Git or send it.",
    "{file} enthält {count} Dateien ohne Signatur. Entpacke sie und signiere den Ordner dort, wo dein privater Schlüssel liegt: {command}. Danach kommt er in Git oder zum Empfänger.",
    "{file} contient {count} fichiers sans signature. Décompressez-le et signez le dossier là où se trouve votre clé privée : {command}. Placez-le ensuite dans Git ou envoyez-le.",
    "{file} contiene {count} archivos sin firma. Descomprímelo y firma la carpeta donde está tu clave privada: {command}. Después guárdala en Git o envíala.",
  ],
  packedSigned: [
    "{file} holds exactly the {count} files the publisher signed, with the signature.",
    "{file} enthält genau die {count} Dateien, die der Herausgeber signiert hat, samt Signatur.",
    "{file} contient exactement les {count} fichiers signés par l’éditeur, avec la signature.",
    "{file} contiene exactamente los {count} archivos que firmó el editor, con la firma.",
  ],
  pricesIn: [
    "Prices are in {currency}.",
    "Preise sind in {currency}.",
    "Les prix sont en {currency}.",
    "Los precios están en {currency}.",
  ],
  takeHint: [
    "Choose the files of a package. Nothing is written before you approved every permission, price and address, and the live shop changes only when you release the sandbox.",
    "Wähle die Dateien eines Pakets. Nichts wird geschrieben, bevor du jede Berechtigung, jeden Preis und jede Adresse freigegeben hast, und der Live-Shop ändert sich erst mit der Veröffentlichung der Sandbox.",
    "Choisissez les fichiers d’un paquet. Rien n’est écrit avant que vous ayez approuvé chaque droit, prix et adresse, et la boutique en ligne ne change qu’à la publication de l’espace de test.",
    "Elige los archivos de un paquete. No se escribe nada hasta que apruebes cada permiso, precio y dirección, y la tienda en vivo solo cambia cuando publicas el entorno de pruebas.",
  ],
  publishers: [
    "This installation accepts packages of: {names}",
    "Diese Installation nimmt Pakete an von: {names}",
    "Cette installation accepte les paquets de : {names}",
    "Esta instalación acepta paquetes de: {names}",
  ],
  noPublishers: [
    "This installation knows no publisher yet. Its operator registers the public key of a publisher first.",
    "Diese Installation kennt noch keinen Herausgeber. Zuerst hinterlegt der Betreiber den öffentlichen Schlüssel eines Herausgebers.",
    "Cette installation ne connaît encore aucun éditeur. Son exploitant enregistre d’abord la clé publique d’un éditeur.",
    "Esta instalación aún no conoce ningún editor. Su operador registra antes la clave pública de un editor.",
  ],
  archive: ["ZIP file", "ZIP-Datei", "Fichier ZIP", "Archivo ZIP"],
  folder: ["Or a folder", "Oder ein Ordner", "Ou un dossier", "O una carpeta"],
  chosen: [
    "{count} files of a package chosen",
    "{count} Dateien eines Pakets gewählt",
    "{count} fichiers d’un paquet choisis",
    "{count} archivos de un paquete elegidos",
  ],
  sandbox: ["Sandbox", "Sandbox", "Espace de test", "Entorno de pruebas"],
  newSandbox: [
    "A new sandbox",
    "Eine neue Sandbox",
    "Un nouvel espace de test",
    "Un nuevo entorno de pruebas",
  ],
  check: [
    "Check the package",
    "Paket prüfen",
    "Vérifier le paquet",
    "Comprobar el paquete",
  ],
  by: ["by {name}", "von {name}", "par {name}", "de {name}"],
  key: ["Key", "Schlüssel", "Clé", "Clave"],
  digest: ["Fingerprint", "Fingerabdruck", "Empreinte", "Huella"],
  authentic: [
    "{name} signed exactly these files.",
    "{name} hat genau diese Dateien signiert.",
    "{name} a signé exactement ces fichiers.",
    "{name} firmó exactamente estos archivos.",
  ],
  brings: [
    "What it brings ({count})",
    "Was es mitbringt ({count})",
    "Ce qu’il apporte ({count})",
    "Lo que trae ({count})",
  ],
  upgradeTitle: [
    "{name}: from version {from} to {to}",
    "{name}: von Version {from} auf {to}",
    "{name} : de la version {from} à la {to}",
    "{name}: de la versión {from} a la {to}",
  ],
  upgradeCounts: [
    "Taken over: {taken}. Your version stays: {kept}. Waiting for you: {waits}.",
    "Übernommen: {taken}. Deine Fassung bleibt: {kept}. Wartet auf dich: {waits}.",
    "Repris : {taken}. Votre version reste : {kept}. En attente de vous : {waits}.",
    "Incorporado: {taken}. Se queda tu versión: {kept}. Pendiente de ti: {waits}.",
  ],
  noEarlier: [
    "The shop has some of this already and never took over an earlier version. So every difference waits for you.",
    "Der Shop hat einiges davon schon und hat noch keine frühere Version übernommen. Deshalb wartet jeder Unterschied auf dich.",
    "La boutique en a déjà une partie et n’a jamais repris de version antérieure. Chaque différence attend donc votre choix.",
    "La tienda ya tiene parte de esto y nunca adoptó una versión anterior. Por eso cada diferencia espera tu decisión.",
  ],
  sameNumber: [
    "Both sides have a version {version} with other content. Only yours can stay; ask the publisher for a higher version.",
    "Beide Seiten haben eine Version {version} mit anderem Inhalt. Nur deine kann bleiben; bitte den Herausgeber um eine höhere.",
    "Les deux côtés ont une version {version} au contenu différent. Seule la vôtre peut rester ; demandez-en une supérieure à l’éditeur.",
    "Ambas partes tienen una versión {version} con otro contenido. Solo puede quedar la tuya; pide al editor una superior.",
  ],
  mentions: [
    "These arrive and speak of it: {names}",
    "Das kommt mit und spricht davon: {names}",
    "Ces éléments arrivent et en parlent : {names}",
    "Esto llega y habla de ello: {names}",
  ],
  takeIt: [
    "Take it over after all",
    "Doch übernehmen",
    "Reprendre malgré tout",
    "Incorporarlo de todos modos",
  ],
  settled: [
    "Your shop keeps the values it stated before: {names}",
    "Dein Shop behält die Werte, die er früher angegeben hat: {names}",
    "Votre boutique garde les valeurs indiquées auparavant : {names}",
    "Tu tienda conserva los valores que ya indicó: {names}",
  ],
  there: ["already there", "schon da", "déjà là", "ya está"],
  permission: [
    "I approve these permissions ({count})",
    "Ich gebe diese Berechtigungen frei ({count})",
    "J’approuve ces droits ({count})",
    "Apruebo estos permisos ({count})",
  ],
  price: [
    "I approve these prices and conditions ({count})",
    "Ich gebe diese Preise und Konditionen frei ({count})",
    "J’approuve ces prix et conditions ({count})",
    "Apruebo estos precios y condiciones ({count})",
  ],
  address: [
    "I approve these addresses of others ({count})",
    "Ich gebe diese fremden Adressen frei ({count})",
    "J’approuve ces adresses de tiers ({count})",
    "Apruebo estas direcciones ajenas ({count})",
  ],
  noAddress: [
    "It calls or writes to no address of others.",
    "Es ruft keine fremde Adresse auf und schreibt an keine.",
    "Il n’appelle ni ne contacte aucune adresse de tiers.",
    "No llama ni escribe a ninguna dirección ajena.",
  ],
  against: [
    "This keeps the package from the sandbox:",
    "Das hält das Paket von der Sandbox fern:",
    "Ceci empêche la reprise du paquet :",
    "Esto impide adoptar el paquete:",
  ],
  import: [
    "Import into the sandbox",
    "In die Sandbox übernehmen",
    "Importer dans l’espace de test",
    "Importar al entorno de pruebas",
  ],
  replayed: [
    "The sandbox already holds exactly this version. Nothing to do.",
    "Die Sandbox enthält genau diese Version schon. Es gibt nichts zu tun.",
    "L’espace de test contient déjà exactement cette version. Rien à faire.",
    "El entorno de pruebas ya contiene exactamente esta versión. No hay nada que hacer.",
  ],
  imported: [
    "The business is in the sandbox. Test it there and release it.",
    "Das Geschäft liegt in der Sandbox. Teste es dort und veröffentliche es.",
    "L’activité est dans l’espace de test. Essayez-la, puis publiez-la.",
    "El negocio está en el entorno de pruebas. Pruébalo allí y publícalo.",
  ],
  off: [
    "Switched off until you switch them on: {names}",
    "Ausgeschaltet, bis du sie einschaltest: {names}",
    "Désactivés jusqu’à ce que vous les activiez : {names}",
    "Desactivados hasta que los actives: {names}",
  ],
  unchecked: [
    "Check these values yourself: {names}",
    "Prüfe diese Werte selbst: {names}",
    "Vérifiez ces valeurs vous-même : {names}",
    "Comprueba tú estos valores: {names}",
  ],
  stock: [
    "Products arrive without stock. Enter it after the release.",
    "Produkte kommen ohne Bestand an. Trage ihn nach der Veröffentlichung ein.",
    "Les produits arrivent sans stock. Saisissez-le après la publication.",
    "Los productos llegan sin existencias. Indícalas después de publicar.",
  ],
  show: [
    "Show the changes",
    "Änderungen zeigen",
    "Afficher les modifications",
    "Mostrar los cambios",
  ],
  none: [
    "There is no business.json in it, so it is no package.",
    "Darin liegt keine business.json, also ist es kein Paket.",
    "Il ne contient pas de business.json, ce n’est donc pas un paquet.",
    "No contiene ningún business.json, así que no es un paquete.",
  ],
  several: [
    "It holds several packages. Choose the folder of one.",
    "Darin liegen mehrere Pakete. Wähle den Ordner von einem.",
    "Il contient plusieurs paquets. Choisissez le dossier de l’un d’eux.",
    "Contiene varios paquetes. Elige la carpeta de uno.",
  ],
  large: [
    "The files are larger than a package can be.",
    "Die Dateien sind größer, als ein Paket sein kann.",
    "Les fichiers dépassent la taille d’un paquet.",
    "Los archivos superan el tamaño de un paquete.",
  ],
  text: [
    "One of the files cannot be read.",
    "Eine der Dateien lässt sich nicht lesen.",
    "L’un des fichiers est illisible.",
    "Uno de los archivos no se puede leer.",
  ],
} as const satisfies Record<string, Words>;

/** What a place of a unit is called where a person approves its value; another place is shown by its path. */
const places: Record<string, Words> = {
  price_decimal: ["Price", "Preis", "Prix", "Precio"],
  list_price_decimal: [
    "List price",
    "Listenpreis",
    "Prix catalogue",
    "Precio de lista",
  ],
  regulation_price_decimal: [
    "Lowest price of 30 days",
    "Niedrigster Preis der letzten 30 Tage",
    "Prix le plus bas sur 30 jours",
    "Precio más bajo de 30 días",
  ],
  tax_rate_decimal: [
    "Tax rate in %",
    "Steuersatz in %",
    "Taux de TVA en %",
    "Tipo impositivo en %",
  ],
  amount: ["Reduction", "Nachlass", "Réduction", "Descuento"],
  source: [
    "Program of the rule",
    "Programm der Regel",
    "Programme de la règle",
    "Programa de la regla",
  ],
  "priceRules › source": [
    "Program of the price rule, or its digest once compiled",
    "Programm der Preisregel, übersetzt nur seine Prüfsumme",
    "Programme de la règle de prix, ou son empreinte une fois compilé",
    "Programa de la regla de precio, o su huella si está compilado",
  ],
  "commerceHooks › source": [
    "Program for the cart, or its digest once compiled",
    "Programm für den Warenkorb, übersetzt nur seine Prüfsumme",
    "Programme pour le panier, ou son empreinte une fois compilé",
    "Programa para el carrito, o su huella si está compilado",
  ],
  "commerceHooks › program › source": [
    "Program for the cart",
    "Programm für den Warenkorb",
    "Programme pour le panier",
    "Programa para el carrito",
  ],
  "configuration › wasmSource": [
    "Program for the surcharge",
    "Programm für den Aufpreis",
    "Programme du supplément",
    "Programa del recargo",
  ],
};
/** The value a model uses for a parameter the offer does not state. */
const preset: Words = [
  "{name}, unless the offer states it",
  "{name}, wenn das Angebot es nicht nennt",
  "{name}, si l’offre ne l’indique pas",
  "{name}, si la oferta no lo indica",
];
const PRESET = /^definitions › parameters › (.+) › default$/;
const changes: Record<NonNullable<PackedUnit["change"]>, Words> = {
  new: ["New", "Neu", "Nouveau", "Nuevo"],
  same: ["Unchanged", "Unverändert", "Inchangé", "Sin cambios"],
  changed: ["Changed", "Geändert", "Modifié", "Modificado"],
};
/** What becomes of a part of the package. */
const states: Record<State, Words> = {
  waits: [
    "Waits for you",
    "Wartet auf dich",
    "En attente de vous",
    "Pendiente de ti",
  ],
  refused: [
    "Cannot arrive in this shop",
    "Kann in diesem Shop nicht ankommen",
    "Ne peut pas arriver dans cette boutique",
    "No puede llegar a esta tienda",
  ],
  taken: ["Is taken over", "Wird übernommen", "Est repris", "Se incorpora"],
  merged: [
    "Is taken over, and your changes in it stay",
    "Wird übernommen, und deine Änderungen darin bleiben",
    "Est repris, et vos modifications y restent",
    "Se incorpora y tus cambios en él se conservan",
  ],
  new: [
    "New in your shop",
    "Neu in deinem Shop",
    "Nouveau dans votre boutique",
    "Nuevo en tu tienda",
  ],
  kept: [
    "Your version stays",
    "Deine Fassung bleibt",
    "Votre version reste",
    "Se queda tu versión",
  ],
  dropped: [
    "No longer part of the origin; stays in your shop",
    "Gehört nicht mehr zum Ursprung; bleibt in deinem Shop",
    "Ne fait plus partie de l’origine ; reste dans votre boutique",
    "Ya no forma parte del origen; se queda en tu tienda",
  ],
  gone: [
    "You deleted it, and it stays deleted",
    "Von dir gelöscht und bleibt gelöscht",
    "Vous l’avez supprimé, et il le reste",
    "Lo eliminaste y sigue eliminado",
  ],
  same: ["Already there", "Schon da", "Déjà là", "Ya está"],
};
const staying: Record<Preview["left"][number]["reason"], Words> = {
  inactive: ["not in use", "nicht in Gebrauch", "inutilisé", "sin uso"],
  undefined: [
    "has no definition of its own",
    "hat keine eigene Definition",
    "n’a pas de définition propre",
    "no tiene definición propia",
  ],
  standard: [
    "every shop has it",
    "hat jeder Shop",
    "présent dans chaque boutique",
    "lo tiene toda tienda",
  ],
  chosen: ["left out", "weggelassen", "retiré", "dejado fuera"],
};

const column = { "en-GB": 0, "de-DE": 1, "fr-FR": 2, "es-ES": 3 } as const;
export type PackageWord = keyof typeof words;

export function usePackageText() {
  const context = useLocale();
  const i = column[context.locale];
  return {
    ...context,
    column: i,
    p: (key: PackageWord, values: Record<string, string | number> = {}) =>
      Object.entries(values).reduce<string>(
        (text, [name, value]) => text.replaceAll(`{${name}}`, String(value)),
        words[key][i],
      ),
    change: (change: NonNullable<PackedUnit["change"]>) => changes[change][i],
    becomes: (state: State) => states[state][i],
    staying: (reason: Preview["left"][number]["reason"]) =>
      staying[reason]?.[i] ?? reason,
    approval: (kind: AskKind, count: number) =>
      words[kind][i].replace("{count}", String(count)),
    place: (path: string) => {
      const [, name] = PRESET.exec(path) ?? [];
      if (name) return preset[i].replace("{name}", name);
      return places[path]?.[i] ?? path;
    },
    /** The names of languages in the language of the reader. */
    languages: (codes: string[]) =>
      codes
        .map(
          (code) =>
            new Intl.DisplayNames([context.locale], { type: "language" }).of(
              code,
            ) ?? code,
        )
        .join(", "),
  };
}
