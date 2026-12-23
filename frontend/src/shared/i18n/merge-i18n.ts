/** Review of merged edits for every kind of document: decisions between a person and a proposal, names of documents and of their parts. */
import type { DocumentKind } from "../merge/merge";
import { manifestWords } from "./app-review-i18n";
import { useLocale } from "./i18n";
export const mergeWords = {
  review: [
    "Merge with your changes",
    "Mit deinen Änderungen zusammenführen",
    "Fusion avec vos modifications",
    "Combinar con tus cambios",
  ],
  waiting: [
    "You changed this after the proposal was made. Where you both changed the same place, you decide. Nothing has been saved yet.",
    "Du hast das nach dem Vorschlag geändert. Wo ihr beide dieselbe Stelle geändert habt, entscheidest du. Bisher wurde nichts gespeichert.",
    "Vous avez modifié ceci après la proposition. Là où vous avez tous deux modifié le même endroit, c’est vous qui décidez. Rien n’a encore été enregistré.",
    "Cambiaste esto después de la propuesta. Donde ambos cambiasteis el mismo lugar, decides tú. Aún no se ha guardado nada.",
  ],
  merged: [
    "You changed this after the proposal was made. Your changes stay, the proposal is added to them.",
    "Du hast das nach dem Vorschlag geändert. Deine Änderungen bleiben, der Vorschlag kommt hinzu.",
    "Vous avez modifié ceci après la proposition. Vos modifications sont conservées, la proposition s’y ajoute.",
    "Cambiaste esto después de la propuesta. Tus cambios se conservan y se añade la propuesta.",
  ],
  protectedKept: [
    "Protected and left unchanged: {parts}",
    "Geschützt und unverändert geblieben: {parts}",
    "Protégé et laissé inchangé : {parts}",
    "Protegido y sin cambios: {parts}",
  ],
  decide: [
    "Apply with these choices",
    "Mit dieser Auswahl übernehmen",
    "Appliquer avec ces choix",
    "Aplicar con esta selección",
  ],
  conflicts: [
    "Your changes and the AI differ here",
    "Hier unterscheiden sich deine Änderungen und die KI",
    "Ici, vos modifications et l’IA diffèrent",
    "Aquí difieren tus cambios y la IA",
  ],
  conflictsHint: [
    "Your version stays unless you choose the AI version.",
    "Deine Fassung bleibt, solange du nicht die Fassung der KI wählst.",
    "Votre version est conservée, sauf si vous choisissez celle de l’IA.",
    "Se conserva tu versión salvo que elijas la de la IA.",
  ],
  mine: ["Your version", "Deine Fassung", "Votre version", "Tu versión"],
  ai: ["AI version", "Fassung der KI", "Version de l’IA", "Versión de la IA"],
  allMine: [
    "Keep all of mine",
    "Alle meine behalten",
    "Garder toutes les miennes",
    "Conservar todas las mías",
  ],
  allAi: [
    "Use all from the AI",
    "Alle von der KI übernehmen",
    "Prendre toutes celles de l’IA",
    "Usar todas las de la IA",
  ],
  draftConflicts: [
    "Your draft and the saved version differ here",
    "Hier unterscheiden sich dein Entwurf und die gespeicherte Fassung",
    "Ici, votre brouillon et la version enregistrée diffèrent",
    "Aquí difieren tu borrador y la versión guardada",
  ],
  draftConflictsHint: [
    "The saved version stays unless you choose your draft.",
    "Die gespeicherte Fassung bleibt, solange du nicht deinen Entwurf wählst.",
    "La version enregistrée est conservée, sauf si vous choisissez votre brouillon.",
    "Se conserva la versión guardada salvo que elijas tu borrador.",
  ],
  savedSide: [
    "Saved version",
    "Gespeicherte Fassung",
    "Version enregistrée",
    "Versión guardada",
  ],
  draftSide: ["Your draft", "Dein Entwurf", "Votre brouillon", "Tu borrador"],
  allSaved: [
    "Keep everything saved",
    "Alles Gespeicherte behalten",
    "Garder tout ce qui est enregistré",
    "Conservar todo lo guardado",
  ],
  allDraft: [
    "Use everything from my draft",
    "Alles aus meinem Entwurf übernehmen",
    "Prendre tout mon brouillon",
    "Usar todo mi borrador",
  ],
  liveConflicts: [
    "The live shop and the sandbox differ here",
    "Hier unterscheiden sich Live-Shop und Sandbox",
    "Ici, la boutique en ligne et le bac à sable diffèrent",
    "Aquí difieren la tienda en vivo y el entorno de prueba",
  ],
  liveConflictsHint: [
    "The live shop keeps its version unless you choose the sandbox.",
    "Der Live-Shop behält seine Fassung, solange du nicht die Sandbox wählst.",
    "La boutique en ligne garde sa version, sauf si vous choisissez le bac à sable.",
    "La tienda en vivo conserva su versión salvo que elijas el entorno de prueba.",
  ],
  liveSide: ["Live shop", "Live-Shop", "Boutique en ligne", "Tienda en vivo"],
  sandboxSide: ["Sandbox", "Sandbox", "Bac à sable", "Entorno de prueba"],
  allLive: [
    "Keep everything of the live shop",
    "Alles aus dem Live-Shop behalten",
    "Garder tout de la boutique en ligne",
    "Conservar todo lo de la tienda en vivo",
  ],
  allSandbox: [
    "Use everything from the sandbox",
    "Alles aus der Sandbox übernehmen",
    "Prendre tout du bac à sable",
    "Usar todo lo del entorno de prueba",
  ],
  releaseConflicts: [
    "Changed again since the release",
    "Seit der Veröffentlichung erneut geändert",
    "Modifié à nouveau depuis la publication",
    "Cambiado de nuevo desde la publicación",
  ],
  releaseConflictsHint: [
    "Your later change stays unless you choose otherwise.",
    "Deine spätere Änderung bleibt, wenn du nichts anderes wählst.",
    "Votre modification ultérieure est conservée, sauf choix contraire.",
    "Tu cambio posterior se conserva salvo que elijas otra cosa.",
  ],
  nowSide: [
    "As it is now",
    "Wie es jetzt ist",
    "Tel que maintenant",
    "Como está ahora",
  ],
  beforeSide: [
    "Before the release",
    "Vor der Veröffentlichung",
    "Avant la publication",
    "Antes de la publicación",
  ],
  allNow: [
    "Keep everything as it is now",
    "Alles lassen, wie es jetzt ist",
    "Tout garder tel que maintenant",
    "Conservar todo como está ahora",
  ],
  allBefore: [
    "Take everything from before the release",
    "Alles von vor der Veröffentlichung nehmen",
    "Tout reprendre d’avant la publication",
    "Tomar todo de antes de la publicación",
  ],
  originConflicts: [
    "Your shop and the origin differ here",
    "Hier unterscheiden sich dein Shop und der Ursprung",
    "Ici, votre boutique et l’origine diffèrent",
    "Aquí difieren tu tienda y el origen",
  ],
  originConflictsHint: [
    "Your version stays unless you choose the one of the origin.",
    "Deine Fassung bleibt, solange du nicht die des Ursprungs wählst.",
    "Votre version est conservée, sauf si vous choisissez celle de l’origine.",
    "Se conserva tu versión salvo que elijas la del origen.",
  ],
  hereSide: ["Your shop", "Dein Shop", "Votre boutique", "Tu tienda"],
  originSide: ["Origin", "Ursprung", "Origine", "Origen"],
  allOrigin: [
    "Use everything from the origin",
    "Alles vom Ursprung übernehmen",
    "Prendre tout de l’origine",
    "Usar todo lo del origen",
  ],
  termsWait: [
    "Prices, taxes and terms are never merged. Choose one.",
    "Preise, Steuern und Bedingungen werden nie zusammengeführt. Wähle eine Seite.",
    "Les prix, taxes et conditions ne sont jamais fusionnés. Choisissez.",
    "Los precios, impuestos y condiciones nunca se combinan. Elige uno.",
  ],
  conflictChanged: [
    "You both changed this.",
    "Ihr habt das beide geändert.",
    "Vous l’avez modifié tous les deux.",
    "Ambos lo habéis cambiado.",
  ],
  conflictRemoved: [
    "The AI left out something you wrote.",
    "Die KI hat etwas weggelassen, das von dir stammt.",
    "L’IA a omis quelque chose que vous avez écrit.",
    "La IA omitió algo que escribiste.",
  ],
  conflictRestored: [
    "The AI brings back something you deleted.",
    "Die KI bringt etwas zurück, das du gelöscht hast.",
    "L’IA rétablit quelque chose que vous avez supprimé.",
    "La IA recupera algo que eliminaste.",
  ],
  conflictOrder: [
    "You and the AI chose a different order.",
    "Du und die KI habt eine andere Reihenfolge gewählt.",
    "Vous et l’IA avez choisi un ordre différent.",
    "Tú y la IA elegisteis un orden distinto.",
  ],
  nothing: ["Not set", "Nicht gesetzt", "Non défini", "Sin definir"],
} as const;
const documentWords: Record<
  DocumentKind,
  readonly [string, string, string, string]
> = {
  app: ["App", "App", "App", "App"],
  page: ["Page", "Seite", "Page", "Página"],
  flow: ["Flow", "Ablauf", "Flux", "Flujo"],
  rule: ["Rule", "Regel", "Règle", "Regla"],
  promotion: ["Promotion", "Aktion", "Promotion", "Promoción"],
  channel: [
    "Sales channel",
    "Verkaufskanal",
    "Canal de vente",
    "Canal de venta",
  ],
  record: ["Record", "Eintrag", "Entrée", "Registro"],
  product: ["Product", "Produkt", "Produit", "Producto"],
  category: ["Category", "Kategorie", "Catégorie", "Categoría"],
  settings: [
    "Shop settings",
    "Shop-Einstellungen",
    "Réglages de la boutique",
    "Ajustes de la tienda",
  ],
  company: ["Company", "Unternehmen", "Entreprise", "Empresa"],
  whole: ["Everything", "Alles", "Tout", "Todo"],
};
type Words = Record<string, readonly [string, string, string, string]>;
/** Members that read the same wherever they appear. */
const commonWords: Words = {
  name: manifestWords.name,
  title: manifestWords.title,
  text: manifestWords.text,
  description: manifestWords.description,
  fields: manifestWords.fields,
  actions: manifestWords.actions,
  active: ["Active", "Aktiv", "Actif", "Activo"],
  condition: ["Condition", "Bedingung", "Condition", "Condición"],
  start: ["Start", "Beginn", "Début", "Inicio"],
  end: ["End", "Ende", "Fin", "Fin"],
};
/** Members of a document as a reader knows them; anything else keeps its technical name. */
const memberWords: Record<DocumentKind, Words> = {
  app: manifestWords,
  page: {
    content: ["Content", "Inhalt", "Contenu", "Contenido"],
    blocks: ["Sections", "Abschnitte", "Sections", "Secciones"],
    cells: ["Columns", "Spalten", "Colonnes", "Columnas"],
    rich: [
      "Formatted text",
      "Formatierter Text",
      "Texte mis en forme",
      "Texto con formato",
    ],
    image: ["Image", "Bild", "Image", "Imagen"],
    imageAlt: [
      "Image description",
      "Bildbeschreibung",
      "Description de l’image",
      "Descripción de la imagen",
    ],
    caption: ["Caption", "Bildunterschrift", "Légende", "Pie de imagen"],
    products: ["Products", "Produkte", "Produits", "Productos"],
    productMode: [
      "Product selection",
      "Produktauswahl",
      "Sélection de produits",
      "Selección de productos",
    ],
    style: ["Appearance", "Aussehen", "Apparence", "Apariencia"],
    link: ["Link", "Link", "Lien", "Enlace"],
    protected: ["Protection", "Schutz", "Protection", "Protección"],
    theme: ["Design", "Design", "Design", "Diseño"],
    brand: ["Brand", "Marke", "Marque", "Marca"],
    chrome: [
      "Header and footer",
      "Kopf- und Fußbereich",
      "En-tête et pied de page",
      "Cabecera y pie",
    ],
    navigation: ["Navigation", "Navigation", "Navigation", "Navegación"],
    announcement: ["Announcement", "Ankündigung", "Annonce", "Anuncio"],
    footer: ["Footer", "Fußbereich", "Pied de page", "Pie de página"],
    seo: [
      "Search engines",
      "Suchmaschinen",
      "Moteurs de recherche",
      "Buscadores",
    ],
    slug: ["Address", "Adresse", "Adresse", "Dirección"],
    status: ["Publication", "Veröffentlichung", "Publication", "Publicación"],
    starts_at: [
      "Publication time",
      "Veröffentlichungszeit",
      "Date de publication",
      "Fecha de publicación",
    ],
    author: ["Author", "Autor", "Auteur", "Autor"],
    category: ["Category", "Kategorie", "Catégorie", "Categoría"],
  },
  flow: {
    pipeline: ["Steps", "Schritte", "Étapes", "Pasos"],
    nodes: ["Step", "Schritt", "Étape", "Paso"],
    entry: ["First step", "Erster Schritt", "Première étape", "Primer paso"],
    event: ["Event", "Ereignis", "Événement", "Evento"],
    action: ["Action", "Aktion", "Action", "Acción"],
    instruction: ["Instruction", "Anweisung", "Consigne", "Instrucción"],
    locale: ["Language", "Sprache", "Langue", "Idioma"],
    config: ["Settings", "Einstellungen", "Paramètres", "Ajustes"],
    next: ["Next step", "Nächster Schritt", "Étape suivante", "Paso siguiente"],
    seconds: [
      "Waiting time in seconds",
      "Wartezeit in Sekunden",
      "Attente en secondes",
      "Espera en segundos",
    ],
  },
  rule: {},
  promotion: {
    amount: ["Value", "Wert", "Valeur", "Valor"],
    kind: [
      "Type of discount",
      "Art des Rabatts",
      "Type de remise",
      "Tipo de descuento",
    ],
    code: ["Code", "Code", "Code", "Código"],
    rule: ["Condition", "Bedingung", "Condition", "Condición"],
    maxUses: [
      "Maximum uses",
      "Höchste Nutzung",
      "Utilisations maximales",
      "Usos máximos",
    ],
    priority: ["Priority", "Priorität", "Priorité", "Prioridad"],
    exclusive: [
      "Not combinable",
      "Nicht kombinierbar",
      "Non cumulable",
      "No acumulable",
    ],
  },
  channel: {
    currency: ["Currency", "Währung", "Devise", "Moneda"],
    locales: ["Languages", "Sprachen", "Langues", "Idiomas"],
  },
  record: {},
  product: {
    price_decimal: ["Price", "Preis", "Prix", "Precio"],
    tax_rate_decimal: [
      "Tax rate",
      "Steuersatz",
      "Taux de taxe",
      "Tipo impositivo",
    ],
    list_price_decimal: [
      "List price",
      "Streichpreis",
      "Prix barré",
      "Precio de lista",
    ],
    regulation_price_decimal: [
      "Lowest price of the last 30 days",
      "Niedrigster Preis der letzten 30 Tage",
      "Prix le plus bas des 30 derniers jours",
      "Precio más bajo de los últimos 30 días",
    ],
    reference_price: [
      "Unit price",
      "Grundpreis",
      "Prix de référence",
      "Precio por unidad de medida",
    ],
    advanced_prices: [
      "Tiered prices",
      "Staffelpreise",
      "Prix échelonnés",
      "Precios escalonados",
    ],
    currencyPrices: [
      "Prices in other currencies",
      "Preise in anderen Währungen",
      "Prix dans d’autres devises",
      "Precios en otras monedas",
    ],
    translations: ["Texts", "Texte", "Textes", "Textos"],
    media: ["Images", "Bilder", "Images", "Imágenes"],
    options: ["Options", "Optionen", "Options", "Opciones"],
    properties: ["Properties", "Eigenschaften", "Propriétés", "Propiedades"],
    categoryIds: ["Categories", "Kategorien", "Catégories", "Categorías"],
    channelVisibility: [
      "Visible in",
      "Sichtbar in",
      "Visible dans",
      "Visible en",
    ],
  },
  category: {
    data: ["Category", "Kategorie", "Catégorie", "Categoría"],
    position: ["Position", "Position", "Position", "Posición"],
    parent_id: [
      "Parent category",
      "Übergeordnete Kategorie",
      "Catégorie parente",
      "Categoría superior",
    ],
  },
  settings: {
    shipping: [
      "Shipping methods",
      "Versandarten",
      "Modes de livraison",
      "Métodos de envío",
    ],
    payments: [
      "Payment methods",
      "Zahlungsarten",
      "Modes de paiement",
      "Métodos de pago",
    ],
    price: ["Price", "Preis", "Prix", "Precio"],
    freeAbove: ["Free from", "Kostenlos ab", "Gratuit dès", "Gratis desde"],
    taxes: ["Taxes", "Steuern", "Taxes", "Impuestos"],
    currencies: ["Currencies", "Währungen", "Devises", "Monedas"],
    activeBusinessModels: [
      "Active business models",
      "Aktive Geschäftsmodelle",
      "Modèles commerciaux actifs",
      "Modelos de negocio activos",
    ],
    customerGroups: [
      "Customer groups",
      "Kundengruppen",
      "Groupes de clients",
      "Grupos de clientes",
    ],
    legal: [
      "Legal rules",
      "Rechtliche Regeln",
      "Règles juridiques",
      "Reglas legales",
    ],
  },
  company: {
    data: ["Details", "Angaben", "Informations", "Datos"],
    paymentNetDays: [
      "Payment term in days",
      "Zahlungsziel in Tagen",
      "Délai de paiement en jours",
      "Plazo de pago en días",
    ],
  },
  whole: {},
};
export type MergeKey = keyof typeof mergeWords;
const index = (locale: string) =>
  locale.startsWith("de")
    ? 1
    : locale.startsWith("fr")
      ? 2
      : locale.startsWith("es")
        ? 3
        : 0;
export function useMergeText() {
  const { locale } = useLocale();
  const i = index(locale);
  return {
    m: (key: MergeKey) => mergeWords[key][i],
    kind: (kind: DocumentKind) => documentWords[kind][i],
    /** The reader's word for a member, or undefined for a technical name. */
    member: (kind: DocumentKind, name: string): string | undefined => {
      for (const words of [memberWords[kind], commonWords])
        if (Object.hasOwn(words, name)) return words[name][i];
      return undefined;
    },
  };
}
