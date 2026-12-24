/** Reasons why a capability contract cannot become or update an action of an app draft. The server sends stable codes. */
export const appCapabilityErrors: Record<string, readonly string[]> = {
  capabilityWithoutAction: [
    "This capability is not a single app action. Workflows, lifecycles, checkout steps and native functions stay with their provider.",
    "Diese Fähigkeit ist keine einzelne App-Aktion. Abläufe, Bestellstatus, Checkout-Schritte und native Funktionen bleiben bei ihrem Anbieter.",
    "Cette capacité n’est pas une action d’app isolée. Les workflows, cycles de vie, étapes du checkout et fonctions natives restent chez leur fournisseur.",
    "Esta capacidad no es una acción individual de app. Los flujos, ciclos de vida, pasos del checkout y funciones nativas siguen en su proveedor.",
  ],
  capabilityImplementationChanged: [
    "The app behind this capability was updated or removed. Load the capabilities again before you continue. Your draft is unchanged.",
    "Die App hinter dieser Fähigkeit wurde aktualisiert oder entfernt. Lade die Fähigkeiten neu, bevor du fortfährst. Dein Entwurf bleibt unverändert.",
    "L’app derrière cette capacité a été mise à jour ou supprimée. Rechargez les capacités avant de continuer. Votre brouillon est inchangé.",
    "La app de esta capacidad se actualizó o eliminó. Vuelve a cargar las capacidades antes de continuar. Tu borrador no ha cambiado.",
  ],
  capabilityContradictsImplementation: [
    "The contract states other rights, approvals or effects than the app really has. Load the original contract again.",
    "Der Vertrag nennt andere Rechte, Freigaben oder Wirkungen, als die App tatsächlich hat. Lade den ursprünglichen Vertrag neu.",
    "Le contrat indique d’autres droits, validations ou effets que ceux de l’app. Rechargez le contrat d’origine.",
    "El contrato indica otros permisos, aprobaciones o efectos que los reales de la app. Vuelve a cargar el contrato original.",
  ],
  capabilityBindingMissing: [
    "The report does not contain the package it describes. Read the contracts of this app again.",
    "Der Bericht enthält das beschriebene Paket nicht. Lies die Verträge dieser App erneut.",
    "Le rapport ne contient pas le paquet décrit. Relisez les contrats de cette app.",
    "El informe no contiene el paquete que describe. Vuelve a leer los contratos de esta app.",
  ],
  capabilityActionNotInDraft: [
    "Your draft no longer contains this action. Add it again instead of updating it.",
    "Dein Entwurf enthält diese Aktion nicht mehr. Füge sie neu hinzu, statt sie zu aktualisieren.",
    "Votre brouillon ne contient plus cette action. Ajoutez-la de nouveau au lieu de la mettre à jour.",
    "Tu borrador ya no contiene esta acción. Añádela de nuevo en lugar de actualizarla.",
  ],
};
