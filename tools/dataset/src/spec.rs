//! Dataset sizes (M, L, XL) and the fixed vocabularies every generated name, translation and search term is drawn from.

/// One named dataset size. Products are parent products; variants are separate child rows.
#[derive(Clone, Copy, Debug)]
pub struct Size {
    pub name: &'static str,
    pub products: u64,
    pub variants: u64,
    pub categories: u64,
    pub languages: usize,
    pub customers: u64,
    pub orders: u64,
    /// Companies created through the native B2B onboarding API (validated organisation writes).
    pub b2b_companies: u64,
}

/// Category counts exclude the shop's root category: M stays at 2 000 nodes in all, the storefront navigation limit.
pub const SIZES: [Size; 4] = [
    // S is a smoke size for tests of the generator itself; R1 uses M, L and XL.
    Size {
        name: "S",
        products: 500,
        variants: 2_000,
        categories: 60,
        languages: 4,
        customers: 1_000,
        orders: 5_000,
        b2b_companies: 10,
    },
    Size {
        name: "M",
        products: 50_000,
        variants: 200_000,
        categories: 1_999,
        languages: 4,
        customers: 100_000,
        orders: 500_000,
        b2b_companies: 200,
    },
    Size {
        name: "L",
        products: 250_000,
        variants: 1_000_000,
        categories: 10_000,
        languages: 5,
        customers: 500_000,
        orders: 2_000_000,
        b2b_companies: 500,
    },
    Size {
        name: "XL",
        products: 1_000_000,
        variants: 5_000_000,
        categories: 50_000,
        languages: 5,
        customers: 2_000_000,
        orders: 10_000_000,
        b2b_companies: 1_000,
    },
];

pub fn size(name: &str) -> Option<Size> {
    SIZES
        .iter()
        .copied()
        .find(|s| s.name.eq_ignore_ascii_case(name))
}

/// Content locales in order; the first is the shop's main locale. Short keys are the category translation keys.
pub const LOCALES: [(&str, &str); 5] = [
    ("en-GB", "en"),
    ("de-DE", "de"),
    ("fr-FR", "fr"),
    ("es-ES", "es"),
    ("it-IT", "it"),
];

/// A word in every content locale (same order as `LOCALES`).
pub type Word = [&'static str; 5];

pub const DEPARTMENTS: [Word; 12] = [
    ["Furniture", "Möbel", "Meubles", "Muebles", "Mobili"],
    [
        "Lighting",
        "Beleuchtung",
        "Éclairage",
        "Iluminación",
        "Illuminazione",
    ],
    ["Kitchen", "Küche", "Cuisine", "Cocina", "Cucina"],
    ["Textiles", "Textilien", "Textiles", "Textiles", "Tessili"],
    ["Outdoor", "Garten", "Extérieur", "Exterior", "Esterno"],
    ["Office", "Büro", "Bureau", "Oficina", "Ufficio"],
    ["Fashion", "Mode", "Mode", "Moda", "Moda"],
    ["Footwear", "Schuhe", "Chaussures", "Calzado", "Calzature"],
    ["Sports", "Sport", "Sport", "Deportes", "Sport"],
    ["Tools", "Werkzeug", "Outils", "Herramientas", "Attrezzi"],
    ["Bath", "Bad", "Salle de bain", "Baño", "Bagno"],
    ["Kids", "Kinder", "Enfants", "Niños", "Bambini"],
];

pub const NOUNS: [Word; 36] = [
    ["chair", "Stuhl", "chaise", "silla", "sedia"],
    ["table", "Tisch", "table", "mesa", "tavolo"],
    ["lamp", "Lampe", "lampe", "lámpara", "lampada"],
    ["shelf", "Regal", "étagère", "estante", "scaffale"],
    ["mug", "Becher", "tasse", "taza", "tazza"],
    ["pan", "Pfanne", "poêle", "sartén", "padella"],
    ["blanket", "Decke", "couverture", "manta", "coperta"],
    ["cushion", "Kissen", "coussin", "cojín", "cuscino"],
    ["planter", "Pflanzgefäß", "jardinière", "maceta", "fioriera"],
    ["bench", "Bank", "banc", "banco", "panca"],
    ["desk", "Schreibtisch", "bureau", "escritorio", "scrivania"],
    ["notebook", "Notizbuch", "carnet", "cuaderno", "taccuino"],
    ["jacket", "Jacke", "veste", "chaqueta", "giacca"],
    ["shirt", "Hemd", "chemise", "camisa", "camicia"],
    ["dress", "Kleid", "robe", "vestido", "abito"],
    ["sweater", "Pullover", "pull", "jersey", "maglione"],
    ["sneaker", "Sneaker", "basket", "zapatilla", "sneaker"],
    ["boot", "Stiefel", "botte", "bota", "stivale"],
    ["backpack", "Rucksack", "sac à dos", "mochila", "zaino"],
    ["bottle", "Flasche", "bouteille", "botella", "borraccia"],
    ["drill", "Bohrer", "perceuse", "taladro", "trapano"],
    ["hammer", "Hammer", "marteau", "martillo", "martello"],
    ["towel", "Handtuch", "serviette", "toalla", "asciugamano"],
    ["mirror", "Spiegel", "miroir", "espejo", "specchio"],
    ["toy", "Spielzeug", "jouet", "juguete", "giocattolo"],
    ["puzzle", "Puzzle", "puzzle", "rompecabezas", "puzzle"],
    ["rug", "Teppich", "tapis", "alfombra", "tappeto"],
    ["vase", "Vase", "vase", "jarrón", "vaso"],
    ["clock", "Uhr", "horloge", "reloj", "orologio"],
    ["basket", "Korb", "panier", "cesta", "cesto"],
    [
        "kettle",
        "Wasserkocher",
        "bouilloire",
        "hervidor",
        "bollitore",
    ],
    ["knife", "Messer", "couteau", "cuchillo", "coltello"],
    ["scarf", "Schal", "écharpe", "bufanda", "sciarpa"],
    ["glove", "Handschuh", "gant", "guante", "guanto"],
    ["tent", "Zelt", "tente", "tienda", "tenda"],
    ["helmet", "Helm", "casque", "casco", "casco"],
];

pub const ADJECTIVES: [Word; 20] = [
    ["classic", "klassisch", "classique", "clásico", "classico"],
    ["compact", "kompakt", "compact", "compacto", "compatto"],
    ["everyday", "Alltags", "quotidien", "diario", "quotidiano"],
    ["premium", "Premium", "premium", "premium", "premium"],
    ["lightweight", "leicht", "léger", "ligero", "leggero"],
    ["robust", "robust", "robuste", "robusto", "robusto"],
    ["modern", "modern", "moderne", "moderno", "moderno"],
    ["vintage", "Vintage", "vintage", "vintage", "vintage"],
    ["soft", "weich", "doux", "suave", "morbido"],
    ["foldable", "faltbar", "pliable", "plegable", "pieghevole"],
    ["minimal", "minimal", "minimal", "minimalista", "minimale"],
    ["rustic", "rustikal", "rustique", "rústico", "rustico"],
    ["nordic", "nordisch", "nordique", "nórdico", "nordico"],
    [
        "waterproof",
        "wasserdicht",
        "imperméable",
        "impermeable",
        "impermeabile",
    ],
    [
        "handmade",
        "handgefertigt",
        "fait main",
        "hecho a mano",
        "fatto a mano",
    ],
    [
        "stackable",
        "stapelbar",
        "empilable",
        "apilable",
        "impilabile",
    ],
    ["slim", "schmal", "fin", "delgado", "sottile"],
    ["oversized", "übergroß", "oversize", "oversize", "oversize"],
    [
        "ergonomic",
        "ergonomisch",
        "ergonomique",
        "ergonómico",
        "ergonomico",
    ],
    ["eco", "Öko", "éco", "eco", "eco"],
];

/// Materials with skewed frequency: the first is the "common" search term.
pub const MATERIALS: [Word; 14] = [
    ["cotton", "Baumwolle", "coton", "algodón", "cotone"],
    ["oak", "Eiche", "chêne", "roble", "rovere"],
    ["steel", "Stahl", "acier", "acero", "acciaio"],
    ["wool", "Wolle", "laine", "lana", "lana"],
    ["linen", "Leinen", "lin", "lino", "lino"],
    ["leather", "Leder", "cuir", "cuero", "pelle"],
    ["ceramic", "Keramik", "céramique", "cerámica", "ceramica"],
    ["bamboo", "Bambus", "bambou", "bambú", "bambù"],
    ["walnut", "Nussbaum", "noyer", "nogal", "noce"],
    ["glass", "Glas", "verre", "vidrio", "vetro"],
    [
        "aluminium",
        "Aluminium",
        "aluminium",
        "aluminio",
        "alluminio",
    ],
    [
        "recycled polyester",
        "recyceltes Polyester",
        "polyester recyclé",
        "poliéster reciclado",
        "poliestere riciclato",
    ],
    ["cork", "Kork", "liège", "corcho", "sughero"],
    ["rattan", "Rattan", "rotin", "ratán", "rattan"],
];
pub const MATERIAL_WEIGHTS: [u32; 14] = [30, 14, 12, 9, 7, 6, 5, 4, 3, 3, 2, 2, 1, 1];

pub const COLORS: [&str; 12] = [
    "black",
    "white",
    "sand",
    "navy",
    "sage",
    "terracotta",
    "grey",
    "olive",
    "rust",
    "ivory",
    "charcoal",
    "ochre",
];
pub const SIZES_APPAREL: [&str; 8] = ["XS", "S", "M", "L", "XL", "XXL", "3XL", "4XL"];

/// Variants per parent product (skewed): index is the variant count bucket, value its weight.
pub const VARIANT_COUNTS: [(u64, u32); 9] = [
    (0, 26),
    (2, 15),
    (3, 14),
    (4, 14),
    (6, 12),
    (8, 8),
    (12, 6),
    (24, 4),
    (48, 1),
];

pub const SYLLABLES: [&str; 24] = [
    "no", "va", "ri", "ka", "lo", "ten", "mar", "sel", "dun", "vik", "ae", "ora", "bel", "fin",
    "tor", "lys", "ha", "ven", "ul", "sko", "ma", "ri", "ga", "den",
];

pub const FIRST_NAMES: [&str; 24] = [
    "Anna", "Ben", "Clara", "David", "Elena", "Felix", "Greta", "Hugo", "Ines", "Jonas", "Klara",
    "Luca", "Marie", "Noah", "Olivia", "Paul", "Rosa", "Sofia", "Tom", "Ute", "Valentin", "Wiebke",
    "Yara", "Zoe",
];
pub const LAST_NAMES: [&str; 24] = [
    "Müller",
    "Schmidt",
    "Garcia",
    "Rossi",
    "Martin",
    "Bernard",
    "Fischer",
    "Weber",
    "López",
    "Bianchi",
    "Dubois",
    "Wagner",
    "Becker",
    "Moreau",
    "Romano",
    "Hoffmann",
    "Fernández",
    "Ricci",
    "Lefèvre",
    "Schulz",
    "Koch",
    "Marino",
    "Petit",
    "Richter",
];
pub const CITIES: [(&str, &str, &str); 12] = [
    ("Berlin", "10115", "DE"),
    ("Hamburg", "20095", "DE"),
    ("München", "80331", "DE"),
    ("Köln", "50667", "DE"),
    ("Wien", "1010", "AT"),
    ("Graz", "8010", "AT"),
    ("Paris", "75001", "FR"),
    ("Lyon", "69001", "FR"),
    ("Madrid", "28001", "ES"),
    ("Barcelona", "08001", "ES"),
    ("Leipzig", "04109", "DE"),
    ("Bremen", "28195", "DE"),
];
pub const STREETS: [&str; 10] = [
    "Hauptstraße",
    "Bahnhofstraße",
    "Rue de la Paix",
    "Calle Mayor",
    "Lindenweg",
    "Gartenstraße",
    "Rue Victor Hugo",
    "Gran Vía",
    "Schillerstraße",
    "Am Markt",
];
