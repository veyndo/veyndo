/** Four-language vocabulary of the five reviews before a release: roles, results, who judged and every finding a rule can report. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import type { Judge, ReviewRole, ReviewState } from "./release-reviews-model";

type Words = readonly [string, string, string, string];
const words = {
  title: [
    "Reviews before release",
    "Prüfungen vor der Veröffentlichung",
    "Contrôles avant publication",
    "Revisiones antes de publicar",
  ],
  hint: [
    "Five separate reviews look at exactly this version. A missing or failed one stops the release, and a changed version needs all of them again.",
    "Fünf getrennte Prüfungen sehen sich genau diese Version an. Eine fehlende oder nicht bestandene hält die Veröffentlichung auf, und eine geänderte Version braucht alle neu.",
    "Cinq contrôles séparés examinent exactement cette version. Un contrôle manquant ou échoué bloque la publication, et une version modifiée doit tous les repasser.",
    "Cinco revisiones separadas examinan exactamente esta versión. Si falta o falla una, no se publica, y una versión modificada las necesita todas de nuevo.",
  ],
  run: [
    "Run the reviews",
    "Prüfungen starten",
    "Lancer les contrôles",
    "Iniciar las revisiones",
  ],
  again: [
    "Repeat {role}",
    "{role} wiederholen",
    "Refaire : {role}",
    "Repetir {role}",
  ],
  show: [
    "Show the reviews",
    "Prüfungen anzeigen",
    "Afficher les contrôles",
    "Mostrar las revisiones",
  ],
  running: ["Reviewing…", "Wird geprüft…", "Contrôle en cours…", "Revisando…"],
  releasable: [
    "All five reviews allow the release.",
    "Alle fünf Prüfungen erlauben die Veröffentlichung.",
    "Les cinq contrôles autorisent la publication.",
    "Las cinco revisiones permiten publicar.",
  ],
  held: [
    "This version cannot go live yet.",
    "Diese Version kann noch nicht live gehen.",
    "Cette version ne peut pas encore être publiée.",
    "Esta versión todavía no se puede publicar.",
  ],
  author: [
    "Written by {name}",
    "Geschrieben von {name}",
    "Écrit par {name}",
    "Escrito por {name}",
  ],
  instruction: [
    "instruction version {version}",
    "Anweisung Version {version}",
    "instruction version {version}",
    "instrucción versión {version}",
  ],
  evidence: ["Evidence", "Belege", "Preuves", "Pruebas"],
  nothing: [
    "No remarks",
    "Keine Anmerkungen",
    "Aucune remarque",
    "Sin observaciones",
  ],
  objection: [
    "A model raised this objection. Repeating the fixed rules does not lift it; a changed version or a new judgement by a model does.",
    "Diesen Einwand hat ein Modell erhoben. Eine Wiederholung der festen Regeln hebt ihn nicht auf, wohl aber eine geänderte Version oder ein neues Urteil eines Modells.",
    "Un modèle a soulevé cette objection. Refaire les règles fixes ne la lève pas ; une version modifiée ou un nouveau jugement d’un modèle, si.",
    "Un modelo planteó esta objeción. Repetir las reglas fijas no la levanta; sí lo hacen una versión modificada o un nuevo juicio de un modelo.",
  ],
  runnerMissing: [
    "The page verifier has not measured this version yet. It runs as part of the installation; from source, an operator starts it with scripts/glass_qa_runner.py.",
    "Der Seitenprüfer hat diese Version noch nicht gemessen. Er läuft als Teil der Installation; aus dem Quellcode startet ihn ein Betreiber mit scripts/glass_qa_runner.py.",
    "Le vérificateur de pages n’a pas encore mesuré cette version. Il fait partie de l’installation ; depuis le code source, un exploitant le lance avec scripts/glass_qa_runner.py.",
    "El verificador de páginas aún no ha medido esta versión. Forma parte de la instalación; desde el código fuente, un operador lo inicia con scripts/glass_qa_runner.py.",
  ],
  personAuthor: ["a person", "einem Menschen", "une personne", "una persona"],
  shopAuthor: [
    "another shop",
    "einem anderen Shop",
    "une autre boutique",
    "otra tienda",
  ],
  agentAuthor: [
    "an external agent",
    "einem externen Agenten",
    "un agent externe",
    "un agente externo",
  ],
  namedAgent: [
    "the agent {name}",
    "dem Agenten {name}",
    "l’agent {name}",
    "el agente {name}",
  ],
  namedModel: [
    "the model {name}",
    "dem Modell {name}",
    "le modèle {name}",
    "el modelo {name}",
  ],
} as const satisfies Record<string, Words>;
const roles: Record<ReviewRole, Words> = {
  architecture: ["Architecture", "Architektur", "Architecture", "Arquitectura"],
  security: ["Security", "Sicherheit", "Sécurité", "Seguridad"],
  behaviour: ["Behaviour", "Verhalten", "Comportement", "Comportamiento"],
  interface: ["Interface", "Oberfläche", "Interface", "Interfaz"],
  economics: ["Money", "Geld", "Argent", "Dinero"],
};
const scopes: Record<ReviewRole, Words> = {
  architecture: [
    "Contracts, permissions and duplicates",
    "Verträge, Rechte und Dopplungen",
    "Contrats, droits et doublons",
    "Contratos, permisos y duplicados",
  ],
  security: [
    "Outgoing access, scopes, secrets and shop boundaries",
    "Zugriffe nach außen, Rechteumfang, Geheimnisse und Shopgrenzen",
    "Accès sortants, droits, secrets et limites de la boutique",
    "Accesos externos, permisos, secretos y límites de la tienda",
  ],
  behaviour: [
    "Examples and contract tests on the real build",
    "Beispiele und Vertragstests am echten Build",
    "Exemples et tests de contrat sur la version réelle",
    "Ejemplos y pruebas de contrato en la versión real",
  ],
  interface: [
    "Views in the browser, keyboard, accessibility and four languages",
    "Ansichten im Browser, Tastatur, Barrierefreiheit und vier Sprachen",
    "Vues dans le navigateur, clavier, accessibilité et quatre langues",
    "Vistas en el navegador, teclado, accesibilidad y cuatro idiomas",
  ],
  economics: [
    "Amounts, tax, currencies and limits",
    "Beträge, Steuer, Währungen und Grenzen",
    "Montants, taxes, devises et limites",
    "Importes, impuestos, monedas y límites",
  ],
};
const states: Record<ReviewState, Words> = {
  passed: ["Passed", "Bestanden", "Réussi", "Superada"],
  notApplicable: [
    "Nothing to review",
    "Nichts zu prüfen",
    "Rien à contrôler",
    "Nada que revisar",
  ],
  failed: ["Not passed", "Nicht bestanden", "Échoué", "No superada"],
  running: ["Running", "Läuft", "En cours", "En curso"],
  missing: ["Missing", "Fehlt", "Manquant", "Pendiente"],
};
const judges: Record<Judge, Words> = {
  rules: [
    "Decided by fixed rules",
    "Entschieden durch feste Regeln",
    "Décidé par des règles fixes",
    "Decidida por reglas fijas",
  ],
  browser: [
    "Measured in Chromium",
    "In Chromium gemessen",
    "Mesuré dans Chromium",
    "Medida en Chromium",
  ],
  model: [
    "Fixed rules and a model",
    "Feste Regeln und ein Modell",
    "Règles fixes et un modèle",
    "Reglas fijas y un modelo",
  ],
};
const findings: Record<string, Words> = {
  contract_invalid: [
    "The definition does not fit the contract",
    "Die Definition passt nicht zum Vertrag",
    "La définition ne respecte pas le contrat",
    "La definición no cumple el contrato",
  ],
  permission_unused: [
    "Permission nothing uses",
    "Recht, das nichts nutzt",
    "Droit que rien n’utilise",
    "Permiso que nada usa",
  ],
  duplicate_capability: [
    "Another module already does this",
    "Ein anderes Modul macht das bereits",
    "Un autre module le fait déjà",
    "Otro módulo ya lo hace",
  ],
  shared_place: [
    "Shares a place with another app",
    "Teilt sich einen Platz mit einer anderen App",
    "Partage un emplacement avec une autre app",
    "Comparte un lugar con otra app",
  ],
  secret_in_package: [
    "A secret is written in the package",
    "Ein Geheimnis steht im Paket",
    "Un secret figure dans le paquet",
    "Hay un secreto en el paquete",
  ],
  shop_in_package: [
    "The package names a shop",
    "Das Paket nennt einen Shop",
    "Le paquet nomme une boutique",
    "El paquete nombra una tienda",
  ],
  foreign_address: [
    "Address outside the shop",
    "Adresse außerhalb des Shops",
    "Adresse hors de la boutique",
    "Dirección fuera de la tienda",
  ],
  service_unapproved: [
    "The service of this version is not approved",
    "Der Dienst dieser Version ist nicht freigegeben",
    "Le service de cette version n’est pas approuvé",
    "El servicio de esta versión no está aprobado",
  ],
  component_reach: [
    "The module asks for more than the cart",
    "Das Modul verlangt mehr als den Warenkorb",
    "Le module demande plus que le panier",
    "El módulo pide más que la cesta",
  ],
  public_write: [
    "Anyone may write here",
    "Hier darf jeder schreiben",
    "Tout le monde peut écrire ici",
    "Cualquiera puede escribir aquí",
  ],
  personal_field_public: [
    "Personal data is publicly readable",
    "Persönliche Daten sind öffentlich lesbar",
    "Des données personnelles sont publiques",
    "Hay datos personales públicos",
  ],
  sensitive_scope: [
    "Far-reaching permission",
    "Weitreichendes Recht",
    "Droit étendu",
    "Permiso amplio",
  ],
  hook_without_example: [
    "Rule without an example",
    "Regel ohne Beispiel",
    "Règle sans exemple",
    "Regla sin ejemplo",
  ],
  configuration_without_example: [
    "Product configuration without an example",
    "Produktkonfiguration ohne Beispiel",
    "Configuration de produit sans exemple",
    "Configuración de producto sin ejemplo",
  ],
  examples_changed: [
    "Code and its frozen examples changed together",
    "Code und seine festen Beispiele wurden zusammen geändert",
    "Le code et ses exemples figés ont changé ensemble",
    "El código y sus ejemplos fijos cambiaron a la vez",
  ],
  installation_refused: [
    "The version cannot be installed",
    "Die Version lässt sich nicht installieren",
    "La version ne s’installe pas",
    "La versión no se puede instalar",
  ],
  record_not_sampled: [
    "No sample record could be built",
    "Kein Beispieldatensatz möglich",
    "Aucun enregistrement d’essai possible",
    "No se pudo crear un registro de prueba",
  ],
  record_lost: [
    "A saved record came back changed",
    "Ein gespeicherter Datensatz kam verändert zurück",
    "Un enregistrement est revenu modifié",
    "Un registro guardado volvió cambiado",
  ],
  record_refused: [
    "A valid record was refused",
    "Ein gültiger Datensatz wurde abgelehnt",
    "Un enregistrement valide a été refusé",
    "Se rechazó un registro válido",
  ],
  example_failed: [
    "An example gives another decision",
    "Ein Beispiel ergibt eine andere Entscheidung",
    "Un exemple donne une autre décision",
    "Un ejemplo da otra decisión",
  ],
  examples_unrunnable: [
    "The examples cannot run",
    "Die Beispiele laufen nicht",
    "Les exemples ne s’exécutent pas",
    "Los ejemplos no se ejecutan",
  ],
  component_unproven: [
    "The module does not come from its program",
    "Das Modul stammt nicht aus seinem Programm",
    "Le module ne vient pas de son programme",
    "El módulo no procede de su programa",
  ],
  component_without_program: [
    "The module has no readable program",
    "Das Modul hat kein lesbares Programm",
    "Le module n’a pas de programme lisible",
    "El módulo no tiene un programa legible",
  ],
  service_not_observed: [
    "The service was not called here",
    "Der Dienst wurde hier nicht aufgerufen",
    "Le service n’a pas été appelé ici",
    "Aquí no se llamó al servicio",
  ],
  decision_missing: [
    "The rule gives no decision for a real cart",
    "Die Regel entscheidet einen echten Warenkorb nicht",
    "La règle ne décide pas pour un panier réel",
    "La regla no decide una cesta real",
  ],
  decision_refused: [
    "Checkout would refuse this decision",
    "Der Checkout würde diese Entscheidung ablehnen",
    "Le paiement refuserait cette décision",
    "El pago rechazaría esta decisión",
  ],
  payment_through_ledger: [
    "Payments run through the payment ledger",
    "Zahlungen laufen über das Zahlungsbuch",
    "Les paiements passent par le journal des paiements",
    "Los pagos pasan por el registro de pagos",
  ],
  interface_of_service: [
    "The service draws its own interface",
    "Der Dienst zeichnet seine eigene Oberfläche",
    "Le service affiche sa propre interface",
    "El servicio dibuja su propia interfaz",
  ],
  view_language: [
    "The page did not open in the language",
    "Die Seite öffnete nicht in der Sprache",
    "La page ne s’est pas ouverte dans la langue",
    "La página no se abrió en el idioma",
  ],
  view_empty: [
    "The view shows nothing",
    "Die Ansicht zeigt nichts",
    "La vue n’affiche rien",
    "La vista no muestra nada",
  ],
  view_error: [
    "The view reports an error",
    "Die Ansicht meldet einen Fehler",
    "La vue signale une erreur",
    "La vista muestra un error",
  ],
  view_cut_off: [
    "Content does not fit",
    "Inhalt passt nicht",
    "Le contenu dépasse",
    "El contenido no cabe",
  ],
  view_overlap: [
    "Parts overlap",
    "Teile überdecken sich",
    "Des éléments se chevauchent",
    "Hay partes superpuestas",
  ],
  view_keyboard: [
    "Not usable by keyboard",
    "Nicht mit der Tastatur bedienbar",
    "Inutilisable au clavier",
    "No se puede usar con el teclado",
  ],
  view_accessibility: [
    "Accessibility problem",
    "Problem bei der Barrierefreiheit",
    "Problème d’accessibilité",
    "Problema de accesibilidad",
  ],
  view_untranslated: [
    "Text without a translation",
    "Text ohne Übersetzung",
    "Texte sans traduction",
    "Texto sin traducción",
  ],
  model_finding: [
    "Remark of the model",
    "Anmerkung des Modells",
    "Remarque du modèle",
    "Observación del modelo",
  ],
  model_refused: [
    "The model advises against the release",
    "Das Modell rät von der Veröffentlichung ab",
    "Le modèle déconseille la publication",
    "El modelo desaconseja publicar",
  ],
  app_needed: [
    "Needs an app",
    "Braucht eine App",
    "Nécessite une app",
    "Necesita una app",
  ],
  step_irreversible: [
    "This step cannot be undone",
    "Dieser Schritt lässt sich nicht zurücknehmen",
    "Cette étape est irréversible",
    "Este paso no se puede deshacer",
  ],
  flow_without_effect: [
    "No path of the flow does anything",
    "Kein Weg des Ablaufs bewirkt etwas",
    "Aucun chemin de l’automatisation n’a d’effet",
    "Ningún camino del flujo tiene efecto",
  ],
  money_unconditional: [
    "Moves money without a condition",
    "Bewegt Geld ohne Bedingung",
    "Déplace de l’argent sans condition",
    "Mueve dinero sin condición",
  ],
  model_without_promise: [
    "The model promises nothing to a customer",
    "Das Modell verspricht Kunden nichts",
    "Le modèle ne promet rien aux clients",
    "El modelo no promete nada a los clientes",
  ],
  task_unbound: [
    "Nothing in this shop fulfils this task yet",
    "Für diese Aufgabe gibt es in diesem Shop noch nichts",
    "Rien ne remplit encore cette tâche dans cette boutique",
    "Nada cumple todavía esta tarea en esta tienda",
  ],
  price_unpublishable: [
    "The price rules cannot be published",
    "Die Preisregeln lassen sich nicht veröffentlichen",
    "Les règles de prix ne peuvent pas être publiées",
    "Las reglas de precio no se pueden publicar",
  ],
};
const column = { "en-GB": 0, "de-DE": 1, "fr-FR": 2, "es-ES": 3 } as const;

/** A recorded name states its kind before the first colon. */
const split = (name: string) => {
  const at = name.indexOf(":");
  return at < 0 ? ["", name] : [name.slice(0, at), name.slice(at + 1)];
};
/** A model with the provider that runs it, recorded as provider/model. */
const modelName = (name: string) => {
  const at = name.indexOf("/");
  return at < 0 ? name : `${name.slice(at + 1)} (${name.slice(0, at)})`;
};

export function useReleaseReviewsText() {
  const { locale } = useLocale();
  const i = column[locale];
  const t = (key: keyof typeof words, values: Record<string, string> = {}) =>
    Object.entries(values).reduce<string>(
      (text, [name, value]) => text.replace(`{${name}}`, value),
      words[key][i],
    );
  return {
    t,
    /** Who wrote a version, from the name the server records for the author. */
    author: (author: string) => {
      const [kind, name] = split(author);
      if (author === "person") return t("personAuthor");
      if (author === "shared") return t("shopAuthor");
      if (author === "agent:external-agent") return t("agentAuthor");
      if (kind === "agent") return t("namedAgent", { name });
      return kind === "model"
        ? t("namedModel", { name: modelName(name) })
        : author;
    },
    /** What decided: the kind of judge, the model that read along and the version of its instruction. */
    decided: (judge: Judge, reviewer: string, instruction: string) => {
      const [kind, name] = split(reviewer);
      const version = instruction.match(/@(\w+)$/)?.[1];
      return [
        judges[judge][i],
        kind === "model" && modelName(name),
        version && t("instruction", { version }),
      ]
        .filter(Boolean)
        .join(" · ");
    },
    role: (role: ReviewRole) => roles[role][i],
    scope: (role: ReviewRole) => scopes[role][i],
    state: (state: ReviewState) => states[state][i],
    /** A rule of a newer server is shown by its name rather than hidden. */
    finding: (rule: string) => findings[rule]?.[i] ?? rule,
  };
}
/** Every rule with a sentence; a test compares it with the rules of the server. */
export const knownFindings = Object.keys(findings);
