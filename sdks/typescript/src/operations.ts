/** Typed task transport for the trusted host. Generated from the canonical operation catalogue. */
import type { ToolInputs, ToolName, ToolOutputs } from "./tools.ts";

export type OperationInputs = ToolInputs;
export type OperationOutputs = ToolOutputs;
export type OperationName = keyof typeof requiredOutput & ToolName & keyof ToolOutputs;
export type OperationResult<T> =
  | { status: "ok"; data: T; nextState: string; receiptId?: string }
  | { status: "requiresApproval" | "needsInput" | "awaitingExternal" | "conflict" | "rejected"; code: string };

const requiredOutput = {
  "merchant.products": ["elements", "hasMore", "limit"],
  "catalog.search": ["currencyContext", "elements", "hasMore", "limit", "locale"],
  "commerce.capacity.pool.save": ["resourceKey", "totalCapacity", "unit"],
  "commerce.capacity.reserve": ["endsAt", "id", "quantity", "resourceKey", "startsAt", "state"],
  "commerce.capacity.release": ["id", "released"],
  "commerce.metering.record": ["acceptedAsNew", "externalEventId", "periodTotalUnits", "subscriptionId"],
  "commerce.metering.rate": ["currency", "periodKey", "rated", "subscriptionId", "tariffVersion", "totalUnits"],
  "merchant.delivery.split": ["deliveries", "id", "revision"],
  "checkout.select": ["id", "lineItems", "price", "revision", "status"],
  "cart.create": ["id", "lineItems", "price", "revision", "status"],
  "cart.replace": ["id", "lineItems", "price", "revision", "status"],
  "cart.quote": ["id", "lineItems", "price", "revision", "status"],
  "checkout.complete": ["id", "orderNumber"],
  "commerce.offers.list": ["offers"],
  "commerce.offers.request": ["digest", "expiresAt", "quoteId", "terms"],
  "commerce.quotes.confirm": ["agreementId", "quoteDigest", "quoteId", "records", "terms"],
  "commerce.quotes.receipt": ["agreementId", "quoteDigest", "quoteId", "records", "terms"],
  "commerce.offers.publish": ["digest", "offerId", "offerVersion"],
  "commerce.offers.quote": ["digest", "expiresAt", "quoteId", "terms"],
  "commerce.quotes.accept": ["agreementId", "quoteDigest", "quoteId", "records", "terms"],
  "commerce.models.compile": ["digest", "entries", "rootId", "rootVersion"],
  "commerce.agreements.bind": ["agreementId", "compiledDigest", "modelId", "modelVersion", "openObligations", "revision", "status"],
  "commerce.agreements.settle": ["agreementId", "compiledDigest", "modelId", "modelVersion", "openObligations", "revision", "status"],
  "commerce.entitlements.grant": ["holderId", "id", "orderId", "revision", "state", "subjectId", "usedCount"],
  "commerce.entitlements.transition": ["holderId", "id", "orderId", "revision", "state", "subjectId", "usedCount"],
  "commerce.rentals.create": ["depositCapturedMinor", "depositMinor", "id", "orderId", "resourceKey", "revision", "state"],
  "commerce.rentals.transition": ["capacityReleased", "rental"],
  "commerce.reconcile": ["nextActions", "openBalanceMinor", "openObligations", "settled"],
  "commerce.splits.record": ["currency", "currencyScale", "grossMinor", "orderId", "refundedMinor", "releasedParties", "revision", "shares"],
  "commerce.splits.release": ["orderId", "partyId", "releasedMinor"],
  "commerce.splits.refund": ["orderId", "parts", "refundMinor"],
  "automation.catalog": ["actions", "conditions", "events", "sourceActions", "sourceConditions"],
  "automation.validate_flow": ["revision", "saved", "valid"],
  "merchant.operations.list": ["flowActions", "operations", "ucpCapabilities", "version"],
  "merchant.operations.check": ["approvalRequired", "executable", "steps"],
  "commerce.tasks.plan": ["channel", "missingBindings", "profileId", "profileVersion", "tasks"],
  "commerce.tools.discover": ["query", "tools"],
  "merchant.project.resolve": ["currentAdmission", "installationPerformed", "resolution", "runtimeReadiness"],
} as const;

export function isOperation(name: string): name is OperationName {
  return Object.hasOwn(requiredOutput, name);
}

/** Send once. A failed response can follow a committed effect and must never trigger automatic replay. */
export async function invokeOperation<N extends OperationName>(
  transport: (name: string, args: unknown) => Promise<unknown>,
  name: N,
  args: OperationInputs[N],
): Promise<OperationResult<OperationOutputs[N]>> {
  if (!isOperation(name)) throw new TypeError("Unknown operation");
  const reply = await transport(name, args);
  if (!reply || typeof reply !== "object" || !("status" in reply)) throw new TypeError("Invalid task result");
  if (reply.status === "ok") {
    if (!("data" in reply) || !reply.data || typeof reply.data !== "object" || Array.isArray(reply.data)
        || requiredOutput[name].some((field) => !Object.hasOwn(reply.data as object, field))
        || !("nextState" in reply) || typeof reply.nextState !== "string" || !reply.nextState
        || ("receiptId" in reply && typeof reply.receiptId !== "string")) throw new TypeError("Invalid task output");
  } else if (typeof reply.status !== "string" ||
      !["requiresApproval", "needsInput", "awaitingExternal", "conflict", "rejected"].includes(reply.status)
      || !("code" in reply) || typeof reply.code !== "string" || !reply.code) {
    throw new TypeError("Invalid task outcome");
  }
  return reply as OperationResult<OperationOutputs[N]>;
}
