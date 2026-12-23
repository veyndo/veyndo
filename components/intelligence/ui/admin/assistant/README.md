# admin/assistant

Merchant conversation rendering, reviewed change proposals and model connection settings.

Files and their individual responsibilities are listed in [the generated source inventory](../../../../../docs/module-inventory.md). Each file starts with its contract summary.

`WorkspaceCopilot.tsx` presents the same scoped conversation as a persistent right sidebar, including staging and selected entity/app references. `useCopilotDock` owns scoped visibility. `copilot-navigation` admits only current-rights native destinations; the server independently checks domain/PII rights and owning-tenant records. Opening help or selecting a question starter does not call a model; merchant submission and approval remain explicit.

## Modules

- Assistant replies use the [shared Markdown renderer](../../../../../frontend/src/shared/content/AssistantMarkdown.tsx).
- [`WorkspaceCopilot.tsx`](WorkspaceCopilot.tsx) and [`useCopilotDock.ts`](useCopilotDock.ts): the assistant sidebar and its visibility.
- [`CopilotNavigation.tsx`](CopilotNavigation.tsx) and [`copilot-navigation.ts`](copilot-navigation.ts): suggested Studio destinations and their admission.
- [`NeedVerdict.tsx`](NeedVerdict.tsx): how a need is answered, why, what it cost and the button of its next step; [`need-verdict-model.ts`](need-verdict-model.ts) reads the stored verdict and [`need-verdict-i18n.ts`](need-verdict-i18n.ts) holds its words.
- [`DevelopmentProgress.tsx`](DevelopmentProgress.tsx): what the build of a run is doing, where its version opens in App Studio and how a released one is taken back.
- [`SettingsDialog.tsx`](SettingsDialog.tsx): the model connection settings of the conversation.

## Studio registration

[`studio-extension.ts`](studio-extension.ts) declares this area's Studio routes and slot contributions for [the registry](../../../../../frontend/src/admin/shell/registry/README.md).

## Verification

Run `npm run build`, `npm test`, `npm run test:coverage` and `npm run architecture` from `frontend/`. Coverage includes untested source files; a module in this folder is not automatically fully tested. See the root [testing guide](../../../../../docs/testing.md) for backend integration and coverage limits.
