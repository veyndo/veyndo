/** What the business models that ship with Veyndo are called, in Studio and in the shop. A model or an offer the shop named itself keeps that name. */
const names = {
  "dtc-retail": {
    en: "Own-brand retail",
    de: "Handel mit eigener Marke",
    fr: "Vente directe de sa marque",
    es: "Venta directa de marca propia",
  },
  "physical-goods": {
    en: "Physical goods",
    de: "Warenverkauf",
    fr: "Biens physiques",
    es: "Bienes físicos",
  },
  "digital-access": {
    en: "Digital access & entitlements",
    de: "Digitale Leistung & Rechte",
    fr: "Accès numériques",
    es: "Acceso digital",
  },
  rental: {
    en: "Rental & handover",
    de: "Verleih & Rückgabe",
    fr: "Location et remise",
    es: "Alquiler y entrega",
  },
  subscription: {
    en: "Subscription cycles",
    de: "Abonnement",
    fr: "Abonnement",
    es: "Suscripción",
  },
  "usage-billing": {
    en: "Metered usage billing",
    de: "Verbrauchsabrechnung",
    fr: "Facturation à l’usage",
    es: "Facturación por consumo",
  },
  "combined-messdienst": {
    en: "Combined business model (device, installation, usage and access)",
    de: "Kombiniertes Geschäftsmodell (Gerät, Einbau, Verbrauch und Zugang)",
    fr: "Modèle combiné (appareil, installation, consommation et accès)",
    es: "Modelo combinado (equipo, instalación, consumo y acceso)",
  },
  "booking-capacity": {
    en: "Booking & time-slot capacity",
    de: "Termin- & Kapazitätsbuchung",
    fr: "Réservation de capacité",
    es: "Reserva de capacidad",
  },
  services: {
    en: "Services & SLA",
    de: "Dienstleistungen",
    fr: "Services",
    es: "Servicios",
  },
  "membership-access": {
    en: "Membership access",
    de: "Mitgliedschaft",
    fr: "Adhésion",
    es: "Membresía",
  },
  "b2b-contract": {
    en: "B2B contract",
    de: "B2B-Rahmenvertrag",
    fr: "Contrat B2B",
    es: "Contrato B2B",
  },
  "negotiated-deal": {
    en: "Negotiated deal / Quote",
    de: "Verhandeltes Angebot",
    fr: "Devis négocié",
    es: "Acuerdo negociado",
  },
  marketplace: {
    en: "Multi-party marketplace",
    de: "Marktplatz mit Partnern",
    fr: "Place de marché",
    es: "Mercado multiparte",
  },
} as const;

export type BuiltinModelId = keyof typeof names;

/** The name of a built-in model in the language of `locale`; nothing for a model of the shop's own. */
export function businessModelName(
  id: string,
  locale: string,
): string | undefined {
  if (!(id in names)) return;
  const name = names[id as BuiltinModelId];
  const language = (["de", "fr", "es"] as const).find((one) =>
    locale.startsWith(one),
  );
  return name[language ?? "en"];
}

/** What a page calls an offer it lists: the name the shop gave it, else that of the built-in model it sells. */
export const listedName = (
  model: { id: string; title?: string; source?: string; named?: boolean },
  locale: string,
) =>
  (model.source === "builtin" &&
    !model.named &&
    businessModelName(model.id, locale)) ||
  model.title ||
  model.id;
