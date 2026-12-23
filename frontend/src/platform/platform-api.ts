/** Tenant-independent operator API using the same HttpOnly browser boundary as Studio. */
import type { ApiPath } from "../kit/api";
import { browserRequest } from "../shared/api/browser-session";
import {
  namedStudioOrigin,
  originNotAdmitted,
} from "../shared/api/studio-origin";
export type Amount = {
  currency: string;
  orders: number;
  booked: string;
  simulated: string;
  captured: string;
};
export type Overview = {
  days: number;
  generatedAt: string;
  shops: number;
  sandboxes: number;
  merchantUsers: number;
  products: number;
  customers: number;
  orders: number;
  pendingEvents: number;
  amounts: Amount[];
  channels: Pick<Traffic, "channel" | "calls" | "failures" | "responses">[];
};
export type Shop = {
  /** The last four belong to a move to or from another installation. */
  status:
    | "active"
    | "paused"
    | "archived"
    | "leaving"
    | "moving"
    | "moved"
    | "arriving";
  statusRevision: number;
  urls: { storefrontUrl: string; studioUrl: string };
  id: string;
  name: string;
  products: number;
  customers: number;
  orders: number;
  members: number;
  apps: number;
  salesChannels: number;
  knowledgeSources: number;
  createdAt: string;
};
export type ShopPage = {
  elements: Shop[];
  hasMore: boolean;
  nextCursor: string | null;
};
export type ShopDetail = {
  id: string;
  name: string;
  days: number;
  amounts: Amount[];
  timeline: { day: string; orders: number }[];
  status: Shop["status"];
  statusRevision: number;
  createdAt: string;
  urls: Shop["urls"];
  counts: { products: number; customers: number; apps: number };
  members: { name: string; email: string; role: string; active: boolean }[];
  salesChannels: { id: string; configuration: Record<string, unknown> }[];
  business: Record<string, string>;
  traffic: Traffic[];
};
export type Operator = { user: { id: string; name: string; email: string } };
export type Audit = {
  id: number;
  actor: string | null;
  action: string;
  shop: string | null;
  time: string;
};
export class PlatformError extends Error {
  constructor(
    public status: number,
    public detail = "",
    public studioOrigin?: string,
  ) {
    super(String(status));
  }
  /** This host does not admit browser sessions: not the same as an account without platform access. */
  get originNotAdmitted(): boolean {
    return this.status === 403 && this.detail === originNotAdmitted;
  }
}
async function failure(r: Response): Promise<PlatformError> {
  const body = (await r.json().catch(() => undefined)) as
    { errors?: { detail?: string }[] } | undefined;
  return new PlatformError(
    r.status,
    body?.errors?.[0]?.detail ?? "",
    namedStudioOrigin(r),
  );
}
export async function platformRequest<T>(
  token: string,
  path: ApiPath,
  body?: unknown,
  method?: string,
): Promise<T> {
  const r = await fetch(
    path,
    browserRequest(path, {
      cache: "no-store",
      method: method ?? (body === undefined ? "GET" : "POST"),
      headers: {
        "content-type": "application/json",
        ...(token ? { Authorization: `Bearer ${token}` } : {}),
      },
      ...(body === undefined ? {} : { body: JSON.stringify(body) }),
    }),
  );
  if (!r.ok) throw await failure(r);
  return r.json();
}

export type Traffic = {
  channel: string;
  calls: number;
  failures: number;
  responses?: Record<string, number>;
  totalMs: number;
  maxMs: number;
  timedCalls: number;
  lastSeen?: string;
};
export type AIProvider = { model: string; endpoint: string; enabled: boolean };
export type AIProviderId = "ollama" | "openai" | "anthropic";
export const providerNames: Record<AIProviderId, string> = {
  ollama: "Ollama",
  openai: "OpenAI",
  anthropic: "Claude",
};
/** Why a provider would fail before a request leaves the server. */
export type AIIssue = "disabled" | "notConfigured" | "keyMissing" | "loopback";
export type AIReadiness = {
  ready: boolean;
  issues: AIIssue[];
  host: string | null;
  keyAvailable: boolean;
  model: string;
};
export type AISettings = {
  revision: number;
  /** Stored overrides laid over the deployment values (what the runtime resolves). */
  settings: {
    defaultProvider: string;
    providers: Record<string, AIProvider>;
    sovereign?: boolean;
  };
  /** Only what the operator saved; absent members inherit the deployment value. */
  stored?: {
    defaultProvider?: string | null;
    providers: Partial<Record<string, Partial<AIProvider>>>;
  };
  environment?: {
    defaultProvider: string;
    providers: Record<string, AIProvider>;
    keys: { openai: boolean; anthropic: boolean };
    ollama: boolean;
    loopbackAdmitted: boolean;
  };
  readiness?: Record<AIProviderId, AIReadiness> | null;
  keyStored: Record<string, boolean>;
  encryptedStorageReady: boolean;
  effective: {
    defaultProvider: string;
    providers: { id: string; model: string; configured: boolean }[];
    sovereignty?: { enabled: boolean; lockedByDeployment: boolean };
  } | null;
};
/** Outcome of a model-list request; never contains a key. */
export type AIProbe = {
  provider: AIProviderId;
  reachable: boolean;
  reason:
    | "ok"
    | "modelMissing"
    | "unauthorized"
    | "notFound"
    | "httpError"
    | "unreachable"
    | "timeout"
    | "keyMissing"
    | "sovereignRefused";
  status?: number;
  modelAvailable?: boolean | null;
  model: string;
  host: string | null;
  latencyMs?: number;
};
export type Infrastructure = {
  resources: {
    processResidentBytes: number | null;
    containerMemoryBytes: number | null;
    containerMemoryLimitBytes: number | null;
    containerCpuPercent: number | null;
    cpuQuotaCores: number | null;
  };
  generatedAt: string;
  database: {
    healthy: boolean;
    probeMs: number;
    bytes: number;
    version: string;
    activeConnections: number;
  };
  qdrant: { healthy: boolean; probeMs: number };
  pendingEvents: number;
  process: {
    poolConnections: number;
    poolIdle: number;
    readCache: { decodedHits: number; payloadLoads: number };
  };
  channels: Traffic[];
};
