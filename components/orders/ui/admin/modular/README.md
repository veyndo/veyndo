# Modular Commerce Admin UI (`components/orders/ui/admin/modular/`)

Owns the Veyndo Studio operator screens for composable business models: the lists of rentals, reservations, resources, access rights, metered periods, payouts and contracts, what an order still owes, and composing, previewing and publishing models.

Calls `/api/merchant/commerce/*` through the host Studio transport (`request`) with full localisation (`EN/DE/FR/ES`) and without duplicating server rules.

- [`studio-extension.ts`](studio-extension.ts): The route and its business views (machines and reservations, meters and usage, access, contracts, traders and payouts), each with the commitments that bring it into the sidebar and the rights it needs, and the panel it contributes to the order page.
- [`ModularCommerceRoute.tsx`](ModularCommerceRoute.tsx): Opens the business view named in the address, otherwise the full workspace.
- [`BusinessObjectsView.tsx`](BusinessObjectsView.tsx): One business view: the lists of its kinds of record and the offer lines of the active models.
- [`RecordDirectory.tsx`](RecordDirectory.tsx): One list on the shared grid, with the server's total, its filters and the steps it offers for each record.
- [`RecordActions.tsx`](RecordActions.tsx): The offered steps as buttons, and the form that confirms one. There is no step the server did not offer.
- [`SetOffPreview.tsx`](SetOffPreview.tsx): What a payout with a set-off would do, read from the server before it can be confirmed.
- [`PartnerAccountNotes.tsx`](PartnerAccountNotes.tsx): What became of a share after its payout: what is still owed, what came back and who recorded it, in the list and on the order page.
- [`StaffTasks.tsx`](StaffTasks.tsx): The staff app: handovers, returns and open steps of the active models, arranged by the page document `layout-staff`.
- [`record-lists.ts`](record-lists.ts): The answers of the record routes, and the arguments of a step from its offer and the entered values.
- [`record-view.ts`](record-view.ts): Opens a list narrowed to what a figure or an offer line stands for.
- [`record-i18n.ts`](record-i18n.ts): The words for steps, fields, obligations, states and parties.
- [`OrderObligationsPanel.tsx`](OrderObligationsPanel.tsx): What an order still owes, in the `admin.order` slot of the order page.
- [`active-models.ts`](active-models.ts): The models the shop runs, with the names of their offers.
- [`DynamicModelWorkspace.tsx`](DynamicModelWorkspace.tsx): The promises of a model's offer with the number of their records.
- [`ActiveBusinessModels.tsx`](ActiveBusinessModels.tsx): Chooses the models the shop runs. They are `activeBusinessModels` in the revisioned commerce settings.
- [`OffersPanel.tsx`](OffersPanel.tsx): The offers of the shop with the version on sale. A changed product or access term publishes the next version; ending a sale and selling again are the other two steps.
- [`WriteAuthorityPanel.tsx`](WriteAuthorityPanel.tsx): Whether records are written on agreements only, the records that have none yet, and taking them over.
- [`offer-i18n.ts`](offer-i18n.ts): The words of both panels.
- [`promise-i18n.ts`](promise-i18n.ts): The lines of an offer in words: promise, billing and resource. The ID of a line appears only where two lines promise the same.
- [`tariff-draft.ts`](tariff-draft.ts): The tariff typed in the currency of the shop, and the exact minor units and the currency it publishes. An amount the currency cannot state exactly is refused, not rounded.
- [`partner-companies.ts`](partner-companies.ts): The companies of the shop and the name of the party a share belongs to.
- [`modular.css`](modular.css): The lists and field groups of the workspace.
- [`business-overview.ts`](business-overview.ts): The typed overview answer: published models and the exact number of records per kind. A kind the member may not read has no number, which is not 0.
- [`ModularCommerceManager.tsx`](ModularCommerceManager.tsx): The full workspace. It holds no sample values: a model, a brand or a record is chosen or entered first.
- [`AppBindings.tsx`](AppBindings.tsx): The installed apps a merchant binds to the model being combined.
- [`PlanReasons.tsx`](PlanReasons.tsx): Why a plan stopped, from the reasons the server states, and what a plan does not offer.
