/** The server's answers about app and native capabilities, their overlaps and the system index. The Rust owner exports real answers as test fixtures. */
import type {
  Action,
  Manifest,
} from "../../../../../frontend/src/shared/apps/native/types";
import type { SharedEntry } from "./sharing/sharing-model";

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
/** How far an entry is from being used in this shop. */
export type Availability = "native" | "active" | "inactive" | "installable";
export type ServiceState = "configured" | "unapproved" | "missing";
export type IndexedModule = {
  name: string;
  id: string;
  version: string;
  kind: ModuleKind;
  availability: Availability;
  /** Its name by language, as the module or package states it. */
  title: Record<string, string>;
  /** What a bundled package is for, by language. */
  purpose?: Record<string, string>;
  license?: string;
  /** `verified`: the publisher signed the package, or the server ships exactly this content. */
  origin?: {
    publisher: string;
    name: string;
    version: string;
    digest: string;
    verified: boolean;
  };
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
  /** What other shops of the installation offer; with a need, those that meet it, best first. */
  shared: SharedEntry[];
  services: {
    id: string;
    module: string;
    state: ServiceState;
    digestPinned: boolean;
  }[];
  duplicates: Overlap[];
  admitted: string[];
};
