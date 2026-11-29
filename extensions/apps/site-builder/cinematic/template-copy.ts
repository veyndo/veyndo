/** Bundled starter copy of the cinematic templates and element defaults (en, de, es, fr). Merchants replace it; quotes are only ever marked placeholders, never invented testimonials. */
export const copyLanguages = ["en", "de", "es", "fr"] as const;
export type CopyLanguage = (typeof copyLanguages)[number];
const copy = {
  launchHeadline: [
    "Meet the new {product}",
    "Neu: {product}",
    "Nuevo: {product}",
    "Nouveau : {product}",
  ],
  launchSubline: [
    "Designed for every day. Available now.",
    "Für jeden Tag gemacht. Jetzt erhältlich.",
    "Diseñado para cada día. Ya disponible.",
    "Conçu pour tous les jours. Disponible maintenant.",
  ],
  shopNow: ["Shop now", "Jetzt entdecken", "Comprar ahora", "Acheter"],
  discover: [
    "Discover more",
    "Mehr entdecken",
    "Descubrir más",
    "En savoir plus",
  ],
  storyStep1: ["The idea", "Die Idee", "La idea", "L’idée"],
  storyStep1Body: [
    "Every piece starts with a simple question: what would we love to use ourselves?",
    "Jedes Stück beginnt mit einer einfachen Frage: Was würden wir selbst gern benutzen?",
    "Cada pieza empieza con una pregunta sencilla: ¿qué nos encantaría usar?",
    "Chaque pièce commence par une question simple : qu’aimerions-nous utiliser nous-mêmes ?",
  ],
  storyStep2: [
    "The making",
    "Die Herstellung",
    "La fabricación",
    "La fabrication",
  ],
  storyStep2Body: [
    "Chosen materials, careful work and many small decisions.",
    "Ausgewählte Materialien, sorgfältige Arbeit und viele kleine Entscheidungen.",
    "Materiales elegidos, trabajo cuidadoso y muchas pequeñas decisiones.",
    "Des matériaux choisis, un travail soigné et beaucoup de petites décisions.",
  ],
  storyStep3: ["Yours", "Für dich", "Para ti", "Pour vous"],
  storyStep3Body: [
    "Made to be used, worn and loved for years.",
    "Gemacht, um jahrelang benutzt, getragen und geliebt zu werden.",
    "Hecho para usarse y quererse durante años.",
    "Fait pour être utilisé et aimé pendant des années.",
  ],
  revealLaunch: [
    "Less noise. More of what matters.",
    "Weniger Lärm. Mehr von dem, was zählt.",
    "Menos ruido. Más de lo que importa.",
    "Moins de bruit. Plus de l’essentiel.",
  ],
  lookbookTitle: ["The look", "Der Look", "El look", "Le look"],
  lookbookHeadline: ["Lookbook", "Lookbook", "Lookbook", "Lookbook"],
  seasonHeadline: [
    "The season starts here",
    "Die Saison beginnt hier",
    "La temporada empieza aquí",
    "La saison commence ici",
  ],
  seasonSubline: [
    "New favourites for the weeks ahead",
    "Neue Lieblinge für die kommenden Wochen",
    "Nuevos favoritos para las próximas semanas",
    "De nouveaux favoris pour les semaines à venir",
  ],
  offerEnds: [
    "The seasonal offer ends in",
    "Das Saisonangebot endet in",
    "La oferta de temporada termina en",
    "L’offre de saison se termine dans",
  ],
  marquee1: ["New arrivals", "Neuheiten", "Novedades", "Nouveautés"],
  marquee2: [
    "Free returns",
    "Kostenlose Rücksendung",
    "Devoluciones gratis",
    "Retours gratuits",
  ],
  marquee3: [
    "Limited quantities",
    "Begrenzte Stückzahl",
    "Cantidades limitadas",
    "Quantités limitées",
  ],
  brandHeadline: [
    "Our story",
    "Unsere Geschichte",
    "Nuestra historia",
    "Notre histoire",
  ],
  brandReveal: [
    "We make fewer things, and we make them better.",
    "Wir machen weniger Dinge, und wir machen sie besser.",
    "Hacemos menos cosas, y las hacemos mejor.",
    "Nous faisons moins de choses, et nous les faisons mieux.",
  ],
  brandBody: [
    "Tell shoppers who you are, where you work and what you care about.",
    "Erzähle, wer ihr seid, wo ihr arbeitet und was euch wichtig ist.",
    "Cuenta quiénes sois, dónde trabajáis y qué os importa.",
    "Dites qui vous êtes, où vous travaillez et ce qui compte pour vous.",
  ],
  quotePlaceholder: [
    "[Customer quote: replace with a real quote]",
    "[Kundenstimme: durch ein echtes Zitat ersetzen]",
    "[Cita de cliente: sustitúyela por una cita real]",
    "[Citation client : remplacez-la par une vraie citation]",
  ],
  quoteAuthor: ["[Name]", "[Name]", "[Nombre]", "[Nom]"],
  dropHeadline: ["The drop", "Der Drop", "El lanzamiento", "Le drop"],
  dropSubline: [
    "A small collection, released once.",
    "Eine kleine Kollektion, einmalig veröffentlicht.",
    "Una pequeña colección, lanzada una vez.",
    "Une petite collection, sortie une seule fois.",
  ],
  dropCountdown: [
    "Available in",
    "Verfügbar in",
    "Disponible en",
    "Disponible dans",
  ],
  giftHeadline: [
    "Gifts they will keep",
    "Geschenke, die bleiben",
    "Regalos que se quedan",
    "Des cadeaux qui restent",
  ],
  giftReveal: [
    "For the ones who have everything — almost.",
    "Für alle, die schon alles haben – fast.",
    "Para quien ya lo tiene todo — casi.",
    "Pour ceux qui ont déjà tout — presque.",
  ],
  giftFor: ["Our pick", "Unsere Wahl", "Nuestra elección", "Notre choix"],
  titleLaunch: ["Product launch", "Produktlaunch", "Lanzamiento", "Lancement"],
  titleLookbook: ["Lookbook", "Lookbook", "Lookbook", "Lookbook"],
  titleSeason: [
    "Seasonal campaign",
    "Saisonkampagne",
    "Campaña de temporada",
    "Campagne de saison",
  ],
  titleBrand: [
    "Our story",
    "Unsere Geschichte",
    "Nuestra historia",
    "Notre histoire",
  ],
  titleDrop: ["The drop", "Der Drop", "El lanzamiento", "Le drop"],
  titleGifts: [
    "Gift guide",
    "Geschenkeführer",
    "Guía de regalos",
    "Guide cadeaux",
  ],
  stageKicker: ["New", "Neu", "Nuevo", "Nouveau"],
} as const;
export type CopyKey = keyof typeof copy;
/** The copy of one key in every enabled content language that has bundled copy; the main language always gets text (English when nothing is bundled for it). */
export function bundled(
  key: CopyKey,
  locales: string[],
  mainLocale: string,
  values: Record<string, string> = {},
): Record<string, string> {
  const fill = (s: string) => s.replace(/\{(\w+)\}/g, (m, n) => values[n] ?? m);
  const out: Record<string, string> = {};
  for (const locale of locales) {
    const at = copyLanguages.indexOf(locale.slice(0, 2) as CopyLanguage);
    if (at >= 0) out[locale] = fill(copy[key][at]);
  }
  if (!out[mainLocale]) out[mainLocale] = fill(copy[key][0]);
  return out;
}
/** Placeholder text must never reach a live page unnoticed: the quality panel finds it. */
export const isPlaceholder = (text: string) => /^\[.*\]$/.test(text.trim());
