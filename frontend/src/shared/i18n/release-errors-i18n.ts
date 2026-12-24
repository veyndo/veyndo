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
    "{name} is priced by a price rule that is neither live nor part of this release. Select the price rule too. Nothing was published.",
    "Den Preis von {name} berechnet eine Preisregel, die weder live noch Teil dieser Veröffentlichung ist. Wähle die Preisregel auch aus. Es wurde nichts veröffentlicht.",
    "Le prix de {name} vient d’une règle de prix qui n’est ni en ligne ni dans cette publication. Sélectionnez aussi la règle de prix. Rien n’a été publié.",
    "El precio de {name} lo calcula una regla de precio que no está en vivo ni forma parte de esta publicación. Selecciona también la regla de precio. No se publicó nada.",
  ],
  code: [
    "The live shop has the price rule {name} with another program. Give the changed rule a new version. Nothing was published.",
    "Der Live-Shop hat die Preisregel {name} mit einem anderen Programm. Gib der geänderten Regel eine neue Version. Es wurde nichts veröffentlicht.",
    "La boutique en ligne a la règle de prix {name} avec un autre programme. Donnez une nouvelle version à la règle modifiée. Rien n’a été publié.",
    "La tienda en vivo tiene la regla de precio {name} con otro programa. Da una versión nueva a la regla cambiada. No se publicó nada.",
  ],
  product: [
    "{name} takes its price from a product that is neither live nor part of this release. Select the product too. Nothing was published.",
    "{name} bezieht seinen Preis aus einem Produkt, das weder live noch Teil dieser Veröffentlichung ist. Wähle das Produkt auch aus. Es wurde nichts veröffentlicht.",
    "{name} prend son prix d’un produit qui n’est ni en ligne ni dans cette publication. Sélectionnez aussi le produit. Rien n’a été publié.",
    "{name} toma su precio de un producto que no está en vivo ni forma parte de esta publicación. Selecciona también el producto. No se publicó nada.",
  ],
  sale: [
    "The settings of the live shop sell {name}, and an offer in this release sells another version. Release the settings too. Nothing was published.",
    "Die Einstellungen des Live-Shops verkaufen {name}, und ein Angebot dieser Veröffentlichung verkauft eine andere Version. Veröffentliche auch die Einstellungen. Es wurde nichts veröffentlicht.",
    "Les paramètres de la boutique en ligne vendent {name}, et une offre de cette publication vend une autre version. Publiez aussi les paramètres. Rien n’a été publié.",
    "Los ajustes de la tienda en vivo venden {name}, y una oferta de esta publicación vende otra versión. Publica también los ajustes. No se publicó nada.",
  ],
  origin: [
    "{name} belongs to the business whose origin you release, and is neither live nor part of this release. Select it too. Nothing was published.",
    "{name} gehört zu dem Geschäft, dessen Herkunft du veröffentlichst, und ist weder live noch Teil dieser Veröffentlichung. Wähle es auch aus. Es wurde nichts veröffentlicht.",
    "{name} fait partie de l’activité dont vous publiez l’origine et n’est ni en ligne ni dans cette publication. Sélectionnez-le aussi. Rien n’a été publié.",
    "{name} pertenece al negocio cuyo origen publicas y no está en vivo ni forma parte de esta publicación. Selecciónalo también. No se publicó nada.",
  ],
  business: [
    "The sandbox changed {name}, which belongs to the business whose origin you release. Select it too. Nothing was published.",
    "Die Sandbox hat {name} geändert, und das gehört zu dem Geschäft, dessen Herkunft du veröffentlichst. Wähle es auch aus. Es wurde nichts veröffentlicht.",
    "L’espace de test a modifié {name}, qui fait partie de l’activité dont vous publiez l’origine. Sélectionnez-le aussi. Rien n’a été publié.",
    "El entorno de pruebas cambió {name}, que pertenece al negocio cuyo origen publicas. Selecciónalo también. No se publicó nada.",
  ],
  unit: [
    "{name} does not fit the live shop as it is now. Leave it out or correct it first. Nothing was changed.",
    "{name} passt nicht zum Live-Shop, wie er jetzt ist. Lass es weg oder berichtige es zuerst. Es wurde nichts geändert.",
    "{name} ne convient pas à la boutique en ligne telle qu’elle est. Laissez-le de côté ou corrigez-le d’abord. Rien n’a été modifié.",
    "{name} no encaja con la tienda en vivo tal como está. Déjalo fuera o corrígelo antes. No se cambió nada.",
  ],
  needed: [
    "A business model on sale needs {name}. Leave it as it is. Nothing was changed.",
    "Ein Geschäftsmodell im Verkauf braucht {name}. Lass es, wie es ist. Es wurde nichts geändert.",
    "Un modèle commercial en vente a besoin de {name}. Laissez-le tel quel. Rien n’a été modifié.",
    "Un modelo de negocio a la venta necesita {name}. Déjalo como está. No se cambió nada.",
  ],
  live: [
    "The live shop changed {name} since you compared. Compare again before you release it.",
    "Im Live-Shop wurde {name} geändert, seit du verglichen hast. Vergleiche erneut, bevor du es veröffentlichst.",
    "La boutique en ligne a modifié {name} depuis votre comparaison. Comparez à nouveau avant de publier.",
    "La tienda en vivo cambió {name} desde que comparaste. Compara de nuevo antes de publicar.",
  ],
  number: [
    "The product number of {name} already belongs to another product of the live shop. Change one of the two numbers. Nothing was changed.",
    "Die Produktnummer von {name} gehört im Live-Shop schon zu einem anderen Produkt. Ändere eine der beiden Nummern. Es wurde nichts geändert.",
    "Le numéro de produit de {name} appartient déjà à un autre produit de la boutique en ligne. Modifiez l’un des deux numéros. Rien n’a été modifié.",
    "El número de producto de {name} ya pertenece a otro producto de la tienda en vivo. Cambia uno de los dos números. No se cambió nada.",
  ],
  file: [
    "The file of {name} was deleted in the live shop and cannot come back. Leave it as it is. Nothing was changed.",
    "Die Datei von {name} wurde im Live-Shop gelöscht und kann nicht zurückkommen. Lass es, wie es ist. Es wurde nichts geändert.",
    "Le fichier de {name} a été supprimé dans la boutique en ligne et ne peut pas revenir. Laissez-le tel quel. Rien n’a été modifié.",
    "El archivo de {name} se eliminó en la tienda en vivo y no puede volver. Déjalo como está. No se cambió nada.",
  ],
  takeback: [
    "{name} would not be what it was before the release, so nothing was changed. Leave it as it is.",
    "{name} wäre nicht so, wie es vor der Veröffentlichung war. Deshalb wurde nichts geändert. Lass es, wie es ist.",
    "{name} ne serait pas tel qu’avant la publication, donc rien n’a été modifié. Laissez-le tel quel.",
    "{name} no quedaría como antes de la publicación, así que no se cambió nada. Déjalo como está.",
  ],
  taken: [
    "This release was taken back already.",
    "Diese Veröffentlichung wurde schon zurückgenommen.",
    "Cette publication a déjà été annulée.",
    "Esta publicación ya se revirtió.",
  ],
  looked: [
    "The shop changed since you looked. Look again.",
    "Der Shop hat sich geändert, seit du nachgesehen hast. Sieh noch einmal nach.",
    "La boutique a changé depuis votre lecture. Vérifiez à nouveau.",
    "La tienda cambió desde que la miraste. Revísala de nuevo.",
  ],
  nothing: [
    "Nothing of this release goes back.",
    "Von dieser Veröffentlichung kommt nichts zurück.",
    "Rien de cette publication n’est annulé.",
    "No se revierte nada de esta publicación.",
  ],
  renews: [
    "{name} cannot go on sale in this shop: one of its products has a subscription plan here, and not everything in the offer can renew with it. Switch the plan off, or publish a version of the offer without what cannot renew. Nothing was published.",
    "{name} kann in diesem Shop nicht verkauft werden: Eines der Produkte hat hier einen Abonnement-Plan, und nicht alles in dem Angebot kann sich damit verlängern. Schalte den Plan aus oder veröffentliche eine Version des Angebots ohne das, was sich nicht verlängern kann. Es wurde nichts veröffentlicht.",
    "{name} ne peut pas être vendu dans cette boutique : l’un de ses produits y a un plan d’abonnement, et tout ce que contient l’offre ne peut pas être renouvelé avec lui. Désactivez le plan ou publiez une version de l’offre sans ce qui ne peut pas être renouvelé. Rien n’a été publié.",
    "{name} no puede venderse en esta tienda: uno de sus productos tiene aquí un plan de suscripción, y no todo lo que contiene la oferta puede renovarse con él. Desactiva el plan o publica una versión de la oferta sin lo que no puede renovarse. No se publicó nada.",
  ],
  values: [
    "{name} would lose values its earlier version does not know. Say whether it goes back or stays. Nothing was changed.",
    "{name} würde Werte verlieren, die die frühere Version nicht kennt. Entscheide, ob die App zurückgeht oder bleibt. Es wurde nichts geändert.",
    "{name} perdrait des valeurs que la version précédente ne connaît pas. Dites si l’app revient ou reste. Rien n’a été modifié.",
    "{name} perdería valores que la versión anterior no conoce. Di si la app vuelve o se queda. No se cambió nada.",
  ],
  size: [
    "This release has more changes than one release publishes ({name}). Release the catalogue in parts and what belongs together in one release.",
    "Diese Veröffentlichung enthält mehr Änderungen als in einem Schritt möglich ({name}). Veröffentliche den Katalog in Teilen und Zusammengehöriges in einem Schritt.",
    "Cette publication contient plus de modifications que possible en une fois ({name}). Publiez le catalogue en plusieurs parties et ce qui va ensemble en une seule fois.",
    "Esta publicación tiene más cambios de los que caben en una ({name}). Publica el catálogo por partes y lo que va junto en una sola publicación.",
  ],
};

/** A unit refused by its own writer: the sentence of the writer says more than the name of the unit. */
export const ofWriter = (pointer: string | undefined) =>
  !!pointer?.startsWith("/release/unit/");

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
  "Workflow removes an active order state": [
    "Open orders are in a state this order workflow does not have. Nothing was changed.",
    "Offene Bestellungen sind in einem Status, den dieser Bestellablauf nicht hat. Es wurde nichts geändert.",
    "Des commandes ouvertes ont un statut que ce flux de commandes n’a pas. Rien n’a été modifié.",
    "Hay pedidos abiertos en un estado que este flujo de pedidos no tiene. No se cambió nada.",
  ],
  "Publish the variant's parent product in the same release first": [
    "The product this variant belongs to is missing in the live shop. Select it too. Nothing was changed.",
    "Das Produkt, zu dem diese Variante gehört, fehlt im Live-Shop. Wähle es auch aus. Es wurde nichts geändert.",
    "Le produit auquel appartient cette variante manque dans la boutique en ligne. Sélectionnez-le aussi. Rien n’a été modifié.",
    "El producto al que pertenece esta variante falta en la tienda en vivo. Selecciónalo también. No se cambió nada.",
  ],
  "Category unavailable in this shop": [
    "A category of this product does not exist in this shop.",
    "Eine Kategorie dieses Produkts gibt es in diesem Shop nicht.",
    "Une catégorie de ce produit n’existe pas dans cette boutique.",
    "Una categoría de este producto no existe en esta tienda.",
  ],
  "This release changed something your role may not see; leave it as it is or ask somebody who may":
    [
      "This release changed something your role may not see. Leave it as it is, or ask somebody who may.",
      "Diese Veröffentlichung hat etwas geändert, das deine Rolle nicht sehen darf. Lass es, wie es ist, oder frage jemanden, der es darf.",
      "Cette publication a modifié quelque chose que votre rôle ne peut pas voir. Laissez-le tel quel ou demandez à quelqu’un qui le peut.",
      "Esta publicación cambió algo que tu rol no puede ver. Déjalo como está o pregunta a alguien que pueda.",
    ],
  "Live content changed; resolve before release": [
    "The live shop changed one of the selected parts in the meantime. Compare again before you release it.",
    "Einer der ausgewählten Teile wurde inzwischen im Live-Shop geändert. Vergleiche erneut, bevor du ihn veröffentlichst.",
    "L’un des éléments sélectionnés a changé entre-temps dans la boutique en ligne. Comparez à nouveau avant de publier.",
    "Una de las partes seleccionadas cambió entretanto en la tienda en vivo. Compara de nuevo antes de publicarla.",
  ],
};
