/** Names of the triggers and rule fields about agreements, their obligations, rentals and usage; triggers other vocabularies already name stay there. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { orderObligationWords } from "../../../../../frontend/src/shared/i18n/order-obligations-i18n";
import { operationWords } from "../../../../../frontend/src/shared/i18n/operations-i18n";
const words: Record<string, readonly [string, string, string, string]> = {
  "agreement.committed": [
    "Agreement concluded",
    "Vereinbarung geschlossen",
    "Accord conclu",
    "Acuerdo cerrado",
  ],
  "obligation.satisfied": [
    "Obligation fulfilled",
    "Verpflichtung erfüllt",
    "Obligation remplie",
    "Obligación cumplida",
  ],
  "obligation.overdue": [
    "Obligation overdue",
    "Verpflichtung überfällig",
    "Obligation en retard",
    "Obligación vencida",
  ],
  "usage.period_closed": [
    "Billing period closed",
    "Abrechnungszeitraum abgeschlossen",
    "Période de facturation clôturée",
    "Periodo de facturación cerrado",
  ],
  "rental.handed_over": [
    "Rental handed over",
    "Mietgegenstand übergeben",
    "Location remise",
    "Alquiler entregado",
  ],
  "rental.returned": [
    "Rental returned",
    "Mietgegenstand zurückgegeben",
    "Location restituée",
    "Alquiler devuelto",
  ],
  "entitlement.changed": [
    "Access right changed",
    "Zugangsrecht geändert",
    "Droit d’accès modifié",
    "Derecho de acceso modificado",
  ],
  "payout.released": [
    "Payout released",
    "Auszahlung freigegeben",
    "Versement libéré",
    "Pago liberado",
  ],
  "payout.recovered": [
    "Partner paid money back",
    "Partner hat Geld zurückgezahlt",
    "Remboursement reçu d’un partenaire",
    "Un socio devolvió dinero",
  ],
  "product.created": [
    "Product created",
    "Produkt angelegt",
    "Produit créé",
    "Producto creado",
  ],
  "product.updated": [
    "Product changed",
    "Produkt geändert",
    "Produit modifié",
    "Producto modificado",
  ],
  "document.created": [
    "Document created",
    "Dokument erstellt",
    "Document créé",
    "Documento creado",
  ],
  "delivery.split": [
    "Delivery split",
    "Lieferung aufgeteilt",
    "Livraison divisée",
    "Entrega dividida",
  ],
  "pos.discount_changed": [
    "Register discount changed",
    "Kassenrabatt geändert",
    "Remise de caisse modifiée",
    "Descuento de caja modificado",
  ],
  "pos.customer_selected": [
    "Customer selected at the register",
    "Kunde an der Kasse gewählt",
    "Client sélectionné en caisse",
    "Cliente elegido en caja",
  ],
  "intelligence.run.changed": [
    "Agent run changed",
    "Agentenlauf geändert",
    "Exécution d’agent modifiée",
    "Ejecución de agente modificada",
  ],
  "intelligence.agent.allocated": [
    "Agent assigned",
    "Agent zugeteilt",
    "Agent attribué",
    "Agente asignado",
  ],
  "intelligence.agents.controlled": [
    "Agent control changed",
    "Agentensteuerung geändert",
    "Contrôle des agents modifié",
    "Control de agentes modificado",
  ],
  "agreement.exists": [
    "Has an agreement",
    "Hat eine Vereinbarung",
    "A un accord",
    "Tiene un acuerdo",
  ],
  "model.id": [
    "Business model",
    "Geschäftsmodell",
    "Modèle commercial",
    "Modelo de negocio",
  ],
  "model.version": [
    "Version of the business model",
    "Version des Geschäftsmodells",
    "Version du modèle commercial",
    "Versión del modelo de negocio",
  ],
  "obligation.openCount": [
    "Number of open obligations",
    "Anzahl offener Verpflichtungen",
    "Nombre d’obligations ouvertes",
    "Número de obligaciones abiertas",
  ],
  "obligation.openSteps": [
    "Open obligation",
    "Offene Verpflichtung",
    "Obligation ouverte",
    "Obligación abierta",
  ],
  "obligation.overdueCount": [
    "Number of overdue obligations",
    "Anzahl überfälliger Verpflichtungen",
    "Nombre d’obligations en retard",
    "Número de obligaciones vencidas",
  ],
  "obligation.overdueSteps": [
    "Overdue obligation",
    "Überfällige Verpflichtung",
    "Obligation en retard",
    "Obligación vencida",
  ],
  "rental.openCount": [
    "Number of open rentals",
    "Anzahl offener Mieten",
    "Nombre de locations en cours",
    "Número de alquileres abiertos",
  ],
  "rental.states": [
    "Status of a rental",
    "Status einer Miete",
    "Statut d’une location",
    "Estado de un alquiler",
  ],
  "meter.openUnits": [
    "Usage not billed yet (units)",
    "Noch nicht abgerechneter Verbrauch (Einheiten)",
    "Consommation non facturée (unités)",
    "Consumo sin facturar (unidades)",
  ],
  "meter.closedPeriods": [
    "Number of closed billing periods",
    "Anzahl abgeschlossener Abrechnungszeiträume",
    "Nombre de périodes clôturées",
    "Número de periodos cerrados",
  ],
  contains: ["is", "ist", "est", "es"],
  empty: ["there is none", "gibt es nicht", "il n’y en a pas", "no hay"],
  yes: ["Yes", "Ja", "Oui", "Sí"],
  no: ["No", "Nein", "Non", "No"],
  choose: ["Choose", "Auswählen", "Choisir", "Elegir"],
  reserved: ["Reserved", "Reserviert", "Réservée", "Reservado"],
  handed_over: ["Handed over", "Übergeben", "Remise", "Entregado"],
  returned: ["Returned", "Zurückgegeben", "Restituée", "Devuelto"],
  damaged: ["Damaged", "Beschädigt", "Endommagée", "Dañado"],
  closed: ["Closed", "Abgeschlossen", "Clôturée", "Cerrado"],
  onlyInFlows: [
    "Known after an order only, so a rule with this condition works in flows, not in promotions or taxes. Without an agreement the flow stops and names the missing fact.",
    "Erst nach einer Bestellung bekannt. Eine Regel mit dieser Bedingung funktioniert daher in Flows, nicht in Aktionen oder Steuern. Ohne Vereinbarung stoppt der Flow und nennt die fehlende Angabe.",
    "Connu seulement après une commande : une règle avec cette condition sert dans les flux, pas dans les promotions ou les taxes. Sans accord, le flux s’arrête et indique l’information manquante.",
    "Solo se conoce tras un pedido: una regla con esta condición sirve en flujos, no en promociones ni impuestos. Sin acuerdo, el flujo se detiene e indica el dato que falta.",
  ],
  completeOnlyWhenDone: [
    "An order with open obligations cannot be completed. This step then fails and names them; it never fulfils or skips an obligation.",
    "Eine Bestellung mit offenen Verpflichtungen lässt sich nicht abschließen. Der Schritt schlägt dann fehl und nennt sie; er erfüllt oder überspringt keine Verpflichtung.",
    "Une commande avec des obligations ouvertes ne peut pas être terminée. L’étape échoue alors et les nomme ; elle ne remplit ni n’ignore aucune obligation.",
    "Un pedido con obligaciones abiertas no se puede completar. El paso falla entonces y las nombra; nunca cumple ni omite una obligación.",
  ],
};
/** The obligation types a rule can name. */
export const obligationSteps = Object.keys(orderObligationWords).filter((key) =>
  key.startsWith("veyndo:"),
);
export const rentalStates = [
  "reserved",
  "handed_over",
  "returned",
  "damaged",
  "closed",
];
export function useAgreementText() {
  const { locale } = useLocale();
  const i = Math.max(0, ["en", "de", "fr", "es"].indexOf(locale.slice(0, 2)));
  return (key: string): string | undefined =>
    (words[key] ??
      (operationWords as Record<string, readonly string[]>)[key])?.[i];
}
