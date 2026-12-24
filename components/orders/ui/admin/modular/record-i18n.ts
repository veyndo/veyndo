/** Four-language vocabulary of the record lists: steps, entered values, states, parties and what an order owes. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";

type Words = Record<string, readonly [string, string, string, string]>;

/** Why a rental needs attention. */
const risks = {
  overdue: ["Overdue", "Überfällig", "En retard", "Atrasado"],
  needed: [
    "Needed for the next booking",
    "Für die nächste Buchung benötigt",
    "Nécessaire pour la réservation suivante",
    "Necesario para la próxima reserva",
  ],
  not_collected: [
    "Not collected",
    "Nicht abgeholt",
    "Non retiré",
    "Sin recoger",
  ],
} as const satisfies Words;

/** The steps a record offers, named as buttons. */
const steps = {
  handover: ["Hand over", "Übergeben", "Remettre", "Entregar"],
  return_clean: [
    "Take back undamaged",
    "Unbeschädigt zurücknehmen",
    "Reprendre sans dommage",
    "Recibir sin daños",
  ],
  claim_damage: [
    "Report damage",
    "Schaden erfassen",
    "Signaler un dommage",
    "Registrar daño",
  ],
  close: ["Close rental", "Miete abschließen", "Clôturer", "Cerrar alquiler"],
  activate: ["Activate", "Freischalten", "Activer", "Activar"],
  redeem: [
    "Record one use",
    "Nutzung erfassen",
    "Enregistrer une utilisation",
    "Registrar un uso",
  ],
  renew: ["Extend", "Verlängern", "Prolonger", "Ampliar"],
  suspend: ["Pause", "Pausieren", "Suspendre", "Suspender"],
  revoke: ["Revoke", "Widerrufen", "Révoquer", "Revocar"],
  free: ["Free the slot", "Zeitfenster freigeben", "Libérer", "Liberar"],
  resize: [
    "Change capacity",
    "Kapazität ändern",
    "Modifier la capacité",
    "Cambiar capacidad",
  ],
  reserve: [
    "Reserve a slot",
    "Zeitfenster reservieren",
    "Réserver un créneau",
    "Reservar una franja",
  ],
  create: [
    "Add a resource",
    "Ressource anlegen",
    "Ajouter une ressource",
    "Añadir un recurso",
  ],
  read: [
    "Record a reading",
    "Messwert erfassen",
    "Saisir un relevé",
    "Registrar lectura",
  ],
  rate: [
    "Bill the period",
    "Zeitraum abrechnen",
    "Facturer la période",
    "Facturar el periodo",
  ],
  release: [
    "Release payout",
    "Auszahlung freigeben",
    "Libérer le versement",
    "Liberar el pago",
  ],
  setOff: [
    "Pay out and set off",
    "Auszahlen und verrechnen",
    "Verser et compenser",
    "Pagar y compensar",
  ],
  recover: [
    "Record repayment",
    "Rückzahlung erfassen",
    "Enregistrer l’argent rendu",
    "Registrar dinero devuelto",
  ],
  refund: [
    "Record a refund",
    "Erstattung erfassen",
    "Enregistrer un remboursement",
    "Registrar reembolso",
  ],
  pay: [
    "Record a payment",
    "Zahlung erfassen",
    "Enregistrer un paiement",
    "Registrar un pago",
  ],
  payBack: [
    "Record a refund",
    "Erstattung erfassen",
    "Enregistrer un remboursement",
    "Registrar reembolso",
  ],
  endPart: [
    "End this part",
    "Diesen Teil beenden",
    "Mettre fin à cette partie",
    "Finalizar esta parte",
  ],
  settle: [
    "Mark as done",
    "Als erledigt bestätigen",
    "Marquer comme terminé",
    "Marcar como hecho",
  ],
  createRental: [
    "Add a rental",
    "Miete anlegen",
    "Ajouter une location",
    "Añadir un alquiler",
  ],
  grant: [
    "Grant access",
    "Zugang erteilen",
    "Accorder l’accès",
    "Conceder acceso",
  ],
  split: [
    "Divide the amount",
    "Betrag aufteilen",
    "Répartir le montant",
    "Repartir el importe",
  ],
} as const satisfies Words;

/** What confirming a step does. */
const effects = {
  handover: [
    "The customer has the item from now on.",
    "Ab jetzt hat der Kunde die Sache.",
    "Le client a désormais l’article.",
    "El cliente tiene el artículo desde ahora.",
  ],
  return_clean: [
    "The item is back without damage. Its reserved time becomes free again.",
    "Die Sache ist ohne Schaden zurück. Das reservierte Zeitfenster wird wieder frei.",
    "L’article est revenu sans dommage. Son créneau réservé redevient libre.",
    "El artículo ha vuelto sin daños. Su franja reservada queda libre.",
  ],
  claim_damage: [
    "Records that the item came back damaged and what you keep from a deposit.",
    "Erfasst, dass die Sache beschädigt zurückkam und was du von einer Kaution einbehältst.",
    "Enregistre que l’article est revenu endommagé et ce que vous gardez d’une caution.",
    "Registra que el artículo volvió dañado y lo que retienes de una fianza.",
  ],
  close: [
    "Ends the rental. Nothing more can be recorded for it afterwards.",
    "Beendet die Miete. Danach lässt sich dazu nichts mehr erfassen.",
    "Met fin à la location. Plus rien ne peut ensuite y être enregistré.",
    "Finaliza el alquiler. Después no se puede registrar nada más.",
  ],
  activate: [
    "The holder can use the access from now on.",
    "Die berechtigte Person kann den Zugang ab jetzt nutzen.",
    "Le titulaire peut utiliser l’accès dès maintenant.",
    "El titular puede usar el acceso desde ahora.",
  ],
  redeem: [
    "Counts one use of this access.",
    "Zählt eine Nutzung dieses Zugangs.",
    "Compte une utilisation de cet accès.",
    "Cuenta un uso de este acceso.",
  ],
  renew: [
    "The access stays valid until the new end.",
    "Der Zugang gilt bis zum neuen Ende.",
    "L’accès reste valable jusqu’à la nouvelle fin.",
    "El acceso sigue vigente hasta el nuevo fin.",
  ],
  suspend: [
    "The access cannot be used until you activate it again.",
    "Der Zugang lässt sich nicht nutzen, bis du ihn wieder freischaltest.",
    "L’accès est inutilisable jusqu’à sa réactivation.",
    "El acceso no se puede usar hasta que lo actives de nuevo.",
  ],
  revoke: [
    "Withdraws the access for good.",
    "Entzieht den Zugang endgültig.",
    "Retire l’accès définitivement.",
    "Retira el acceso definitivamente.",
  ],
  free: [
    "Others can book this time again.",
    "Andere können diese Zeit wieder buchen.",
    "D’autres peuvent à nouveau réserver ce créneau.",
    "Otros pueden volver a reservar esta franja.",
  ],
  resize: [
    "Changes how many can be booked at the same time.",
    "Ändert, wie viele gleichzeitig gebucht werden können.",
    "Modifie le nombre réservable en même temps.",
    "Cambia cuántos se pueden reservar a la vez.",
  ],
  reserve: [
    "Holds the time so that nobody else can book it.",
    "Hält die Zeit frei, sodass niemand sonst sie buchen kann.",
    "Bloque le créneau pour que personne d’autre ne le réserve.",
    "Bloquea la franja para que nadie más la reserve.",
  ],
  create: [
    "Adds something that can be lent or booked.",
    "Legt etwas an, das verliehen oder gebucht werden kann.",
    "Ajoute un élément à louer ou à réserver.",
    "Añade algo que se puede alquilar o reservar.",
  ],
  read: [
    "Adds this usage to the period.",
    "Rechnet diesen Verbrauch zum Zeitraum hinzu.",
    "Ajoute cette consommation à la période.",
    "Suma este consumo al periodo.",
  ],
  rate: [
    "Calculates the amount of the period and closes it. Later readings no longer count towards it.",
    "Berechnet den Betrag des Zeitraums und schließt ihn ab. Spätere Messwerte zählen nicht mehr dazu.",
    "Calcule le montant de la période et la clôture. Les relevés ultérieurs n’y comptent plus.",
    "Calcula el importe del periodo y lo cierra. Las lecturas posteriores ya no cuentan.",
  ],
  release: [
    "Records as paid out what refunds left of this partner’s shares. This does not start a bank transfer.",
    "Erfasst als ausgezahlt, was nach Erstattungen von den Anteilen dieses Partners bleibt. Eine Überweisung wird damit nicht ausgelöst.",
    "Enregistre comme versé ce que les remboursements laissent des parts de ce partenaire. Aucun virement n’est lancé.",
    "Registra como pagado lo que los reembolsos dejan de las partes de este socio. No inicia ninguna transferencia.",
  ],
  setOff: [
    "Deducts what this partner owes you from other orders and records the rest as paid out. This does not start a bank transfer.",
    "Zieht ab, was dir dieser Partner aus anderen Bestellungen schuldet, und erfasst den Rest als ausgezahlt. Eine Überweisung wird damit nicht ausgelöst.",
    "Déduit ce que ce partenaire vous doit pour d’autres commandes et enregistre le reste comme versé. Aucun virement n’est lancé.",
    "Descuenta lo que este socio te debe de otros pedidos y registra el resto como pagado. No inicia ninguna transferencia.",
  ],
  recover: [
    "Records money this partner has paid back to you, all of it or a part. It does not collect anything.",
    "Erfasst Geld, das dir dieser Partner zurückgezahlt hat, ganz oder teilweise. Eingezogen wird damit nichts.",
    "Enregistre l’argent que ce partenaire vous a rendu, en totalité ou en partie. Rien n’est prélevé.",
    "Registra el dinero que este socio te ha devuelto, todo o una parte. No cobra nada.",
  ],
  refund: [
    "Takes the refund from every share in proportion. The money is refunded in the order’s payment.",
    "Zieht die Erstattung anteilig von allen Anteilen ab. Das Geld erstattest du in der Zahlung der Bestellung.",
    "Déduit le remboursement de chaque part au prorata. L’argent se rembourse dans le paiement de la commande.",
    "Descuenta el reembolso de cada parte en proporción. El dinero se reembolsa en el pago del pedido.",
  ],
  pay: [
    "Records money that arrived for this bill, once per receipt. Partners of the offer get their share of it.",
    "Erfasst Geld, das für diese Rechnung eingegangen ist, einmal je Beleg. Partner des Angebots erhalten davon ihren Anteil.",
    "Enregistre l’argent reçu pour cette facture, une fois par justificatif. Les partenaires de l’offre en reçoivent leur part.",
    "Registra el dinero recibido por esta factura, una vez por justificante. Los socios de la oferta reciben su parte.",
  ],
  payBack: [
    "Records money that went back for this bill, once per receipt. The shares of the partners fall with it.",
    "Erfasst Geld, das zu dieser Rechnung zurückging, einmal je Beleg. Die Anteile der Partner sinken mit.",
    "Enregistre l’argent rendu sur cette facture, une fois par justificatif. Les parts des partenaires diminuent d’autant.",
    "Registra el dinero devuelto de esta factura, una vez por justificante. Las partes de los socios bajan en proporción.",
  ],
  endPart: [
    "Takes this part out of the order for good, with what the offer says belongs to it.",
    "Nimmt diesen Teil endgültig aus der Bestellung, mit allem, was laut Angebot dazugehört.",
    "Retire définitivement cette partie de la commande, avec ce que l’offre y rattache.",
    "Saca esta parte del pedido de forma definitiva, con lo que la oferta vincula a ella.",
  ],
  settle: [
    "You state that this was done. It is recorded in the agreement and cannot be undone.",
    "Du bestätigst, dass dies erledigt ist. Es wird in der Vereinbarung festgehalten und lässt sich nicht zurücknehmen.",
    "Vous déclarez que c’est fait. C’est inscrit dans l’accord et irréversible.",
    "Declaras que esto está hecho. Queda registrado en el acuerdo y no se puede deshacer.",
  ],
  createRental: [
    "Adds a rental to this order.",
    "Legt zu dieser Bestellung eine Miete an.",
    "Ajoute une location à cette commande.",
    "Añade un alquiler a este pedido.",
  ],
  grant: [
    "Gives the holder access for this order.",
    "Gibt der berechtigten Person zu dieser Bestellung Zugang.",
    "Donne l’accès au titulaire pour cette commande.",
    "Da acceso al titular para este pedido.",
  ],
  split: [
    "Divides the order amount between you and your partners.",
    "Teilt den Bestellbetrag zwischen dir und deinen Partnern auf.",
    "Répartit le montant de la commande entre vous et vos partenaires.",
    "Reparte el importe del pedido entre tú y tus socios.",
  ],
} as const satisfies Record<keyof typeof steps, Words[string]>;

/** The values a step asks for, by their place in the request. */
const fields = {
  damageMinor: [
    "Amount kept from the deposit",
    "Einbehalt von der Kaution",
    "Montant retenu sur la caution",
    "Importe retenido de la fianza",
  ],
  newValidUntil: ["New end", "Neues Ende", "Nouvelle fin", "Nuevo fin"],
  startsAt: ["Start", "Beginn", "Début", "Inicio"],
  endsAt: ["End", "Ende", "Fin", "Fin"],
  quantity: ["Quantity", "Menge", "Quantité", "Cantidad"],
  totalCapacity: ["Capacity", "Kapazität", "Capacité", "Capacidad"],
  resourceKey: ["Resource", "Ressource", "Ressource", "Recurso"],
  unit: ["Unit", "Einheit", "Unité", "Unidad"],
  currency: [
    "Currency (three letters)",
    "Währung (drei Buchstaben)",
    "Devise (trois lettres)",
    "Moneda (tres letras)",
  ],
  periodKey: ["Period", "Zeitraum", "Période", "Periodo"],
  meterUnit: [
    "Unit of measurement",
    "Messeinheit",
    "Unité de mesure",
    "Unidad de medida",
  ],
  refundMinor: [
    "Refund amount",
    "Erstattungsbetrag",
    "Montant remboursé",
    "Importe del reembolso",
  ],
  amountMinor: ["Amount", "Betrag", "Montant", "Importe"],
  reference: [
    "Reference, such as the bank statement",
    "Verweis, zum Beispiel Kontoauszug",
    "Référence, par exemple le relevé bancaire",
    "Referencia, por ejemplo el extracto bancario",
  ],
  receipt: [
    "Receipt number",
    "Belegnummer",
    "Numéro de justificatif",
    "Número de justificante",
  ],
  depositMinor: ["Deposit", "Kaution", "Caution", "Fianza"],
  subjectId: ["Access to", "Zugang zu", "Accès à", "Acceso a"],
  holderId: [
    "Holder (account or email)",
    "Berechtigte Person (Konto oder E-Mail)",
    "Titulaire (compte ou e-mail)",
    "Titular (cuenta o correo)",
  ],
  maxUses: [
    "Number of uses",
    "Anzahl der Nutzungen",
    "Nombre d’utilisations",
    "Número de usos",
  ],
  paid: [
    "Usable at once",
    "Sofort nutzbar",
    "Utilisable immédiatement",
    "Utilizable de inmediato",
  ],
  "split.shares": ["Shares", "Anteile", "Parts", "Partes"],
} as const satisfies Words;

const problems = {
  required: [
    "Please fill this in.",
    "Bitte ausfüllen.",
    "Veuillez remplir ce champ.",
    "Completa este campo.",
  ],
  invalid: [
    "This value cannot be used.",
    "Dieser Wert ist nicht verwendbar.",
    "Cette valeur est inutilisable.",
    "Este valor no es válido.",
  ],
  range: [
    "Allowed: {min} to {max}.",
    "Erlaubt: {min} bis {max}.",
    "Autorisé : de {min} à {max}.",
    "Permitido: de {min} a {max}.",
  ],
  sharesSum: [
    "The shares must add up to {max}.",
    "Die Anteile müssen zusammen {max} ergeben.",
    "Les parts doivent totaliser {max}.",
    "Las partes deben sumar {max}.",
  ],
} as const satisfies Words;

/** The obligations of an agreement by their type. */
const duties = {
  "veyndo:allocation:reserve": [
    "Reserve the goods",
    "Ware reservieren",
    "Réserver les articles",
    "Reservar los artículos",
  ],
  "veyndo:ledger:receivable": [
    "Owe the order amount",
    "Bestellbetrag schulden",
    "Devoir le montant de la commande",
    "Deber el importe del pedido",
  ],
  "veyndo:effect:psp.capture": [
    "Collect the payment",
    "Zahlung einziehen",
    "Encaisser le paiement",
    "Cobrar el pago",
  ],
  "veyndo:obligation:shipment": [
    "Ship the goods",
    "Ware versenden",
    "Expédier les articles",
    "Enviar los artículos",
  ],
  "veyndo:attest:delivery": [
    "Confirm the delivery",
    "Zustellung bestätigen",
    "Confirmer la livraison",
    "Confirmar la entrega",
  ],
  "veyndo:access:grant": [
    "Grant access",
    "Zugang erteilen",
    "Accorder l’accès",
    "Conceder acceso",
  ],
  "veyndo:capacity:reserve": [
    "Reserve the slot",
    "Zeitfenster reservieren",
    "Réserver le créneau",
    "Reservar la franja",
  ],
  "veyndo:capacity:provide": [
    "Provide the booked time",
    "Gebuchte Zeit bereitstellen",
    "Fournir le créneau réservé",
    "Prestar la franja reservada",
  ],
  "veyndo:rental:reserve": [
    "Reserve the rental item",
    "Mietsache reservieren",
    "Réserver l’article loué",
    "Reservar el artículo de alquiler",
  ],
  "veyndo:rental:deposit.hold": [
    "Provide the deposit",
    "Kaution hinterlegen",
    "Déposer la caution",
    "Depositar la fianza",
  ],
  "veyndo:rental:handover": [
    "Hand over the rental item",
    "Mietsache übergeben",
    "Remettre l’article loué",
    "Entregar el artículo de alquiler",
  ],
  "veyndo:rental:return": [
    "Bring back the rental item",
    "Mietsache zurückgeben",
    "Rendre l’article loué",
    "Devolver el artículo de alquiler",
  ],
  "veyndo:rental:deposit.settle": [
    "Settle the deposit",
    "Kaution abrechnen",
    "Solder la caution",
    "Liquidar la fianza",
  ],
  "veyndo:usage:meter": [
    "Measure the usage",
    "Verbrauch messen",
    "Mesurer la consommation",
    "Medir el consumo",
  ],
  "veyndo:usage:bill": [
    "Bill the usage",
    "Verbrauch abrechnen",
    "Facturer la consommation",
    "Facturar el consumo",
  ],
  "veyndo:service:perform": [
    "Perform the service",
    "Leistung erbringen",
    "Réaliser la prestation",
    "Prestar el servicio",
  ],
  "veyndo:service:accept": [
    "Accept the service",
    "Leistung abnehmen",
    "Accepter la prestation",
    "Aceptar el servicio",
  ],
  "veyndo:settlement:split": [
    "Divide the amount",
    "Betrag aufteilen",
    "Répartir le montant",
    "Repartir el importe",
  ],
  "veyndo:settlement:payout": [
    "Pay out the shares",
    "Anteile auszahlen",
    "Verser les parts",
    "Pagar las partes",
  ],
  "veyndo:quote:accept": [
    "Accept the offer",
    "Angebot annehmen",
    "Accepter l’offre",
    "Aceptar la oferta",
  ],
  "veyndo:return:receive": [
    "Send the goods back",
    "Ware zurücksenden",
    "Renvoyer les articles",
    "Devolver los artículos",
  ],
  "veyndo:return:refund": [
    "Refund the returned goods",
    "Rücksendung erstatten",
    "Rembourser le retour",
    "Reembolsar la devolución",
  ],
  "veyndo:extension:fulfil": [
    "Fulfil the additional promise",
    "Zusätzliche Zusage erfüllen",
    "Honorer l’engagement supplémentaire",
    "Cumplir el compromiso adicional",
  ],
  "veyndo:commitment:deliver": [
    "Deliver the goods",
    "Ware liefern",
    "Livrer les articles",
    "Entregar los artículos",
  ],
  "veyndo:commitment:grant_access": [
    "Grant access",
    "Zugang erteilen",
    "Accorder l’accès",
    "Conceder acceso",
  ],
  "veyndo:commitment:reserve_window": [
    "Reserve and provide the slot",
    "Zeitfenster reservieren und bereitstellen",
    "Réserver et fournir le créneau",
    "Reservar y prestar la franja",
  ],
  "veyndo:commitment:loan_and_return": [
    "Lend the item and take it back",
    "Mietsache überlassen und zurücknehmen",
    "Prêter l’article et le reprendre",
    "Prestar el artículo y recibirlo de vuelta",
  ],
  "veyndo:commitment:meter_usage": [
    "Measure and bill the usage",
    "Verbrauch messen und abrechnen",
    "Mesurer et facturer la consommation",
    "Medir y facturar el consumo",
  ],
  "veyndo:commitment:provide_service": [
    "Perform the service",
    "Leistung erbringen",
    "Réaliser la prestation",
    "Prestar el servicio",
  ],
  "veyndo:commitment:split_settlement": [
    "Divide and pay out the amount",
    "Betrag aufteilen und auszahlen",
    "Répartir et verser le montant",
    "Repartir y pagar el importe",
  ],
  "veyndo:commitment:quote_agreement": [
    "Agree the offer",
    "Angebot vereinbaren",
    "Convenir de l’offre",
    "Acordar la oferta",
  ],
  "veyndo:commitment:take_back": [
    "Take the goods back and refund them",
    "Ware zurücknehmen und erstatten",
    "Reprendre et rembourser les articles",
    "Recoger y reembolsar los artículos",
  ],
} as const satisfies Words;

const dutyStates = {
  ready: ["Due now", "Jetzt fällig", "À faire maintenant", "Pendiente ahora"],
  pending: ["Waiting", "Wartet", "En attente", "En espera"],
  satisfied: ["Done", "Erledigt", "Fait", "Hecho"],
  cancelled: ["Cancelled", "Entfallen", "Annulé", "Cancelado"],
} as const satisfies Words;

/** How a part of an offer stands in an order. */
const partStates = {
  waiting: [
    "Not started",
    "Noch nicht begonnen",
    "Pas commencé",
    "Sin empezar",
  ],
  running: ["Running", "Läuft", "En cours", "En curso"],
  fulfilled: ["Done", "Erledigt", "Fait", "Hecho"],
  ended: ["Ended", "Beendet", "Terminé", "Finalizado"],
  withdrawn: ["Withdrawn", "Zurückgenommen", "Annulé", "Retirado"],
} as const satisfies Words;

const parties = {
  merchant: ["Your shop", "Dein Shop", "Votre boutique", "Tu tienda"],
  buyer: ["Customer", "Kunde", "Client", "Cliente"],
  carrier: ["Carrier", "Versanddienst", "Transporteur", "Transportista"],
  psp: [
    "Payment provider",
    "Zahlungsdienst",
    "Prestataire de paiement",
    "Proveedor de pago",
  ],
} as const satisfies Words;

/** What a partner gets a share for. */
const roles = {
  executor: [
    "Sells or delivers",
    "Verkauft oder liefert",
    "Vend ou livre",
    "Vende o entrega",
  ],
  service: [
    "Performs a service",
    "Erbringt eine Leistung",
    "Réalise une prestation",
    "Presta un servicio",
  ],
  platform: ["Marketplace", "Marktplatz", "Place de marché", "Mercado"],
} as const satisfies Words;

const words = {
  actions: [
    "Next steps",
    "Nächste Schritte",
    "Étapes suivantes",
    "Siguientes pasos",
  ],
  parts: [
    "Parts of the offer",
    "Teile des Angebots",
    "Parties de l’offre",
    "Partes de la oferta",
  ],
  part: ["Part", "Teil", "Partie", "Parte"],
  partSince: [
    "since {date}",
    "seit {date}",
    "depuis le {date}",
    "desde el {date}",
  ],
  partSinceWith: [
    "since {date}, with {part}",
    "seit {date}, mit {part}",
    "depuis le {date}, avec {part}",
    "desde el {date}, con {part}",
  ],
  readingEnd: [
    "Working out what this changes …",
    "Folgen werden berechnet …",
    "Calcul des conséquences …",
    "Calculando qué cambia …",
  ],
  notEnded: [
    "This part cannot be ended now",
    "Dieser Teil lässt sich gerade nicht beenden",
    "Cette partie ne peut pas être terminée maintenant",
    "Esta parte no se puede finalizar ahora",
  ],
  partIsOut: [
    "The customer still has what this part lent. Take it back first.",
    "Der Kunde hat noch, was mit diesem Teil verliehen wurde. Nimm es zuerst zurück.",
    "Le client a encore ce que cette partie prête. Récupérez-le d’abord.",
    "El cliente todavía tiene lo que esta parte presta. Recíbelo primero.",
  ],
  endUnpaid: [
    "The order is not paid yet. Collect the payment in full or cancel the order.",
    "Die Bestellung ist noch nicht bezahlt. Ziehe die Zahlung vollständig ein oder storniere die Bestellung.",
    "La commande n’est pas encore payée. Encaissez-la entièrement ou annulez la commande.",
    "El pedido aún no está pagado. Cobra el pago completo o cancela el pedido.",
  ],
  partGoes: [
    "{part} is withdrawn; its price is {amount}.",
    "{part} wird zurückgenommen; der Preis beträgt {amount}.",
    "{part} est annulé ; son prix est de {amount}.",
    "{part} se retira; su precio es de {amount}.",
  ],
  partStops: [
    "{part} ends now; what was paid for it stays paid.",
    "{part} endet jetzt; was dafür bezahlt wurde, bleibt bezahlt.",
    "{part} prend fin maintenant ; ce qui a été payé reste payé.",
    "{part} termina ahora; lo pagado por ello sigue pagado.",
  ],
  partBecause: [
    "It belongs to {part}.",
    "Gehört zu {part}.",
    "Rattaché à {part}.",
    "Pertenece a {part}.",
  ],
  endStays: [
    "What stays: {parts}.",
    "Bleibt bestehen: {parts}.",
    "Reste en place : {parts}.",
    "Se mantiene: {parts}.",
  ],
  endPartnerLess: [
    "{partner} gets {amount} less once you have refunded the customer.",
    "{partner} bekommt {amount} weniger, sobald du dem Kunden das Geld erstattet hast.",
    "{partner} reçoit {amount} de moins une fois le client remboursé.",
    "{partner} recibe {amount} menos en cuanto reembolses al cliente.",
  ],
  endPartnerOwes: [
    "{partner} has been paid already and owes you {amount} once you have refunded the customer.",
    "{partner} ist schon ausgezahlt und schuldet dir {amount}, sobald du dem Kunden das Geld erstattet hast.",
    "{partner} a déjà été payé et vous doit {amount} une fois le client remboursé.",
    "{partner} ya ha cobrado y te debe {amount} en cuanto reembolses al cliente.",
  ],
  endRefund: [
    "You owe the customer {amount}. Refund it in the payment of the order.",
    "Du schuldest dem Kunden {amount}. Erstatte den Betrag in der Zahlung der Bestellung.",
    "Vous devez {amount} au client. Remboursez-le dans le paiement de la commande.",
    "Debes {amount} al cliente. Reembólsalo en el pago del pedido.",
  ],
  endNoRefund: [
    "No money goes back.",
    "Es geht kein Geld zurück.",
    "Aucun remboursement.",
    "No se devuelve dinero.",
  ],
  endCredit: [
    "The customer has {amount} less to pay.",
    "Der Kunde muss {amount} weniger zahlen.",
    "Le client doit {amount} de moins.",
    "El cliente paga {amount} menos.",
  ],
  endComing: [
    "Goods the customer already has are due back.",
    "Ware, die der Kunde schon hat, muss zurückkommen.",
    "Les articles que le client a déjà doivent revenir.",
    "La mercancía que el cliente ya tiene debe volver.",
  ],
  endRenews: [
    "The subscription of this order goes on and charges every part again with its next period. Cancel the subscription if nothing more is to be charged.",
    "Das Abo dieser Bestellung läuft weiter und berechnet mit dem nächsten Zeitraum wieder jeden Teil. Kündige das Abo, wenn nichts mehr berechnet werden soll.",
    "L’abonnement de cette commande continue et facture de nouveau chaque partie à la prochaine période. Résiliez l’abonnement si plus rien ne doit être facturé.",
    "La suscripción de este pedido continúa y vuelve a cobrar cada parte en el próximo periodo. Cancela la suscripción si no se debe cobrar nada más.",
  ],
  endWhole: [
    "Nothing is left of the order afterwards, so it is cancelled.",
    "Danach ist von der Bestellung nichts übrig, sie wird storniert.",
    "Il ne reste ensuite rien de la commande ; elle est annulée.",
    "Después no queda nada del pedido y se cancela.",
  ],
  noStep: ["None", "Keine", "Aucune", "Ninguno"],
  about: [
    "{step}: {record}",
    "{step}: {record}",
    "{step} : {record}",
    "{step}: {record}",
  ],
  confirm: ["Confirm", "Bestätigen", "Confirmer", "Confirmar"],
  running: [
    "Being recorded …",
    "Wird erfasst …",
    "Enregistrement …",
    "Registrando …",
  ],
  cancel: ["Cancel", "Abbrechen", "Annuler", "Cancelar"],
  done: ["Done: {step}", "Erledigt: {step}", "Fait : {step}", "Hecho: {step}"],
  failed: [
    "Nothing was recorded",
    "Es wurde nichts erfasst",
    "Rien n’a été enregistré",
    "No se ha registrado nada",
  ],
  uncertain: [
    "The answer did not arrive. The step may have been recorded.",
    "Die Antwort ist nicht angekommen. Der Schritt kann trotzdem erfasst sein.",
    "La réponse n’est pas arrivée. L’étape peut avoir été enregistrée.",
    "La respuesta no llegó. Es posible que el paso se haya registrado.",
  ],
  reload: [
    "Load the current record",
    "Aktuellen Stand laden",
    "Charger l’état actuel",
    "Cargar el estado actual",
  ],
  unknownStep: [
    "This Studio does not know this step yet. Reload the page.",
    "Dieses Studio kennt den Schritt noch nicht. Lade die Seite neu.",
    "Ce Studio ne connaît pas encore cette étape. Rechargez la page.",
    "Este Studio aún no conoce este paso. Recarga la página.",
  ],
  partner: ["Partner", "Partner", "Partenaire", "Socio"],
  partnerRole: ["Part in the order", "Aufgabe", "Rôle", "Función"],
  partnerAmount: ["Amount", "Betrag", "Montant", "Importe"],
  addShare: [
    "Add another share",
    "Weiteren Anteil hinzufügen",
    "Ajouter une part",
    "Añadir otra parte",
  ],
  removeShare: [
    "Remove share {number}",
    "Anteil {number} entfernen",
    "Supprimer la part {number}",
    "Eliminar la parte {number}",
  ],
  deposit: ["Deposit", "Kaution", "Caution", "Fianza"],
  depositKept: [
    "{amount} kept",
    "{amount} einbehalten",
    "{amount} retenus",
    "{amount} retenidos",
  ],
  due: ["Due back", "Rückgabe bis", "Retour prévu", "Devolución"],
  risk: ["At risk because", "Gefährdet, weil", "À risque car", "En riesgo por"],
  noRisk: ["As agreed", "Wie vereinbart", "Comme convenu", "Según lo acordado"],
  neededFor: [
    "Next booking: {date}",
    "Nächste Buchung: {date}",
    "Réservation suivante : {date}",
    "Próxima reserva: {date}",
  ],
  position: [
    "{units}: {amount}",
    "{units}: {amount}",
    "{units} : {amount}",
    "{units}: {amount}",
  ],
  /** The shop's own part of a divided amount; nobody waits for it. */
  ownShare: [
    "Stays with the shop",
    "Bleibt beim Shop",
    "Reste à la boutique",
    "Se queda en la tienda",
  ],
  filterRisk: ["At risk", "Gefährdet", "À risque", "En riesgo"],
  noDeposit: ["None", "Keine", "Aucune", "Ninguna"],
  noDate: ["No date", "Kein Termin", "Sans date", "Sin fecha"],
  validUntil: ["Valid until", "Gültig bis", "Valable jusqu’au", "Válido hasta"],
  unlimited: ["Open-ended", "Unbefristet", "Sans limite", "Sin límite"],
  holder: ["Holder", "Berechtigt", "Titulaire", "Titular"],
  shares: [
    "Shares and payouts",
    "Anteile und Auszahlung",
    "Parts et versements",
    "Partes y pagos",
  ],
  total: ["Total", "Gesamt", "Total", "Total"],
  owedBack: [
    "{amount} to be paid back",
    "{amount} zurückzuzahlen",
    "{amount} à rembourser",
    "{amount} por devolver",
  ],
  paidAgain: [
    "{amount} to be paid out again",
    "{amount} erneut auszuzahlen",
    "{amount} à verser de nouveau",
    "{amount} por pagar de nuevo",
  ],
  deducted: [
    "{amount} of it set off",
    "davon {amount} verrechnet",
    "dont {amount} compensés",
    "de ello {amount} compensados",
  ],
  cameBack: [
    "{amount} came back",
    "{amount} zurückerhalten",
    "{amount} récupérés",
    "{amount} recuperados",
  ],
  cameBackOn: [
    "{amount} on {date}, recorded by {person}.",
    "{amount} am {date}, erfasst von {person}.",
    "{amount} le {date}, enregistrés par {person}.",
    "{amount} el {date}, registrado por {person}.",
  ],
  cameBackBySetOff: [
    "Set off against the payout for order {order}.",
    "Verrechnet mit der Auszahlung zu Bestellung {order}.",
    "Compensés avec le versement de la commande {order}.",
    "Compensado con el pago del pedido {order}.",
  ],
  cameBackReference: [
    "Reference: {reference}",
    "Verweis: {reference}",
    "Référence : {reference}",
    "Referencia: {reference}",
  ],
  afterPayout: [
    "Partners after the payout",
    "Partner nach der Auszahlung",
    "Partenaires après le versement",
    "Socios después del pago",
  ],
  readingPayout: [
    "Reading what the payout would do",
    "Auszahlung wird berechnet",
    "Calcul du versement",
    "Calculando el pago",
  ],
  setOffShare: [
    "Share of the partner: {amount}.",
    "Anteil des Partners: {amount}.",
    "Part du partenaire : {amount}.",
    "Parte del socio: {amount}.",
  ],
  setOffAll: [
    "{amount} is deducted for order {order}. That settles the debt.",
    "{amount} werden für Bestellung {order} abgezogen. Damit ist die Schuld beglichen.",
    "{amount} sont déduits pour la commande {order}. La dette est soldée.",
    "Se descuentan {amount} por el pedido {order}. La deuda queda saldada.",
  ],
  setOffPart: [
    "{amount} is deducted for order {order}. {left} stays owed.",
    "{amount} werden für Bestellung {order} abgezogen. {left} bleiben offen.",
    "{amount} sont déduits pour la commande {order}. {left} restent dus.",
    "Se descuentan {amount} por el pedido {order}. Quedan pendientes {left}.",
  ],
  setOffLeaves: [
    "You pay the partner {amount}.",
    "Du zahlst dem Partner {amount}.",
    "Vous versez {amount} au partenaire.",
    "Pagas {amount} al socio.",
  ],
  setOffNothing: [
    "Nothing is left to pay to the partner.",
    "Es bleibt nichts, was du dem Partner zahlst.",
    "Il ne reste rien à verser au partenaire.",
    "No queda nada que pagar al socio.",
  ],
  refunded: [
    "{amount} refunded",
    "{amount} erstattet",
    "{amount} remboursés",
    "{amount} reembolsados",
  ],
  paidOf: [
    "{amount} paid",
    "{amount} bezahlt",
    "{amount} payés",
    "{amount} pagados",
  ],
  useOf: [
    "Use in {period}",
    "Nutzung im Zeitraum {period}",
    "Utilisation de la période {period}",
    "Uso del periodo {period}",
  ],
  closedByShop: [
    "Closed by the shop itself",
    "Vom Shop selbst abgeschlossen",
    "Clôturé par la boutique elle-même",
    "Cerrado por la propia tienda",
  ],
  closedByMember: [
    "Closed by a member",
    "Von einer Person abgeschlossen",
    "Clôturé par une personne",
    "Cerrado por una persona",
  ],
  notBilled: [
    "Not billed yet",
    "Noch nicht abgerechnet",
    "Pas encore facturé",
    "Aún sin facturar",
  ],
  noTariff: [
    "No tariff agreed",
    "Kein Tarif vereinbart",
    "Aucun tarif convenu",
    "Sin tarifa acordada",
  ],
  filterModel: [
    "Business model",
    "Geschäftsmodell",
    "Modèle économique",
    "Modelo de negocio",
  ],
  filterState: ["Status", "Status", "Statut", "Estado"],
  filterEnd: [
    "Agreed end",
    "Vereinbartes Ende",
    "Fin convenue",
    "Fin acordado",
  ],
  everyActive: [
    "All active models",
    "Alle aktiven Modelle",
    "Tous les modèles actifs",
    "Todos los modelos activos",
  ],
  unassigned: [
    "Without a business model",
    "Ohne Geschäftsmodell",
    "Sans modèle économique",
    "Sin modelo de negocio",
  ],
  ended: ["Already over", "Bereits vorbei", "Déjà passée", "Ya pasado"],
  withinDay: [
    "By this time tomorrow",
    "Bis morgen um diese Zeit",
    "D’ici demain à la même heure",
    "Hasta mañana a esta hora",
  ],
  before: ["Before {date}", "Vor {date}", "Avant le {date}", "Antes de {date}"],
  noProvider: [
    "Payouts are blocked: no connected payment provider can pay partners.",
    "Auszahlungen sind gesperrt: Kein verbundener Zahlungsdienst kann Partner auszahlen.",
    "Versements bloqués : aucun prestataire de paiement connecté ne peut payer les partenaires.",
    "Pagos bloqueados: ningún proveedor de pago conectado puede pagar a los socios.",
  ],
  openOrder: [
    "Open order {number}",
    "Bestellung {number} öffnen",
    "Ouvrir la commande {number}",
    "Abrir el pedido {number}",
  ],
  owedTitle: [
    "What is still owed",
    "Was noch offen ist",
    "Ce qui reste dû",
    "Lo que queda pendiente",
  ],
  owedCount: [
    "Open steps: {open} of {all}.",
    "Offene Schritte: {open} von {all}.",
    "Étapes ouvertes : {open} sur {all}.",
    "Pasos abiertos: {open} de {all}.",
  ],
  owedNone: [
    "Everything agreed for this order is done.",
    "Alles, was zu dieser Bestellung vereinbart ist, ist erledigt.",
    "Tout ce qui a été convenu pour cette commande est fait.",
    "Todo lo acordado para este pedido está hecho.",
  ],
  owedNoAgreement: [
    "No agreement is recorded for this order, so its open steps are not known here.",
    "Zu dieser Bestellung ist keine Vereinbarung gespeichert. Offene Schritte sind hier deshalb nicht bekannt.",
    "Aucun accord n’est enregistré pour cette commande ; ses étapes ouvertes ne sont donc pas connues ici.",
    "Este pedido no tiene un acuerdo registrado, por lo que aquí no se conocen sus pasos abiertos.",
  ],
  owedFailed: [
    "The open steps could not be loaded. This does not mean that nothing is owed.",
    "Die offenen Schritte konnten nicht geladen werden. Das heißt nicht, dass nichts offen ist.",
    "Les étapes ouvertes n’ont pas pu être chargées. Cela ne signifie pas que rien n’est dû.",
    "No se pudieron cargar los pasos abiertos. Esto no significa que no quede nada pendiente.",
  ],
  owedWithheld: [
    "Payouts to partners are not visible to your role.",
    "Auszahlungen an Partner sind für deine Rolle nicht sichtbar.",
    "Les versements aux partenaires ne sont pas visibles pour votre rôle.",
    "Los pagos a socios no son visibles para tu rol.",
  ],
  owedDone: [
    "Completed steps ({count})",
    "Erledigte Schritte ({count})",
    "Étapes terminées ({count})",
    "Pasos completados ({count})",
  ],
  loadingOwed: [
    "Open steps are loading …",
    "Offene Schritte werden geladen …",
    "Chargement des étapes ouvertes …",
    "Cargando los pasos abiertos …",
  ],
  duty: ["What is owed", "Was offen ist", "Ce qui est dû", "Qué se debe"],
  dutyState: ["Status", "Status", "Statut", "Estado"],
  dutyParty: ["By whom", "Wer", "Par qui", "Quién"],
  dutyDue: ["Due", "Fällig", "Échéance", "Vence"],
  markedOverdue: [
    "Overdue; the shop noted it on {date}",
    "Überfällig; vom Shop vermerkt am {date}",
    "En retard ; noté par la boutique le {date}",
    "Vencido; anotado por la tienda el {date}",
  ],
  waitsFor: [
    "Waits for: {steps}",
    "Wartet auf: {steps}",
    "Attend : {steps}",
    "Espera a: {steps}",
  ],
  elsewhere: [
    "This step is taken in the order below.",
    "Diesen Schritt machst du unten in der Bestellung.",
    "Cette étape se fait plus bas dans la commande.",
    "Este paso se realiza más abajo en el pedido.",
  ],
  openRecords: [
    "Open the list",
    "Liste öffnen",
    "Ouvrir la liste",
    "Abrir la lista",
  ],
} as const satisfies Words;

export type RecordWord = keyof typeof words;
export type ProblemWord = keyof typeof problems;
export type ShareRole = keyof typeof roles;
export const shareRoles = Object.keys(roles) as ShareRole[];

export function useRecordText() {
  const { locale } = useLocale();
  const index =
    ({ en: 0, de: 1, fr: 2, es: 3 } as const)[locale.slice(0, 2) as "en"] ?? 0;
  const fill = (text: string, values: Record<string, string | number>) =>
    Object.entries(values).reduce<string>(
      (all, [name, value]) => all.replaceAll(`{${name}}`, String(value)),
      text,
    );
  /** The words for a name the server sends; one this release does not know stays readable as sent. */
  const named = (list: Words, name: string) => list[name]?.[index] ?? name;
  return {
    r: (key: RecordWord, values: Record<string, string | number> = {}) =>
      fill(words[key][index], values),
    problem: (key: ProblemWord, values: Record<string, string | number> = {}) =>
      fill(problems[key][index], values),
    stepName: (id: string) => named(steps, id),
    stepEffect: (id: string) =>
      (effects as Words)[id]?.[index] as string | undefined,
    fieldName: (name: string) => named(fields, name),
    dutyName: (type: string) => named(duties, type),
    dutyState: (state: string) => named(dutyStates, state),
    partState: (state: string) => named(partStates, state),
    partyName: (party: string) => named(parties, party),
    roleName: (role: string) => named(roles, role),
    riskName: (risk: string) => named(risks, risk),
  };
}
