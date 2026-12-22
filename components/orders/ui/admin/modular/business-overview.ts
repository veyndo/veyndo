/** The business overview as the server answers it: the published models and how many records of each kind the shop has. */
import type { RecordKind } from "./record-lists";

export type OverviewData = {
  models: Array<{ modelId: string; version: string; compiledDigest: string }>;
  /** The exact number per kind; a kind the member's rights leave out is missing. */
  totals: Partial<Record<RecordKind, number>>;
};

export const recordKinds: RecordKind[] = [
  "rentals",
  "reservations",
  "pools",
  "entitlements",
  "usage",
  "splits",
  "agreements",
];
