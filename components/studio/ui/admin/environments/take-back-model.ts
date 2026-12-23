/** The answer of the server about a release that goes back, and what a person decides about it. */
import type {
  Decisions,
  Met,
} from "../../../../../frontend/src/shared/merge/merge";
import type { Replaced } from "./release-units";
import type { ShopTerms } from "./useValueText";

/** What becomes of a unit, in the order a person reads them: what needs them first. */
export const STATES = [
  "waits",
  "back",
  "sells",
  "merged",
  "off",
  "kept",
  "left",
  "stays",
  "forgotten",
  "gone",
  "same",
] as const;
export type State = (typeof STATES)[number];
export type Way = "back" | "stay";
export type Facts = {
  carts?: number;
  runs?: { done: number; waiting: number };
  /** Booked at the busiest moment, where that is more than the capacity then. */
  booked?: number;
  losses?: { entity: string; field: string; records: number }[];
  agreements?: Replaced[];
};
export type Returning = {
  key: string;
  state: State;
  reason: "added" | "published" | "value" | "records" | "values" | "app" | null;
  hidden?: boolean;
  before?: unknown;
  after?: unknown;
  merge?: Met | null;
  facts?: Facts | null;
};
export type Looked = ShopTerms & {
  state: "possible" | "taken" | "notRecorded";
  takenBack?: { id: string; at: string; by: string };
  digest: string;
  open: number;
  units: Returning[];
  inputs: string[];
  sells: { model: string; from: string | null; to: string | null }[];
  written: number;
  blocked?: {
    unit: string | null;
    pointer: string;
    detail: string;
    status: number;
  };
};
/** What a review was asked with; the approval repeats it. */
export type Ask = {
  decisions: Decisions;
  keep: string[];
  apps: Record<string, Way>;
};
export const appOf = (key: string) => key.replace(/^app:/, "");
