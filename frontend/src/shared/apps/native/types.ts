/** The versioned Manifest is the shared intermediate representation for visual and agent edits. */
import type { ConfigurationContract } from "../configuration-types";
export type Text = Record<string, string>;
export type Field = {
  name: string;
  label: Text;
  kind:
    | "string"
    | "integer"
    | "boolean"
    | "json"
    | "date"
    | "datetime"
    | "money"
    | "decimal"
    | "image"
    | "file"
    | "richtext"
    | "relations";
  translatable?: boolean;
  required?: boolean;
  indexed?: boolean;
  unique?: boolean;
  validation?: Record<string, unknown>;
  references?: string | null;
  coreReference?:
    | "product"
    | "customer"
    | "order"
    | "b2bCompany"
    | "b2bUnit"
    | "salesChannel"
    | null;
  choices?: { value: string; label: Text }[];
};
export type Entity = {
  extends?: {
    version: 1;
    object: "product" | "customer" | "order" | "company";
    field: string;
  };
  name: string;
  label: Text;
  fields: Field[];
  publicRead: boolean;
  workflow?: {
    field: string;
    initial: string;
    transitions: { from: string; to: string }[];
    immutableFields?: string[];
  };
};
export type Block = {
  id: string;
  kind:
    | "text"
    | "table"
    | "cards"
    | "form"
    | "button"
    | "textbox"
    | "combobox"
    | "checkbox"
    | "datepicker"
    | "image"
    | "frame"
    | "tabs"
    | "kpi"
    | "chart";
  title: Text;
  text?: Text;
  entity?: string | null;
  readAction?: string | null;
  writeAction?: string | null;
  geometry?: { x: number; y: number; w: number; h: number };
  visible?: boolean;
  enabled?: boolean;
  tabOrder?: number;
  inlineEdit?: boolean;
  tooltip?: Text;
  dataField?: string;
  childBlocks?: string[];
  handlers?: { click?: Statement[]; change?: Statement[] };
  contextBinding?: {
    field: string;
    key: "productId" | "customerId" | "orderId" | "companyId" | "unitId";
  } | null;
};
export type NativeView = {
  id: string;
  layout: "stack" | "grid" | "form";
  blocks: Block[];
};
export type Surface = {
  id: string;
  location: string;
  label: Text;
  uiPath: string;
  actions: string[];
  permission?: string;
};
export type Action = {
  name: string;
  description: string;
  handler: string;
  entity?: string;
  public: boolean;
  inputSchema: Record<string, unknown>;
  outputSchema?: Record<string, unknown>;
  flowAllowed?: boolean;
  mcp?: boolean | null;
  readOnly?: boolean;
  permission?: string;
  requiredPermissions?: string[];
};
export type NativeLifecycle = {
  version: 1;
  object: "order" | "quote";
  states: { id: string; label: Text }[];
  transitions: {
    id: string;
    from: string;
    to: string;
    label: Text;
    replaces?: string;
    requiredPermissions?: string[];
    guards?: string[];
  }[];
};
export type Manifest = {
  lifecycles?: NativeLifecycle[];
  id: string;
  version: string;
  coreApi: string;
  runtime: string;
  name: Text;
  category?: string;
  /** SPDX expression. */
  license?: string;
  /** The published release this package was made from. */
  origin?: { publisher: string; name: string; version: string; digest: string };
  presentation?: { icon?: string; cover?: string; description?: Text };
  paymentProvider?: {
    apiVersion: "1";
    methods: {
      id: string;
      name: Text;
      currencies: string[];
      countries: string[];
      capabilities: string[];
      checkout: "redirect" | "embedded" | "terminal";
      intent: "capture" | "authorize";
    }[];
  };
  commerceHooks?: {
    source: string;
    hooks: ("price" | "shipping" | "discount" | "validation")[];
    records?: { entity: string; id: string }[];
    /** The readable source the component was built from in the locked container. */
    program?: { language: "typescript"; source: string };
  };
  /** Price rules the host registers for this shop while the app is active. */
  priceRules?: {
    name: string;
    version: string;
    label: Text;
    source: string;
    unitSchema?: Record<string, unknown>;
    examples: {
      id: string;
      label: Text;
      input: {
        selectionKey: string;
        unitMinor: number;
        quantity: number;
        usageUnits: number;
        taxBps: number;
        currency: string;
      };
      expected: {
        accepted: boolean;
        totalMinor: number;
        taxMinor: number;
        reasonCode: string;
      };
    }[];
  }[];
  distribution?: {
    publisher: string;
    keyId: string;
    signature: string;
    channel: "stable" | "beta" | "development";
    dependencies?: { app: string; publisher: string; version: string }[];
  };
  settings?: {
    key: string;
    label: Text;
    kind: "string" | "secret" | "boolean" | "integer";
    required: boolean;
  }[];
  configuration?: ConfigurationContract;
  capability?: {
    version: 1;
    intent: Text;
    assumptions: Text[];
    examples: {
      id: string;
      label: Text;
      hook: "price" | "discount" | "shipping" | "validation";
      snapshot: {
        subtotal: { minor: number; currency: string; scale: number };
        [key: string]: unknown;
      };
      context: Record<string, unknown>;
      expected: {
        adjustment: { minor: number; currency: string; scale: number };
        accepted: boolean;
        reasonCode: string;
      };
    }[];
  };
  permissions: string[];
  events?: string[];
  eventFilters?: {
    event: string;
    equals: Record<string, string | number | boolean | null>;
  }[];
  eventDelivery?: { url?: string; batchSize: number };
  schedules?: {
    id: string;
    cron: string;
    action: string;
    input: Record<string, unknown>;
    enabled: boolean;
  }[];
  webhooks?: { id: string; action: string }[];
  schemaMigrations?: {
    fromVersion: string;
    steps: Record<string, unknown>[];
  }[];
  entities: Entity[];
  slots: { location: string; component: string; label: Text }[];
  actions?: Action[];
  views?: NativeView[];
  surfaces?: Surface[];
  apiRoutes?: { path: string; method: string; scope: string; action: string }[];
  intelligence?: {
    description: Text;
    tools: string[];
    entities: string[];
    ontology?: {
      entity: string;
      nodeType: string;
      label: Text;
      fields: string[];
      relations?: Record<string, string>;
    }[];
  };
  [key: string]: unknown;
};
export type NativePayload = {
  tenant?: string;
  assetActions?: Partial<
    Record<"assets" | "asset_preview" | "asset_upload", string>
  >;
  lookupActions?: Record<string, string>;
  view: NativeView;
  entities: Entity[];
  navigation?: Record<string, string>;
};
export type AppRecord = {
  id: string;
  revision: number;
  [key: string]: unknown;
};

/** Typed, loop-free UI instructions shared by the visual designer and coding agents. */
export type Expression =
  | { kind: "literal"; value: unknown }
  | { kind: "value"; block: string; field?: string }
  | { kind: "record"; block: string }
  | { kind: "object"; fields: Record<string, Expression> };
export type Statement =
  | { op: "set"; target: string; value: Expression }
  | {
      op: "if";
      left: Expression;
      compare: "eq" | "ne" | "gt" | "ge" | "lt" | "le";
      right: Expression;
      then: Statement[];
      otherwise?: Statement[];
    }
  | { op: "call"; action: string; input: Expression }
  | { op: "msgBox"; text: Text }
  | { op: "navigate"; view: string }
  | { op: "refresh"; target: string }
  | { op: "validate"; target: string };
export const controlKinds = [
  "button",
  "textbox",
  "combobox",
  "checkbox",
  "datepicker",
  "image",
  "frame",
  "tabs",
  "kpi",
  "chart",
] as const;
export function isDataBlock(kind: Block["kind"]) {
  return !["text", "button", "frame", "tabs"].includes(kind);
}
