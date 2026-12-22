/** Why a release was refused, with the model, offer or product it names. The server states the reason and the name as `/release/<reason>/<name>`. */
const reasons: Record<string, readonly string[]> = {
  model: [
    "{name} is neither live nor part of this release. Select it too. Nothing was published.",
    "{name} ist weder live noch Teil dieser Veröffentlichung. Wähle es auch aus. Es wurde nichts veröffentlicht.",
    "{name} n’est ni en ligne ni dans cette publication. Sélectionnez-le aussi. Rien n’a été publié.",
    "{name} no está en vivo ni forma parte de esta publicación. Selecciónalo también. No se publicó nada.",
  ],
  offer: [
    "{name} is sold by an offer that is neither live nor part of this release. Select the offer too. Nothing was published.",
    "Das Angebot zu {name} ist weder live noch Teil dieser Veröffentlichung. Wähle es auch aus. Es wurde nichts veröffentlicht.",
    "L’offre de {name} n’est ni en ligne ni dans cette publication. Sélectionnez-la aussi. Rien n’a été publié.",
    "La oferta de {name} no está en vivo ni forma parte de esta publicación. Selecciónala también. No se publicó nada.",
  ],
  app: [
    "{name} is on sale and no longer works with an app version in this release. Release a version of the model that fits the app too, or leave the app out. Nothing was published.",
    "{name} ist im Verkauf und funktioniert mit einer App-Version aus dieser Veröffentlichung nicht mehr. Veröffentliche auch eine passende Version des Modells oder lass die App weg. Es wurde nichts veröffentlicht.",
    "{name} est en vente et ne fonctionne plus avec une version d’app de cette publication. Publiez aussi une version du modèle compatible avec l’app, ou laissez l’app de côté. Rien n’a été publié.",
    "{name} está a la venta y ya no funciona con una versión de app de esta publicación. Publica también una versión del modelo que encaje con la app, o deja la app fuera. No se publicó nada.",
  ],
  version: [
    "{name} is already live with other content. Publish your change in the sandbox as a new version. Nothing was published.",
    "{name} ist schon mit anderem Inhalt live. Veröffentliche deine Änderung in der Sandbox als neue Version. Es wurde nichts veröffentlicht.",
    "{name} est déjà en ligne avec un autre contenu. Publiez votre modification dans le bac à sable comme nouvelle version. Rien n’a été publié.",
    "{name} ya está en vivo con otro contenido. Publica tu cambio en el entorno de prueba como una nueva versión. No se publicó nada.",
  ],
  binding: [
    "{name} needs an app or a connection the live shop does not have. Select the app too, or connect its service first. Nothing was published.",
    "{name} braucht eine App oder Verbindung, die der Live-Shop nicht hat. Wähle die App auch aus oder verbinde zuerst ihren Dienst. Es wurde nichts veröffentlicht.",
    "{name} nécessite une app ou une connexion que la boutique en ligne n’a pas. Sélectionnez aussi l’app ou connectez d’abord son service. Rien n’a été publié.",
    "{name} necesita una app o una conexión que la tienda en vivo no tiene. Selecciona también la app o conecta antes su servicio. No se publicó nada.",
  ],
  rule: [
    "{name} is priced by a rule the live shop does not have. Add the rule to the live shop first. Nothing was published.",
    "Den Preis von {name} berechnet eine Regel, die der Live-Shop nicht hat. Lege die Regel zuerst im Live-Shop an. Es wurde nichts veröffentlicht.",
    "Le prix de {name} vient d’une règle que la boutique en ligne n’a pas. Ajoutez d’abord la règle à la boutique en ligne. Rien n’a été publié.",
    "El precio de {name} lo calcula una regla que la tienda en vivo no tiene. Añade antes la regla a la tienda en vivo. No se publicó nada.",
  ],
  product: [
    "{name} takes its price from a product that is neither live nor part of this release. Select the product too. Nothing was published.",
    "{name} bezieht seinen Preis aus einem Produkt, das weder live noch Teil dieser Veröffentlichung ist. Wähle das Produkt auch aus. Es wurde nichts veröffentlicht.",
    "{name} prend son prix d’un produit qui n’est ni en ligne ni dans cette publication. Sélectionnez aussi le produit. Rien n’a été publié.",
    "{name} toma su precio de un producto que no está en vivo ni forma parte de esta publicación. Selecciona también el producto. No se publicó nada.",
  ],
  size: [
    "This release has more changes than one release publishes ({name}). Release the catalogue in parts and what belongs together in one release.",
    "Diese Veröffentlichung enthält mehr Änderungen als in einem Schritt möglich ({name}). Veröffentliche den Katalog in Teilen und Zusammengehöriges in einem Schritt.",
    "Cette publication contient plus de modifications que possible en une fois ({name}). Publiez le catalogue en plusieurs parties et ce qui va ensemble en une seule fois.",
    "Esta publicación tiene más cambios de los que caben en una ({name}). Publica el catálogo por partes y lo que va junto en una sola publicación.",
  ],
};

/** The localized reason of a refused release; undefined for any other problem. */
export function releaseError(
  pointer: string | undefined,
  language: number,
): string | undefined {
  const [, reason, name] =
    /^\/release\/([a-z]+)\/(.+)$/.exec(pointer ?? "") ?? [];
  const text = reasons[reason ?? ""]?.[language];
  return text?.replace(
    "{name}",
    (name ?? "").replaceAll("~1", "/").replaceAll("~0", "~"),
  );
}

/** Refusals whose text is always the same. */
export const releaseErrors: Record<string, readonly string[]> = {
  "Live content changed; resolve before release": [
    "The live shop changed one of the selected parts in the meantime. Compare again before you release it.",
    "Einer der ausgewählten Teile wurde inzwischen im Live-Shop geändert. Vergleiche erneut, bevor du ihn veröffentlichst.",
    "L’un des éléments sélectionnés a changé entre-temps dans la boutique en ligne. Comparez à nouveau avant de publier.",
    "Una de las partes seleccionadas cambió entretanto en la tienda en vivo. Compara de nuevo antes de publicarla.",
  ],
  "This offer has changed since it was put in the cart; take it out and add it again":
    [
      "This offer has changed since you put it in the cart. Remove it and add it again to see its current terms. No order was placed.",
      "Dieses Angebot hat sich geändert, seit du es in den Warenkorb gelegt hast. Entferne es und lege es erneut hinein, um die aktuellen Bedingungen zu sehen. Es wurde nichts bestellt.",
      "Cette offre a changé depuis que vous l’avez ajoutée au panier. Retirez-la puis ajoutez-la de nouveau pour voir ses conditions actuelles. Aucune commande n’a été passée.",
      "Esta oferta ha cambiado desde que la añadiste al carrito. Quítala y añádela de nuevo para ver sus condiciones actuales. No se realizó ningún pedido.",
    ],
};
