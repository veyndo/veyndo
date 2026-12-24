/** One shop as its endpoints answer it: offers, products, capacity, agreements, ledger, usage and an action space, for the interface patterns. */
import type { HeadlessActionEntry, HeadlessApproval } from "../../src/kit/api";

export const NOW = new Date(2026, 11, 22, 10, 0, 0).getTime() / 1000;
const day = (offset: number, hour = 0) =>
  new Date(2026, 11, 22 + offset, hour).getTime() / 1000;
export const KERNEL_ID = "37ecf677-f841-4a1f-b4cc-1e698944ced2";
export const ORDER_ID = "e9a4a1fc15c14ec3b0652224b9371ff1";

const hire = {
  id: "machine-hire",
  version: "1.0.0",
  title: "Excavator hire",
  source: "custom",
  parameters: {
    priceProducts: { "rental:asset-loan": "bag" },
    slots: [
      {
        id: "one",
        label: "First",
        startsAt: day(1, 8),
        endsAt: day(1, 16),
        capacity: 3,
      },
      {
        id: "two",
        label: "Second",
        startsAt: day(3, 8),
        endsAt: day(3, 16),
        capacity: 3,
      },
    ],
  },
  offerPlan: {
    profileId: "machine-hire",
    profileVersion: "1.0.0",
    authority: "declared_model",
    requiresCatalogProduct: false,
    lines: [
      {
        lineId: "rental:asset-loan",
        commitment: "loan_and_return",
        charge: "once",
        resourceType: "capacity_window",
        resourceKey: "Bagger 7",
        requiresSlot: true,
      },
    ],
  },
};
const power = {
  id: "usage-plan",
  version: "1.0.0",
  title: "Power by the hour",
  source: "custom",
  offerPlan: {
    profileId: "usage-plan",
    profileVersion: "1.0.0",
    authority: "declared_model",
    requiresCatalogProduct: false,
    lines: [
      {
        lineId: "usage-billing:usage-meter",
        commitment: "meter_usage",
        charge: "usage",
        resourceType: "meter",
        tariff: {
          baseMinor: 500,
          currency: "EUR",
          includedUnits: 100,
          minorPerUnit: 5,
          taxBasis: "gross",
          unit: "kWh",
        },
      },
    ],
  },
};
const unused = { ...power, id: "saas", title: "Not active", source: "builtin" };

const page = (kind: string, elements: object[], total = elements.length) => ({
  kind,
  total,
  elements,
  nextCursor: null,
  orderNumbers: { [ORDER_ID]: "10042" },
});
const position = (minor: number, taxMinor: number) => ({
  key: "rental:asset-loan",
  taxBps: 1900,
  amount: {
    quantity: 1,
    unitMinor: minor,
    totalMinor: minor,
    taxMinor,
  },
});
const terms = (minor: number, taxMinor: number, seq: number) => ({
  seq,
  terms: {
    currency: { code: "EUR", minorDigits: 2 },
    positions: [position(minor, taxMinor)],
    taxBasis: "gross",
  },
});

/** Every answer by its path; a request for anything else fails the test. */
export const answers: Record<string, unknown> = {
  "GET /store-api/commerce/models": { models: [hire, power, unused] },
  "GET /api/merchant/commerce/models/active": { models: [] },
  "POST /store-api/product": {
    elements: [
      {
        id: "bag",
        name: "Excavator 7",
        price: 169,
        currency: "EUR",
        tax_rate: 19,
      },
      {
        id: "bag-l",
        name: "Excavator 9",
        price: 189,
        currency: "EUR",
        tax_rate: 19,
      },
    ],
  },
  "GET /store-api/product/bag": {
    product: { id: "bag", name: "Excavator 7", price: 169, currency: "EUR" },
    currencyContext: { code: "EUR" },
    variants: [
      {
        id: "bag",
        name: "Excavator 7",
        options: { size: "s" },
        extra: { optionLabels: { size: "Small" } },
        price: 169,
        stock: 4,
      },
      {
        id: "bag-l",
        name: "Excavator 9",
        options: { size: "l" },
        extra: { optionLabels: { size: "Large" } },
        price: 189,
        stock: 0,
      },
    ],
    calculatedPrices: [
      { quantity: 1, price: { unitPrice: 169 }, discountPercent: 0 },
      { quantity: 5, price: { unitPrice: 152.1 }, discountPercent: 10 },
    ],
  },
  "GET /api/merchant/commerce/records/pools?limit=12": page("pools", [
    { resourceKey: "Bagger 7", totalCapacity: 3, unit: "device" },
  ]),
  "GET /store-api/commerce/capacity/Bagger%207": {
    pool: { totalCapacity: 3, unit: "device" },
    allocations: [
      { startsAt: day(0, 8), endsAt: day(0, 18), quantity: 1 },
      { startsAt: day(1, 8), endsAt: day(1, 16), quantity: 2 },
    ],
  },
  "GET /api/merchant/commerce/records/reservations?limit=100": page(
    "reservations",
    [
      {
        id: "alloc-1",
        resourceKey: "Bagger 7",
        orderId: ORDER_ID,
        startsAt: day(1, 8),
        endsAt: day(1, 16),
        quantity: 2,
        state: "committed",
      },
    ],
  ),
  "GET /api/merchant/commerce/records/rentals?limit=100": page("rentals", [
    {
      id: "rent-1",
      resourceKey: "Bagger 7",
      orderId: ORDER_ID,
      state: "handed_over",
      depositMinor: 25000,
      currency: "EUR",
      startsAt: day(1, 8),
      dueAt: day(1, 16),
    },
  ]),
  "GET /api/merchant/commerce/records/agreements?limit=100": page(
    "agreements",
    [
      {
        agreementId: `agr_${ORDER_ID}`,
        modelId: "machine-hire",
        modelVersion: "1.0.0",
        status: "open",
        openObligations: 2,
        orderId: ORDER_ID,
        ready: ["handover"],
      },
      {
        agreementId: "meter-1",
        modelId: "usage-plan",
        modelVersion: "1.0.0",
        status: "open",
        openObligations: 1,
        orderId: null,
        ready: [],
      },
      {
        agreementId: "old",
        modelId: "machine-hire",
        modelVersion: "0.9.0",
        status: "settled",
        openObligations: 0,
        orderId: null,
        ready: [],
      },
    ],
  ),
  [`GET /api/merchant/commerce/agreements/${KERNEL_ID}`]: {
    agreementId: `agr_${ORDER_ID}`,
    orderId: ORDER_ID,
    kernelProjection: {
      agreement: {
        id: KERNEL_ID,
        offerId: "offer:machine-hire@1.0.0",
        modelLockId: "machine-hire@1.0.0",
        state: "active",
        revision: 4,
        parties: ["merchant", "customer:7"],
      },
      obligations: [
        [
          "ob-1",
          {
            nodeKey: "deposit",
            state: "satisfied",
            typeUri: "veyndo:rental:deposit.hold",
          },
        ],
        [
          "ob-2",
          {
            nodeKey: "handover",
            state: "ready",
            typeUri: "veyndo:rental:handover",
          },
        ],
        [
          "ob-3",
          {
            nodeKey: "return",
            state: "pending",
            typeUri: "veyndo:rental:return",
          },
        ],
        [
          "ob-4",
          { nodeKey: "gone", state: "cancelled", typeUri: "veyndo:usage:bill" },
        ],
      ],
      edges: [
        { fromNode: "ob-1", toNode: "ob-2" },
        { fromNode: "ob-2", toNode: "ob-3" },
      ],
      attestations: [
        {
          id: "att-1",
          attestationType: "rental.deposit_held",
          obligationId: "ob-1",
          attesterPrincipalId: "@self",
          recordedAt: "2026-12-21T09:00:00Z",
        },
      ],
      agreed: {
        dueDates: { return: day(1, 16) },
        terms: [terms(16900, 2698, 0), terms(15900, 2539, 1)],
      },
    },
  },
  [`GET /api/merchant/orders/${ORDER_ID}`]: {
    id: ORDER_ID,
    revision: 6,
    activity: [
      {
        id: 1,
        kind: "transition",
        actor: "system",
        data: { kind: "payment", state: "paid" },
        createdAt: "2026-12-21T08:00:00Z",
      },
      {
        id: 2,
        kind: "note",
        actor: "account-ada",
        actorName: "Ada",
        data: { text: "Bring the trailer" },
        createdAt: "2026-12-21T10:00:00Z",
      },
    ],
  },
  "GET /api/merchant/commerce/records/usage?limit=100": page("usage", [
    {
      subscriptionId: "meter-1",
      periodKey: "2026-12",
      totalUnits: 150,
      meterUnit: "kWh",
      includedUnits: 100,
      totalMinor: 750,
      currency: "EUR",
      state: "rated",
    },
    {
      subscriptionId: "meter-1",
      periodKey: "2026-11",
      totalUnits: 60,
      meterUnit: "kWh",
      includedUnits: 100,
      totalMinor: null,
      currency: null,
      state: "open",
    },
  ]),
  "GET /api/merchant/commerce/overview": {
    totals: {
      agreements: 12,
      entitlements: 0,
      pools: 1,
      rentals: 4,
      reservations: 7,
      splits: 2,
      usage: 9,
    },
  },
  "POST /api/merchant/commerce/eis/query": {
    result: {
      accounts: [
        {
          id: "a1",
          accountKind: "receivable",
          holderRef: "customer:7",
          balanceMinor: 16900,
          unit: "EUR",
        },
        {
          id: "a2",
          accountKind: "payable",
          holderRef: "partner",
          balanceMinor: -9000,
          unit: "EUR",
        },
      ],
      transactions: [
        {
          id: "tx-1",
          description: "Order 10042 receivable",
          entries: [
            { side: "debit", amountMinor: 16900, unit: "EUR" },
            { side: "credit", amountMinor: 14202, unit: "EUR" },
            { side: "credit", amountMinor: 2698, unit: "EUR" },
          ],
        },
      ],
    },
  },
};

const action = (
  over: Partial<HeadlessActionEntry> & { actionId: string; verb: string },
): HeadlessActionEntry => ({
  title: over.verb,
  description: "",
  mcpToolName: `eis.${over.verb}`,
  inputSchema: {},
  riskLevel: "low",
  requiresConfirmation: false,
  requiresMandateApproval: false,
  permitted: true,
  executable: true,
  defaults: {},
  expectedReceiptFields: [],
  ...over,
});

export const actions: HeadlessActionEntry[] = [
  action({
    actionId: "discover_offers",
    verb: "discover_offers",
    riskLevel: "read",
  }),
  action({
    actionId: "reserve_allocation",
    verb: "reserve_allocation",
    inputSchema: {
      properties: {
        poolId: { type: "string", enum: ["pool:Bagger 7", "pool:Crane"] },
        quantity: { type: "integer" },
        slotStartSecs: { type: ["integer", "null"] },
        slotEndSecs: { type: ["integer", "null"] },
        ttlSeconds: { type: "integer" },
      },
      required: ["poolId", "quantity", "ttlSeconds"],
    },
    defaults: { poolId: "pool:Bagger 7", quantity: 1, ttlSeconds: 300 },
  }),
  action({
    actionId: "request_quote:offer:machine-hire@1.0.0@v1",
    verb: "request_quote",
    modelLockId: "machine-hire@1.0.0",
    inputSchema: {
      properties: {
        offerId: { const: "offer:machine-hire@1.0.0", type: "string" },
        valuationPortId: {
          type: "string",
          enum: ["eval.linear@1.0.0", "veyndo.order.valuation@1.0.0"],
        },
        valuationInput: {
          type: "object",
          required: ["selectionKey", "unitMinor", "quantity", "currency"],
          properties: {
            quantity: { type: "integer" },
            unitMinor: { type: "integer" },
          },
        },
      },
      required: ["offerId", "valuationInput"],
    },
    defaults: {
      offerId: "offer:machine-hire@1.0.0",
      offerVersion: 1,
      valuationPortId: "eval.linear@1.0.0",
      // The model states no price: its products have one.
      valuationInput: {
        currency: "EUR",
        quantity: 1,
        selectionKey: "offer:machine-hire@1.0.0",
        taxBps: 0,
        usageUnits: 0,
      },
    },
  }),
  action({
    actionId: "commit_agreement",
    verb: "commit_agreement",
    riskLevel: "financial",
    inputSchema: {
      properties: {
        quoteId: { type: "string" },
        skipInitialLedger: { type: ["boolean", "null"] },
      },
      required: ["quoteId"],
    },
  }),
  action({
    actionId: "submit_attestation:ob-2",
    verb: "submit_attestation",
    obligationNodeKey: "handover",
    inputSchema: {
      properties: { proofDigest: { type: "string" } },
      required: [
        "agreementId",
        "obligationId",
        "attestationType",
        "proofDigest",
      ],
    },
    defaults: {
      agreementId: KERNEL_ID,
      obligationId: "ob-2",
      attestationType: "handover",
    },
  }),
  action({
    actionId: `close_billing_period:${KERNEL_ID}`,
    verb: "close_billing_period",
    inputSchema: { required: ["agreementId", "periodKey"] },
    defaults: { agreementId: KERNEL_ID, periodKey: "2026-12" },
  }),
  action({
    actionId: `propose_amendment:${KERNEL_ID}`,
    verb: "propose_amendment",
    inputSchema: { required: ["agreementId", "reason"] },
    defaults: { agreementId: KERNEL_ID },
  }),
  action({
    actionId: "accept_amendment:am-1",
    verb: "accept_amendment",
    inputSchema: {
      required: ["agreementId", "amendmentId", "proposalDigest"],
    },
    defaults: {
      agreementId: KERNEL_ID,
      amendmentId: "am-1",
      proposalDigest: "f".repeat(64),
    },
  }),
  action({
    actionId: "approve_mandate_action:digest-1",
    verb: "approve_mandate_action",
    defaults: { mandateId: "m-buyer", approvalDigest: "digest-1" },
  }),
];

export const approvals: HeadlessApproval[] = [
  {
    mandateId: "m-buyer",
    holderPrincipalId: "buyer-agent",
    verb: "commit_agreement",
    subject: "q-9",
    amountMinor: 120000,
    unit: "EUR",
    approvalDigest: "digest-1",
    state: "requested",
    expiresAtEpochSecs: NOW + 3600,
    canApprove: true,
  },
];

export const quoteReceipt = {
  quote: {
    id: "q-1",
    offerId: "offer:machine-hire@1.0.0",
    currency: "EUR",
    totalMinor: 33800,
    expiresAtEpochSecs: NOW + 900,
    valuationOutput: {
      totalMinor: 33800,
      taxMinor: 0,
      lines: [
        {
          lineId: "base",
          quantity: 2,
          unitMinor: 16900,
          totalMinor: 33800,
          unit: "EUR",
        },
      ],
    },
  },
};
