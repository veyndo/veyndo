/** Thin headless EIS v1 client for host/storefront/embed surfaces (wraps strictly the 14 EIS verbs, ActionSpace, OperationReceipts, auth headers, and minor-unit display formatting; zero pricing/availability math or secrets). */
import type { JsonValue } from "./generated/operations/value";
import { withQuery, type ApiPath } from "./routes";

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

export type HeadlessRequest = (
  path: ApiPath,
  body?: unknown,
  method?: string,
) => Promise<unknown>;

export interface HeadlessActionEntry {
  actionId: string;
  verb: string;
  title: string;
  description: string;
  obligationNodeKey?: string | null;
  modelLockId?: string | null;
  portId?: JsonValue | null;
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
export interface HeadlessApproval {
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
  /** Whether the reader may approve it; its holder never may. */
  canApprove?: boolean;
}

/** The approval a refused action waits for, when the rejection names one. */
export function neededApproval(error: unknown): HeadlessApproval | null {
  const approval = (error as { approval?: HeadlessApproval } | null)?.approval;
  return approval?.approvalDigest ? approval : null;
}

export interface HeadlessActionSpace {
  tenant: string;
  /** The principal these actions are for. */
  actor: string;
  agreementId?: string | null;
  projectLockDigest: string;
  actions: HeadlessActionEntry[];
  blockedActions: HeadlessActionEntry[];
  /** Requests of the reader and those the reader may approve. */
  approvals: HeadlessApproval[];
  evaluators: Array<Record<string, unknown>>;
  mcpTools: Array<Record<string, unknown>>;
}

export interface HeadlessOperationReceipt {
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

/** Currencies whose minor unit is not a hundredth, as the server counts them (`minor_digits` of the kernel). */
const MINOR_DIGITS: Record<number, string> = {
  0: "BIF CLP DJF GNF JPY KMF KRW PYG RWF UGX UYI VND VUV XAF XOF XPF",
  3: "BHD IQD JOD KWD LYD OMR TND",
  4: "CLF UYW",
};

/** The digits between the minor and the major unit of a currency, as the server counts them. */
export function minorUnitDigits(currency: string): number {
  const code = currency.trim().toUpperCase();
  const digits = Object.entries(MINOR_DIGITS).find(([, codes]) =>
    codes.split(" ").includes(code),
  );
  return digits ? Number(digits[0]) : 2;
}

/** Amounts follow the decimals of their currency (JPY 0, KWD 3); other units, including kWh and day, are plain numbers. */
export function formatMinorUnits(
  amountMinor: number,
  unit: string,
  locale = "en-US",
): string {
  const safeMinor = Number.isFinite(amountMinor) ? Math.trunc(amountMinor) : 0;
  const currency = unit.trim().toUpperCase();
  if (!Intl.supportedValuesOf("currency").includes(currency)) {
    return `${safeMinor} ${unit}`;
  }
  const digits = minorUnitDigits(currency);
  return new Intl.NumberFormat(locale, {
    style: "currency",
    currency,
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  }).format(safeMinor / 10 ** digits);
}

export function createHeadlessEisBridge(
  request: HeadlessRequest,
  basePath:
    | "/api/merchant/commerce/eis"
    | "/store-api/commerce/eis" = "/api/merchant/commerce/eis",
) {
  return {
    async inspectActionSpace(opts?: {
      agreementId?: string;
      principalId?: string;
      role?: string;
    }): Promise<HeadlessActionSpace> {
      const q = new URLSearchParams();
      if (opts?.agreementId) q.set("agreementId", opts.agreementId);
      if (opts?.principalId) q.set("principalId", opts.principalId);
      if (opts?.role) q.set("role", opts.role);
      return (await request(
        withQuery(`${basePath}/action-space`, q),
        undefined,
        "GET",
      )) as HeadlessActionSpace;
    },

    async queryVerb(
      verb: string,
      args: Record<string, unknown> = {},
      principalId?: string,
    ): Promise<HeadlessOperationReceipt> {
      return (await request(
        basePath === "/api/merchant/commerce/eis"
          ? `${basePath}/query`
          : `${basePath}/execute`,
        { verb, args, principalId },
        "POST",
      )) as HeadlessOperationReceipt;
    },

    async executeVerb(
      verb: string,
      args: Record<string, unknown> = {},
      opts?: { principalId?: string; role?: string; idempotencyKey?: string },
    ): Promise<HeadlessOperationReceipt> {
      const idempotencyKey =
        opts?.idempotencyKey ??
        `hl-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`;
      return (await request(
        `${basePath}/execute`,
        {
          verb,
          args,
          idempotencyKey,
          principalId: opts?.principalId,
          role: opts?.role,
        },
        "POST",
      )) as HeadlessOperationReceipt;
    },
  };
}
