/** The server's answers about native modules: summaries, one full contract, its test and handed-in descriptors. */
export type CheckKind = "operation" | "route" | "table" | "capability";
export type DescriptorState = "installed" | "not_installed";
export type NativeModule = {
  name: string;
  version: string;
  contractHash: string;
  sourceHash: string;
  title: Record<string, string> | null;
  operations: number;
};
export type Descriptor = {
  module: string;
  state: DescriptorState;
  sourceHash: string;
  createdAt: string;
};
export type NativeModules = {
  modules: NativeModule[];
  descriptors: Descriptor[];
};
export type ContractTest = {
  passed: boolean;
  /** Public addresses the test says nothing about. */
  notObserved: string[];
  observed: {
    check: CheckKind;
    subject: string;
    passed: boolean;
    detail: string;
  }[];
};
/** A coding agent hands in the entry itself or the request it was told to send. */
export function handedIn(module: string, value: unknown) {
  const sent = value as { module?: string; descriptor?: unknown } | null;
  return sent && typeof sent === "object" && sent.descriptor
    ? { module: sent.module ?? module, descriptor: sent.descriptor }
    : { module, descriptor: value };
}
