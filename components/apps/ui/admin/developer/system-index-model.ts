/** The server's answers about app and native capabilities, their overlaps and the system index. The Rust owner exports real answers as test fixtures. */
import type {
  Action,
  Manifest,
} from "../../../../../frontend/src/shared/apps/native/types";

/** The parts of a capability contract the Studio shows; the rest is passed back unread. */
export type Contract = {
  id: string;
  version: string;
  providerId: string;
  function: string;
  permissions: string[];
  transitions: { action: string; requiresApproval: boolean }[];
  [key: string]: unknown;
};
export type CapabilityReport = {
  appId: string;
  version: string;
  substrate: string;
  active: boolean;
  contracts: Contract[];
  unmappedGaps: string[];
};
export type OverlapReason =
  | "providedPort"
  | "storefrontPlacement"
  | "commerceHook"
  | "paymentMethod"
  | "apiRoute"
  | "callContract"
  | "nativeOperation";
export type Overlap = {
  reason: OverlapReason;
  subject: string;
  participants: { module: string; id: string; active: boolean }[];
};
export type Inventory = {
  apps: CapabilityReport[];
  duplicates: Overlap[];
  totalContracts: number;
  totalGaps: number;
};
/** A contract applied to the draft: the action, and the draft as the installation compiler accepts it. */
export type Projected = { action: Action; manifest: Manifest };
export type Merged = Projected & {
  preservedFields: string[];
  conflicts: { field: string; draft: unknown; contract: unknown }[];
};

export type ModuleKind = "native" | "local" | "app";
export type ServiceState = "configured" | "unapproved" | "missing";
export type IndexedModule = {
  name: string;
  id: string;
  version: string;
  kind: ModuleKind;
  active: boolean;
  unresolved?: string;
  bindings: Record<string, string>;
  ports: string[];
  routes: string[];
  tables: string[];
  events: string[];
  operations: {
    name: string;
    available: boolean;
    requiresApproval: boolean;
    permissions: string[];
    requires: string[];
  }[];
};
export type SystemIndexPage = {
  digest: string;
  totalModules: number;
  modules: IndexedModule[];
  services: {
    id: string;
    module: string;
    state: ServiceState;
    digestPinned: boolean;
  }[];
  duplicates: Overlap[];
  admitted: string[];
};
