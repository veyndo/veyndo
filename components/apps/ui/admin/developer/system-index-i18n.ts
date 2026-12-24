/** Four-language vocabulary of the system index: modules, owners, operations, service states, overlaps and contract gaps. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import type {
  Availability,
  ModuleKind,
  OverlapReason,
  ServiceState,
} from "./system-index-model";

type Words = readonly [string, string, string, string];
const words = {
  tab: ["System", "System", "Système", "Sistema"],
  title: [
    "System index",
    "Systemindex",
    "Index du système",
    "Índice del sistema",
  ],
  intro: [
    "Who owns what in this shop: every compiled module, every installed app and every app you could install, with its operations, data and services. The list describes the system and grants no rights.",
    "Wer in diesem Shop was besitzt: jedes kompilierte Modul, jede installierte und jede installierbare App mit ihren Operationen, Daten und Diensten. Die Liste beschreibt das System und erteilt keine Rechte.",
    "Qui possède quoi dans cette boutique : chaque module compilé, chaque app installée et chaque app installable avec ses opérations, ses données et ses services. La liste décrit le système et n’accorde aucun droit.",
    "Quién es responsable de qué en esta tienda: cada módulo compilado, cada app instalada y cada app instalable con sus operaciones, datos y servicios. La lista describe el sistema y no concede permisos.",
  ],
  loading: ["Loading…", "Lädt…", "Chargement…", "Cargando…"],
  retry: ["Try again", "Erneut versuchen", "Réessayer", "Reintentar"],
  digest: [
    "Fingerprint {digest}",
    "Fingerabdruck {digest}",
    "Empreinte {digest}",
    "Huella {digest}",
  ],
  search: [
    "Search module or operation",
    "Modul oder Operation suchen",
    "Rechercher un module ou une opération",
    "Buscar módulo u operación",
  ],
  kind: ["Type", "Art", "Type", "Tipo"],
  allKinds: ["All types", "Alle Arten", "Tous les types", "Todos los tipos"],
  modules: [
    "Modules ({count})",
    "Module ({count})",
    "Modules ({count})",
    "Módulos ({count})",
  ],
  noModules: [
    "No module matches this search.",
    "Kein Modul passt zu dieser Suche.",
    "Aucun module ne correspond à cette recherche.",
    "Ningún módulo coincide con esta búsqueda.",
  ],
  operationCount: [
    "Operations: {count}",
    "Operationen: {count}",
    "Opérations : {count}",
    "Operaciones: {count}",
  ],
  noOperations: [
    "This module offers no callable operation.",
    "Dieses Modul bietet keine aufrufbare Operation an.",
    "Ce module ne propose aucune opération appelable.",
    "Este módulo no ofrece ninguna operación invocable.",
  ],
  rights: [
    "Rights: {rights}",
    "Rechte: {rights}",
    "Droits : {rights}",
    "Permisos: {rights}",
  ],
  approvalNeeded: [
    "Needs approval",
    "Mit Freigabe",
    "Validation requise",
    "Requiere aprobación",
  ],
  callable: [
    "Available to you",
    "Für dich verfügbar",
    "Disponible pour vous",
    "Disponible para ti",
  ],
  notCallable: [
    "Not available to you",
    "Für dich nicht verfügbar",
    "Non disponible pour vous",
    "No disponible para ti",
  ],
  dependsOn: ["Uses", "Nutzt", "Utilise", "Usa"],
  ports: ["Interfaces", "Schnittstellen", "Interfaces", "Interfaces"],
  tables: ["Data", "Daten", "Données", "Datos"],
  events: ["Events", "Ereignisse", "Événements", "Eventos"],
  routes: ["Addresses", "Adressen", "Adresses", "Direcciones"],
  need: [
    "What should the shop be able to do?",
    "Was soll der Shop können?",
    "Que doit pouvoir faire la boutique ?",
    "¿Qué debe poder hacer la tienda?",
  ],
  shared: [
    "Offered by other shops ({count})",
    "Von anderen Shops angeboten ({count})",
    "Proposé par d’autres boutiques ({count})",
    "Ofrecido por otras tiendas ({count})",
  ],
  sharedHint: [
    "Built and reviewed by other shops of this installation. You can take over a private copy.",
    "Von anderen Shops dieser Installation gebaut und geprüft. Du kannst eine private Kopie übernehmen.",
    "Créé et contrôlé par d’autres boutiques de cette installation. Vous pouvez en reprendre une copie privée.",
    "Creado y revisado por otras tiendas de esta instalación. Puedes adoptar una copia privada.",
  ],
  needShared: [
    "Nothing in this shop meets the need, but another shop offers it below.",
    "Nichts in diesem Shop erfüllt den Bedarf, aber ein anderer Shop bietet es unten an.",
    "Rien dans cette boutique ne répond au besoin, mais une autre boutique le propose ci-dessous.",
    "Nada en esta tienda cubre la necesidad, pero otra tienda lo ofrece abajo.",
  ],
  needExample: [
    "Tell the team about large orders",
    "Das Team bei großen Bestellungen benachrichtigen",
    "Prévenir l’équipe des grosses commandes",
    "Avisar al equipo de los pedidos grandes",
  ],
  findNeed: [
    "Find what exists",
    "Vorhandenes finden",
    "Chercher l’existant",
    "Buscar lo que existe",
  ],
  clearNeed: [
    "Show everything",
    "Alles anzeigen",
    "Tout afficher",
    "Mostrar todo",
  ],
  needAnswers: [
    "Entries that meet this need, best match first ({count})",
    "Einträge, die das erfüllen, beste zuerst ({count})",
    "Entrées qui répondent à ce besoin, la meilleure d’abord ({count})",
    "Entradas que cubren esta necesidad, la mejor primero ({count})",
  ],
  needUnmet: [
    "Neither this shop nor the app catalogue has an entry for this.",
    "Weder dieser Shop noch der App-Katalog hat dafür einen Eintrag.",
    "Ni cette boutique ni le catalogue d’apps n’ont d’entrée pour cela.",
    "Ni esta tienda ni el catálogo de apps tienen una entrada para esto.",
  ],
  availability: [
    "Availability",
    "Verfügbarkeit",
    "Disponibilité",
    "Disponibilidad",
  ],
  allAvailabilities: [
    "Every availability",
    "Jede Verfügbarkeit",
    "Toutes les disponibilités",
    "Cualquier disponibilidad",
  ],
  license: ["Licence", "Lizenz", "Licence", "Licencia"],
  origin: ["Origin", "Herkunft", "Origine", "Origen"],
  originVerified: [
    "{publisher} · {name} {version} · proven ({digest})",
    "{publisher} · {name} {version} · nachgewiesen ({digest})",
    "{publisher} · {name} {version} · prouvée ({digest})",
    "{publisher} · {name} {version} · comprobado ({digest})",
  ],
  originStated: [
    "{publisher} · {name} {version} · stated by the package, not proven ({digest})",
    "{publisher} · {name} {version} · Angabe des Pakets, nicht nachgewiesen ({digest})",
    "{publisher} · {name} {version} · indiquée par le paquet, non prouvée ({digest})",
    "{publisher} · {name} {version} · indicado por el paquete, sin comprobar ({digest})",
  ],
  unresolved: [
    "This app cannot be connected: {reason}",
    "Diese App lässt sich nicht verbinden: {reason}",
    "Cette app ne peut pas être reliée : {reason}",
    "No se puede conectar esta app: {reason}",
  ],
  services: ["Services", "Dienste", "Services", "Servicios"],
  servicesHint: [
    "Whether an address is set up for each service. Reachability is not checked here.",
    "Ob für jeden Dienst eine Adresse hinterlegt ist. Die Erreichbarkeit wird hier nicht geprüft.",
    "Indique si une adresse est configurée pour chaque service. La disponibilité n’est pas vérifiée ici.",
    "Indica si cada servicio tiene una dirección configurada. Aquí no se comprueba si responde.",
  ],
  noServices: [
    "No module needs a separate service.",
    "Kein Modul benötigt einen eigenen Dienst.",
    "Aucun module n’a besoin d’un service séparé.",
    "Ningún módulo necesita un servicio aparte.",
  ],
  pinned: [
    "Exact version approved",
    "Genaue Version freigegeben",
    "Version exacte approuvée",
    "Versión exacta aprobada",
  ],
  overlaps: [
    "Overlaps ({count})",
    "Überschneidungen ({count})",
    "Recoupements ({count})",
    "Solapamientos ({count})",
  ],
  overlapsHint: [
    "Apps that offer the same thing. An overlap can be intended; nothing is changed or blocked.",
    "Apps, die dasselbe anbieten. Eine Überschneidung kann gewollt sein; nichts wird geändert oder blockiert.",
    "Des apps qui proposent la même chose. Un recoupement peut être voulu ; rien n’est modifié ni bloqué.",
    "Apps que ofrecen lo mismo. Un solapamiento puede ser intencionado; no se cambia ni bloquea nada.",
  ],
  noOverlaps: [
    "No overlaps found.",
    "Keine Überschneidungen gefunden.",
    "Aucun recoupement trouvé.",
    "No se han encontrado solapamientos.",
  ],
  participantInactive: [
    "{name} (inactive)",
    "{name} (inaktiv)",
    "{name} (inactif)",
    "{name} (inactivo)",
  ],
} as const satisfies Record<string, Words>;

const kinds: Record<ModuleKind, Words> = {
  native: ["Built in", "Eingebaut", "Intégré", "Integrado"],
  local: ["Calculation", "Berechnung", "Calcul", "Cálculo"],
  app: ["App", "App", "App", "App"],
};
const availabilities: Record<Availability, Words> = {
  native: ["Part of the shop", "Teil des Shops", "Inclus", "Incluido"],
  active: ["Active", "Aktiv", "Actif", "Activo"],
  inactive: ["Inactive", "Inaktiv", "Inactif", "Inactivo"],
  installable: ["Installable", "Installierbar", "Installable", "Instalable"],
};
const states: Record<ServiceState, Words> = {
  configured: ["Set up", "Eingerichtet", "Configuré", "Configurado"],
  unapproved: [
    "Version not approved",
    "Version nicht freigegeben",
    "Version non approuvée",
    "Versión no aprobada",
  ],
  missing: [
    "Not set up",
    "Nicht eingerichtet",
    "Non configuré",
    "Sin configurar",
  ],
};
const reasons: Record<OverlapReason, Words> = {
  providedPort: [
    "Same interface provided: {subject}",
    "Gleiche Schnittstelle angeboten: {subject}",
    "Même interface fournie : {subject}",
    "Misma interfaz ofrecida: {subject}",
  ],
  storefrontPlacement: [
    "Same place in the storefront: {subject}",
    "Gleicher Platz im Shop: {subject}",
    "Même emplacement dans la boutique : {subject}",
    "Mismo lugar en la tienda: {subject}",
  ],
  commerceHook: [
    "Both change the same checkout step: {subject}",
    "Beide verändern denselben Checkout-Schritt: {subject}",
    "Les deux modifient la même étape du checkout : {subject}",
    "Ambas cambian el mismo paso del checkout: {subject}",
  ],
  paymentMethod: [
    "Same payment method: {subject}",
    "Gleiche Zahlungsart: {subject}",
    "Même moyen de paiement : {subject}",
    "Mismo método de pago: {subject}",
  ],
  apiRoute: [
    "Same app address: {subject}",
    "Gleiche App-Adresse: {subject}",
    "Même adresse d’app : {subject}",
    "Misma dirección de app: {subject}",
  ],
  callContract: [
    "Same inputs, results and effects",
    "Gleiche Eingaben, Ergebnisse und Wirkungen",
    "Mêmes entrées, résultats et effets",
    "Mismas entradas, resultados y efectos",
  ],
  nativeOperation: [
    "Repeats a built-in operation",
    "Wiederholt eine eingebaute Operation",
    "Répète une opération intégrée",
    "Repite una operación integrada",
  ],
};
/** Gap codes carry their subject after the first colon. */
const gaps: Record<string, Words> = {
  binding_only: [
    "Only described in the package",
    "Nur im Paket beschrieben",
    "Décrit uniquement dans le paquet",
    "Descrito solo en el paquete",
  ],
  undeclared_tool_facts: [
    "Effects not described, so approval is required",
    "Wirkung nicht beschrieben, deshalb mit Freigabe",
    "Effets non décrits, validation donc requise",
    "Efectos sin describir, por eso requiere aprobación",
  ],
  missing_executable_examples: [
    "No executable examples",
    "Keine ausführbaren Beispiele",
    "Aucun exemple exécutable",
    "Sin ejemplos ejecutables",
  ],
  missing_locale: [
    "Missing language",
    "Fehlende Sprache",
    "Langue manquante",
    "Idioma faltante",
  ],
  validation_failed: [
    "Contract incomplete",
    "Vertrag unvollständig",
    "Contrat incomplet",
    "Contrato incompleto",
  ],
  unresolved_port: [
    "No app provides this interface",
    "Keine App bietet diese Schnittstelle an",
    "Aucune app ne fournit cette interface",
    "Ninguna app ofrece esta interfaz",
  ],
  unresolved_requirement: [
    "Required operation missing",
    "Benötigte Operation fehlt",
    "Opération requise absente",
    "Falta la operación necesaria",
  ],
  unavailable_operation: [
    "Built-in operation missing",
    "Eingebaute Operation fehlt",
    "Opération intégrée absente",
    "Falta la operación integrada",
  ],
  workflow_without_save_action: [
    "Workflow without a save action",
    "Ablauf ohne Speicheraktion",
    "Workflow sans action d’enregistrement",
    "Flujo sin acción de guardado",
  ],
  no_declared_surface: [
    "No own interface",
    "Keine eigene Oberfläche",
    "Pas d’interface propre",
    "Sin interfaz propia",
  ],
  no_actions_or_lifecycles_declared: [
    "No actions or workflows",
    "Keine Aktionen oder Abläufe",
    "Aucune action ni aucun workflow",
    "Sin acciones ni flujos",
  ],
  no_callable_operation: [
    "No callable operation",
    "Keine aufrufbare Operation",
    "Aucune opération appelable",
    "Sin operación invocable",
  ],
  operation_without_transition: [
    "Operations outside the main workflow",
    "Operationen außerhalb des Hauptablaufs",
    "Opérations hors du workflow principal",
    "Operaciones fuera del flujo principal",
  ],
};
const column = { "en-GB": 0, "de-DE": 1, "fr-FR": 2, "es-ES": 3 } as const;

export function useSystemIndexText() {
  const { locale } = useLocale();
  const i = column[locale];
  return {
    t: (
      key: keyof typeof words,
      values: Record<string, string | number> = {},
    ) =>
      Object.entries(values).reduce<string>(
        (text, [name, value]) => text.replace(`{${name}}`, String(value)),
        words[key][i],
      ),
    locale,
    kind: (kind: ModuleKind) => kinds[kind][i],
    availability: (availability: Availability) =>
      availabilities[availability][i],
    state: (state: ServiceState) => states[state][i],
    /** A shared contract has only a fingerprint, which tells a person nothing. */
    reason: (reason: OverlapReason, subject: string) =>
      reasons[reason][i].replace("{subject}", subject),
    /** Gaps of one kind on one line, such as every field only the package describes. */
    gapLines: (codes: string[]) => {
      const lines = new Map<string, string[]>();
      for (const code of codes) {
        const [name, ...subject] = code.split(":");
        const label = gaps[name]?.[i] ?? name;
        const subjects = lines.get(label) ?? [];
        if (subject.length) subjects.push(subject.join(":"));
        lines.set(label, subjects);
      }
      return [...lines].map(([label, subjects]) =>
        subjects.length ? `${label}: ${subjects.join(", ")}` : label,
      );
    },
  };
}
