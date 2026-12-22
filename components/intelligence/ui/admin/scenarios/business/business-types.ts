/** What the server answers about simulated businesses: the ones it offers, a run in progress and its report. */
export type BusinessRole = {
  name: string;
  /** Without this role the business does not work. */
  required: boolean;
  /** Whether the signed-in person holds every right the role gets. */
  allowed: boolean;
};
export type BusinessOffer = { name: string; roles: BusinessRole[] };
export type Change = {
  record: string;
  name: string;
  id: string;
  from: string | number | null;
  to: string | number | null;
};
export type Step = {
  index: number;
  role: string;
  check: boolean;
  operation: string;
  input: { target: string; amountMinor?: number; quantity?: number };
  decision: {
    by: string;
    provider?: string;
    model?: string;
    reason?: string;
  };
  result: string;
  problem?: { status: number; detail: string };
  calls: { via: string; name: string; status: number }[];
  changes: Change[];
  /** No clear answer came, so the run looked in the shop what had happened. */
  lookedUp?: boolean;
};
/** The settings of a run, as they were chosen when it started. */
export type Settings = {
  title: string;
  business: string;
  roles: string[];
  decision: "rules" | "model";
  seed: number;
  stepLimit: number;
  seconds: number;
  currency: string;
  scale: number;
  /** The most model calls; zero for fixed rules. */
  aiCallLimit: number;
  instruction?: string | null;
  inference?: Wish["inference"] | null;
  steps?: Step[] | null;
};
export type Result = Settings & {
  steps: Step[];
  outcome: string;
  aiCalls: number;
  ledgerBalanced: boolean;
  sequenceDigest: string;
  orders: {
    name: string;
    id: string;
    totalMinor: number;
    openObligations: number;
    obligations: Record<string, string>;
  }[];
  accounts: Record<string, number>;
  summary: {
    role: string;
    done: number;
    failed: number;
    refused: number;
    breached: number;
    waited: number;
  }[];
};
export type BusinessRun = {
  taskId: string;
  state: string;
  revision: number;
  scenario?: Settings;
  preview?: { scenario: Result };
  error?: { detail: string };
};
export type BusinessReport = { id: string; runs: BusinessRun[] };
/** What the form sends, besides the name of the run. */
export type Wish = {
  title: string;
  business: string;
  roles: string[];
  decision: "rules" | "model";
  seed: number;
  stepLimit: number;
  seconds: number;
  aiCallLimit?: number;
  instruction?: string;
  inference?: { provider: string; model?: string };
};
