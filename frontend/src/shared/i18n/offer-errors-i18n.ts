/** Why the shop refuses an offer in the cart, a reserved time or a change to an offer, and what the buyer or merchant does next. */
import { measures } from "./measures";

const differs = [
  "This item no longer matches the offer of the shop. Remove it from the cart and add the offer again.",
  "Dieser Artikel stimmt nicht mit dem Angebot des Shops überein. Entferne ihn aus dem Warenkorb und lege das Angebot erneut hinein.",
  "Cet article ne correspond plus à l’offre de la boutique. Retirez-le du panier et ajoutez à nouveau l’offre.",
  "Este artículo ya no coincide con la oferta de la tienda. Quítalo del carrito y vuelve a añadir la oferta.",
] as const;
const anotherTime = [
  "The reservation of this time has ended or differs from the one in the cart. Reserve the time again.",
  "Die Reservierung dieser Zeit ist abgelaufen oder weicht vom Warenkorb ab. Reserviere die Zeit erneut.",
  "La réservation de ce créneau a expiré ou diffère de celle du panier. Réservez à nouveau le créneau.",
  "La reserva de este horario ha caducado o no coincide con la del carrito. Vuelve a reservar el horario.",
] as const;
const tooMany = [
  "You have reserved as many times as one cart can hold. Order or release one first.",
  "Du hast so viele Zeiten reserviert, wie ein Warenkorb halten kann. Bestelle oder löse zuerst eine davon.",
  "Vous avez réservé autant de créneaux qu’un panier peut en garder. Commandez-en ou libérez-en un d’abord.",
  "Has reservado todos los horarios que admite un carrito. Pide o libera uno primero.",
] as const;

/** `{time}` is what the booking has to be longer than. */
const bookLonger = [
  "The access in this offer would end before it begins. Choose a time longer than {time}.",
  "Der Zugang in diesem Angebot würde enden, bevor er beginnt. Wähle eine Zeit, die länger als {time} ist.",
  "L’accès compris dans cette offre se terminerait avant de commencer. Choisissez une durée de plus de {time}.",
  "El acceso incluido en esta oferta terminaría antes de empezar. Elige un tiempo de más de {time}.",
] as const;

/** Why an offer refuses the chosen time, when the refusal names a number of minutes. */
export function offerError(
  pointer: string | undefined,
  language: number,
  locale: string,
): string | undefined {
  const minutes = /^\/offer\/bookLonger\/(\d+)$/.exec(pointer ?? "")?.[1];
  return minutes
    ? bookLonger[language]?.replace(
        "{time}",
        measures(locale).span(Number(minutes) * 60),
      )
    : undefined;
}

/** The storefront answers this one with a second order. */
export const ORDERED_ALONE =
  "This offer is ordered on its own; order the other items separately";

export const offerErrors: Record<string, readonly string[]> = {
  "Insufficient stock": [
    "This quantity is no longer available. Choose another quantity or variant.",
    "Diese Menge ist nicht mehr verfügbar. Wähle eine andere Menge oder Variante.",
    "Cette quantité n’est plus disponible. Choisissez une autre quantité ou variante.",
    "Esta cantidad ya no está disponible. Elige otra cantidad o variante.",
  ],
  "The cart does not hold this part of an offer; reload the cart": [
    "The cart has changed and no longer holds this part of the offer. Reload it.",
    "Der Warenkorb hat sich geändert und enthält diesen Teil des Angebots nicht mehr. Lade ihn neu.",
    "Le panier a changé et ne contient plus cette partie de l’offre. Rechargez-le.",
    "El carrito ha cambiado y ya no contiene esta parte de la oferta. Vuelve a cargarlo.",
  ],
  "The access in this offer would end before it begins whatever time you choose, so the offer cannot be bought":
    [
      "The access in this offer would end before it begins, whatever time you choose. The shop has to change the offer first.",
      "Der Zugang in diesem Angebot würde enden, bevor er beginnt, egal welche Zeit du wählst. Der Shop muss das Angebot erst ändern.",
      "L’accès compris dans cette offre se terminerait avant de commencer, quelle que soit la durée choisie. La boutique doit d’abord modifier l’offre.",
      "El acceso incluido en esta oferta terminaría antes de empezar, elijas el tiempo que elijas. La tienda tiene que cambiar antes la oferta.",
    ],
  "This product is sold for a time; choose the time in its offer": [
    "This product is booked for a time. Open its offer and choose the time there.",
    "Dieses Produkt wird für eine Zeit gebucht. Öffne das Angebot und wähle dort die Zeit.",
    "Ce produit se réserve pour un créneau. Ouvrez son offre et choisissez-y le créneau.",
    "Este producto se reserva para un horario. Abre su oferta y elige allí el horario.",
  ],
  "This product is not sold on its own; choose it in its offer": [
    "This product is not sold on its own. Open its offer and choose it there.",
    "Dieses Produkt gibt es nicht einzeln. Öffne das Angebot und wähle es dort.",
    "Ce produit n’est pas vendu seul. Ouvrez son offre et choisissez-le.",
    "Este producto no se vende por separado. Abre su oferta y elígelo allí.",
  ],
  "The time is reserved for the quantity in the cart; take the offer out and reserve the time for another quantity":
    [
      "The time is reserved for this quantity. For another quantity, remove the offer from the cart and reserve again.",
      "Die Zeit ist für diese Menge reserviert. Nimm das Angebot für eine andere Menge aus dem Warenkorb und reserviere neu.",
      "Le créneau est réservé pour cette quantité. Pour une autre quantité, retirez l’offre du panier et réservez à nouveau.",
      "El horario está reservado para esta cantidad. Para otra cantidad, quita la oferta del carrito y reserva de nuevo.",
    ],
  "This shop does not sell this offer": [
    "This shop does not sell this offer. Remove it from the cart.",
    "Dieser Shop verkauft dieses Angebot nicht. Entferne es aus dem Warenkorb.",
    "Cette boutique ne vend pas cette offre. Retirez-la du panier.",
    "Esta tienda no vende esta oferta. Quítala del carrito.",
  ],
  "This offer is no longer sold; take it out of the cart": [
    "This offer is no longer sold. Remove it from the cart.",
    "Dieses Angebot wird nicht mehr verkauft. Entferne es aus dem Warenkorb.",
    "Cette offre n’est plus en vente. Retirez-la du panier.",
    "Esta oferta ya no se vende. Quítala del carrito.",
  ],
  "This offer has changed since it was put in the cart; take it out and add it again":
    [
      "This offer has changed since you put it in the cart. Remove it and add it again to see the current price and terms.",
      "Dieses Angebot hat sich geändert, seit es im Warenkorb liegt. Entferne es und lege es erneut hinein, um Preis und Bedingungen von heute zu sehen.",
      "Cette offre a changé depuis son ajout au panier. Retirez-la et ajoutez-la à nouveau pour voir le prix et les conditions actuels.",
      "Esta oferta ha cambiado desde que la pusiste en el carrito. Quítala y añádela de nuevo para ver el precio y las condiciones actuales.",
    ],
  "This offer cannot be bought yet because the shop has not priced all of its parts":
    [
      "This offer cannot be bought yet. The shop has to name a price for each of its parts.",
      "Dieses Angebot ist noch nicht kaufbar. Der Shop muss für jeden Teil einen Preis festlegen.",
      "Cette offre n’est pas encore disponible à l’achat. La boutique doit fixer un prix pour chacune de ses parties.",
      "Esta oferta aún no se puede comprar. La tienda debe fijar un precio para cada una de sus partes.",
    ],
  "This item differs from the published offer; take it out of the cart and add the offer again":
    differs,
  "The product of this item does not belong to the published offer; take it out of the cart and add the offer again":
    differs,
  "The shop sets how long this part of the offer runs; take the offer out of the cart and add it again":
    differs,
  "The price in the cart differs from the published price of this offer": [
    "The price in the cart differs from the published price of this offer. Remove it from the cart and add it again.",
    "Der Preis im Warenkorb weicht vom veröffentlichten Preis dieses Angebots ab. Entferne es aus dem Warenkorb und lege es erneut hinein.",
    "Le prix du panier diffère du prix publié de cette offre. Retirez-la du panier et ajoutez-la à nouveau.",
    "El precio del carrito no coincide con el precio publicado de esta oferta. Quítala del carrito y vuelve a añadirla.",
  ],
  "This offer needs a time; choose one before adding it to the cart": [
    "This offer is booked for a time. Choose one before you add it to the cart.",
    "Dieses Angebot wird für eine Zeit gebucht. Wähle sie, bevor du es in den Warenkorb legst.",
    "Cette offre se réserve pour un créneau. Choisissez-en un avant de l’ajouter au panier.",
    "Esta oferta se reserva para un horario. Elígelo antes de añadirla al carrito.",
  ],
  "This offer is no longer sold, so it cannot be ordered again": [
    "The shop no longer sells this offer, so it cannot be ordered again.",
    "Der Shop verkauft dieses Angebot nicht mehr. Es lässt sich deshalb nicht erneut bestellen.",
    "La boutique ne vend plus cette offre. Elle ne peut donc pas être commandée à nouveau.",
    "La tienda ya no vende esta oferta, así que no se puede volver a pedir.",
  ],
  "This offer is booked for a time; choose the time in the shop to order it again":
    [
      "This offer is booked for a time. Open it in the shop and choose a new time to order it again.",
      "Dieses Angebot wird für eine Zeit gebucht. Öffne es im Shop und wähle eine neue Zeit, um es erneut zu bestellen.",
      "Cette offre se réserve pour un créneau. Ouvrez-la dans la boutique et choisissez un nouveau créneau pour la commander à nouveau.",
      "Esta oferta se reserva para un horario. Ábrela en la tienda y elige un nuevo horario para volver a pedirla.",
    ],
  "The parts of this offer have changed; choose it in the shop to order it again":
    [
      "The parts of this offer have changed. Open it in the shop and add it to the cart there.",
      "Die Teile dieses Angebots haben sich geändert. Öffne es im Shop und lege es dort in den Warenkorb.",
      "Les parties de cette offre ont changé. Ouvrez-la dans la boutique et ajoutez-la au panier depuis là.",
      "Las partes de esta oferta han cambiado. Ábrela en la tienda y añádela al carrito desde allí.",
    ],
  "Reserve the time of this offer before ordering it": [
    "Reserve the time of this offer before you order it.",
    "Reserviere die Zeit dieses Angebots, bevor du es bestellst.",
    "Réservez le créneau de cette offre avant de la commander.",
    "Reserva el horario de esta oferta antes de pedirla.",
  ],
  "The time of this offer differs from the reserved one; reserve the time again":
    anotherTime,
  "The reservation of this time has ended or belongs to another cart; reserve the time again":
    anotherTime,
  "This offer is sold as a whole; add all of its parts in the same quantity": [
    "This offer is sold as a whole. Put all of its parts in the cart in the same quantity.",
    "Dieses Angebot gibt es nur als Ganzes. Lege alle Teile in derselben Menge in den Warenkorb.",
    "Cette offre se vend en un seul lot. Ajoutez toutes ses parties au panier en même quantité.",
    "Esta oferta solo se vende completa. Añade todas sus partes al carrito en la misma cantidad.",
  ],
  "Choose one of the parts; the cart holds two of them": [
    "Choose one of the parts; the cart holds two of them.",
    "Wähle einen der Teile; im Warenkorb liegen zwei davon.",
    "Choisissez une des parties ; le panier en contient deux.",
    "Elige una de las partes; el carrito contiene dos.",
  ],
  "Choose one of the parts before ordering": [
    "Choose one of the parts before ordering.",
    "Wähle vor dem Bestellen einen der Teile.",
    "Choisissez une des parties avant de commander.",
    "Elige una de las partes antes de hacer el pedido.",
  ],
  "This part is added later by itself; take it out of the cart": [
    "This part is added later by itself. Take it out of the cart.",
    "Dieser Teil kommt später von selbst dazu. Nimm ihn aus dem Warenkorb.",
    "Cette partie s’ajoute plus tard d’elle-même. Retirez-la du panier.",
    "Esta parte se añade después por sí sola. Quítala del carrito.",
  ],
  "An offer with a choice has no overall price; price each part": [
    "An offer with a choice has no overall price. Price each part.",
    "Ein Angebot mit Auswahl hat keinen Gesamtpreis. Gib jedem Teil einen Preis.",
    "Une offre à choix n’a pas de prix global. Donnez un prix à chaque partie.",
    "Una oferta con elección no tiene precio total. Pon precio a cada parte.",
  ],
  "This model leaves a choice or a condition open; sell it through an order": [
    "This model leaves a choice or a condition open. Sell it through an order.",
    "Dieses Modell lässt eine Wahl oder eine Bedingung offen. Verkaufe es über eine Bestellung.",
    "Ce modèle laisse un choix ou une condition ouverts. Vendez-le par une commande.",
    "Este modelo deja abierta una elección o una condición. Véndelo mediante un pedido.",
  ],
  "This offer cannot be bought because one of its parts renews by subscription and the others cannot renew with it":
    [
      "This offer cannot be bought at the moment. One of its parts renews by subscription and the others cannot renew with it.",
      "Dieses Angebot ist gerade nicht kaufbar. Einer seiner Teile verlängert sich als Abo, und die anderen können sich nicht mit ihm verlängern.",
      "Cette offre n’est pas disponible à l’achat pour le moment. Une de ses parties se renouvelle par abonnement et les autres ne peuvent pas se renouveler avec elle.",
      "Esta oferta no se puede comprar en este momento. Una de sus partes se renueva por suscripción y las demás no pueden renovarse con ella.",
    ],
  [ORDERED_ALONE]: [
    "This offer is ordered on its own. Order the other items separately.",
    "Dieses Angebot wird einzeln bestellt. Bestelle die anderen Artikel getrennt.",
    "Cette offre se commande seule. Commandez les autres articles séparément.",
    "Esta oferta se pide por separado. Pide los demás artículos aparte.",
  ],
  "This offer is not sold in the currency of the cart": [
    "This offer is not sold in the currency of your cart. Choose another currency.",
    "Dieses Angebot gibt es nicht in der Währung deines Warenkorbs. Wähle eine andere Währung.",
    "Cette offre n’est pas vendue dans la devise de votre panier. Choisissez une autre devise.",
    "Esta oferta no se vende en la moneda de tu carrito. Elige otra moneda.",
  ],
  "Open a cart first; a reserved time belongs to it": [
    "A reserved time belongs to a cart. Open a cart and reserve the time again.",
    "Eine reservierte Zeit gehört zu einem Warenkorb. Öffne einen Warenkorb und reserviere die Zeit erneut.",
    "Un créneau réservé appartient à un panier. Ouvrez un panier et réservez à nouveau.",
    "Un horario reservado pertenece a un carrito. Abre un carrito y reserva de nuevo.",
  ],
  "This cart is not open any more; start a new one": [
    "This cart is already ordered or closed. Start a new one.",
    "Dieser Warenkorb ist bereits bestellt oder geschlossen. Beginne einen neuen.",
    "Ce panier est déjà commandé ou fermé. Commencez-en un nouveau.",
    "Este carrito ya está pedido o cerrado. Empieza uno nuevo.",
  ],
  "One cart or buyer can hold 20 reservations and 100 places at a time; order or release one first":
    tooMany,
  "One visitor can hold 60 reservations and 300 places at a time; order or release one first":
    tooMany,
  "This offer is withdrawn; put it on sale again before agreeing on it": [
    "This offer is withdrawn. Put it on sale again before you agree on it.",
    "Dieses Angebot ist zurückgezogen. Verkaufe es wieder, bevor du es vereinbarst.",
    "Cette offre est retirée. Remettez-la en vente avant de la convenir.",
    "Esta oferta está retirada. Vuelve a ponerla a la venta antes de acordarla.",
  ],
  "This offer has changed; reload it first": [
    "Somebody changed this offer in the meantime. The list shows the current version now; check it and try again.",
    "Jemand hat dieses Angebot inzwischen geändert. Die Liste zeigt jetzt die aktuelle Version; prüfe sie und versuche es erneut.",
    "Cette offre a été modifiée entre-temps. La liste affiche maintenant la version actuelle ; vérifiez-la et réessayez.",
    "Alguien ha cambiado esta oferta mientras tanto. La lista muestra ahora la versión actual; revísala e inténtalo de nuevo.",
  ],
  "The new version changes nothing": [
    "Nothing has changed. Choose another product or other access terms.",
    "Es wurde nichts geändert. Wähle ein anderes Produkt oder andere Zugangsbedingungen.",
    "Rien n’a changé. Choisissez un autre produit ou d’autres conditions d’accès.",
    "No ha cambiado nada. Elige otro producto u otras condiciones de acceso.",
  ],
  "This order is not paid yet; its access rights start with the payment": [
    "This order is not paid yet. Its access rights start with the payment.",
    "Diese Bestellung ist noch nicht bezahlt. Ihre Zugangsrechte beginnen mit der Zahlung.",
    "Cette commande n’est pas encore payée. Ses droits d’accès commencent avec le paiement.",
    "Este pedido aún no está pagado. Sus derechos de acceso empiezan con el pago.",
  ],
  "Nothing covers this record yet: place the order or bind an agreement with this reference first":
    [
      "No order or agreement has this reference yet. Place the order or create an agreement with this reference first.",
      "Zu dieser Referenz gibt es weder Bestellung noch Vereinbarung. Lege zuerst die Bestellung oder eine Vereinbarung mit dieser Referenz an.",
      "Aucune commande ni aucun accord ne porte cette référence. Créez d’abord la commande ou un accord avec cette référence.",
      "Aún no hay ningún pedido ni acuerdo con esta referencia. Crea primero el pedido o un acuerdo con esta referencia.",
    ],
  "Some records of this shop have no agreement yet; take them over first": [
    "Some records have no agreement yet. Take them over first or complete them by hand.",
    "Einige Einträge haben noch keine Vereinbarung. Übernimm sie zuerst oder ergänze sie von Hand.",
    "Certaines entrées n’ont pas encore d’accord. Reprenez-les d’abord ou complétez-les à la main.",
    "Algunos registros aún no tienen acuerdo. Regístralos primero o complétalos a mano.",
  ],
  "This server writes on agreements only; a shop cannot switch that off": [
    "The operator of this server requires an agreement for every record. This cannot be switched off per shop.",
    "Der Betreiber dieses Servers verlangt für jeden Eintrag eine Vereinbarung. Das lässt sich pro Shop nicht abschalten.",
    "L’exploitant de ce serveur exige un accord pour chaque entrée. Ce réglage ne se désactive pas par boutique.",
    "El operador de este servidor exige un acuerdo para cada registro. No se puede desactivar por tienda.",
  ],
  "Goods are taken and given back by orders only; place or cancel an order instead":
    [
      "Only orders take goods out of stock and put them back. Cancel the order, or change the stock of the product.",
      "Nur Bestellungen entnehmen Ware und geben sie zurück. Storniere die Bestellung oder ändere den Bestand des Produkts.",
      "Seules les commandes prélèvent et rendent des articles. Annulez la commande ou modifiez le stock du produit.",
      "Solo los pedidos retiran y devuelven existencias. Cancela el pedido o cambia las existencias del producto.",
    ],
  "This order holds these goods in another quantity already": [
    "This order already holds another quantity of this product. Check the order and its returns.",
    "Diese Bestellung hält bereits eine andere Menge dieses Produkts. Prüfe die Bestellung und ihre Retouren.",
    "Cette commande retient déjà une autre quantité de ce produit. Vérifiez la commande et ses retours.",
    "Este pedido ya retiene otra cantidad de este producto. Revisa el pedido y sus devoluciones.",
  ],
  "A time must lie between the years 1970 and 9999, given in seconds": [
    "Choose a date between the years 1970 and 9999.",
    "Wähle ein Datum zwischen den Jahren 1970 und 9999.",
    "Choisissez une date entre les années 1970 et 9999.",
    "Elige una fecha entre los años 1970 y 9999.",
  ],
};

/** What the shop answered about an offer, in the language of the page around it; its own sentence where there is no other. */
export function offerRefusal(
  { detail, pointer }: { detail?: string; pointer?: string },
  locale: string,
): string | undefined {
  const language = Math.max(
    0,
    ["en", "de", "fr", "es"].indexOf(locale.slice(0, 2).toLowerCase()),
  );
  return (
    offerError(pointer, language, locale) ??
    offerErrors[detail ?? ""]?.[language] ??
    detail
  );
}
