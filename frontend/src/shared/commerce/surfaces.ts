/** Which surfaces a shop's published business has a use for, and the sections each of them starts with: one table for the account, the portals, the counter, the staff view and the page designer. */
import type { RecordListKind } from "../../kit/storefront";
import {
  offerLines,
  unknownCommitments,
  type CommitmentKindName,
  type ModelSummary,
} from "./offer-model";
import type { BuyerCommerce } from "./offer-session";

export const SURFACES = [
  "account",
  "company",
  "partner",
  "booking",
  "marketplace",
  "counter",
  "staff",
] as const;
export type Surface = (typeof SURFACES)[number];
export const isSurface = (name: string): name is Surface =>
  SURFACES.some((surface) => surface === name);

/** The promises that give a surface something to show; the others show every offer. */
const uses: Partial<Record<Surface, readonly CommitmentKindName[]>> = {
  partner: ["split_settlement"],
  marketplace: ["split_settlement"],
  booking: ["reserve_window", "loan_and_return"],
  // What a person hands over, takes back, lets in or performs.
  staff: [
    "loan_and_return",
    "reserve_window",
    "grant_access",
    "provide_service",
  ],
};
/** Whether a surface has something to show for these promises. */
export function usesSurface(surface: Surface, promised: Iterable<string>) {
  const wanted: readonly string[] | undefined = uses[surface];
  return [...promised].some((kind) => !wanted || wanted.includes(kind));
}

/** The models the shop runs its business on; a built-in one it did not switch on is not among them. */
const running = (models: readonly ModelSummary[]) =>
  models.filter((model) => model.published && offerLines(model).length > 0);
/** The offers a customer can buy, as the server says. A model whose products are not set up is none. */
export const publishedOffers = (models: readonly ModelSummary[]) =>
  running(models).filter((model) => model.buyable !== false);
/** What the business of a shop promises, also while nobody can buy it. */
export const promises = (models: readonly ModelSummary[]) =>
  new Set(
    running(models).flatMap((model) =>
      offerLines(model).map((line): string => line.commitment),
    ),
  );
/** The promises behind records a reader already has; they stay visible when the shop no longer sells the offer. */
export const promisesKept = (data?: BuyerCommerce): string[] =>
  data
    ? [
        ...(data.rentals.length ? ["loan_and_return"] : []),
        ...(data.reservations.length ? ["reserve_window"] : []),
        ...(data.entitlements.length ? ["grant_access"] : []),
        ...(data.usage.length ? ["meter_usage"] : []),
        ...(data.agreements.length ? ["quote_agreement"] : []),
        ...(data.shares?.length ? ["split_settlement"] : []),
      ]
    : [];
/** The published offers a surface sells. One that promises something no page knows is sold nowhere. */
export const surfaceOffers = (
  surface: Surface,
  models: readonly ModelSummary[],
) =>
  publishedOffers(models).filter(
    (model) =>
      !unknownCommitments(model).length &&
      usesSurface(
        surface,
        offerLines(model).map((line) => line.commitment),
      ),
  );

/** A section of a surface: a storefront part with its configuration. */
export type SurfacePart =
  | { id: "record-list"; config: { recordKind: RecordListKind } }
  | { id: "entitlement-list" | "usage-meter"; config: Record<string, never> };

/** What the promise of a line leaves the buyer with; every other promise is kept in the contract. */
const kept: [CommitmentKindName, SurfacePart][] = [
  ["loan_and_return", { id: "record-list", config: { recordKind: "rentals" } }],
  ["reserve_window", { id: "record-list", config: { recordKind: "bookings" } }],
  ["grant_access", { id: "entitlement-list", config: {} }],
  ["meter_usage", { id: "usage-meter", config: {} }],
];

/** The sections an account or company portal starts with: the records these promises leave a buyer with, each kind once. */
export function recordParts(promised: Iterable<string>): SurfacePart[] {
  const found = new Set(promised);
  return found.size
    ? [
        ...kept.flatMap(([kind, part]) => (found.has(kind) ? [part] : [])),
        { id: "record-list", config: { recordKind: "agreements" } },
      ]
    : [];
}

/** The sections a surface starts with besides its own controls; the shop's page document replaces them. */
export const surfaceParts = (
  surface: string,
  promised: Iterable<string>,
): SurfacePart[] =>
  surface === "account" || surface === "company" ? recordParts(promised) : [];
