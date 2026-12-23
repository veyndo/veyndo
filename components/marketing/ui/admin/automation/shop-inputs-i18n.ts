/** Words for the named inputs of flows and rules and the kinds of values they stand for. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
const words = {
  title: [
    "Values in this shop",
    "Werte in diesem Shop",
    "Valeurs dans cette boutique",
    "Valores en esta tienda",
  ],
  hint: [
    "What belongs to one shop only, such as a customer group or an address, has a name here. In another shop the same definition uses that shop's own value.",
    "Was nur zu einem Shop gehört, zum Beispiel eine Kundengruppe oder eine Adresse, hat hier einen Namen. In einem anderen Shop nutzt dieselbe Definition dessen eigenen Wert.",
    "Ce qui n’appartient qu’à une boutique, comme un groupe de clients ou une adresse, porte ici un nom. Dans une autre boutique, la même définition utilise la valeur propre à celle-ci.",
    "Lo que solo pertenece a una tienda, como un grupo de clientes o una dirección, tiene aquí un nombre. En otra tienda, la misma definición usa el valor propio de esa tienda.",
  ],
  missing: [
    "No value yet. Until there is one, this does not run in this shop.",
    "Noch kein Wert. Bis einer da ist, läuft das in diesem Shop nicht.",
    "Pas encore de valeur. D’ici là, cela ne s’exécute pas dans cette boutique.",
    "Aún sin valor. Hasta que lo haya, esto no se ejecuta en esta tienda.",
  ],
  unsaved: [
    "Added when you save.",
    "Wird beim Speichern angelegt.",
    "Ajoutée lors de l’enregistrement.",
    "Se añade al guardar.",
  ],
  save: [
    "Save value of {name}",
    "Wert von {name} speichern",
    "Enregistrer la valeur de {name}",
    "Guardar el valor de {name}",
  ],
  replace: [
    "Replace {name}",
    "{name} ersetzen",
    "Remplacer {name}",
    "Sustituir {name}",
  ],
  customerGroup: [
    "Customer group",
    "Kundengruppe",
    "Groupe de clients",
    "Grupo de clientes",
  ],
  salesChannel: [
    "Sales channel",
    "Verkaufskanal",
    "Canal de vente",
    "Canal de venta",
  ],
  product: ["Product", "Produkt", "Produit", "Producto"],
  category: ["Category", "Kategorie", "Catégorie", "Categoría"],
  manufacturer: ["Manufacturer", "Hersteller", "Fabricant", "Fabricante"],
  productStream: [
    "Product group",
    "Produktgruppe",
    "Groupe de produits",
    "Grupo de productos",
  ],
  propertyGroup: ["Property", "Eigenschaft", "Propriété", "Propiedad"],
  propertyOption: [
    "Property value",
    "Ausprägung",
    "Valeur de propriété",
    "Valor de propiedad",
  ],
  shippingMethod: [
    "Shipping method",
    "Versandart",
    "Mode de livraison",
    "Método de envío",
  ],
  paymentMethod: [
    "Payment method",
    "Zahlungsart",
    "Mode de paiement",
    "Método de pago",
  ],
  taxRate: ["Tax rate", "Steuersatz", "Taux de taxe", "Tipo impositivo"],
  knowledgeSource: [
    "Knowledge source",
    "Wissensquelle",
    "Source de connaissances",
    "Fuente de conocimiento",
  ],
  mail: ["Email address", "E-Mail-Adresse", "Adresse e-mail", "Correo"],
  webhook: ["Web address", "Webadresse", "Adresse web", "Dirección web"],
  text: ["Text", "Text", "Texte", "Texto"],
} as const;
export function useShopInputText() {
  const { locale } = useLocale();
  const i = Math.max(0, ["en", "de", "fr", "es"].indexOf(locale.slice(0, 2)));
  return {
    t: (
      key: "title" | "hint" | "missing" | "unsaved" | "save" | "replace",
      name = "",
    ) => words[key][i].replace("{name}", name),
    /** The kind of value in plain words; one this release does not know stays readable as sent. */
    kindName: (kind: string) =>
      kind in words ? words[kind as keyof typeof words][i] : kind,
  };
}
