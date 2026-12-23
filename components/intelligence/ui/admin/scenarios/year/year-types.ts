/** What the server answers about simulated years: what can be run, a run in progress, its result, the records behind a figure and two years side by side. */
export type Source = { kind: "example" | "stated" | "measured"; note: string };
/** One line of the assumption sheet. */
export type Assumption = {
  name: string;
  value: number;
  unit: string;
  low: number;
  high: number;
  source: Source;
};
export type Bounds = { name: string; min: number; max: number };
export type YearOffer = {
  offer: string;
  version: number;
  model: string;
  loan: { capacity: number; priceMinor: number; resource: string };
  usage: {
    unit: string;
    baseMinor: number;
    includedUnits: number;
    minorPerUnit: number;
  } | null;
};
/** A finished year of this person in one of the sandboxes of the shop. */
export type FinishedYear = {
  shop: string;
  shopName: string;
  id: string;
  title: string;
  startDate: string;
  days: number;
  seed: number;
  variantDigest: string;
  resultDigest: string;
};
/** What a year can be run with. */
export type YearPlan = {
  /** The time the clock of the sandbox shows, in seconds since 1970; nothing while it follows the real time. */
  clock: number | null;
  offers: { offer: YearOffer; earliest: string }[];
  others: { model: string; reason: string }[];
  assumptions: Assumption[];
  bounds: Bounds[];
  days: number;
  bookings: number;
  years: FinishedYear[];
};
/** What the form sends, besides the name of the run. */
export type YearWish = {
  title: string;
  offer: string;
  startDate: string;
  days: number;
  seed: number;
  assumptions: Assumption[];
};
export type Figure = {
  name: string;
  value: number;
  unit: "records" | "minor" | "permille";
  /** The moment a peak was reached. */
  at: number | null;
  /** How many bookings it was counted from. */
  bookings: number;
};
/** What a run was asked for. */
export type YearSettings = {
  title: string;
  group: string;
  offer: YearOffer;
  calendar: { start: number; days: number };
  seed: number;
  assumptions: Assumption[];
  currency: string;
  scale: number;
  progress?: {
    at: number;
    days: number;
    arrivals: number;
    ordered: number;
    refused: number;
  } | null;
};
export type YearResult = YearSettings & {
  figures: Figure[];
  variantDigest: string;
  resultDigest: string;
  requests: number;
  elapsedSeconds: number;
};
export type YearRun = {
  taskId: string;
  state: string;
  revision: number;
  scenario?: YearSettings;
  preview?: { scenario: YearResult };
  error?: { detail: string };
};
export type YearReport = { id: string; runs: YearRun[] };
/** One customer and what the shop did. */
export type Booking = {
  arrival: {
    number: number;
    customer: number;
    at: number;
    startsAt: number;
    endsAt: number;
  };
  outcome: "ordered" | "refused" | "left" | null;
  refusal: { status: number; detail: string } | null;
  order: { id: string; totalMinor: number } | null;
  paidAt: number | null;
  handedOverAt: number | null;
  dueAt: number | null;
  missing: boolean;
  returnedAt: number | null;
  bills: { period: string; units: number; totalMinor: number }[];
  obligations: { node: string; state: string; overdueAt: number | null }[];
};
export type Evidence = {
  figures: Figure[];
  figure: string | null;
  total: number;
  bookings: Booking[];
  next: number | null;
  currency: string;
  scale: number;
};
export type YearSide = {
  shop: string;
  shopName: string | null;
  id: string;
  title: string;
  offer: YearOffer;
  startDate: string;
  days: number;
  seed: number;
  currency: string;
  scale: number;
};
export type Comparison = {
  left: YearSide;
  right: YearSide;
  sameVariant: boolean;
  samePeople: boolean;
  sameResult: boolean;
  assumptions: { name: string; unit: string; left: number; right: number }[];
  figures: {
    name: string;
    unit: Figure["unit"];
    left: number;
    right: number;
    difference: number;
  }[];
  changedBookings: number[] | null;
};
