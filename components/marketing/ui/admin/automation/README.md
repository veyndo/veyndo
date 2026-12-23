# components/marketing/ui/admin/automation

Ownership, executable contracts and explicit migration boundaries are described in [the automation guide](../../../../../docs/automation.md). Each module owns one responsibility; HTTP and MCP delegate to the same tenant-bound operations.

- [AgreementField.tsx](AgreementField.tsx): One question about the agreement behind an order, with the operators and values of its kind.
- [agreement-i18n.ts](agreement-i18n.ts): EN/DE/FR/ES names of the triggers and fields about agreements, obligations, rentals and usage.
- [AutomationDefinitions.tsx](AutomationDefinitions.tsx): Searchable definitions with explicit editing, active state and revisions.
- [AutomationDelete.tsx](AutomationDelete.tsx): Shared dependency inspection and confirmation; failures stay visible, server mutations carry the expected revision.
- [PromotionSchedule.tsx](PromotionSchedule.tsx): Campaign timing, priority and exclusivity without a second API schema.
- [lifecycle-i18n.ts](lifecycle-i18n.ts): EN/DE/FR/ES vocabulary for start processes and safe configuration lifecycle.
- [AutomationEditor.tsx](AutomationEditor.tsx): AutomationEditor: focused form view with explicit typed inputs and callbacks.
- [AutomationView.tsx](AutomationView.tsx): Typed merchant rule/campaign/flow/channel forms with exact JSON available for advanced review.
- [CustomFieldCondition.tsx](CustomFieldCondition.tsx): Typed custom field conditions support text, numeric, Boolean and date values using original field payload names.
- [FlowActionFields.tsx](FlowActionFields.tsx): Focused source action forms expose only supported native parameters; app service dispatch stays in the app gateway.
- [FlowBuilder.tsx](FlowBuilder.tsx): Graphical event → condition tree → action pipeline, including installed app actions.
- [FlowCanvas.tsx](FlowCanvas.tsx): Branching flow canvas edits the actual server graph, including true/false edges, reusable actions and durable delays.
- [FlowExecution.tsx](FlowExecution.tsx): Actual persisted execution traces show branch decisions, confirmed steps and the scheduled continuation.
- [FlowInputs.tsx](FlowInputs.tsx): Schema-derived flow parameters; runtime-bound event fields are intentionally supplied by the server.
- [FlowTopology.tsx](FlowTopology.tsx): Readable connected overview of the persisted graph; selecting a node opens its matching editor card.
- [JsonField.tsx](JsonField.tsx): JSON editing retains incomplete input and invalidates the actual payload instead of silently saving the last valid value.
- [RuleBuilder.tsx](RuleBuilder.tsx): Visual recursive rule tree: AND/OR/NOT groups, typed facts and editable leaf conditions.
- [ShopInputs.tsx](ShopInputs.tsx): The named inputs of the open rule or flow with their values in this shop.
- [ShopValue.tsx](ShopValue.tsx): Fields that show a named input by its name and replace it as a whole.
- [shop-inputs.ts](shop-inputs.ts): Reads `input:<kind>:<name>` and finds the inputs of a definition.
- [shop-inputs-i18n.ts](shop-inputs-i18n.ts): EN/DE/FR/ES names of the kinds of shop-specific values.
- [SourceRuleFields.tsx](SourceRuleFields.tsx): Original metadata drives typed condition inputs, including nested source scopes; unsupported runtimes stay visibly disabled.
- [automation-types.ts](automation-types.ts): Automation editor contracts and supported language codes.
- [pipeline-types.ts](pipeline-types.ts): Stable graph data mirrors the Rust pipeline contract, with explicit true/false edges and persistent node identifiers.
- [source-rules.ts](source-rules.ts): Convert source condition nodes for the graphical editor without losing original payload fields.

[Full source inventory](../../../../../docs/module-inventory.md) lists every module. Listings are not a claim of complete test coverage.

## Studio registration

[`studio-extension.ts`](studio-extension.ts) declares this area's Studio routes and slot contributions for [the registry](../../../../../frontend/src/admin/shell/registry/README.md); [`AutomationRoute.tsx`](AutomationRoute.tsx) adapt the Studio context to the area's views.

## Styles

Handwritten area styles moved from `admin/styles` (unchanged rules; rebuilding on `kit/ui` follows).

- [`automation.css`](automation.css): Actual graph nodes and original rule forms use the Studio theme and independent responsive columns.
- [`automation-lifecycle.css`](automation-lifecycle.css): Configuration workspace: readable definitions, clear selection and contextual actions.
