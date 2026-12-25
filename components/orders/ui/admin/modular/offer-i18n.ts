/** Four-language vocabulary of the offers a shop sells and of the rule that records are written on agreements only. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";

type Words = Record<string, readonly [string, string, string, string]>;

const words = {
  offers: ["Offers", "Angebote", "Offres", "Ofertas"],
  offersHint: [
    "Buyers get exactly the name, price and terms that are on sale. A change makes a new version of them; quotes and agreements keep theirs.",
    "Käufer bekommen genau den Namen, den Preis und die Bedingungen, die im Verkauf sind. Eine Änderung ergibt davon eine neue Version; Angebotspreise und Vereinbarungen behalten ihre.",
    "Les acheteurs reçoivent exactement le nom, le prix et les conditions en vente. Une modification en crée une nouvelle version ; devis et accords gardent la leur.",
    "Los compradores reciben exactamente el nombre, el precio y las condiciones a la venta. Un cambio crea una nueva versión; los presupuestos y acuerdos conservan la suya.",
  ],
  offersEmpty: [
    "The shop has published no offer of its own yet.",
    "Der Shop hat noch kein eigenes Angebot veröffentlicht.",
    "La boutique n’a encore publié aucune offre.",
    "La tienda aún no ha publicado ninguna oferta propia.",
  ],
  onlyInTime: [
    "bought with a time only",
    "nur mit einer Zeit zu kaufen",
    "acheté uniquement avec un créneau",
    "se compra solo con un horario",
  ],
  alsoAlone: [
    "also sold on its own",
    "auch einzeln zu kaufen",
    "aussi vendu seul",
    "también se vende por separado",
  ],
  notForSale: [
    "Customers do not see this yet. Still missing:",
    "Kunden sehen das noch nicht. Es fehlt noch:",
    "Les clients ne le voient pas encore. Il manque :",
    "Los clientes todavía no lo ven. Falta:",
  ],
  notForSaleModel: [
    "To sell it, put an offer together under “{heading}” and choose the product there.",
    "Zum Verkaufen stellst du unter „{heading}“ ein Angebot zusammen und wählst dort das Produkt.",
    "Pour le vendre, composez une offre sous « {heading} » et choisissez-y le produit.",
    "Para venderlo, crea una oferta en «{heading}» y elige allí el producto.",
  ],
  lacksGoods: [
    "a product in the catalogue",
    "ein Produkt im Katalog",
    "un produit au catalogue",
    "un producto en el catálogo",
  ],
  lacksPrice: [
    "a product that sets the price ({line})",
    "ein Produkt, das den Preis bestimmt ({line})",
    "un produit qui fixe le prix ({line})",
    "un producto que fije el precio ({line})",
  ],
  lacksProduct: [
    "the product {product}, active and visible in the shop ({line})",
    "das Produkt {product}, aktiv und im Shop sichtbar ({line})",
    "le produit {product}, actif et visible dans la boutique ({line})",
    "el producto {product}, activo y visible en la tienda ({line})",
  ],
  lacksPlace: [
    "“{name}” in the list “{list}”, with how many there are",
    "„{name}“ in der Liste „{list}“, mit der Anzahl",
    "« {name} » dans la liste « {list} », avec le nombre disponible",
    "«{name}» en la lista «{list}», con la cantidad",
  ],
  onSale: ["On sale", "Im Verkauf", "En vente", "A la venta"],
  replaced: ["Replaced", "Ersetzt", "Remplacée", "Sustituida"],
  replacedHint: [
    "The settings of the shop sell another version of this model.",
    "Die Einstellungen des Shops verkaufen eine andere Version dieses Modells.",
    "Les paramètres de la boutique vendent une autre version de ce modèle.",
    "Los ajustes de la tienda venden otra versión de este modelo.",
  ],
  withdrawn: ["Withdrawn", "Zurückgezogen", "Retirée", "Retirada"],
  version: [
    "Name, price and terms: version {version} of {count}",
    "Name, Preis und Bedingungen: Version {version} von {count}",
    "Nom, prix et conditions : version {version} sur {count}",
    "Nombre, precio y condiciones: versión {version} de {count}",
  ],
  change: [
    "Change name, price or terms",
    "Name, Preis oder Bedingungen ändern",
    "Modifier le nom, le prix ou les conditions",
    "Cambiar nombre, precio o condiciones",
  ],
  shownToBuyers: [
    "What buyers read",
    "Was Käufer lesen",
    "Ce que lisent les acheteurs",
    "Lo que leen los compradores",
  ],
  shownToBuyersHint: [
    "The name stands in the shop, in the cart, on the order and on its documents. Orders keep the name they were placed under.",
    "Der Name steht im Shop, im Warenkorb, in der Bestellung und auf ihren Belegen. Bestellungen behalten den Namen, unter dem sie aufgegeben wurden.",
    "Le nom figure dans la boutique, le panier, la commande et ses documents. Les commandes gardent le nom sous lequel elles ont été passées.",
    "El nombre aparece en la tienda, en el carrito, en el pedido y en sus documentos. Los pedidos conservan el nombre con el que se hicieron.",
  ],
  withdraw: [
    "End the sale",
    "Verkauf beenden",
    "Arrêter la vente",
    "Terminar la venta",
  ],
  withdrawHint: [
    "The offer disappears from the storefront. Quotes can still be ordered until they lapse; agreements continue.",
    "Das Angebot verschwindet aus dem Shop. Angebotspreise gelten noch bis zu ihrem Ablauf; Vereinbarungen laufen weiter.",
    "L’offre disparaît de la boutique. Les devis restent valables jusqu’à leur échéance ; les accords se poursuivent.",
    "La oferta desaparece de la tienda. Los presupuestos valen hasta que caducan; los acuerdos continúan.",
  ],
  sellAgain: [
    "Sell again",
    "Wieder verkaufen",
    "Remettre en vente",
    "Volver a vender",
  ],
  publishVersion: [
    "Publish version {version}",
    "Version {version} veröffentlichen",
    "Publier la version {version}",
    "Publicar la versión {version}",
  ],
  cancel: ["Cancel", "Abbrechen", "Annuler", "Cancelar"],
  about: [
    "{step}: {offer}",
    "{step}: {offer}",
    "{step} : {offer}",
    "{step}: {offer}",
  ],
  priceProduct: [
    "Product that sets the price (ID or number)",
    "Produkt, das den Preis bestimmt (ID oder Nummer)",
    "Produit qui fixe le prix (ID ou référence)",
    "Producto que fija el precio (ID o número)",
  ],
  chosenProduct: [
    "The buyer chooses the product",
    "Der Käufer wählt das Produkt",
    "L’acheteur choisit le produit",
    "El comprador elige el producto",
  ],
  noProduct: [
    "No price yet: this part cannot be sold",
    "Noch kein Preis: dieser Teil ist nicht verkäuflich",
    "Pas encore de prix : cette partie n’est pas en vente",
    "Aún sin precio: esta parte no se puede vender",
  ],
  accessDays: [
    "Access in days (empty: unlimited)",
    "Zugang in Tagen (leer: unbegrenzt)",
    "Accès en jours (vide : illimité)",
    "Acceso en días (vacío: ilimitado)",
  ],
  accessUses: [
    "Number of uses (empty: unlimited)",
    "Anzahl der Nutzungen (leer: unbegrenzt)",
    "Nombre d’utilisations (vide : illimité)",
    "Número de usos (vacío: ilimitado)",
  ],
  afterFullRefund: [
    "After a full refund, if the order goes on",
    "Nach voller Erstattung, wenn die Bestellung weiterläuft",
    "Après un remboursement complet, si la commande continue",
    "Tras un reembolso completo, si el pedido continúa",
  ],
  accessStays: [
    "the access stays",
    "bleibt der Zugang",
    "l’accès reste",
    "el acceso se mantiene",
  ],
  accessEnds: [
    "the access ends",
    "endet der Zugang",
    "l’accès prend fin",
    "el acceso termina",
  ],
  staysAfterRefund: [
    "stays after a full refund",
    "bleibt nach voller Erstattung",
    "reste après un remboursement complet",
    "se mantiene tras un reembolso completo",
  ],
  endsWithRefund: [
    "ends with a full refund",
    "endet mit voller Erstattung",
    "prend fin avec un remboursement complet",
    "termina con un reembolso completo",
  ],
  daysOfAccess: [
    "{days} days of access",
    "{days} Tage Zugang",
    "{days} jours d’accès",
    "{days} días de acceso",
  ],
  usesOfAccess: [
    "{uses} uses",
    "{uses} Nutzungen",
    "{uses} utilisations",
    "{uses} usos",
  ],
  published: [
    "{offer}: version {version} of name, price and terms is on sale.",
    "{offer}: Version {version} von Name, Preis und Bedingungen ist im Verkauf.",
    "{offer} : la version {version} du nom, du prix et des conditions est en vente.",
    "{offer}: la versión {version} del nombre, el precio y las condiciones está a la venta.",
  ],
  saleEnded: [
    "{offer} is no longer sold.",
    "{offer} wird nicht mehr verkauft.",
    "{offer} n’est plus en vente.",
    "{offer} ya no se vende.",
  ],
  retry: ["Try again", "Erneut versuchen", "Réessayer", "Reintentar"],

  rule: [
    "Records need an agreement",
    "Einträge brauchen eine Vereinbarung",
    "Chaque entrée exige un accord",
    "Cada registro necesita un acuerdo",
  ],
  ruleHint: [
    "Access rights, rentals, reservations, readings and payouts are only written when an order or an agreement stands behind them.",
    "Zugangsrechte, Mieten, Reservierungen, Zählerstände und Auszahlungen entstehen nur, wenn eine Bestellung oder Vereinbarung dahintersteht.",
    "Droits d’accès, locations, réservations, relevés et versements ne sont enregistrés que s’ils reposent sur une commande ou un accord.",
    "Los derechos de acceso, alquileres, reservas, lecturas y pagos solo se registran si hay un pedido o un acuerdo detrás.",
  ],
  ruleOn: [
    "The rule applies to this shop.",
    "Die Regel gilt für diesen Shop.",
    "La règle s’applique à cette boutique.",
    "La regla se aplica a esta tienda.",
  ],
  ruleOff: [
    "The rule does not apply to this shop yet.",
    "Die Regel gilt für diesen Shop noch nicht.",
    "La règle ne s’applique pas encore à cette boutique.",
    "La regla aún no se aplica a esta tienda.",
  ],
  ruleForced: [
    "The operator of this server requires it for every shop.",
    "Der Betreiber dieses Servers verlangt sie für jeden Shop.",
    "L’exploitant de ce serveur l’exige pour toutes les boutiques.",
    "El operador de este servidor la exige para todas las tiendas.",
  ],
  complete: [
    "Every record has its agreement.",
    "Jeder Eintrag hat seine Vereinbarung.",
    "Chaque entrée a son accord.",
    "Cada registro tiene su acuerdo.",
  ],
  missing: [
    "These records have no agreement yet:",
    "Diese Einträge haben noch keine Vereinbarung:",
    "Ces entrées n’ont pas encore d’accord :",
    "Estos registros aún no tienen acuerdo:",
  ],
  missingCount: [
    "{count}, for example {examples}",
    "{count}, zum Beispiel {examples}",
    "{count}, par exemple {examples}",
    "{count}, por ejemplo {examples}",
  ],
  moreThan: [
    "more than {count}",
    "mehr als {count}",
    "plus de {count}",
    "más de {count}",
  ],
  takeOver: [
    "Take over existing records",
    "Bestehende Einträge übernehmen",
    "Reprendre les entrées existantes",
    "Registrar los existentes",
  ],
  takenOver: [
    "{count} records have their agreement now.",
    "{count} Einträge haben jetzt ihre Vereinbarung.",
    "{count} entrées ont maintenant leur accord.",
    "{count} registros ya tienen su acuerdo.",
  ],
  switchOn: [
    "Require agreements",
    "Vereinbarungen verlangen",
    "Exiger des accords",
    "Exigir acuerdos",
  ],
  switchOff: [
    "Stop requiring agreements",
    "Vereinbarungen nicht mehr verlangen",
    "Ne plus exiger d’accords",
    "Dejar de exigir acuerdos",
  ],
} as const satisfies Words;

/** What the server counts as missing, by its name for it. */
const kinds = {
  orders: ["Orders", "Bestellungen", "Commandes", "Pedidos"],
  agreements: ["Agreements", "Vereinbarungen", "Accords", "Acuerdos"],
  access: [
    "Access rights",
    "Zugangsrechte",
    "Droits d’accès",
    "Derechos de acceso",
  ],
  rentals: ["Rentals", "Mieten", "Locations", "Alquileres"],
  reservations: ["Reservations", "Reservierungen", "Réservations", "Reservas"],
  resources: ["Resources", "Ressourcen", "Ressources", "Recursos"],
  usage: ["Metered usage", "Verbrauch", "Consommation", "Consumo"],
  payouts: ["Payouts", "Auszahlungen", "Versements", "Pagos a socios"],
  stock: [
    "Stock taken by orders",
    "Von Bestellungen entnommener Bestand",
    "Stock prélevé par des commandes",
    "Existencias tomadas por pedidos",
  ],
  stockLevels: [
    "Products whose stock is counted differently",
    "Produkte mit abweichend gezähltem Bestand",
    "Produits dont le stock est compté autrement",
    "Productos con existencias contadas de otro modo",
  ],
} as const satisfies Words;

export function useOfferText() {
  const { locale } = useLocale();
  const index =
    ({ en: 0, de: 1, fr: 2, es: 3 } as const)[locale.slice(0, 2) as "en"] ?? 0;
  return {
    o: (
      key: keyof typeof words,
      values: Record<string, string | number> = {},
    ) =>
      Object.entries(values).reduce<string>(
        (all, [name, value]) => all.replaceAll(`{${name}}`, String(value)),
        words[key][index],
      ),
    kindName: (kind: string) => (kinds as Words)[kind]?.[index] ?? kind,
  };
}
