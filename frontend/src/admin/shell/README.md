# admin/shell

Studio layout, session/workspace controller, authenticated transport and lazy workspace navigation. The controller owns state; views consume the scoped context. Live-only account/developer calls stay separate from staging calls.

Files and their individual responsibilities are listed in [the generated source inventory](../../../../docs/module-inventory.md). Each file starts with its contract summary.

## Session lifecycle

`useStudioAccess.ts` verifies a personal session before any protected workspace
mounts or loads data. Anonymous and initially invalid sessions use `#login`,
preserving same-origin shop/tab/entity query parameters. The storefront remains
public. Integration keys belong in the developer API tester, never in Studio's
personal login.

`StudioSignIn.tsx` renders the dedicated multilingual login page and a native
blocking dialog when an already verified session expires. The current workspace
stays mounted and inert behind the dialog: entity, staging context and drafts
remain intact. Only the same account with active membership may resume it;
leaving Studio explicitly clears the in-memory workspace by reloading the login
page. The transport suspends later operations using the expired token. No failed
mutation is replayed after login. Token renewal updates a ref behind stable
request functions, so editors and app surfaces do not remount solely because a
token changed. Permission (403), network and provider errors do not trigger an
expiry dialog. Old-token replies cannot expire a new session.

## Modules

- [`ProposalCard.tsx`](ProposalCard.tsx): A reviewed change proposal in the Studio conversation, workspace tasks and flow reviews.
- [`useScenarioNavigation.ts`](useScenarioNavigation.ts): Opens a scenario from any Studio area through the shell navigation.
- [`Merchant.tsx`](Merchant.tsx): Studio composition root: layout, scoped controller and modular workspace views.
- [`StudioComposer.tsx`](StudioComposer.tsx): StudioComposer: focused Studio view; state and commands come from the session-scoped controller.
- [`StudioContext.ts`](StudioContext.ts): Typed, local Studio context; never shared across a different mounted Studio.
- [`StudioConversation.tsx`](StudioConversation.tsx): StudioConversation: focused Studio view; state and commands come from the session-scoped controller.
- [`StudioHeader.tsx`](StudioHeader.tsx): StudioHeader: focused Studio view; state and commands come from the session-scoped controller.
- [`StudioRoutes.tsx`](StudioRoutes.tsx): StudioRoutes: focused Studio view; state and commands come from the session-scoped controller.
- [`StudioSidebar.tsx`](StudioSidebar.tsx): StudioSidebar: focused Studio view; state and commands come from the session-scoped controller.
- [`StudioSignIn.tsx`](StudioSignIn.tsx): Dedicated login page and blocking reauthentication dialog preserve mounted private editors.
- [`navigation.ts`](navigation.ts): Typed built-in Studio navigation and locale-specific labels.
- [`requests.ts`](requests.ts): Authenticated Studio transport; staging changes only the tenant, never the principal. It also records which tenant each request function sends to, for cache keys.
- [`studio-types.ts`](studio-types.ts): studio types: Studio layout, session/workspace controller, authenticated transport and lazy workspace navigation.
- [`useEntityNavigation.ts`](useEntityNavigation.ts): Linked entity navigation keeps native editors, browser deep links and back paths in the same tenant scope.
- [`useServerHealth.ts`](useServerHealth.ts): Public server health is independent of the personal Studio session.
- [`useStudioAccess.ts`](useStudioAccess.ts): Central Studio identity boundary: initial login, expiry suspension and same-account resume.
- [`useStudioController.ts`](useStudioController.ts): Studio session/controller: authentication context, tenant/staging state and chat commands.
- [`useRead.ts`](useRead.ts): Server reads of Studio areas through `kit/query`, keyed by the request's tenant (live shop or stage), path, body, transport options and an optional version; `useSetRead` writes a response into the cache and `useInvalidateRead` reloads a path. Areas never call the request function from an effect to read: the architecture check counts such effects and allows only `write-effect:`, `probe-effect:` and `shell-effect:` with a written reason.
- [`useStudioSession.ts`](useStudioSession.ts): Revalidate visible Studio sessions and route authenticated failures to the active controller.
- [`AgentRunCard.tsx`](AgentRunCard.tsx): Saved native run progress and explicit continuation share the conversation's permission-scoped request owner.
- [`AppReviewFrame.tsx`](AppReviewFrame.tsx): The Studio look around one app view, without sidebar, session or shop data; the interface review measures the view in it.
- [`PasswordRecovery.tsx`](PasswordRecovery.tsx): Password recovery by mail: asks for the account's address, or sets the password a mailed link admits. It never signs anyone in.
- [`StudioCommerceRoute.tsx`](StudioCommerceRoute.tsx): Installed app surfaces (including the marketplace workspace) stay within the active Studio workspace.
- [`permissions.ts`](permissions.ts): Presentation admission from the rights each Studio extension declares. API/domain checks remain authoritative.
- [`resume-browser-session.ts`](resume-browser-session.ts): Explicit same-account resume reads the existing ledger, without adopting ambient identity or replaying writes.
- [`useAgentWorkspaceContext.ts`](useAgentWorkspaceContext.ts): Preserve the originating editor selection as a bounded hint, fenced to the current account/shop/stage.
- [`useB2BNavigation.ts`](useB2BNavigation.ts): Display business navigation only after the active workspace confirms its feature switches.
- [`useChatTurns.ts`](useChatTurns.ts): Durable chat commands reuse native conversations; late responses cannot cross an account/shop/stage boundary.
- [`useDesignHandoff.ts`](useDesignHandoff.ts): Ephemeral design navigation survives route remounts without putting reference URLs or Glass proposals in browser storage or another identity.
- [`useStudioEnvironment.ts`](useStudioEnvironment.ts): Remember only the selected environment ID per live shop/tab; native requests still revalidate access.
- [`useStudioPermissions.ts`](useStudioPermissions.ts): Recheck current server grants; discard previously loaded views when a live role changes.
- [`useStudioTheme.ts`](useStudioTheme.ts): Persist only the presentation theme; account, agent context and commerce state never enter this preference.
- [`useTaskExecution.ts`](useTaskExecution.ts): Observe the original task worker; an accepted command is not a completed write.

## Verification

Run `npm run build`, `npm test`, `npm run test:coverage` and `npm run architecture` from `frontend/`. Coverage includes untested source files; a module in this folder is not automatically fully tested. See the root [testing guide](../../../../docs/testing.md) for backend integration and coverage limits.

`useEntityNavigation.ts` owns query-backed customer/order/product navigation and back paths; shop/environment changes clear the selected entity.
