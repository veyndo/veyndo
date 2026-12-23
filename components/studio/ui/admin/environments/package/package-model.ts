/** The answers of the server about a business as a package, and what a person decides on both sides. */
import type {
  Decision,
  Finding,
} from "../../../../../apps/ui/admin/developer/sharing/sharing-model";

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
    reason: "inactive" | "undefined" | "standard" | "chosen";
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

export type AskKind = "permission" | "price" | "address";
/** Something a person agrees to before the package is imported. */
export type Ask = {
  id: string;
  kind: AskKind;
  unit: string;
  pointer: string;
  value: unknown;
};
export type Review = Known & {
  keyId: string;
  card: Card;
  mainLocale: string;
  languages: string[];
  currency: string;
  requires: Requires;
  inputs: { name: string; kind: string; suggested: string | null }[];
  units: { key: string; title: unknown; state: "new" | "same" }[];
  asks: Ask[];
  against: { reason: string; name: string; detail: string }[];
  replayed: boolean;
};
export type Imported = {
  environment: string;
  written: string[];
  replayed: boolean;
  off: string[];
  unchecked: string[];
};

export const ASKS: AskKind[] = ["permission", "price", "address"];

/** The asks of one kind, with the unit they stand in. */
export function asksOf(review: Review, kind: AskKind): [string, Ask[]][] {
  const units = new Map<string, Ask[]>();
  for (const ask of review.asks)
    if (ask.kind === kind)
      units.set(ask.unit, [...(units.get(ask.unit) ?? []), ask]);
  return [...units];
}

/** The last name of a place, without the numbers of lists. */
export const place = (pointer: string): string =>
  pointer
    .split("/")
    .filter((part) => part && !/^\d+$/.test(part))
    .map((part) => part.replaceAll("~1", "/").replaceAll("~0", "~"))
    .join(" › ");
