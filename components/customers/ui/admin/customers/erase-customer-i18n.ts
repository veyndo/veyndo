/** Vocabulary of the customer erasure in Studio (EN/DE/FR/ES). */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";

export const eraseCustomerWords = {
  action: [
    "Erase customer",
    "Kunden löschen",
    "Effacer le client",
    "Borrar cliente",
  ],
  title: [
    "Erase this customer?",
    "Diesen Kunden löschen?",
    "Effacer ce client ?",
    "¿Borrar este cliente?",
  ],
  what: [
    "The account, addresses, carts, product reviews, company memberships, saved payment methods and change history of {customer} are erased. This cannot be undone.",
    "Konto, Adressen, Warenkörbe, Produktbewertungen, Firmenzugehörigkeiten, gespeicherte Zahlungsarten und Änderungsverlauf von {customer} werden gelöscht. Das lässt sich nicht rückgängig machen.",
    "Le compte, les adresses, les paniers, les avis sur les produits, les rattachements à des entreprises, les moyens de paiement enregistrés et l'historique de {customer} sont effacés. Cette action est irréversible.",
    "Se borran la cuenta, las direcciones, los carritos, las reseñas de productos, las pertenencias a empresas, los métodos de pago guardados y el historial de {customer}. Esta acción no se puede deshacer.",
  ],
  stays: [
    "Orders and issued documents stay as business records of your shop, with the contact data of the purchase.",
    "Bestellungen und ausgestellte Belege bleiben als Geschäftsunterlagen deines Shops erhalten, mit den Kontaktdaten des Kaufs.",
    "Les commandes et les documents émis restent des pièces commerciales de votre boutique, avec les coordonnées de l'achat.",
    "Los pedidos y los documentos emitidos se conservan como registros comerciales de tu tienda, con los datos de contacto de la compra.",
  ],
} as const;
export type EraseCustomerWord = keyof typeof eraseCustomerWords;
export function useEraseCustomerText() {
  const { locale } = useLocale();
  const i = locale.startsWith("de")
    ? 1
    : locale.startsWith("fr")
      ? 2
      : locale.startsWith("es")
        ? 3
        : 0;
  return (key: EraseCustomerWord, values?: Record<string, string>) =>
    eraseCustomerWords[key][i].replace(
      /\{(\w+)\}/g,
      (_, k: string) => values?.[k] ?? `{${k}}`,
    );
}
