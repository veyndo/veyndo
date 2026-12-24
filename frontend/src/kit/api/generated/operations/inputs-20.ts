/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
import type { JsonValue } from "./value";
export interface Inputs20 {
  "b2b.company": {
    cartRevision?: number;
    companyId?: string;
    customerId?: string;
    data?: JsonValue;
    id?: string;
    lines?: Array<{ quantity: number; sku: string }>;
    message?: string;
    parentId?: string | null;
    productIds?: Array<string>;
    purchaseOrder?: string;
    revision?: number;
    state?: "approved" | "rejected";
    unitId?: string;
  };
  "b2b.company.save": {
    cartRevision?: number;
    companyId?: string;
    customerId?: string;
    data?: JsonValue;
    id?: string;
    lines?: Array<{ quantity: number; sku: string }>;
    message?: string;
    parentId?: string | null;
    productIds?: Array<string>;
    purchaseOrder?: string;
    revision?: number;
    state?: "approved" | "rejected";
    unitId?: string;
  };
  "b2b.unit.save": {
    cartRevision?: number;
    companyId?: string;
    customerId?: string;
    data?: JsonValue;
    id?: string;
    lines?: Array<{ quantity: number; sku: string }>;
    message?: string;
    parentId?: string | null;
    productIds?: Array<string>;
    purchaseOrder?: string;
    revision?: number;
    state?: "approved" | "rejected";
    unitId?: string;
  };
  "b2b.member.save": {
    cartRevision?: number;
    companyId?: string;
    customerId?: string;
    data?: JsonValue;
    id?: string;
    lines?: Array<{ quantity: number; sku: string }>;
    message?: string;
    parentId?: string | null;
    productIds?: Array<string>;
    purchaseOrder?: string;
    revision?: number;
    state?: "approved" | "rejected";
    unitId?: string;
  };
  "b2b.contexts": {
    cartRevision?: number;
    companyId?: string;
    customerId?: string;
    data?: JsonValue;
    id?: string;
    lines?: Array<{ quantity: number; sku: string }>;
    message?: string;
    parentId?: string | null;
    productIds?: Array<string>;
    purchaseOrder?: string;
    revision?: number;
    state?: "approved" | "rejected";
    unitId?: string;
  };
  "b2b.select": {
    cartRevision?: number;
    companyId?: string;
    customerId?: string;
    data?: JsonValue;
    id?: string;
    lines?: Array<{ quantity: number; sku: string }>;
    message?: string;
    parentId?: string | null;
    productIds?: Array<string>;
    purchaseOrder?: string;
    revision?: number;
    state?: "approved" | "rejected";
    unitId?: string;
  };
  "b2b.approval.request": {
    cartRevision?: number;
    companyId?: string;
    customerId?: string;
    data?: JsonValue;
    id?: string;
    lines?: Array<{ quantity: number; sku: string }>;
    message?: string;
    parentId?: string | null;
    productIds?: Array<string>;
    purchaseOrder?: string;
    revision?: number;
    state?: "approved" | "rejected";
    unitId?: string;
  };
  "b2b.approvals": {
    cartRevision?: number;
    companyId?: string;
    customerId?: string;
    data?: JsonValue;
    id?: string;
    lines?: Array<{ quantity: number; sku: string }>;
    message?: string;
    parentId?: string | null;
    productIds?: Array<string>;
    purchaseOrder?: string;
    revision?: number;
    state?: "approved" | "rejected";
    unitId?: string;
  };
  "b2b.approval.decide": {
    cartRevision?: number;
    companyId?: string;
    customerId?: string;
    data?: JsonValue;
    id?: string;
    lines?: Array<{ quantity: number; sku: string }>;
    message?: string;
    parentId?: string | null;
    productIds?: Array<string>;
    purchaseOrder?: string;
    revision?: number;
    state?: "approved" | "rejected";
    unitId?: string;
  };
  "automation.compare_history": {
    condition: JsonValue;
    flowId: string;
    limit: number;
    revision: number;
    ruleId: string;
  };
  "automation.validate_flow": { data: JsonValue; id: string; revision: number };
  "commerce.models.compile": {
    bindApps?: Array<{ app: string; version?: string }>;
    composeProfiles?: Array<
      {
        billingPeriods?: Record<
          string,
          "day" | "week" | "month" | "quarter" | "year"
        >;
        id: string;
        products?: Record<string, string>;
        resources?: Array<
          { lineId: string; resourceKey: string } & Record<string, JsonValue>
        >;
        tariffs?: Record<
          string,
          {
            baseMinor?: number;
            capMinor?: number;
            currency?: string;
            includedUnits?: number;
            minorPerUnit: number;
            taxBasis?: "net" | "gross";
            unit: string;
          }
        >;
        version: string;
      } & Record<string, JsonValue>
    >;
    definitions: Array<JsonValue>;
    previewOnly?: boolean;
    relations?: Array<{
      compensationPolicy?: "cascade" | "terminate" | "keep";
      condition?: "started" | "returned" | "damaged" | "fulfilled";
      from: string;
      kind:
        | "depends_on"
        | "parallel"
        | "alternative"
        | "conditional"
        | "shared_resource"
        | "shared_settlement"
        | "compensates_with"
        | "temporal_coupling";
      offsetSecs?: number;
      resourceKey?: string;
      settlementGroup?: string;
      shares?: Array<{ partyId: string; role: string; shareBps: number }>;
      temporalAnchor?: "after_start" | "after_completion" | "before_end";
      to: string;
    }>;
    reviewedDigest?: string;
    rootId: string;
    translations?: Record<
      string,
      { description?: string | null; name?: string | null }
    >;
    versionReq?: string;
  } & Record<string, JsonValue>;
}
