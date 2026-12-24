# shared/apps

Manifest-defined slots, page surfaces and opaque iframe bridge; credentials stay in the host.

Each file starts with its responsibility. See [the source inventory](../../../../docs/module-inventory.md) for the full map.

## Modules

- [`AppFrame.tsx`](AppFrame.tsx): Opaque-origin app UI. Its SDK can invoke only this app's declared, server-authorized actions.
- [`AppSlot.tsx`](AppSlot.tsx): Generic registered product configuration slot. App packages own labels, input names and business rules.
- [`AppSurfaces.tsx`](AppSurfaces.tsx): One registry read per workspace; app bundles load only when their surface is mounted.
- [`conversation-app-theme.ts`](conversation-app-theme.ts): Resolve the current host colour scheme and observe Studio theme changes for the existing MCP Apps bridge. No records are reloaded and no new tool access is granted.
- [`ConfigurationFields.tsx`](ConfigurationFields.tsx): Manifest-owned configuration controls and public library choices; no client price or authorization decisions.
- [`ConfigurationForm.tsx`](ConfigurationForm.tsx): Shared product configuration form: declared input fields use the existing cart, revision and app gateway.
- [`ConfigurationLibrary.tsx`](ConfigurationLibrary.tsx): Bounded keyset library selection retains the chosen record while navigating actual server pages.
- [`ConfigurationSummary.tsx`](ConfigurationSummary.tsx): Checkout, receipts and Studio render the same frozen configuration, without fetching a newer app or private library.
- [`ConversationAppViews.tsx`](ConversationAppViews.tsx): Render server-selected MCP App results: declarative views in an opaque iframe, catalog documents in place through the kit renderer.
- [`CoreExtensions.tsx`](CoreExtensions.tsx): Native object fields reuse managed forms, current app actions and the shop's content-language scope.
- [`PrivateFormInbox.tsx`](PrivateFormInbox.tsx): Host composition of the app-owned private response panel, with a neutral SDK contract.
- [`PublicFormBlock.tsx`](PublicFormBlock.tsx): Host composition of the registered forms app; apps depend on this contract, not each other's code.
- [`configuration-types.ts`](configuration-types.ts): Shared configuration projection; the Manifest, storefront and Studio use the same declared input contract.
- [`conversation-app-context.ts`](conversation-app-context.ts): Project a verified app filter into an editable chat draft.
- [`form-contract.ts`](form-contract.ts): Public form block contract shared through the host, never by importing another app's implementation.
- [`useSurfaceGateway.ts`](useSurfaceGateway.ts): Bind native and isolated UI actions to the same short-lived server grant; credentials stay in the host.

## Verification

Run `npm run build`, `npm test`, `npm run test:coverage` and `npm run architecture` from `frontend/`. Coverage includes untested source files. See [testing and limitations](../../../../docs/testing.md); file presence does not mean full test coverage.

## Language context

Native surfaces and legacy product slots use shared `contentText` and shop main-language inheritance. Public surfaces read the storefront content locale, including extra enabled languages. `AppFrame` passes interface/content/main locales and enabled languages to the guest SDK; no credentials or permissions are added. See [localization](../../../../docs/localization.md).
