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
/** How many of a hundred buyers take one part of a choice; stated like an assumption. */
export type Share = Omit<Assumption, "name" | "unit"> & { part: string };
export type LoanLine = {
  capacity: number;
  priceMinor: number;
  resource: string;
};
export type UsageLine = {
  unit: string;
  baseMinor: number;
  includedUnits: number;
  minorPerUnit: number;
};
/** Lines of an offer that are sold together. */
export type YearLines = {
  loan: LoanLine | null;
  usage: UsageLine | null;
  extras?: {
    id: string;
    promise: "deliver" | "provide_service" | "grant_access";
    priceMinor: number;
    product: string;
    /** How many goods the shop had when the year was asked for. */
    stock?: number;
  }[];
};
/** One part of a choice with what whoever takes it gets. */
export type Branch = YearLines & { part: string };
/** What every buyer gets, the groups of parts a buyer takes one each of, and the parts a recorded fact adds. */
export type YearOffer = YearLines & {
  offer: string;
  version: number;
  model: string;
  choices?: Branch[][];
  later?: { part: string; when: { from: string; condition: string }[] }[];
};
/** An offer that can be run, with the lines and shares it asks for beside the common sheet. */
export type PlayableOffer = {
  offer: YearOffer;
  earliest: string;
  assumptions: Assumption[];
  shares: Share[];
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
  offers: PlayableOffer[];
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
  shares: Share[];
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
/** The figures of one part of an offer: of the customers who wanted it, or of the orders it came to later. */
export type PartFigures = {
  part: string;
  way: "chosen" | "later";
  figures: Figure[];
};
/** What a run was asked for. */
export type YearSettings = {
  title: string;
  group: string;
  offer: YearOffer;
  calendar: { start: number; days: number };
  seed: number;
  assumptions: Assumption[];
  shares?: Share[];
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
  parts?: PartFigures[];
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
    /** The parts the customer takes. */
    taken?: string[];
    /** Whether the thing comes back damaged. */
    damaged?: boolean;
  };
  outcome: "ordered" | "refused" | "left" | null;
  refusal: { status: number; detail: string } | null;
  order: { id: string; totalMinor: number } | null;
  paidAt: number | null;
  handedOverAt: number | null;
  dueAt: number | null;
  missing: boolean;
  returnedAt: number | null;
  /** The parts that came after the purchase. */
  came?: { part: string; at: number }[];
  bills: { period: string; units: number; totalMinor: number }[];
  obligations: { node: string; state: string; overdueAt: number | null }[];
};
export type Evidence = {
  figures: Figure[];
  parts?: PartFigures[];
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
  assumptions: {
    name: string;
    unit: string;
    left: number | null;
    right: number | null;
  }[];
  /** The parts that were taken in other shares; a year without the part has none. */
  shares?: { part: string; left: number | null; right: number | null }[];
  figures: Compared[];
  parts?: { part: string; way: PartFigures["way"]; figures: Compared[] }[];
  changedBookings: number[] | null;
};
/** One figure of two years. A year whose offer has no such part has no value. */
export type Compared = {
  name: string;
  unit: Figure["unit"];
  left: number | null;
  right: number | null;
  difference: number | null;
};
