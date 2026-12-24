/** The answers of the server about a business as a package, and what a person decides on both sides. */
import type {
  Decision,
  Finding,
  Share,
} from "../../../../../apps/ui/admin/developer/sharing/sharing-model";
import type {
  Decisions,
  Met,
} from "../../../../../../frontend/src/shared/merge/merge";
import type { ShopTerms } from "../useValueText";

export type Texts = Record<string, string>;
export type Card = { title: Texts; description?: Texts; license: string };
/** A business this shop took over. */
export type Known = {
  publisher: string;
  name: string;
  version: string;
  digest: string;
};
export type Packages = {
  businesses: Known[];
  /** Publishers whose key the operator of this installation registered. */
  publishers: string[];
  mainLocale: string;
  locales: string[];
};

/** What is released for the whole business after a person read it. */
export type Together = "terms" | "freeText";
/** What the owner packs. */
export type Packing = {
  publisher: string;
  name: string;
  version?: string;
  card?: Card;
  with: string[];
  without: string[];
  together: Together[];
  decisions: Record<string, Decision[]>;
};
export type PackedUnit = {
  key: string;
  title: unknown;
  change: "new" | "same" | "changed" | null;
  neededBy: string[];
  stays: string[];
  /** Every field of the contract an app leaves with. */
  contract?: { pointer: string; value: unknown }[];
  findings: Finding[];
};
export type Preview = Known & {
  card: Card;
  mainLocale: string;
  currency: string;
  languages: string[];
  units: PackedUnit[];
  left: {
    key: string;
    reason:
      | "inactive"
      | "undefined"
      | "standard"
      | "chosen"
      | "unsealed"
      | "undescribed"
      | "unreadable"
      | "unsold";
  }[];
  gone: string[];
  inputs: { name: string; kind: string }[];
  requires: Requires;
  open: number;
  signed: boolean;
};
export type Requires = {
  apps: { id: string; version: string }[];
  capabilities: { id: string; version: string }[];
};
export type Exported = Known & {
  signed: boolean;
  files: Record<string, string>;
};

export type AskKind = "permission" | "contract" | "code" | "price" | "address";
/** Something a person agrees to before the package is imported. */
export type Ask = {
  id: string;
  kind: AskKind;
  unit: string;
  pointer: string;
  value: unknown;
};
/** What becomes of a part of the package, what needs a person first. */
export const STATES = [
  "waits",
  "refused",
  "taken",
  "merged",
  "new",
  "kept",
  "dropped",
  "gone",
  "same",
] as const;
export type State = (typeof STATES)[number];
export type Part = {
  key: string;
  title: unknown;
  state: State;
  /** Both sides published other content under one version, or this installation has no page verifier to build the page with. */
  reason?: "sameNumber" | "buildHost";
  merge?: Met;
  /** Parts that arrive and speak of a model that still waits. */
  mentions?: string[];
  before?: unknown;
  after?: unknown;
  /** The reader may not see what the shop has here. */
  hidden?: boolean;
};
/** What a person decides where the shop has parts already; the import repeats what the review was asked with. */
export type Choices = { decisions: Decisions; keep: string[] };
/** A model as one side sells it. */
export type Sold = { version: string; offers?: unknown[] };
export type Review = Known & {
  keyId: string;
  card: Card;
  mainLocale: string;
  languages: string[];
  currency: string;
  requires: Requires;
  inputs: {
    name: string;
    kind: string;
    suggested: string | null;
    /** The shop stated this value with an earlier version. */
    settled: boolean;
  }[];
  shares: Share[];
  units: Part[];
  asks: Ask[];
  against: { reason: string; name: string; detail: string }[];
  replayed: boolean;
  upgrade: {
    from: string | null;
    to: string;
    digest: string;
    counts: Partial<Record<State, number>>;
  };
  shop: ShopTerms;
};
export type Imported = {
  environment: string;
  written: string[];
  replayed: boolean;
  off: string[];
  unchecked: string[];
  /** Pages made with Glass that wait for a build in this shop. */
  pages: { key: string; reason: string | null }[];
};

/** A page made with Glass as its publisher signed it: the files somebody wrote, or the protected areas of a generated page. */
export type PageDefinition = {
  surface: string;
  /** The business model the page sells, as `id@version`. */
  model: string;
  direction: string;
  brandName: string;
  locale: string;
  files?: Record<string, string>;
  regions?: Record<string, { kind: string; content: string }>;
};
export type BroughtPage = Omit<Known, "digest"> & {
  /** The digest of the definition; a build repeats it. */
  digest: string;
  definition: PageDefinition;
  run: {
    id: string;
    state: string;
    error: string | null;
    candidateDigest: string | null;
  } | null;
  promotion: { allowed: boolean; reason?: string } | null;
  live: boolean;
  activeDigest: string | null;
};
export type Pages = {
  pages: BroughtPage[];
  verifier: { configured: boolean; unansweredSince: string | null };
};

export const ASKS: AskKind[] = [
  "permission",
  "contract",
  "code",
  "price",
  "address",
];

const PLAIN = new Set<State>(["new", "same", "refused"]);
/** Whether the package meets something the shop has already. */
export const meets = ({ upgrade, units }: Review) =>
  !!upgrade.from || units.some(({ state }) => !PLAIN.has(state));

/** The parts with places a person decides here. What both sides published under one version can only stay. */
export const decided = (units: Part[]): Met[] =>
  units.flatMap(({ key, merge, reason }) =>
    merge && !reason ? [{ ...merge, key }] : [],
  );

/** The asks of one kind, with the unit they stand in. */
export function asksOf(review: Review, kind: AskKind): [string, Ask[]][] {
  const units = new Map<string, Ask[]>();
  for (const ask of review.asks)
    if (ask.kind === kind)
      units.set(ask.unit, [...(units.get(ask.unit) ?? []), ask]);
  return [...units];
}

/** Every value inside a statement of a contract, with its place in it. An empty list or object says something as well. */
export function fields(value: unknown, at = ""): [string, unknown][] {
  const parts = value && typeof value === "object" ? Object.entries(value) : [];
  if (!parts.length) return [[at, value]];
  return parts.flatMap(([name, part]) =>
    fields(part, at ? `${at} › ${name}` : name),
  );
}

/** The last name of a place, without the numbers of lists. */
export const place = (pointer: string): string =>
  pointer
    .split("/")
    .filter((part) => part && !/^\d+$/.test(part))
    .map((part) => part.replaceAll("~1", "/").replaceAll("~0", "~"))
    .join(" › ");
