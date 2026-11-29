/** Payment lifecycle, saved-method, dispute and subscription event labels share the existing native Flow vocabulary. */
export const paymentEventWords = {
  "payment.state_changed": [
    "Manual payment status changed",
    "Manueller Zahlungsstatus geändert",
    "Statut de paiement manuel modifié",
    "Estado de pago manual cambiado",
  ],
  "payment.instructions.available": [
    "Invoice payment details available",
    "Zahlungsangaben zum Rechnungskauf liegen vor",
    "Informations du paiement sur facture disponibles",
    "Datos del pago por factura disponibles",
  ],
  "payment.instrument.revoked": [
    "Saved payment method revoked",
    "Gespeichertes Zahlungsmittel widerrufen",
    "Moyen de paiement enregistré révoqué",
    "Método de pago guardado revocado",
  ],
  "payment.updated": [
    "Provider payment status changed",
    "Anbieter-Zahlungsstatus geändert",
    "Statut fournisseur modifié",
    "Estado del proveedor cambiado",
  ],
  "payment.dispute.created": [
    "Payment dispute opened",
    "Zahlungsstreitigkeit eröffnet",
    "Litige de paiement ouvert",
    "Disputa de pago abierta",
  ],
  "payment.dispute.updated": [
    "Payment dispute updated",
    "Zahlungsstreitigkeit aktualisiert",
    "Litige de paiement mis à jour",
    "Disputa de pago actualizada",
  ],
  "payment.dispute.evidence_submitted": [
    "Dispute evidence submitted",
    "Nachweise zur Streitigkeit eingereicht",
    "Preuves du litige envoyées",
    "Pruebas de la disputa enviadas",
  ],
  "payment.dispute.won": [
    "Payment dispute won",
    "Zahlungsstreitigkeit gewonnen",
    "Litige de paiement gagné",
    "Disputa de pago ganada",
  ],
  "payment.dispute.lost": [
    "Payment dispute lost",
    "Zahlungsstreitigkeit verloren",
    "Litige de paiement perdu",
    "Disputa de pago perdida",
  ],
  "subscription.created": [
    "Subscription started",
    "Abonnement gestartet",
    "Abonnement démarré",
    "Suscripción iniciada",
  ],
  "subscription.renewed": [
    "Subscription renewed",
    "Abonnement verlängert",
    "Abonnement renouvelé",
    "Suscripción renovada",
  ],
  "subscription.payment_failed": [
    "Subscription payment failed",
    "Abonnement-Zahlung fehlgeschlagen",
    "Paiement d’abonnement échoué",
    "Pago de suscripción fallido",
  ],
  "subscription.action_required": [
    "Subscription payment needs the customer",
    "Abonnement-Zahlung braucht den Kunden",
    "Le paiement d’abonnement attend le client",
    "El pago de la suscripción necesita al cliente",
  ],
  "subscription.paused": [
    "Subscription paused",
    "Abonnement pausiert",
    "Abonnement suspendu",
    "Suscripción en pausa",
  ],
  "subscription.resumed": [
    "Subscription resumed",
    "Abonnement fortgesetzt",
    "Abonnement repris",
    "Suscripción reanudada",
  ],
  "subscription.cancelled": [
    "Subscription cancelled",
    "Abonnement gekündigt",
    "Abonnement résilié",
    "Suscripción cancelada",
  ],
} as const;
