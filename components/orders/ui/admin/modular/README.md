# Modular Commerce Admin UI (`components/orders/ui/admin/modular/`)

Owns the Veyndo Studio operator screens for composable business models (`TaskSpec` preview across all channels, recursive model compilation, capacity pools, entitlements, rentals, metered usage, splits, reconciliation, design directions and release readiness).

Calls `/api/merchant/commerce/*` through the host Studio transport (`request`) with full localisation (`EN/DE/FR/ES`) and without duplicating server rules.

- [`studio-extension.ts`](studio-extension.ts): The route and its business views (machines and reservations, meters and usage, access, contracts, traders and payouts), each with the commitments that bring it into the sidebar and the rights it needs.
- [`ModularCommerceRoute.tsx`](ModularCommerceRoute.tsx): Opens the business view named in the address, otherwise the full workspace.
- [`BusinessObjectsView.tsx`](BusinessObjectsView.tsx): One business view: its records and the offer lines of the active models.
- [`ActiveBusinessModels.tsx`](ActiveBusinessModels.tsx): Chooses the models the shop runs. They are `activeBusinessModels` in the revisioned commerce settings.
- [`business-overview.ts`](business-overview.ts): The typed overview answer. A list the member may not read is `withheld` and a failed read is `unavailable`; neither counts as 0.
- [`ModularCommerceManager.tsx`](ModularCommerceManager.tsx): The full workspace.
- [`AppBindings.tsx`](AppBindings.tsx): The installed apps a merchant binds to the model being combined.
- [`PlanReasons.tsx`](PlanReasons.tsx): Why a plan stopped, from the reasons the server states, and what a plan does not offer.
