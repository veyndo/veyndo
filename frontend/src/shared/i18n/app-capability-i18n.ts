/** Merchant intent and executable decision examples use the shared four-language Studio vocabulary. */
import { appIntentWords } from "./app-intent-i18n";
import { useLocale } from "./i18n";
export const appCapabilityWords = {
  ...appIntentWords,
  exampleFailure: [
    "Business example {example} failed. Review the expected result and the component before saving or installing.",
    "Geschäftsbeispiel {example} ist fehlgeschlagen. Prüfe das erwartete Ergebnis und die Komponente vor dem Speichern oder Installieren.",
    "L’exemple métier {example} a échoué. Vérifiez le résultat attendu et le composant avant de sauvegarder ou d’installer.",
    "El ejemplo comercial {example} falló. Revisa el resultado esperado y el componente antes de guardar o instalar.",
  ],
  capability: ["App idea", "App-Idee", "Idée d’app", "Idea de la app"],
  hint: [
    "Describe what this app should achieve. Its data, interface and decisions stay in one versioned definition.",
    "Beschreibe, was diese App erreichen soll. Daten, Oberfläche und Entscheidungen bleiben in einer versionierten Definition.",
    "Décrivez ce que cette app doit accomplir. Données, interface et décisions restent dans une définition versionnée.",
    "Describe qué debe lograr esta app. Los datos, la interfaz y las decisiones siguen en una definición versionada.",
  ],
  intent: [
    "What should the app do?",
    "Was soll die App tun?",
    "Que doit faire l’app ?",
    "¿Qué debe hacer la app?",
  ],
  assumptions: [
    "What must the app respect?",
    "Was muss die App beachten?",
    "Quelles consignes pour l’app ?",
    "¿Qué debe respetar la app?",
  ],
  add: [
    "Add a requirement",
    "Vorgabe hinzufügen",
    "Ajouter une consigne",
    "Añadir un requisito",
  ],
  remove: [
    "Remove requirement",
    "Vorgabe entfernen",
    "Supprimer la consigne",
    "Eliminar requisito",
  ],
  examples: [
    "Executable decision examples",
    "Ausführbare Entscheidungsbeispiele",
    "Exemples de décisions exécutables",
    "Ejemplos de decisiones ejecutables",
  ],
  checks: [
    "Declared examples run in the same isolated component as checkout before a version is saved or installed. A mismatch blocks that step. Use synthetic data only.",
    "Deklarierte Beispiele laufen vor dem Speichern oder Installieren in derselben abgeschirmten Komponente wie im Checkout. Eine Abweichung blockiert diesen Schritt. Verwende ausschließlich Beispieldaten.",
    "Les exemples déclarés s’exécutent dans le même composant isolé que le checkout avant la sauvegarde ou l’installation. Un écart bloque cette étape. Utilisez uniquement des données fictives.",
    "Los ejemplos declarados se ejecutan en el mismo componente aislado del checkout antes de guardar o instalar. Una diferencia bloquea ese paso. Usa solo datos ficticios.",
  ],
  empty: [
    "No executable examples declared. This does not verify the app’s business behavior. Add typed commerce examples through its package or coding-agent proposal.",
    "Keine ausführbaren Beispiele deklariert. Damit ist das Geschäftsverhalten der App nicht geprüft. Ergänze typisierte Commerce-Beispiele über das Paket oder einen Coding-Agenten-Vorschlag.",
    "Aucun exemple exécutable déclaré. Le comportement métier de l’app n’est donc pas vérifié. Ajoutez des exemples typés via son paquet ou une proposition d’agent.",
    "No hay ejemplos ejecutables declarados. Esto no verifica el comportamiento comercial de la app. Añade ejemplos tipados mediante el paquete o una propuesta del agente.",
  ],
  subtotal: [
    "Cart subtotal",
    "Warenkorb-Zwischenbetrag",
    "Sous-total du panier",
    "Subtotal del carrito",
  ],
  adjustment: [
    "Expected adjustment",
    "Erwartete Anpassung",
    "Ajustement attendu",
    "Ajuste esperado",
  ],
  price: ["Price", "Preis", "Prix", "Precio"],
  discount: ["Discount", "Rabatt", "Remise", "Descuento"],
  shipping: ["Shipping", "Versand", "Livraison", "Envío"],
  validation: ["Validation", "Prüfung", "Validation", "Validación"],
  accepted: [
    "Expected: accepted",
    "Erwartung: angenommen",
    "Attendu : accepté",
    "Esperado: aceptado",
  ],
  rejected: [
    "Expected: rejected",
    "Erwartung: abgelehnt",
    "Attendu : refusé",
    "Esperado: rechazado",
  ],
  contractsTitle: [
    "Capability contract inventory",
    "Fähigkeitsvertrags-Inventar",
    "Inventaire des contrats de capacité",
    "Inventario de contratos de capacidad",
  ],
  contractsLoad: [
    "Load contract inventory",
    "Vertrags-Inventar laden",
    "Charger l’inventaire des contrats",
    "Cargar inventario de contratos",
  ],
  contractsLoading: ["Loading…", "Lädt…", "Chargement…", "Cargando…"],
  contractsSummary: [
    "{apps} apps and built-in modules · {contracts} capabilities · {gaps} notes",
    "{apps} Apps und eingebaute Module · {contracts} Fähigkeiten · {gaps} Hinweise",
    "{apps} apps et modules intégrés · {contracts} capacités · {gaps} remarques",
    "{apps} apps y módulos integrados · {contracts} capacidades · {gaps} avisos",
  ],
  contractsDuplicates: [
    "Some apps offer the same thing",
    "Einige Apps bieten dasselbe an",
    "Certaines apps proposent la même chose",
    "Algunas apps ofrecen lo mismo",
  ],
  contractsActive: ["Active", "Aktiv", "Actif", "Activo"],
  contractsInactive: ["Inactive", "Inaktiv", "Inactif", "Inactivo"],
  contractsAddAction: [
    "Add as manifest action",
    "Als Manifest-Aktion übernehmen",
    "Ajouter comme action du manifeste",
    "Añadir como acción del manifiesto",
  ],
  contractsUpdateAction: [
    "Update the action in the draft",
    "Aktion im Entwurf aktualisieren",
    "Mettre à jour l’action du brouillon",
    "Actualizar la acción del borrador",
  ],
  contractsConflicts: [
    "The app works differently here, and your draft was kept: {fields}.",
    "Die App arbeitet hier anders, dein Entwurf wurde behalten: {fields}.",
    "L’app fonctionne autrement ici, votre brouillon a été conservé : {fields}.",
    "La app funciona de otro modo aquí y se conservó tu borrador: {fields}.",
  ],
  contractsActionAdded: [
    "Projected contract action {name} into draft manifest.",
    "Vertragsaktion {name} in den Entwurf übernommen.",
    "Action de contrat {name} ajoutée au brouillon.",
    "Acción de contrato {name} proyectada en el borrador.",
  ],
  contractsActionMerged: [
    "Merged contract action {name} while preserving {count} customized fields.",
    "Vertragsaktion {name} zusammengeführt ({count} angepasste Felder erhalten).",
    "Action de contrat {name} fusionnée ({count} champs personnalisés conservés).",
    "Acción de contrato {name} fusionada conservando {count} campos personalizados.",
  ],
  contractsEmpty: [
    "No installed capability contracts reported yet.",
    "Noch keine installierten Fähigkeitsverträge vorhanden.",
    "Aucun contrat de capacité installé signalé.",
    "Aún no se han informado contratos de capacidad instalados.",
  ],
} as const;
export function useAppCapabilityText() {
  const { locale } = useLocale();
  return (key: keyof typeof appCapabilityWords) =>
    appCapabilityWords[key][
      { "en-GB": 0, "de-DE": 1, "fr-FR": 2, "es-ES": 3 }[locale]
    ];
}
