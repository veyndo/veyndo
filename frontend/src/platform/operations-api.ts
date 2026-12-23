/** Typed operator contracts of the operations views and a loader hook with loading, error and reload states; the server owns every number. */
import { useCallback, useEffect, useRef, useState } from "react";
import type { ApiPath } from "../kit/api";
import { PlatformError, platformRequest } from "./platform-api";

export type Light = "idle" | "healthy" | "degraded" | "breach";
export type Health = {
  light: Light;
  calls: number;
  serverErrors: number;
  errorRate: number | null;
  meanMs: number | null;
  maxMs: number;
  throttled: number;
  reasons: ("errors" | "latency")[];
};
export type Objectives = {
  minCalls: number;
  errorWarn: number;
  errorBreach: number;
  latencyWarnMs: number;
  latencyBreachMs: number;
};
export type OperationsRow = {
  id: string;
  name: string;
  status: "active" | "paused" | "archived";
  products: number;
  categories: number;
  orders: number;
  health: Health;
};
export type Operations = {
  hours: number;
  sort: string;
  summary: {
    shops: number;
    idle: number;
    healthy: number;
    degraded: number;
    breach: number;
    calls: number;
    serverErrors: number;
    throttled: number;
  };
  matched: number;
  elements: OperationsRow[];
  cut: boolean;
  objectives: Objectives;
  generatedAt: string;
};
export type RouteRow = {
  method: string;
  route: string;
  count: number;
  status: Record<string, number>;
  latency: {
    meanMs: number;
    p50Ms: number;
    p95Ms: number;
    p99Ms: number;
    maxMs: number;
  };
};
export type Pool = {
  pool: string;
  maxConnections: number;
  inUse: number;
  waiting: number;
  timeouts: number;
  acquired: number;
};
export type RouteMetrics = {
  instance: string;
  uptimeSeconds: number;
  routes: RouteRow[];
  database: {
    replica: {
      configured: boolean;
      admitting: boolean;
      lagMs: number | null;
      maxLagMs: number;
      replicaReads: number;
    } | null;
  } | null;
  pools: Pool[];
  connectionBudget: {
    processWeight: number;
    clusterBudget: number;
    maxProcesses: number;
  };
  httpReplicas: number;
  draining: boolean;
};
export type Statements = {
  collecting: boolean;
  availability: { installed: boolean; available: boolean; preloaded: boolean };
  since?: string | null;
  statements: {
    id: string | null;
    calls: number;
    totalMs: number;
    meanMs: number;
    maxMs: number;
    rows: number;
    statement: string | null;
  }[];
};
export type Lane = {
  subscriber: string;
  pending: number;
  oldestPendingSeconds: number | null;
  retrying: number;
  quarantined: number;
};
export type Backlogs = {
  outbox: { lanes: Lane[]; held: number };
  imports: {
    state: string;
    jobs: number;
    shops: number;
    rows: number;
    oldestSeconds: number | null;
  }[];
  flows: { oldestDueSeconds: number | null };
  appDeliveries: { oldestDueSeconds: number | null };
  due: Record<
    "billingPeriods" | "overdueMarks",
    { due: number; oldestSeconds: number | null; failing: number }
  >;
};
export type PublicCache = {
  enabled: boolean;
  listening: boolean;
  entries: number;
  hits: number;
  misses: number;
  purges?: number;
};
export type Capacity = {
  days: number;
  processes: { processes: number; slots: number; httpReplicas: number };
  draining: boolean;
  connectionBudget: { clusterBudget: number; processWeight: number };
  autoscaling: {
    reported: boolean;
    observedReplicasMin: number | null;
    observedReplicasMax: number | null;
  };
  database: {
    bytes: number;
    growthBytesPerDay: number | null;
    largestTables: { table: string; bytes: number; estimatedRows: number }[];
  };
  samples: { hour: string; databaseBytes: number; httpReplicas: number }[];
  requestsPerDay: { day: string; calls: number }[];
  cost: { monthly: number; currency: string } | null;
  costPerMillionRequests: {
    amount: number;
    currency: string;
    basedOnDays: number;
  } | null;
};
export type Run = {
  id: number;
  event: string;
  status: string;
  conclusion: string | null;
  commit: string | null;
  title: string | null;
  startedAt: string | null;
  url: string;
};
export type RunPart = {
  available: boolean;
  error?: string;
  runs: Run[];
};
export type Quality = {
  configured: boolean;
  deployedCommit: string | null;
  repository?: string;
  nightly?: { workflow: string; runs: RunPart };
  smoke?: { workflow: string; runs: RunPart };
  journeys?: { workflow: string | null; runs?: RunPart };
  releases?: {
    commit: string | null;
    title: string | null;
    at: string | null;
    smoke: string | null;
    status: string;
    url: string;
  }[];
};
export type Rule = {
  rate: number;
  burst: number;
  clientRate: number;
  clientBurst: number;
};
export type Surface = "store" | "admin" | "mcp";
export type RateLimits = {
  plan: string;
  inheritsDefaultPlan: boolean;
  overrides: Partial<Record<Surface, Partial<Rule>>>;
  savedOverrides: Partial<Record<Surface, Partial<Rule>>>;
  overridesExpireAt: string | null;
  overridesExpired: boolean;
  effective: Record<Surface, Rule>;
  revision: number;
  plans: Record<string, Record<Surface, Rule>>;
  mode: string;
};
export type Quotas = {
  dailyAi: number | null;
  importRows: number | null;
  effectiveImportRows: number;
  defaultImportRows: number;
  revision: number;
  usedToday: number;
  defaults: { dailyAiQuotaDefault: number };
};
export type Quarantined = {
  tenant: string;
  eventId: number;
  kind: string;
  subscriber: string | null;
  attempts: number;
  createdAt: string;
  quarantinedAt: string | null;
};
export type AuditEntry = {
  id: number;
  actor: string | null;
  actorName: string | null;
  action: string;
  shop: string | null;
  time: string;
  details: Record<string, unknown> | null;
};

/** Loads one operator resource; keeps the last data while reloading so a refresh never blanks the page. */
export function usePlatformResource<T>(token: string, path: ApiPath | null) {
  const [data, setData] = useState<T>();
  const [error, setError] = useState<PlatformError | Error>();
  const [loading, setLoading] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const generation = useRef(0);
  useEffect(() => {
    if (!path) return;
    const current = ++generation.current;
    setLoading(true);
    setError(undefined);
    platformRequest<T>(token, path)
      .then((v) => {
        if (current === generation.current) setData(v);
      })
      .catch((e: unknown) => {
        if (current === generation.current)
          setError(e instanceof Error ? e : new Error(String(e)));
      })
      .finally(() => {
        if (current === generation.current) setLoading(false);
      });
  }, [token, path, attempt]);
  const reload = useCallback(() => setAttempt((x) => x + 1), []);
  return { data, error, loading, reload };
}

/** A human duration from seconds (s, min, h, d). */
export function duration(seconds: number | null | undefined): string {
  if (seconds === null || seconds === undefined || !Number.isFinite(seconds))
    return "—";
  if (seconds < 60) return `${Math.round(seconds)} s`;
  if (seconds < 3600) return `${Math.round(seconds / 60)} min`;
  if (seconds < 86400) return `${(seconds / 3600).toFixed(1)} h`;
  return `${(seconds / 86400).toFixed(1)} d`;
}

/** Bytes as KB, MB, GB or TB with one decimal. */
export function bytes(value: number | null | undefined): string {
  if (value === null || value === undefined || !Number.isFinite(value))
    return "—";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let n = Math.abs(value),
    i = 0;
  while (n >= 1024 && i < units.length - 1) {
    n /= 1024;
    i++;
  }
  return `${value < 0 ? "-" : ""}${i ? n.toFixed(1) : n} ${units[i]}`;
}

/** The share as a percentage with up to two decimals. */
export function share(value: number | null | undefined): string {
  if (value === null || value === undefined || !Number.isFinite(value))
    return "—";
  return `${(value * 100).toFixed(value < 0.01 ? 2 : 1)} %`;
}

export const lightTone = {
  idle: "neutral",
  healthy: "positive",
  degraded: "warning",
  breach: "danger",
} as const;
