/** Seed a template with the native sections and keep their original relative order. */
import { newBlock, newPage } from "../model";
import { newSectionId } from "../commands";
import {
  commerceSections,
  commerceSlug,
  type CommerceLayout,
} from "../commerce-layout";
import type { SurfacePart } from "../../../../frontend/src/shared/commerce/surfaces";

const titles = {
  product: [
    "Product page layout",
    "Layout der Produktseite",
    "Mise en page produit",
    "Diseño de la ficha de producto",
  ],
  category: [
    "Category layout",
    "Layout der Kategorieseite",
    "Mise en page catégorie",
    "Diseño de la categoría",
  ],
  purchase: [
    "Gallery and purchase",
    "Galerie und Kaufbereich",
    "Galerie et achat",
    "Galería y compra",
  ],
  details: [
    "Description and details",
    "Beschreibung und Details",
    "Description et détails",
    "Descripción y detalles",
  ],
  assistance: [
    "Help and recommendations",
    "Hilfe und Empfehlungen",
    "Aide et recommandations",
    "Ayuda y recomendaciones",
  ],
  reviews: ["Reviews", "Bewertungen", "Avis", "Reseñas"],
  filters: [
    "Category and filters",
    "Kategorie und Filter",
    "Catégorie et filtres",
    "Categoría y filtros",
  ],
  listing: [
    "Product listing",
    "Produktliste",
    "Liste de produits",
    "Lista de productos",
  ],
  account: [
    "Customer account",
    "Kundenkonto",
    "Compte client",
    "Cuenta de cliente",
  ],
  overview: [
    "Orders, addresses and payment methods",
    "Bestellungen, Adressen und Zahlungsarten",
    "Commandes, adresses et moyens de paiement",
    "Pedidos, direcciones y formas de pago",
  ],
  company: [
    "Company portal",
    "Firmenportal",
    "Portail d’entreprise",
    "Portal de empresa",
  ],
  purchasing: [
    "Purchasing, approvals and company orders",
    "Einkauf, Freigaben und Firmenbestellungen",
    "Achats, approbations et commandes d’entreprise",
    "Compras, aprobaciones y pedidos de empresa",
  ],
  partner: [
    "Partner portal",
    "Partnerportal",
    "Portail partenaire",
    "Portal de socios",
  ],
  payouts: [
    "Offers, orders and payouts of the partner",
    "Angebote, Bestellungen und Auszahlungen des Partners",
    "Offres, commandes et versements du partenaire",
    "Ofertas, pedidos y pagos del socio",
  ],
  booking: ["Booking", "Buchung", "Réservation", "Reservas"],
  marketplace: ["Marketplace", "Marktplatz", "Place de marché", "Mercado"],
  offers: [
    "Offers to buy",
    "Angebote zum Kaufen",
    "Offres à acheter",
    "Ofertas para comprar",
  ],
  counter: ["Point of sale", "Kasse", "Point de vente", "Punto de venta"],
  goods: [
    "Products of the register",
    "Produkte der Kasse",
    "Produits de la caisse",
    "Productos de la caja",
  ],
  staff: [
    "Staff app",
    "Mitarbeiter-App",
    "Application du personnel",
    "App del personal",
  ],
  tasks: [
    "Tasks of the day",
    "Aufgaben des Tages",
    "Tâches du jour",
    "Tareas del día",
  ],
};
/** What a layout or one of its built-in sections is called. */
export function commerceTitle(id: string, language: string) {
  const names = titles[id as keyof typeof titles] ?? [id];
  return (
    names[["en", "de", "fr", "es"].indexOf(language.split("-")[0])] ?? names[0]
  );
}

export function commerceDraft(
  kind: CommerceLayout,
  channel: string,
  main: string,
  language: string,
  /** What the surface shows besides its controls, after the published offers. */
  parts: readonly SurfacePart[] = [],
) {
  const page = newPage(channel, main, commerceTitle(kind, main));
  return {
    ...page,
    title: { ...page.title, [language]: commerceTitle(kind, language) },
    slug: commerceSlug(kind),
    status: "published" as const,
    content: {
      blocks: [
        ...commerceSections[kind].map((id) => {
          const block = newBlock("native", main, commerceTitle(id, main));
          return {
            ...block,
            id,
            text: { ...block.text, [language]: commerceTitle(id, language) },
          };
        }),
        ...parts.map((part) => ({
          ...newBlock("part", main, ""),
          id: newSectionId(),
          // Every part shows its own heading in the reader's language.
          text: {},
          part: { id: part.id, version: 1, config: part.config },
        })),
      ],
    },
  };
}
