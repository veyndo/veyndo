# admin/intelligence

The **Shop intelligence** area: sources, product evidence, observations, goals, experiments and the boundaries for AI. Curated relationships and observed behavior stay distinguishable. Visitor insights live in [`behavior/`](behavior/README.md).

Files and their individual responsibilities are listed in [the generated source inventory](../../../../../docs/module-inventory.md). Each file starts with its contract summary.

## Modules

- [`ExternalKnowledge.tsx`](ExternalKnowledge.tsx): Private connected-app evidence browser shows active-source provenance without exposing it to shoppers.
- [`KnowledgeExplorer.tsx`](KnowledgeExplorer.tsx): Product-centred evidence inspector reads canonical facts and graph relationships beyond overview sampling.
- [`KnowledgeFacts.tsx`](KnowledgeFacts.tsx): Canonical catalogue facts shown alongside graph evidence; prices and inventory come from current product state.
- [`KnowledgeOverview.tsx`](KnowledgeOverview.tsx): Whole-shop knowledge census, operational next steps and provenance activity; examples never masquerade as learned facts.
- [`KnowledgePreview.tsx`](KnowledgePreview.tsx): No-model evidence preview makes customer/private retrieval boundaries and missing facts inspectable.
- [`KnowledgeSources.tsx`](KnowledgeSources.tsx): Searchable cursor source library, guarded lifecycle decisions and single-language source editing.
- [`KnowledgeView.tsx`](KnowledgeView.tsx): Unified knowledge workspace connects sources, product evidence, observations and no-model retrieval previews.
- [`MemoryView.tsx`](MemoryView.tsx): Durable co-purchase evidence and revision-bound merchant decisions, with simulation labels and explicit confirmation.
- [`SourceEditor.tsx`](SourceEditor.tsx): Single-language source editor with inherited fields, product lookup and private-first API/file ingestion.
- [`knowledge-types.ts`](knowledge-types.ts): Typed knowledge read models preserve source ownership, revisions, sampling and privacy boundaries.
- [`KnowledgeNavigation.tsx`](KnowledgeNavigation.tsx): Grouped navigation of the area, with a selector at narrow widths.
- [`KnowledgeDomains.tsx`](KnowledgeDomains.tsx): The four knowledge domains with their sources, searchable passages and last change.
- [`MerchantSourceIntake.tsx`](MerchantSourceIntake.tsx): The source editor opened from the conversation.
- [`EvidenceReview.tsx`](EvidenceReview.tsx): Review of claims bound to the current document.
- [`GoalPanel.tsx`](GoalPanel.tsx), [`GoalTerms.tsx`](GoalTerms.tsx): Goals with measure, limits, budget and deadline, and their terms in plain words.
- [`ExperimentStudio.tsx`](ExperimentStudio.tsx), [`ExperimentAutomation.tsx`](ExperimentAutomation.tsx), [`ExperimentResult.tsx`](ExperimentResult.tsx): Experiments, the counted signal a suggestion rests on, and the result with sample, interval, limits and assumptions.
- [`GuardrailSettings.tsx`](GuardrailSettings.tsx), [`GuardrailProductSearch.tsx`](GuardrailProductSearch.tsx), [`GuardrailProductCard.tsx`](GuardrailProductCard.tsx): The price boundaries of **AI boundaries**, with bounded product lookup.
- [`AutopilotToday.tsx`](AutopilotToday.tsx): Level per area, daily limits and what ran today; read only.
- [`SovereignAI.tsx`](SovereignAI.tsx): Whether sovereign AI mode is on and which host each model route uses; read only.

## Studio registration

[`studio-extension.ts`](studio-extension.ts) declares this area's Studio routes and slot contributions for [the registry](../../../../../frontend/src/admin/shell/registry/README.md); [`KnowledgeRoute.tsx`](KnowledgeRoute.tsx) adapts the Studio context to the area's views.

## Styles

- [`knowledge-evidence.css`](knowledge-evidence.css): Product evidence, retrieval excerpts, observed pairs and responsive knowledge layouts.
- [`guardrails.css`](guardrails.css): Native pricing policy workbench: merchant units, bounded product lookup and shared Studio tokens.
- [`behavior.css`](behavior.css): Consent-bound insights use the existing Studio tokens and a responsive, inspectable visual hierarchy.
- [`knowledge.css`](knowledge.css): Unified knowledge workspace: evidence-first hierarchy, accessible cards and theme-aware responsive layouts.
- [`knowledge-sources.css`](knowledge-sources.css): Knowledge source library/editor layouts: single-language forms and lifecycle controls.
- [`autopilot.css`](autopilot.css): Autopilot summary: level per area, daily meters and today's autonomous price changes.
- [`sovereign.css`](sovereign.css): Sovereign AI report: mode state and one row per model route.

## Verification

Run `npm run build`, `npm test`, `npm run test:coverage` and `npm run architecture` from `frontend/`. Coverage includes untested source files; a module in this folder is not automatically fully tested. See the root [testing guide](../../../../../docs/testing.md) for backend integration and coverage limits.

`experiment-types.ts` and `experiment-format.ts` hold what the server answers and how
amounts and shares are written. `guardrail-model.ts` only checks editor structure;
the server admits prices and autonomy. Revision and permission failures stay visible.
See [the user workflow](../../../../../docs/knowledge-workspace.md#control-ai-price-changes)
and [cognitive commerce](../../../../../docs/cognitive-commerce.md) for the tested scope.
