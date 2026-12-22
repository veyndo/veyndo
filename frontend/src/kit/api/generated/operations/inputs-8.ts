/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
import type { JsonValue } from "./value";
export interface Inputs8 {
  "merchant.media.caption": {
    alt?: string;
    caption?: string;
    context: string;
    imageUrl?: string;
    locale: string;
  };
  "merchant.run.create": {
    approve?: boolean;
    id?: string;
    inference?: {
      model?: string | null;
      provider: "platform" | "ollama" | "openai" | "anthropic";
    };
    instruction: string;
    requestId?: string;
    revision?: number;
    workspaceContext?: {
      selected?: {
        id: string;
        kind:
          | "product"
          | "order"
          | "customer"
          | "company"
          | "app"
          | "page"
          | "flow";
      };
      view:
        | "assistant"
        | "workspace"
        | "setup"
        | "overview"
        | "knowledge"
        | "agents"
        | "commerce"
        | "design"
        | "productData"
        | "products"
        | "orders"
        | "customers"
        | "b2b"
        | "pos"
        | "storyfronts"
        | "channels"
        | "automation"
        | "apps"
        | "developers"
        | "environments"
        | "users";
    };
  };
  "merchant.run.status": {
    approve?: boolean;
    id: string;
    inference?: {
      model?: string | null;
      provider: "platform" | "ollama" | "openai" | "anthropic";
    };
    instruction?: string;
    requestId?: string;
    revision?: number;
    workspaceContext?: {
      selected?: {
        id: string;
        kind:
          | "product"
          | "order"
          | "customer"
          | "company"
          | "app"
          | "page"
          | "flow";
      };
      view:
        | "assistant"
        | "workspace"
        | "setup"
        | "overview"
        | "knowledge"
        | "agents"
        | "commerce"
        | "design"
        | "productData"
        | "products"
        | "orders"
        | "customers"
        | "b2b"
        | "pos"
        | "storyfronts"
        | "channels"
        | "automation"
        | "apps"
        | "developers"
        | "environments"
        | "users";
    };
  };
  "merchant.run.explain": {
    approve?: boolean;
    id: string;
    inference?: {
      model?: string | null;
      provider: "platform" | "ollama" | "openai" | "anthropic";
    };
    instruction?: string;
    requestId?: string;
    revision?: number;
    workspaceContext?: {
      selected?: {
        id: string;
        kind:
          | "product"
          | "order"
          | "customer"
          | "company"
          | "app"
          | "page"
          | "flow";
      };
      view:
        | "assistant"
        | "workspace"
        | "setup"
        | "overview"
        | "knowledge"
        | "agents"
        | "commerce"
        | "design"
        | "productData"
        | "products"
        | "orders"
        | "customers"
        | "b2b"
        | "pos"
        | "storyfronts"
        | "channels"
        | "automation"
        | "apps"
        | "developers"
        | "environments"
        | "users";
    };
  };
  "merchant.run.pause": {
    approve: boolean;
    id: string;
    inference?: {
      model?: string | null;
      provider: "platform" | "ollama" | "openai" | "anthropic";
    };
    instruction?: string;
    requestId?: string;
    revision: number;
    workspaceContext?: {
      selected?: {
        id: string;
        kind:
          | "product"
          | "order"
          | "customer"
          | "company"
          | "app"
          | "page"
          | "flow";
      };
      view:
        | "assistant"
        | "workspace"
        | "setup"
        | "overview"
        | "knowledge"
        | "agents"
        | "commerce"
        | "design"
        | "productData"
        | "products"
        | "orders"
        | "customers"
        | "b2b"
        | "pos"
        | "storyfronts"
        | "channels"
        | "automation"
        | "apps"
        | "developers"
        | "environments"
        | "users";
    };
  };
  "merchant.run.cancel": {
    approve: boolean;
    id: string;
    inference?: {
      model?: string | null;
      provider: "platform" | "ollama" | "openai" | "anthropic";
    };
    instruction?: string;
    requestId?: string;
    revision: number;
    workspaceContext?: {
      selected?: {
        id: string;
        kind:
          | "product"
          | "order"
          | "customer"
          | "company"
          | "app"
          | "page"
          | "flow";
      };
      view:
        | "assistant"
        | "workspace"
        | "setup"
        | "overview"
        | "knowledge"
        | "agents"
        | "commerce"
        | "design"
        | "productData"
        | "products"
        | "orders"
        | "customers"
        | "b2b"
        | "pos"
        | "storyfronts"
        | "channels"
        | "automation"
        | "apps"
        | "developers"
        | "environments"
        | "users";
    };
  };
  "merchant.run.resume": {
    approve: boolean;
    id: string;
    inference?: {
      model?: string | null;
      provider: "platform" | "ollama" | "openai" | "anthropic";
    };
    instruction?: string;
    requestId?: string;
    revision: number;
    workspaceContext?: {
      selected?: {
        id: string;
        kind:
          | "product"
          | "order"
          | "customer"
          | "company"
          | "app"
          | "page"
          | "flow";
      };
      view:
        | "assistant"
        | "workspace"
        | "setup"
        | "overview"
        | "knowledge"
        | "agents"
        | "commerce"
        | "design"
        | "productData"
        | "products"
        | "orders"
        | "customers"
        | "b2b"
        | "pos"
        | "storyfronts"
        | "channels"
        | "automation"
        | "apps"
        | "developers"
        | "environments"
        | "users";
    };
  };
  "merchant.scenario.create": {
    inference?: {
      model?: string | null;
      provider: "platform" | "ollama" | "openai" | "anthropic";
    };
    instruction: string;
    profiles: Array<{
      budgetMinor: number;
      country: string;
      goal: string;
      id: string;
      locale: string;
      name: string;
      role?: "customer";
    }>;
    requestId: string;
    sourceTaskId?: string;
    title: string;
  };
  "merchant.scenario.business": {
    aiCallLimit?: number;
    business: "rental" | "marketplace" | "supply";
    decision: "rules" | "model";
    inference?: {
      model?: string | null;
      provider: "platform" | "ollama" | "openai" | "anthropic";
    };
    instruction?: string;
    requestId: string;
    roles: Array<
      | "customer"
      | "merchant"
      | "employee"
      | "accounting"
      | "partner"
      | "supplier"
      | "procurement"
    >;
    seconds: number;
    seed: number;
    stepLimit: number;
    title: string;
  };
  "merchant.scenario.stop": { id: string };
  "merchant.scenario.status": { id: string };
  "merchant.scenario.list": JsonValue;
  "merchant.scenario.readiness": JsonValue;
  "merchant.scenario.stock": { approve: boolean; quantity: number };
}
