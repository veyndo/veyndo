/** The colour behind the name of a variant: colours, woods, metals and stones in English, German, French and Spanish, and hexadecimal values. A name nobody knows has no colour, so no dot stands for it. */
const NAMES: Record<string, string> = {
  "#ffffff": "white weiss blanco blanca blanc blanche",
  "#f5efdf": "ivory elfenbein marfil ivoire offwhite naturweiss",
  "#f0e4c8": "cream creme crema ecru sahne vanilla vanille vainilla",
  "#dcc9a8": "beige beis sand arena sable nude",
  "#d9c7ab": "natural natur naturel naturelle linen leinen lino lin",
  "#cfae7d": "oak eiche roble chene bamboo bambus bambu bambou",
  "#e2c391":
    "pine kiefer pino pin birch birke abedul bouleau maple ahorn arce erable",
  "#d6b58c": "beech buche haya hetre esche fresno frene",
  "#b98a55": "camel kamel camello chameau",
  "#a9713f": "teak teca caramel karamell caramelo cork kork corcho liege",
  "#9a5a2c": "cognac konjak conac tan rust rost oxido rouille",
  "#7a5236": "brown braun marron brun brune taupe",
  "#5d4230": "walnut nussbaum nogal noyer",
  "#4b3025": "chocolate schokolade chocolat mocha mokka moca espresso wenge",
  "#6b2f23": "mahogany mahagoni caoba acajou",
  "#b8623f": "terracotta terrakotta terracota",
  "#b87333": "copper kupfer cobre cuivre",
  "#8c6a3c": "bronze bronce",
  "#c9a227":
    "gold golden oro dorado dorada dore doree brass messing laton laiton",
  "#c99a2b": "mustard senf mostaza moutarde ochre ocker ocre curry",
  "#f0c93a": "yellow gelb amarillo amarilla jaune lemon zitrone limon citron",
  "#f2ae7a":
    "apricot aprikose albaricoque abricot peach pfirsich melocoton peche",
  "#e98a2b": "orange naranja",
  "#f0785a": "coral koralle corail salmon lachs saumon",
  "#c0322b":
    "red rot rojo roja rouge cherry kirsche kirschrot cereza cerise crimson",
  "#6d1f2f":
    "burgundy bordeaux burdeos bourgogne weinrot granate maroon wine wein",
  "#e7a1b5": "pink rosa rose blush",
  "#c5307f": "magenta fuchsia fucsia",
  "#7a4f9a": "purple lila violet violette violett violeta morado morada",
  "#b6a6d8": "lavender lavendel lavanda lavande lilac flieder",
  "#5a2e4c": "aubergine berenjena plum pflaume ciruela prune",
  "#3d4a9a": "indigo",
  "#2f6fbf": "blue blau azul bleu bleue cobalt kobalt cobalto",
  "#1f2f4f": "navy marine marineblau marino dunkelblau",
  "#1f5f82": "ocean ozean oceano petrol petroleo petrole",
  "#5b7898": "denim jeans vaquero",
  "#87bfe6": "sky himmelblau celeste ciel",
  "#3bb8b0": "turquoise turkis turquesa aqua cyan teal",
  "#a8dcc3": "mint minze menta menthe",
  "#8f9f86": "sage salbei salvia sauge",
  "#3f8a4f": "green grun verde vert verte",
  "#1f7a57": "emerald smaragd esmeralda emeraude",
  "#2f4f3a": "forest tannengrun waldgrun bottle flaschengrun",
  "#7a7a3a": "olive oliv oliva moss moos musgo mousse",
  "#a79a6d": "khaki kaki caqui",
  "#8a9199":
    "steel stahl acero acier chrome chrom cromo titanium titan titanio titane",
  "#c4c7ca": "silver silber silbern plata plateado argent argente",
  "#8d9298": "grey gray grau gris grise slate schiefer pizarra ardoise",
  "#b5ab9c": "stone stein piedra pierre concrete beton hormigon",
  "#3a3f45":
    "anthracite anthrazit antracita graphite graphit grafito charcoal carbon",
  "#2f2a26": "dark dunkel oscuro oscura fonce foncee",
  "#1b1b1b": "black schwarz negro negra noir noire ebony ebenholz ebano ebene",
};
const COLOURS = new Map(
  Object.entries(NAMES).flatMap(([colour, names]) =>
    names.split(" ").map((name) => [name, colour] as const),
  ),
);
const DARK = /^(dark|deep|dunkel|tief|oscur[oa]|fonce|foncee)$/;
const LIGHT = /^(light|pale|pastel|hell|clar[oa]|claire?|pastell)$/;
const HEX = /^#(?:[0-9a-f]{3}|[0-9a-f]{6})$/i;

/** The last parts of German compounds that name a colour or a material. Other words only end in the same letters, such as "Manhattan" in "tan". */
const LAST =
  /(?:blau|grun|rot|gelb|braun|grau|weiss|schwarz|rosa|lila|violett|turkis|silber|gold|orange|beige|eiche|buche|stahl)$/;

/** A German compound is what its last part says: "Ozeanblau" is a blue. */
function compound(word: string) {
  const at = word.search(LAST);
  return at > 0
    ? { colour: COLOURS.get(word.slice(at)), before: word.slice(0, at) }
    : undefined;
}
function colourOf(name: string): string | undefined {
  if (HEX.test(name.trim())) return name.trim();
  const words = name
    .toLowerCase()
    .replaceAll("ß", "ss")
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .split(/[^a-z]+/)
    .filter(Boolean);
  const whole = COLOURS.get(words.join(""));
  if (whole) return whole;
  const isShade = (word: string) => DARK.test(word) || LIGHT.test(word);
  const others = words.filter((word) => !isShade(word));
  // A word that is a colour says more than one that only ends in one.
  const known = others.find((word) => COLOURS.has(word));
  const part = known ? undefined : others.map(compound).find(Boolean);
  const found = known ? COLOURS.get(known) : part?.colour;
  const shade = [part?.before ?? "", ...words].find(isShade);
  return found && shade
    ? `color-mix(in srgb, ${found} 62%, ${DARK.test(shade) ? "black" : "white"})`
    : found;
}
/** The colour of the first of these names that has one: the stored value of an option, then its label. */
export function swatchColour(...names: (string | undefined)[]) {
  for (const name of names) {
    const colour = name && colourOf(name);
    if (colour) return colour;
  }
}
