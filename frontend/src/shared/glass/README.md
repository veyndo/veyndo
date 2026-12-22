# shared/glass

Model-agnostic Ring-3 components over the 14 universal EIS v1 verbs:

- `headlessBridge.ts`: wraps `@veyndo/headless` in the host application transport without leaking secrets or pricing math.
- `ControlledWorkspaceRenderer.tsx`: deterministic, LLM-free operator surface rendering any model's `ActionSpace`, Obligation DAG, conserved multi-unit Ledger, and Mandate approvals.
- `MandateQueue.tsx`: the refused actions that wait for another person, with the button only for people who may approve them.
- `TrustedHostShell.tsx`: immutable host boundary for tenant switching, mandate approval, CAS `promote`/`rollback`, and isolated `<iframe sandbox="allow-scripts allow-forms">` execution via scoped `postMessage`.
