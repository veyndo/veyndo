/** The relations between the parts of a composition as the server takes them, with the closed list of what each kind can state. */
export const RELATION_KINDS = [
  "depends_on",
  "parallel",
  "alternative",
  "conditional",
  "shared_resource",
  "shared_settlement",
  "compensates_with",
  "temporal_coupling",
] as const;
export type RelationKind = (typeof RELATION_KINDS)[number];

export const CONDITIONS = [
  "started",
  "returned",
  "damaged",
  "fulfilled",
] as const;
export const POLICIES = ["terminate", "cascade", "keep"] as const;
export const ANCHORS = [
  "after_start",
  "after_completion",
  "before_end",
] as const;

export type PartnerShare = { partyId: string; role: string; shareBps: number };
export type ModelRelation = {
  kind: string;
  from: string;
  to: string;
  condition?: string;
  resourceKey?: string;
  settlementGroup?: string;
  compensationPolicy?: string;
  temporalAnchor?: string;
  offsetSecs?: number;
  shares?: PartnerShare[];
};

/** An order is paid as one amount, so all its settlement statements name the same group. */
const GROUP = "order";

/** A statement of this kind between two parts, with the first value of each closed list. */
export function stated(
  kind: string,
  from: string,
  to: string,
  resources: string[] = [],
): ModelRelation {
  const pair = { kind, from, to };
  switch (kind) {
    case "conditional":
      return { ...pair, condition: "returned" };
    case "shared_resource":
      return { ...pair, resourceKey: resources[0] ?? "" };
    case "shared_settlement":
      return { ...pair, settlementGroup: GROUP };
    case "compensates_with":
      return { ...pair, compensationPolicy: "terminate" };
    case "temporal_coupling":
      return { ...pair, temporalAnchor: "after_start", offsetSecs: 0 };
    default:
      return pair;
  }
}

const sharesOf = (relations: ModelRelation[]) =>
  relations.flatMap((one) => one.shares ?? []);

/** The relations with these shares on the first settlement statement, where the server reads them. */
export function withShares(
  relations: ModelRelation[],
  shares: PartnerShare[] = sharesOf(relations),
): ModelRelation[] {
  const first = relations.findIndex((one) => one.kind === "shared_settlement");
  return relations.map(({ shares: _, ...one }, index) =>
    index === first && shares.length ? { ...one, shares } : one,
  );
}

/** The stated relations whose parts are both still selected. */
export const between = (relations: ModelRelation[], parts: string[]) =>
  withShares(
    relations.filter(
      ({ from, to }) => parts.includes(from) && parts.includes(to),
    ),
    sharesOf(relations),
  );

/** What a typed percentage states in 1/10000; nothing for a text that is none. */
export function basisPoints(text: string): number | undefined {
  const match = /^(\d{1,3})(?:[.,](\d{1,2}))?$/.exec(text.trim());
  if (!match) return undefined;
  return Number(match[1]) * 100 + Number((match[2] ?? "").padEnd(2, "0"));
}
