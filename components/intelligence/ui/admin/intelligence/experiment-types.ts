/** What the server says about goals and experiments: the merchant's limits, the kernel's budget, the counted signals and the one result. */
export type Automation = { finish?: boolean; apply?: boolean };
export type Measure = "netRevenue" | "paidOrders";
export type Goal = {
  title: string;
  channel: string;
  measure: Measure;
  limits: {
    refundRateMaxBps?: number;
    failedCheckoutsMaxBps?: number;
    marginMinBps?: number;
    minimumOrders: number;
  };
  budget: { totalMinor: number; stepMinor: number; currency: string };
  deadline: string;
  watchDays: number;
};
/** A saved goal; the budget is what the kernel counted against its mandate. */
export type GoalRow = {
  id: string;
  goal: Goal;
  revision: number;
  state: string;
  over: boolean;
  budget: {
    totalMinor: number;
    reservedMinor: number;
    stepMinor: number;
    currency: string;
    currencyScale: number;
    usable: boolean;
  };
};
export type Design = {
  title: string;
  locale: string;
  channel: string;
  currency: string;
  control: string;
  treatment: string;
  durationHours: number;
  settlementDays: number;
  minimumPerArm: number;
  outcomeCapMinor: number;
  cupedTheta: number;
  automation?: Automation;
};
export type Check = {
  limit: "refundRate" | "failedCheckouts" | "margin" | "budget";
  allowed: number;
  observed: number | null;
  base: number;
  judged: boolean;
  broken: boolean;
};
/** What happened to an experiment beside its readout. */
export type Course = {
  stopped?: { check: Check; at: string };
  published?: { before: string; after: string; at: string; until: string };
  watched?: {
    at: string;
    check?: Check;
    restored: boolean;
    changedSince: boolean;
  };
  refused?: { reason: string; at: string };
};
export type Experiment = {
  id: string;
  design: Design;
  revision: number;
  state: string;
  endsAt?: string | null;
  settlesAt?: string | null;
  goalId?: string | null;
  course?: Course;
};
export type Outcome = {
  result: "improved" | "takenBack" | "notProvable";
  reason: string;
};
export type Readout = {
  unitsPerArm: number[];
  netCollectedMinor: string;
  currency: string;
  currencyScale?: number | null;
  measure?: Measure;
  interval95?: number[] | null;
  outcome?: Outcome | null;
  phase?: string | null;
  checks?: Check[];
  course?: Course;
  conditions?: {
    from?: string | null;
    until?: string | null;
    outcomeCapMinor?: number;
  };
  assumptions?: string[];
  simulated?: boolean;
  decision?: string;
  decidedBy?: string;
};
export type Signal = {
  kind: string;
  count: number;
  base: number;
  days: number;
};
export type Suggestion = {
  design: (Partial<Design> & Record<string, unknown>) | null;
  fit: string;
  signal: Signal | null;
  signals: Signal[];
  earlier: (Outcome & { until: string }) | null;
  basis: {
    livePayments30Days: number;
    p95PaymentMinor: number;
    currentMode: string;
    currency: string;
    scale: number;
  };
  warnings: string[];
};
