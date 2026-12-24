/** Safe public projections; cart tokens and provider checkpoints are never part of this contract. */
export type Profile = {
  id: string;
  name: string;
  goal: string;
  budgetMinor: number;
  locale: string;
  country: string;
};
export type Scenario = {
  id: string;
  /** A group of customers, a whole business with several roles or an offer through a year. */
  kind?: "customers" | "business" | "year";
  title: string;
  members: number;
  updatedAt?: string;
};
export type Finding = {
  profile: Profile;
  outcome: string;
  orderId?: string;
  totalMinor?: number;
  currency?: string;
  scale?: number;
  comparisonDigest?: string;
  snapshotDigest?: string;
  steps: {
    index: number;
    action: string;
    reason: string;
    error?: { detail: string };
    observation?: unknown;
  }[];
};
export type Run = {
  taskId: string;
  state: string;
  pauseRequested?: boolean;
  revision: number;
  configurationReview?:
    "current" | "stale" | "changed_during_run" | "unverified";
  scenario?: {
    profile: Profile;
    instruction: string;
    index: number;
    currency: string;
    scale: number;
    channel: string;
    source?: {
      taskId: string;
      revision: number;
      proposalDigest: string;
    } | null;
    inference?: { provider: string; model?: string };
    comparisonDigest?: string;
    steps?: Finding["steps"];
  };
  preview?: { scenario: Finding };
  error?: { detail: string };
};
export type Report = { id: string; runs: Run[] };
export type CatalogueSample = {
  id: string;
  name: string;
  priceMinor: number;
  stock: number;
};
export type Configuration = {
  channel: string;
  mainLocale: string;
  locales: string[];
  countries: string[];
  catalogue?: CatalogueSample[];
  currency: string;
  scale: number;
};
export type AttackProbe = {
  id: string;
  outcome: "held" | "breached" | "review";
  finding?: string;
  status?: number;
  detail?: string;
  orderId?: string;
};
export type AttackReport = {
  id: string;
  product: { id: string; name: string };
  summary: { held: number; breached: number; review: number };
  probes: AttackProbe[];
  savedAt?: string;
  configurationReview?:
    "current" | "stale" | "unverified" | "changed_during_run";
};
export type TwinReadiness = {
  sandbox: { id: string; name: string };
  catalogue: {
    products: number;
    withStock: number;
    withoutStock: number;
    inactive: number;
    visibleSample: number;
  };
  checkout: {
    country: string | null;
    simulatedPayment: boolean;
    shipping: boolean;
  };
  tests: {
    customerTests: number;
    attack?: {
      summary: AttackReport["summary"];
      savedAt?: string;
      configurationReview?: AttackReport["configurationReview"];
    } | null;
  };
  ready: boolean;
  blockers: string[];
};
export type AttackSummary = {
  summary: AttackReport["summary"];
  total: number;
  savedAt?: string;
  configurationReview?: AttackReport["configurationReview"];
};
