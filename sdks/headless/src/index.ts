/**
 * @veyndo/headless — Ring-3 Browser/Experience Headless SDK over EIS v1.
 * Strict contract: encapsulates ONLY the 14 EIS verbs, ActionSpace queries,
 * OperationReceipts, auth sessions, minor-unit display formatting, and pending/error state.
 * Prohibited: client-side price calculation, availability inference, or embedded secrets.
 */
export { currencyDecimals, isCurrency, formatMinorUnits } from "./money.ts";
export { createFrameBridge, readFrameData } from "./frame.ts";
export type { FrameAction, FrameBridge, FrameHostHandlers, FrameHostState } from "./frame.ts";

export const HEADLESS_SDK_VERSION = "1.0.0";

export const EIS_VERBS = [
  "inspect_project_lock",
  "discover_offers",
  "inspect_action_space",
  "read_ledger_statement",
  "reserve_allocation",
  "request_quote",
  "commit_agreement",
  "propose_amendment",
  "accept_amendment",
  "submit_attestation",
  "record_meter_reading",
  "close_billing_period",
  "approve_mandate_action",
  "reconcile_effect",
] as const;

export type EisVerb = (typeof EIS_VERBS)[number];

export type HeadlessTransport = (
  path: string,
  body?: unknown,
  method?: string,
  headers?: Record<string, string>,
) => Promise<unknown>;

export interface AuthSession {
  tenant: string;
  /** Act for this principal: needs a merchant `bearerToken`. A customer always acts as their own principal. */
  principalId?: string;
  role?: string;
  /** Merchant credential. */
  bearerToken?: string;
  /** Session of the signed-in customer, for `surfaceMode: "storefront"`. */
  customerToken?: string;
}

export interface ActionSpaceEntry {
  actionId: string;
  verb: string;
  title: string;
  description: string;
  obligationNodeKey?: string | null;
  modelLockId?: string | null;
  portId?: unknown;
  mcpToolName: string;
  inputSchema: Record<string, unknown>;
  riskLevel: string;
  requiresConfirmation: boolean;
  requiresMandateApproval: boolean;
  permitted: boolean;
  executable: boolean;
  denialReason?: string | null;
  defaults: Record<string, unknown>;
  expectedReceiptFields: string[];
}

/** One refused action that another person can approve once; every party is named by reference. */
export interface MandateApproval {
  mandateId: string;
  holderPrincipalId: string;
  verb: string;
  subject: string;
  amountMinor: number;
  unit: string;
  approvalDigest: string;
  state: "requested" | "approved";
  expiresAtEpochSecs: number;
  approverPrincipalId?: string;
  canApprove: boolean;
}

export interface ActionSpaceReport {
  tenant: string;
  /** The principal these actions are for. */
  actor: string;
  agreementId?: string | null;
  projectLockDigest: string;
  actions: ActionSpaceEntry[];
  blockedActions: ActionSpaceEntry[];
  approvals: MandateApproval[];
  evaluators: Array<Record<string, unknown>>;
  mcpTools: Array<Record<string, unknown>>;
}

export interface OperationReceipt {
  operation: string;
  revision: number;
  tenant: string;
  actor: string;
  idempotencyKey: string;
  affectedIds: string[];
  events: string[];
  externalStatus?: string | null;
  nextActions: string[];
  result: Record<string, unknown>;
}

export type HeadlessPhase = "idle" | "pending" | "optimistic" | "settled" | "error";

export interface HeadlessSnapshot {
  phase: HeadlessPhase;
  actionSpace: ActionSpaceReport | null;
  lastReceipt: OperationReceipt | null;
  error: string | null;
}

const FORBIDDEN_CLIENT_KEYS = new Set([
  "secret",
  "secrets",
  "webhookSecret",
  "apiKey",
  "privateKey",
  "password",
  "priceOverrideMinor",
  "forceTotalMinor",
]);

function assertSafeClientPayload(args: Record<string, unknown>): void {
  for (const key of Object.keys(args)) {
    if (FORBIDDEN_CLIENT_KEYS.has(key)) {
      throw new Error(`@veyndo/headless refused unsafe client field "${key}"`);
    }
  }
}

export function createHeadlessClient(config: {
  transport: HeadlessTransport;
  session: AuthSession;
  surfaceMode?: "merchant" | "storefront";
}) {
  let state: HeadlessSnapshot = {
    phase: "idle",
    actionSpace: null,
    lastReceipt: null,
    error: null,
  };
  const listeners = new Set<(snap: HeadlessSnapshot) => void>();

  const emit = (patch: Partial<HeadlessSnapshot>) => {
    state = { ...state, ...patch };
    for (const listener of listeners) {
      listener(state);
    }
  };

  const sessionHeaders = (): Record<string, string> => {
    const h: Record<string, string> = { "x-tenant": config.session.tenant };
    if (config.session.principalId) h["x-principal-id"] = config.session.principalId;
    if (config.session.bearerToken) h.Authorization = `Bearer ${config.session.bearerToken}`;
    if (config.session.customerToken) h["x-customer-token"] = config.session.customerToken;
    return h;
  };

  const isStorefront = config.surfaceMode === "storefront";
  const prefix = isStorefront ? "/store-api/commerce/eis" : "/api/merchant/commerce/eis";

  return {
    getSnapshot(): HeadlessSnapshot {
      return state;
    },

    subscribe(listener: (snap: HeadlessSnapshot) => void): () => void {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },

    async inspectActionSpace(opts?: { agreementId?: string; principalId?: string; role?: string }): Promise<ActionSpaceReport> {
      emit({ phase: "pending", error: null });
      const params = new URLSearchParams();
      if (opts?.agreementId) params.set("agreementId", opts.agreementId);
      const pid = opts?.principalId ?? config.session.principalId;
      if (pid) params.set("principalId", pid);
      if (opts?.role ?? config.session.role) params.set("role", String(opts?.role ?? config.session.role));
      const qs = params.toString();
      try {
        const res = (await config.transport(
          `${prefix}/action-space${qs ? `?${qs}` : ""}`,
          undefined,
          "GET",
          sessionHeaders(),
        )) as ActionSpaceReport;
        emit({ phase: "settled", actionSpace: res, error: null });
        return res;
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        emit({ phase: "error", error: msg });
        throw err;
      }
    },

    async queryVerb(verb: EisVerb, args: Record<string, unknown> = {}): Promise<OperationReceipt> {
      assertSafeClientPayload(args);
      if (isStorefront) {
        return this.executeVerb(verb, args);
      }
      emit({ phase: "pending", error: null });
      try {
        const receipt = (await config.transport(
          `${prefix}/query`,
          {
            verb,
            args,
            principalId: config.session.principalId,
            role: config.session.role,
          },
          "POST",
          sessionHeaders(),
        )) as OperationReceipt;
        emit({ phase: "settled", lastReceipt: receipt, error: null });
        return receipt;
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        emit({ phase: "error", error: msg });
        throw err;
      }
    },

    async executeVerb(
      verb: string,
      args: Record<string, unknown> = {},
      idempotencyKey?: string,
    ): Promise<OperationReceipt> {
      assertSafeClientPayload(args);
      const idem =
        idempotencyKey ??
        `hl-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`;
      emit({ phase: "optimistic", error: null });
      try {
        const receipt = (await config.transport(
          `${prefix}/execute`,
          {
            verb,
            args,
            idempotencyKey: idem,
            principalId: config.session.principalId,
            role: config.session.role,
          },
          "POST",
          sessionHeaders(),
        )) as OperationReceipt;
        emit({ phase: "settled", lastReceipt: receipt, error: null });
        return receipt;
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        emit({ phase: "error", error: msg });
        throw err;
      }
    },

    async discoverAndExecute(
      selector: string,
      args: Record<string, unknown> = {},
      opts?: { agreementId?: string; idempotencyKey?: string },
    ): Promise<OperationReceipt> {
      const space = await this.inspectActionSpace({ agreementId: opts?.agreementId });
      const entry = space.actions.find(
        (a) => a.actionId === selector || a.mcpToolName === selector || a.verb === selector,
      );
      if (!entry) {
        const blocked = space.blockedActions.find(
          (a) => a.actionId === selector || a.mcpToolName === selector || a.verb === selector,
        );
        throw new Error(
          blocked
            ? blocked.denialReason ?? `Action "${selector}" is blocked`
            : `Action "${selector}" not found in ActionSpace`,
        );
      }
      if (!entry.permitted || !entry.executable) {
        throw new Error(entry.denialReason ?? `Action "${selector}" not permitted`);
      }
      const merged = { ...(entry.defaults ?? {}), ...args };
      const targetVerb = entry.mcpToolName.startsWith("eis.port.") ? entry.mcpToolName : entry.verb;
      return this.executeVerb(targetVerb, merged, opts?.idempotencyKey);
    },

    async fetchActiveExperience(surface: "storefront" | "admin" | "embed" = "storefront"): Promise<Record<string, unknown>> {
      const endpoint = isStorefront
        ? `/store-api/commerce/glass/active?surface=${encodeURIComponent(surface)}`
        : `/api/merchant/commerce/glass/active?surface=${encodeURIComponent(surface)}`;
      return (await config.transport(endpoint, undefined, "GET", sessionHeaders())) as Record<string, unknown>;
    },
  };
}
