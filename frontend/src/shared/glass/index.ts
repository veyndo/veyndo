/** Public interface of shared/glass: LLM-free ControlledWorkspaceRenderer and TrustedHostShell. */
export { ControlledWorkspaceRenderer } from "./ControlledWorkspaceRenderer";
export {
  derivePatternsFromTasks,
  PATTERN_IDS,
  type DerivedPatterns,
  type UniversalPatternId,
} from "./pattern-catalog";
export { PatternSurfaceRenderer } from "./PatternSurfaceRenderer";
export type { ActionOutcome } from "./pattern-view";
export { TrustedHostShell, type StudioProposal } from "./TrustedHostShell";
