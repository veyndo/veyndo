/** studio types: Studio layout, session/workspace controller, authenticated transport and lazy workspace navigation. */
export type Product = {
  id: string;
  name: string;
  description: string;
  category: string;
  media?: { id: string; url: string; view: string }[];
  price: number;
  extra?: { priceCurrency?: string };
  stock: number;
  revision: number;
  tax_rate: number;
  min_purchase: number;
  purchase_steps: number;
  max_purchase?: number;
  advanced_prices: {
    rule_id: string;
    quantity_start: number;
    quantity_end: number | null;
    discount: number;
  }[];
};
export type Graph = {
  engine?: string;
  documents?: {
    product_id: string;
    document_id: string;
    title: string;
    source: string;
  }[];
  needs: {
    product_id: string;
    need: string;
    source: string;
    confidence: number;
  }[];
  pairs: { left: string; right: string; source: string }[];
};
export type Overview = {
  tenant: string;
  locale: string;
  dataMode: string;
  productCurrency?: string;
  products: Product[];
  productsPagination: {
    nextCursor: string | null;
    hasMore: boolean;
    limit: number;
  };
  summary: {
    orders: number;
    ordersToday: number;
    revenue: number | null;
    revenueByCurrency?: { currency: string; amount: string }[];
    revenueCurrency?: string | null;
    pendingPlans: number;
    appliedPlans: number;
  };
  orders: {
    id: string;
    number: string;
    total: number;
    currency?: string;
    time: string;
    channel: string;
    payment: string;
  }[];
  timeline: {
    day: string;
    orders: number;
    revenue: number | null;
    currency?: string;
  }[];
  knowledge: {
    graph: Graph;
    indexedProducts: number;
    lastIndexed: string | null;
  };
  learning: {
    timeline: { day: string; views: number; rewarded: number }[];
    variants: {
      variant: string;
      views: number;
      purchases: number;
      estimate: number;
    }[];
  };
  activity: { kind: string; time: string; id: string }[];
  channels: {
    channel: string;
    calls: number;
    httpFailures: number;
    lastSeen: string;
  }[];
  connections: {
    localMCPConfig?: object;
    chatgptAccountLinked: boolean;
    claudeAccountLinked: boolean;
    localMCP: boolean;
    ucpCheckout: boolean;
    remoteOAuth: boolean;
  };
  capabilities: string[];
};
export type Preview = {
  appViews?: import("../../shared/apps/ConversationAppViews").ConversationAppView[];
  model: string;
  inference: string;
  locale?: string;
  catalogBefore: Product[];
  proposal: {
    navigation?:
      | import("../../../../components/intelligence/ui/admin/assistant/copilot-navigation").CopilotNavigation
      | null;
    view?: {
      entity: "orders" | "customers" | "products";
      criteria: Record<string, string | boolean>;
      components?: import("../../shared/grid/workspace-view").WorkspaceComponent[];
    } | null;
    /** A list to keep, described in a sentence; the member checks and saves it. */
    saved_view?:
      | import("../../../../components/studio/ui/admin/views/view-model").DescribedView
      | null;
    /** The admitted view as the server's validated A2UI document of the native workspace controls. */
    view_document?: unknown;
    operations?: { name: string; label: string; arguments_json: string }[];
    summary: string;
    rationale?: string | null;
    translation?: string | null;
    translation_products?: string[] | null;
    app_action?: { app: string; action: string; arguments_json: string } | null;
    changes: {
      product_id: string;
      price?: number | null;
      stock?: number | null;
    }[];
    experience?: { mode: string; headline: string } | null;
  };
  verifiedFacts?: {
    orderCount: number;
    learningSignals?: { variant: string; views: number; purchases: number }[];
  };
  knowledge?: Graph;
  simulation?:
    | import("../../../../components/studio/ui/admin/proposals/proposal-simulation-model").Simulation
    | null;
  explanation?:
    | import("../../../../components/studio/ui/admin/proposals/proposal-simulation-model").Explanation
    | null;
  /** How the need ended; a question without work to do has none. */
  verdict?:
    | import("../../../../components/intelligence/ui/admin/assistant/need-verdict-model").Verdict
    | null;
  /** What this planning turn spent on models. */
  cost?:
    | import("../../../../components/intelligence/ui/admin/assistant/need-verdict-model").RunCost
    | null;
};
export type Message = {
  id: number;
  role: string;
  content: string;
  applied: boolean;
  data: { error?: boolean; taskId?: string; runId?: string; preview?: Preview };
};
export type Provider = {
  id: string;
  name: string;
  model: string;
  configured: boolean;
};
/** Studio's request function: only catalogued paths compile (`ApiRequestFn`). */
export type { ApiRequestFn as RequestFn } from "../../shared/api/types";

export type StudioNotice = {
  key:
    | "indexed"
    | "approvedAction"
    | "acceptedWork"
    | "copied"
    | "workspacePinned";
  count?: number;
};
