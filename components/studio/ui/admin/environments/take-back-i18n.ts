/** What a person reads before a release goes back: what returns, what was changed since, what is switched off, what stays and what that means for buyers and data. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";

/** Order of the texts: EN, DE, FR, ES. */
const words = {
  takeBack: ["Take back", "Zurücknehmen", "Annuler", "Revertir"],
  title: [
    "Take back the release of {date}",
    "Veröffentlichung vom {date} zurücknehmen",
    "Annuler la publication du {date}",
    "Revertir la publicación del {date}",
  ],
  hint: [
    "The shop returns to what it was before this release. Orders, payments, stock and agreements stay as they are.",
    "Der Shop kehrt zum Stand vor dieser Veröffentlichung zurück. Bestellungen, Zahlungen, Bestand und Vereinbarungen bleiben, wie sie sind.",
    "La boutique revient à l’état d’avant cette publication. Les commandes, paiements, stocks et accords ne changent pas.",
    "La tienda vuelve al estado anterior a esta publicación. Los pedidos, pagos, existencias y acuerdos no cambian.",
  ],
  looking: [
    "Checking what would come back…",
    "Es wird geprüft, was zurückkommt …",
    "Vérification de ce qui serait rétabli…",
    "Comprobando qué se recuperaría…",
  ],
  waits: [
    "Waits for you",
    "Wartet auf dich",
    "En attente de vous",
    "Pendiente de ti",
  ],
  changedSince: [
    "Changed again since. Your later change stays unless you choose otherwise.",
    "Seitdem erneut geändert. Deine spätere Änderung bleibt, wenn du nichts anderes wählst.",
    "Modifié depuis. Votre modification ultérieure est conservée, sauf choix contraire.",
    "Se cambió de nuevo después. Tu cambio posterior se conserva salvo que elijas otra cosa.",
  ],
  deleted: [
    "Deleted since. Bring it back? A product comes back without stock.",
    "Seitdem gelöscht. Zurückholen? Ein Produkt kommt ohne Bestand zurück.",
    "Supprimé depuis. Le rétablir ? Un produit revient sans stock.",
    "Eliminado después. ¿Recuperarlo? Un producto vuelve sin existencias.",
  ],
  back: ["Comes back", "Kommt zurück", "Est rétabli", "Se recupera"],
  merged: [
    "Comes back together with what was changed since",
    "Kommt zurück, zusammen mit dem, was seitdem geändert wurde",
    "Est rétabli avec ce qui a été modifié depuis",
    "Se recupera junto con lo que se cambió después",
  ],
  sells: [
    "On sale again",
    "Wieder im Verkauf",
    "De nouveau en vente",
    "De nuevo a la venta",
  ],
  off: [
    "Is switched off, because this release brought it",
    "Wird ausgeschaltet, weil es mit dieser Veröffentlichung kam",
    "Est désactivé, car arrivé avec cette publication",
    "Se desactiva porque llegó con esta publicación",
  ],
  kept: [
    "Changed since and stays so",
    "Seitdem geändert und bleibt so",
    "Modifié depuis et conservé ainsi",
    "Se cambió después y se queda así",
  ],
  left: [
    "You leave this as it is",
    "Das lässt du, wie es ist",
    "Vous laissez ceci tel quel",
    "Lo dejas como está",
  ],
  stays: [
    "Stays as it is",
    "Bleibt, wie es ist",
    "Reste tel quel",
    "Se queda como está",
  ],
  same: [
    "Is already as it was before",
    "Ist schon so wie vorher",
    "Est déjà comme avant",
    "Ya está como antes",
  ],
  gone: [
    "Deleted since",
    "Seitdem gelöscht",
    "Supprimé depuis",
    "Eliminado después",
  ],
  forgotten: [
    "The shop no longer says that it took this business over. What came with it is listed here.",
    "Der Shop vermerkt nicht mehr, dass er dieses Geschäft übernommen hat. Was damit kam, steht hier.",
    "La boutique n’indique plus avoir repris cette activité. Ce qui est venu avec est indiqué ici.",
    "La tienda ya no indica que adoptó este negocio. Lo que llegó con él aparece aquí.",
  ],
  leaveIt: [
    "Leave this as it is",
    "Das so lassen",
    "Laisser tel quel",
    "Dejarlo como está",
  ],
  againstApp: [
    "{name} is on sale and would no longer work with the app as it was before. Nothing was changed.",
    "{name} ist im Verkauf und würde mit der App, wie sie vorher war, nicht mehr funktionieren. Es wurde nichts geändert.",
    "{name} est en vente et ne fonctionnerait plus avec l’app telle qu’elle était avant. Rien n’a été modifié.",
    "{name} está a la venta y ya no funcionaría con la app tal como era antes. No se cambió nada.",
  ],
  againstSale: [
    "The settings of the shop sell {name}, and the offer from before sells another version. Nothing was changed.",
    "Die Einstellungen des Shops verkaufen {name}, und das Angebot von vorher verkauft eine andere Version. Es wurde nichts geändert.",
    "Les paramètres de la boutique vendent {name}, et l’offre d’avant vend une autre version. Rien n’a été modifié.",
    "Los ajustes de la tienda venden {name}, y la oferta de antes vende otra versión. No se cambió nada.",
  ],
  againstModel: [
    "{name} would be on sale again, but the shop no longer has everything it needs, such as an app, its offer or a product. Nothing was changed.",
    "{name} käme wieder in den Verkauf, aber der Shop hat nicht mehr alles, was es braucht, etwa eine App, sein Angebot oder ein Produkt. Es wurde nichts geändert.",
    "{name} serait de nouveau en vente, mais la boutique n’a plus tout ce qu’il faut, par exemple une app, son offre ou un produit. Rien n’a été modifié.",
    "{name} volvería a la venta, pero la tienda ya no tiene todo lo que necesita, como una app, su oferta o un producto. No se cambió nada.",
  ],
  takeToo: [
    "Take this back too",
    "Das auch zurücknehmen",
    "Annuler ceci aussi",
    "Revertir esto también",
  ],
  reasonAdded: [
    "It has no switch. Remove it by hand if nobody uses it.",
    "Es hat keinen Schalter. Entferne es selbst, wenn es niemand benutzt.",
    "Il n’a pas d’interrupteur. Supprimez-le vous-même si personne ne l’utilise.",
    "No tiene interruptor. Elimínalo a mano si nadie lo usa.",
  ],
  reasonPublished: [
    "Agreements refer to this version, so it stays published.",
    "Vereinbarungen beziehen sich auf diese Version, deshalb bleibt sie veröffentlicht.",
    "Des accords se réfèrent à cette version, elle reste donc publiée.",
    "Hay acuerdos que se refieren a esta versión, por eso sigue publicada.",
  ],
  reasonValue: [
    "Keeps its value. Earlier values are in its history.",
    "Behält den Wert. Frühere Werte stehen im Verlauf.",
    "Conserve sa valeur. Les précédentes sont dans l’historique.",
    "Conserva su valor. Los anteriores están en el historial.",
  ],
  reasonRecords: [
    "Its records need the present version.",
    "Ihre Einträge brauchen die jetzige Version.",
    "Ses entrées ont besoin de la version actuelle.",
    "Sus registros necesitan la versión actual.",
  ],
  reasonValues: [
    "Going back deletes values. Choose below.",
    "Beim Zurückgehen werden Werte gelöscht. Wähle unten.",
    "Le retour supprime des valeurs. Choisissez ci-dessous.",
    "Al volver se borran valores. Elige abajo.",
  ],
  reasonApp: [
    "Its app is switched off then and keeps its records.",
    "Die App ist dann ausgeschaltet und behält ihre Einträge.",
    "Son app est alors désactivée et conserve ses entrées.",
    "Su app queda desactivada y conserva sus registros.",
  ],
  hidden: [
    "Your role may not see this part.",
    "Deine Rolle darf diesen Teil nicht sehen.",
    "Votre rôle ne peut pas voir cette partie.",
    "Tu rol no puede ver esta parte.",
  ],
  sellsAgain: [
    "{name} is sold in version {version} again",
    "{name} wird wieder in Version {version} verkauft",
    "{name} est de nouveau vendu en version {version}",
    "{name} vuelve a venderse en la versión {version}",
  ],
  sellsNoMore: [
    "{name} is no longer on sale",
    "{name} ist nicht mehr im Verkauf",
    "{name} n’est plus en vente",
    "{name} ya no está a la venta",
  ],
  flowRuns: [
    "Finished runs, which stay done: {done}. Runs that finish the way they started: {waiting}.",
    "Erledigte Abläufe, die es bleiben: {done}. Abläufe, die so zu Ende laufen, wie sie begonnen haben: {waiting}.",
    "Exécutions terminées, qui le restent : {done}. Exécutions qui se termineront comme elles ont commencé : {waiting}.",
    "Ejecuciones terminadas, que no se deshacen: {done}. Ejecuciones que acabarán como empezaron: {waiting}.",
  ],
  cartsPrice: [
    "Open carts that get the earlier price: {count}",
    "Offene Warenkörbe, die den früheren Preis erhalten: {count}",
    "Paniers ouverts qui reprennent l’ancien prix : {count}",
    "Carritos abiertos que recuperan el precio anterior: {count}",
  ],
  cartsOffer: [
    "Open carts in which the offer has to be added again: {count}",
    "Offene Warenkörbe, in denen das Angebot neu hinzugefügt werden muss: {count}",
    "Paniers ouverts où l’offre doit être ajoutée à nouveau : {count}",
    "Carritos abiertos en los que hay que añadir la oferta de nuevo: {count}",
  ],
  appLoses: [
    "Records with a value in {field}, which the earlier version does not know: {count}. Going back deletes these values.",
    "Einträge mit einem Wert in {field}, das die frühere Version nicht kennt: {count}. Beim Zurückgehen werden diese Werte gelöscht.",
    "Entrées avec une valeur dans {field}, inconnu de la version précédente : {count}. Le retour supprime ces valeurs.",
    "Registros con un valor en {field}, que la versión anterior no conoce: {count}. Al volver se borran esos valores.",
  ],
  appChoice: [
    "What happens to the app",
    "Was mit der App passiert",
    "Ce qu’il advient de l’app",
    "Qué pasa con la app",
  ],
  appBack: [
    "Go back and delete the values",
    "Zurückgehen und die Werte löschen",
    "Revenir et supprimer les valeurs",
    "Volver y borrar los valores",
  ],
  appStays: [
    "Keep the app as it is",
    "Die App so lassen",
    "Garder l’app telle quelle",
    "Dejar la app como está",
  ],
  inputKeeps: [
    "{name} keeps its value. Earlier values are in its history.",
    "{name} behält den Wert. Frühere Werte stehen im Verlauf.",
    "{name} conserve sa valeur. Les précédentes sont dans l’historique.",
    "{name} conserva su valor. Los anteriores están en el historial.",
  ],
  overbooked: [
    "{booked} are booked at once, the capacity becomes {total}. Bookings stay.",
    "{booked} sind gleichzeitig gebucht, die Kapazität wird {total}. Buchungen bleiben.",
    "{booked} sont réservés en même temps, la capacité devient {total}. Les réservations restent.",
    "Hay {booked} reservados a la vez y la capacidad pasa a {total}. Las reservas se conservan.",
  ],
  check: [
    "Check with these choices",
    "Mit dieser Auswahl prüfen",
    "Vérifier avec ces choix",
    "Comprobar con esta selección",
  ],
  approve: [
    "Approve and take back: {count}",
    "Freigeben und zurücknehmen: {count}",
    "Approuver et annuler : {count}",
    "Aprobar y revertir: {count}",
  ],
  nothing: [
    "Nothing of this release would come back.",
    "Von dieser Veröffentlichung käme nichts zurück.",
    "Rien de cette publication ne serait rétabli.",
    "No se recuperaría nada de esta publicación.",
  ],
  done: [
    "The release was taken back. Its sandbox still has the changes, so you can correct and release them again.",
    "Die Veröffentlichung wurde zurückgenommen. Ihre Sandbox hat die Änderungen noch, du kannst sie berichtigen und wieder veröffentlichen.",
    "La publication a été annulée. Son bac à sable contient encore les modifications : vous pouvez les corriger et les publier à nouveau.",
    "La publicación se revirtió. Su entorno de prueba conserva los cambios: puedes corregirlos y publicarlos de nuevo.",
  ],
  takenBack: [
    "Taken back on {date} by {name}",
    "Am {date} von {name} zurückgenommen",
    "Annulée le {date} par {name}",
    "Revertida el {date} por {name}",
  ],
  takesBack: [
    "Takes back the release of {date}",
    "Nimmt die Veröffentlichung vom {date} zurück",
    "Annule la publication du {date}",
    "Revierte la publicación del {date}",
  ],
  takesBackEarlier: [
    "Takes back an earlier release",
    "Nimmt eine frühere Veröffentlichung zurück",
    "Annule une publication antérieure",
    "Revierte una publicación anterior",
  ],
  cancel: ["Close", "Schließen", "Fermer", "Cerrar"],
} as const;

export type TakeBackWord = keyof typeof words;

export function useTakeBackText() {
  const { locale } = useLocale();
  const i = { "en-GB": 0, "de-DE": 1, "fr-FR": 2, "es-ES": 3 }[locale];
  return (key: TakeBackWord, values: Record<string, string> = {}) =>
    Object.entries(values).reduce<string>(
      (text, [name, value]) => text.replaceAll(`{${name}}`, value),
      words[key][i],
    );
}
