# Sales-channel workspace

- `SalesChannelsWorkspace`: separate navigation and native channel cards; independent SaaS workspace creation stays in Team & access.
- `ChannelEditor`: three-step creation, shared single-language editing, revision-aware changes, activation confirmation and history.
- `ChannelProducts`: bounded server-side search, selected product chips, no opaque comma-separated IDs.
- `ChannelType`, `ChannelVisibility`, `ChannelReview`, `ChannelLaunch`: kind and point-of-sale presentation, public or private audience, the summary before saving and the next step after creation.
- `ChannelSettings`: embeds the company and checkout editors with an initial channel scope. Unchanged values inherit the shared basis; protected dependencies and stale revisions are refused by the API.
- `AgenticChannels`: **AI channels & imports**, with protocol readiness, signed offers, Poppy and the entries for shop imports ([agentic commerce](../../../../../docs/agentic-commerce.md#merchant-entry)); vocabulary in `agentic-channel-i18n`.
- `SupplyReorder`: supplier links and reorder proposals with signed supplier offers; vocabulary in `supply-i18n`.
- `channel-model`: API shape and encoded storefront preview URLs.
- `channel-i18n`: complete EN/DE/FR/ES interface vocabulary; content languages come from the shop.

Sales channels share a tenant's catalog, customer data and team. They are not an isolation boundary. Unrelated SaaS merchants must use separate workspaces. Deactivation preserves historical orders; the main channel is protected from deletion. Unused additional channels can be deleted through the shared dependency confirmation; used channels must be deactivated. The creation wizard produces channel-specific preview links, not DNS records; subdomains under the operator's wildcard domain are assigned in `ChannelConnections`.

Verification: `sales-channel-workspace.test.tsx`, `settings_scopes`, `marketing_accounts`, `catalog_management`, `tenant_isolation` and the source/localization gates.

`ChannelActions` owns confirmed pause/resume, shared dependency deletion and personal preview handoff. The main channel may be paused or made private; only deletion/type/language inheritance remain protected. `ChannelConnections` displays and revision-edits the frontend alias registry, preserves canonical Experience identity and links to its editor. `ChannelCatalog` owns the language and catalog controls. The vocabulary lives in `channel-i18n` and `connection-i18n`.

See [channel access and integration limits](../../../../../docs/channel-management.md). `channel-management.test.tsx` and the registered real HTTP `channel_management` suite exercise these paths.

## Studio registration

[`studio-extension.ts`](studio-extension.ts) declares this area's Studio routes and slot contributions for [the registry](../../../../../frontend/src/admin/shell/registry/README.md); [`ChannelsRoute.tsx`](ChannelsRoute.tsx) adapts the Studio context to the area's views.

## Styles

- [`sales-channels.css`](sales-channels.css): Sales-channel cards, onboarding and scoped settings use the same responsive, accessible Studio design.
- [`agentic-channels.css`](agentic-channels.css): Inbound catalogue setup keeps actions, permission state and external approval readable at every width.
- [`supply.css`](supply.css): Supplier links and reorder proposals in the sales channel workspace.
