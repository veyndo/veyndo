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

export const recordErrors: Record<string, readonly string[]> = {
  "Stale rental revision": changed,
  "Stale entitlement revision": changed,
  "Stale settlement split revision": changed,
  "Invalid rental state transition": unavailable,
  "Invalid entitlement state transition": unavailable,
  "Entitlement is not active at this time": unavailable,
  "Agreement conflict or no remaining open obligations": unavailable,
  "Capacity reservation not found or already claimed by another order":
    unavailable,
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
  "Beneficiary payout already released": [
    "This partner's payout is already released.",
    "Die Auszahlung an diesen Partner ist bereits freigegeben.",
    "Le versement à ce partenaire est déjà libéré.",
    "El pago a este socio ya está liberado.",
  ],
  "Refund exceeds remaining gross settlement amount": [
    "The refund is larger than what is left of the amount.",
    "Die Erstattung ist größer als der verbleibende Betrag.",
    "Le remboursement dépasse le montant restant.",
    "El reembolso supera el importe restante.",
  ],
  "Meter period is closed or source and unit differ": [
    "This period is already billed, or the reading uses another unit or meter.",
    "Dieser Zeitraum ist bereits abgerechnet, oder der Messwert nutzt eine andere Einheit oder einen anderen Zähler.",
    "Cette période est déjà facturée, ou le relevé utilise une autre unité ou un autre compteur.",
    "Este periodo ya está facturado, o la lectura usa otra unidad u otro contador.",
  ],
};
