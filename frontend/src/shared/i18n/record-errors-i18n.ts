/** What a refused step on a rental, access right, booking, metered period or payout means for the member who took it. */
const changed = [
  "Somebody changed this record in the meantime. Load the current record and choose the step again.",
  "Jemand hat diesen Eintrag inzwischen geändert. Lade den aktuellen Stand und wähle den Schritt neu.",
  "Cette entrée a été modifiée entre-temps. Chargez l’état actuel et choisissez à nouveau l’étape.",
  "Alguien ha cambiado este registro mientras tanto. Carga el estado actual y vuelve a elegir el paso.",
] as const;
const unavailable = [
  "This step is no longer possible in the current state. Load the current record.",
  "Dieser Schritt ist im aktuellen Zustand nicht mehr möglich. Lade den aktuellen Stand.",
  "Cette étape n’est plus possible dans l’état actuel. Chargez l’état actuel.",
  "Este paso ya no es posible en el estado actual. Carga el estado actual.",
] as const;
const recorded = [
  "This entry is already recorded. Load the list to see it.",
  "Dieser Eintrag ist bereits erfasst. Lade die Liste neu, um ihn zu sehen.",
  "Cette entrée est déjà enregistrée. Rechargez la liste pour la voir.",
  "Este registro ya existe. Vuelve a cargar la lista para verlo.",
] as const;

const order = [
  "The end must be later than the start.",
  "Das Ende muss nach dem Beginn liegen.",
  "La fin doit être postérieure au début.",
  "El fin debe ser posterior al inicio.",
] as const;

export const recordErrors: Record<string, readonly string[]> = {
  "Stale rental revision": changed,
  "Stale entitlement revision": changed,
  "Stale settlement split revision": changed,
  "Invalid rental state transition": unavailable,
  "Invalid entitlement state transition": unavailable,
  "Entitlement is not active at this time": unavailable,
  "Agreement conflict or no remaining open obligations": unavailable,
  "This rental is already recorded": recorded,
  "This access right is already recorded": recorded,
  "This window is already booked": recorded,
  "Insufficient capacity for requested time window": [
    "There is not enough free capacity in this time slot. Choose another time or a smaller quantity.",
    "In diesem Zeitfenster ist nicht genug Kapazität frei. Wähle eine andere Zeit oder eine kleinere Menge.",
    "La capacité libre est insuffisante sur ce créneau. Choisissez un autre horaire ou une quantité plus petite.",
    "No hay suficiente capacidad libre en esta franja. Elige otra hora o una cantidad menor.",
  ],
  "Entitlement redemption quota exhausted": [
    "All uses of this access right have been recorded.",
    "Alle Nutzungen dieses Zugangsrechts sind bereits erfasst.",
    "Toutes les utilisations de ce droit d’accès sont déjà enregistrées.",
    "Ya se han registrado todos los usos de este derecho de acceso.",
  ],
  "Payout refused: no verified payout provider is connected": [
    "The payout stays open: no connected payment provider can pay partners. Connect one under Payments first.",
    "Die Auszahlung bleibt offen: Kein verbundener Zahlungsdienst kann Partner auszahlen. Verbinde zuerst einen unter Zahlungen.",
    "Le versement reste ouvert : aucun prestataire de paiement connecté ne peut payer les partenaires. Connectez-en d’abord un sous Paiements.",
    "El pago sigue pendiente: ningún proveedor de pago conectado puede pagar a los socios. Conecta primero uno en Pagos.",
  ],
  "This share stays with the shop; there is nothing to pay out": [
    "This share stays with the shop. There is nothing to pay out.",
    "Dieser Anteil bleibt beim Shop. Es gibt nichts auszuzahlen.",
    "Cette part reste à la boutique. Il n’y a rien à verser.",
    "Esta parte se queda en la tienda. No hay nada que pagar.",
  ],
  "The share of this partner is zero; there is nothing to pay out": [
    "The share of this partner is zero. There is nothing to pay out.",
    "Der Anteil dieses Partners ist null. Es gibt nichts auszuzahlen.",
    "La part de ce partenaire est nulle. Il n’y a rien à verser.",
    "La parte de este socio es cero. No hay nada que pagar.",
  ],
  "Beneficiary payout already released": [
    "This partner's payout is already released.",
    "Die Auszahlung an diesen Partner ist bereits freigegeben.",
    "Le versement à ce partenaire est déjà libéré.",
    "El pago a este socio ya está liberado.",
  ],
  "This partner owes nothing back": [
    "This partner owes nothing back for this order.",
    "Dieser Partner schuldet für diese Bestellung nichts zurück.",
    "Ce partenaire ne doit rien rendre pour cette commande.",
    "Este socio no tiene que devolver nada de este pedido.",
  ],
  "This is more than the partner still owes": [
    "This is more than the partner still owes. Enter at most what is open.",
    "Das ist mehr, als der Partner noch schuldet. Gib höchstens den offenen Betrag ein.",
    "C’est plus que ce que le partenaire doit encore. Indiquez au plus le montant ouvert.",
    "Es más de lo que el socio aún debe. Indica como máximo el importe pendiente.",
  ],
  "This is more than the partner owes from other orders": [
    "The partner owes less from other orders by now. Load the current record and read the amounts again.",
    "Der Partner schuldet inzwischen weniger aus anderen Bestellungen. Lade den aktuellen Stand und prüfe die Beträge neu.",
    "Le partenaire doit désormais moins pour d’autres commandes. Chargez l’état actuel et relisez les montants.",
    "El socio debe ahora menos de otros pedidos. Carga el estado actual y revisa los importes.",
  ],
  "This is more than the payout": [
    "More cannot be set off than the payout is worth.",
    "Mehr als die Auszahlung lässt sich nicht verrechnen.",
    "On ne peut pas compenser plus que le versement.",
    "No se puede compensar más que el importe del pago.",
  ],
  "This share stays with the shop; nobody owes it back": [
    "This share stays with the shop. Nobody owes it back.",
    "Dieser Anteil bleibt beim Shop. Niemand schuldet ihn zurück.",
    "Cette part reste à la boutique. Personne ne doit la rendre.",
    "Esta parte se queda en la tienda. Nadie tiene que devolverla.",
  ],
  "The shop has not written down how much this partner owes back": [
    "The refund was recorded without the amount this partner owes back, so a repayment cannot be recorded here.",
    "Die Erstattung wurde ohne den Betrag erfasst, den dieser Partner zurückschuldet. Eine Rückzahlung lässt sich hier deshalb nicht erfassen.",
    "Le remboursement a été enregistré sans le montant que ce partenaire doit rendre. Il est donc impossible d’enregistrer ici l’argent rendu.",
    "El reembolso se registró sin el importe que este socio tiene que devolver, por eso aquí no se puede registrar la devolución.",
  ],
  "This request was already recorded with other values": recorded,
  "A private sandbox moves no money, so no partner pays anything back here": [
    "A private sandbox moves no money, so no partner pays anything back here.",
    "Eine private Sandbox bewegt kein Geld. Hier zahlt deshalb kein Partner etwas zurück.",
    "Une sandbox privée ne déplace pas d’argent. Aucun partenaire n’y rend donc rien.",
    "Una sandbox privada no mueve dinero. Por eso aquí ningún socio devuelve nada.",
  ],
  "Refunds took back the whole amount": [
    "Refunds took back the whole amount. Nothing is left to pay out.",
    "Der gesamte Betrag wurde erstattet. Es bleibt nichts auszuzahlen.",
    "Le montant total a été remboursé. Il ne reste rien à verser.",
    "Se ha reembolsado el importe completo. No queda nada por pagar.",
  ],
  "This order is already divided differently": [
    "This order is already divided between other partners or amounts. Load the current record.",
    "Diese Bestellung ist bereits auf andere Partner oder Beträge aufgeteilt. Lade den aktuellen Stand.",
    "Cette commande est déjà répartie entre d’autres partenaires ou montants. Chargez l’état actuel.",
    "Este pedido ya está repartido entre otros socios o importes. Carga el estado actual.",
  ],
  "The shares of this order are not paid out yet": [
    "Partners still wait for their shares. Divide the amount and release each payout instead.",
    "Partner warten noch auf ihre Anteile. Teile den Betrag auf und gib jede Auszahlung frei.",
    "Des partenaires attendent encore leur part. Répartissez le montant et libérez chaque versement.",
    "Hay socios que aún esperan su parte. Reparte el importe y libera cada pago.",
  ],
  "A rental ends after it starts": order,
  "time window end must be strictly greater than start": order,
  "A rental term has a start and an end": [
    "Enter both the start and the end, or leave both empty.",
    "Gib Beginn und Ende an oder lass beides leer.",
    "Indiquez le début et la fin, ou laissez les deux vides.",
    "Indica el inicio y el fin, o deja ambos vacíos.",
  ],
  "Unknown capacity resource pool": [
    "This resource is not set up yet. Add it under resources first.",
    "Diese Ressource ist noch nicht angelegt. Lege sie zuerst unter Ressourcen an.",
    "Cette ressource n’existe pas encore. Ajoutez-la d’abord aux ressources.",
    "Este recurso aún no existe. Añádelo primero en los recursos.",
  ],
  "Refund exceeds remaining gross settlement amount": [
    "The refund is larger than what is left of the amount.",
    "Die Erstattung ist größer als der verbleibende Betrag.",
    "Le remboursement dépasse le montant restant.",
    "El reembolso supera el importe restante.",
  ],
  "This period is closed and billed; it takes no more readings": [
    "This period is already billed, so it takes no more readings.",
    "Dieser Zeitraum ist bereits abgerechnet und nimmt keine Messwerte mehr auf.",
    "Cette période est déjà facturée et n’accepte plus de relevés.",
    "Este periodo ya está facturado y no admite más lecturas.",
  ],
};
