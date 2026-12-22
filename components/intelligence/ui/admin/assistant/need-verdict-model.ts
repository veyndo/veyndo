/** How a merchant need ended, as the server admitted it, and what a run spent: typed for every Studio card that shows it. */
type VerdictKind = "use" | "combine" | "install" | "reuse" | "build" | "refuse";
export type VerdictEntry = {
  /** A module (`orders`, `app.slack`), an operation or an offer of another shop (`shared.…`) of the system index. */
  id: string;
  availability: "native" | "active" | "inactive" | "installable" | "shared";
  /** The words of another shop for what it offers. */
  title?: string;
  app?: string;
  view?: string;
};
/** The one step the server names; every kind leads to an existing Studio place. */
export type NextStep =
  | { kind: "review" | "workspace" | "none" }
  | { kind: "open"; view: string }
  | { kind: "install" | "activate" | "develop"; app: string }
  | { kind: "reuse"; capability: string };
export type Verdict = {
  kind: VerdictKind;
  /** Model text: shown as such, never followed. */
  reason: string;
  entries: VerdictEntry[];
  refusal?:
    "notPossible" | "missingRight" | "unsafe" | "unclear" | "outOfScope";
  work?: { app: string; brief: string };
  nextStep: NextStep;
  derived: boolean;
};
export type RunCost = {
  modelCalls: number;
  inputTokens: number;
  outputTokens: number;
  models: string[];
};
/** The development part of a run: what it builds and how that ended. */
export type Development = {
  app: string;
  environment: string;
  outcome?: "build" | "exists" | "notPossible";
  buildId?: string;
  version?: string;
  entry?: string;
  reason?: string;
  failedAttempts: number;
  revertedAt?: string;
};
/** The answer of taking a released result back. */
export type TakenBack = {
  reverted: string[];
  skipped: { app?: string; reason: string }[];
  /** The version that runs again; absent when the app was switched off. */
  restoredVersion?: string;
};
/** Opens an area by its address, where that area reads one of its own records from it. */
export function rememberTarget(
  key: "app" | "build" | "capability",
  value: string,
) {
  const url = new URL(location.href);
  url.searchParams.set(key, value);
  history.replaceState(null, "", url);
}
