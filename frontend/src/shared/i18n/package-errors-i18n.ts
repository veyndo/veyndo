/** Why a business package was refused or cannot be imported. The server states the reason and what it concerns as `/package/<reason>/<name>`; nothing was written in any of these cases. */
const reasons: Record<string, readonly string[]> = {
  // The files.
  missing: [
    "The package lacks its file {name}.",
    "Dem Paket fehlt seine Datei {name}.",
    "Il manque au paquet son fichier {name}.",
    "Al paquete le falta su archivo {name}.",
  ],
  unknown: [
    "The package does not name the file {name}. Take it out of the folder.",
    "Das Paket nennt die Datei {name} nicht. Nimm sie aus dem Ordner.",
    "Le paquet ne mentionne pas le fichier {name}. Retirez-le du dossier.",
    "El paquete no menciona el archivo {name}. Quítalo de la carpeta.",
  ],
  layout: [
    "{name} is not written the way a package writes its files. Get the original files.",
    "{name} ist nicht so geschrieben, wie ein Paket seine Dateien schreibt. Hol dir die Originaldateien.",
    "{name} n’est pas écrit comme un paquet écrit ses fichiers. Récupérez les fichiers d’origine.",
    "{name} no está escrito como un paquete escribe sus archivos. Consigue los archivos originales.",
  ],
  digest: [
    "{name} was changed after the package was made.",
    "{name} wurde geändert, nachdem das Paket erstellt war.",
    "{name} a été modifié après la création du paquet.",
    "{name} se modificó después de crear el paquete.",
  ],
  format: [
    "This installation reads another format of packages. One of the two needs a newer release.",
    "Diese Installation liest ein anderes Paketformat. Eine der beiden Seiten braucht eine neuere Version.",
    "Cette installation lit un autre format de paquets. L’un des deux côtés a besoin d’une version plus récente.",
    "Esta instalación lee otro formato de paquetes. Una de las dos necesita una versión más reciente.",
  ],
  size: [
    "This is more than one package can hold.",
    "Das ist mehr, als ein Paket fassen kann.",
    "C’est plus qu’un paquet ne peut contenir.",
    "Es más de lo que cabe en un paquete.",
  ],
  // The signature.
  unsigned: [
    "The package carries no signature of {name}.",
    "Das Paket trägt keine Signatur von {name}.",
    "Le paquet ne porte aucune signature de {name}.",
    "El paquete no lleva ninguna firma de {name}.",
  ],
  publisher: [
    "Somebody else signed this package than the publisher it names.",
    "Jemand anderes als der genannte Herausgeber hat dieses Paket signiert.",
    "Ce paquet est signé par quelqu’un d’autre que l’éditeur qu’il nomme.",
    "Este paquete lo firmó alguien distinto del editor que nombra.",
  ],
  key: [
    "This installation does not know the key {name}. Its operator can register it.",
    "Diese Installation kennt den Schlüssel {name} nicht. Der Betreiber kann ihn hinterlegen.",
    "Cette installation ne connaît pas la clé {name}. Son exploitant peut l’enregistrer.",
    "Esta instalación no conoce la clave {name}. Su operador puede registrarla.",
  ],
  revoked: [
    "The key {name} was revoked. Ask the publisher for a package signed with a current key.",
    "Der Schlüssel {name} wurde gesperrt. Bitte den Herausgeber um ein Paket mit einem aktuellen Schlüssel.",
    "La clé {name} a été révoquée. Demandez à l’éditeur un paquet signé avec une clé valide.",
    "La clave {name} fue revocada. Pide al editor un paquete firmado con una clave vigente.",
  ],
  signature: [
    "The signature with the key {name} does not fit these files.",
    "Die Signatur mit dem Schlüssel {name} passt nicht zu diesen Dateien.",
    "La signature avec la clé {name} ne correspond pas à ces fichiers.",
    "La firma con la clave {name} no corresponde a estos archivos.",
  ],
  // The approvals and values of the receiving shop.
  review: [
    "Check exactly this package and approve it.",
    "Prüfe genau dieses Paket und gib es frei.",
    "Vérifiez exactement ce paquet et approuvez-le.",
    "Comprueba exactamente este paquete y apruébalo.",
  ],
  contract: [
    "The contract statement at {name} is not approved yet.",
    "Die Vertragsangabe bei {name} ist noch nicht freigegeben.",
    "La clause de contrat à {name} n’est pas encore approuvée.",
    "La cláusula de contrato en {name} aún no está aprobada.",
  ],
  code: [
    "The page source at {name} is not approved yet.",
    "Die Seitenquelle bei {name} ist noch nicht freigegeben.",
    "La source de page à {name} n’est pas encore approuvée.",
    "La fuente de página en {name} aún no está aprobada.",
  ],
  permission: [
    "The permission at {name} is not approved yet.",
    "Die Berechtigung bei {name} ist noch nicht freigegeben.",
    "Le droit indiqué dans {name} n’est pas encore approuvé.",
    "El permiso de {name} aún no está aprobado.",
  ],
  price: [
    "The price or condition at {name} is not approved yet.",
    "Der Preis oder die Kondition bei {name} ist noch nicht freigegeben.",
    "Le prix ou la condition dans {name} n’est pas encore approuvé.",
    "El precio o la condición de {name} aún no está aprobado.",
  ],
  address: [
    "The address at {name} is not approved yet.",
    "Die Adresse bei {name} ist noch nicht freigegeben.",
    "L’adresse dans {name} n’est pas encore approuvée.",
    "La dirección de {name} aún no está aprobada.",
  ],
  input: [
    "Check the value of this shop for {name}.",
    "Prüfe den Wert dieses Shops für {name}.",
    "Vérifiez la valeur de cette boutique pour {name}.",
    "Comprueba el valor de esta tienda para {name}.",
  ],
  partner: [
    "Name a partner of your own for {name}: somebody else for each share of a bill, without spaces, no email address and not your shop.",
    "Nenn für {name} einen eigenen Partner: für jeden Anteil einer Rechnung einen anderen, ohne Leerzeichen, keine E-Mail-Adresse und nicht deinen Shop.",
    "Indiquez pour {name} un partenaire à vous : un autre pour chaque part d’une facture, sans espace, sans adresse e-mail et pas votre boutique.",
    "Indica para {name} un socio tuyo: uno distinto para cada parte de una factura, sin espacios, sin dirección de correo y no tu tienda.",
  ],
  // What the receiving shop is and has.
  version: [
    "The sandbox has {name} in this version already, with other content. Ask the publisher for a higher version.",
    "Die Sandbox hat {name} in dieser Version schon, mit anderem Inhalt. Bitte den Herausgeber um eine höhere Version.",
    "L’espace de test a déjà {name} dans cette version, avec un autre contenu. Demandez une version supérieure à l’éditeur.",
    "El entorno de pruebas ya tiene {name} en esta versión, con otro contenido. Pide al editor una versión superior.",
  ],
  older: [
    "The sandbox has a newer version of {name} already. An earlier one cannot follow it.",
    "Die Sandbox hat schon eine neuere Version von {name}. Eine frühere kann nicht darauf folgen.",
    "L’espace de test a déjà une version plus récente de {name}. Une version antérieure ne peut pas la suivre.",
    "El entorno de pruebas ya tiene una versión más reciente de {name}. Una anterior no puede seguirla.",
  ],
  behind: [
    "The live shop has a newer version of {name} than this sandbox. Import the package into a new sandbox.",
    "Der Live-Shop hat eine neuere Version von {name} als diese Sandbox. Übernimm das Paket in eine neue Sandbox.",
    "La boutique en ligne a une version de {name} plus récente que cet espace de test. Importez le paquet dans un nouvel espace de test.",
    "La tienda en vivo tiene una versión de {name} más reciente que este entorno de pruebas. Importa el paquete en un entorno nuevo.",
  ],
  language: [
    "Not every text of the business exists in the main language {name}.",
    "Nicht jeder Text des Geschäfts liegt in der Hauptsprache {name} vor.",
    "Tous les textes de l’activité n’existent pas dans la langue principale {name}.",
    "No todos los textos del negocio existen en el idioma principal {name}.",
  ],
  currency: [
    "The business states its prices in {name}, and this shop uses another currency.",
    "Das Geschäft nennt seine Preise in {name}, und dieser Shop nutzt eine andere Währung.",
    "L’activité indique ses prix en {name}, et cette boutique utilise une autre devise.",
    "El negocio indica sus precios en {name} y esta tienda usa otra moneda.",
  ],
  app: [
    "The business needs the app {name} exactly as its publisher had it. Install it first.",
    "Das Geschäft braucht die App {name} genau so, wie sie der Herausgeber hatte. Installiere sie zuerst.",
    "L’activité a besoin de l’app {name} telle que l’éditeur l’avait. Installez-la d’abord.",
    "El negocio necesita la app {name} tal como la tenía su editor. Instálala antes.",
  ],
  capability: [
    "The business needs {name}, which this installation does not have.",
    "Das Geschäft braucht {name}, und das hat diese Installation nicht.",
    "L’activité a besoin de {name}, que cette installation n’a pas.",
    "El negocio necesita {name}, que esta instalación no tiene.",
  ],
  model: [
    "This installation has no business model {name} as the publisher sells it.",
    "Diese Installation hat kein Geschäftsmodell {name}, wie es der Herausgeber verkauft.",
    "Cette installation n’a pas le modèle commercial {name} tel que l’éditeur le vend.",
    "Esta instalación no tiene el modelo de negocio {name} tal como lo vende el editor.",
  ],
  // The pages a business brought.
  page: [
    "The business brought no such page {name} into this shop. Look at its pages again.",
    "Das Geschäft hat diese Seite {name} nicht in diesen Shop gebracht. Sieh dir seine Seiten noch einmal an.",
    "L’activité n’a pas apporté cette page {name} dans cette boutique. Regardez de nouveau ses pages.",
    "El negocio no trajo esta página {name} a esta tienda. Vuelve a mirar sus páginas.",
  ],
  live: [
    "Pages are built and measured in the live shop. Release the sandbox first, then build {name} there.",
    "Seiten werden im Live-Shop gebaut und gemessen. Veröffentliche zuerst die Sandbox und baue {name} dann dort.",
    "Les pages sont construites et mesurées dans la boutique en ligne. Publiez d’abord l’espace de test, puis construisez-y {name}.",
    "Las páginas se construyen y se miden en la tienda en vivo. Publica primero el entorno de pruebas y construye allí {name}.",
  ],
  buildHost: [
    "This installation has no page verifier, so nobody can build and measure {name} here.",
    "Diese Installation hat keinen Seitenprüfer, also kann hier niemand {name} bauen und messen.",
    "Cette installation n’a pas de vérificateur de pages, donc personne ne peut construire et mesurer {name} ici.",
    "Esta instalación no tiene verificador de páginas, así que nadie puede construir y medir {name} aquí.",
  ],
  sameNumber: [
    "Your shop published {name} with other content, and a published version never changes. Keep yours, and ask the publisher for a higher version.",
    "Dein Shop hat {name} mit anderem Inhalt veröffentlicht, und eine veröffentlichte Version ändert sich nie. Behalte deine und bitte den Herausgeber um eine höhere.",
    "Votre boutique a publié {name} avec un autre contenu, et une version publiée ne change jamais. Gardez la vôtre et demandez-en une supérieure à l’éditeur.",
    "Tu tienda publicó {name} con otro contenido, y una versión publicada nunca cambia. Conserva la tuya y pide al editor una superior.",
  ],
  waits: [
    "{name} waits for a choice, and your role may not see it. Ask a person who may.",
    "{name} wartet auf eine Entscheidung, und deine Rolle darf es nicht sehen. Bitte jemanden, der es darf.",
    "{name} attend une décision, et votre rôle ne peut pas le voir. Adressez-vous à une personne qui le peut.",
    "{name} espera una decisión y tu rol no puede verlo. Pídeselo a alguien que pueda.",
  ],
  looked: [
    "The sandbox changed since you looked. Look again.",
    "Die Sandbox hat sich geändert, seit du nachgesehen hast. Sieh noch einmal nach.",
    "L’espace de test a changé depuis votre lecture. Vérifiez à nouveau.",
    "El entorno de pruebas cambió desde que lo miraste. Revísalo de nuevo.",
  ],
  number: [
    "The product number {name} is already taken in this shop. Give your product another number first.",
    "Die Produktnummer {name} ist in diesem Shop schon vergeben. Gib deinem Produkt zuerst eine andere Nummer.",
    "Le numéro de produit {name} est déjà pris dans cette boutique. Donnez d’abord un autre numéro à votre produit.",
    "El número de producto {name} ya está ocupado en esta tienda. Dale antes otro número a tu producto.",
  ],
  slug: [
    "The address {name} already belongs to another page of this shop. Give your page another address first.",
    "Die Adresse {name} gehört in diesem Shop schon zu einer anderen Seite. Gib deiner Seite zuerst eine andere Adresse.",
    "L’adresse {name} appartient déjà à une autre page de cette boutique. Donnez d’abord une autre adresse à votre page.",
    "La dirección {name} ya pertenece a otra página de esta tienda. Dale antes otra dirección a tu página.",
  ],
  invalid: [
    "This shop could not save {name} as it is. Ask the publisher for a corrected package.",
    "Dieser Shop könnte {name} so nicht speichern. Bitte den Herausgeber um ein korrigiertes Paket.",
    "Cette boutique ne pourrait pas enregistrer {name} tel quel. Demandez à l’éditeur un paquet corrigé.",
    "Esta tienda no podría guardar {name} tal como está. Pide al editor un paquete corregido.",
  ],
  // The shop that packs.
  preview: [
    "The business changed since you looked at it. Look again.",
    "Das Geschäft hat sich geändert, seit du es angesehen hast. Sieh erneut nach.",
    "L’activité a changé depuis que vous l’avez examinée. Vérifiez à nouveau.",
    "El negocio ha cambiado desde que lo miraste. Vuelve a mirar.",
  ],
  empty: [
    "This shop has no business to pack yet: it sells no business model and has no app, flow or rule of its own.",
    "Dieser Shop hat noch kein Geschäft zum Packen: Er verkauft kein Geschäftsmodell und hat keine eigene App, keinen Ablauf und keine Regel.",
    "Cette boutique n’a pas encore d’activité à exporter : elle ne vend aucun modèle commercial et n’a ni app, ni automatisation, ni règle propre.",
    "Esta tienda aún no tiene un negocio que exportar: no vende ningún modelo de negocio ni tiene app, flujo o regla propios.",
  ],
  identity: [
    "Write publisher and name in small letters, digits, - and _, and the version like 1.0.0.",
    "Schreib Herausgeber und Namen in Kleinbuchstaben, Ziffern, - und _ und die Version wie 1.0.0.",
    "Écrivez l’éditeur et le nom en minuscules, chiffres, - et _, et la version comme 1.0.0.",
    "Escribe el editor y el nombre en minúsculas, cifras, - y _, y la versión como 1.0.0.",
  ],
  title: [
    "The business needs a title in its main language and a licence.",
    "Das Geschäft braucht einen Titel in seiner Hauptsprache und eine Lizenz.",
    "L’activité a besoin d’un titre dans sa langue principale et d’une licence.",
    "El negocio necesita un título en su idioma principal y una licencia.",
  ],
  card: [
    "The title or the description of the business holds something that must not leave the shop.",
    "Titel oder Beschreibung des Geschäfts enthalten etwas, das den Shop nicht verlassen darf.",
    "Le titre ou la description de l’activité contient quelque chose qui ne doit pas quitter la boutique.",
    "El título o la descripción del negocio contiene algo que no debe salir de la tienda.",
  ],
  needed: [
    "{name} cannot stay behind, because something else in the business needs it.",
    "{name} kann nicht zurückbleiben, weil etwas anderes im Geschäft es braucht.",
    "{name} ne peut pas rester, car un autre élément de l’activité en a besoin.",
    "{name} no puede quedarse, porque otra parte del negocio lo necesita.",
  ],
};
/** A place that holds something a package may not have, or that waits for a decision. */
const held = [
  "{name} cannot travel in a package as it is.",
  "{name} kann so nicht in ein Paket.",
  "{name} ne peut pas voyager tel quel dans un paquet.",
  "{name} no puede viajar tal cual en un paquete.",
];

/** One reason in the language of the reader; undefined for one this release does not know. */
export const packageReason = (
  reason: string,
  name: string,
  language: number,
): string | undefined => reasons[reason]?.[language]?.replace("{name}", name);

/** The localized reason of a refused package; undefined for any other problem. */
export function packageError(
  pointer: string | undefined,
  language: number,
): string | undefined {
  const [, reason, name = ""] =
    /^\/package\/([A-Za-z]+)(?:\/(.*))?$/.exec(pointer ?? "") ?? [];
  if (!reason) return undefined;
  const place = name.replaceAll("~1", "/").replaceAll("~0", "~");
  return (
    packageReason(reason, place, language) ??
    held[language]?.replace("{name}", place)
  );
}
