# App Studio

A visual workbench over the **same versioned Manifest** consumed by the Rust runtime, HTTP APIs and coding-agent imports. The browser compiles data bindings into existing authorized actions; the Rust server validates every installed package independently.

- `DeveloperWorkspace.tsx`: the tabs **Developers** offers: app, API, components, system and shared work; App Studio keeps its state while switching.
- `DeveloperView.tsx`: App Studio with its sections, one content-language scope and sandbox selection.
- `app-model.ts`: pure schema edits, action binding, dependency cleanup and bounded undo/redo.
- `AppCanvas.tsx`: accessible click-to-add/select/order/remove components.
- `AppInspector.tsx`: app/view/block properties with inherited translations.
- `AppDataEditor.tsx`: typed managed data fields and public-read settings.
- `AppConnections.tsx`: HTTP routes, AI grounding/tools and Flow Builder opt-in.
- `AppCanvasAgent.tsx`, `AppAgentPanel.tsx`: the agent dock beside the canvas; current-manifest prompting, Codex/Claude task export, authoritative schema download and agent JSON round-trip.
- `useAppStudio.ts`: immutable build lifecycle and exact saved-snapshot checks.
- `useAppProposal.ts`: origin of the open draft, proposals merged with a person's edits, conflict choices and merging again.
- `app-proposal.ts`, `AppProposalReview.tsx`, `AppSourceDiff.tsx`: complete comparison of two definitions and changed source lines; open decisions and readable values come from `frontend/src/shared/merge`.
- `AppExampleBench.tsx`, `useExampleRun.ts`, `AppCommerceExamples.tsx`, `AppConfigurationExamples.tsx`, `AppExampleInputs.tsx`, `app-examples.ts`: test bench that edits situations and runs the draft in its real module through `POST /api/developer/examples`. A result counts only for the draft it was made from.
- `AppConfigurationModule.tsx`, `app-configuration.ts`: product configuration with library model, inputs, default record and module source.
- `app-import.ts`: reads pasted or downloaded definitions, also packages without a visual interface.
- `AppVersions.tsx`: version inspection, installation of an approved digest in a sandbox and selective package release.
- `AppServiceStatus.tsx`, `AppServiceTest.tsx`, `service-input.ts`: digest to pin and approval on each side for a service app, and a real call of the version installed in the sandbox through the app gateway.
- `useAppPreview.ts`, `SandboxPreview.tsx`: personal F5 preview and authoritative installed-registry resolution, including rejection of a stale preview version.

The actual renderer is in `shared/apps/native/`, shared by the sandbox preview and released admin/storefront views. Freely executable app services retain the isolated iframe/service path; the native builder does not execute scripts or start a shell.

Run frontend build, tests, coverage, localization and architecture checks. See [App Studio guide](../../../../../docs/app-studio.md) and [testing boundaries](../../../../../docs/testing.md). Test presence is not 100% whole-codebase coverage.

- `AppLibrary.tsx`: clickable saved app cards with explicit edit/delete, confirmation and restore; opens the latest build as a new editable version. Both library and version-list editing return to the design workspace.

- `AppAssistant.tsx`, `assistant-model.ts`: nine guided types compiled into the shared versioned contract.
- `AppFieldOptions.tsx`, `AppContextBinding.tsx`: owned core references, translated choices and host context.
- `AppActionAccess.tsx`: independent team scopes and MCP flags.
- `AppAutomation.tsx`, `AppEvents.tsx`: declared service events, UTC cron, signed ingress and event subscriptions.
- `AppWorkflowEditor.tsx`, `AppNativeLifecycles.tsx`: allowed status changes of app records, and steps an app adds to orders and quote requests.
- `CoreExtensionBinding.tsx`, `AppModelDiagram.tsx`, `AppSchemaMigrations.tsx`: fields on native objects, model relations and versioned migration plans.
- `AppOntology.tsx`, `AppPayments.tsx`, `AppMenuEditor.tsx`: knowledge graph mapping, payment contract, menus and placements.
- `WebhookSubscriptions.tsx`, `OnxPartners.tsx`: merchant webhooks without an app and onX partner connections.
- `AppViewTabs.tsx`: view navigation and creation.
- `SandboxContextPicker.tsx`: bounded selection of real sandbox products/customers/orders.

[Guided apps, provider boundaries and verification](../../../../../docs/app-assistants.md).

## Multi-placement workbench

`assistant-placements.ts` compiles up to six selected areas into ordinary views/models in one package, retaining context-bound product/customer/order editors. `AppDesignWorkspace` composes the native preview and inspector; `AppPanelSizing` stores bounded presentation widths only. `AppControlThumbnail` provides passive illustrations. Stack/grid drag/drop and 12-column layout use the same Manifest blocks. `AppFormFields` edits the real selected model captions, not fake sample records.

`AppSettingsEditor` edits setting declarations only. Installed values use `admin/apps/AppSettings` and the existing encrypted app-secret owner. Settings do not enter templates, agent task exports or public native payloads. Their revisions/audit metadata describe credential rotation; they are live-only and are not configuration rollback/release units.

`AppLogicTopology` projects the existing bounded UI AST into the shared Flow Builder topology. It never persists or executes a second flow. `AppFlowNavigation` opens the native Flow Builder; native app saves already produce its `app.record.changed` event. `AppCanvasAgent` docks the shared `AppAgentPanel` beside the canvas in Design; opening it from another section switches to Design (`DeveloperView`); `useAppAgentEntry` keeps the prompt that opened it. Task, import and provider controls use the same Manifest. The toolbox uses small illustrated rows (default 180 px; adjustable 148–280 px).

[Illustrated workbench and exact runtime/security boundaries](../../../../../docs/app-studio-workspace.md).

`AppBrief`, `AppDraftEntry` and `start-described-app` keep description-led creation, replacement confirmation and first-stage preparation in the normal draft/agent lifecycle. Empty private app briefs compile through the Rust owner `generation_brief`; advanced existing-app edits retain their original route. The exact immutable asset SDK JSON is shared with the native compiler; other SDK implementation imports remain outside the frontend ownership boundary.

- [AppUpgradeCheck.tsx](AppUpgradeCheck.tsx): Immutable build admission in its owned stage with account/environment response fencing.

## Capabilities and system index

- [`AppCapabilityContractsPanel.tsx`](AppCapabilityContractsPanel.tsx): capabilities of installed apps; adds or updates one action of the draft through the server's projection.
- [`SystemIndex.tsx`](SystemIndex.tsx): modules and apps by availability with licence and origin, the search for an app by need, offers of other shops, owned operations, data, service binding states and overlaps of the shop (`GET /api/apps/system-index`, `apps.read`).
- [`CapabilityOverlaps.tsx`](CapabilityOverlaps.tsx): overlap list with reasons, shared by both.
- [`system-index-model.ts`](system-index-model.ts), [`system-index-i18n.ts`](system-index-i18n.ts): wire types and vocabulary. Tests read `fixtures/app-capabilities.json`, which the Rust test `the_studio_fixtures_are_the_answers_of_this_code` keeps equal to the server's answers.

## Written rules, reviews and native modules

- [`AppBriefAnswer.tsx`](AppBriefAnswer.tsx), [`brief-answer-i18n.ts`](brief-answer-i18n.ts): the answer to a description that is no build: the existing entry or the reason.
- [`AppHookProgram.tsx`](AppHookProgram.tsx), [`hook-program-starter.ts`](hook-program-starter.ts), [`hook-program-i18n.ts`](hook-program-i18n.ts): the TypeScript program of a checkout rule; builds it through `POST /api/developer/hooks/build` and shows the messages of the compiler.
- [`AppPriceRules.tsx`](AppPriceRules.tsx), [`price-rules-i18n.ts`](price-rules-i18n.ts): price rules an app brings along, with their examples.
- [`sharing/`](sharing/README.md): the Shared tab: offering a version to the other shops of the installation, taking one over and withdrawing it.
- [`AppReleaseReviews.tsx`](AppReleaseReviews.tsx), [`release-reviews-model.ts`](release-reviews-model.ts), [`release-reviews-i18n.ts`](release-reviews-i18n.ts): the five reviews of a version with reviewer, findings and evidence.
- [`ReviewPage.tsx`](ReviewPage.tsx): the page the browser runner measures. It shows one view of one build with sample records inside the look of its shell and needs a pass of the server.
- [`NativeModules.tsx`](NativeModules.tsx), [`native-modules-model.ts`](native-modules-model.ts), [`native-modules-i18n.ts`](native-modules-i18n.ts): modules of the running server, their contract test, a coding task and handed-in descriptors.

## Studio registration

[`studio-extension.ts`](studio-extension.ts) declares this area's Studio routes and slot contributions for [the registry](../../../../../frontend/src/admin/shell/registry/README.md); [`DeveloperRoute.tsx`](DeveloperRoute.tsx) adapt the Studio context to the area's views.

## Styles

Handwritten styles of this area:

- [`app-creation.css`](app-creation.css): Grouped illustrated placements, compact language context and a responsive private-draft summary.
- [`app-studio.css`](app-studio.css): App Studio: restrained light canvas, compact control density and responsive palette/inspector workspaces.
- [`app-studio-panels.css`](app-studio-panels.css): App Studio model, connection, agent and version panels.
- [`app-capability.css`](app-capability.css): Merchant-friendly idea brief, explicit next steps and optional bounded rule checks share Studio tokens.
- [`app-canvas-workspace.css`](app-canvas-workspace.css): Scene overview and direct editing share the Studio canvas; tools never compete with the preview.
- [`app-workspace.css`](app-workspace.css): App Studio panel sizing, visible insertions and shared automation presentation.
- [`app-studio-preview.css`](app-studio-preview.css): Passive schema previews and semantic navigation. No alternative app runtime.
- [`app-assistant.css`](app-assistant.css): Guided extension workspace: restrained colour, clear choices and responsive setup.
- [`app-studio-inspector.css`](app-studio-inspector.css): App Studio binding indicators, empty canvas and properties inspector.
- [`app-studio-responsive.css`](app-studio-responsive.css): Responsive App Studio layouts and reduced-motion settings.
- [`app-agent-drawer.css`](app-agent-drawer.css): Contextual AI dialog presentation; native dialog owns modal focus and the editing canvas remains mounted.
- [`app-building.css`](app-building.css): Modern recipe cards and structural AI review reuse Studio colors and responsive interaction rules.
- [`app-canvas-responsive.css`](app-canvas-responsive.css): Shared app canvas keeps its native controls reachable at narrow and short viewport sizes.
- [`app-brief.css`](app-brief.css): Description-led entry keeps one clear request above the optional visual app patterns.
- [`api-console.css`](api-console.css): Responsive developer key management and bounded API explorer using Studio theme tokens.
