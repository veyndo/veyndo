# admin/apps

Installed app directory and details, record editor, access, activity and versions of an app, and the settings of payment, connector and email apps.

Files and their individual responsibilities are listed in [the generated source inventory](../../../../../docs/module-inventory.md). Each file starts with its contract summary.

## Modules

- [`AppArtwork.tsx`](AppArtwork.tsx): Passive app artwork with independent failed-image fallbacks and deterministic local category covers.
- [`AppDetails.tsx`](AppDetails.tsx): AppDetails: Installed app details, activation, version, data and isolated interface.
- [`AppSharedOrigin.tsx`](AppSharedOrigin.tsx): Origin of an app another shop of the installation offered, and the notice that this offer was withdrawn.
- [`AppEntity.tsx`](AppEntity.tsx): Managed entity editor renders fields from the installed app contract.
- [`AppConsent.tsx`](AppConsent.tsx), [`AppPackageImport.tsx`](AppPackageImport.tsx): review of package and permission changes before installation, also for an imported manifest.
- [`AppUpgradeReport.tsx`](AppUpgradeReport.tsx), [`upgrade-i18n.ts`](upgrade-i18n.ts): admission report of an update, without record contents. App Studio shares it.
- [`AppSettings.tsx`](AppSettings.tsx): declared settings of an installed app through the encrypted server API. Secrets are write-only and cleared from memory after saving.
- [`AppAccess.tsx`](AppAccess.tsx), [`AppSecrets.tsx`](AppSecrets.tsx): callback keys shown once, and service and webhook secrets.
- [`AppSandbox.tsx`](AppSandbox.tsx), [`sandbox-i18n.ts`](sandbox-i18n.ts): what an app may do, what it did, its published versions and the rollback.
- [`AppActivity.tsx`](AppActivity.tsx), [`AppJobs.tsx`](AppJobs.tsx), [`AppJobArtifact.tsx`](AppJobArtifact.tsx): calls, storage budget, event replay, long-running jobs and their files.
- [`AppConfiguredOrders.tsx`](AppConfiguredOrders.tsx): orders whose items an app configured.
- [`AppInterfaces.tsx`](AppInterfaces.tsx): Open registered native/isolated admin surfaces through the existing permission-filtered registry.
- [`AppLibrary.tsx`](AppLibrary.tsx): Searchable installed/discovery app cards with category/status filters and real lifecycle actions.
- [`AppsManager.tsx`](AppsManager.tsx): Installed package workspace: lifecycle, generated entities and shared agent actions.
- [`ConnectorPanel.tsx`](ConnectorPanel.tsx), [`connector-descriptors.ts`](connector-descriptors.ts): Native app workspace: OAuth, provider settings, durable jobs and private sources.
- [`IntegrationDirectory.tsx`](IntegrationDirectory.tsx), [`ServiceIntegrationPanel.tsx`](ServiceIntegrationPanel.tsx), [`service-integrations.ts`](service-integrations.ts): service directory and connection forms of provider apps.
- [`ProviderAccount.tsx`](ProviderAccount.tsx): onboarding of an installed payment provider and its channels.
- [`EmailPanel.tsx`](../../../../../extensions/apps/email/studio/EmailPanel.tsx): Native email app settings, localized templates, safe previews and durable delivery receipts.
- [`EmailProviderFields.tsx`](../../../../../extensions/apps/email/studio/EmailProviderFields.tsx): EmailProviderFields: focused connector-settings view with explicit typed inputs and callbacks.
- [`app-types.ts`](app-types.ts): Installed package metadata used by app administration views.
- [`email-languages.ts`](../../../../../extensions/apps/email/studio/email-languages.ts): Supported transactional email template languages.
- [`library-model.ts`](library-model.ts): Shared app discovery metadata, safe artwork sources and localized search independent of rendering.

## Studio registration

[`studio-extension.ts`](studio-extension.ts) declares this area's Studio routes and slot contributions for [the registry](../../../../../frontend/src/admin/shell/registry/README.md); [`AppsRoute.tsx`](AppsRoute.tsx), [`StoryfrontsRoute.tsx`](StoryfrontsRoute.tsx) adapt the Studio context to the area's views.

## Styles

Handwritten styles of this area:

- [`app-catalog.css`](app-catalog.css): App library/detail presentation: bounded cards, passive artwork, accessible filters and theme-aware forms.
- [`app-detail.css`](app-detail.css): Scoped app detail hierarchy, permission disclosure, data and integration forms.
- [`service-integrations.css`](service-integrations.css): Compact, responsive provider setup and explicit operation feedback.
- [`app-artwork.css`](app-artwork.css): Category cover and app icon artwork, with local deterministic fallbacks.
- [`provider-account.css`](provider-account.css): Shared provider onboarding layout works independently of the lazy-loaded visual App Studio.
- [`app-settings.css`](app-settings.css): Settings form of an installed app, independent of developer and catalog styles.

## Verification

Run `npm run build`, `npm test`, `npm run test:coverage` and `npm run architecture` from `frontend/`. Coverage includes untested source files; a module in this folder is not automatically fully tested. See the root [testing guide](../../../../../docs/testing.md) for backend integration and coverage limits.
