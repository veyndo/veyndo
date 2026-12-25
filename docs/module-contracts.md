# Module contracts

Generated from [components.json](../components.json) and verified source registries. Run `python3 scripts/module_contracts.py --write` after a reviewed contract change. Use `--inspect checkout` for exact source references or `--inspect all` for the entire inventory.

Required, optional, projection and host describe the target installation contract. The default profile is complete. Tenant installations may omit B2B, POS or both. Undeclared direct component dependencies are forbidden. Rust references are static estimates. UI imports use the TypeScript architecture check. Port sites are conservative source matches, not a call trace. Connector code belongs to its separate service and lies outside the Rust component scan.

| Module | Capability | Rust edges | Foreign tables | Ports | UI imports | Operations | HTTP | Published events |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| [apps](#apps) | `apps.extensions@1.0.0` | 11 | 1 | 6 | 655 | 9 | 107 | 13 |
| [automation](#automation) | `automation.evaluation@1.0.0` | 1 | 0 | 0 | 0 | 0 | 0 | 0 |
| [b2b](#b2b) | `procurement.approval@1.0.0` | 4 | 0 | 4 | 59 | 32 | 5 | 10 |
| [catalog](#catalog) | `catalog.resources@1.0.0` | 3 | 1 | 8 | 306 | 27 | 58 | 5 |
| [checkout](#checkout) | `checkout.purchase@1.2.0` | 6 | 0 | 15 | 82 | 9 | 23 | 2 |
| [connectors](#connectors) | `connectors.delivery@1.0.0` | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| [core](#core) | `runtime.transactions@1.0.0` | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| [customers](#customers) | `customers.accounts@1.0.0` | 5 | 2 | 2 | 167 | 12 | 34 | 8 |
| [host](#host) | `host.composition@1.2.0` | 17 | 0 | 0 | 77 | 22 | 74 | 0 |
| [identity](#identity) | `identity.principal@1.0.0` | 2 | 0 | 3 | 71 | 4 | 42 | 7 |
| [inference](#inference) | `inference.models@1.0.0` | 1 | 0 | 1 | 0 | 0 | 0 | 1 |
| [intelligence](#intelligence) | `intelligence.proposals@1.0.0` | 10 | 13 | 8 | 240 | 58 | 68 | 17 |
| [inventory](#inventory) | `inventory.reservations@1.0.0` | 3 | 4 | 2 | 0 | 3 | 6 | 1 |
| [marketing](#marketing) | `marketing.rules@1.1.0` | 7 | 3 | 4 | 173 | 9 | 14 | 0 |
| [orders](#orders) | `orders.fulfilment@1.0.0` | 5 | 12 | 8 | 212 | 29 | 47 | 17 |
| [payments](#payments) | `payments.settlement@1.0.0` | 6 | 8 | 8 | 49 | 13 | 45 | 25 |
| [pos](#pos) | `pos.register@1.1.0` | 11 | 0 | 1 | 60 | 20 | 2 | 5 |
| [pricing](#pricing) | `pricing.quote@1.0.0` | 2 | 6 | 4 | 0 | 9 | 9 | 0 |
| [protocols](#protocols) | `protocols.dispatch@1.1.0` | 12 | 0 | 0 | 0 | 3 | 24 | 0 |
| [shipping](#shipping) | `shipping.delivery@1.0.0` | 4 | 0 | 1 | 0 | 1 | 1 | 0 |
| [shop](#shop) | `shop.configuration@1.0.0` | 5 | 1 | 3 | 179 | 9 | 52 | 4 |
| [studio](#studio) | `studio.workspace@1.2.0` | 12 | 5 | 4 | 339 | 28 | 60 | 9 |

## apps

App packages, managed data, UI surfaces, Wasm extensions and the app builder

Resolve permissions and slots from active manifests. Preserve package fences and isolated storage.

- Required · core, identity, shop
- Optional · b2b, catalog, checkout, inference, intelligence, inventory, marketing, orders, pricing, shipping
- Optional via `veyndo_app_platform::ports::CarrierBooking` · shipping
- Optional via `veyndo_app_platform::ports::Directory` · b2b
- Forbidden direct dependencies · `automation`, `b2b`, `connectors`, `customers`, `host`, `payments`, `pos`, `protocols`, `shipping`, `studio`
- Owned tables · `app_action_log`, `app_deliveries`, `app_evidence`, `app_export_cursors`, `app_jobs`, `app_models`, `app_packages`, `app_record_indexes`, `app_record_named_versions`, `app_record_references`, `app_record_versions`, `app_records`, `app_schedule_runs`, `app_schedules`, `app_schema_history`, `app_service_secrets`, `app_storage_usage`, `app_surface_grants`, `app_versions`, `app_webhook_receipts`, `developer_builds`, `developer_drafts`, `developer_jobs`, `developer_modules`, `developer_reviews`, `extensions`, `onx_deliveries`, `onx_partners`, `onx_receipts`, `shared_capabilities`, `shared_capability_reviews`, `shared_capability_uses`, `webhook_deliveries`, `webhook_subscriptions`
- Published events · `app.activated.v1.json`, `app.callback_approved.v1.json`, `app.configuration.changed.v1.json`, `app.deactivated.v1.json`, `app.replay_requested.v1.json`, `app.{app}.source_imported.v1.json`, `app.{app}.submitted.v1.json`, `app.{app}.{event}.v1.json`, `delivery.booking_released.v1.json`, `delivery.booking_reserved.v1.json`, `frontend.configured.v1.json`, `frontend.disconnected.v1.json`, `order.placed.v1.json`
- UI surfaces · `admin`
- Checks · `apps`

### Foreign table decisions

- `core.tenants` · read: stays: an offer of a suspended shop is offered to nobody, decided inside the one statement that lists or indexes the offers of all shops (shared_capabilities.rs)

## automation

Deterministic rule evaluation and flow graphs

Bind actions to installed operations while keeping evaluation deterministic.

- Required · core
- Forbidden direct dependencies · `apps`, `b2b`, `catalog`, `checkout`, `connectors`, `customers`, `host`, `identity`, `inference`, `intelligence`, `inventory`, `marketing`, `orders`, `payments`, `pos`, `pricing`, `protocols`, `shipping`, `shop`, `studio`
- Owned tables · none
- Published events · none
- UI surfaces · none
- Checks · `automation`

## b2b

Company procurement: organisations, budgets, approvals and quotes

Return approval obligations and enforce the approved revision during purchase.

- Required · core, identity, pricing, shop
- Forbidden direct dependencies · `apps`, `automation`, `catalog`, `checkout`, `connectors`, `customers`, `host`, `inference`, `intelligence`, `inventory`, `marketing`, `orders`, `payments`, `pos`, `protocols`, `shipping`, `studio`
- Owned tables · `b2b_approvals`, `b2b_budget_allocations`, `b2b_catalog`, `b2b_companies`, `b2b_lists`, `b2b_members`, `b2b_quotes`, `b2b_units`
- Published events · `b2b.approval_decided.v1.json`, `b2b.approval_requested.v1.json`, `b2b.catalog_changed.v1.json`, `b2b.employee_changed.v1.json`, `b2b.list_changed.v1.json`, `b2b.organization_changed.v1.json`, `b2b.purchase_completed.v1.json`, `b2b.quote_changed.v1.json`, `b2b.quote_requested.v1.json`, `b2b.quote_selected.v1.json`
- UI surfaces · `admin`
- Checks · `b2b`

## catalog

Products, categories, media, reviews, translations and catalogue reads

Expose versioned resource descriptions. Move commercial terms behind the pricing port.

- Required · core, identity
- Optional · pricing
- Forbidden direct dependencies · `apps`, `automation`, `b2b`, `checkout`, `connectors`, `customers`, `host`, `inference`, `intelligence`, `inventory`, `marketing`, `orders`, `payments`, `pos`, `protocols`, `shipping`, `shop`, `studio`
- Owned tables · `categories`, `category_tree`, `media_jobs`, `order_downloads`, `page_media`, `product_assets`, `product_categories`, `product_channel_visibility`, `product_feed_dirty`, `product_feed_items`, `product_feed_products`, `product_feed_runs`, `product_feed_suggestions`, `product_feeds`, `product_review_stats`, `product_reviews`, `product_translations`, `products`, `storefront_listing`, `storefront_listing_dirty`, `storefront_listing_names`, `storefront_listing_sales`, `storefront_listing_state`, `translation_items`, `translation_jobs`
- Published events · `category.custom_fields_changed.v1.json`, `migration.record.imported.v1.json`, `product.custom_fields_changed.v1.json`, `product.updated.v1.json`, `variant.custom_fields_changed.v1.json`
- UI surfaces · `admin`, `storefront`
- Checks · `catalog_management`

### Foreign table decisions

- `shop.languages` · read: stays: product translation reads join the global language registry to map locales inside the paginated or locked catalogue statement (app_references.rs, translation_runs.rs, workspace.rs, imported_lines/labels.sql)

## checkout

Cart, quote, checkout transaction and order placement

Choose participants per obligation. Retain one local commit and the final lock order.

- Required · core, identity, orders, pricing, shop
- Optional · b2b, catalog, customers, inventory, marketing, payments, shipping
- Optional via `veyndo_checkout::ports::Procurement` · b2b
- Optional via `veyndo_checkout::ports::Stock` · inventory
- Optional via `veyndo_checkout::ports::PurchasePayments` · payments
- Optional via `veyndo_checkout::ports::BuyerAccounts` · customers
- Optional via `veyndo_checkout::ports::CheckoutPolicy` · marketing
- Optional via `veyndo_checkout::ports::DeliveryCalendar` · shipping
- Forbidden direct dependencies · `apps`, `automation`, `b2b`, `connectors`, `customers`, `host`, `inference`, `intelligence`, `inventory`, `marketing`, `payments`, `pos`, `protocols`, `shipping`, `studio`
- Owned tables · `carts`, `checkout_handoffs`, `exposures`
- Published events · `cart.custom_fields_changed.v1.json`, `order.placed.v1.json`
- UI surfaces · `storefront`
- Checks · `checkout_review`

## connectors

Standard provider services and their delivery queue; hosted by the separate connector binary in extensions/services/connectors

Keep provider delivery in the separate service and expose readiness through the gateway.

- Forbidden direct dependencies · `apps`, `automation`, `b2b`, `catalog`, `checkout`, `core`, `customers`, `host`, `identity`, `inference`, `intelligence`, `inventory`, `marketing`, `orders`, `payments`, `pos`, `pricing`, `protocols`, `shipping`, `shop`, `studio`
- Owned tables · `connector_changes`, `connector_config`, `connector_jobs`, `connector_limits`, `connector_oauth`, `connector_sources`, `connector_stripe_accounts`, `connector_stripe_events`, `connector_stripe_instruments`, `connector_stripe_intents`, `connector_stripe_operations`
- Published events · none
- UI surfaces · none
- Checks · `rust_connectors`

## core

Shared foundation: errors, request context, database scope, outbox, admission and the verified kernel

Keep transaction scope and outbox fences shared. Expose read models for retention dependencies.

- Forbidden direct dependencies · `apps`, `automation`, `b2b`, `catalog`, `checkout`, `connectors`, `customers`, `host`, `identity`, `inference`, `intelligence`, `inventory`, `marketing`, `orders`, `payments`, `pos`, `pricing`, `protocols`, `shipping`, `shop`, `studio`
- Owned tables · `api_idempotency_keys`, `channel_metrics`, `channel_metrics_hourly`, `custom_types`, `kernel_agreement_acts`, `kernel_agreement_names`, `kernel_agreement_terms`, `kernel_agreements`, `kernel_allocations`, `kernel_amendments`, `kernel_attestations`, `kernel_billing_schedule`, `kernel_evaluator_registry`, `kernel_ledger_accounts`, `kernel_ledger_entries`, `kernel_ledger_transactions`, `kernel_mandate_approvals`, `kernel_mandate_spend`, `kernel_mandates`, `kernel_meter_readings`, `kernel_model_locks`, `kernel_obligation_edges`, `kernel_obligations`, `kernel_offers`, `kernel_outbox_effects`, `kernel_principals`, `kernel_quotes`, `kernel_resource_pools`, `kernel_state_events`, `outbox`, `outbox_checkpoints`, `outbox_subscriber_failures`, `outbox_tenant_dispatch`, `platform_capacity_samples`, `projections`, `read_context_versions`, `resource_leases`, `sandbox_clocks`, `shop_environments`, `shop_move_parts`, `shop_moves`, `tenant_ai_usage`, `tenant_rate_limits`, `tenant_resource_limits`, `tenants`, `veyndo_authority`
- Published events · none
- UI surfaces · none
- Checks · `schema_contracts`

## customers

Customer accounts, sessions, addresses and the merchant customer directory

Expose scoped customer snapshots and keep historical purchases bound to their original account.

- Required · core, identity, shop
- Optional · marketing, pricing
- Forbidden direct dependencies · `apps`, `automation`, `b2b`, `catalog`, `checkout`, `connectors`, `host`, `inference`, `intelligence`, `inventory`, `orders`, `payments`, `pos`, `protocols`, `shipping`, `studio`
- Owned tables · `agent_gateway_settings`, `agent_link_purchases`, `agent_links`, `customer_addresses`, `customer_sessions`, `customers`, `personal_agents`
- Published events · `customer.address_changed.v1.json`, `customer.address_deleted.v1.json`, `customer.created.v1.json`, `customer.custom_fields_changed.v1.json`, `customer.erased.v1.json`, `customer.guest_erased.v1.json`, `customer.updated.v1.json`, `migration.record.imported.v1.json`
- UI surfaces · `admin`, `storefront`
- Checks · `customer_accounts`

### Foreign table decisions

- `checkout.carts` · read: stays: the customer's recent orders join their carts in one statement to match guest orders by the cart email (manual_orders.rs)
- `orders.orders` · read: stays: the CRM detail and manual-order drafts read the customer's recent orders with the customer row in one statement (manual_orders.rs)

## host

Process entry, route registry, worker roles, migrations and command-line tools

Bind compiled implementations to the selected project for routing, jobs and command dispatch.

- Required · core
- Host · apps, b2b, catalog, checkout, customers, identity, inference, intelligence, inventory, marketing, orders, payments, pricing, shipping, shop, studio
- Forbidden direct dependencies · `automation`, `connectors`, `pos`, `protocols`
- Owned tables · `seed_versions`
- Published events · none
- UI surfaces · none
- Checks · `platform_setup`

## identity

Merchant accounts, memberships, sessions, roles and route policy

Keep principal admission independent of inference. Pass optional model settings through an adapter.

- Required · core
- Optional · inference
- Forbidden direct dependencies · `apps`, `automation`, `b2b`, `catalog`, `checkout`, `connectors`, `customers`, `host`, `intelligence`, `inventory`, `marketing`, `orders`, `payments`, `pos`, `pricing`, `protocols`, `shipping`, `shop`, `studio`
- Owned tables · `agent_identity_keys`, `agent_signature_nonces`, `auth_attempt_buckets`, `identity_inference_daily`, `identity_nonces`, `integration_keys`, `memberships`, `merchant_handoffs`, `merchant_identities`, `merchant_mfa`, `merchant_mfa_challenges`, `merchant_users`, `oauth_clients`, `oauth_tokens`, `simulated_members`, `user_invites`, `user_sessions`, `workspace_roles`
- Published events · `account.security.updated.v1.json`, `membership.updated.v1.json`, `oauth_client.created.v1.json`, `oauth_client.revoked.v1.json`, `oauth_client.rotated.v1.json`, `oauth_client.token_issued.v1.json`, `team.role_changed.v1.json`
- UI surfaces · `admin`
- Checks · `account_security`

## inference

Model provider adapters, inference budgets, prompt provenance and image generation; no commerce write capability

Select a ready inference provider independently of business execution.

- Required · core
- Forbidden direct dependencies · `apps`, `automation`, `b2b`, `catalog`, `checkout`, `connectors`, `customers`, `host`, `identity`, `intelligence`, `inventory`, `marketing`, `orders`, `payments`, `pos`, `pricing`, `protocols`, `shipping`, `shop`, `studio`
- Owned tables · none
- Published events · `intelligence.agent.allocated.v1.json`
- UI surfaces · none
- Checks · `image_jobs`

## intelligence

Shop memory, knowledge retrieval, agents, proposals and model inference

Replace foreign reads with scoped projections and restrict plans to discovered tasks.

- Required · core, identity, inference, shop
- Optional · checkout
- Projection · catalog, customers, inventory, marketing, pricing
- Forbidden direct dependencies · `apps`, `automation`, `b2b`, `connectors`, `host`, `orders`, `payments`, `pos`, `protocols`, `shipping`, `studio`
- Owned tables · `ai_price_budget`, `chat_messages`, `conversations`, `embedding_generations`, `embedding_jobs`, `embedding_turns`, `experiences`, `failed_builds`, `intelligence_assignments`, `intelligence_experiments`, `intelligence_goals`, `knowledge_chunk_lexemes`, `knowledge_chunks`, `knowledge_documents`, `knowledge_hypotheses`, `knowledge_index_deltas`, `knowledge_index_error_deltas`, `knowledge_index_status`, `knowledge_nodes`, `knowledge_product_lexemes`, `knowledge_projections`, `knowledge_receipts`, `knowledge_relation_history`, `knowledge_relations`, `observed_pairs`, `pair_evidence`, `policy`, `private_preferences`, `semantic_products`, `session_signal_events`, `session_signals`, `simulated_bookings`, `tasks`, `vector_index_queue`
- Published events · `ai.autonomy.reverted.v1.json`, `intelligence.agents.controlled.v1.json`, `intelligence.build.failed.v1.json`, `intelligence.claim.reviewed.v1.json`, `intelligence.decision.v1.json`, `intelligence.experiment.changed.v1.json`, `intelligence.experiment.result.v1.json`, `intelligence.run.changed.v1.json`, `knowledge.document.archived.v1.json`, `knowledge.document.ingested.v1.json`, `knowledge.document.restored.v1.json`, `knowledge.document.updated.v1.json`, `knowledge.document.visibility.v1.json`, `privacy.consent_changed.v1.json`, `product.updated.v1.json`, `projection.knowledge.requested.v1.json`, `supply.reorder.approved.v1.json`
- UI surfaces · `admin`, `storefront`
- Checks · `intelligence`

### Foreign table decisions

- `apps.app_evidence` · read: the knowledge inventory counts merchant-private app evidence next to its own sources in one statement; the apps component owns ingestion and purge (documents.rs)
- `apps.app_packages` · read: the knowledge inventory counts the active packages that contribute evidence in the same statement (documents.rs)
- `core.channel_metrics` · read: the shop overview and the planner facts read channel traffic counters next to learning state in one statement (overview.sql, personalization.rs)
- `shop.commerce_settings` · read: hybrid search reads the shop's search weights inside the ranked retrieval statement (search.sql)
- `customers.customers` · read: behaviour journeys join the identified customer in the consent-bound composed statement; entity checks of model evidence read customer existence (behavior.rs, product_reads.rs)
- `orders.order_daily_totals` · read: the shop overview reads the orders component's incremental order totals (folded rows, pending deltas, rebuild state) in its one statement (overview.sql)
- `orders.order_projection_state` · read: the shop overview reads the orders component's incremental order totals (folded rows, pending deltas, rebuild state) in its one statement (overview.sql)
- `orders.order_total_deltas` · read: the shop overview reads the orders component's incremental order totals (folded rows, pending deltas, rebuild state) in its one statement (overview.sql)
- `orders.order_totals` · read: the shop overview reads the orders component's incremental order totals (folded rows, pending deltas, rebuild state) in its one statement (overview.sql)
- `orders.orders` · read: behaviour, experiment and overview statements aggregate orders next to their own observations; evidence checks read order existence; goal limits and shop signals count orders with their decided payment (behavior.rs, experiment_figures.sql, experiments_report.sql, observations.rs, overview.sql, product_reads.rs, signals.rs, signals_behavior.sql)
- `payments.payment_attempts` · read: experiment reports, goal limits, shop signals and suggestions join the payment attempts of the orders in one statement (experiment_figures.sql, experiments.rs, experiments_report.sql, signals.rs)
- `catalog.product_reviews` · read: product facts and the knowledge inventory count published reviews in the same statement as their own records (documents.rs)
- `catalog.products` · read: stays: retrieval, embeddings, relations, behavior and staging join products read-only inside their own statements (autonomy.rs, documents.rs, embedding_jobs.rs, relations.rs, search.sql, staging.rs)

## inventory

Stock, reservations and supply

Accept resource quantities from a resolver and own the final capacity lock.

- Required · core
- Optional · catalog, pricing
- Forbidden direct dependencies · `apps`, `automation`, `b2b`, `checkout`, `connectors`, `customers`, `host`, `identity`, `inference`, `intelligence`, `marketing`, `orders`, `payments`, `pos`, `protocols`, `shipping`, `shop`, `studio`
- Owned tables · `capacity_allocations`, `capacity_pools`, `inventory_reservations`, `order_inventory_reservations`
- Published events · `product.updated.v1.json`
- UI surfaces · none
- Checks · `production_foundations`

### Foreign table decisions

- `core.kernel_agreement_names` · read: the record lists filter by the model an order follows, which the names of its agreement carry, inside the one paged statement (record_lists/reservations.sql)
- `core.kernel_agreements` · read: the record lists filter by the model an order follows, which only its agreement names, inside the one paged statement (record_lists/reservations.sql)
- `core.kernel_allocations` · read: which windows the kernel does not hold yet is asked in one statement (allocations.rs)
- `core.kernel_offers` · read: the offer an agreement was made on names the partners who get a share, which decides inside one statement whose booked times these are (record_lists/partner_windows.sql)

## marketing

Rules, coupons, promotions, flows and sales channels

Run admitted adjustments through versioned facts rather than direct catalogue and buyer reads.

- Required · automation, core, identity, shop
- Optional · b2b, catalog, inference, pricing
- Optional via `veyndo_marketing::ports::CompanyCatalog` · b2b
- Forbidden direct dependencies · `apps`, `b2b`, `checkout`, `connectors`, `customers`, `host`, `intelligence`, `inventory`, `orders`, `payments`, `pos`, `protocols`, `shipping`, `studio`
- Owned tables · `automation_inputs`, `channel_previews`, `commerce_flows`, `commerce_promotions`, `commerce_rules`, `flow_jobs`, `flow_steps`, `promotion_uses`, `sales_channels`
- Published events · none
- UI surfaces · `admin`
- Checks · `marketing_accounts`

### Foreign table decisions

- `apps.app_packages` · read: stays: the configuration digest covers every installed app revision in one statement with rules, flows and promotions (configuration_digest.rs)
- `shop.commerce_overrides` · read: stays: merchant reports read channel settings overrides inside the report snapshot transaction (report_channels.rs)
- `core.outbox` · read: stays: a run has no time of its own; the runs since a release are counted by the time of their events in one statement (flow_jobs.rs)

## orders

Order state, fulfilment, receipts, documents and merchant order work

Expose immutable terms and independent fulfilment steps. Move optional effects to participant ports.

- Required · core, identity, pricing, shop
- Optional · b2b, catalog, customers, inventory, shipping
- Optional via `veyndo_orders::ports::PurchaseBudgets` · b2b
- Optional via `veyndo_orders::ports::OrderReservations` · inventory
- Optional via `veyndo_orders::ports::OrderAccounts` · customers
- Optional via `veyndo_orders::ports::ParcelAllocation` · shipping
- Forbidden direct dependencies · `apps`, `automation`, `b2b`, `checkout`, `connectors`, `customers`, `host`, `inference`, `intelligence`, `inventory`, `marketing`, `payments`, `pos`, `protocols`, `shipping`, `studio`
- Owned tables · `business_model_agreements`, `business_model_definitions`, `commerce_write_authority`, `company_logos`, `company_overrides`, `order_activity`, `order_daily_totals`, `order_entitlements`, `order_product_sales`, `order_projection_state`, `order_receipts`, `order_rentals`, `order_state_machines`, `order_total_deltas`, `order_totals`, `order_transition_requests`, `orders`, `receipt_counters`, `receipt_settings`
- Published events · `agreement.committed.v1.json`, `commerce.model.compiled.v1.json`, `delivery.split.v1.json`, `delivery.state_changed.v1.json`, `document.created.v1.json`, `entitlement.changed.v1.json`, `obligation.overdue.v1.json`, `obligation.satisfied.v1.json`, `order.custom_fields_changed.v1.json`, `order.return_changed.v1.json`, `order.state_changed.v1.json`, `order.updated.v1.json`, `payment.state_changed.v1.json`, `rental.handed_over.v1.json`, `rental.returned.v1.json`, `settings.master_data_changed.v1.json`, `usage.period_closed.v1.json`
- UI surfaces · `admin`
- Checks · `order_projections`

### Foreign table decisions

- `inventory.capacity_allocations` · read: a rental is due back when the window held for it ends; the list filters by that moment in the paged statement (record_lists/rentals.sql)
- `core.kernel_agreement_names` · read: the record lists filter by the model an order follows, which the names of its agreement carry, inside the one paged statement (record_lists/rentals.sql, record_lists/entitlements.sql)
- `core.kernel_agreements` · read: the record lists filter by the model an order follows, which only its agreement names, inside the one paged statement (record_lists/rentals.sql, record_lists/entitlements.sql)
- `core.kernel_attestations` · read: a rental whose part of the offer was withdrawn is over, which only the fact on its agreement says, inside the one paged statement (record_lists/rentals.sql)
- `core.kernel_billing_schedule` · read: how many billing periods are over and still open, for the health of the shop (deadlines.rs)
- `core.kernel_meter_readings` · read: usage an agreement has not been billed for, for rules and flows (owed_facts.rs)
- `core.kernel_obligations` · read: the agreement list names the obligations that can be settled now next to each agreement (record_lists/agreements.sql)
- `core.kernel_quotes` · read: the deposit of a rental is in the currency the order was quoted in (record_lists/rentals.sql)
- `core.kernel_state_events` · read: how many billing periods of an agreement are closed, for rules and flows (owed_facts.rs)
- `catalog.order_downloads` · read: reads download grants to project an order for the buyer (downloads.rs)
- `catalog.product_assets` · read: reads product asset metadata in the same statement as product rows (downloads.rs)
- `marketing.sales_channels` · read: reads the sales channel document (kind, activity, catalogue scope) to admit the request channel inside the same statement (company.rs, company_logos.rs)

## payments

Provider-independent payment ledger, captures, refunds and provider workers

Separate renewal dates and provider effects from product identity. Keep a single ledger.

- Required · core, identity, orders, pricing, shop
- Optional · automation, inventory
- Optional via `veyndo_payments::ports::PaymentReservations` · inventory
- Forbidden direct dependencies · `apps`, `b2b`, `catalog`, `checkout`, `connectors`, `customers`, `host`, `inference`, `intelligence`, `inventory`, `marketing`, `pos`, `protocols`, `shipping`, `studio`
- Owned tables · `agent_payment_approvals`, `agent_payment_policies`, `agent_payments`, `order_settlement_repayments`, `order_settlement_splits`, `payment_attempts`, `payment_consents`, `payment_disputes`, `payment_inbox`, `payment_instruments`, `payment_jobs`, `payment_provider_accounts`, `payment_receipt_claims`, `payment_refunds`, `payment_risk_assessments`, `payment_risk_policies`, `payment_subscription_cycles`, `payment_subscription_plans`, `payment_subscriptions`, `payment_terminal_readers`
- Published events · `payment.captured.v1.json`, `payment.clarification_required.v1.json`, `payment.dispute.created.v1.json`, `payment.dispute.evidence_submitted.v1.json`, `payment.dispute.lost.v1.json`, `payment.dispute.updated.v1.json`, `payment.dispute.won.v1.json`, `payment.instructions.available.v1.json`, `payment.instrument.revoked.v1.json`, `payment.updated.v1.json`, `payout.recovered.v1.json`, `payout.released.v1.json`, `risk.approved.v1.json`, `risk.assessed.v1.json`, `risk.chargeback.v1.json`, `risk.claim_submitted.v1.json`, `risk.declined.v1.json`, `risk.review_required.v1.json`, `subscription.action_required.v1.json`, `subscription.cancelled.v1.json`, `subscription.created.v1.json`, `subscription.paused.v1.json`, `subscription.payment_failed.v1.json`, `subscription.renewed.v1.json`, `subscription.resumed.v1.json`
- UI surfaces · `admin`
- Checks · `payments`

### Foreign table decisions

- `apps.app_packages` · read: reads installed package manifests and their active flag to admit app-provided actions, tools or providers in the same transaction (capture_configuration.rs, provider_registry.rs, providers.rs, saved_instruments.rs)
- `customers.customers` · read: the merchant subscription list shows each subscriber's email next to the subscription in one statement (subscriptions.rs)
- `core.kernel_agreement_names` · read: the record lists filter by the model an order follows, which the names of its agreement carry, inside the one paged statement (split_list/splits.sql)
- `core.kernel_agreements` · read: the record lists filter by the model an order follows, which only its agreement names, inside the one paged statement (split_list/splits.sql)
- `core.kernel_attestations` · read: the payments of a billed period name the split that divides them, so an order finds the splits of its periods (split_list.rs)
- `core.kernel_outbox_effects` · read: a kernel effect that moves money ends with its payment job, so the payment worker looks for open effects whose job has ended (kernel_effects.rs); the kernel store writes the result
- `catalog.products` · read: subscription plans are keyed by product; a plan edit checks the product exists and plan and subscription lists show its name (subscriptions.rs)
- `marketing.sales_channels` · read: method discovery reads whether the request channel is a POS register, inside the same provider registry statement, so card-terminal methods stay off storefronts (provider_registry.rs)

## pos

Point-of-sale register adapters

Route register commands through the selected checkout and optional receipt adapters.

- Required · checkout, core, identity, shop
- Optional · catalog, customers, intelligence, marketing, orders, payments, pricing
- Forbidden direct dependencies · `apps`, `automation`, `b2b`, `connectors`, `host`, `inference`, `inventory`, `protocols`, `shipping`, `studio`
- Owned tables · none
- Published events · `payment.state_changed.v1.json`, `pos.customer_selected.v1.json`, `pos.discount_changed.v1.json`, `pos.sale_completed.v1.json`, `pos.sale_created.v1.json`
- UI surfaces · `admin`
- Checks · `pos`

## pricing

Money, price calculation, discounts, currencies, taxes and customer groups

Receive the admitted context from the host. Return exact prices and provenance.

- Required · core
- Optional · identity
- Forbidden direct dependencies · `apps`, `automation`, `b2b`, `catalog`, `checkout`, `connectors`, `customers`, `host`, `inference`, `intelligence`, `inventory`, `marketing`, `orders`, `payments`, `pos`, `protocols`, `shipping`, `shop`, `studio`
- Owned tables · `commerce_customer_groups`, `currency_price_jobs`, `usage_measurements`, `usage_period_ratings`, `usage_periods`
- Published events · none
- UI surfaces · none
- Checks · `currencies`

### Foreign table decisions

- `core.kernel_agreement_names` · read: the record lists filter by the model an order follows, which the names of its agreement carry, inside the one paged statement (usage_periods/periods.sql)
- `core.kernel_agreement_terms` · read: whether an agreement states a tariff decides if its period can be billed, inside the same paged statement (usage_periods/periods.sql)
- `core.kernel_agreements` · read: the record lists filter by the model an order follows, which only its agreement names, inside the one paged statement (usage_periods/periods.sql)
- `core.kernel_ledger_accounts` · read: what a buyer has paid of a bill stands on an account of the ledger, shown inside the same paged statement (usage_periods/periods.sql)
- `core.kernel_state_events` · read: whether the shop or a member closed a period, inside the same paged statement (usage_periods/periods.sql)
- `payments.payment_subscriptions` · read: a metered period names its subscription, and the subscription names the order whose agreement carries the model (usage_periods/periods.sql)

## protocols

MCP, UCP, onX and the shared capability dispatch; adapters without business rules

Project only installed operations through each transport and recheck admission on invocation.

- Required · core, identity
- Host · apps, catalog, checkout, customers, host, inference, intelligence, orders, pricing, shop
- Forbidden direct dependencies · `automation`, `b2b`, `connectors`, `inventory`, `marketing`, `payments`, `pos`, `shipping`, `studio`
- Owned tables · none
- Published events · none
- UI surfaces · none
- Checks · `protocols`

## shipping

Delivery methods, delivery splits and carrier booking

Bind delivery choices only to obligations that require transport.

- Required · core, pricing
- Optional · identity
- Projection · shop
- Forbidden direct dependencies · `apps`, `automation`, `b2b`, `catalog`, `checkout`, `connectors`, `customers`, `host`, `inference`, `intelligence`, `inventory`, `marketing`, `orders`, `payments`, `pos`, `protocols`, `studio`
- Owned tables · none
- Published events · none
- UI surfaces · none
- Checks · `shipment_workflows`

## shop

Shop configuration, countries, regions, domains, legal texts and the operator control plane

Resolve channel features from installed providers instead of a fixed settings bundle.

- Required · core, identity
- Optional · catalog, inventory, pricing, shipping
- Optional via `veyndo_shop::ports::SettingsGuards` · shipping
- Forbidden direct dependencies · `apps`, `automation`, `b2b`, `checkout`, `connectors`, `customers`, `host`, `inference`, `intelligence`, `marketing`, `orders`, `payments`, `pos`, `protocols`, `shipping`, `studio`
- Owned tables · `commerce_overrides`, `commerce_settings`, `consumer_request_reviews`, `consumer_requests`, `hosted_frontends`, `languages`, `legal_acceptances`, `platform_ai`, `platform_audit`, `platform_operators`, `privacy_consent_log`, `privacy_consents`
- Published events · `cache.invalidate.v1.json`, `commerce.configured.v1.json`, `consumer.request.reviewed.v1.json`, `consumer.{kind}.requested.v1.json`
- UI surfaces · `admin`, `storefront`
- Checks · `company_settings`

### Foreign table decisions

- `marketing.sales_channels` · read: stays: access_snapshot.sql and settings_snapshot.sql admit the request channel inside one statement with the shop status and settings; public_version.sql keys public responses on the channel revision; the operator list counts active channels with each shop page (access_snapshot.sql, operator_control.rs, operator_metrics.rs, public_version.sql, settings.rs, settings_snapshot.sql)

## studio

Merchant overview, reports, private staging shops and history

Assemble admitted views from contributed resources and tasks. Retain review and staged publication.

- Required · core, identity, shop
- Optional · apps, b2b, checkout, intelligence
- Projection · catalog, customers, inference, marketing, orders, pricing
- Optional via `veyndo_studio::ports::ReleaseHost` · b2b
- Forbidden direct dependencies · `automation`, `b2b`, `connectors`, `host`, `inventory`, `payments`, `pos`, `protocols`, `shipping`
- Owned tables · `bulk_export_chunks`, `bulk_exports`, `business_origins`, `catalog_import_rows`, `catalog_imports`, `entity_history`, `glass_audit_screenshots`, `glass_browser_audits`, `glass_build_runs`, `glass_deployments`, `glass_experience_artifacts`, `release_manifests`, `release_unit_values`, `shop_releases`, `studio_views`, `studio_workspace_versions`, `studio_workspaces`
- Published events · `catalog.import.completed.v1.json`, `catalog.import.progressed.v1.json`, `merchant.change.applied.v1.json`, `migration.record.imported.v1.json`, `order.workflow.updated.v1.json`, `product.created.v1.json`, `product.published.v1.json`, `product.updated.v1.json`, `shop.release.published.v1.json`
- UI surfaces · `admin`
- Checks · `workspace_roles`

### Foreign table decisions

- `checkout.carts` · read: the merchant report source joins each order's cart for its channel attribution in one read-snapshot statement (reports/source.sql)
- `customers.customers` · read: the CRM directory page merges registered customers with guest order contacts in one keyset statement with optional filters and app extension predicates (customer_directory.sql, customer_directory_default.sql)
- `orders.orders` · read: the CRM directory page derives guest contacts from orders and the report source aggregates orders, each in one statement (customer_directory.sql, customer_directory_default.sql, reports/source.sql)
- `payments.payment_attempts` · read: the report source joins refund and simulation state of each order's payment attempt in the same read-snapshot statement (reports/source.sql)
- `marketing.sales_channels` · read: the report source joins the channel kind of each order in the same read-snapshot statement (reports/source.sql)
