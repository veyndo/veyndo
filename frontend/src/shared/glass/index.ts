/** Public interface of shared/glass: LLM-free ControlledWorkspaceRenderer and TrustedHostShell. */
export { ControlledWorkspaceRenderer } from "./ControlledWorkspaceRenderer";
export {
  derivePatternsFromTasks,
  PATTERN_IDS,
  PatternSurfaceRenderer,
  type UniversalPatternId,
} from "./PatternSurfaceRenderer";
export { TrustedHostShell, type StudioProposal } from "./TrustedHostShell";
