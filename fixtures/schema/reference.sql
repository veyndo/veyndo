-- schema
ALTER SEQUENCE public.app_action_log_id_seq OWNED BY public.app_action_log.id;

ALTER SEQUENCE public.chat_messages_id_seq OWNED BY public.chat_messages.id;

ALTER SEQUENCE public.entity_history_id_seq OWNED BY public.entity_history.id;

ALTER SEQUENCE public.order_activity_id_seq OWNED BY public.order_activity.id;

ALTER SEQUENCE public.order_product_sales_id_seq OWNED BY public.order_product_sales.id;

ALTER SEQUENCE public.order_total_deltas_id_seq OWNED BY public.order_total_deltas.id;

ALTER SEQUENCE public.outbox_dispatch_sequence OWNED BY public.outbox_tenant_dispatch.served_order;

ALTER SEQUENCE public.outbox_id_seq OWNED BY public.outbox.id;

ALTER SEQUENCE public.platform_audit_id_seq OWNED BY public.platform_audit.id;

ALTER TABLE ONLY public.agent_gateway_settings
    ADD CONSTRAINT agent_gateway_settings_pkey PRIMARY KEY (tenant);

ALTER TABLE ONLY public.agent_gateway_settings FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.agent_identity_keys
    ADD CONSTRAINT agent_identity_keys_pkey PRIMARY KEY (tenant, scheme, key_id);

ALTER TABLE ONLY public.agent_identity_keys FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.agent_link_purchases
    ADD CONSTRAINT agent_link_purchases_link_fkey FOREIGN KEY (tenant, link_id) REFERENCES public.agent_links(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.agent_link_purchases
    ADD CONSTRAINT agent_link_purchases_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.agent_link_purchases FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.agent_links
    ADD CONSTRAINT agent_links_agent_fkey FOREIGN KEY (tenant, agent_id) REFERENCES public.personal_agents(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.agent_links
    ADD CONSTRAINT agent_links_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.agent_links FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.agent_payment_approvals
    ADD CONSTRAINT agent_payment_approvals_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.agent_payment_approvals FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.agent_payment_policies
    ADD CONSTRAINT agent_payment_policies_pkey PRIMARY KEY (tenant, agent);

ALTER TABLE ONLY public.agent_payment_policies FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.agent_payments
    ADD CONSTRAINT agent_payments_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.agent_payments
    ADD CONSTRAINT agent_payments_tenant_attempt_id_fkey FOREIGN KEY (tenant, attempt_id) REFERENCES public.payment_attempts(tenant, id);

ALTER TABLE ONLY public.agent_payments FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.agent_signature_nonces
    ADD CONSTRAINT agent_signature_nonces_pkey PRIMARY KEY (tenant, scheme, key_id, nonce);

ALTER TABLE ONLY public.agent_signature_nonces FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.ai_price_budget
    ADD CONSTRAINT ai_price_budget_pkey PRIMARY KEY (tenant, day, product_id);

ALTER TABLE ONLY public.ai_price_budget
    ADD CONSTRAINT ai_price_budget_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.ai_price_budget
    ADD CONSTRAINT ai_price_budget_tenant_product_id_fkey FOREIGN KEY (tenant, product_id) REFERENCES public.products(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.ai_price_budget
    ADD CONSTRAINT ai_price_budget_tenant_task_id_fkey FOREIGN KEY (tenant, task_id) REFERENCES public.tasks(tenant, id);

ALTER TABLE ONLY public.ai_price_budget FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.api_idempotency_keys
    ADD CONSTRAINT api_idempotency_keys_pkey PRIMARY KEY (tenant, scope, key);

ALTER TABLE ONLY public.api_idempotency_keys
    ADD CONSTRAINT api_idempotency_keys_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.api_idempotency_keys FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.app_action_log
    ADD CONSTRAINT app_action_log_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.app_action_log
    ADD CONSTRAINT app_action_log_tenant_app_fkey FOREIGN KEY (tenant, app) REFERENCES public.app_packages(tenant, id);

ALTER TABLE ONLY public.app_action_log ALTER COLUMN id SET DEFAULT nextval('public.app_action_log_id_seq'::regclass);

ALTER TABLE ONLY public.app_action_log FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.app_deliveries
    ADD CONSTRAINT app_deliveries_event_id_fkey FOREIGN KEY (event_id) REFERENCES public.outbox(id);

ALTER TABLE ONLY public.app_deliveries
    ADD CONSTRAINT app_deliveries_event_scope FOREIGN KEY (tenant, event_id) REFERENCES public.outbox(tenant, id);

ALTER TABLE ONLY public.app_deliveries
    ADD CONSTRAINT app_deliveries_pkey PRIMARY KEY (tenant, app, event_id);

ALTER TABLE ONLY public.app_deliveries
    ADD CONSTRAINT app_deliveries_tenant_app_fkey FOREIGN KEY (tenant, app) REFERENCES public.app_packages(tenant, id);

ALTER TABLE ONLY public.app_deliveries FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.app_evidence
    ADD CONSTRAINT app_evidence_pkey PRIMARY KEY (tenant, app, source_id);

ALTER TABLE ONLY public.app_evidence
    ADD CONSTRAINT app_evidence_tenant_app_fkey FOREIGN KEY (tenant, app) REFERENCES public.app_packages(tenant, id);

ALTER TABLE ONLY public.app_evidence
    ADD CONSTRAINT app_evidence_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.app_evidence FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.app_export_cursors
    ADD CONSTRAINT app_export_cursors_pkey PRIMARY KEY (tenant, app);

ALTER TABLE ONLY public.app_export_cursors FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.app_jobs
    ADD CONSTRAINT app_jobs_pkey PRIMARY KEY (tenant, app, id);

ALTER TABLE ONLY public.app_jobs
    ADD CONSTRAINT app_jobs_tenant_app_fkey FOREIGN KEY (tenant, app) REFERENCES public.app_packages(tenant, id);

ALTER TABLE ONLY public.app_jobs
    ADD CONSTRAINT app_jobs_tenant_app_request_key_key UNIQUE (tenant, app, request_key);

ALTER TABLE ONLY public.app_jobs FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.app_models
    ADD CONSTRAINT app_models_pkey PRIMARY KEY (tenant, app, entity);

ALTER TABLE ONLY public.app_models
    ADD CONSTRAINT app_models_tenant_app_fkey FOREIGN KEY (tenant, app) REFERENCES public.app_packages(tenant, id) DEFERRABLE INITIALLY DEFERRED;

ALTER TABLE ONLY public.app_models FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.app_packages
    ADD CONSTRAINT app_packages_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.app_packages
    ADD CONSTRAINT app_packages_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.app_packages FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.app_record_indexes
    ADD CONSTRAINT app_record_indexes_pkey PRIMARY KEY (tenant, app, entity, field, record_id);

ALTER TABLE ONLY public.app_record_indexes
    ADD CONSTRAINT app_record_indexes_tenant_app_entity_record_id_fkey FOREIGN KEY (tenant, app, entity, record_id) REFERENCES public.app_records(tenant, app, entity, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.app_record_indexes FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.app_record_named_versions
    ADD CONSTRAINT app_record_named_versions_pkey PRIMARY KEY (tenant, app, entity, record_id, revision);

ALTER TABLE ONLY public.app_record_named_versions
    ADD CONSTRAINT app_record_named_versions_tenant_app_fkey FOREIGN KEY (tenant, app) REFERENCES public.app_packages(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.app_record_named_versions FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.app_record_references
    ADD CONSTRAINT app_record_references_pkey PRIMARY KEY (tenant, app, entity, record_id, field, "position");

ALTER TABLE ONLY public.app_record_references
    ADD CONSTRAINT app_record_references_tenant_app_entity_record_id_fkey FOREIGN KEY (tenant, app, entity, record_id) REFERENCES public.app_records(tenant, app, entity, id) ON DELETE CASCADE DEFERRABLE INITIALLY DEFERRED;

ALTER TABLE ONLY public.app_record_references
    ADD CONSTRAINT app_record_references_tenant_app_target_entity_target_id_fkey FOREIGN KEY (tenant, app, target_entity, target_id) REFERENCES public.app_records(tenant, app, entity, id) DEFERRABLE INITIALLY DEFERRED;

ALTER TABLE ONLY public.app_record_references
    ADD CONSTRAINT app_record_references_tenant_asset_id_fkey FOREIGN KEY (tenant, asset_id) REFERENCES public.product_assets(tenant, id);

ALTER TABLE ONLY public.app_record_references
    ADD CONSTRAINT app_record_references_tenant_channel_id_fkey FOREIGN KEY (tenant, channel_id) REFERENCES public.sales_channels(tenant, id);

ALTER TABLE ONLY public.app_record_references
    ADD CONSTRAINT app_record_references_tenant_company_id_fkey FOREIGN KEY (tenant, company_id) REFERENCES public.b2b_companies(tenant, id);

ALTER TABLE ONLY public.app_record_references
    ADD CONSTRAINT app_record_references_tenant_customer_id_fkey FOREIGN KEY (tenant, customer_id) REFERENCES public.customers(tenant, id);

ALTER TABLE ONLY public.app_record_references
    ADD CONSTRAINT app_record_references_tenant_order_id_fkey FOREIGN KEY (tenant, order_id) REFERENCES public.orders(tenant, id);

ALTER TABLE ONLY public.app_record_references
    ADD CONSTRAINT app_record_references_tenant_product_id_fkey FOREIGN KEY (tenant, product_id) REFERENCES public.products(tenant, id);

ALTER TABLE ONLY public.app_record_references
    ADD CONSTRAINT app_record_references_tenant_unit_id_fkey FOREIGN KEY (tenant, unit_id) REFERENCES public.b2b_units(tenant, id);

ALTER TABLE ONLY public.app_record_references FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.app_record_versions
    ADD CONSTRAINT app_record_versions_pkey PRIMARY KEY (tenant, app, entity, record_id, revision);

ALTER TABLE ONLY public.app_record_versions
    ADD CONSTRAINT app_record_versions_tenant_app_fkey FOREIGN KEY (tenant, app) REFERENCES public.app_packages(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.app_record_versions FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.app_records
    ADD CONSTRAINT app_records_pkey PRIMARY KEY (tenant, app, entity, id);

ALTER TABLE ONLY public.app_records
    ADD CONSTRAINT app_records_tenant_app_entity_fkey FOREIGN KEY (tenant, app, entity) REFERENCES public.app_models(tenant, app, entity);

ALTER TABLE ONLY public.app_records FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.app_schedule_runs
    ADD CONSTRAINT app_schedule_runs_event_id_fkey FOREIGN KEY (event_id) REFERENCES public.outbox(id);

ALTER TABLE ONLY public.app_schedule_runs
    ADD CONSTRAINT app_schedule_runs_pkey PRIMARY KEY (tenant, app, schedule, due);

ALTER TABLE ONLY public.app_schedule_runs
    ADD CONSTRAINT schedule_runs_event_scope FOREIGN KEY (tenant, event_id) REFERENCES public.outbox(tenant, id);

ALTER TABLE ONLY public.app_schedule_runs FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.app_schedules
    ADD CONSTRAINT app_schedules_pkey PRIMARY KEY (tenant, app, id);

ALTER TABLE ONLY public.app_schedules
    ADD CONSTRAINT app_schedules_tenant_app_fkey FOREIGN KEY (tenant, app) REFERENCES public.app_packages(tenant, id);

ALTER TABLE ONLY public.app_schedules FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.app_schema_history
    ADD CONSTRAINT app_schema_history_pkey PRIMARY KEY (tenant, app, to_version);

ALTER TABLE ONLY public.app_schema_history
    ADD CONSTRAINT app_schema_history_tenant_app_fkey FOREIGN KEY (tenant, app) REFERENCES public.app_packages(tenant, id);

ALTER TABLE ONLY public.app_schema_history FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.app_service_secrets
    ADD CONSTRAINT app_service_secrets_pkey PRIMARY KEY (tenant, app, kind);

ALTER TABLE ONLY public.app_service_secrets
    ADD CONSTRAINT app_service_secrets_tenant_app_fkey FOREIGN KEY (tenant, app) REFERENCES public.app_packages(tenant, id);

ALTER TABLE ONLY public.app_service_secrets FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.app_storage_usage
    ADD CONSTRAINT app_storage_usage_pkey PRIMARY KEY (tenant, app);

ALTER TABLE ONLY public.app_storage_usage
    ADD CONSTRAINT app_storage_usage_tenant_app_fkey FOREIGN KEY (tenant, app) REFERENCES public.app_packages(tenant, id);

ALTER TABLE ONLY public.app_storage_usage FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.app_surface_grants
    ADD CONSTRAINT app_surface_grants_pkey PRIMARY KEY (tenant, token_hash);

ALTER TABLE ONLY public.app_surface_grants
    ADD CONSTRAINT app_surface_grants_tenant_app_fkey FOREIGN KEY (tenant, app) REFERENCES public.app_packages(tenant, id);

ALTER TABLE ONLY public.app_surface_grants FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.app_versions
    ADD CONSTRAINT app_versions_pkey PRIMARY KEY (tenant, app, version);

ALTER TABLE ONLY public.app_versions FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.app_webhook_receipts
    ADD CONSTRAINT app_webhook_receipts_event_id_fkey FOREIGN KEY (event_id) REFERENCES public.outbox(id);

ALTER TABLE ONLY public.app_webhook_receipts
    ADD CONSTRAINT app_webhook_receipts_pkey PRIMARY KEY (tenant, app, webhook, request_key);

ALTER TABLE ONLY public.app_webhook_receipts
    ADD CONSTRAINT webhook_receipts_event_scope FOREIGN KEY (tenant, event_id) REFERENCES public.outbox(tenant, id);

ALTER TABLE ONLY public.app_webhook_receipts FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.auth_attempt_buckets
    ADD CONSTRAINT auth_attempt_buckets_pkey PRIMARY KEY (key);

ALTER TABLE ONLY public.automation_inputs
    ADD CONSTRAINT automation_inputs_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.automation_inputs FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.b2b_approvals
    ADD CONSTRAINT b2b_approvals_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.b2b_approvals
    ADD CONSTRAINT b2b_approvals_tenant_cart_id_fingerprint_key UNIQUE (tenant, cart_id, fingerprint);

ALTER TABLE ONLY public.b2b_approvals
    ADD CONSTRAINT b2b_approvals_tenant_cart_id_fkey FOREIGN KEY (tenant, cart_id) REFERENCES public.carts(tenant, id);

ALTER TABLE ONLY public.b2b_approvals
    ADD CONSTRAINT b2b_approvals_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.b2b_approvals
    ADD CONSTRAINT b2b_approvals_tenant_unit_id_buyer_id_fkey FOREIGN KEY (tenant, unit_id, buyer_id) REFERENCES public.b2b_members(tenant, unit_id, customer_id);

ALTER TABLE ONLY public.b2b_approvals FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.b2b_budget_allocations
    ADD CONSTRAINT b2b_budget_allocations_pkey PRIMARY KEY (tenant, order_id);

ALTER TABLE ONLY public.b2b_budget_allocations
    ADD CONSTRAINT b2b_budget_allocations_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.b2b_budget_allocations
    ADD CONSTRAINT b2b_budget_allocations_tenant_order_id_fkey FOREIGN KEY (tenant, order_id) REFERENCES public.orders(tenant, id);

ALTER TABLE ONLY public.b2b_budget_allocations
    ADD CONSTRAINT b2b_budget_allocations_tenant_unit_id_fkey FOREIGN KEY (tenant, unit_id) REFERENCES public.b2b_units(tenant, id);

ALTER TABLE ONLY public.b2b_budget_allocations FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.b2b_catalog
    ADD CONSTRAINT b2b_catalog_pkey PRIMARY KEY (tenant, unit_id, product_id);

ALTER TABLE ONLY public.b2b_catalog
    ADD CONSTRAINT b2b_catalog_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.b2b_catalog
    ADD CONSTRAINT b2b_catalog_tenant_product_id_fkey FOREIGN KEY (tenant, product_id) REFERENCES public.products(tenant, id);

ALTER TABLE ONLY public.b2b_catalog
    ADD CONSTRAINT b2b_catalog_tenant_unit_id_fkey FOREIGN KEY (tenant, unit_id) REFERENCES public.b2b_units(tenant, id);

ALTER TABLE ONLY public.b2b_catalog FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.b2b_companies
    ADD CONSTRAINT b2b_companies_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.b2b_companies
    ADD CONSTRAINT b2b_companies_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.b2b_companies FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.b2b_lists
    ADD CONSTRAINT b2b_lists_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.b2b_lists
    ADD CONSTRAINT b2b_lists_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.b2b_lists
    ADD CONSTRAINT b2b_lists_tenant_unit_id_owner_id_fkey FOREIGN KEY (tenant, unit_id, owner_id) REFERENCES public.b2b_members(tenant, unit_id, customer_id);

ALTER TABLE ONLY public.b2b_lists FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.b2b_members
    ADD CONSTRAINT b2b_members_pkey PRIMARY KEY (tenant, unit_id, customer_id);

ALTER TABLE ONLY public.b2b_members
    ADD CONSTRAINT b2b_members_tenant_customer_id_fkey FOREIGN KEY (tenant, customer_id) REFERENCES public.customers(tenant, id);

ALTER TABLE ONLY public.b2b_members
    ADD CONSTRAINT b2b_members_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.b2b_members
    ADD CONSTRAINT b2b_members_tenant_unit_id_fkey FOREIGN KEY (tenant, unit_id) REFERENCES public.b2b_units(tenant, id);

ALTER TABLE ONLY public.b2b_members FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.b2b_quotes
    ADD CONSTRAINT b2b_quotes_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.b2b_quotes
    ADD CONSTRAINT b2b_quotes_tenant_cart_id_fkey FOREIGN KEY (tenant, cart_id) REFERENCES public.carts(tenant, id);

ALTER TABLE ONLY public.b2b_quotes
    ADD CONSTRAINT b2b_quotes_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.b2b_quotes
    ADD CONSTRAINT b2b_quotes_tenant_unit_id_buyer_id_fkey FOREIGN KEY (tenant, unit_id, buyer_id) REFERENCES public.b2b_members(tenant, unit_id, customer_id);

ALTER TABLE ONLY public.b2b_quotes FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.b2b_units
    ADD CONSTRAINT b2b_units_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.b2b_units
    ADD CONSTRAINT b2b_units_tenant_company_id_fkey FOREIGN KEY (tenant, company_id) REFERENCES public.b2b_companies(tenant, id);

ALTER TABLE ONLY public.b2b_units
    ADD CONSTRAINT b2b_units_tenant_company_id_id_key UNIQUE (tenant, company_id, id);

ALTER TABLE ONLY public.b2b_units
    ADD CONSTRAINT b2b_units_tenant_company_id_parent_id_fkey FOREIGN KEY (tenant, company_id, parent_id) REFERENCES public.b2b_units(tenant, company_id, id) DEFERRABLE;

ALTER TABLE ONLY public.b2b_units
    ADD CONSTRAINT b2b_units_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.b2b_units FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.bulk_export_chunks
    ADD CONSTRAINT bulk_export_chunks_export_fkey FOREIGN KEY (tenant, export_id) REFERENCES public.bulk_exports(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.bulk_export_chunks
    ADD CONSTRAINT bulk_export_chunks_pkey PRIMARY KEY (tenant, export_id, seq);

ALTER TABLE ONLY public.bulk_export_chunks FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.bulk_exports
    ADD CONSTRAINT bulk_exports_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.bulk_exports
    ADD CONSTRAINT bulk_exports_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.bulk_exports FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.business_model_agreements
    ADD CONSTRAINT business_model_agreements_pkey PRIMARY KEY (tenant, agreement_id);

ALTER TABLE ONLY public.business_model_agreements FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.business_model_definitions
    ADD CONSTRAINT business_model_definitions_pkey PRIMARY KEY (tenant, model_id, version);

ALTER TABLE ONLY public.business_model_definitions FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.business_origins
    ADD CONSTRAINT business_origins_pkey PRIMARY KEY (tenant, publisher, name);

ALTER TABLE ONLY public.business_origins FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.capacity_allocations
    ADD CONSTRAINT capacity_allocations_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.capacity_allocations FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.capacity_pools
    ADD CONSTRAINT capacity_pools_pkey PRIMARY KEY (tenant, resource_key);

ALTER TABLE ONLY public.capacity_pools FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.carts
    ADD CONSTRAINT carts_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.carts
    ADD CONSTRAINT carts_sales_channel_tenant_fk FOREIGN KEY (tenant, sales_channel_id) REFERENCES public.sales_channels(tenant, id);

ALTER TABLE ONLY public.carts
    ADD CONSTRAINT carts_tenant_id_key UNIQUE (tenant, id);

ALTER TABLE ONLY public.carts
    ADD CONSTRAINT carts_token_key UNIQUE (token);

ALTER TABLE ONLY public.carts FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.catalog_import_rows
    ADD CONSTRAINT catalog_import_rows_import_fkey FOREIGN KEY (tenant, import_id) REFERENCES public.catalog_imports(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.catalog_import_rows
    ADD CONSTRAINT catalog_import_rows_pkey PRIMARY KEY (tenant, import_id, row_no);

ALTER TABLE ONLY public.catalog_import_rows FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.catalog_imports
    ADD CONSTRAINT catalog_imports_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.catalog_imports
    ADD CONSTRAINT catalog_imports_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.catalog_imports FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.categories
    ADD CONSTRAINT categories_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.categories
    ADD CONSTRAINT categories_tenant_parent_id_fkey FOREIGN KEY (tenant, parent_id) REFERENCES public.categories(tenant, id) DEFERRABLE;

ALTER TABLE ONLY public.categories FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.category_tree
    ADD CONSTRAINT category_tree_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.category_tree FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.channel_metrics
    ADD CONSTRAINT channel_metrics_pkey PRIMARY KEY (tenant, channel);

ALTER TABLE ONLY public.channel_metrics FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.channel_metrics_hourly
    ADD CONSTRAINT channel_metrics_hourly_pkey PRIMARY KEY (tenant, channel, hour);

ALTER TABLE ONLY public.channel_metrics_hourly FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.channel_previews
    ADD CONSTRAINT channel_previews_pkey PRIMARY KEY (digest);

ALTER TABLE ONLY public.channel_previews
    ADD CONSTRAINT channel_previews_session_digest_fkey FOREIGN KEY (session_digest) REFERENCES public.user_sessions(digest) ON DELETE CASCADE;

ALTER TABLE ONLY public.channel_previews
    ADD CONSTRAINT channel_previews_tenant_channel_fkey FOREIGN KEY (tenant, channel) REFERENCES public.sales_channels(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.channel_previews FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.chat_messages
    ADD CONSTRAINT chat_messages_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.chat_messages
    ADD CONSTRAINT chat_messages_tenant_conversation_id_fkey FOREIGN KEY (tenant, conversation_id) REFERENCES public.conversations(tenant, id);

ALTER TABLE ONLY public.chat_messages ALTER COLUMN id SET DEFAULT nextval('public.chat_messages_id_seq'::regclass);

ALTER TABLE ONLY public.chat_messages FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.checkout_handoffs
    ADD CONSTRAINT checkout_handoffs_cart_id_fkey FOREIGN KEY (cart_id) REFERENCES public.carts(id);

ALTER TABLE ONLY public.checkout_handoffs
    ADD CONSTRAINT checkout_handoffs_cart_id_key UNIQUE (cart_id);

ALTER TABLE ONLY public.checkout_handoffs
    ADD CONSTRAINT checkout_handoffs_pkey PRIMARY KEY (digest);

ALTER TABLE ONLY public.checkout_handoffs
    ADD CONSTRAINT checkout_handoffs_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.checkout_handoffs
    ADD CONSTRAINT handoffs_cart_scope FOREIGN KEY (tenant, cart_id) REFERENCES public.carts(tenant, id);

ALTER TABLE ONLY public.checkout_handoffs FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.commerce_customer_groups
    ADD CONSTRAINT commerce_customer_groups_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.commerce_customer_groups FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.commerce_flows
    ADD CONSTRAINT commerce_flows_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.commerce_flows FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.commerce_migrations
    ADD CONSTRAINT commerce_migrations_pkey PRIMARY KEY (version);

ALTER TABLE ONLY public.commerce_overrides
    ADD CONSTRAINT commerce_overrides_pkey PRIMARY KEY (tenant, channel_id);

ALTER TABLE ONLY public.commerce_overrides
    ADD CONSTRAINT commerce_overrides_tenant_channel_id_fkey FOREIGN KEY (tenant, channel_id) REFERENCES public.sales_channels(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.commerce_overrides FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.commerce_promotions
    ADD CONSTRAINT commerce_promotions_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.commerce_promotions FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.commerce_rules
    ADD CONSTRAINT commerce_rules_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.commerce_rules FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.commerce_settings
    ADD CONSTRAINT commerce_settings_pkey PRIMARY KEY (tenant);

ALTER TABLE ONLY public.commerce_settings FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.commerce_write_authority
    ADD CONSTRAINT commerce_write_authority_pkey PRIMARY KEY (tenant);

ALTER TABLE ONLY public.commerce_write_authority FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.company_logos
    ADD CONSTRAINT company_logos_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.company_logos
    ADD CONSTRAINT company_logos_tenant_digest_key UNIQUE (tenant, digest);

ALTER TABLE ONLY public.company_logos
    ADD CONSTRAINT company_logos_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.company_logos FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.company_overrides
    ADD CONSTRAINT company_overrides_pkey PRIMARY KEY (tenant, channel_id);

ALTER TABLE ONLY public.company_overrides
    ADD CONSTRAINT company_overrides_tenant_channel_id_fkey FOREIGN KEY (tenant, channel_id) REFERENCES public.sales_channels(tenant, id);

ALTER TABLE ONLY public.company_overrides FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.connector_changes
    ADD CONSTRAINT connector_changes_pkey PRIMARY KEY (seq);

ALTER TABLE ONLY public.connector_changes
    ADD CONSTRAINT connector_changes_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.connector_changes FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.connector_config
    ADD CONSTRAINT connector_config_pkey PRIMARY KEY (tenant, app);

ALTER TABLE ONLY public.connector_config
    ADD CONSTRAINT connector_config_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.connector_config FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.connector_jobs
    ADD CONSTRAINT connector_jobs_pkey PRIMARY KEY (tenant, app, id);

ALTER TABLE ONLY public.connector_jobs
    ADD CONSTRAINT connector_jobs_tenant_app_fkey FOREIGN KEY (tenant, app) REFERENCES public.connector_limits(tenant, app) ON DELETE CASCADE;

ALTER TABLE ONLY public.connector_jobs FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.connector_limits
    ADD CONSTRAINT connector_limits_pkey PRIMARY KEY (tenant, app);

ALTER TABLE ONLY public.connector_limits
    ADD CONSTRAINT connector_limits_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.connector_limits FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.connector_oauth
    ADD CONSTRAINT connector_oauth_pkey PRIMARY KEY (digest);

ALTER TABLE ONLY public.connector_oauth
    ADD CONSTRAINT connector_oauth_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.connector_oauth FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.connector_sources
    ADD CONSTRAINT connector_sources_pkey PRIMARY KEY (tenant, app, id);

ALTER TABLE ONLY public.connector_sources
    ADD CONSTRAINT connector_sources_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.connector_sources FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.connector_stripe_accounts
    ADD CONSTRAINT connector_stripe_accounts_pkey PRIMARY KEY (tenant, environment, ref);

ALTER TABLE ONLY public.connector_stripe_accounts
    ADD CONSTRAINT connector_stripe_accounts_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.connector_stripe_accounts FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.connector_stripe_events
    ADD CONSTRAINT connector_stripe_events_pkey PRIMARY KEY (tenant, environment, event_id);

ALTER TABLE ONLY public.connector_stripe_events
    ADD CONSTRAINT connector_stripe_events_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.connector_stripe_events FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.connector_stripe_instruments
    ADD CONSTRAINT connector_stripe_instruments_pkey PRIMARY KEY (tenant, environment, reference);

ALTER TABLE ONLY public.connector_stripe_instruments
    ADD CONSTRAINT connector_stripe_instruments_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.connector_stripe_instruments FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.connector_stripe_intents
    ADD CONSTRAINT connector_stripe_intents_pkey PRIMARY KEY (tenant, environment, attempt_id);

ALTER TABLE ONLY public.connector_stripe_intents
    ADD CONSTRAINT connector_stripe_intents_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.connector_stripe_intents FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.connector_stripe_operations
    ADD CONSTRAINT connector_stripe_operations_pkey PRIMARY KEY (tenant, environment, attempt_id, kind, request_key);

ALTER TABLE ONLY public.connector_stripe_operations
    ADD CONSTRAINT connector_stripe_operations_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.connector_stripe_operations FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.consumer_request_reviews
    ADD CONSTRAINT consumer_request_reviews_pkey PRIMARY KEY (tenant, request_id, revision);

ALTER TABLE ONLY public.consumer_request_reviews
    ADD CONSTRAINT consumer_request_reviews_tenant_request_id_fkey FOREIGN KEY (tenant, request_id) REFERENCES public.consumer_requests(tenant, id);

ALTER TABLE ONLY public.consumer_request_reviews FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.consumer_requests
    ADD CONSTRAINT consumer_requests_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.consumer_requests
    ADD CONSTRAINT consumer_requests_tenant_cart_id_fkey FOREIGN KEY (tenant, cart_id) REFERENCES public.carts(tenant, id);

ALTER TABLE ONLY public.consumer_requests
    ADD CONSTRAINT consumer_requests_tenant_channel_id_fkey FOREIGN KEY (tenant, channel_id) REFERENCES public.sales_channels(tenant, id);

ALTER TABLE ONLY public.consumer_requests
    ADD CONSTRAINT consumer_requests_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.consumer_requests FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.conversations
    ADD CONSTRAINT conversations_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.conversations FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.currency_price_jobs
    ADD CONSTRAINT currency_price_jobs_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.currency_price_jobs
    ADD CONSTRAINT currency_price_jobs_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.currency_price_jobs FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.custom_types
    ADD CONSTRAINT custom_types_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.custom_types
    ADD CONSTRAINT custom_types_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.custom_types FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.customer_addresses
    ADD CONSTRAINT customer_addresses_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.customer_addresses
    ADD CONSTRAINT customer_addresses_tenant_email_fkey FOREIGN KEY (tenant, email) REFERENCES public.customers(tenant, email) ON DELETE CASCADE DEFERRABLE;

ALTER TABLE ONLY public.customer_addresses
    ADD CONSTRAINT customer_addresses_tenant_email_id_key UNIQUE (tenant, email, id);

ALTER TABLE ONLY public.customer_addresses FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.customer_sessions
    ADD CONSTRAINT customer_sessions_pkey PRIMARY KEY (digest);

ALTER TABLE ONLY public.customer_sessions
    ADD CONSTRAINT customer_sessions_tenant_email_fkey FOREIGN KEY (tenant, email) REFERENCES public.customers(tenant, email) ON DELETE CASCADE;

ALTER TABLE ONLY public.customer_sessions FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.customers
    ADD CONSTRAINT customers_pkey PRIMARY KEY (tenant, email);

ALTER TABLE ONLY public.customers
    ADD CONSTRAINT customers_sales_channel_tenant_fk FOREIGN KEY (tenant, sales_channel_id) REFERENCES public.sales_channels(tenant, id);

ALTER TABLE ONLY public.customers
    ADD CONSTRAINT customers_tenant_email_default_billing_address_id_fkey FOREIGN KEY (tenant, email, default_billing_address_id) REFERENCES public.customer_addresses(tenant, email, id) ON DELETE SET NULL (default_billing_address_id) DEFERRABLE;

ALTER TABLE ONLY public.customers
    ADD CONSTRAINT customers_tenant_email_default_shipping_address_id_fkey FOREIGN KEY (tenant, email, default_shipping_address_id) REFERENCES public.customer_addresses(tenant, email, id) ON DELETE SET NULL (default_shipping_address_id) DEFERRABLE;

ALTER TABLE ONLY public.customers
    ADD CONSTRAINT customers_tenant_id UNIQUE (tenant, id);

ALTER TABLE ONLY public.customers
    ADD CONSTRAINT customers_tenant_number UNIQUE (tenant, customer_number);

ALTER TABLE ONLY public.customers FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.developer_builds
    ADD CONSTRAINT builds_environment_scope FOREIGN KEY (tenant, environment) REFERENCES public.shop_environments(live_tenant, tenant);

ALTER TABLE ONLY public.developer_builds
    ADD CONSTRAINT developer_builds_environment_fkey FOREIGN KEY (environment) REFERENCES public.shop_environments(tenant);

ALTER TABLE ONLY public.developer_builds
    ADD CONSTRAINT developer_builds_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.developer_builds
    ADD CONSTRAINT developer_builds_tenant_app_version_key UNIQUE (tenant, app, version);

ALTER TABLE ONLY public.developer_builds
    ADD CONSTRAINT developer_builds_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.developer_builds FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.developer_drafts
    ADD CONSTRAINT developer_drafts_environment_tenant_fkey FOREIGN KEY (environment, tenant) REFERENCES public.shop_environments(tenant, live_tenant);

ALTER TABLE ONLY public.developer_drafts
    ADD CONSTRAINT developer_drafts_pkey PRIMARY KEY (tenant, actor_key, id);

ALTER TABLE ONLY public.developer_drafts
    ADD CONSTRAINT developer_drafts_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.developer_drafts FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.developer_jobs
    ADD CONSTRAINT developer_jobs_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.developer_jobs
    ADD CONSTRAINT developer_jobs_subject_key UNIQUE (tenant, kind, subject);

ALTER TABLE ONLY public.developer_jobs FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.developer_modules
    ADD CONSTRAINT developer_modules_pkey PRIMARY KEY (tenant, module, source_sha256);

ALTER TABLE ONLY public.developer_modules FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.developer_reviews
    ADD CONSTRAINT developer_reviews_build_fkey FOREIGN KEY (tenant, build_id) REFERENCES public.developer_builds(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.developer_reviews
    ADD CONSTRAINT developer_reviews_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.developer_reviews FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.embedding_generations
    ADD CONSTRAINT embedding_generations_pkey PRIMARY KEY (tenant);

ALTER TABLE ONLY public.embedding_generations
    ADD CONSTRAINT embedding_generations_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.embedding_generations FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.embedding_jobs
    ADD CONSTRAINT embedding_jobs_pkey PRIMARY KEY (tenant, kind, object_id);

ALTER TABLE ONLY public.embedding_jobs
    ADD CONSTRAINT embedding_jobs_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.embedding_jobs FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.embedding_turns
    ADD CONSTRAINT embedding_turns_pkey PRIMARY KEY (tenant);

ALTER TABLE ONLY public.embedding_turns
    ADD CONSTRAINT embedding_turns_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.embedding_turns FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.entity_history
    ADD CONSTRAINT entity_history_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.entity_history
    ADD CONSTRAINT entity_history_tenant_entity_entity_id_transaction_id_key UNIQUE (tenant, entity, entity_id, transaction_id);

ALTER TABLE ONLY public.entity_history ALTER COLUMN id SET DEFAULT nextval('public.entity_history_id_seq'::regclass);

ALTER TABLE ONLY public.entity_history FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.experiences
    ADD CONSTRAINT experiences_pkey PRIMARY KEY (tenant);

ALTER TABLE ONLY public.experiences FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.exposures
    ADD CONSTRAINT exposures_pkey PRIMARY KEY (tenant, session);

ALTER TABLE ONLY public.exposures FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.extensions
    ADD CONSTRAINT extensions_pkey PRIMARY KEY (tenant);

ALTER TABLE ONLY public.extensions FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.failed_builds
    ADD CONSTRAINT failed_builds_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.failed_builds
    ADD CONSTRAINT failed_builds_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.failed_builds FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.flow_jobs
    ADD CONSTRAINT flow_jobs_event_id_fkey FOREIGN KEY (event_id) REFERENCES public.outbox(id);

ALTER TABLE ONLY public.flow_jobs
    ADD CONSTRAINT flow_jobs_event_scope FOREIGN KEY (tenant, event_id) REFERENCES public.outbox(tenant, id);

ALTER TABLE ONLY public.flow_jobs
    ADD CONSTRAINT flow_jobs_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.flow_jobs
    ADD CONSTRAINT flow_jobs_tenant_flow_event_id_key UNIQUE (tenant, flow, event_id);

ALTER TABLE ONLY public.flow_jobs FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.flow_steps
    ADD CONSTRAINT flow_steps_job_fkey FOREIGN KEY (job) REFERENCES public.flow_jobs(id);

ALTER TABLE ONLY public.flow_steps
    ADD CONSTRAINT flow_steps_pkey PRIMARY KEY (job, node);

ALTER TABLE ONLY public.glass_audit_screenshots
    ADD CONSTRAINT glass_audit_screenshots_audit_fkey FOREIGN KEY (tenant, audit_id) REFERENCES public.glass_browser_audits(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.glass_audit_screenshots
    ADD CONSTRAINT glass_audit_screenshots_pkey PRIMARY KEY (tenant, audit_id, viewport);

ALTER TABLE ONLY public.glass_audit_screenshots FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.glass_browser_audits
    ADD CONSTRAINT glass_browser_audits_artifact_fkey FOREIGN KEY (tenant, artifact_digest) REFERENCES public.glass_experience_artifacts(tenant, digest) ON DELETE CASCADE;

ALTER TABLE ONLY public.glass_browser_audits
    ADD CONSTRAINT glass_browser_audits_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.glass_browser_audits
    ADD CONSTRAINT glass_browser_audits_run_fkey FOREIGN KEY (tenant, build_run_id) REFERENCES public.glass_build_runs(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.glass_browser_audits FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.glass_build_runs
    ADD CONSTRAINT glass_build_runs_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.glass_build_runs
    ADD CONSTRAINT glass_build_runs_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.glass_build_runs FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.glass_deployments
    ADD CONSTRAINT glass_deployments_active_fkey FOREIGN KEY (tenant, active_digest) REFERENCES public.glass_experience_artifacts(tenant, digest) ON DELETE RESTRICT;

ALTER TABLE ONLY public.glass_deployments
    ADD CONSTRAINT glass_deployments_pkey PRIMARY KEY (tenant, surface);

ALTER TABLE ONLY public.glass_deployments
    ADD CONSTRAINT glass_deployments_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.glass_deployments FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.glass_experience_artifacts
    ADD CONSTRAINT glass_experience_artifacts_pkey PRIMARY KEY (tenant, digest);

ALTER TABLE ONLY public.glass_experience_artifacts
    ADD CONSTRAINT glass_experience_artifacts_run_fkey FOREIGN KEY (tenant, build_run_id) REFERENCES public.glass_build_runs(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.glass_experience_artifacts
    ADD CONSTRAINT glass_experience_artifacts_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.glass_experience_artifacts FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.hosted_frontends
    ADD CONSTRAINT hosted_frontends_app_fk FOREIGN KEY (tenant, app_id) REFERENCES public.app_packages(tenant, id) ON DELETE RESTRICT DEFERRABLE INITIALLY DEFERRED;

ALTER TABLE ONLY public.hosted_frontends
    ADD CONSTRAINT hosted_frontends_pkey PRIMARY KEY (alias);

ALTER TABLE ONLY public.hosted_frontends
    ADD CONSTRAINT hosted_frontends_tenant_channel_fkey FOREIGN KEY (tenant, channel) REFERENCES public.sales_channels(tenant, id) ON DELETE RESTRICT;

ALTER TABLE ONLY public.hosted_frontends FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.identity_inference_daily
    ADD CONSTRAINT identity_inference_daily_pkey PRIMARY KEY (email, day);

ALTER TABLE ONLY public.identity_nonces
    ADD CONSTRAINT identity_nonces_pkey PRIMARY KEY (digest);

ALTER TABLE ONLY public.integration_keys
    ADD CONSTRAINT integration_app_scope FOREIGN KEY (tenant, app_id) REFERENCES public.app_packages(tenant, id);

ALTER TABLE ONLY public.integration_keys
    ADD CONSTRAINT integration_keys_digest_key UNIQUE (digest);

ALTER TABLE ONLY public.integration_keys
    ADD CONSTRAINT integration_keys_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.integration_keys
    ADD CONSTRAINT integration_keys_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.integration_keys
    ADD CONSTRAINT integration_keys_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.merchant_users(id);

ALTER TABLE ONLY public.integration_keys FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.intelligence_assignments
    ADD CONSTRAINT intelligence_assignments_pkey PRIMARY KEY (tenant, experiment_id, cart_id);

ALTER TABLE ONLY public.intelligence_assignments
    ADD CONSTRAINT intelligence_assignments_tenant_cart_id_fkey FOREIGN KEY (tenant, cart_id) REFERENCES public.carts(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.intelligence_assignments
    ADD CONSTRAINT intelligence_assignments_tenant_experiment_id_fkey FOREIGN KEY (tenant, experiment_id) REFERENCES public.intelligence_experiments(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.intelligence_assignments FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.intelligence_experiments
    ADD CONSTRAINT intelligence_experiments_goal_fkey FOREIGN KEY (tenant, goal_id) REFERENCES public.intelligence_goals(tenant, id);

ALTER TABLE ONLY public.intelligence_experiments
    ADD CONSTRAINT intelligence_experiments_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.intelligence_experiments
    ADD CONSTRAINT intelligence_experiments_tenant_channel_fkey FOREIGN KEY (tenant, channel) REFERENCES public.sales_channels(tenant, id);

ALTER TABLE ONLY public.intelligence_experiments
    ADD CONSTRAINT intelligence_experiments_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.intelligence_experiments FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.intelligence_goals
    ADD CONSTRAINT intelligence_goals_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.intelligence_goals
    ADD CONSTRAINT intelligence_goals_tenant_channel_fkey FOREIGN KEY (tenant, channel) REFERENCES public.sales_channels(tenant, id);

ALTER TABLE ONLY public.intelligence_goals
    ADD CONSTRAINT intelligence_goals_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.intelligence_goals FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.inventory_reservations
    ADD CONSTRAINT inventory_reservations_attempt_id_fkey FOREIGN KEY (attempt_id) REFERENCES public.payment_attempts(id);

ALTER TABLE ONLY public.inventory_reservations
    ADD CONSTRAINT inventory_reservations_pkey PRIMARY KEY (tenant, attempt_id, product_id);

ALTER TABLE ONLY public.inventory_reservations
    ADD CONSTRAINT inventory_reservations_tenant_product_id_fkey FOREIGN KEY (tenant, product_id) REFERENCES public.products(tenant, id);

ALTER TABLE ONLY public.inventory_reservations
    ADD CONSTRAINT reservations_attempt_scope FOREIGN KEY (tenant, attempt_id) REFERENCES public.payment_attempts(tenant, id);

ALTER TABLE ONLY public.inventory_reservations FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.kernel_agreement_acts
    ADD CONSTRAINT kernel_agreement_acts_agreement_fk FOREIGN KEY (tenant, agreement_id) REFERENCES public.kernel_agreements(tenant, id);

ALTER TABLE ONLY public.kernel_agreement_acts
    ADD CONSTRAINT kernel_agreement_acts_pkey PRIMARY KEY (tenant, agreement_id, verb, reference);

ALTER TABLE ONLY public.kernel_agreement_acts FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.kernel_agreement_names
    ADD CONSTRAINT kernel_agreement_names_agreement_fk FOREIGN KEY (tenant, agreement_id) REFERENCES public.kernel_agreements(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.kernel_agreement_names
    ADD CONSTRAINT kernel_agreement_names_pkey PRIMARY KEY (tenant, name);

ALTER TABLE ONLY public.kernel_agreement_names FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.kernel_agreement_terms
    ADD CONSTRAINT kernel_agreement_terms_agreement_fk FOREIGN KEY (tenant, agreement_id) REFERENCES public.kernel_agreements(tenant, id);

ALTER TABLE ONLY public.kernel_agreement_terms
    ADD CONSTRAINT kernel_agreement_terms_amendment_fk FOREIGN KEY (tenant, amendment_id) REFERENCES public.kernel_amendments(tenant, id);

ALTER TABLE ONLY public.kernel_agreement_terms
    ADD CONSTRAINT kernel_agreement_terms_amendment_uniq UNIQUE (tenant, amendment_id);

ALTER TABLE ONLY public.kernel_agreement_terms
    ADD CONSTRAINT kernel_agreement_terms_pkey PRIMARY KEY (tenant, agreement_id, terms_seq);

ALTER TABLE ONLY public.kernel_agreement_terms FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.kernel_agreements
    ADD CONSTRAINT kernel_agreements_idem_uniq UNIQUE (tenant, idempotency_key);

ALTER TABLE ONLY public.kernel_agreements
    ADD CONSTRAINT kernel_agreements_model_fk FOREIGN KEY (tenant, model_lock_id) REFERENCES public.kernel_model_locks(tenant, id) ON DELETE RESTRICT;

ALTER TABLE ONLY public.kernel_agreements
    ADD CONSTRAINT kernel_agreements_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.kernel_agreements
    ADD CONSTRAINT kernel_agreements_quote_fk FOREIGN KEY (tenant, quote_id) REFERENCES public.kernel_quotes(tenant, id) ON DELETE RESTRICT;

ALTER TABLE ONLY public.kernel_agreements FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.kernel_allocations
    ADD CONSTRAINT kernel_allocations_idem_uniq UNIQUE (tenant, idempotency_key);

ALTER TABLE ONLY public.kernel_allocations
    ADD CONSTRAINT kernel_allocations_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.kernel_allocations
    ADD CONSTRAINT kernel_allocations_pool_fk FOREIGN KEY (tenant, pool_id) REFERENCES public.kernel_resource_pools(tenant, id) ON DELETE RESTRICT;

ALTER TABLE ONLY public.kernel_allocations
    ADD CONSTRAINT kernel_allocations_principal_fk FOREIGN KEY (tenant, holder_principal_id) REFERENCES public.kernel_principals(tenant, id) ON DELETE RESTRICT;

ALTER TABLE ONLY public.kernel_allocations FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.kernel_amendments
    ADD CONSTRAINT kernel_amendments_agreement_fk FOREIGN KEY (tenant, agreement_id) REFERENCES public.kernel_agreements(tenant, id) ON DELETE RESTRICT;

ALTER TABLE ONLY public.kernel_amendments
    ADD CONSTRAINT kernel_amendments_idem_uniq UNIQUE (tenant, idempotency_key);

ALTER TABLE ONLY public.kernel_amendments
    ADD CONSTRAINT kernel_amendments_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.kernel_amendments
    ADD CONSTRAINT kernel_amendments_proposer_fk FOREIGN KEY (tenant, proposer_principal_id) REFERENCES public.kernel_principals(tenant, id) ON DELETE RESTRICT;

ALTER TABLE ONLY public.kernel_amendments
    ADD CONSTRAINT kernel_amendments_seq_uniq UNIQUE (tenant, agreement_id, amendment_seq);

ALTER TABLE ONLY public.kernel_amendments FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.kernel_attestations
    ADD CONSTRAINT kernel_attestations_agreement_fk FOREIGN KEY (tenant, agreement_id) REFERENCES public.kernel_agreements(tenant, id) ON DELETE RESTRICT;

ALTER TABLE ONLY public.kernel_attestations
    ADD CONSTRAINT kernel_attestations_idem_uniq UNIQUE (tenant, idempotency_key);

ALTER TABLE ONLY public.kernel_attestations
    ADD CONSTRAINT kernel_attestations_obligation_fk FOREIGN KEY (tenant, obligation_id) REFERENCES public.kernel_obligations(tenant, id) ON DELETE RESTRICT;

ALTER TABLE ONLY public.kernel_attestations
    ADD CONSTRAINT kernel_attestations_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.kernel_attestations
    ADD CONSTRAINT kernel_attestations_principal_fk FOREIGN KEY (tenant, attester_principal_id) REFERENCES public.kernel_principals(tenant, id) ON DELETE RESTRICT;

ALTER TABLE ONLY public.kernel_attestations FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.kernel_billing_schedule
    ADD CONSTRAINT kernel_billing_schedule_agreement_fk FOREIGN KEY (tenant, agreement_id) REFERENCES public.kernel_agreements(tenant, id);

ALTER TABLE ONLY public.kernel_billing_schedule
    ADD CONSTRAINT kernel_billing_schedule_pkey PRIMARY KEY (tenant, agreement_id);

ALTER TABLE ONLY public.kernel_billing_schedule FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.kernel_evaluator_registry
    ADD CONSTRAINT kernel_evaluator_registry_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.kernel_evaluator_registry
    ADD CONSTRAINT kernel_evaluator_registry_port_ver_uniq UNIQUE (tenant, port_id, version);

ALTER TABLE ONLY public.kernel_evaluator_registry FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.kernel_ledger_accounts
    ADD CONSTRAINT kernel_ledger_accounts_agreement_fk FOREIGN KEY (tenant, agreement_id) REFERENCES public.kernel_agreements(tenant, id) ON DELETE RESTRICT;

ALTER TABLE ONLY public.kernel_ledger_accounts
    ADD CONSTRAINT kernel_ledger_accounts_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.kernel_ledger_accounts FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.kernel_ledger_entries
    ADD CONSTRAINT kernel_ledger_entries_acct_fk FOREIGN KEY (tenant, account_id) REFERENCES public.kernel_ledger_accounts(tenant, id) ON DELETE RESTRICT;

ALTER TABLE ONLY public.kernel_ledger_entries
    ADD CONSTRAINT kernel_ledger_entries_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.kernel_ledger_entries
    ADD CONSTRAINT kernel_ledger_entries_tx_fk FOREIGN KEY (tenant, transaction_id) REFERENCES public.kernel_ledger_transactions(tenant, id) ON DELETE RESTRICT;

ALTER TABLE ONLY public.kernel_ledger_entries FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.kernel_ledger_transactions
    ADD CONSTRAINT kernel_ledger_transactions_agreement_fk FOREIGN KEY (tenant, agreement_id) REFERENCES public.kernel_agreements(tenant, id) ON DELETE RESTRICT;

ALTER TABLE ONLY public.kernel_ledger_transactions
    ADD CONSTRAINT kernel_ledger_transactions_idem_uniq UNIQUE (tenant, idempotency_key);

ALTER TABLE ONLY public.kernel_ledger_transactions
    ADD CONSTRAINT kernel_ledger_transactions_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.kernel_ledger_transactions FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.kernel_mandate_approvals
    ADD CONSTRAINT kernel_mandate_approvals_approver_fk FOREIGN KEY (tenant, approver_mandate_id) REFERENCES public.kernel_mandates(tenant, id) ON DELETE RESTRICT;

ALTER TABLE ONLY public.kernel_mandate_approvals
    ADD CONSTRAINT kernel_mandate_approvals_mandate_fk FOREIGN KEY (tenant, mandate_id) REFERENCES public.kernel_mandates(tenant, id) ON DELETE RESTRICT;

ALTER TABLE ONLY public.kernel_mandate_approvals
    ADD CONSTRAINT kernel_mandate_approvals_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.kernel_mandate_approvals FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.kernel_mandate_spend
    ADD CONSTRAINT kernel_mandate_spend_acting_fk FOREIGN KEY (tenant, acting_mandate_id) REFERENCES public.kernel_mandates(tenant, id) ON DELETE RESTRICT;

ALTER TABLE ONLY public.kernel_mandate_spend
    ADD CONSTRAINT kernel_mandate_spend_approval_fk FOREIGN KEY (tenant, approval_id) REFERENCES public.kernel_mandate_approvals(tenant, id) ON DELETE RESTRICT;

ALTER TABLE ONLY public.kernel_mandate_spend
    ADD CONSTRAINT kernel_mandate_spend_mandate_fk FOREIGN KEY (tenant, mandate_id) REFERENCES public.kernel_mandates(tenant, id) ON DELETE RESTRICT;

ALTER TABLE ONLY public.kernel_mandate_spend
    ADD CONSTRAINT kernel_mandate_spend_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.kernel_mandate_spend
    ADD CONSTRAINT kernel_mandate_spend_reference_uniq UNIQUE (tenant, mandate_id, verb, reference);

ALTER TABLE ONLY public.kernel_mandate_spend
    ADD CONSTRAINT kernel_mandate_spend_returns_fk FOREIGN KEY (tenant, returns_id) REFERENCES public.kernel_mandate_spend(tenant, id) DEFERRABLE;

ALTER TABLE ONLY public.kernel_mandate_spend FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.kernel_mandates
    ADD CONSTRAINT kernel_mandates_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.kernel_mandates
    ADD CONSTRAINT kernel_mandates_principal_fk FOREIGN KEY (tenant, principal_id) REFERENCES public.kernel_principals(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.kernel_mandates FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.kernel_meter_readings
    ADD CONSTRAINT kernel_meter_readings_agreement_fk FOREIGN KEY (tenant, agreement_id) REFERENCES public.kernel_agreements(tenant, id) ON DELETE RESTRICT;

ALTER TABLE ONLY public.kernel_meter_readings
    ADD CONSTRAINT kernel_meter_readings_idem_uniq UNIQUE (tenant, agreement_id, period_key, idempotency_key);

ALTER TABLE ONLY public.kernel_meter_readings
    ADD CONSTRAINT kernel_meter_readings_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.kernel_meter_readings FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.kernel_model_locks
    ADD CONSTRAINT kernel_model_locks_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.kernel_model_locks
    ADD CONSTRAINT kernel_model_locks_ver_uniq UNIQUE (tenant, model_id, version);

ALTER TABLE ONLY public.kernel_model_locks FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.kernel_obligation_edges
    ADD CONSTRAINT kernel_obligation_edges_agreement_fk FOREIGN KEY (tenant, agreement_id) REFERENCES public.kernel_agreements(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.kernel_obligation_edges
    ADD CONSTRAINT kernel_obligation_edges_from_fk FOREIGN KEY (tenant, from_node_id) REFERENCES public.kernel_obligations(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.kernel_obligation_edges
    ADD CONSTRAINT kernel_obligation_edges_pkey PRIMARY KEY (tenant, agreement_id, from_node_id, to_node_id);

ALTER TABLE ONLY public.kernel_obligation_edges
    ADD CONSTRAINT kernel_obligation_edges_to_fk FOREIGN KEY (tenant, to_node_id) REFERENCES public.kernel_obligations(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.kernel_obligation_edges FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.kernel_obligations
    ADD CONSTRAINT kernel_obligations_agreement_fk FOREIGN KEY (tenant, agreement_id) REFERENCES public.kernel_agreements(tenant, id) ON DELETE RESTRICT;

ALTER TABLE ONLY public.kernel_obligations
    ADD CONSTRAINT kernel_obligations_node_uniq UNIQUE (tenant, agreement_id, node_key);

ALTER TABLE ONLY public.kernel_obligations
    ADD CONSTRAINT kernel_obligations_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.kernel_obligations FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.kernel_offers
    ADD CONSTRAINT kernel_offers_model_fk FOREIGN KEY (tenant, model_lock_id) REFERENCES public.kernel_model_locks(tenant, id) ON DELETE RESTRICT;

ALTER TABLE ONLY public.kernel_offers
    ADD CONSTRAINT kernel_offers_pkey PRIMARY KEY (tenant, id, offer_version);

ALTER TABLE ONLY public.kernel_offers
    ADD CONSTRAINT kernel_offers_ver_uniq UNIQUE (tenant, id, offer_version);

ALTER TABLE ONLY public.kernel_offers FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.kernel_outbox_effects
    ADD CONSTRAINT kernel_outbox_effects_agreement_fk FOREIGN KEY (tenant, agreement_id) REFERENCES public.kernel_agreements(tenant, id) ON DELETE RESTRICT;

ALTER TABLE ONLY public.kernel_outbox_effects
    ADD CONSTRAINT kernel_outbox_effects_idem_uniq UNIQUE (tenant, idempotency_key);

ALTER TABLE ONLY public.kernel_outbox_effects
    ADD CONSTRAINT kernel_outbox_effects_obligation_fk FOREIGN KEY (tenant, obligation_id) REFERENCES public.kernel_obligations(tenant, id) ON DELETE RESTRICT;

ALTER TABLE ONLY public.kernel_outbox_effects
    ADD CONSTRAINT kernel_outbox_effects_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.kernel_outbox_effects FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.kernel_principals
    ADD CONSTRAINT kernel_principals_party_ref_uniq UNIQUE (tenant, party_ref);

ALTER TABLE ONLY public.kernel_principals
    ADD CONSTRAINT kernel_principals_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.kernel_principals FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.kernel_quotes
    ADD CONSTRAINT kernel_quotes_offer_fk FOREIGN KEY (tenant, offer_id, offer_version) REFERENCES public.kernel_offers(tenant, id, offer_version) ON DELETE RESTRICT;

ALTER TABLE ONLY public.kernel_quotes
    ADD CONSTRAINT kernel_quotes_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.kernel_quotes
    ADD CONSTRAINT kernel_quotes_principal_fk FOREIGN KEY (tenant, principal_id) REFERENCES public.kernel_principals(tenant, id) ON DELETE RESTRICT;

ALTER TABLE ONLY public.kernel_quotes FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.kernel_resource_pools
    ADD CONSTRAINT kernel_resource_pools_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.kernel_resource_pools
    ADD CONSTRAINT kernel_resource_pools_ref_uniq UNIQUE (tenant, owner, kind, resource_id);

ALTER TABLE ONLY public.kernel_resource_pools FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.kernel_state_events
    ADD CONSTRAINT kernel_state_events_pkey PRIMARY KEY (tenant, seq);

ALTER TABLE ONLY public.kernel_state_events FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.knowledge_chunk_lexemes
    ADD CONSTRAINT knowledge_chunk_lexemes_pkey PRIMARY KEY (tenant, lexeme, document_id, "position");

ALTER TABLE ONLY public.knowledge_chunk_lexemes
    ADD CONSTRAINT knowledge_chunk_lexemes_tenant_document_id_position_fkey FOREIGN KEY (tenant, document_id, "position") REFERENCES public.knowledge_chunks(tenant, document_id, "position") ON DELETE CASCADE;

ALTER TABLE ONLY public.knowledge_chunk_lexemes FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.knowledge_chunks
    ADD CONSTRAINT knowledge_chunks_pkey PRIMARY KEY (tenant, document_id, "position");

ALTER TABLE ONLY public.knowledge_chunks
    ADD CONSTRAINT knowledge_chunks_tenant_document_id_fkey FOREIGN KEY (tenant, document_id) REFERENCES public.knowledge_documents(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.knowledge_chunks FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.knowledge_documents
    ADD CONSTRAINT knowledge_documents_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.knowledge_documents
    ADD CONSTRAINT knowledge_documents_tenant_product_id_content_hash_key UNIQUE NULLS NOT DISTINCT (tenant, product_id, content_hash);

ALTER TABLE ONLY public.knowledge_documents
    ADD CONSTRAINT knowledge_documents_tenant_product_id_fkey FOREIGN KEY (tenant, product_id) REFERENCES public.products(tenant, id);

ALTER TABLE ONLY public.knowledge_documents FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.knowledge_hypotheses
    ADD CONSTRAINT knowledge_hypotheses_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.knowledge_hypotheses FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.knowledge_index_deltas
    ADD CONSTRAINT knowledge_index_deltas_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.knowledge_index_deltas
    ADD CONSTRAINT knowledge_index_deltas_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.knowledge_index_deltas FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.knowledge_index_error_deltas
    ADD CONSTRAINT knowledge_index_error_deltas_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.knowledge_index_error_deltas
    ADD CONSTRAINT knowledge_index_error_deltas_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.knowledge_index_error_deltas FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.knowledge_index_status
    ADD CONSTRAINT knowledge_index_status_pkey PRIMARY KEY (tenant);

ALTER TABLE ONLY public.knowledge_index_status
    ADD CONSTRAINT knowledge_index_status_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.knowledge_index_status FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.knowledge_nodes
    ADD CONSTRAINT knowledge_nodes_pkey PRIMARY KEY (tenant, kind, id);

ALTER TABLE ONLY public.knowledge_nodes
    ADD CONSTRAINT knowledge_nodes_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.knowledge_nodes FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.knowledge_product_lexemes
    ADD CONSTRAINT knowledge_product_lexemes_pkey PRIMARY KEY (tenant, lexeme, product_id);

ALTER TABLE ONLY public.knowledge_product_lexemes
    ADD CONSTRAINT knowledge_product_lexemes_tenant_product_id_fkey FOREIGN KEY (tenant, product_id) REFERENCES public.products(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.knowledge_product_lexemes FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.knowledge_projections
    ADD CONSTRAINT knowledge_projections_pkey PRIMARY KEY (tenant);

ALTER TABLE ONLY public.knowledge_projections
    ADD CONSTRAINT knowledge_projections_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.knowledge_projections FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.knowledge_receipts
    ADD CONSTRAINT knowledge_receipts_event_id_fkey FOREIGN KEY (event_id) REFERENCES public.outbox(id);

ALTER TABLE ONLY public.knowledge_receipts
    ADD CONSTRAINT knowledge_receipts_event_scope FOREIGN KEY (tenant, event_id) REFERENCES public.outbox(tenant, id);

ALTER TABLE ONLY public.knowledge_receipts
    ADD CONSTRAINT knowledge_receipts_pkey PRIMARY KEY (tenant, event_id);

ALTER TABLE ONLY public.knowledge_receipts FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.knowledge_relation_history
    ADD CONSTRAINT knowledge_relation_history_pkey PRIMARY KEY (tenant, kind, source_id, target_id, revision);

ALTER TABLE ONLY public.knowledge_relation_history
    ADD CONSTRAINT knowledge_relation_history_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.knowledge_relation_history FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.knowledge_relations
    ADD CONSTRAINT knowledge_relations_pkey PRIMARY KEY (tenant, kind, source_id, target_id);

ALTER TABLE ONLY public.knowledge_relations
    ADD CONSTRAINT knowledge_relations_source_node FOREIGN KEY (tenant, source_kind, source_id) REFERENCES public.knowledge_nodes(tenant, kind, id);

ALTER TABLE ONLY public.knowledge_relations
    ADD CONSTRAINT knowledge_relations_target_node FOREIGN KEY (tenant, target_kind, target_id) REFERENCES public.knowledge_nodes(tenant, kind, id);

ALTER TABLE ONLY public.knowledge_relations
    ADD CONSTRAINT knowledge_relations_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.knowledge_relations FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.languages
    ADD CONSTRAINT languages_locale_key UNIQUE (locale);

ALTER TABLE ONLY public.languages
    ADD CONSTRAINT languages_parent_id_fkey FOREIGN KEY (parent_id) REFERENCES public.languages(id);

ALTER TABLE ONLY public.languages
    ADD CONSTRAINT languages_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.legal_acceptances
    ADD CONSTRAINT legal_acceptances_pkey PRIMARY KEY (tenant, cart_id);

ALTER TABLE ONLY public.legal_acceptances
    ADD CONSTRAINT legal_acceptances_tenant_cart_id_fkey FOREIGN KEY (tenant, cart_id) REFERENCES public.carts(tenant, id);

ALTER TABLE ONLY public.legal_acceptances
    ADD CONSTRAINT legal_acceptances_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.legal_acceptances FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.media_jobs
    ADD CONSTRAINT media_jobs_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.media_jobs
    ADD CONSTRAINT media_jobs_tenant_product_id_fkey FOREIGN KEY (tenant, product_id) REFERENCES public.products(tenant, id);

ALTER TABLE ONLY public.media_jobs FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.memberships
    ADD CONSTRAINT memberships_pkey PRIMARY KEY (user_id, tenant);

ALTER TABLE ONLY public.memberships
    ADD CONSTRAINT memberships_role_tenant_fk FOREIGN KEY (tenant, role) REFERENCES public.workspace_roles(tenant, id);

ALTER TABLE ONLY public.memberships
    ADD CONSTRAINT memberships_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.memberships
    ADD CONSTRAINT memberships_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.merchant_users(id);

ALTER TABLE ONLY public.memberships FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.merchant_handoffs
    ADD CONSTRAINT merchant_handoffs_pkey PRIMARY KEY (digest);

ALTER TABLE ONLY public.merchant_handoffs
    ADD CONSTRAINT merchant_handoffs_session_digest_fkey FOREIGN KEY (session_digest) REFERENCES public.user_sessions(digest) ON DELETE CASCADE;

ALTER TABLE ONLY public.merchant_handoffs
    ADD CONSTRAINT merchant_handoffs_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.merchant_handoffs
    ADD CONSTRAINT merchant_handoffs_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.merchant_users(id);

ALTER TABLE ONLY public.merchant_handoffs FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.merchant_identities
    ADD CONSTRAINT merchant_identities_pkey PRIMARY KEY (issuer, subject);

ALTER TABLE ONLY public.merchant_identities
    ADD CONSTRAINT merchant_identities_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.merchant_users(id);

ALTER TABLE ONLY public.merchant_mfa
    ADD CONSTRAINT merchant_mfa_pkey PRIMARY KEY (user_id);

ALTER TABLE ONLY public.merchant_mfa
    ADD CONSTRAINT merchant_mfa_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.merchant_users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.merchant_mfa FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.merchant_mfa_challenges
    ADD CONSTRAINT merchant_mfa_challenges_pkey PRIMARY KEY (digest);

ALTER TABLE ONLY public.merchant_mfa_challenges
    ADD CONSTRAINT merchant_mfa_challenges_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.merchant_mfa_challenges
    ADD CONSTRAINT merchant_mfa_challenges_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.merchant_users(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.merchant_mfa_challenges FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.merchant_users
    ADD CONSTRAINT merchant_users_email_key UNIQUE (email);

ALTER TABLE ONLY public.merchant_users
    ADD CONSTRAINT merchant_users_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.merchant_users FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.oauth_clients
    ADD CONSTRAINT oauth_clients_id_key UNIQUE (id);

ALTER TABLE ONLY public.oauth_clients
    ADD CONSTRAINT oauth_clients_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.oauth_clients
    ADD CONSTRAINT oauth_clients_secret_key UNIQUE (secret_digest);

ALTER TABLE ONLY public.oauth_clients
    ADD CONSTRAINT oauth_clients_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.oauth_clients
    ADD CONSTRAINT oauth_clients_user_fkey FOREIGN KEY (user_id) REFERENCES public.merchant_users(id);

ALTER TABLE ONLY public.oauth_clients FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.oauth_tokens
    ADD CONSTRAINT oauth_tokens_client_fkey FOREIGN KEY (tenant, client_id) REFERENCES public.oauth_clients(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.oauth_tokens
    ADD CONSTRAINT oauth_tokens_pkey PRIMARY KEY (digest);

ALTER TABLE ONLY public.oauth_tokens FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.observed_pairs
    ADD CONSTRAINT observed_pairs_event_scope FOREIGN KEY (tenant, last_event) REFERENCES public.outbox(tenant, id);

ALTER TABLE ONLY public.observed_pairs
    ADD CONSTRAINT observed_pairs_last_event_fkey FOREIGN KEY (last_event) REFERENCES public.outbox(id);

ALTER TABLE ONLY public.observed_pairs
    ADD CONSTRAINT observed_pairs_pkey PRIMARY KEY (tenant, left_id, right_id);

ALTER TABLE ONLY public.observed_pairs FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.onx_deliveries
    ADD CONSTRAINT onx_deliveries_partner_fkey FOREIGN KEY (tenant, partner_id) REFERENCES public.onx_partners(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.onx_deliveries
    ADD CONSTRAINT onx_deliveries_pkey PRIMARY KEY (tenant, partner_id, event_id);

ALTER TABLE ONLY public.onx_deliveries FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.onx_partners
    ADD CONSTRAINT onx_partners_channel_fkey FOREIGN KEY (tenant, sales_channel_id) REFERENCES public.sales_channels(tenant, id);

ALTER TABLE ONLY public.onx_partners
    ADD CONSTRAINT onx_partners_digest_key UNIQUE (credential_digest);

ALTER TABLE ONLY public.onx_partners
    ADD CONSTRAINT onx_partners_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.onx_partners
    ADD CONSTRAINT onx_partners_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.onx_partners FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.onx_receipts
    ADD CONSTRAINT onx_receipts_partner_fkey FOREIGN KEY (tenant, partner_id) REFERENCES public.onx_partners(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.onx_receipts
    ADD CONSTRAINT onx_receipts_pkey PRIMARY KEY (tenant, partner_id, tool, request_key);

ALTER TABLE ONLY public.onx_receipts FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.order_activity
    ADD CONSTRAINT order_activity_order_id_fkey FOREIGN KEY (order_id) REFERENCES public.orders(id);

ALTER TABLE ONLY public.order_activity
    ADD CONSTRAINT order_activity_order_scope FOREIGN KEY (tenant, order_id) REFERENCES public.orders(tenant, id);

ALTER TABLE ONLY public.order_activity
    ADD CONSTRAINT order_activity_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.order_activity ALTER COLUMN id SET DEFAULT nextval('public.order_activity_id_seq'::regclass);

ALTER TABLE ONLY public.order_activity FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.order_daily_totals
    ADD CONSTRAINT order_daily_totals_pkey PRIMARY KEY (tenant, day, currency);

ALTER TABLE ONLY public.order_daily_totals FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.order_downloads
    ADD CONSTRAINT downloads_order_scope FOREIGN KEY (tenant, order_id) REFERENCES public.orders(tenant, id);

ALTER TABLE ONLY public.order_downloads
    ADD CONSTRAINT order_downloads_order_id_fkey FOREIGN KEY (order_id) REFERENCES public.orders(id);

ALTER TABLE ONLY public.order_downloads
    ADD CONSTRAINT order_downloads_pkey PRIMARY KEY (tenant, order_id, asset_id);

ALTER TABLE ONLY public.order_downloads
    ADD CONSTRAINT order_downloads_tenant_asset_id_fkey FOREIGN KEY (tenant, asset_id) REFERENCES public.product_assets(tenant, id);

ALTER TABLE ONLY public.order_downloads FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.order_entitlements
    ADD CONSTRAINT order_entitlements_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.order_entitlements FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.order_inventory_reservations
    ADD CONSTRAINT order_inventory_reservations_pkey PRIMARY KEY (tenant, order_id, product_id);

ALTER TABLE ONLY public.order_inventory_reservations
    ADD CONSTRAINT order_inventory_reservations_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.order_inventory_reservations
    ADD CONSTRAINT order_inventory_reservations_tenant_order_id_fkey FOREIGN KEY (tenant, order_id) REFERENCES public.orders(tenant, id);

ALTER TABLE ONLY public.order_inventory_reservations
    ADD CONSTRAINT order_inventory_reservations_tenant_product_id_fkey FOREIGN KEY (tenant, product_id) REFERENCES public.products(tenant, id);

ALTER TABLE ONLY public.order_inventory_reservations FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.order_product_sales
    ADD CONSTRAINT order_product_sales_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.order_product_sales ALTER COLUMN id SET DEFAULT nextval('public.order_product_sales_id_seq'::regclass);

ALTER TABLE ONLY public.order_product_sales FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.order_projection_state
    ADD CONSTRAINT order_projection_state_pkey PRIMARY KEY (tenant);

ALTER TABLE ONLY public.order_projection_state FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.order_receipts
    ADD CONSTRAINT order_document_app_scope FOREIGN KEY (tenant, source_app) REFERENCES public.app_packages(tenant, id);

ALTER TABLE ONLY public.order_receipts
    ADD CONSTRAINT order_receipts_order_id_fkey FOREIGN KEY (order_id) REFERENCES public.orders(id);

ALTER TABLE ONLY public.order_receipts
    ADD CONSTRAINT order_receipts_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.order_receipts
    ADD CONSTRAINT order_receipts_tenant_number_key UNIQUE (tenant, number);

ALTER TABLE ONLY public.order_receipts
    ADD CONSTRAINT order_receipts_tenant_request_key_key UNIQUE (tenant, request_key);

ALTER TABLE ONLY public.order_receipts
    ADD CONSTRAINT receipts_order_scope FOREIGN KEY (tenant, order_id) REFERENCES public.orders(tenant, id);

ALTER TABLE ONLY public.order_receipts FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.order_rentals
    ADD CONSTRAINT order_rentals_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.order_rentals FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.order_settlement_repayments
    ADD CONSTRAINT order_settlement_repayments_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.order_settlement_repayments
    ADD CONSTRAINT order_settlement_repayments_split_fkey FOREIGN KEY (tenant, order_id) REFERENCES public.order_settlement_splits(tenant, order_id) ON DELETE CASCADE;

ALTER TABLE ONLY public.order_settlement_repayments FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.order_settlement_splits
    ADD CONSTRAINT order_settlement_splits_pkey PRIMARY KEY (tenant, order_id);

ALTER TABLE ONLY public.order_settlement_splits FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.order_state_machines
    ADD CONSTRAINT order_state_machines_pkey PRIMARY KEY (tenant);

ALTER TABLE ONLY public.order_state_machines
    ADD CONSTRAINT order_state_machines_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.order_state_machines FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.order_total_deltas
    ADD CONSTRAINT order_total_deltas_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.order_total_deltas ALTER COLUMN id SET DEFAULT nextval('public.order_total_deltas_id_seq'::regclass);

ALTER TABLE ONLY public.order_total_deltas FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.order_totals
    ADD CONSTRAINT order_totals_pkey PRIMARY KEY (tenant, currency);

ALTER TABLE ONLY public.order_totals FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.order_transition_requests
    ADD CONSTRAINT order_transition_requests_order_id_fkey FOREIGN KEY (order_id) REFERENCES public.orders(id);

ALTER TABLE ONLY public.order_transition_requests
    ADD CONSTRAINT order_transition_requests_pkey PRIMARY KEY (tenant, request_key);

ALTER TABLE ONLY public.order_transition_requests
    ADD CONSTRAINT order_transition_requests_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.order_transition_requests
    ADD CONSTRAINT transition_order_scope FOREIGN KEY (tenant, order_id) REFERENCES public.orders(tenant, id);

ALTER TABLE ONLY public.order_transition_requests FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.orders
    ADD CONSTRAINT orders_cart_id_fkey FOREIGN KEY (cart_id) REFERENCES public.carts(id);

ALTER TABLE ONLY public.orders
    ADD CONSTRAINT orders_cart_id_key UNIQUE (cart_id);

ALTER TABLE ONLY public.orders
    ADD CONSTRAINT orders_cart_scope FOREIGN KEY (tenant, cart_id) REFERENCES public.carts(tenant, id);

ALTER TABLE ONLY public.orders
    ADD CONSTRAINT orders_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.orders
    ADD CONSTRAINT orders_tenant_id_key UNIQUE (tenant, id);

ALTER TABLE ONLY public.orders
    ADD CONSTRAINT orders_tenant_idempotency_key_key UNIQUE (tenant, idempotency_key);

ALTER TABLE ONLY public.orders FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.outbox
    ADD CONSTRAINT outbox_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.outbox
    ADD CONSTRAINT outbox_tenant_id_key UNIQUE (tenant, id);

ALTER TABLE ONLY public.outbox ALTER COLUMN id SET DEFAULT nextval('public.outbox_id_seq'::regclass);

ALTER TABLE ONLY public.outbox FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.outbox_checkpoints
    ADD CONSTRAINT outbox_checkpoints_pkey PRIMARY KEY (tenant, subscriber);

ALTER TABLE ONLY public.outbox_checkpoints
    ADD CONSTRAINT outbox_checkpoints_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.outbox_checkpoints FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.outbox_subscriber_failures
    ADD CONSTRAINT outbox_subscriber_failures_pkey PRIMARY KEY (tenant, event_id, subscriber);

ALTER TABLE ONLY public.outbox_subscriber_failures
    ADD CONSTRAINT outbox_subscriber_failures_tenant_event_id_fkey FOREIGN KEY (tenant, event_id) REFERENCES public.outbox(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.outbox_subscriber_failures FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.outbox_tenant_dispatch
    ADD CONSTRAINT outbox_tenant_dispatch_pkey PRIMARY KEY (tenant);

ALTER TABLE ONLY public.outbox_tenant_dispatch
    ADD CONSTRAINT outbox_tenant_dispatch_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.outbox_tenant_dispatch FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.page_media
    ADD CONSTRAINT page_media_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.page_media FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.pair_evidence
    ADD CONSTRAINT pair_evidence_event_id_fkey FOREIGN KEY (event_id) REFERENCES public.outbox(id);

ALTER TABLE ONLY public.pair_evidence
    ADD CONSTRAINT pair_evidence_event_scope FOREIGN KEY (tenant, event_id) REFERENCES public.outbox(tenant, id);

ALTER TABLE ONLY public.pair_evidence
    ADD CONSTRAINT pair_evidence_pkey PRIMARY KEY (tenant, left_id, right_id, order_id);

ALTER TABLE ONLY public.pair_evidence FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.payment_attempts
    ADD CONSTRAINT payment_attempts_order_id_fkey FOREIGN KEY (order_id) REFERENCES public.orders(id);

ALTER TABLE ONLY public.payment_attempts
    ADD CONSTRAINT payment_attempts_order_id_key UNIQUE (order_id);

ALTER TABLE ONLY public.payment_attempts
    ADD CONSTRAINT payment_attempts_order_scope FOREIGN KEY (tenant, order_id) REFERENCES public.orders(tenant, id);

ALTER TABLE ONLY public.payment_attempts
    ADD CONSTRAINT payment_attempts_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.payment_attempts
    ADD CONSTRAINT payment_attempts_tenant_id_key UNIQUE (tenant, id);

ALTER TABLE ONLY public.payment_attempts FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.payment_consents
    ADD CONSTRAINT payment_consents_customer_fkey FOREIGN KEY (tenant, customer_id) REFERENCES public.customers(tenant, id);

ALTER TABLE ONLY public.payment_consents
    ADD CONSTRAINT payment_consents_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.payment_consents FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.payment_disputes
    ADD CONSTRAINT payment_disputes_attempt_fkey FOREIGN KEY (tenant, attempt_id) REFERENCES public.payment_attempts(tenant, id);

ALTER TABLE ONLY public.payment_disputes
    ADD CONSTRAINT payment_disputes_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.payment_disputes
    ADD CONSTRAINT payment_disputes_provider_key UNIQUE (provider, environment, account_ref, provider_dispute_id);

ALTER TABLE ONLY public.payment_disputes FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.payment_inbox
    ADD CONSTRAINT payment_inbox_pkey PRIMARY KEY (tenant, provider, event_id);

ALTER TABLE ONLY public.payment_inbox FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.payment_instruments
    ADD CONSTRAINT payment_instruments_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.payment_instruments
    ADD CONSTRAINT payment_instruments_tenant_attempt_id_fkey FOREIGN KEY (tenant, attempt_id) REFERENCES public.payment_attempts(tenant, id);

ALTER TABLE ONLY public.payment_instruments
    ADD CONSTRAINT payment_instruments_tenant_customer_id_fkey FOREIGN KEY (tenant, customer_id) REFERENCES public.customers(tenant, id);

ALTER TABLE ONLY public.payment_instruments
    ADD CONSTRAINT payment_instruments_tenant_provider_environment_account_ref_key UNIQUE (tenant, provider, environment, account_ref, reference);

ALTER TABLE ONLY public.payment_instruments FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.payment_jobs
    ADD CONSTRAINT payment_jobs_attempt_id_fkey FOREIGN KEY (attempt_id) REFERENCES public.payment_attempts(id);

ALTER TABLE ONLY public.payment_jobs
    ADD CONSTRAINT payment_jobs_attempt_scope FOREIGN KEY (tenant, attempt_id) REFERENCES public.payment_attempts(tenant, id);

ALTER TABLE ONLY public.payment_jobs
    ADD CONSTRAINT payment_jobs_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.payment_jobs
    ADD CONSTRAINT payment_jobs_tenant_id_attempt_key UNIQUE (tenant, id, attempt_id);

ALTER TABLE ONLY public.payment_jobs
    ADD CONSTRAINT payment_jobs_tenant_id_key UNIQUE (tenant, id);

ALTER TABLE ONLY public.payment_jobs FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.payment_provider_accounts
    ADD CONSTRAINT payment_provider_accounts_pkey PRIMARY KEY (tenant, app, channel);

ALTER TABLE ONLY public.payment_provider_accounts
    ADD CONSTRAINT payment_provider_accounts_tenant_app_fkey FOREIGN KEY (tenant, app) REFERENCES public.app_packages(tenant, id);

ALTER TABLE ONLY public.payment_provider_accounts
    ADD CONSTRAINT payment_provider_accounts_tenant_channel_fkey FOREIGN KEY (tenant, channel) REFERENCES public.sales_channels(tenant, id);

ALTER TABLE ONLY public.payment_provider_accounts FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.payment_receipt_claims
    ADD CONSTRAINT payment_receipt_claims_pkey PRIMARY KEY (provider, environment, account_ref, kind, receipt_ref);

ALTER TABLE ONLY public.payment_receipt_claims
    ADD CONSTRAINT payment_receipt_claims_tenant_attempt_id_fkey FOREIGN KEY (tenant, attempt_id) REFERENCES public.payment_attempts(tenant, id);

ALTER TABLE ONLY public.payment_receipt_claims FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.payment_refunds
    ADD CONSTRAINT payment_refunds_pkey PRIMARY KEY (tenant, job_id);

ALTER TABLE ONLY public.payment_refunds
    ADD CONSTRAINT payment_refunds_tenant_provider_id_key UNIQUE (tenant, provider_id);

ALTER TABLE ONLY public.payment_refunds
    ADD CONSTRAINT refunds_job_attempt_scope FOREIGN KEY (tenant, job_id, attempt_id) REFERENCES public.payment_jobs(tenant, id, attempt_id);

ALTER TABLE ONLY public.payment_refunds FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.payment_risk_assessments
    ADD CONSTRAINT payment_risk_assessments_attempt_fkey FOREIGN KEY (tenant, attempt_id) REFERENCES public.payment_attempts(tenant, id);

ALTER TABLE ONLY public.payment_risk_assessments
    ADD CONSTRAINT payment_risk_assessments_attempt_key UNIQUE (tenant, attempt_id);

ALTER TABLE ONLY public.payment_risk_assessments
    ADD CONSTRAINT payment_risk_assessments_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.payment_risk_assessments FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.payment_risk_policies
    ADD CONSTRAINT payment_risk_policies_pkey PRIMARY KEY (tenant);

ALTER TABLE ONLY public.payment_risk_policies FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.payment_subscription_cycles
    ADD CONSTRAINT payment_subscription_cycles_pkey PRIMARY KEY (tenant, subscription_id, sequence);

ALTER TABLE ONLY public.payment_subscription_cycles
    ADD CONSTRAINT payment_subscription_cycles_subscription_fkey FOREIGN KEY (tenant, subscription_id) REFERENCES public.payment_subscriptions(tenant, id);

ALTER TABLE ONLY public.payment_subscription_cycles FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.payment_subscription_plans
    ADD CONSTRAINT payment_subscription_plans_pkey PRIMARY KEY (tenant, product_id);

ALTER TABLE ONLY public.payment_subscription_plans FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.payment_subscriptions
    ADD CONSTRAINT payment_subscriptions_consent_fkey FOREIGN KEY (tenant, consent_id) REFERENCES public.payment_consents(tenant, id);

ALTER TABLE ONLY public.payment_subscriptions
    ADD CONSTRAINT payment_subscriptions_customer_fkey FOREIGN KEY (tenant, customer_id) REFERENCES public.customers(tenant, id);

ALTER TABLE ONLY public.payment_subscriptions
    ADD CONSTRAINT payment_subscriptions_initial_key UNIQUE (tenant, initial_attempt_id);

ALTER TABLE ONLY public.payment_subscriptions
    ADD CONSTRAINT payment_subscriptions_instrument_fkey FOREIGN KEY (tenant, instrument_id) REFERENCES public.payment_instruments(tenant, id);

ALTER TABLE ONLY public.payment_subscriptions
    ADD CONSTRAINT payment_subscriptions_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.payment_subscriptions FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.payment_terminal_readers
    ADD CONSTRAINT payment_terminal_readers_channel_fkey FOREIGN KEY (tenant, channel) REFERENCES public.sales_channels(tenant, id);

ALTER TABLE ONLY public.payment_terminal_readers
    ADD CONSTRAINT payment_terminal_readers_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.payment_terminal_readers
    ADD CONSTRAINT payment_terminal_readers_reader_key UNIQUE (provider, environment, account_ref, reader_ref);

ALTER TABLE ONLY public.payment_terminal_readers FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.personal_agents
    ADD CONSTRAINT personal_agents_client_key UNIQUE (tenant, client_id);

ALTER TABLE ONLY public.personal_agents
    ADD CONSTRAINT personal_agents_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.personal_agents FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.platform_ai
    ADD CONSTRAINT platform_ai_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.platform_ai
    ADD CONSTRAINT platform_ai_updated_by_fkey FOREIGN KEY (updated_by) REFERENCES public.merchant_users(id);

ALTER TABLE ONLY public.platform_audit
    ADD CONSTRAINT platform_audit_actor_fkey FOREIGN KEY (actor) REFERENCES public.merchant_users(id);

ALTER TABLE ONLY public.platform_audit
    ADD CONSTRAINT platform_audit_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.platform_audit ALTER COLUMN id SET DEFAULT nextval('public.platform_audit_id_seq'::regclass);

ALTER TABLE ONLY public.platform_audit FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.platform_capacity_samples
    ADD CONSTRAINT platform_capacity_samples_pkey PRIMARY KEY (tenant, hour);

ALTER TABLE ONLY public.platform_capacity_samples FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.platform_operators
    ADD CONSTRAINT platform_operators_pkey PRIMARY KEY (user_id);

ALTER TABLE ONLY public.platform_operators
    ADD CONSTRAINT platform_operators_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.merchant_users(id);

ALTER TABLE ONLY public.policy
    ADD CONSTRAINT policy_pkey PRIMARY KEY (tenant, variant);

ALTER TABLE ONLY public.policy FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.privacy_consent_log
    ADD CONSTRAINT privacy_consent_log_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.privacy_consent_log
    ADD CONSTRAINT privacy_consent_log_tenant_cart_id_fkey FOREIGN KEY (tenant, cart_id) REFERENCES public.carts(tenant, id);

ALTER TABLE ONLY public.privacy_consent_log
    ADD CONSTRAINT privacy_consent_log_tenant_channel_id_fkey FOREIGN KEY (tenant, channel_id) REFERENCES public.sales_channels(tenant, id);

ALTER TABLE ONLY public.privacy_consent_log
    ADD CONSTRAINT privacy_consent_log_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.privacy_consent_log FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.privacy_consents
    ADD CONSTRAINT privacy_consents_pkey PRIMARY KEY (tenant, cart_id, channel_id);

ALTER TABLE ONLY public.privacy_consents
    ADD CONSTRAINT privacy_consents_source_scope FOREIGN KEY (tenant, source_cart_id, channel_id) REFERENCES public.privacy_consents(tenant, cart_id, channel_id) DEFERRABLE;

ALTER TABLE ONLY public.privacy_consents
    ADD CONSTRAINT privacy_consents_tenant_cart_id_fkey FOREIGN KEY (tenant, cart_id) REFERENCES public.carts(tenant, id);

ALTER TABLE ONLY public.privacy_consents
    ADD CONSTRAINT privacy_consents_tenant_channel_id_fkey FOREIGN KEY (tenant, channel_id) REFERENCES public.sales_channels(tenant, id);

ALTER TABLE ONLY public.privacy_consents
    ADD CONSTRAINT privacy_consents_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.privacy_consents FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.private_preferences
    ADD CONSTRAINT private_preferences_pkey PRIMARY KEY (tenant, cart_id);

ALTER TABLE ONLY public.private_preferences
    ADD CONSTRAINT private_preferences_tenant_cart_id_fkey FOREIGN KEY (tenant, cart_id) REFERENCES public.carts(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.private_preferences FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.product_assets
    ADD CONSTRAINT product_assets_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.product_assets
    ADD CONSTRAINT product_assets_tenant_product_id_fkey FOREIGN KEY (tenant, product_id) REFERENCES public.products(tenant, id);

ALTER TABLE ONLY public.product_assets FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.product_categories
    ADD CONSTRAINT product_categories_pkey PRIMARY KEY (tenant, product_id, category_id);

ALTER TABLE ONLY public.product_categories
    ADD CONSTRAINT product_categories_tenant_category_id_fkey FOREIGN KEY (tenant, category_id) REFERENCES public.categories(tenant, id);

ALTER TABLE ONLY public.product_categories
    ADD CONSTRAINT product_categories_tenant_product_id_fkey FOREIGN KEY (tenant, product_id) REFERENCES public.products(tenant, id);

ALTER TABLE ONLY public.product_categories FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.product_channel_visibility
    ADD CONSTRAINT product_channel_visibility_pkey PRIMARY KEY (tenant, product_id, channel_id);

ALTER TABLE ONLY public.product_channel_visibility
    ADD CONSTRAINT product_channel_visibility_tenant_channel_id_fkey FOREIGN KEY (tenant, channel_id) REFERENCES public.sales_channels(tenant, id);

ALTER TABLE ONLY public.product_channel_visibility
    ADD CONSTRAINT product_channel_visibility_tenant_product_id_fkey FOREIGN KEY (tenant, product_id) REFERENCES public.products(tenant, id);

ALTER TABLE ONLY public.product_channel_visibility FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.product_feed_dirty
    ADD CONSTRAINT product_feed_dirty_pkey PRIMARY KEY (tenant, product_id, writer);

ALTER TABLE ONLY public.product_feed_dirty FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.product_feed_items
    ADD CONSTRAINT product_feed_items_feed_fkey FOREIGN KEY (tenant, feed_id) REFERENCES public.product_feeds(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.product_feed_items
    ADD CONSTRAINT product_feed_items_pkey PRIMARY KEY (tenant, feed_id, item_id);

ALTER TABLE ONLY public.product_feed_items FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.product_feed_products
    ADD CONSTRAINT product_feed_products_feed_fkey FOREIGN KEY (tenant, feed_id) REFERENCES public.product_feeds(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.product_feed_products
    ADD CONSTRAINT product_feed_products_pkey PRIMARY KEY (tenant, feed_id, product_id);

ALTER TABLE ONLY public.product_feed_products FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.product_feed_runs
    ADD CONSTRAINT product_feed_runs_feed_fkey FOREIGN KEY (tenant, feed_id) REFERENCES public.product_feeds(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.product_feed_runs
    ADD CONSTRAINT product_feed_runs_pkey PRIMARY KEY (tenant, feed_id, id);

ALTER TABLE ONLY public.product_feed_runs FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.product_feed_suggestions
    ADD CONSTRAINT product_feed_suggestions_feed_fkey FOREIGN KEY (tenant, feed_id) REFERENCES public.product_feeds(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.product_feed_suggestions
    ADD CONSTRAINT product_feed_suggestions_pkey PRIMARY KEY (tenant, feed_id, product_id, field);

ALTER TABLE ONLY public.product_feed_suggestions FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.product_feeds
    ADD CONSTRAINT product_feeds_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.product_feeds FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.product_review_stats
    ADD CONSTRAINT product_review_stats_pkey PRIMARY KEY (tenant, family_id);

ALTER TABLE ONLY public.product_review_stats FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.product_reviews
    ADD CONSTRAINT product_reviews_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.product_reviews
    ADD CONSTRAINT product_reviews_tenant_product_id_fkey FOREIGN KEY (tenant, product_id) REFERENCES public.products(tenant, id);

ALTER TABLE ONLY public.product_reviews
    ADD CONSTRAINT product_reviews_tenant_product_id_session_key UNIQUE (tenant, product_id, session);

ALTER TABLE ONLY public.product_reviews FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.product_translations
    ADD CONSTRAINT product_translations_language_id_fkey FOREIGN KEY (language_id) REFERENCES public.languages(id);

ALTER TABLE ONLY public.product_translations
    ADD CONSTRAINT product_translations_pkey PRIMARY KEY (tenant, product_id, language_id);

ALTER TABLE ONLY public.product_translations
    ADD CONSTRAINT product_translations_tenant_product_id_fkey FOREIGN KEY (tenant, product_id) REFERENCES public.products(tenant, id);

ALTER TABLE ONLY public.product_translations FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.products
    ADD CONSTRAINT products_parent_scope FOREIGN KEY (tenant, parent_id) REFERENCES public.products(tenant, id) DEFERRABLE;

ALTER TABLE ONLY public.products
    ADD CONSTRAINT products_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.products FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.projections
    ADD CONSTRAINT projections_event_id_fkey FOREIGN KEY (event_id) REFERENCES public.outbox(id);

ALTER TABLE ONLY public.projections
    ADD CONSTRAINT projections_event_scope FOREIGN KEY (tenant, event_id) REFERENCES public.outbox(tenant, id);

ALTER TABLE ONLY public.projections
    ADD CONSTRAINT projections_pkey PRIMARY KEY (event_id);

ALTER TABLE ONLY public.projections FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.promotion_uses
    ADD CONSTRAINT promotion_uses_order_id_fkey FOREIGN KEY (order_id) REFERENCES public.orders(id);

ALTER TABLE ONLY public.promotion_uses
    ADD CONSTRAINT promotion_uses_order_scope FOREIGN KEY (tenant, order_id) REFERENCES public.orders(tenant, id);

ALTER TABLE ONLY public.promotion_uses
    ADD CONSTRAINT promotion_uses_pkey PRIMARY KEY (tenant, promotion, order_id);

ALTER TABLE ONLY public.promotion_uses
    ADD CONSTRAINT promotion_uses_tenant_promotion_fkey FOREIGN KEY (tenant, promotion) REFERENCES public.commerce_promotions(tenant, id);

ALTER TABLE ONLY public.promotion_uses FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.read_context_versions
    ADD CONSTRAINT read_context_versions_pkey PRIMARY KEY (namespace);

ALTER TABLE ONLY public.receipt_counters
    ADD CONSTRAINT receipt_counters_pkey PRIMARY KEY (tenant, kind);

ALTER TABLE ONLY public.receipt_counters FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.receipt_settings
    ADD CONSTRAINT receipt_settings_pkey PRIMARY KEY (tenant);

ALTER TABLE ONLY public.receipt_settings FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.release_manifests
    ADD CONSTRAINT release_manifests_history UNIQUE (tenant, "position");

ALTER TABLE ONLY public.release_manifests
    ADD CONSTRAINT release_manifests_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.release_manifests FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.release_unit_values
    ADD CONSTRAINT release_unit_values_pkey PRIMARY KEY (tenant, digest);

ALTER TABLE ONLY public.release_unit_values FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.resource_leases
    ADD CONSTRAINT resource_leases_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.resource_leases FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.sales_channels
    ADD CONSTRAINT sales_channels_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.sales_channels FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.sandbox_clocks
    ADD CONSTRAINT sandbox_clocks_pkey PRIMARY KEY (tenant);

ALTER TABLE ONLY public.sandbox_clocks
    ADD CONSTRAINT sandbox_clocks_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.sandbox_clocks FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.semantic_products
    ADD CONSTRAINT semantic_products_pkey PRIMARY KEY (tenant, product_id);

ALTER TABLE ONLY public.semantic_products
    ADD CONSTRAINT semantic_products_tenant_product_id_fkey FOREIGN KEY (tenant, product_id) REFERENCES public.products(tenant, id);

ALTER TABLE ONLY public.semantic_products FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.session_signal_events
    ADD CONSTRAINT behavior_cart_fk FOREIGN KEY (tenant, cart_id) REFERENCES public.carts(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.session_signal_events
    ADD CONSTRAINT behavior_channel_fk FOREIGN KEY (tenant, channel_id) REFERENCES public.sales_channels(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.session_signal_events
    ADD CONSTRAINT behavior_customer_fk FOREIGN KEY (tenant, customer_id) REFERENCES public.customers(tenant, id) ON DELETE SET NULL (customer_id);

ALTER TABLE ONLY public.session_signal_events
    ADD CONSTRAINT behavior_product_fk FOREIGN KEY (tenant, product_id) REFERENCES public.products(tenant, id) ON DELETE SET NULL (product_id);

ALTER TABLE ONLY public.session_signal_events
    ADD CONSTRAINT session_signal_events_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.session_signal_events FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.session_signals
    ADD CONSTRAINT session_signals_pkey PRIMARY KEY (tenant, session, product_id);

ALTER TABLE ONLY public.session_signals
    ADD CONSTRAINT session_signals_tenant_product_id_fkey FOREIGN KEY (tenant, product_id) REFERENCES public.products(tenant, id);

ALTER TABLE ONLY public.session_signals FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.shared_capabilities
    ADD CONSTRAINT shared_capabilities_id_key UNIQUE (id);

ALTER TABLE ONLY public.shared_capabilities
    ADD CONSTRAINT shared_capabilities_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.shared_capabilities FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.shared_capability_reviews
    ADD CONSTRAINT shared_capability_reviews_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.shared_capability_reviews FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.shared_capability_uses
    ADD CONSTRAINT shared_capability_uses_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.shared_capability_uses
    ADD CONSTRAINT shared_capability_uses_taken_key UNIQUE (tenant, capability, environment);

ALTER TABLE ONLY public.shared_capability_uses FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.shop_environments
    ADD CONSTRAINT environments_live_tenant_key UNIQUE (live_tenant, tenant);

ALTER TABLE ONLY public.shop_environments
    ADD CONSTRAINT shop_environments_live_tenant_fkey FOREIGN KEY (live_tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.shop_environments
    ADD CONSTRAINT shop_environments_pkey PRIMARY KEY (tenant);

ALTER TABLE ONLY public.shop_environments
    ADD CONSTRAINT shop_environments_preview_owner_fkey FOREIGN KEY (preview_owner) REFERENCES public.merchant_users(id);

ALTER TABLE ONLY public.shop_environments
    ADD CONSTRAINT shop_environments_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.shop_environments FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.shop_move_parts
    ADD CONSTRAINT shop_move_parts_move_fkey FOREIGN KEY (tenant, move_id, direction) REFERENCES public.shop_moves(tenant, id, direction) ON DELETE CASCADE;

ALTER TABLE ONLY public.shop_move_parts
    ADD CONSTRAINT shop_move_parts_pkey PRIMARY KEY (tenant, move_id, direction, seq);

ALTER TABLE ONLY public.shop_move_parts FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.shop_moves
    ADD CONSTRAINT shop_moves_pkey PRIMARY KEY (tenant, id, direction);

ALTER TABLE ONLY public.shop_moves FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.shop_releases
    ADD CONSTRAINT releases_environment_scope FOREIGN KEY (live_tenant, environment) REFERENCES public.shop_environments(live_tenant, tenant);

ALTER TABLE ONLY public.shop_releases
    ADD CONSTRAINT shop_releases_environment_fkey FOREIGN KEY (environment) REFERENCES public.shop_environments(tenant);

ALTER TABLE ONLY public.shop_releases
    ADD CONSTRAINT shop_releases_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.simulated_bookings
    ADD CONSTRAINT simulated_bookings_pkey PRIMARY KEY (tenant, run_id, number);

ALTER TABLE ONLY public.simulated_bookings
    ADD CONSTRAINT simulated_bookings_run_fkey FOREIGN KEY (tenant, run_id) REFERENCES public.tasks(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.simulated_bookings
    ADD CONSTRAINT simulated_bookings_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.simulated_bookings FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.simulated_members
    ADD CONSTRAINT simulated_members_digest_key UNIQUE (digest);

ALTER TABLE ONLY public.simulated_members
    ADD CONSTRAINT simulated_members_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.simulated_members
    ADD CONSTRAINT simulated_members_role_key UNIQUE (tenant, run_id, role);

ALTER TABLE ONLY public.simulated_members
    ADD CONSTRAINT simulated_members_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.simulated_members FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.storefront_listing
    ADD CONSTRAINT storefront_listing_pkey PRIMARY KEY (tenant, chain_key, product_id);

ALTER TABLE ONLY public.storefront_listing ALTER COLUMN search_text SET STATISTICS 1000;

ALTER TABLE ONLY public.storefront_listing FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.storefront_listing_dirty
    ADD CONSTRAINT storefront_listing_dirty_pkey PRIMARY KEY (tenant, product_id, writer);

ALTER TABLE ONLY public.storefront_listing_dirty FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.storefront_listing_names
    ADD CONSTRAINT storefront_listing_names_pkey PRIMARY KEY (tenant, chain_key, facet_key);

ALTER TABLE ONLY public.storefront_listing_names FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.storefront_listing_sales
    ADD CONSTRAINT storefront_listing_sales_pkey PRIMARY KEY (tenant, product_id);

ALTER TABLE ONLY public.storefront_listing_sales FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.storefront_listing_state
    ADD CONSTRAINT storefront_listing_state_pkey PRIMARY KEY (tenant);

ALTER TABLE ONLY public.storefront_listing_state FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.studio_views
    ADD CONSTRAINT studio_views_owner_fk FOREIGN KEY (owner_id, tenant) REFERENCES public.memberships(user_id, tenant) ON DELETE SET NULL (owner_id);

ALTER TABLE ONLY public.studio_views
    ADD CONSTRAINT studio_views_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.studio_views
    ADD CONSTRAINT studio_views_private_fk FOREIGN KEY (private_to, tenant) REFERENCES public.memberships(user_id, tenant) ON DELETE CASCADE;

ALTER TABLE ONLY public.studio_views
    ADD CONSTRAINT studio_views_tenant_fk FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.studio_views FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.studio_workspace_versions
    ADD CONSTRAINT studio_workspace_versions_pkey PRIMARY KEY (tenant, user_id, revision);

ALTER TABLE ONLY public.studio_workspace_versions
    ADD CONSTRAINT studio_workspace_versions_tenant_user_id_fkey FOREIGN KEY (tenant, user_id) REFERENCES public.studio_workspaces(tenant, user_id) ON DELETE CASCADE;

ALTER TABLE ONLY public.studio_workspace_versions FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.studio_workspaces
    ADD CONSTRAINT studio_workspaces_pkey PRIMARY KEY (tenant, user_id);

ALTER TABLE ONLY public.studio_workspaces
    ADD CONSTRAINT studio_workspaces_user_id_tenant_fkey FOREIGN KEY (user_id, tenant) REFERENCES public.memberships(user_id, tenant) ON DELETE CASCADE;

ALTER TABLE ONLY public.studio_workspaces FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.tasks
    ADD CONSTRAINT tasks_conversation_scope FOREIGN KEY (tenant, conversation_id) REFERENCES public.conversations(tenant, id);

ALTER TABLE ONLY public.tasks
    ADD CONSTRAINT tasks_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.tasks
    ADD CONSTRAINT tasks_tenant_id_key UNIQUE (tenant, id);

ALTER TABLE ONLY public.tasks FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.tenant_ai_usage
    ADD CONSTRAINT tenant_ai_usage_pkey PRIMARY KEY (tenant, day);

ALTER TABLE ONLY public.tenant_ai_usage
    ADD CONSTRAINT tenant_ai_usage_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.tenant_ai_usage FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.tenant_rate_limits
    ADD CONSTRAINT tenant_rate_limits_pkey PRIMARY KEY (tenant);

ALTER TABLE ONLY public.tenant_rate_limits
    ADD CONSTRAINT tenant_rate_limits_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.tenant_rate_limits FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.tenant_resource_limits
    ADD CONSTRAINT tenant_resource_limits_pkey PRIMARY KEY (tenant);

ALTER TABLE ONLY public.tenant_resource_limits
    ADD CONSTRAINT tenant_resource_limits_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.tenant_resource_limits FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.tenants
    ADD CONSTRAINT tenants_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.tenants FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.translation_items
    ADD CONSTRAINT translation_items_pkey PRIMARY KEY (tenant, job_id, product_id);

ALTER TABLE ONLY public.translation_items
    ADD CONSTRAINT translation_items_tenant_job_id_fkey FOREIGN KEY (tenant, job_id) REFERENCES public.translation_jobs(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.translation_items FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.translation_jobs
    ADD CONSTRAINT translation_jobs_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.translation_jobs
    ADD CONSTRAINT translation_jobs_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.translation_jobs
    ADD CONSTRAINT translation_run_tenant_fk FOREIGN KEY (tenant, run_task) REFERENCES public.tasks(tenant, id);

ALTER TABLE ONLY public.translation_jobs FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.usage_measurements
    ADD CONSTRAINT usage_measurements_pkey PRIMARY KEY (tenant, subscription_id, external_event_id);

ALTER TABLE ONLY public.usage_measurements FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.usage_period_ratings
    ADD CONSTRAINT usage_period_ratings_pkey PRIMARY KEY (tenant, subscription_id, period_key);

ALTER TABLE ONLY public.usage_period_ratings FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.usage_periods
    ADD CONSTRAINT usage_periods_pkey PRIMARY KEY (tenant, period_key, subscription_id);

ALTER TABLE ONLY public.usage_periods FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.user_invites
    ADD CONSTRAINT user_invites_digest_key UNIQUE (digest);

ALTER TABLE ONLY public.user_invites
    ADD CONSTRAINT user_invites_pkey PRIMARY KEY (id);

ALTER TABLE ONLY public.user_invites
    ADD CONSTRAINT user_invites_role_tenant_fk FOREIGN KEY (tenant, role) REFERENCES public.workspace_roles(tenant, id);

ALTER TABLE ONLY public.user_invites
    ADD CONSTRAINT user_invites_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.user_invites FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.user_sessions
    ADD CONSTRAINT user_sessions_default_tenant_fkey FOREIGN KEY (default_tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.user_sessions
    ADD CONSTRAINT user_sessions_pkey PRIMARY KEY (digest);

ALTER TABLE ONLY public.user_sessions
    ADD CONSTRAINT user_sessions_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.merchant_users(id);

ALTER TABLE ONLY public.vector_index_queue
    ADD CONSTRAINT vector_index_queue_pkey PRIMARY KEY (tenant, kind, object_id);

ALTER TABLE ONLY public.vector_index_queue FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.webhook_deliveries
    ADD CONSTRAINT webhook_deliveries_pkey PRIMARY KEY (tenant, subscription_id, event_id);

ALTER TABLE ONLY public.webhook_deliveries
    ADD CONSTRAINT webhook_deliveries_subscription_fkey FOREIGN KEY (tenant, subscription_id) REFERENCES public.webhook_subscriptions(tenant, id) ON DELETE CASCADE;

ALTER TABLE ONLY public.webhook_deliveries FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.webhook_subscriptions
    ADD CONSTRAINT webhook_subscriptions_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.webhook_subscriptions
    ADD CONSTRAINT webhook_subscriptions_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE;

ALTER TABLE ONLY public.webhook_subscriptions FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY public.workspace_roles
    ADD CONSTRAINT workspace_roles_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.workspace_roles
    ADD CONSTRAINT workspace_roles_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id);

ALTER TABLE ONLY public.workspace_roles FORCE ROW LEVEL SECURITY;

ALTER TABLE ONLY veyndo_authority.configuration
    ADD CONSTRAINT configuration_pkey PRIMARY KEY (id);

ALTER TABLE ONLY veyndo_authority.keys
    ADD CONSTRAINT keys_pkey PRIMARY KEY (id);

ALTER TABLE public.agent_gateway_settings ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.agent_identity_keys ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.agent_link_purchases ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.agent_links ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.agent_payment_approvals ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.agent_payment_policies ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.agent_payments ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.agent_signature_nonces ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.ai_price_budget ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.api_idempotency_keys ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.app_action_log ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.app_deliveries ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.app_evidence ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.app_export_cursors ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.app_jobs ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.app_models ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.app_packages ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.app_record_indexes ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.app_record_named_versions ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.app_record_references ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.app_record_versions ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.app_records ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.app_schedule_runs ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.app_schedules ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.app_schema_history ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.app_service_secrets ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.app_storage_usage ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.app_surface_grants ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.app_versions ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.app_webhook_receipts ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.automation_inputs ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.b2b_approvals ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.b2b_budget_allocations ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.b2b_catalog ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.b2b_companies ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.b2b_lists ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.b2b_members ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.b2b_quotes ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.b2b_units ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.bulk_export_chunks ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.bulk_exports ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.business_model_agreements ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.business_model_definitions ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.business_origins ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.capacity_allocations ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.capacity_pools ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.carts ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.catalog_import_rows ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.catalog_imports ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.categories ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.category_tree ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.channel_metrics ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.channel_metrics_hourly ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.channel_previews ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.chat_messages ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.checkout_handoffs ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.commerce_customer_groups ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.commerce_flows ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.commerce_overrides ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.commerce_promotions ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.commerce_rules ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.commerce_settings ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.commerce_write_authority ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.company_logos ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.company_overrides ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.connector_changes ALTER COLUMN seq ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.connector_changes_seq_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

ALTER TABLE public.connector_changes ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.connector_config ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.connector_jobs ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.connector_limits ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.connector_oauth ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.connector_sources ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.connector_stripe_accounts ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.connector_stripe_events ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.connector_stripe_instruments ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.connector_stripe_intents ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.connector_stripe_operations ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.consumer_request_reviews ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.consumer_requests ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.conversations ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.currency_price_jobs ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.custom_types ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.customer_addresses ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.customer_sessions ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.customers ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.developer_builds ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.developer_drafts ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.developer_jobs ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.developer_modules ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.developer_reviews ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.embedding_generations ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.embedding_jobs ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.embedding_turns ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.entity_history ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.experiences ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.exposures ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.extensions ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.failed_builds ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.flow_jobs ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.glass_audit_screenshots ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.glass_browser_audits ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.glass_build_runs ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.glass_deployments ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.glass_experience_artifacts ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.hosted_frontends ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.integration_keys ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.intelligence_assignments ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.intelligence_experiments ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.intelligence_goals ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.inventory_reservations ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.kernel_agreement_acts ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.kernel_agreement_names ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.kernel_agreement_terms ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.kernel_agreements ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.kernel_allocations ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.kernel_amendments ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.kernel_attestations ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.kernel_billing_schedule ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.kernel_evaluator_registry ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.kernel_ledger_accounts ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.kernel_ledger_entries ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.kernel_ledger_transactions ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.kernel_mandate_approvals ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.kernel_mandate_spend ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.kernel_mandates ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.kernel_meter_readings ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.kernel_model_locks ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.kernel_obligation_edges ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.kernel_obligations ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.kernel_offers ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.kernel_outbox_effects ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.kernel_principals ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.kernel_quotes ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.kernel_resource_pools ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.kernel_state_events ALTER COLUMN seq ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.kernel_state_events_seq_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

ALTER TABLE public.kernel_state_events ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.knowledge_chunk_lexemes ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.knowledge_chunks ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.knowledge_documents ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.knowledge_hypotheses ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.knowledge_index_deltas ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.knowledge_index_deltas_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

ALTER TABLE public.knowledge_index_deltas ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.knowledge_index_error_deltas ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.knowledge_index_error_deltas_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

ALTER TABLE public.knowledge_index_error_deltas ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.knowledge_index_status ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.knowledge_nodes ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.knowledge_product_lexemes ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.knowledge_projections ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.knowledge_receipts ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.knowledge_relation_history ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.knowledge_relations ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.legal_acceptances ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.media_jobs ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.memberships ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.merchant_handoffs ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.merchant_mfa ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.merchant_mfa_challenges ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.merchant_users ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.oauth_clients ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.oauth_tokens ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.observed_pairs ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.onx_deliveries ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.onx_partners ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.onx_receipts ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.order_activity ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.order_daily_totals ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.order_downloads ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.order_entitlements ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.order_inventory_reservations ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.order_product_sales ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.order_projection_state ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.order_receipts ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.order_rentals ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.order_settlement_repayments ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.order_settlement_splits ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.order_state_machines ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.order_total_deltas ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.order_totals ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.order_transition_requests ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.orders ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.outbox ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.outbox_checkpoints ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.outbox_subscriber_failures ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.outbox_tenant_dispatch ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.page_media ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.pair_evidence ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.payment_attempts ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.payment_consents ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.payment_disputes ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.payment_inbox ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.payment_instruments ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.payment_jobs ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.payment_provider_accounts ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.payment_receipt_claims ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.payment_refunds ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.payment_risk_assessments ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.payment_risk_policies ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.payment_subscription_cycles ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.payment_subscription_plans ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.payment_subscriptions ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.payment_terminal_readers ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.personal_agents ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.platform_audit ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.platform_capacity_samples ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.policy ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.privacy_consent_log ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME public.privacy_consent_log_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);

ALTER TABLE public.privacy_consent_log ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.privacy_consents ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.private_preferences ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.product_assets ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.product_categories ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.product_channel_visibility ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.product_feed_dirty ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.product_feed_items ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.product_feed_products ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.product_feed_runs ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.product_feed_suggestions ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.product_feeds ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.product_review_stats ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.product_reviews ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.product_translations ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.products ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.projections ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.promotion_uses ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.receipt_counters ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.receipt_settings ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.release_manifests ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.release_unit_values ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.resource_leases ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.sales_channels ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.sandbox_clocks ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.semantic_products ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.session_signal_events ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.session_signals ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.shared_capabilities ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.shared_capability_reviews ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.shared_capability_uses ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.shop_environments ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.shop_move_parts ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.shop_moves ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.simulated_bookings ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.simulated_members ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.storefront_listing ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.storefront_listing_dirty ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.storefront_listing_names ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.storefront_listing_sales ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.storefront_listing_state ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.studio_views ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.studio_workspace_versions ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.studio_workspaces ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.tasks ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.tenant_ai_usage ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.tenant_rate_limits ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.tenant_resource_limits ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.tenants ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.translation_items ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.translation_jobs ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.usage_measurements ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.usage_period_ratings ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.usage_periods ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.user_invites ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.vector_index_queue ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.webhook_deliveries ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.webhook_subscriptions ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.workspace_roles ENABLE ROW LEVEL SECURITY;

COMMENT ON EXTENSION pg_trgm IS 'text similarity measurement and index searching based on trigrams';

COMMENT ON EXTENSION pgcrypto IS 'cryptographic functions';

CREATE CONSTRAINT TRIGGER history_after AFTER INSERT OR DELETE OR UPDATE ON public.automation_inputs DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('input', 'id');

CREATE CONSTRAINT TRIGGER history_after AFTER INSERT OR DELETE OR UPDATE ON public.categories DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('category', 'id');

CREATE CONSTRAINT TRIGGER history_after AFTER INSERT OR DELETE OR UPDATE ON public.commerce_flows DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('flow', 'id');

CREATE CONSTRAINT TRIGGER history_after AFTER INSERT OR DELETE OR UPDATE ON public.commerce_overrides DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('checkoutChannel', 'channel_id');

CREATE CONSTRAINT TRIGGER history_after AFTER INSERT OR DELETE OR UPDATE ON public.commerce_promotions DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('promotion', 'id');

CREATE CONSTRAINT TRIGGER history_after AFTER INSERT OR DELETE OR UPDATE ON public.commerce_rules DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('rule', 'id');

CREATE CONSTRAINT TRIGGER history_after AFTER INSERT OR DELETE OR UPDATE ON public.commerce_settings DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('settings', 'tenant');

CREATE CONSTRAINT TRIGGER history_after AFTER INSERT OR DELETE OR UPDATE ON public.company_overrides DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('companyChannel', 'channel_id');

CREATE CONSTRAINT TRIGGER history_after AFTER INSERT OR DELETE OR UPDATE ON public.customer_addresses DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('customer', 'email');

CREATE CONSTRAINT TRIGGER history_after AFTER INSERT OR DELETE OR UPDATE ON public.customers DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('customer', 'email');

CREATE CONSTRAINT TRIGGER history_after AFTER INSERT OR DELETE OR UPDATE ON public.orders DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('order', 'id');

CREATE CONSTRAINT TRIGGER history_after AFTER INSERT OR DELETE OR UPDATE ON public.product_categories DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('product', 'product_id');

CREATE CONSTRAINT TRIGGER history_after AFTER INSERT OR DELETE OR UPDATE ON public.product_channel_visibility DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('product', 'product_id');

CREATE CONSTRAINT TRIGGER history_after AFTER INSERT OR DELETE OR UPDATE ON public.product_translations DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('product', 'product_id');

CREATE CONSTRAINT TRIGGER history_after AFTER INSERT OR DELETE OR UPDATE ON public.products DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('product', 'id');

CREATE CONSTRAINT TRIGGER history_after AFTER INSERT OR DELETE OR UPDATE ON public.receipt_settings DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('company', 'tenant');

CREATE CONSTRAINT TRIGGER history_after AFTER INSERT OR DELETE OR UPDATE ON public.sales_channels DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('channel', 'id');

CREATE CONSTRAINT TRIGGER history_after AFTER INSERT OR UPDATE ON public.knowledge_documents DEFERRABLE INITIALLY DEFERRED FOR EACH ROW WHEN ((new.origin_kind IS NULL)) EXECUTE FUNCTION public.capture_entity_history('source', 'id');

CREATE CONSTRAINT TRIGGER history_after_delete AFTER DELETE ON public.knowledge_documents DEFERRABLE INITIALLY DEFERRED FOR EACH ROW WHEN ((old.origin_kind IS NULL)) EXECUTE FUNCTION public.capture_entity_history('source', 'id');

CREATE CONSTRAINT TRIGGER trg_kernel_ledger_conservation AFTER INSERT OR DELETE OR UPDATE ON public.kernel_ledger_entries DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.kernel_check_ledger_conservation();

CREATE EXTENSION IF NOT EXISTS pg_trgm WITH SCHEMA public;

CREATE EXTENSION IF NOT EXISTS pgcrypto WITH SCHEMA public;

CREATE FUNCTION public.app_record_prepare() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'public', 'pg_temp'
    AS $_$
DECLARE model jsonb; f jsonb; v jsonb; normalized jsonb:='{}'; target text; pos integer; relation_bytes bigint:=0; relation_rows bigint:=0;
BEGIN
 IF TG_OP='UPDATE' AND (NEW.tenant,NEW.app,NEW.entity,NEW.id) IS DISTINCT FROM (OLD.tenant,OLD.app,OLD.entity,OLD.id) THEN
  RAISE EXCEPTION 'App record identity cannot change' USING ERRCODE='42501';
 END IF;
 SELECT definition,version INTO STRICT model,NEW.version FROM app_models WHERE tenant=NEW.tenant AND app=NEW.app AND entity=NEW.entity;
 IF EXISTS(SELECT 1 FROM jsonb_object_keys(NEW.fields) k WHERE NOT EXISTS(SELECT 1 FROM jsonb_array_elements(model->'fields') AS declared(field_definition) WHERE declared.field_definition->>'name'=k)) THEN
  RAISE EXCEPTION 'Unknown app field' USING ERRCODE='23514';
 END IF;
 FOR f IN SELECT value FROM jsonb_array_elements(model->'fields') LOOP
  v:=coalesce(NEW.fields->(f->>'name'),'null'::jsonb);
  IF v='null' THEN
   IF coalesce((f->>'required')::boolean,false) THEN RAISE EXCEPTION 'Required app field missing' USING ERRCODE='23502'; END IF;
  ELSIF coalesce((f->>'translatable')::boolean,false) THEN
   IF jsonb_typeof(v)<>'object' THEN RAISE EXCEPTION 'Translation object required' USING ERRCODE='23514'; END IF;
  ELSIF f->>'kind'='integer' THEN
   IF jsonb_typeof(v)<>'number' OR v::text!~'^-?[0-9]+$' THEN RAISE EXCEPTION 'Integer required' USING ERRCODE='23514'; END IF;
   PERFORM (v::text)::bigint;
  ELSIF f->>'kind'='boolean' THEN
   IF jsonb_typeof(v)<>'boolean' THEN RAISE EXCEPTION 'Boolean required' USING ERRCODE='23514'; END IF;
  ELSIF f->>'kind'='relations' THEN
   IF jsonb_typeof(v)<>'array' OR jsonb_array_length(v)>100 THEN RAISE EXCEPTION 'Relation list required' USING ERRCODE='23514'; END IF;
   IF (SELECT count(*)<>count(DISTINCT x) FROM jsonb_array_elements(v) x) THEN RAISE EXCEPTION 'Duplicate app relation' USING ERRCODE='23505'; END IF;
   pos:=0;
   FOR target IN SELECT jsonb_array_elements_text(v) LOOP
    pos:=pos+1;
    relation_bytes:=relation_bytes+octet_length(jsonb_build_object('tenant',NEW.tenant,'source_id',NEW.id,'target_id',target,'position',pos)::text);
    relation_rows:=relation_rows+1;
   END LOOP;
  ELSIF f->>'kind' NOT IN ('json','money','richtext') AND jsonb_typeof(v)<>'string' THEN
   RAISE EXCEPTION 'Text required' USING ERRCODE='23514';
  END IF;
  normalized:=normalized||jsonb_build_object(f->>'name',v);
 END LOOP;
 NEW.fields:=normalized;
 NEW.storage_rows:=1+relation_rows;
 NEW.storage_bytes:=octet_length((normalized||jsonb_build_object('tenant',NEW.tenant,'id',NEW.id,'revision',NEW.revision))::text)+relation_bytes;
 RETURN NEW;
END $_$;

CREATE FUNCTION public.app_record_project() RETURNS trigger
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'public', 'pg_temp'
    AS $$
DECLARE f jsonb; v jsonb; target text; pos integer; shop text; package text; delta_rows bigint; delta_bytes bigint;
BEGIN
 shop:=CASE WHEN TG_OP='DELETE' THEN OLD.tenant ELSE NEW.tenant END;
 package:=CASE WHEN TG_OP='DELETE' THEN OLD.app ELSE NEW.app END;
 delta_rows:=(CASE WHEN TG_OP='DELETE' THEN 0 ELSE NEW.storage_rows END)-(CASE WHEN TG_OP='INSERT' THEN 0 ELSE OLD.storage_rows END);
 delta_bytes:=(CASE WHEN TG_OP='DELETE' THEN 0 ELSE NEW.storage_bytes END)-(CASE WHEN TG_OP='INSERT' THEN 0 ELSE OLD.storage_bytes END);
 UPDATE app_storage_usage SET rows=rows+delta_rows,bytes=bytes+delta_bytes,updated_at=now() WHERE tenant=shop AND app=package;
 IF NOT FOUND THEN RAISE EXCEPTION 'App storage quota is not initialized' USING ERRCODE='42501'; END IF;
 IF TG_OP='DELETE' THEN RETURN OLD; END IF;
 DELETE FROM app_record_indexes WHERE tenant=NEW.tenant AND app=NEW.app AND entity=NEW.entity AND record_id=NEW.id;
 DELETE FROM app_record_references WHERE tenant=NEW.tenant AND app=NEW.app AND entity=NEW.entity AND record_id=NEW.id;
 FOR f IN SELECT value FROM app_models m,jsonb_array_elements(m.definition->'fields') WHERE m.tenant=NEW.tenant AND m.app=NEW.app AND m.entity=NEW.entity LOOP
  v:=NEW.fields->(f->>'name');
  IF v='null'::jsonb OR v IS NULL THEN CONTINUE; END IF;
  IF coalesce((f->>'indexed')::boolean,false) OR coalesce((f->>'unique')::boolean,false) THEN
   INSERT INTO app_record_indexes(tenant,app,entity,field,record_id,value,is_unique) VALUES(NEW.tenant,NEW.app,NEW.entity,f->>'name',NEW.id,v,coalesce((f->>'unique')::boolean,false));
  END IF;
  IF f->>'kind'='relations' THEN
   pos:=0;
   FOR target IN SELECT jsonb_array_elements_text(v) LOOP
    pos:=pos+1;
    INSERT INTO app_record_references(tenant,app,entity,record_id,field,position,target_entity,target_id) VALUES(NEW.tenant,NEW.app,NEW.entity,NEW.id,f->>'name',pos,f->>'references',target);
   END LOOP;
  ELSIF f->>'references' IS NOT NULL THEN
   INSERT INTO app_record_references(tenant,app,entity,record_id,field,position,target_entity,target_id) VALUES(NEW.tenant,NEW.app,NEW.entity,NEW.id,f->>'name',1,f->>'references',v#>>'{}');
  ELSIF f->>'coreReference' IS NOT NULL OR f->>'kind' IN ('image','file') THEN
   target:=CASE WHEN f->>'kind' IN ('image','file') THEN 'asset' ELSE f->>'coreReference' END;
   INSERT INTO app_record_references(tenant,app,entity,record_id,field,position,product_id,customer_id,order_id,channel_id,company_id,unit_id,asset_id)
    VALUES(NEW.tenant,NEW.app,NEW.entity,NEW.id,f->>'name',1,
     CASE WHEN target='product' THEN v#>>'{}' END,CASE WHEN target='customer' THEN v#>>'{}' END,
     CASE WHEN target='order' THEN v#>>'{}' END,CASE WHEN target='salesChannel' THEN v#>>'{}' END,
     CASE WHEN target='b2bCompany' THEN v#>>'{}' END,CASE WHEN target='b2bUnit' THEN v#>>'{}' END,
     CASE WHEN target='asset' THEN v#>>'{}' END);
  END IF;
 END LOOP;
 RETURN NEW;
END $$;

CREATE FUNCTION public.app_storage_accounting() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE shop text; row_delta bigint; byte_delta bigint; expected_table text;
BEGIN
 shop := CASE WHEN TG_OP='DELETE' THEN OLD.tenant ELSE NEW.tenant END;
 expected_table := 'app_'||substr(encode(sha256(convert_to(shop||':'||TG_ARGV[0],'UTF8')),'hex'),1,24)||'_'||TG_ARGV[1];
 IF TG_TABLE_NAME<>expected_table OR (TG_OP='UPDATE' AND NEW.tenant<>OLD.tenant) THEN
   RAISE EXCEPTION 'App storage tenant/table mismatch' USING ERRCODE='42501';
 END IF;
 row_delta := CASE WHEN TG_OP='INSERT' THEN 1 WHEN TG_OP='DELETE' THEN -1 ELSE 0 END;
 byte_delta := CASE WHEN TG_OP='DELETE' THEN 0 ELSE octet_length(to_jsonb(NEW)::text) END
             - CASE WHEN TG_OP='INSERT' THEN 0 ELSE octet_length(to_jsonb(OLD)::text) END;
 -- UPDATE serializes concurrent writes against this app's quota, independent of other tenants.
 UPDATE app_storage_usage SET rows=rows+row_delta,bytes=bytes+byte_delta,updated_at=now()
 WHERE tenant=shop AND app=TG_ARGV[0];
 IF NOT FOUND THEN RAISE EXCEPTION 'App storage quota is not initialized' USING ERRCODE='42501'; END IF;
 RETURN CASE WHEN TG_OP='DELETE' THEN OLD ELSE NEW END;
END $$;

CREATE FUNCTION public.app_sync_relations() RETURNS trigger
    LANGUAGE plpgsql
    AS $_$
DECLARE links text; values_json jsonb; item text; ordinal bigint;
BEGIN
 links := TG_ARGV[0]; values_json := to_jsonb(NEW)->TG_ARGV[1];
 IF TG_TABLE_NAME<>TG_ARGV[2] OR NEW.tenant<>current_setting('rac.tenant',true) THEN
   RAISE EXCEPTION 'App relation tenant/table mismatch' USING ERRCODE='42501';
 END IF;
 EXECUTE format('DELETE FROM public.%I WHERE tenant=$1 AND source_id=$2',links) USING NEW.tenant,NEW.id;
 IF values_json IS NOT NULL AND values_json<>'null'::jsonb THEN
   IF jsonb_typeof(values_json)<>'array' OR jsonb_array_length(values_json)>100 THEN
     RAISE EXCEPTION 'App relations require at most 100 record IDs' USING ERRCODE='23514';
   END IF;
   FOR item,ordinal IN SELECT value, ordinality FROM jsonb_array_elements_text(values_json) WITH ORDINALITY LOOP
     EXECUTE format('INSERT INTO public.%I(tenant,source_id,target_id,position) VALUES($1,$2,$3,$4)',links)
       USING NEW.tenant,NEW.id,item,ordinal;
   END LOOP;
 END IF;
 RETURN NEW;
END $_$;

CREATE FUNCTION public.b2b_adopt_allocation() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE
    name text := 'company-unit:' || NEW.unit_id;
BEGIN
 IF NEW.released THEN
  PERFORM public.kernel_adopt_return(NEW.tenant, name, NEW.order_id);
 ELSIF TG_OP = 'INSERT' THEN
  IF NOT EXISTS (SELECT 1 FROM public.kernel_mandates m WHERE m.tenant = NEW.tenant AND m.id = name) THEN
   PERFORM public.b2b_keep_unit_limit(u) FROM public.b2b_units u WHERE u.tenant = NEW.tenant AND u.id = NEW.unit_id;
  END IF;
  PERFORM public.kernel_adopt_purchase(NEW.tenant, name, NEW.order_id, 'order:' || NEW.order_id, NEW.currency, NEW.amount_minor, public.economic_now());
 END IF;
 RETURN NULL;
END $$;

CREATE FUNCTION public.b2b_keep_unit_limit(unit public.b2b_units) RETURNS void
    LANGUAGE plpgsql
    AS $$
DECLARE
    staff text := NULLIF(current_setting('veyndo.actor', true), '');
    period text := COALESCE(unit.data->>'budgetPeriod', 'month');
BEGIN
 IF public.kernel_keep_limit(unit.tenant, 'company-unit:' || unit.id, 'company_unit', ARRAY['place_order'],
  (unit.data->>'approvalAboveMinor')::bigint, NULL, (unit.data->>'budgetMinor')::bigint, unit.data->>'currency', period,
  COALESCE((unit.data->>'active')::boolean, false), CASE WHEN staff !~ '[:@]' THEN 'principal:' || staff END) THEN
  PERFORM public.kernel_adopt_purchase(b.tenant, 'company-unit:' || b.unit_id, b.order_id, 'order:' || b.order_id, b.currency, b.amount_minor,
   CASE WHEN date_trunc(period, o.created_at AT TIME ZONE 'UTC')::date = b.period_start THEN o.created_at ELSE b.period_start::timestamp AT TIME ZONE 'UTC' END)
  FROM public.b2b_budget_allocations b JOIN public.orders o ON o.tenant = b.tenant AND o.id = b.order_id
  WHERE b.tenant = unit.tenant AND b.unit_id = unit.id AND NOT b.released;
 END IF;
END $$;

CREATE FUNCTION public.b2b_unit_changed() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 PERFORM public.b2b_keep_unit_limit(NEW);
 RETURN NULL;
END $$;

CREATE FUNCTION public.capture_entity_history() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE rowdata jsonb;t text;k text;s jsonb;a jsonb;p jsonb;kind text;h record;relative integer;
BEGIN
 rowdata:=CASE WHEN TG_OP='DELETE' THEN to_jsonb(OLD) ELSE to_jsonb(NEW) END;
 t:=rowdata->>'tenant';kind:=TG_ARGV[0];k:=CASE WHEN TG_ARGV[1]='tenant' THEN 'base' ELSE rowdata->>TG_ARGV[1] END;
 IF TG_WHEN='BEFORE' THEN
  IF NOT EXISTS(SELECT 1 FROM entity_history WHERE tenant=t AND entity=kind AND entity_id=k AND transaction_id=txid_current()) THEN
   s:=entity_history_snapshot(kind,t,k);
   -- A creation needs nothing at commit: its after state is derived.
   INSERT INTO entity_history(tenant,entity,entity_id,transaction_id,actor,source,reason,before_state,compact,finalized,batch_id)
   VALUES(t,kind,k,txid_current(),nullif(current_setting('veyndo.actor',true),''),coalesce(nullif(current_setting('veyndo.source',true),''),'system'),nullif(current_setting('veyndo.reason',true),''),s,true,s IS NULL,nullif(current_setting('veyndo.history_batch',true),''));
  END IF;
 ELSE
  SELECT id,before_state,compact INTO h FROM entity_history WHERE tenant=t AND entity=kind AND entity_id=k AND transaction_id=txid_current() AND NOT finalized;
  IF NOT FOUND THEN RETURN CASE WHEN TG_OP='DELETE' THEN OLD ELSE NEW END; END IF;
  a:=entity_history_snapshot(kind,t,k);
  IF NOT h.compact THEN
   UPDATE entity_history SET after_state=a,finalized=true WHERE id=h.id;
  ELSIF a IS NOT DISTINCT FROM h.before_state THEN
   UPDATE entity_history SET before_state=NULL,before_patch='{}',finalized=true WHERE id=h.id;
  ELSIF a IS NULL THEN
   UPDATE entity_history SET finalized=true WHERE id=h.id;
  ELSE
   SELECT count(*) FILTER (WHERE x.compact AND x.before_patch IS NOT NULL) INTO relative
   FROM (SELECT e.compact,e.before_patch FROM entity_history e WHERE e.tenant=t AND e.entity=kind AND e.entity_id=k AND e.id<h.id ORDER BY e.id DESC LIMIT 15) x
   HAVING count(*)=15;
   p:=entity_history_diff(a,h.before_state);
   IF coalesce(relative,0)>=15 OR pg_column_size(p)>=pg_column_size(h.before_state) THEN
    UPDATE entity_history SET finalized=true WHERE id=h.id;
   ELSE
    UPDATE entity_history SET before_state=NULL,before_patch=p,finalized=true WHERE id=h.id;
   END IF;
  END IF;
 END IF;
 RETURN CASE WHEN TG_OP='DELETE' THEN OLD ELSE NEW END;
END $$;

CREATE FUNCTION public.cart_document(p_tenant text, p_status text, p_data jsonb) RETURNS jsonb
    LANGUAGE sql STABLE
    AS $$
SELECT CASE WHEN p_status='completed' AND p_data->'order'->>'compact'='true'
 THEN jsonb_set(p_data,'{order}',coalesce((SELECT o.data FROM public.orders o WHERE o.tenant=p_tenant AND o.id=p_data->'order'->>'id'),p_data->'order'))
 ELSE p_data END
$$;

CREATE FUNCTION public.category_tree_count(p_tenant text, p_id text) RETURNS void
    LANGUAGE sql
    AS $$
UPDATE public.category_tree t SET
 child_count = (SELECT count(*) FROM public.categories k WHERE k.tenant = p_tenant AND k.parent_id = p_id),
 active_child_count = (SELECT count(*) FROM public.categories k WHERE k.tenant = p_tenant AND k.parent_id = p_id
   AND k.data->>'active' = 'true' AND coalesce(k.data->>'visible', 'true') <> 'false')
WHERE t.tenant = p_tenant AND t.id = p_id;
$$;

CREATE FUNCTION public.category_tree_place(p_tenant text, p_id text) RETURNS void
    LANGUAGE sql
    AS $$
WITH RECURSIVE sub AS (
 SELECT c.id, c.parent_id,
  coalesce((SELECT t.path FROM public.category_tree t WHERE t.tenant = p_tenant AND t.id = c.parent_id AND NOT c.id = ANY(t.path)), '{}'::text[]) || c.id AS path
 FROM public.categories c WHERE c.tenant = p_tenant AND c.id = p_id
 UNION ALL
 SELECT c.id, c.parent_id, s.path || c.id FROM public.categories c JOIN sub s ON c.parent_id = s.id
 WHERE c.tenant = p_tenant AND cardinality(s.path) < 64 AND NOT c.id = ANY(s.path)
)
INSERT INTO public.category_tree(tenant, id, parent_id, path, depth, child_count, active_child_count)
SELECT p_tenant, s.id, s.parent_id, s.path, cardinality(s.path) - 1,
 (SELECT count(*) FROM public.categories k WHERE k.tenant = p_tenant AND k.parent_id = s.id),
 (SELECT count(*) FROM public.categories k WHERE k.tenant = p_tenant AND k.parent_id = s.id
   AND k.data->>'active' = 'true' AND coalesce(k.data->>'visible', 'true') <> 'false')
FROM sub s
ON CONFLICT (tenant, id) DO UPDATE SET parent_id = EXCLUDED.parent_id, path = EXCLUDED.path,
 depth = EXCLUDED.depth, child_count = EXCLUDED.child_count, active_child_count = EXCLUDED.active_child_count;
$$;

CREATE FUNCTION public.category_tree_sync() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 IF TG_OP = 'DELETE' OR (TG_OP = 'UPDATE' AND (NEW.tenant, NEW.id) IS DISTINCT FROM (OLD.tenant, OLD.id)) THEN
  DELETE FROM public.category_tree WHERE tenant = OLD.tenant AND id = OLD.id;
  IF OLD.parent_id IS NOT NULL THEN PERFORM public.category_tree_count(OLD.tenant, OLD.parent_id); END IF;
  IF TG_OP = 'DELETE' THEN RETURN OLD; END IF;
 END IF;
 IF TG_OP = 'INSERT' OR (NEW.tenant, NEW.id) IS DISTINCT FROM (OLD.tenant, OLD.id)
    OR NEW.parent_id IS DISTINCT FROM OLD.parent_id THEN
  PERFORM public.category_tree_place(NEW.tenant, NEW.id);
  IF TG_OP = 'UPDATE' AND OLD.parent_id IS NOT NULL AND OLD.parent_id IS DISTINCT FROM NEW.parent_id THEN
   PERFORM public.category_tree_count(OLD.tenant, OLD.parent_id);
  END IF;
 END IF;
 IF NEW.parent_id IS NOT NULL AND (TG_OP = 'INSERT' OR NEW.parent_id IS DISTINCT FROM OLD.parent_id
    OR NEW.data->'active' IS DISTINCT FROM OLD.data->'active' OR NEW.data->'visible' IS DISTINCT FROM OLD.data->'visible') THEN
  PERFORM public.category_tree_count(NEW.tenant, NEW.parent_id);
 END IF;
 RETURN NEW;
END $$;

CREATE FUNCTION public.claim_resource_lease(p_id text, p_tenant text, p_class text, p_limit bigint, p_slots integer) RETURNS boolean
    LANGUAGE plpgsql
    SET search_path TO 'public', 'pg_temp'
    AS $$
BEGIN
 IF p_slots<1 OR p_limit<1 THEN RAISE EXCEPTION 'Invalid resource budget'; END IF;
 PERFORM pg_advisory_xact_lock(hashtextextended('resource:'||p_tenant||':'||p_class,817361));
 DELETE FROM resource_leases WHERE tenant=p_tenant AND class=p_class AND expires_at<=now();
 IF (SELECT coalesce(sum(slots),0) FROM resource_leases WHERE tenant=p_tenant AND class=p_class)+p_slots>p_limit THEN RETURN false; END IF;
 INSERT INTO resource_leases(id,tenant,class,expires_at,slots) VALUES(p_id,p_tenant,p_class,now()+interval '310 seconds',p_slots);
 RETURN true;
END $$;

CREATE FUNCTION public.cognitive_error_delta() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE old_code text; new_code text; old_shop text; new_shop text;
BEGIN
 IF TG_OP<>'INSERT' THEN old_code=OLD.error_code; old_shop=OLD.tenant; END IF;
 IF TG_OP<>'DELETE' THEN new_code=NEW.error_code; new_shop=NEW.tenant; END IF;
 IF old_code IS NOT DISTINCT FROM new_code AND old_shop IS NOT DISTINCT FROM new_shop THEN RETURN NULL; END IF;
 INSERT INTO knowledge_index_error_deltas(tenant,code,jobs)
 SELECT d.shop,d.code,d.jobs FROM (VALUES(old_shop,old_code,-1),(new_shop,new_code,1)) d(shop,code,jobs)
 WHERE d.code IS NOT NULL AND EXISTS(SELECT 1 FROM tenants WHERE id=d.shop);
 RETURN NULL;
END $$;

CREATE FUNCTION public.cognitive_products_changed() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 IF TG_OP='INSERT' THEN
  INSERT INTO embedding_jobs(tenant,kind,object_id)
  SELECT DISTINCT n.tenant,'product',n.id FROM changed_new n ORDER BY 1,3
  ON CONFLICT(tenant,kind,object_id) DO UPDATE SET revision=embedding_jobs.revision+1,attempts=0,available_at=now(),lease=NULL,lease_until=NULL,error_code=NULL;
 ELSE
  INSERT INTO embedding_jobs(tenant,kind,object_id)
  SELECT DISTINCT n.tenant,'product',n.id FROM changed_new n JOIN changed_old o ON o.tenant=n.tenant AND o.id=n.id
  WHERE n.name IS DISTINCT FROM o.name OR n.description IS DISTINCT FROM o.description OR n.category IS DISTINCT FROM o.category
  ORDER BY 1,3
  ON CONFLICT(tenant,kind,object_id) DO UPDATE SET revision=embedding_jobs.revision+1,attempts=0,available_at=now(),lease=NULL,lease_until=NULL,error_code=NULL;
 END IF;
 RETURN NULL;
END $$;

CREATE FUNCTION public.cognitive_relation_write() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 IF TG_OP<>'INSERT' THEN
  INSERT INTO knowledge_relation_history VALUES(OLD.tenant,OLD.kind,OLD.source_id,OLD.target_id,OLD.revision,to_jsonb(OLD),OLD.recorded_from,clock_timestamp()) ON CONFLICT DO NOTHING;
 END IF;
 IF TG_OP='DELETE' THEN RETURN OLD; END IF;
 IF TG_OP='UPDATE' THEN NEW.revision=OLD.revision+1;NEW.recorded_from=clock_timestamp(); END IF;
 IF NEW.kind IN ('PAIRS_WITH','CO_PURCHASED') THEN NEW.target_kind='product';
 ELSIF NEW.kind='HAS_DOCUMENT' THEN NEW.target_kind='document';
 ELSIF NEW.kind='REFERENCES_PRODUCT' THEN NEW.source_kind='support';NEW.target_kind='product';
 END IF;
 IF NEW.kind IN ('SERVES','PAIRS_WITH') THEN NEW.state='confirmed'; END IF;
 INSERT INTO knowledge_nodes(tenant,kind,id) VALUES(NEW.tenant,NEW.source_kind,NEW.source_id),(NEW.tenant,NEW.target_kind,NEW.target_id) ON CONFLICT DO NOTHING;
 RETURN NEW;
END $$;

CREATE FUNCTION public.cognitive_source_changed() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE object_key text;
BEGIN
 IF TG_TABLE_NAME='products' THEN
  object_key=NEW.id;
  IF TG_OP='UPDATE' AND NEW.name IS NOT DISTINCT FROM OLD.name AND NEW.description IS NOT DISTINCT FROM OLD.description AND NEW.category IS NOT DISTINCT FROM OLD.category THEN RETURN NEW; END IF;
 ELSE
  object_key=NEW.document_id||':'||NEW.position;
  IF TG_OP='UPDATE' AND NEW.text IS NOT DISTINCT FROM OLD.text THEN RETURN NEW; END IF;
 END IF;
 INSERT INTO embedding_jobs(tenant,kind,object_id) VALUES(NEW.tenant,TG_ARGV[0],object_key)
 ON CONFLICT(tenant,kind,object_id) DO UPDATE SET revision=embedding_jobs.revision+1,attempts=0,available_at=now(),lease=NULL,lease_until=NULL,error_code=NULL;
 RETURN NEW;
END $$;

CREATE FUNCTION public.cognitive_status_batch() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE sign integer := CASE WHEN TG_OP='DELETE' THEN -1 ELSE 1 END;
BEGIN
 INSERT INTO knowledge_index_deltas(tenant,indexed_products,pending_jobs)
 SELECT tenant,
  CASE WHEN TG_TABLE_NAME='semantic_products' THEN sign*count(*) ELSE 0 END,
  CASE WHEN TG_TABLE_NAME='embedding_jobs' THEN sign*count(*) ELSE 0 END
 FROM changed GROUP BY tenant;
 RETURN NULL;
END $$;

CREATE FUNCTION public.cognitive_status_delta() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE shop text; delta integer;
BEGIN
 shop=CASE WHEN TG_OP='DELETE' THEN OLD.tenant ELSE NEW.tenant END;
 delta=CASE WHEN TG_OP='DELETE' THEN -1 ELSE 1 END;
 IF EXISTS(SELECT 1 FROM tenants WHERE id=shop) THEN
  INSERT INTO knowledge_index_status(tenant) VALUES(shop) ON CONFLICT DO NOTHING;
  UPDATE knowledge_index_status SET
   indexed_products=indexed_products+CASE WHEN TG_TABLE_NAME='semantic_products' THEN delta ELSE 0 END,
   pending_jobs=pending_jobs+CASE WHEN TG_TABLE_NAME='embedding_jobs' THEN delta ELSE 0 END
  WHERE tenant=shop;
 END IF;
 RETURN NULL;
END $$;

CREATE FUNCTION public.cognitive_vector_digest() RETURNS trigger
    LANGUAGE plpgsql
    AS $$ BEGIN NEW.vector_digest=md5(NEW.embedding::text); RETURN NEW; END $$;

CREATE FUNCTION public.customers_adopt_link_purchase() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE
    name text := 'agent-link:' || NEW.link_id;
BEGIN
 IF NEW.status IN ('reserved', 'placed') THEN
  IF NOT EXISTS (SELECT 1 FROM public.kernel_mandates m WHERE m.tenant = NEW.tenant AND m.id = name) THEN
   PERFORM public.customers_keep_link_limit(l, l.status = 'active') FROM public.agent_links l WHERE l.tenant = NEW.tenant AND l.id = NEW.link_id;
  END IF;
  PERFORM public.kernel_adopt_purchase(NEW.tenant, name, NEW.id, COALESCE('order:' || NEW.order_id, 'purchase:' || NEW.id),
   NEW.currency, NEW.amount_minor, public.economic_now());
 ELSIF NEW.status = 'released' THEN
  PERFORM public.kernel_adopt_return(NEW.tenant, name, NEW.id);
 END IF;
 RETURN NULL;
END $$;

CREATE FUNCTION public.customers_keep_link_limit(link public.agent_links, p_active boolean) RETURNS void
    LANGUAGE plpgsql
    AS $$
DECLARE
    staff text := NULLIF(current_setting('veyndo.actor', true), '');
BEGIN
 IF link.status = 'requested' THEN
  RETURN;
 END IF;
 IF public.kernel_keep_limit(link.tenant, 'agent-link:' || link.id, 'personal_agent',
  CASE WHEN link.approval_mode = 'never' THEN ARRAY['place_order'] ELSE ARRAY['exceed_limit', 'place_order'] END,
  CASE WHEN link.approval_mode = 'always' THEN 0 END, link.order_limit_minor, link.period_limit_minor, link.currency, link.period, p_active,
  CASE WHEN staff = 'agent-link:' || link.id THEN staff WHEN staff ~ '[:@]' THEN 'principal:' || link.customer_id
   ELSE 'principal:' || COALESCE(staff, link.customer_id) END) THEN
  PERFORM public.kernel_adopt_purchase(p.tenant, 'agent-link:' || p.link_id, p.id, COALESCE('order:' || p.order_id, 'purchase:' || p.id),
   p.currency, p.amount_minor, p.created_at)
  FROM public.agent_link_purchases p WHERE p.tenant = link.tenant AND p.link_id = link.id AND p.status IN ('reserved', 'placed');
 END IF;
END $$;

CREATE FUNCTION public.customers_link_changed() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 IF TG_OP <> 'DELETE' THEN
  PERFORM public.customers_keep_link_limit(NEW, NEW.status = 'active');
 ELSIF NOT public.veyndo_shop_leaving(OLD.tenant) THEN
  PERFORM public.customers_keep_link_limit(OLD, false);
 END IF;
 RETURN NULL;
END $$;

CREATE FUNCTION public.economic_now() RETURNS timestamp with time zone
    LANGUAGE sql STABLE
    AS $$ SELECT CASE WHEN current_setting('rac.tenant', true) LIKE 'stage-%' THEN public.sandbox_time(current_setting('rac.tenant', true)) ELSE now() END $$;

CREATE FUNCTION public.emit_agent_run_state() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 IF NEW.run_state IS NOT NULL AND (TG_OP='INSERT' OR NEW.run_state IS DISTINCT FROM OLD.run_state) THEN
  INSERT INTO outbox(tenant,kind,data) VALUES(NEW.tenant,'intelligence.run.changed',
   jsonb_build_object('taskId',NEW.id,'state',NEW.run_state,'revision',NEW.run_revision));
 END IF;
 RETURN NEW;
END $$;

CREATE FUNCTION public.emit_read_cache_event() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 IF TG_OP='DELETE' THEN RETURN OLD; END IF;
 INSERT INTO outbox(tenant,kind,data) VALUES(NEW.tenant,'cache.invalidate',jsonb_build_object('namespace',TG_TABLE_NAME));
 RETURN NEW;
END $$;

CREATE FUNCTION public.entity_history_apply(base jsonb, patch jsonb) RETURNS jsonb
    LANGUAGE plpgsql IMMUTABLE
    AS $$
DECLARE result jsonb; k text; v jsonb;
BEGIN
 IF patch IS NULL THEN RETURN base; END IF;
 IF patch ? 'n' THEN RETURN NULL; END IF;
 IF patch ? 'v' THEN RETURN patch->'v'; END IF;
 IF NOT (patch ? 'o' OR patch ? 'd') THEN RETURN base; END IF;
 result:=CASE WHEN jsonb_typeof(base)='object' THEN base ELSE '{}' END;
 FOR k,v IN SELECT * FROM jsonb_each(coalesce(patch->'o','{}')) LOOP
  result:=jsonb_set(result,ARRAY[k],coalesce(public.entity_history_apply(result->k,v),'null'),true);
  IF v ? 'n' THEN result:=result-k; END IF;
 END LOOP;
 FOR k IN SELECT * FROM jsonb_array_elements_text(coalesce(patch->'d','[]')) LOOP
  result:=result-k;
 END LOOP;
 RETURN result;
END $$;

CREATE FUNCTION public.entity_history_diff(source jsonb, target jsonb) RETURNS jsonb
    LANGUAGE plpgsql IMMUTABLE
    AS $$
DECLARE changed jsonb := '{}'; removed jsonb := '[]'; k text; v jsonb; result jsonb := '{}';
BEGIN
 IF target IS NULL THEN RETURN '{"n":true}'; END IF;
 IF source IS NOT DISTINCT FROM target THEN RETURN '{}'; END IF;
 IF source IS NULL OR jsonb_typeof(source)<>'object' OR jsonb_typeof(target)<>'object' THEN
  RETURN jsonb_build_object('v',target);
 END IF;
 FOR k,v IN SELECT * FROM jsonb_each(target) LOOP
  IF NOT source ? k OR source->k IS DISTINCT FROM v THEN
   changed:=changed||jsonb_build_object(k,public.entity_history_diff(source->k,v));
  END IF;
 END LOOP;
 FOR k IN SELECT * FROM jsonb_object_keys(source) LOOP
  IF NOT target ? k THEN removed:=removed||to_jsonb(k); END IF;
 END LOOP;
 IF changed<>'{}' THEN result:=result||jsonb_build_object('o',changed); END IF;
 IF removed<>'[]' THEN result:=result||jsonb_build_object('d',removed); END IF;
 RETURN result;
END $$;

CREATE FUNCTION public.entity_history_snapshot(kind text, t text, k text) RETURNS jsonb
    LANGUAGE plpgsql
    AS $$
DECLARE s jsonb;
BEGIN
 IF kind='role' THEN SELECT to_jsonb(r)-'tenant' INTO s FROM workspace_roles r WHERE tenant=t AND id=k; RETURN s; END IF;
 IF kind='input' THEN SELECT to_jsonb(r)-'tenant' INTO s FROM automation_inputs r WHERE tenant=t AND id=k; RETURN s; END IF;
 RETURN entity_history_snapshot_before_roles(kind,t,k);
END $$;

CREATE FUNCTION public.entity_history_snapshot_before_b2b(kind text, t text, k text) RETURNS jsonb
    LANGUAGE plpgsql
    AS $$
DECLARE state jsonb;metadata jsonb;
BEGIN
 state:=entity_history_snapshot_v034(kind,t,k);
 IF kind='customer' AND state IS NOT NULL THEN
  SELECT jsonb_build_object('customerNumber',customer_number,'salesChannelId',sales_channel_id,'languageId',language_id,'firstLogin',first_login,'lastLogin',last_login,'lastPaymentMethodId',last_payment_method_id,'automation',automation) INTO metadata FROM customers WHERE tenant=t AND email=k;
  state:=state||metadata;
 END IF;
 RETURN state;
END $$;

CREATE FUNCTION public.entity_history_snapshot_before_roles(kind text, t text, k text) RETURNS jsonb
    LANGUAGE plpgsql
    AS $$
DECLARE s jsonb;
BEGIN
 IF kind='b2bCompany' THEN
  SELECT to_jsonb(r)-'tenant' INTO s FROM b2b_companies r WHERE tenant=t AND id=k;
 ELSIF kind='b2bUnit' THEN
  SELECT (to_jsonb(r)-'tenant')||jsonb_build_object(
   'members',coalesce((SELECT jsonb_agg(to_jsonb(m)-'tenant' ORDER BY customer_id) FROM b2b_members m WHERE m.tenant=t AND m.unit_id=k),'[]'),
   'catalog',coalesce((SELECT jsonb_agg(product_id ORDER BY product_id) FROM b2b_catalog WHERE tenant=t AND unit_id=k),'[]'))
   INTO s FROM b2b_units r WHERE tenant=t AND id=k;
 ELSIF kind='b2bQuote' THEN
  SELECT (to_jsonb(r)-'tenant') #- '{data,quote,token}' INTO s FROM b2b_quotes r WHERE tenant=t AND id=k;
 ELSIF kind='b2bList' THEN
  SELECT to_jsonb(r)-'tenant' INTO s FROM b2b_lists r WHERE tenant=t AND id=k;
 ELSIF kind='b2bApproval' THEN
  SELECT (to_jsonb(r)-'tenant') #- '{data,quote,token}' INTO s FROM b2b_approvals r WHERE tenant=t AND id=k;
 ELSE RETURN entity_history_snapshot_before_b2b(kind,t,k);
 END IF;
 RETURN s;
END $$;

CREATE FUNCTION public.entity_history_snapshot_v034(kind text, t text, k text) RETURNS jsonb
    LANGUAGE plpgsql
    AS $_$
DECLARE state jsonb;tab text;keycol text;
BEGIN
 IF kind='product' THEN
  SELECT jsonb_build_object('record',to_jsonb(p)-'tenant',
   'translations',coalesce((SELECT jsonb_object_agg(l.locale,jsonb_build_object('name',x.name,'description',x.description)) FROM product_translations x JOIN languages l ON l.id=x.language_id WHERE x.tenant=t AND x.product_id=k),'{}'),
   'categories',coalesce((SELECT jsonb_agg(category_id ORDER BY category_id) FROM product_categories WHERE tenant=t AND product_id=k),'[]'),
   'channels',coalesce((SELECT jsonb_agg(jsonb_build_object('id',channel_id,'visible',visible) ORDER BY channel_id) FROM product_channel_visibility WHERE tenant=t AND product_id=k),'[]')) INTO state FROM products p WHERE p.tenant=t AND p.id=k;
  RETURN state;
 ELSIF kind='customer' THEN
  SELECT jsonb_build_object('id',c.id,'email',c.email,'profile',c.profile,'company',c.company,'customerGroup',c.group_name,'active',c.active,'revision',c.revision,'defaultBillingAddressId',c.default_billing_address_id,'defaultShippingAddressId',c.default_shipping_address_id,
   'addresses',coalesce((SELECT jsonb_agg(jsonb_build_object('id',a.id,'address',a.data,'revision',a.revision) ORDER BY a.id) FROM customer_addresses a WHERE a.tenant=t AND a.email=k),'[]')) INTO state FROM customers c WHERE c.tenant=t AND c.email=k;
  RETURN state;
 ELSIF kind='order' THEN
  SELECT data #- '{cart,token}' INTO state FROM orders WHERE tenant=t AND id=k;RETURN state;
 END IF;
 SELECT x.tab,x.keycol INTO tab,keycol FROM (VALUES
  ('category','categories','id'),('settings','commerce_settings','tenant'),('checkoutChannel','commerce_overrides','channel_id'),
  ('company','receipt_settings','tenant'),('companyChannel','company_overrides','channel_id'),
  ('rule','commerce_rules','id'),('flow','commerce_flows','id'),('promotion','commerce_promotions','id'),
  ('channel','sales_channels','id'),('source','knowledge_documents','id')) x(kind,tab,keycol) WHERE x.kind=$1;
 IF tab IS NULL THEN RAISE EXCEPTION 'Unknown history entity'; END IF;
 EXECUTE format('SELECT to_jsonb(r)-''tenant'' FROM %I r WHERE tenant=$1 AND %I=$2',tab,keycol) INTO state USING t,CASE WHEN keycol='tenant' THEN t ELSE k END;
 RETURN state;
END $_$;

CREATE FUNCTION public.entity_history_states(p_tenant text, p_entity text, p_id text, upper bigint, wanted integer, changes_only boolean) RETURNS TABLE(id bigint, actor text, source text, reason text, created_at timestamp with time zone, batch_id text, before_state jsonb, after_state jsonb)
    LANGUAGE plpgsql STABLE
    AS $$
DECLARE anchor_id bigint; anchor_state jsonb; r record; cur jsonb; b jsonb; a jsonb; emitted integer := 0; started boolean := false;
BEGIN
 -- The nearest version above the window whose before state is stored in full.
 SELECT e.id,e.before_state INTO anchor_id,anchor_state FROM entity_history e
 WHERE e.tenant=p_tenant AND e.entity=p_entity AND e.entity_id=p_id AND e.id>=upper
   AND (NOT e.compact OR e.before_patch IS NULL)
 ORDER BY e.id LIMIT 1;
 IF anchor_id IS NOT NULL THEN cur:=anchor_state; started:=true; END IF;
 FOR r IN SELECT e.id,e.actor,e.source,e.reason,e.created_at,e.batch_id,e.compact,e.before_state,e.before_patch,e.after_state
  FROM entity_history e
  WHERE e.tenant=p_tenant AND e.entity=p_entity AND e.entity_id=p_id AND e.id<coalesce(anchor_id,9223372036854775807)
  ORDER BY e.id DESC
 LOOP
  IF NOT started THEN cur:=entity_history_snapshot(p_entity,p_tenant,p_id); started:=true; END IF;
  IF r.compact THEN
   a:=cur;
   b:=CASE WHEN r.before_patch IS NULL THEN r.before_state ELSE entity_history_apply(a,r.before_patch) END;
  ELSE
   a:=r.after_state; b:=r.before_state;
  END IF;
  cur:=b;
  CONTINUE WHEN r.id>=upper;
  CONTINUE WHEN changes_only AND b IS NOT DISTINCT FROM a;
  id:=r.id; actor:=r.actor; source:=r.source; reason:=r.reason; created_at:=r.created_at; batch_id:=r.batch_id;
  before_state:=b; after_state:=a;
  RETURN NEXT;
  emitted:=emitted+1;
  EXIT WHEN emitted>=wanted;
 END LOOP;
END $$;

CREATE FUNCTION public.forget_flow_steps() RETURNS trigger
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
BEGIN
 UPDATE public.flow_steps SET result=NULL,error=NULL WHERE job=NEW.id;
 RETURN NULL;
END;
$$;

CREATE FUNCTION public.guard_sandbox_clock() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 IF TG_OP = 'DELETE' THEN
  -- A clock goes with its shop and never alone; the last copy of a shop that moved away goes table by table.
  IF EXISTS (SELECT 1 FROM public.tenants t WHERE t.id = OLD.tenant) AND NOT public.veyndo_shop_leaving(OLD.tenant) THEN
   RAISE EXCEPTION 'The clock of a sandbox cannot be taken away' USING ERRCODE = 'check_violation';
  END IF;
  RETURN OLD;
 END IF;
 IF NOT EXISTS (SELECT 1 FROM public.shop_environments e WHERE e.tenant = NEW.tenant AND e.preview_owner IS NULL) THEN
  RAISE EXCEPTION 'Only a private sandbox has a clock that can be set' USING ERRCODE = 'check_violation';
 END IF;
 IF TG_OP = 'UPDATE' AND (NEW.tenant <> OLD.tenant OR NEW.stands_at < OLD.stands_at) THEN
  RAISE EXCEPTION 'The clock of a sandbox only goes forward' USING ERRCODE = 'check_violation';
 END IF;
 RETURN NEW;
END;
$$;

CREATE FUNCTION public.initialize_workspace_roles() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'public'
    AS $$
BEGIN
 IF to_regprocedure('public.seed_workspace_roles(text)') IS NOT NULL THEN
  PERFORM public.seed_workspace_roles(NEW.id);
 END IF;
 RETURN NEW;
END $$;

CREATE FUNCTION public.intelligence_capture_clock() RETURNS trigger
    LANGUAGE plpgsql
    AS $$BEGIN
 IF NEW.environment='live' AND NEW.state IN ('captured','captured_late') AND NEW.capture_id IS NOT NULL
 AND NEW.capture_confirmed_at IS NULL THEN NEW.capture_confirmed_at=now();END IF;
 IF TG_OP='UPDATE' AND OLD.capture_confirmed_at IS NOT NULL THEN NEW.capture_confirmed_at=OLD.capture_confirmed_at;END IF;
 RETURN NEW;END$$;

CREATE FUNCTION public.intelligence_order_payment(shop text, placed text, simulated boolean) RETURNS TABLE(currency text, captured_minor bigint, refunded_minor bigint, closed boolean, confirmed_at timestamp with time zone)
    LANGUAGE sql STABLE
    AS $$
 SELECT p.currency,
  CASE WHEN p.capture_id IS NOT NULL AND p.state IN ('captured','captured_late','partially_captured','partially_refunded','refunded')
   THEN coalesce((p.provider_context->>'capturedAmountMinor')::bigint,p.amount_minor) END,
  p.refunded_minor, p.capture_id IS NULL AND p.state IN ('cancelled','expired'), p.capture_confirmed_at
 FROM public.payment_attempts p WHERE NOT simulated AND p.tenant=shop AND p.order_id=placed AND p.environment='live'
 UNION ALL
 SELECT o.data->'money'->'currency'->>'code',
  CASE WHEN o.data->'payment'->>'state' IN ('authorized','paid') THEN (o.data->'money'->>'minor')::bigint END,
  0, o.data->'payment'->>'state'='cancelled', o.created_at
 FROM public.orders o WHERE simulated AND o.tenant=shop AND o.id=placed
$$;

CREATE FUNCTION public.keep_published_model_version() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
BEGIN
    IF NEW.definition = OLD.definition THEN
        RETURN OLD;
    END IF;
    RETURN NULL;
END;
$$;

CREATE FUNCTION public.keeps_own_time(shop text) RETURNS boolean
    LANGUAGE plpgsql STABLE
    AS $$
BEGIN
 RETURN shop LIKE 'stage-%' AND EXISTS (SELECT 1 FROM public.sandbox_clocks c WHERE c.tenant = shop);
END;
$$;

CREATE FUNCTION public.kernel_adopt_purchase(p_tenant text, p_mandate text, p_reference text, p_subject text, p_unit text, p_amount bigint, p_at timestamp with time zone) RETURNS void
    LANGUAGE plpgsql
    AS $$
BEGIN
 IF p_amount <= 0 OR EXISTS (SELECT 1 FROM public.tenants t WHERE t.id = p_tenant AND t.status = 'arriving') THEN
  RETURN;
 END IF;
 WITH counted AS (
  INSERT INTO public.kernel_mandate_spend(tenant, id, mandate_id, acting_mandate_id, verb, reference, subject, unit, amount_minor, recorded_at)
  SELECT p_tenant, gen_random_uuid()::text, p_mandate, p_mandate, 'place_order', p_reference, p_subject, p_unit, p_amount, p_at
  WHERE NOT EXISTS (SELECT 1 FROM public.kernel_mandate_spend s
                    WHERE s.tenant = p_tenant AND s.mandate_id = p_mandate AND s.reference = p_reference)
  ON CONFLICT DO NOTHING RETURNING *)
 INSERT INTO public.kernel_state_events(tenant, entity_kind, entity_id, event_type, payload)
 SELECT c.tenant, 'mandate_spend', c.id, 'mandate.reserved', to_jsonb(c) FROM counted c;
END $$;

CREATE FUNCTION public.kernel_adopt_return(p_tenant text, p_mandate text, p_reference text) RETURNS void
    LANGUAGE plpgsql
    AS $$
BEGIN
 IF EXISTS (SELECT 1 FROM public.tenants t WHERE t.id = p_tenant AND t.status = 'arriving') THEN
  RETURN;
 END IF;
 WITH returned AS (
  INSERT INTO public.kernel_mandate_spend(tenant, id, mandate_id, acting_mandate_id, verb, reference, subject, unit, amount_minor, returns_id)
  SELECT s.tenant, gen_random_uuid()::text, s.mandate_id, s.acting_mandate_id, 'return_order', s.reference, s.subject, s.unit, -s.amount_minor, s.id
  FROM public.kernel_mandate_spend s
  WHERE s.tenant = p_tenant AND s.mandate_id = p_mandate AND s.reference = p_reference AND s.returns_id IS NULL
  ON CONFLICT DO NOTHING RETURNING *)
 INSERT INTO public.kernel_state_events(tenant, entity_kind, entity_id, event_type, payload)
 SELECT r.tenant, 'mandate_spend', r.id, 'mandate.returned', to_jsonb(r) FROM returned r;
END $$;

CREATE FUNCTION public.kernel_check_ledger_conservation() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE
    v_tx_id text;
    v_tenant text;
    v_imbalance record;
BEGIN
    v_tx_id := COALESCE(NEW.transaction_id, OLD.transaction_id);
    v_tenant := COALESCE(NEW.tenant, OLD.tenant);
    SELECT unit, COALESCE(SUM(debit_minor), 0) - COALESCE(SUM(credit_minor), 0) AS diff
      INTO v_imbalance
      FROM public.kernel_ledger_entries
     WHERE tenant = v_tenant AND transaction_id = v_tx_id
     GROUP BY unit
    HAVING COALESCE(SUM(debit_minor), 0) - COALESCE(SUM(credit_minor), 0) <> 0
     LIMIT 1;
    IF FOUND THEN
        RAISE EXCEPTION 'kernel ledger conservation violation in tx % (unit %, diff %)',
            v_tx_id, v_imbalance.unit, v_imbalance.diff
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NULL;
END;
$$;

CREATE FUNCTION public.kernel_guard_agreed_terms() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    RAISE EXCEPTION 'agreed terms and due dates are fixed when the agreement is committed'
        USING ERRCODE = 'check_violation';
END;
$$;

CREATE FUNCTION public.kernel_guard_mandate_approval() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE
    granted text[] := ARRAY['approver_principal_id', 'approver_mandate_id', 'approved_at', 'approved_reference', 'expires_at'];
    consumed text[] := ARRAY['consumed_at', 'consumed_reference'];
BEGIN
    IF TG_OP = 'DELETE' AND public.veyndo_shop_leaving(OLD.tenant) THEN
        RETURN OLD;
    END IF;
    IF TG_OP = 'UPDATE' THEN
        IF to_jsonb(NEW) = to_jsonb(OLD) THEN
            RETURN NEW;
        END IF;
        -- Another person may take over an unused approval, which then rests on them alone.
        IF OLD.consumed_at IS NULL AND NEW.approved_at IS NOT NULL
           AND NEW.approver_principal_id IS DISTINCT FROM OLD.approver_principal_id
           AND to_jsonb(NEW) - granted = to_jsonb(OLD) - granted THEN
            RETURN NEW;
        END IF;
        IF OLD.approved_at IS NOT NULL AND OLD.consumed_at IS NULL AND NEW.consumed_at IS NOT NULL
           AND to_jsonb(NEW) - consumed = to_jsonb(OLD) - consumed THEN
            RETURN NEW;
        END IF;
    END IF;
    RAISE EXCEPTION 'a kernel approval is granted by one person at a time and consumed once; it never changes otherwise'
        USING ERRCODE = 'check_violation';
END;
$$;

CREATE FUNCTION public.kernel_guard_meter_reading() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    IF TG_OP = 'DELETE' AND public.veyndo_shop_leaving(OLD.tenant) THEN
        RETURN OLD;
    END IF;
    IF TG_OP = 'UPDATE' AND NEW.period_closed AND NOT OLD.period_closed
       AND to_jsonb(NEW) - 'period_closed' = to_jsonb(OLD) - 'period_closed' THEN
        RETURN NEW;
    END IF;
    IF TG_OP = 'UPDATE' AND to_jsonb(NEW) = to_jsonb(OLD) THEN
        RETURN NEW;
    END IF;
    RAISE EXCEPTION 'kernel meter readings are immutable; only an open period may close'
        USING ERRCODE = 'check_violation';
END;
$$;

CREATE FUNCTION public.kernel_guard_state_event() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE
    party jsonb := NULLIF(current_setting('rac.kernel_party', true), '')::jsonb;
BEGIN
    IF TG_OP = 'DELETE' AND public.veyndo_shop_leaving(OLD.tenant) THEN
        RETURN OLD;
    END IF;
    IF party->>'named' !~ '^(company|cart|order):' THEN
        IF TG_OP = 'UPDATE' AND OLD.entity_kind IN ('quote', 'agreement', 'ledger_account')
           AND to_jsonb(NEW) - 'payload' = to_jsonb(OLD) - 'payload'
           AND NEW.payload = public.kernel_referred(OLD.payload, party) THEN
            RETURN NEW;
        END IF;
        IF TG_OP = 'DELETE' AND OLD.entity_kind = 'principal' AND OLD.entity_id = party->>'namedPrincipal'
           AND NOT EXISTS (SELECT 1 FROM public.kernel_principals p WHERE p.tenant = OLD.tenant AND p.id = OLD.entity_id) THEN
            RETURN OLD;
        END IF;
    END IF;
    RAISE EXCEPTION 'kernel table % is append-only; use reversing entries', TG_TABLE_NAME
        USING ERRCODE = 'check_violation';
END;
$$;

CREATE FUNCTION public.kernel_keep_agreement_names() RETURNS trigger
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
BEGIN
 INSERT INTO public.kernel_agreement_names AS k(tenant, name, agreement_id, model_id, rank)
 SELECT NEW.tenant, n.name, NEW.id, split_part(NEW.model_lock_id, '@', 1), n.rank
 FROM public.kernel_names_of_agreement(NEW.id, NEW.idempotency_key) n
 ON CONFLICT (tenant, name) DO UPDATE SET agreement_id = EXCLUDED.agreement_id, model_id = EXCLUDED.model_id, rank = EXCLUDED.rank
 WHERE (EXCLUDED.rank, EXCLUDED.agreement_id) < (k.rank, k.agreement_id);
 RETURN NULL;
END $$;

CREATE FUNCTION public.kernel_keep_limit(p_tenant text, p_id text, p_kind text, p_actions text[], p_threshold bigint, p_action_ceiling bigint, p_ceiling bigint, p_unit text, p_period text, p_active boolean, p_actor text) RETURNS boolean
    LANGUAGE plpgsql
    AS $$
DECLARE
    known public.kernel_mandates;
    terms jsonb := jsonb_build_object('allowedActions', to_jsonb(p_actions));
BEGIN
 IF EXISTS (SELECT 1 FROM public.tenants t WHERE t.id = p_tenant AND t.status = 'arriving') THEN
  RETURN false;
 END IF;
 SELECT * INTO known FROM public.kernel_mandates m WHERE m.tenant = p_tenant AND m.id = p_id FOR NO KEY UPDATE;
 IF NOT FOUND THEN
  INSERT INTO public.kernel_principals(tenant, id, party_ref, display_kind) VALUES (p_tenant, p_id, p_id, p_kind) ON CONFLICT DO NOTHING;
  IF FOUND THEN
   INSERT INTO public.kernel_state_events(tenant, entity_kind, entity_id, event_type, actor, payload)
   SELECT p.tenant, 'principal', p.id, 'principal.saved', p_actor, to_jsonb(p) FROM public.kernel_principals p WHERE p.tenant = p_tenant AND p.id = p_id;
  END IF;
  INSERT INTO public.kernel_mandates(tenant, id, principal_id, role, scope, approval_threshold_minor, action_ceiling_minor, budget_ceiling_minor, budget_unit, budget_period, active)
  VALUES (p_tenant, p_id, p_id, p_kind, terms, p_threshold, p_action_ceiling, p_ceiling, p_unit, p_period, p_active);
  INSERT INTO public.kernel_state_events(tenant, entity_kind, entity_id, event_type, actor, payload)
  SELECT m.tenant, 'mandate', m.id, 'mandate.saved', p_actor, to_jsonb(m) FROM public.kernel_mandates m WHERE m.tenant = p_tenant AND m.id = p_id;
  RETURN true;
 END IF;
 IF (known.scope, known.approval_threshold_minor, known.action_ceiling_minor, known.budget_ceiling_minor, known.budget_unit, known.budget_period, known.active)
    IS DISTINCT FROM (terms, p_threshold, p_action_ceiling, p_ceiling, p_unit, p_period, p_active) THEN
  UPDATE public.kernel_mandates m SET scope = terms, approval_threshold_minor = p_threshold, action_ceiling_minor = p_action_ceiling,
   budget_ceiling_minor = p_ceiling, budget_unit = p_unit, budget_period = p_period, active = p_active, revision = m.revision + 1
  WHERE m.tenant = p_tenant AND m.id = p_id;
  INSERT INTO public.kernel_state_events(tenant, entity_kind, entity_id, event_type, actor, payload)
  SELECT m.tenant, 'mandate', m.id, CASE WHEN known.active AND NOT m.active THEN 'mandate.revoked' ELSE 'mandate.saved' END, p_actor,
   jsonb_build_object('scope', m.scope, 'approval_threshold_minor', m.approval_threshold_minor, 'action_ceiling_minor', m.action_ceiling_minor,
    'budget_ceiling_minor', m.budget_ceiling_minor, 'budget_unit', m.budget_unit, 'budget_period', m.budget_period, 'active', m.active, 'revision', m.revision)
  FROM public.kernel_mandates m WHERE m.tenant = p_tenant AND m.id = p_id;
 END IF;
 RETURN false;
END $$;

CREATE FUNCTION public.kernel_mandate_bound(p_tenant text, p_mandate text) RETURNS bigint
    LANGUAGE sql STABLE
    AS $$
 SELECT CASE WHEN m.budget_period IS NULL THEN m.spent_minor ELSE (
  SELECT COALESCE(SUM(s.amount_minor), 0)::bigint FROM public.kernel_mandate_spend s
  WHERE s.tenant = m.tenant AND s.mandate_id = m.id AND s.unit = m.budget_unit AND s.returns_id IS NULL
    AND s.recorded_at >= date_trunc(m.budget_period, public.economic_now() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC'
    AND NOT EXISTS (SELECT 1 FROM public.kernel_mandate_spend r WHERE r.tenant = s.tenant AND r.returns_id = s.id)
 ) END
 FROM public.kernel_mandates m WHERE m.tenant = p_tenant AND m.id = p_mandate
$$;

CREATE FUNCTION public.kernel_names_of_agreement(p_id text, p_key text) RETURNS TABLE(name text, rank smallint)
    LANGUAGE sql IMMUTABLE
    AS $$
 SELECT DISTINCT ON (n.name) n.name, n.rank FROM (
  SELECT CASE WHEN starts_with(p_key, 'checkout:order:') THEN substr(p_key, 16)
              WHEN starts_with(p_key, 'subscription:') THEN substr(p_key, 14) ELSE p_key END AS name,
         (CASE WHEN starts_with(p_key, 'checkout:order:') THEN 0 WHEN starts_with(p_key, 'subscription:') THEN 2 ELSE 1 END)::smallint AS rank
  UNION ALL SELECT p_id, 3::smallint
  UNION ALL SELECT 'agr_' || substr(p_key, 16), 3::smallint WHERE starts_with(p_key, 'checkout:order:')
 ) n WHERE n.name <> '' ORDER BY n.name, n.rank
$$;

CREATE FUNCTION public.kernel_record_amended_terms() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 IF NOT EXISTS (SELECT 1 FROM public.tenants t WHERE t.id = NEW.tenant AND t.status = 'arriving') THEN
  INSERT INTO public.kernel_state_events(tenant, entity_kind, entity_id, agreement_id, event_type, payload)
  VALUES (NEW.tenant, 'agreement_terms', NEW.amendment_id, NEW.agreement_id, 'terms.amended', to_jsonb(NEW));
 END IF;
 RETURN NULL;
END $$;

CREATE FUNCTION public.kernel_referred(entry jsonb, party jsonb) RETURNS jsonb
    LANGUAGE sql IMMUTABLE
    AS $$
    SELECT entry
        || CASE WHEN entry->'principal_id' = party->'namedPrincipal'
            THEN jsonb_build_object('principal_id', party->'principal') ELSE '{}'::jsonb END
        || CASE WHEN entry->'holder_ref' = party->'named'
            THEN jsonb_build_object('holder_ref', party->'reference') ELSE '{}'::jsonb END
        || CASE WHEN jsonb_typeof(entry->'parties') = 'array'
            THEN jsonb_build_object('parties', (
                SELECT COALESCE(jsonb_agg(CASE WHEN one.value = party->'namedPrincipal' THEN party->'principal' ELSE one.value END ORDER BY one.position), '[]'::jsonb)
                FROM jsonb_array_elements(entry->'parties') WITH ORDINALITY AS one(value, position)))
            ELSE '{}'::jsonb END
$$;

CREATE FUNCTION public.kernel_reject_mutation() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    IF TG_OP = 'DELETE' AND public.veyndo_shop_leaving(OLD.tenant) THEN
        RETURN OLD;
    END IF;
    RAISE EXCEPTION 'kernel table % is append-only; use reversing entries', TG_TABLE_NAME
        USING ERRCODE = 'check_violation';
END;
$$;

CREATE FUNCTION public.knowledge_chunk_words() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 IF TG_OP='UPDATE' AND OLD.text=NEW.text THEN RETURN NULL; END IF;
 DELETE FROM knowledge_chunk_lexemes WHERE tenant=NEW.tenant AND document_id=NEW.document_id AND position=NEW.position;
 INSERT INTO knowledge_chunk_lexemes SELECT NEW.tenant,NEW.document_id,NEW.position,word
 FROM unnest(tsvector_to_array(to_tsvector('simple',NEW.text))) word;
 RETURN NULL;
END $$;

CREATE FUNCTION public.knowledge_product_words() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 IF TG_OP='UPDATE' AND OLD.name=NEW.name AND OLD.description=NEW.description THEN RETURN NULL; END IF;
 DELETE FROM knowledge_product_lexemes WHERE tenant=NEW.tenant AND product_id=NEW.id;
 INSERT INTO knowledge_product_lexemes SELECT NEW.tenant,NEW.id,word
 FROM unnest(tsvector_to_array(to_tsvector('simple',NEW.name||' '||NEW.description))) word;
 RETURN NULL;
END $$;

CREATE FUNCTION public.notify_outbox_cache() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 PERFORM pg_notify('veyndo_read_invalidation',json_build_object('tenant',NEW.tenant)::text);
 RETURN NEW;
END $$;

CREATE FUNCTION public.notify_work_ready() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 IF TG_OP='INSERT' OR coalesce(to_jsonb(NEW)->>'state',to_jsonb(NEW)->>'status')='queued' OR TG_TABLE_NAME='outbox' AND to_jsonb(NEW)->>'delivered_at' IS NULL THEN
  PERFORM pg_notify('veyndo_work_ready',TG_TABLE_NAME);
 END IF;
 RETURN NEW;
END $$;

CREATE FUNCTION public.order_document_accounting() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE shop text; target_app text; delta_rows bigint; delta_bytes bigint;
BEGIN
 shop := CASE WHEN TG_OP='DELETE' THEN OLD.tenant ELSE NEW.tenant END;
 target_app := CASE WHEN TG_OP='DELETE' THEN OLD.source_app ELSE NEW.source_app END;
 IF target_app IS NULL THEN RETURN CASE WHEN TG_OP='DELETE' THEN OLD ELSE NEW END; END IF;
 IF TG_OP='UPDATE' THEN RAISE EXCEPTION 'Imported order documents are immutable' USING ERRCODE='42501'; END IF;
 delta_rows := CASE WHEN TG_OP='INSERT' THEN 1 ELSE -1 END;
 delta_bytes := CASE WHEN TG_OP='INSERT' THEN octet_length(NEW.content)+octet_length(NEW.snapshot::text)+512 ELSE -(octet_length(OLD.content)+octet_length(OLD.snapshot::text)+512) END;
 UPDATE app_storage_usage SET rows=rows+delta_rows,bytes=bytes+delta_bytes,updated_at=now() WHERE tenant=shop AND app=target_app;
 IF NOT FOUND THEN RAISE EXCEPTION 'App storage quota is not initialized' USING ERRCODE='42501'; END IF;
 RETURN CASE WHEN TG_OP='DELETE' THEN OLD ELSE NEW END;
END $$;

CREATE FUNCTION public.order_product_sales_log() RETURNS trigger
    LANGUAGE plpgsql
    AS $_$
BEGIN
 INSERT INTO public.order_product_sales(tenant, product_id, units)
 SELECT n.tenant, coalesce(li->>'parentId', li->>'id'), sum((li->>'quantity')::bigint)
 FROM new_rows n
 CROSS JOIN LATERAL jsonb_array_elements(CASE WHEN jsonb_typeof(n.data->'lineItems') = 'array' THEN n.data->'lineItems' ELSE '[]'::jsonb END) li
 WHERE jsonb_typeof(li) = 'object' AND li->>'id' IS NOT NULL AND (li->>'quantity') ~ '^[0-9]{1,9}$'
 GROUP BY n.id, n.tenant, 2;
 RETURN NULL;
END $_$;

CREATE FUNCTION public.order_rental_risk(p_tenant text, p_state text, p_window text, p_resource text, p_quantity integer, p_start bigint, p_end bigint, p_now bigint) RETURNS TABLE(risk text, needed_at bigint)
    LANGUAGE sql STABLE ROWS 1
    AS $$
 SELECT CASE WHEN p_state = 'handed_over' AND p_end < p_now THEN 'overdue'
             WHEN p_state = 'handed_over' AND n.starts_at IS NOT NULL THEN 'needed'
             WHEN p_state = 'reserved' AND p_start < p_now THEN 'not_collected' END,
        n.starts_at
 FROM (SELECT (
  SELECT min(b.starts_at) FROM public.capacity_allocations b
  JOIN public.capacity_pools p ON p.tenant = b.tenant AND p.resource_key = b.resource_key
  WHERE p_state = 'handed_over' AND b.tenant = p_tenant AND b.resource_key = p_resource AND b.id IS DISTINCT FROM p_window
   AND b.state <> 'released' AND (b.order_id IS NOT NULL OR b.expires_at IS NULL OR b.expires_at > to_timestamp(p_now)) AND b.ends_at > greatest(p_end, p_now - 86400)
   AND b.starts_at >= greatest(p_end, p_now - 86400) AND b.starts_at < greatest(p_end, p_now) + 86400
   AND p_quantity + (SELECT coalesce(sum(t.quantity), 0) FROM public.capacity_allocations t
    WHERE t.tenant = p_tenant AND t.resource_key = p_resource AND t.id IS DISTINCT FROM p_window AND t.state <> 'released'
     AND (t.order_id IS NOT NULL OR t.expires_at IS NULL OR t.expires_at > to_timestamp(p_now)) AND t.starts_at <= b.starts_at AND t.ends_at > b.starts_at) > p.total_capacity
 ) AS starts_at) n
$$;

CREATE FUNCTION public.order_total_amount(data jsonb) RETURNS numeric
    LANGUAGE sql IMMUTABLE
    AS $$ SELECT coalesce((data->'cart'->'price'->>'totalPrice')::numeric,0) $$;

CREATE FUNCTION public.order_total_currency(data jsonb) RETURNS text
    LANGUAGE sql IMMUTABLE
    AS $$ SELECT coalesce(data->'cart'->'price'->>'currency','EUR') $$;

CREATE FUNCTION public.order_totals_capture() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 IF TG_OP = 'UPDATE' AND NEW.tenant = OLD.tenant AND NEW.created_at = OLD.created_at
    AND public.order_total_currency(NEW.data) = public.order_total_currency(OLD.data)
    AND public.order_total_amount(NEW.data) = public.order_total_amount(OLD.data) THEN
  RETURN NEW;
 END IF;
 IF TG_OP IN ('UPDATE', 'DELETE') THEN
  INSERT INTO public.order_total_deltas(tenant, order_id, order_created_at, day, currency, orders, revenue)
  VALUES (OLD.tenant, OLD.id, OLD.created_at, (OLD.created_at AT TIME ZONE 'UTC')::date,
          public.order_total_currency(OLD.data), -1, -public.order_total_amount(OLD.data));
 END IF;
 IF TG_OP IN ('UPDATE', 'INSERT') THEN
  INSERT INTO public.order_total_deltas(tenant, order_id, order_created_at, day, currency, orders, revenue)
  VALUES (NEW.tenant, NEW.id, NEW.created_at, (NEW.created_at AT TIME ZONE 'UTC')::date,
          public.order_total_currency(NEW.data), 1, public.order_total_amount(NEW.data));
 END IF;
 RETURN NULL;
END $$;

CREATE FUNCTION public.order_totals_fold(p_tenant text, p_limit integer) RETURNS integer
    LANGUAGE plpgsql
    AS $$
DECLARE st public.order_projection_state; folded integer;
BEGIN
 SELECT * INTO st FROM public.order_projection_state WHERE tenant = p_tenant FOR UPDATE;
 WITH picked AS (
  DELETE FROM public.order_total_deltas d WHERE d.id IN (
   SELECT x.id FROM public.order_total_deltas x WHERE x.tenant = p_tenant
    AND (st.status IS DISTINCT FROM 'rebuilding'
         OR (st.cursor_created_at IS NOT NULL AND (x.order_created_at, x.order_id) <= (st.cursor_created_at, st.cursor_id)))
   ORDER BY x.id LIMIT p_limit)
  RETURNING d.day, d.currency, d.orders, d.revenue
 ), totals AS (
  INSERT INTO public.order_totals AS t(tenant, currency, orders, revenue)
  SELECT p_tenant, currency, sum(orders), sum(revenue) FROM picked GROUP BY currency
  ON CONFLICT (tenant, currency) DO UPDATE SET orders = t.orders + EXCLUDED.orders, revenue = t.revenue + EXCLUDED.revenue
 ), daily AS (
  INSERT INTO public.order_daily_totals AS t(tenant, day, currency, orders, revenue)
  SELECT p_tenant, day, currency, sum(orders), sum(revenue) FROM picked GROUP BY day, currency
  ON CONFLICT (tenant, day, currency) DO UPDATE SET orders = t.orders + EXCLUDED.orders, revenue = t.revenue + EXCLUDED.revenue
 )
 SELECT count(*) INTO folded FROM picked;
 RETURN folded;
END $$;

CREATE FUNCTION public.order_totals_rebuild_batch(p_tenant text, p_limit integer) RETURNS text
    LANGUAGE plpgsql
    AS $$
DECLARE st public.order_projection_state; result text;
BEGIN
 SELECT * INTO st FROM public.order_projection_state WHERE tenant = p_tenant AND status = 'rebuilding' FOR UPDATE;
 IF NOT FOUND THEN RETURN 'ready'; END IF;
 -- One statement, one snapshot: the scanned orders and the dropped deltas agree.
 WITH batch AS (
  SELECT o.id, o.created_at, public.order_total_currency(o.data) AS currency, public.order_total_amount(o.data) AS amount
  FROM public.orders o WHERE o.tenant = p_tenant
   AND (st.cursor_created_at IS NULL OR (o.created_at, o.id) > (st.cursor_created_at, st.cursor_id))
  ORDER BY o.created_at, o.id LIMIT p_limit
 ), last AS (
  SELECT created_at, id FROM batch ORDER BY created_at DESC, id DESC LIMIT 1
 ), complete AS (
  SELECT (SELECT count(*) FROM batch) < p_limit AS done
 ), dropped AS (
  DELETE FROM public.order_total_deltas d USING complete
  WHERE d.tenant = p_tenant
   AND (st.cursor_created_at IS NULL OR (d.order_created_at, d.order_id) > (st.cursor_created_at, st.cursor_id))
   AND (complete.done OR (d.order_created_at, d.order_id) <= (SELECT created_at, id FROM last))
 ), totals AS (
  INSERT INTO public.order_totals AS t(tenant, currency, orders, revenue)
  SELECT p_tenant, currency, count(*), sum(amount) FROM batch GROUP BY currency
  ON CONFLICT (tenant, currency) DO UPDATE SET orders = t.orders + EXCLUDED.orders, revenue = t.revenue + EXCLUDED.revenue
 ), daily AS (
  INSERT INTO public.order_daily_totals AS t(tenant, day, currency, orders, revenue)
  SELECT p_tenant, (created_at AT TIME ZONE 'UTC')::date, currency, count(*), sum(amount) FROM batch GROUP BY 2, 3
  ON CONFLICT (tenant, day, currency) DO UPDATE SET orders = t.orders + EXCLUDED.orders, revenue = t.revenue + EXCLUDED.revenue
 )
 UPDATE public.order_projection_state s SET
  status = CASE WHEN complete.done THEN 'ready' ELSE 'rebuilding' END,
  cursor_created_at = coalesce((SELECT created_at FROM last), s.cursor_created_at),
  cursor_id = coalesce((SELECT id FROM last), s.cursor_id),
  updated_at = now()
 FROM complete WHERE s.tenant = p_tenant
 RETURNING s.status INTO result;
 RETURN result;
END $$;

CREATE FUNCTION public.order_totals_rebuild_start(p_tenant text) RETURNS void
    LANGUAGE plpgsql
    AS $$
BEGIN
 INSERT INTO public.order_projection_state(tenant, status) VALUES (p_tenant, 'rebuilding')
 ON CONFLICT (tenant) DO UPDATE SET status = 'rebuilding', cursor_created_at = NULL, cursor_id = NULL,
  started_at = now(), updated_at = now();
 PERFORM 1 FROM public.order_projection_state WHERE tenant = p_tenant FOR UPDATE;
 DELETE FROM public.order_totals WHERE tenant = p_tenant;
 DELETE FROM public.order_daily_totals WHERE tenant = p_tenant;
END $$;

CREATE FUNCTION public.prepare_outbox_delivery() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'public'
    AS $$
BEGIN
 NEW.dispatch_not_before=NEW.available_at;
 NEW.dispatch_requires_retry=NEW.dead_letter_at IS NOT NULL;
 RETURN NEW;
END $$;

CREATE FUNCTION public.pricing_keep_usage_period() RETURNS trigger
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
BEGIN
 IF TG_TABLE_NAME = 'usage_period_ratings' THEN
  INSERT INTO public.usage_periods(tenant, period_key, subscription_id, rated)
  VALUES (NEW.tenant, NEW.period_key, NEW.subscription_id, true)
  ON CONFLICT (tenant, period_key, subscription_id) DO UPDATE SET rated = true;
 ELSE
  INSERT INTO public.usage_periods(tenant, period_key, subscription_id)
  VALUES (NEW.tenant, NEW.period_key, NEW.subscription_id) ON CONFLICT DO NOTHING;
 END IF;
 RETURN NULL;
END $$;

CREATE FUNCTION public.product_content_clock() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 IF NEW.revision IS DISTINCT FROM OLD.revision THEN
  IF NEW.stock IS NOT DISTINCT FROM OLD.stock OR
     (to_jsonb(NEW)-ARRAY['stock','revision','content_revision']) IS DISTINCT FROM
     (to_jsonb(OLD)-ARRAY['stock','revision','content_revision']) THEN
   NEW.content_revision:=OLD.content_revision+1;
  ELSE
   NEW.content_revision:=OLD.content_revision;
  END IF;
 END IF;
 RETURN NEW;
END;
$$;

CREATE FUNCTION public.product_feed_mark_products() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE marked bigint;
BEGIN
 IF TG_OP = 'INSERT' THEN
  INSERT INTO public.product_feed_dirty(tenant, product_id)
  SELECT DISTINCT n.tenant, coalesce(n.parent_id, n.id) FROM new_rows n
  WHERE EXISTS (SELECT 1 FROM public.product_feeds f WHERE f.tenant = n.tenant)
  ON CONFLICT DO NOTHING;
 ELSIF TG_OP = 'DELETE' THEN
  INSERT INTO public.product_feed_dirty(tenant, product_id)
  SELECT DISTINCT o.tenant, coalesce(o.parent_id, o.id) FROM old_rows o
  WHERE EXISTS (SELECT 1 FROM public.product_feeds f WHERE f.tenant = o.tenant)
  ON CONFLICT DO NOTHING;
 ELSE
  INSERT INTO public.product_feed_dirty(tenant, product_id)
  SELECT DISTINCT c.tenant, c.root FROM (
   SELECT n.tenant, coalesce(n.parent_id, n.id) AS root FROM new_rows n
   WHERE NOT EXISTS (SELECT 1 FROM old_rows o WHERE o.tenant = n.tenant AND o.id = n.id
    AND (o.parent_id, o.name, o.category, o.description, o.price_decimal, o.list_price_decimal, o.tax_rate_decimal,
         o.active, o.options, o.properties, o.media, o.extra, o.stock > 0, o.delivery_days, o.product_number)
    IS NOT DISTINCT FROM
        (n.parent_id, n.name, n.category, n.description, n.price_decimal, n.list_price_decimal, n.tax_rate_decimal,
         n.active, n.options, n.properties, n.media, n.extra, n.stock > 0, n.delivery_days, n.product_number))
   UNION ALL
   SELECT o.tenant, coalesce(o.parent_id, o.id) FROM old_rows o
   WHERE NOT EXISTS (SELECT 1 FROM new_rows n WHERE n.tenant = o.tenant AND n.id = o.id
    AND n.parent_id IS NOT DISTINCT FROM o.parent_id)
  ) c
  WHERE EXISTS (SELECT 1 FROM public.product_feeds f WHERE f.tenant = c.tenant)
  ON CONFLICT DO NOTHING;
 END IF;
 GET DIAGNOSTICS marked = ROW_COUNT;
 IF marked > 0 THEN PERFORM pg_notify('veyndo_work_ready', ''); END IF;
 RETURN NULL;
END $$;

CREATE FUNCTION public.product_feed_mark_related() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE marked bigint := 0; step bigint;
BEGIN
 IF TG_OP IN ('INSERT', 'UPDATE') THEN
  INSERT INTO public.product_feed_dirty(tenant, product_id)
  SELECT DISTINCT n.tenant, coalesce(p.parent_id, n.product_id) FROM new_rows n
  LEFT JOIN public.products p ON p.tenant = n.tenant AND p.id = n.product_id
  WHERE EXISTS (SELECT 1 FROM public.product_feeds f WHERE f.tenant = n.tenant)
  ON CONFLICT DO NOTHING;
  GET DIAGNOSTICS step = ROW_COUNT; marked := marked + step;
 END IF;
 IF TG_OP IN ('DELETE', 'UPDATE') THEN
  INSERT INTO public.product_feed_dirty(tenant, product_id)
  SELECT DISTINCT o.tenant, coalesce(p.parent_id, o.product_id) FROM old_rows o
  LEFT JOIN public.products p ON p.tenant = o.tenant AND p.id = o.product_id
  WHERE EXISTS (SELECT 1 FROM public.product_feeds f WHERE f.tenant = o.tenant)
  ON CONFLICT DO NOTHING;
  GET DIAGNOSTICS step = ROW_COUNT; marked := marked + step;
 END IF;
 IF marked > 0 THEN PERFORM pg_notify('veyndo_work_ready', ''); END IF;
 RETURN NULL;
END $$;

CREATE FUNCTION public.product_review_family(p_tenant text, p_product text) RETURNS text
    LANGUAGE sql STABLE
    AS $$ SELECT coalesce((SELECT p.parent_id FROM public.products p WHERE p.tenant = p_tenant AND p.id = p_product), p_product) $$;

CREATE FUNCTION public.product_review_stats_capture() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 IF TG_OP = 'UPDATE' AND NEW.tenant = OLD.tenant AND NEW.product_id = OLD.product_id
    AND NEW.approved = OLD.approved AND NEW.rating = OLD.rating THEN
  RETURN NULL;
 END IF;
 IF TG_OP IN ('UPDATE', 'DELETE') AND OLD.approved THEN
  INSERT INTO public.product_review_stats AS s(tenant, family_id, reviews, rating_sum)
  VALUES (OLD.tenant, public.product_review_family(OLD.tenant, OLD.product_id), -1, -OLD.rating)
  ON CONFLICT (tenant, family_id) DO UPDATE SET reviews = s.reviews - 1, rating_sum = s.rating_sum - OLD.rating;
 END IF;
 IF TG_OP IN ('UPDATE', 'INSERT') AND NEW.approved THEN
  INSERT INTO public.product_review_stats AS s(tenant, family_id, reviews, rating_sum)
  VALUES (NEW.tenant, public.product_review_family(NEW.tenant, NEW.product_id), 1, NEW.rating)
  ON CONFLICT (tenant, family_id) DO UPDATE SET reviews = s.reviews + 1, rating_sum = s.rating_sum + NEW.rating;
 END IF;
 RETURN NULL;
END $$;

CREATE FUNCTION public.product_review_stats_rebuild(p_tenant text, p_after text, p_limit integer) RETURNS text
    LANGUAGE plpgsql
    AS $$
DECLARE families text[];
BEGIN
 families := ARRAY(SELECT p.id FROM public.products p WHERE p.tenant = p_tenant AND p.parent_id IS NULL
  AND p.id > coalesce(p_after, '') ORDER BY p.id LIMIT p_limit);
 IF cardinality(families) = 0 THEN RETURN NULL; END IF;
 PERFORM public.product_review_stats_recount(p_tenant, families);
 RETURN CASE WHEN cardinality(families) < p_limit THEN NULL ELSE families[cardinality(families)] END;
END $$;

CREATE FUNCTION public.product_review_stats_recount(p_tenant text, p_families text[]) RETURNS void
    LANGUAGE plpgsql
    AS $$
BEGIN
 INSERT INTO public.product_review_stats(tenant, family_id) SELECT p_tenant, f FROM unnest(p_families) f
 ON CONFLICT DO NOTHING;
 PERFORM 1 FROM public.product_review_stats WHERE tenant = p_tenant AND family_id = ANY(p_families)
 ORDER BY family_id FOR UPDATE;
 -- A new statement: its snapshot includes every review committed before the locks were granted.
 UPDATE public.product_review_stats s SET reviews = coalesce(c.reviews, 0), rating_sum = coalesce(c.rating_sum, 0)
 FROM unnest(p_families) f LEFT JOIN LATERAL (
  SELECT count(*) AS reviews, sum(r.rating) AS rating_sum FROM public.product_reviews r
  WHERE r.tenant = p_tenant AND r.approved AND r.product_id = ANY(ARRAY(
   SELECT p.id FROM public.products p WHERE p.tenant = p_tenant AND (p.id = f OR p.parent_id = f)
   UNION SELECT f))
 ) c ON true
 WHERE s.tenant = p_tenant AND s.family_id = f;
END $$;

CREATE FUNCTION public.product_review_stats_regroup() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 IF EXISTS (SELECT 1 FROM public.product_reviews r WHERE r.tenant = NEW.tenant AND r.product_id = NEW.id) THEN
  PERFORM public.product_review_stats_recount(NEW.tenant,
   ARRAY(SELECT DISTINCT f FROM unnest(ARRAY[coalesce(OLD.parent_id, OLD.id), coalesce(NEW.parent_id, NEW.id)]) f));
 END IF;
 RETURN NULL;
END $$;

CREATE FUNCTION public.products_exact_prices() RETURNS trigger
    LANGUAGE plpgsql
    SET extra_float_digits TO '1'
    AS $$
BEGIN
 IF TG_OP = 'INSERT' THEN
  IF NEW.price_decimal IS NOT NULL THEN NEW.price := NEW.price_decimal::double precision;
  ELSE NEW.price_decimal := NEW.price::text::numeric; END IF;
  IF NEW.tax_rate_decimal IS NOT NULL THEN NEW.tax_rate := NEW.tax_rate_decimal::double precision;
  ELSE NEW.tax_rate_decimal := NEW.tax_rate::text::numeric; END IF;
  IF NEW.list_price_decimal IS NOT NULL THEN NEW.list_price := NEW.list_price_decimal::double precision;
  ELSE NEW.list_price_decimal := NEW.list_price::text::numeric; END IF;
  IF NEW.regulation_price_decimal IS NOT NULL THEN NEW.regulation_price := NEW.regulation_price_decimal::double precision;
  ELSE NEW.regulation_price_decimal := NEW.regulation_price::text::numeric; END IF;
  RETURN NEW;
 END IF;
 -- An update follows whichever representation the statement changed; the exact one wins.
 -- A required exact column left empty (a row the backfill has not reached) follows the binary64 one.
 IF NEW.price_decimal IS DISTINCT FROM OLD.price_decimal AND NEW.price_decimal IS NOT NULL THEN
  NEW.price := NEW.price_decimal::double precision;
 ELSIF NEW.price IS DISTINCT FROM OLD.price OR NEW.price_decimal IS NULL THEN
  NEW.price_decimal := NEW.price::text::numeric;
 END IF;
 IF NEW.tax_rate_decimal IS DISTINCT FROM OLD.tax_rate_decimal AND NEW.tax_rate_decimal IS NOT NULL THEN
  NEW.tax_rate := NEW.tax_rate_decimal::double precision;
 ELSIF NEW.tax_rate IS DISTINCT FROM OLD.tax_rate OR NEW.tax_rate_decimal IS NULL THEN
  NEW.tax_rate_decimal := NEW.tax_rate::text::numeric;
 END IF;
 IF NEW.list_price_decimal IS DISTINCT FROM OLD.list_price_decimal THEN
  NEW.list_price := NEW.list_price_decimal::double precision;
 ELSIF NEW.list_price IS DISTINCT FROM OLD.list_price OR (NEW.list_price_decimal IS NULL AND NEW.list_price IS NOT NULL) THEN
  NEW.list_price_decimal := NEW.list_price::text::numeric;
 END IF;
 IF NEW.regulation_price_decimal IS DISTINCT FROM OLD.regulation_price_decimal THEN
  NEW.regulation_price := NEW.regulation_price_decimal::double precision;
 ELSIF NEW.regulation_price IS DISTINCT FROM OLD.regulation_price OR (NEW.regulation_price_decimal IS NULL AND NEW.regulation_price IS NOT NULL) THEN
  NEW.regulation_price_decimal := NEW.regulation_price::text::numeric;
 END IF;
 RETURN NEW;
END $$;

CREATE FUNCTION public.publish_kernel_event() RETURNS trigger
    LANGUAGE plpgsql
    AS $_$
DECLARE
    agreed record;
    about jsonb;
BEGIN
    IF current_setting('veyndo.kernel_events', true) = 'off' THEN
        RETURN NULL;
    END IF;
    SELECT a.idempotency_key, a.model_lock_id INTO agreed
    FROM public.kernel_agreements a WHERE a.tenant = NEW.tenant AND a.id = NEW.agreement_id;
    IF NOT FOUND THEN
        RETURN NULL;
    END IF;
    -- An agreement the merchant bound directly belongs to no order.
    about := jsonb_build_object('agreementId', NEW.agreement_id,
        'orderId', substring(agreed.idempotency_key FROM '^checkout:order:(.+)$'));
    IF NEW.event_type = 'agreement.committed' THEN
        INSERT INTO outbox(tenant,kind,data) VALUES (NEW.tenant,'agreement.committed', about || jsonb_build_object(
            'modelId', split_part(agreed.model_lock_id, '@', 1),
            'modelVersion', split_part(split_part(agreed.model_lock_id, '@', 2), '+', 1)));
        RETURN NULL;
    END IF;
    IF NEW.event_type = 'meter.closed' THEN
        INSERT INTO outbox(tenant,kind,data) VALUES (NEW.tenant,'usage.period_closed', about || jsonb_build_object(
            'periodKey', NEW.payload->'period_key', 'units', NEW.payload->'quantity',
            'totalMinor', NEW.payload->'total_minor', 'currency', NEW.payload->'bill'->'currency',
            'closedBy', CASE WHEN NEW.actor = 'shop:worker' THEN 'shop' ELSE 'member' END));
        RETURN NULL;
    END IF;
    SELECT about || jsonb_build_object('obligationId', o.id, 'nodeKey', o.node_key, 'step', o.type_uri,
               'debtor', o.debtor_party, 'creditor', o.creditor_party,
               'dueAt', EXTRACT(EPOCH FROM o.due_at)::bigint) INTO about
    FROM public.kernel_obligations o WHERE o.tenant = NEW.tenant AND o.id = NEW.entity_id;
    IF NEW.event_type = 'obligation.satisfied' THEN
        INSERT INTO outbox(tenant,kind,data) VALUES (NEW.tenant,'obligation.satisfied', about);
    ELSE
        INSERT INTO outbox(tenant,kind,data) VALUES (NEW.tenant,'obligation.overdue', about);
    END IF;
    RETURN NULL;
END;
$_$;

CREATE FUNCTION public.queue_vector_index() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE row_data jsonb;
BEGIN
 row_data := CASE WHEN TG_OP='DELETE' THEN to_jsonb(OLD) ELSE to_jsonb(NEW) END;
 INSERT INTO vector_index_queue(tenant,kind,object_id) VALUES(row_data->>'tenant',TG_ARGV[0],CASE WHEN TG_ARGV[0]='product' THEN row_data->>'product_id' ELSE (row_data->>'document_id')||':'||(row_data->>'position') END)
 ON CONFLICT(tenant,kind,object_id) DO UPDATE SET updated_at=now(),revision=vector_index_queue.revision+1,lease=NULL,lease_until=NULL,attempts=0,error_code=NULL,available_at=now();
 RETURN NEW;
END $$;

CREATE FUNCTION public.register_outbox_subscribers() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'public'
    AS $$
BEGIN
 INSERT INTO public.outbox_checkpoints(tenant,subscriber)
  SELECT NEW.id,s FROM unnest(ARRAY['cognition','apps','flows','audit']) s;
 RETURN NEW;
END $$;

CREATE FUNCTION public.register_outbox_tenant() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'public'
    AS $$
BEGIN
 INSERT INTO public.outbox_tenant_dispatch(tenant) VALUES(NEW.tenant) ON CONFLICT DO NOTHING;
 RETURN NEW;
END $$;

CREATE FUNCTION public.sandbox_time(shop text) RETURNS timestamp with time zone
    LANGUAGE plpgsql STABLE SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
BEGIN
 RETURN COALESCE((SELECT c.stands_at FROM public.sandbox_clocks c WHERE c.tenant = shop), now());
END;
$$;

CREATE FUNCTION public.seed_shop_automation(shop text) RETURNS void
    LANGUAGE plpgsql
    AS $$
DECLARE
 settings jsonb; owner_id text; languages jsonb; main_language text;
 names jsonb; condition jsonb; flow jsonb;
BEGIN
 SELECT data INTO settings FROM commerce_settings WHERE tenant=shop;
 IF settings IS NULL THEN RETURN; END IF;
 languages := coalesce(settings->'locales','["en-GB","de-DE","fr-FR","es-ES"]'::jsonb); main_language := coalesce(settings->>'mainLocale','en-GB');
 SELECT user_id INTO owner_id FROM memberships WHERE tenant=shop AND role='owner' AND active ORDER BY user_id LIMIT 1;
 owner_id := coalesce(owner_id,'bootstrap');
 names := '{"en-GB":"Main storefront","de-DE":"Haupt-Verkaufskanal","es-ES":"Tienda principal","fr-FR":"Boutique principale"}';
 IF NOT names ? main_language THEN names := names || jsonb_build_object(main_language,'Main storefront'); END IF;
 INSERT INTO sales_channels(tenant,id,data) VALUES(shop,'default',jsonb_build_object('name',names,'kind','storefront','active',true,'locales',languages,'productIds','[]'::jsonb,'navigationCategoryId',NULL)) ON CONFLICT DO NOTHING;
 FOR names,condition IN SELECT * FROM (VALUES
 ('{"en-GB":"All orders","de-DE":"Alle Bestellungen","es-ES":"Todos los pedidos","fr-FR":"Toutes les commandes"}'::jsonb,'{"type":"alwaysValid"}'::jsonb),
 ('{"en-GB":"Business customers","de-DE":"Geschäftskunden","es-ES":"Clientes empresariales","fr-FR":"Clients professionnels"}'::jsonb,'{"type":"customerGroup","operator":"=","values":["business"]}'::jsonb),
 ('{"en-GB":"Cart from 100","de-DE":"Warenkorb ab 100","es-ES":"Carrito desde 100","fr-FR":"Panier à partir de 100"}'::jsonb,'{"type":"cartCartAmount","operator":">=","amount":100}'::jsonb)
 ) AS templates(n,c) LOOP
  IF NOT names ? main_language THEN names := names || jsonb_build_object(main_language,names->>'en-GB'); END IF;
  INSERT INTO commerce_rules(tenant,id,name,condition) VALUES(shop,
   CASE condition->>'type' WHEN 'alwaysValid' THEN 'default_all_orders' WHEN 'customerGroup' THEN 'default_business_customers' ELSE 'default_cart_100' END,names,condition) ON CONFLICT DO NOTHING;
 END LOOP;
 FOR flow IN SELECT value FROM jsonb_array_elements('[
 {"id":"default_order_received","event":"order.placed","name":{"en-GB":"Order received","de-DE":"Bestellung eingegangen","es-ES":"Pedido recibido","fr-FR":"Commande reçue"},"instruction":{"en-GB":"Order received. Check fulfillment and payment before dispatch.","de-DE":"Bestellung eingegangen. Lieferung und Zahlung vor dem Versand prüfen.","es-ES":"Pedido recibido. Revisa la entrega y el pago antes del envío.","fr-FR":"Commande reçue. Vérifiez la livraison et le paiement avant expédition."}},
 {"id":"default_payment_received","event":"payment.captured","name":{"en-GB":"Payment received","de-DE":"Zahlung eingegangen","es-ES":"Pago recibido","fr-FR":"Paiement reçu"},"instruction":{"en-GB":"Payment capture confirmed by the payment event.","de-DE":"Zahlungseingang durch das Zahlungsereignis bestätigt.","es-ES":"Cobro confirmado por el evento de pago.","fr-FR":"Encaissement confirmé par l’événement de paiement."}}
 ]'::jsonb) LOOP
  IF NOT (flow->'name') ? main_language THEN
   flow := jsonb_set(flow,'{name}',flow->'name' || jsonb_build_object(main_language,flow->'name'->>'en-GB'));
   flow := jsonb_set(flow,'{instruction}',flow->'instruction' || jsonb_build_object(main_language,flow->'instruction'->>'en-GB'));
  END IF;
  INSERT INTO commerce_flows(tenant,id,data) VALUES(shop,flow->>'id',(flow-'id') || jsonb_build_object('active',true,'condition',jsonb_build_object('type','ruleReference','ruleId','default_all_orders'),'action','note','locale',main_language,'actor',owner_id)) ON CONFLICT DO NOTHING;
 END LOOP;
END $$;

CREATE FUNCTION public.seed_workspace_roles(t text) RETURNS void
    LANGUAGE sql
    AS $$
 INSERT INTO workspace_roles(tenant,id,data,builtin) VALUES
(t,'owner',jsonb_build_object('name',jsonb_build_object('en-GB','Owner','de-DE','Inhaber','es-ES','Propietario','fr-FR','Propriétaire'),'permissions','["overview.read", "assistant.use", "automation.read", "automation.manage", "channels.read", "channels.manage", "developer.read", "developer.manage", "environments.read", "environments.manage", "knowledge.write", "ai.manage", "apps.read", "pos.use", "b2b.read", "b2b.manage", "catalog.read", "catalog.write", "orders.read", "orders.write", "customers.read", "customers.pii", "customers.write", "documents.read", "documents.create", "payments.read", "payments.manage", "team.manage", "settings.read", "settings.write", "apps.manage", "knowledge.read"]'::jsonb,'active',true),true),
(t,'admin',jsonb_build_object('name',jsonb_build_object('en-GB','Admin','de-DE','Administrator','es-ES','Administrador','fr-FR','Administrateur'),'permissions','["overview.read", "assistant.use", "automation.read", "automation.manage", "channels.read", "channels.manage", "developer.read", "developer.manage", "environments.read", "environments.manage", "knowledge.write", "ai.manage", "apps.read", "pos.use", "b2b.read", "b2b.manage", "catalog.read", "catalog.write", "orders.read", "orders.write", "customers.read", "customers.pii", "customers.write", "documents.read", "documents.create", "payments.read", "payments.manage", "team.manage", "settings.read", "settings.write", "apps.manage", "knowledge.read"]'::jsonb,'active',true),true),
(t,'editor',jsonb_build_object('name',jsonb_build_object('en-GB','Editor','de-DE','Redakteur','es-ES','Editor','fr-FR','Éditeur'),'permissions','["catalog.read", "orders.read", "payments.read", "settings.read", "knowledge.read", "overview.read", "assistant.use", "automation.read", "channels.read", "environments.read", "apps.read", "catalog.write", "knowledge.write"]'::jsonb,'active',true),true),
(t,'viewer',jsonb_build_object('name',jsonb_build_object('en-GB','Viewer','de-DE','Leser','es-ES','Lector','fr-FR','Lecteur'),'permissions','["catalog.read", "orders.read", "payments.read", "settings.read", "knowledge.read", "overview.read", "assistant.use", "automation.read", "channels.read", "environments.read", "apps.read"]'::jsonb,'active',true),true) ON CONFLICT DO NOTHING;
$$;

CREATE FUNCTION public.settlement_paid_parties(shares jsonb) RETURNS jsonb
    LANGUAGE sql IMMUTABLE PARALLEL SAFE
    AS $_$ SELECT jsonb_path_query_array(shares, '$[*] ? (@.shareMinor > 0 && !(@.role == "platform")).partyId') $_$;

CREATE FUNCTION public.settlement_split_state(gross_minor bigint, refunded_minor bigint, shares jsonb, released_parties jsonb, owed_back jsonb) RETURNS text
    LANGUAGE sql IMMUTABLE PARALLEL SAFE
    AS $_$ SELECT CASE
        WHEN refunded_minor < gross_minor AND (NOT released_parties @> public.settlement_paid_parties(shares)
            OR jsonb_path_exists(owed_back, '$.* ? (@ < 0)')) THEN 'open'
        WHEN jsonb_path_exists(owed_back, '$.* ? (@ > 0)') THEN 'to_recover'
        WHEN refunded_minor >= gross_minor AND jsonb_path_exists(released_parties, '$[*] ? (@ == $paid[*] && !(@ == $known[*]))',
            jsonb_build_object('paid', public.settlement_paid_parties(shares),
                'known', jsonb_path_query_array(owed_back, '$.keyvalue().key'))) THEN 'to_recover'
        WHEN refunded_minor >= gross_minor AND jsonb_path_exists(released_parties, '$[*] ? (@ == $paid[*])',
            jsonb_build_object('paid', public.settlement_paid_parties(shares))) THEN 'refunded'
        WHEN NOT released_parties @> public.settlement_paid_parties(shares) THEN 'refunded'
        ELSE 'released' END $_$;

CREATE FUNCTION public.stamp_language_registry() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    UPDATE read_context_versions SET version=gen_random_uuid() WHERE namespace='languages';
    RETURN NULL;
END;
$$;

CREATE FUNCTION public.stamp_new_languages() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
BEGIN
 IF EXISTS(SELECT 1 FROM changed_languages) THEN
  UPDATE public.read_context_versions SET version=gen_random_uuid() WHERE namespace='languages';
 END IF;
 RETURN NULL;
END;
$$;

CREATE FUNCTION public.stamp_read_context() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    NEW.cache_version := gen_random_uuid();
    RETURN NEW;
END;
$$;

CREATE FUNCTION public.storefront_listing_mark_products() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE marked bigint;
BEGIN
 IF TG_OP = 'INSERT' THEN
  INSERT INTO public.storefront_listing_dirty(tenant, product_id)
  SELECT DISTINCT n.tenant, coalesce(n.parent_id, n.id) FROM new_rows n
  ON CONFLICT DO NOTHING;
 ELSIF TG_OP = 'DELETE' THEN
  INSERT INTO public.storefront_listing_dirty(tenant, product_id)
  SELECT DISTINCT o.tenant, coalesce(o.parent_id, o.id) FROM old_rows o
  ON CONFLICT DO NOTHING;
 ELSE
  INSERT INTO public.storefront_listing_dirty(tenant, product_id)
  SELECT DISTINCT c.tenant, c.root FROM (
   SELECT n.tenant, coalesce(n.parent_id, n.id) AS root FROM new_rows n
   WHERE NOT EXISTS (SELECT 1 FROM old_rows o WHERE o.tenant = n.tenant AND o.id = n.id
    AND (o.parent_id, o.name, o.category, o.description, o.price_decimal, o.list_price_decimal, o.active,
         o.options, o.properties, o.extra, o.stock > 0, o.created_at, o.product_number)
    IS NOT DISTINCT FROM
        (n.parent_id, n.name, n.category, n.description, n.price_decimal, n.list_price_decimal, n.active,
         n.options, n.properties, n.extra, n.stock > 0, n.created_at, n.product_number))
   UNION ALL
   SELECT o.tenant, coalesce(o.parent_id, o.id) FROM old_rows o
   WHERE NOT EXISTS (SELECT 1 FROM new_rows n WHERE n.tenant = o.tenant AND n.id = o.id
    AND n.parent_id IS NOT DISTINCT FROM o.parent_id)
  ) c
  ON CONFLICT DO NOTHING;
 END IF;
 GET DIAGNOSTICS marked = ROW_COUNT;
 -- Wakes idle workers on commit (one notification per transaction); polling repairs a lost one.
 IF marked > 0 THEN PERFORM pg_notify('veyndo_work_ready', ''); END IF;
 RETURN NULL;
END $$;

CREATE FUNCTION public.storefront_listing_mark_related() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 PERFORM pg_notify('veyndo_work_ready', '');
 IF TG_OP IN ('INSERT', 'UPDATE') THEN
  INSERT INTO public.storefront_listing_dirty(tenant, product_id)
  SELECT DISTINCT n.tenant, coalesce(p.parent_id, n.product_id) FROM new_rows n
  LEFT JOIN public.products p ON p.tenant = n.tenant AND p.id = n.product_id
  ON CONFLICT DO NOTHING;
 END IF;
 IF TG_OP IN ('DELETE', 'UPDATE') THEN
  INSERT INTO public.storefront_listing_dirty(tenant, product_id)
  SELECT DISTINCT o.tenant, coalesce(p.parent_id, o.product_id) FROM old_rows o
  LEFT JOIN public.products p ON p.tenant = o.tenant AND p.id = o.product_id
  ON CONFLICT DO NOTHING;
 END IF;
 RETURN NULL;
END $$;

CREATE FUNCTION public.storefront_listing_rebuild(p_tenant text) RETURNS void
    LANGUAGE sql
    AS $$
UPDATE public.storefront_listing_state SET status = 'building', cursor = '', started_at = clock_timestamp(), ready_at = NULL
WHERE tenant = p_tenant;
$$;

CREATE FUNCTION public.veyndo_activate_scope() RETURNS void
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
DECLARE c veyndo_authority.configuration;
BEGIN
 SELECT * INTO STRICT c FROM veyndo_authority.configuration FOR UPDATE;
 IF session_user IS DISTINCT FROM c.migration_role OR c.tenant_login IS NULL THEN
  RAISE EXCEPTION 'Activation requires configured roles and the migration connection' USING ERRCODE='42501';
 END IF;
 UPDATE veyndo_authority.configuration SET enforced=true;
END;
$$;

CREATE FUNCTION public.veyndo_admit_write(p_shop text, p_admitted text) RETURNS void
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
DECLARE state text;
BEGIN
 PERFORM pg_current_xact_id();
 SELECT t.status INTO state FROM public.tenants t WHERE t.id=p_shop;
 IF state IN ('moving','moved','arriving') THEN
  RAISE EXCEPTION 'Shop % is % and takes no writes',p_shop,state USING ERRCODE='VM001';
 END IF;
 PERFORM set_config('veyndo.open_shops',right(coalesce(p_admitted,''),2000)||' '||p_shop||' ',true);
END $$;

CREATE FUNCTION public.veyndo_append_only(relation name) RETURNS boolean
    LANGUAGE sql IMMUTABLE
    AS $$ SELECT relation = 'kernel_mandate_spend' $$;

CREATE FUNCTION public.veyndo_authenticated_scope() RETURNS jsonb
    LANGUAGE plpgsql STABLE SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $_$
DECLARE c veyndo_authority.configuration; parts text[]; key_bytes bytea;
 expected bytea; supplied bytea; deadline bigint; epoch_now bigint; body text;
BEGIN
 SELECT * INTO STRICT c FROM veyndo_authority.configuration;
 IF session_user IS NOT DISTINCT FROM c.migration_role THEN
  RETURN jsonb_build_object('system',true,'migration',true,'authenticated',true);
 END IF;
 body:=current_setting('veyndo.scope_ticket',true);
 IF body IS NULL OR length(body)>512 THEN RETURN '{}'::jsonb; END IF;
 parts:=string_to_array(body,':');
 IF cardinality(parts)<>8 OR parts[1]<>'v1' OR parts[2]!~'^[a-f0-9]{32}$'
  OR parts[3]!~'^[0-9]{1,12}$' OR parts[4] NOT IN ('S','T','P','A','D')
  OR parts[5]!~'^[A-Za-z0-9_-]{0,64}$' OR parts[6]!~'^[A-Za-z0-9_-]{0,64}$'
  OR parts[7]!~'^[a-f0-9]{32}$' OR parts[8]!~'^[a-f0-9]{64}$' THEN RETURN '{}'::jsonb; END IF;
 deadline:=parts[3]::bigint; epoch_now:=floor(extract(epoch FROM statement_timestamp()))::bigint;
 IF deadline<epoch_now OR deadline>epoch_now+600 THEN RETURN '{}'::jsonb; END IF;
 SELECT k.secret INTO key_bytes FROM veyndo_authority.keys k
 WHERE k.id=parts[2] AND (k.active OR k.verify_until>statement_timestamp());
 IF key_bytes IS NULL THEN RETURN '{}'::jsonb; END IF;
 body:=array_to_string(parts[1:7],':')||':'||session_user;
 expected:=veyndo_authority.mac(convert_to(body,'UTF8'),key_bytes);
 supplied:=decode(parts[8],'hex');
 -- Blinded comparison does not expose the position of an incorrect MAC byte.
 IF veyndo_authority.mac(expected,key_bytes)<>veyndo_authority.mac(supplied,key_bytes) THEN RETURN '{}'::jsonb; END IF;
 IF parts[4]='S' THEN
  IF session_user IS DISTINCT FROM c.system_role OR parts[5]<>'' OR parts[6]<>'' THEN RETURN '{}'::jsonb; END IF;
  RETURN jsonb_build_object('system',true,'authenticated',true);
 END IF;
 IF session_user<>c.tenant_login OR session_user IS NOT DISTINCT FROM c.system_role THEN RETURN '{}'::jsonb; END IF;
 IF parts[4]='D' THEN RETURN jsonb_build_object('system',false,'authenticated',true); END IF;
 IF parts[5]='' OR parts[4] IN ('A','P') AND parts[6]='' OR parts[4]='T' AND parts[6]<>'' THEN RETURN '{}'::jsonb; END IF;
 RETURN jsonb_build_object('system',false,'authenticated',true,'tenant',parts[5],
  'actor',nullif(parts[6],''),'personalActor',CASE WHEN parts[4]='P' THEN parts[6] ELSE NULL END);
END;
$_$;

CREATE FUNCTION public.veyndo_awaits_secret(p_shop text, p_kinds text[], p_ref text) RETURNS boolean
    LANGUAGE sql STABLE SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
 SELECT EXISTS(SELECT 1 FROM public.shop_moves m WHERE m.tenant=p_shop AND m.direction='in')
  AND EXISTS(SELECT 1 FROM public.veyndo_shop_reconnected(p_shop) r WHERE r.kind=ANY(p_kinds) AND split_part(r.ref,' ',1)=p_ref AND NOT r.done)
$$;

CREATE FUNCTION public.veyndo_configure_scope(system_login name, tenant_login name) RETURNS void
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
DECLARE c veyndo_authority.configuration; r record;
BEGIN
 SELECT * INTO STRICT c FROM veyndo_authority.configuration FOR UPDATE;
 IF session_user IS DISTINCT FROM c.migration_role THEN
  RAISE EXCEPTION 'Scope configuration requires the migration connection' USING ERRCODE='42501';
 END IF;
 IF system_login=tenant_login OR system_login=session_user OR tenant_login=session_user
  OR NOT EXISTS(SELECT 1 FROM pg_roles WHERE rolname=system_login AND rolcanlogin AND NOT rolsuper AND NOT rolbypassrls AND NOT rolcreaterole)
  OR NOT EXISTS(SELECT 1 FROM pg_roles WHERE rolname=tenant_login AND rolcanlogin AND NOT rolsuper AND NOT rolbypassrls AND NOT rolcreaterole AND NOT rolcreatedb AND NOT rolreplication)
  OR EXISTS(SELECT 1 FROM pg_roles WHERE rolname<>tenant_login AND pg_has_role(tenant_login,oid,'MEMBER'))
  OR EXISTS(SELECT 1 FROM pg_class WHERE relowner=(SELECT oid FROM pg_roles WHERE rolname=tenant_login)) THEN
  RAISE EXCEPTION 'Authority roles must be distinct restricted logins; tenant login cannot inherit roles or own relations' USING ERRCODE='42501';
 END IF;
 IF c.enforced AND c.tenant_login IS DISTINCT FROM tenant_login THEN
  RAISE EXCEPTION 'Use a coordinated credential cutover before replacing an active tenant login';
 END IF;
 EXECUTE format('GRANT %I TO %I',system_login,session_user);
 EXECUTE format('REVOKE ALL ON SCHEMA public FROM %I',tenant_login);
 EXECUTE format('GRANT USAGE ON SCHEMA public TO %I',tenant_login);
 EXECUTE format('GRANT CONNECT ON DATABASE %I TO %I',current_database(),tenant_login);
 -- PUBLIC's default TEMP grant would let one tenant session shadow native table
 -- names on a reused backend. Revoking a login's own grant cannot remove PUBLIC.
 EXECUTE format('REVOKE TEMPORARY ON DATABASE %I FROM PUBLIC',current_database());
 EXECUTE format('GRANT TEMPORARY ON DATABASE %I TO %I,%I',current_database(),system_login,session_user);
 EXECUTE format('REVOKE CREATE,TEMPORARY ON DATABASE %I FROM %I',current_database(),tenant_login);
 FOR r IN SELECT t.relname FROM pg_class t JOIN pg_namespace n ON n.oid=t.relnamespace
  WHERE n.nspname='public' AND t.relkind IN ('r','v','m','S') LOOP
  EXECUTE format('REVOKE ALL ON public.%I FROM %I',r.relname,tenant_login);
 END LOOP;
 FOR r IN SELECT t.relname FROM pg_class t JOIN pg_namespace n ON n.oid=t.relnamespace
  WHERE n.nspname='public' AND t.relkind='r' AND t.relrowsecurity AND t.relforcerowsecurity
   AND t.relname NOT LIKE 'connector_%'
   AND EXISTS(SELECT 1 FROM pg_attribute a WHERE a.attrelid=t.oid AND a.attname='tenant' AND NOT a.attisdropped) LOOP
  EXECUTE format('GRANT %s ON public.%I TO %I',CASE WHEN public.veyndo_append_only(r.relname) THEN 'SELECT,INSERT,REFERENCES'
   ELSE 'SELECT,INSERT,UPDATE,DELETE,REFERENCES' END,r.relname,tenant_login);
 END LOOP;
 EXECUTE format('GRANT SELECT,UPDATE ON public.tenants TO %I',tenant_login);
 -- Identity and shop contribute independent, narrowly scoped grants. An expansion
 -- refreshes these grants using this same function on the trusted setup connection.
 IF to_regclass('public.merchant_users') IS NOT NULL THEN
  EXECUTE format('GRANT SELECT(id,name,email) ON public.merchant_users TO %I',tenant_login);
  EXECUTE format('GRANT SELECT ON public.membership_grants TO %I',tenant_login);
 END IF;
 IF to_regclass('public.languages') IS NOT NULL THEN
  EXECUTE format('GRANT SELECT ON public.languages TO %I',tenant_login);
 END IF;
 EXECUTE format('GRANT SELECT ON public.read_context_versions,public.commerce_migrations TO %I',tenant_login);
 FOR r IN SELECT t.relname FROM pg_class t JOIN pg_namespace n ON n.oid=t.relnamespace
  WHERE n.nspname='public' AND t.relkind='S' AND t.relname NOT LIKE 'connector_%' LOOP
  EXECUTE format('GRANT USAGE,SELECT ON public.%I TO %I',r.relname,tenant_login);
 END LOOP;
 UPDATE veyndo_authority.configuration SET system_role=system_login,tenant_login=veyndo_configure_scope.tenant_login;
END;
$$;

CREATE FUNCTION public.veyndo_guard_app_table(table_name text) RETURNS void
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
DECLARE c veyndo_authority.configuration; target oid;
BEGIN
 SELECT * INTO STRICT c FROM veyndo_authority.configuration;
 target:=to_regclass(format('public.%I',table_name));
 IF session_user IS DISTINCT FROM c.system_role AND session_user IS DISTINCT FROM c.migration_role
  AND NOT (NOT c.enforced AND EXISTS(SELECT 1 FROM pg_class WHERE oid=target AND pg_has_role(session_user,relowner,'MEMBER'))) THEN
  RAISE EXCEPTION 'App schema changes require the system connection' USING ERRCODE='42501';
 END IF;
 IF table_name!~'^app_[a-f0-9]{16}([a-f0-9]{8})?_' OR target IS NULL
  OR NOT EXISTS(SELECT 1 FROM pg_class WHERE oid=target AND relrowsecurity AND relforcerowsecurity)
  OR NOT EXISTS(SELECT 1 FROM pg_attribute WHERE attrelid=target AND attname='tenant' AND NOT attisdropped) THEN
  RAISE EXCEPTION 'Invalid protected app table' USING ERRCODE='42501';
 END IF;
 IF NOT EXISTS(SELECT 1 FROM pg_policy WHERE polrelid=target AND polname='authenticated_scope') THEN
  EXECUTE format('CREATE POLICY authenticated_scope ON public.%I AS RESTRICTIVE USING (coalesce((SELECT (public.veyndo_scope_guard()->>''system'')::boolean),false) OR tenant=(SELECT public.veyndo_scope_guard()->>''tenant'')) WITH CHECK (coalesce((SELECT (public.veyndo_scope_guard()->>''system'')::boolean),false) OR tenant=(SELECT public.veyndo_scope_guard()->>''tenant''))',table_name);
 END IF;
 IF c.tenant_login IS NOT NULL THEN
  EXECUTE format('GRANT SELECT,INSERT,UPDATE,DELETE,REFERENCES ON public.%I TO %I',table_name,c.tenant_login);
 END IF;
END;
$$;

CREATE FUNCTION public.veyndo_merge_http_counts(a jsonb, b jsonb) RETURNS jsonb
    LANGUAGE sql IMMUTABLE PARALLEL SAFE
    AS $_$
 SELECT coalesce(jsonb_object_agg(key,n),'{}'::jsonb)
 FROM (SELECT key,sum(value::bigint) AS n
       FROM (SELECT * FROM jsonb_each_text(a) UNION ALL SELECT * FROM jsonb_each_text(b)) v
       WHERE key ~ '^[45][0-9]{2}$' GROUP BY key) totals
$_$;

CREATE FUNCTION public.veyndo_move_clear(p_shop text, p_table text, p_column text, p_through text, p_key text) RETURNS bigint
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'public', 'pg_temp'
    AS $$
DECLARE removed bigint;
BEGIN
 IF NOT public.veyndo_shop_leaving(p_shop) THEN PERFORM public.veyndo_move_scope(p_shop,ARRAY['arriving']); END IF;
 PERFORM set_config('rac.tenant',p_shop,true),set_config('veyndo.open_shops',' '||p_shop||' ',true);
 EXECUTE format('DELETE FROM public.%I t WHERE %s',p_table,public.veyndo_move_filter(p_table,p_column,p_through,p_key)) USING p_shop;
 GET DIAGNOSTICS removed=ROW_COUNT;
 RETURN removed;
END $$;

CREATE FUNCTION public.veyndo_move_count(p_shop text, p_table text, p_column text, p_through text, p_key text) RETURNS bigint
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
DECLARE found bigint;
BEGIN
 IF current_setting('rac.system',true) IS DISTINCT FROM 'on' OR NOT coalesce((public.veyndo_scope_guard()->>'system')::boolean,false) THEN
  RAISE EXCEPTION 'A shop moves only under the system scope' USING ERRCODE='42501';
 END IF;
 PERFORM set_config('rac.tenant',p_shop,true);
 EXECUTE format('SELECT count(*) FROM public.%I t WHERE %s',p_table,public.veyndo_move_filter(p_table,p_column,p_through,p_key)) INTO found USING p_shop;
 RETURN found;
END $$;

CREATE FUNCTION public.veyndo_move_filter(p_table text, p_column text, p_through text, p_key text) RETURNS text
    LANGUAGE sql IMMUTABLE
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $_$
 SELECT CASE WHEN p_table='tenants' THEN 't.id=$1' WHEN p_table='shop_releases' THEN 't.live_tenant=$1' WHEN p_through IS NULL THEN 't.tenant=$1'
  ELSE format('t.%I IN (SELECT k.%I FROM public.%I k WHERE k.tenant=$1)',p_column,p_key,p_through) END
$_$;

CREATE FUNCTION public.veyndo_move_known(p_table text, p_rows text) RETURNS text
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $_$
DECLARE key record; found text;
BEGIN
 IF current_setting('rac.system',true) IS DISTINCT FROM 'on' OR NOT coalesce((public.veyndo_scope_guard()->>'system')::boolean,false) THEN
  RAISE EXCEPTION 'A shop moves only under the system scope' USING ERRCODE='42501';
 END IF;
 FOR key IN SELECT string_agg(format('t.%1$I=r.%1$I',a.attname),' AND ') AS same,string_agg(a.attname::text,', ' ORDER BY k.place) AS names,
   string_agg(format('r.%I::text',a.attname),',' ORDER BY k.place) AS picked
  FROM pg_index i JOIN pg_class c ON c.oid=i.indexrelid CROSS JOIN LATERAL unnest(i.indkey::int2[]) WITH ORDINALITY k(attnum,place)
  JOIN pg_attribute a ON a.attrelid=i.indrelid AND a.attnum=k.attnum
  WHERE i.indrelid=format('public.%I',p_table)::regclass AND i.indisunique AND i.indexprs IS NULL AND k.place<=i.indnkeyatts
  GROUP BY i.indexrelid,i.indisprimary,c.relname ORDER BY i.indisprimary DESC,c.relname LOOP
  EXECUTE format('SELECT concat_ws('', '',%s) FROM jsonb_array_elements($1) e CROSS JOIN LATERAL jsonb_populate_record(NULL::public.%I,e.value->''row'') r JOIN public.%I t ON %s LIMIT 1',key.picked,p_table,p_table,key.same)
   INTO found USING p_rows::jsonb;
  IF found IS NOT NULL THEN RETURN format('%s (%s)=(%s)',p_table,key.names,found); END IF;
 END LOOP;
 RETURN NULL;
END $_$;

CREATE FUNCTION public.veyndo_move_leases(p_shop text, p_tables text[]) RETURNS TABLE(held text, amount bigint)
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $_$
DECLARE t text;
BEGIN
 PERFORM public.veyndo_move_scope(p_shop,ARRAY['leaving','moving']);
 FOR t IN SELECT c.relname::text FROM pg_class c JOIN pg_attribute a ON a.attrelid=c.oid AND a.attname='lease_until' AND a.atttypid='timestamptz'::regtype
  WHERE c.relnamespace='public'::regnamespace AND c.relname=ANY(p_tables) ORDER BY 1 LOOP
  RETURN QUERY EXECUTE format('SELECT %L::text,count(*) FROM public.%I WHERE tenant=$1 AND lease_until>clock_timestamp() HAVING count(*)>0',t,t) USING p_shop;
 END LOOP;
 -- Two kinds of work say in their own words that a worker holds them: a run of an agent, and a picture in the making,
 -- which counts as interrupted after five minutes (`media_jobs::fail_interrupted`).
 IF 'tasks'=ANY(p_tables) AND to_regclass('public.tasks') IS NOT NULL THEN
  RETURN QUERY EXECUTE 'SELECT ''tasks''::text,count(*) FROM public.tasks WHERE tenant=$1 AND run_state=''running'' AND run_until>clock_timestamp() HAVING count(*)>0' USING p_shop;
 END IF;
 IF 'media_jobs'=ANY(p_tables) AND to_regclass('public.media_jobs') IS NOT NULL THEN
  RETURN QUERY EXECUTE 'SELECT ''media_jobs''::text,count(*) FROM public.media_jobs WHERE tenant=$1 AND state=''processing'' AND started_at>clock_timestamp()-interval ''5 minutes'' HAVING count(*)>0' USING p_shop;
 END IF;
END $_$;

CREATE FUNCTION public.veyndo_move_numbers(p_table text, p_column text, p_count integer, p_after bigint) RETURNS bigint[]
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
DECLARE counter text; top bigint;
BEGIN
 IF current_setting('rac.system',true) IS DISTINCT FROM 'on' OR NOT coalesce((public.veyndo_scope_guard()->>'system')::boolean,false) THEN
  RAISE EXCEPTION 'A shop moves only under the system scope' USING ERRCODE='42501';
 END IF;
 counter:=pg_get_serial_sequence(format('public.%I',p_table),p_column);
 IF counter IS NULL THEN RAISE EXCEPTION '%.% has no counter',p_table,p_column; END IF;
 EXECUTE format('SELECT last_value FROM %s',counter) INTO top;
 IF top<=p_after THEN PERFORM setval(counter,p_after+100000); END IF;
 RETURN ARRAY(SELECT nextval(counter) FROM generate_series(1,p_count));
END $$;

CREATE FUNCTION public.veyndo_move_rows(p_shop text, p_table text, p_column text, p_through text, p_key text, p_without text[], p_numbers text[], p_origin text) RETURNS TABLE(content text, numbers text)
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    SET "TimeZone" TO 'UTC'
    SET "DateStyle" TO 'ISO, YMD'
    SET extra_float_digits TO '1'
    AS $_$
DECLARE target regclass:=format('public.%I',p_table)::regclass; empties text; keys text; generated text[];
BEGIN
 PERFORM public.veyndo_move_scope(p_shop,ARRAY['moving','moved','arriving']);
 SELECT coalesce(array_agg(a.attname::text),'{}') INTO generated FROM pg_attribute a WHERE a.attrelid=target AND a.attnum>0 AND a.attgenerated<>'';
 SELECT string_agg(format('CASE WHEN t.%1$I=''null''::jsonb THEN %1$L END',a.attname),',' ORDER BY a.attname) INTO empties
  FROM pg_attribute a WHERE a.attrelid=target AND a.attnum>0 AND NOT a.attisdropped AND a.atttypid='jsonb'::regtype AND a.attname<>ALL(p_without);
 SELECT string_agg(format('t.%I%s',a.attname,CASE WHEN a.attcollation<>0 THEN ' COLLATE "C"' ELSE '' END),',' ORDER BY k.place) INTO STRICT keys
  FROM pg_index i CROSS JOIN LATERAL unnest(i.indkey::int2[]) WITH ORDINALITY k(attnum,place)
  JOIN pg_attribute a ON a.attrelid=target AND a.attnum=k.attnum WHERE i.indrelid=target AND i.indisprimary;
 RETURN QUERY EXECUTE format('SELECT (jsonb_build_object(''row'',to_jsonb(t)-$2%5$s)||CASE WHEN cardinality(e.names)=0 THEN ''{}''::jsonb ELSE jsonb_build_object(''null'',to_jsonb(e.names)) END)::text,'
  ||'(SELECT coalesce(jsonb_object_agg(n.name,to_jsonb(t)->n.name),''{}'')::text FROM unnest($3) n(name))'
  ||' FROM public.%1$I t CROSS JOIN LATERAL (SELECT array_remove(ARRAY[%2$s]::text[],NULL) AS names) e WHERE %3$s ORDER BY %4$s',
  p_table,coalesce(empties,''),public.veyndo_move_filter(p_table,p_column,p_through,p_key),keys,
  CASE WHEN p_origin IS NULL THEN '' ELSE format('||jsonb_build_object(%1$L,coalesce(t.%1$I,t.%2$I))',p_origin,p_numbers[1]) END)
  USING p_shop,p_without||p_numbers||generated,p_numbers;
END $_$;

CREATE FUNCTION public.veyndo_move_scope(p_shop text, p_states text[]) RETURNS void
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
BEGIN
 IF current_setting('rac.system',true) IS DISTINCT FROM 'on' OR NOT coalesce((public.veyndo_scope_guard()->>'system')::boolean,false) THEN
  RAISE EXCEPTION 'A shop moves only under the system scope' USING ERRCODE='42501';
 END IF;
 IF NOT EXISTS(SELECT 1 FROM public.tenants t WHERE t.id=p_shop AND t.status=ANY(p_states)) THEN
  RAISE EXCEPTION 'Shop % is in none of the states %',p_shop,p_states USING ERRCODE='42501';
 END IF;
 PERFORM set_config('rac.tenant',p_shop,true);
END $$;

CREATE FUNCTION public.veyndo_move_write(p_shop text, p_table text, p_through text, p_column text, p_key text, p_omit text[], p_rows text) RETURNS bigint
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'public', 'pg_temp'
    SET "TimeZone" TO 'UTC'
    SET "DateStyle" TO 'ISO, YMD'
    SET extra_float_digits TO '1'
    AS $_$
DECLARE target regclass:=format('public.%I',p_table)::regclass; names text; picked text; written bigint; stranger boolean;
BEGIN
 IF p_table='tenants' THEN
  -- The shop itself: it must not be known here, and it stays closed until the source has let go of it.
  IF EXISTS(SELECT 1 FROM public.tenants t WHERE t.id=p_shop) THEN
   RAISE EXCEPTION 'The shop % already exists here',p_shop USING ERRCODE='23505',TABLE='tenants',CONSTRAINT='tenants_pkey',DETAIL=format('Key (id)=(%s) already exists.',p_shop);
  END IF;
  IF current_setting('rac.system',true) IS DISTINCT FROM 'on' OR NOT coalesce((public.veyndo_scope_guard()->>'system')::boolean,false) THEN
   RAISE EXCEPTION 'A shop moves only under the system scope' USING ERRCODE='42501';
  END IF;
  SELECT EXISTS(SELECT 1 FROM jsonb_array_elements(p_rows::jsonb) e WHERE e->'row'->>'id' IS DISTINCT FROM p_shop OR e->'row'->>'status' IS DISTINCT FROM 'arriving') INTO stranger;
  PERFORM set_config('rac.tenant',p_shop,true);
 ELSE
  PERFORM public.veyndo_move_scope(p_shop,ARRAY['arriving']);
  IF p_through IS NULL THEN
   SELECT EXISTS(SELECT 1 FROM jsonb_array_elements(p_rows::jsonb) e WHERE e->'row'->>'tenant' IS DISTINCT FROM p_shop) INTO stranger;
  ELSE
   EXECUTE format('SELECT EXISTS(SELECT 1 FROM jsonb_array_elements($1) e WHERE NOT EXISTS(SELECT 1 FROM public.%I k WHERE k.tenant=$2 AND k.%I::text=e->''row''->>%L))',p_through,p_key,p_column)
    INTO stranger USING p_rows::jsonb,p_shop;
  END IF;
 END IF;
 IF stranger THEN RAISE EXCEPTION 'A row of % belongs to another shop',p_table USING ERRCODE='42501'; END IF;
 PERFORM set_config('veyndo.open_shops',' '||p_shop||' ',true);
 SELECT string_agg(format('%I',a.attname),',' ORDER BY a.attnum),
  string_agg(CASE WHEN a.atttypid='jsonb'::regtype THEN format('CASE WHEN coalesce(e.value->''null'' ? %1$L,false) THEN ''null''::jsonb ELSE r.%1$I END',a.attname)
   ELSE format('r.%I',a.attname) END,',' ORDER BY a.attnum) INTO names,picked
  FROM pg_attribute a WHERE a.attrelid=target AND a.attnum>0 AND NOT a.attisdropped AND a.attgenerated='' AND a.attname<>ALL(p_omit);
 EXECUTE format('INSERT INTO public.%I(%s) OVERRIDING SYSTEM VALUE SELECT %s FROM jsonb_array_elements($1) WITH ORDINALITY e(value,place) CROSS JOIN LATERAL jsonb_populate_record(NULL::public.%I,e.value->''row'') r ORDER BY e.place',p_table,names,picked,p_table)
  USING p_rows::jsonb;
 GET DIAGNOSTICS written=ROW_COUNT;
 RETURN written;
END $_$;

CREATE FUNCTION public.veyndo_prepare_shop_move(p_table text, p_column text, p_through text, p_key text) RETURNS boolean
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
DECLARE target oid:=to_regclass(format('public.%I',p_table)); link record; changed boolean:=false;
BEGIN
 IF target IS NULL THEN RETURN false; END IF;
 IF NOT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid=target AND tgname='a_shop_fence' AND NOT tgisinternal) THEN
  EXECUTE format('CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.%I FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence(%s)',
   p_table,CASE WHEN p_through IS NULL THEN '' ELSE format('%L,%L,%L',p_column,p_through,p_key) END);
  changed:=true;
 END IF;
 FOR link IN WITH RECURSIVE reach(oid) AS (
   SELECT c.confrelid FROM pg_constraint c WHERE c.contype='f' AND c.conrelid=target
   UNION SELECT c.confrelid FROM reach r JOIN pg_constraint c ON c.contype='f' AND c.conrelid=r.oid)
  SELECT DISTINCT c.conname FROM pg_constraint c WHERE c.contype='f' AND c.conrelid=target AND NOT c.condeferrable
   AND target IN (SELECT r.oid FROM reach r)
   AND (c.confrelid=target OR EXISTS(WITH RECURSIVE back(oid) AS (
     SELECT b.confrelid FROM pg_constraint b WHERE b.contype='f' AND b.conrelid=c.confrelid
     UNION SELECT b.confrelid FROM back k JOIN pg_constraint b ON b.contype='f' AND b.conrelid=k.oid) SELECT 1 FROM back WHERE back.oid=target))
  ORDER BY 1 LOOP
  EXECUTE format('ALTER TABLE public.%I ALTER CONSTRAINT %I DEFERRABLE INITIALLY IMMEDIATE',p_table,link.conname);
  changed:=true;
 END LOOP;
 RETURN changed;
END $$;

CREATE FUNCTION public.veyndo_register_language(new_locale text) RETURNS void
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $_$
DECLARE scope jsonb:=public.veyndo_scope_guard();
BEGIN
 IF NOT coalesce((scope->>'system')::boolean,false)
  AND NOT (coalesce((scope->>'authenticated')::boolean,false) AND scope->>'tenant' IS NOT NULL) THEN
  RAISE EXCEPTION 'Language registration requires authenticated scope' USING ERRCODE='42501';
 END IF;
 IF length(new_locale)>35 OR new_locale!~'^[a-z]{2,3}(-[A-Z][a-z]{3})?(-([A-Z]{2}|[0-9]{3}))?(-([a-z0-9]{5,8}|[0-9][a-z0-9]{3}))?$' THEN
  RAISE EXCEPTION 'Invalid canonical language';
 END IF;
 IF EXISTS(SELECT 1 FROM public.languages l WHERE l.locale=new_locale) THEN RETURN; END IF;
 PERFORM pg_advisory_xact_lock(7193512);
 IF (SELECT count(*) FROM public.languages)>=10000 THEN RAISE EXCEPTION 'Language registry capacity reached'; END IF;
 INSERT INTO public.languages(id,locale)
  VALUES(substr(encode(sha256(convert_to('commerce-language:'||new_locale,'UTF8')),'hex'),1,32),new_locale)
  ON CONFLICT(locale) DO NOTHING;
END;
$_$;

CREATE FUNCTION public.veyndo_rotate_scope_key() RETURNS text
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
DECLARE c veyndo_authority.configuration; new_id text:=replace(gen_random_uuid()::text,'-','');
BEGIN
 SELECT * INTO STRICT c FROM veyndo_authority.configuration FOR UPDATE;
 IF session_user IS DISTINCT FROM c.migration_role THEN
  RAISE EXCEPTION 'Scope rotation requires the migration connection' USING ERRCODE='42501';
 END IF;
 DELETE FROM veyndo_authority.keys WHERE NOT active AND verify_until<now();
 UPDATE veyndo_authority.keys SET active=false,verify_until=now()+interval '10 minutes' WHERE active;
 INSERT INTO veyndo_authority.keys(id,secret,active) VALUES(new_id,veyndo_authority.random_key(),true);
 RETURN new_id;
END;
$$;

CREATE FUNCTION public.veyndo_scope_guard() RETURNS jsonb
    LANGUAGE plpgsql STABLE SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
BEGIN
 IF NOT (SELECT enforced FROM veyndo_authority.configuration) THEN RETURN '{"system":true}'::jsonb; END IF;
 RETURN public.veyndo_authenticated_scope();
END;
$$;

CREATE FUNCTION public.veyndo_scope_key() RETURNS TABLE(id text, secret text, system_role name, tenant_login name)
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
DECLARE c veyndo_authority.configuration;
BEGIN
 SELECT * INTO STRICT c FROM veyndo_authority.configuration;
 IF session_user IS DISTINCT FROM c.system_role AND session_user IS DISTINCT FROM c.migration_role THEN
  RAISE EXCEPTION 'Database signing material requires the system connection' USING ERRCODE='42501';
 END IF;
 RETURN QUERY SELECT k.id,encode(k.secret,'hex'),c.system_role,c.tenant_login FROM veyndo_authority.keys k WHERE k.active;
END;
$$;

CREATE FUNCTION public.veyndo_scope_status() RETURNS jsonb
    LANGUAGE sql STABLE SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
 SELECT jsonb_build_object('enforced',enforced,'tenantRole',tenant_login,'systemRole',system_role)
 FROM veyndo_authority.configuration;
$$;

CREATE FUNCTION public.veyndo_shop_access(p_shop text) RETURNS TABLE(kind text, ref text, label text, mark text)
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'public', 'pg_temp'
    AS $$
BEGIN
 PERFORM public.veyndo_move_scope(p_shop,ARRAY['moving','moved']);
 RETURN QUERY SELECT s.kind,s.ref,s.label,s.mark FROM (
  SELECT 'payment'::text AS kind,a.app||' '||a.channel AS ref,a.account_ref AS label,a.environment AS mark FROM payment_provider_accounts a WHERE a.tenant=p_shop
  UNION ALL SELECT 'secret',c.app||' '||c.kind,c.app,'' FROM app_service_secrets c WHERE c.tenant=p_shop
  UNION ALL SELECT 'connector',c.app,c.app,'' FROM connector_config c WHERE c.tenant=p_shop AND c.app<>'webhooks'
  UNION ALL SELECT 'webhook',w.id,w.name,w.secret_fingerprint FROM webhook_subscriptions w WHERE w.tenant=p_shop AND w.active
  UNION ALL SELECT 'key',k.name,k.name,'' FROM integration_keys k WHERE k.tenant=p_shop AND (k.expires_at IS NULL OR k.expires_at>now())
  UNION ALL SELECT 'client',o.name,o.name,'' FROM oauth_clients o WHERE o.tenant=p_shop AND o.revoked_at IS NULL
  UNION ALL SELECT 'person',u.email,u.name,m.role FROM memberships m JOIN merchant_users u ON u.id=m.user_id WHERE m.tenant=p_shop AND m.active
  UNION ALL SELECT 'mandate',n.id,holder.name||' ('||n.role||')',n.principal_id FROM kernel_mandates n
   JOIN (SELECT u.id,u.email AS name FROM merchant_users u JOIN memberships m ON m.user_id=u.id AND m.tenant=p_shop
    UNION SELECT k.id,k.name FROM integration_keys k WHERE k.tenant=p_shop UNION SELECT o.id,o.name FROM oauth_clients o WHERE o.tenant=p_shop) holder ON holder.id=n.principal_id
   WHERE n.tenant=p_shop AND n.active AND (n.expires_at IS NULL OR n.expires_at>now())
  UNION ALL SELECT 'page',g.surface,g.surface,g.active_digest FROM glass_deployments g WHERE g.tenant=p_shop
  UNION ALL SELECT 'address',h.alias,h.alias,coalesce(h.origin,'') FROM hosted_frontends h WHERE h.tenant=p_shop
  UNION ALL SELECT 'sandbox',e.tenant,coalesce(e.name,e.tenant),'' FROM shop_environments e WHERE e.live_tenant=p_shop
 ) s ORDER BY s.kind COLLATE "C",s.ref COLLATE "C";
END $$;

CREATE FUNCTION public.veyndo_shop_fence() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE shop text; admitted text;
BEGIN
 IF TG_NARGS=0 THEN
  shop:=CASE WHEN TG_OP='DELETE' THEN OLD.tenant ELSE NEW.tenant END;
 ELSE
  shop:=public.veyndo_shop_of(TG_ARGV[1],TG_ARGV[2],CASE WHEN TG_OP='DELETE' THEN to_jsonb(OLD) ELSE to_jsonb(NEW) END->>TG_ARGV[0]);
 END IF;
 admitted:=current_setting('veyndo.open_shops',true);
 IF shop IS NOT NULL AND (admitted IS NULL OR pg_catalog.strpos(admitted,' '||shop||' ')=0) THEN
  PERFORM public.veyndo_admit_write(shop,admitted);
 END IF;
 RETURN CASE WHEN TG_OP='DELETE' THEN OLD ELSE NEW END;
END $$;

CREATE FUNCTION public.veyndo_shop_leaving(p_shop text) RETURNS boolean
    LANGUAGE sql STABLE SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
 SELECT coalesce(current_setting('rac.system',true)='on' AND (public.veyndo_scope_guard()->>'system')::boolean
  AND CASE (SELECT t.status FROM public.tenants t WHERE t.id=p_shop)
  WHEN 'moved' THEN EXISTS(SELECT 1 FROM public.shop_moves m WHERE m.direction='out' AND m.state='deleting'
   AND (m.tenant=p_shop OR m.report->'access' @> jsonb_build_array(jsonb_build_object('kind','sandbox','ref',p_shop))))
  WHEN 'arriving' THEN EXISTS(SELECT 1 FROM public.shop_moves m WHERE m.tenant=p_shop AND m.direction='in' AND m.state='arrived')
  ELSE false END,false)
$$;

CREATE FUNCTION public.veyndo_shop_of(p_table text, p_key text, p_value text) RETURNS text
    LANGUAGE plpgsql STABLE SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $_$
DECLARE shop text;
BEGIN
 EXECUTE format('SELECT t.tenant FROM public.%I t WHERE t.%I::text=$1',p_table,p_key) INTO shop USING p_value;
 RETURN shop;
END $_$;

CREATE FUNCTION public.veyndo_shop_open(p_shop text) RETURNS boolean
    LANGUAGE sql STABLE SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
 SELECT NOT EXISTS(SELECT 1 FROM public.tenants t WHERE t.id=p_shop AND t.status IN ('leaving','moving','moved','arriving'))
$$;

CREATE FUNCTION public.veyndo_shop_reconnected(p_shop text) RETURNS TABLE(kind text, ref text, label text, done boolean)
    LANGUAGE sql STABLE SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'public', 'pg_temp'
    AS $$
 SELECT s.kind,s.ref,s.label,CASE s.kind
  WHEN 'payment' THEN EXISTS(SELECT 1 FROM payment_provider_accounts a WHERE a.tenant=p_shop AND a.app||' '||a.channel=s.ref AND NOT a.data ? 'awaitingReconnect')
  WHEN 'secret' THEN EXISTS(SELECT 1 FROM app_service_secrets c WHERE c.tenant=p_shop AND c.app||' '||c.kind=s.ref)
  WHEN 'connector' THEN EXISTS(SELECT 1 FROM connector_config c WHERE c.tenant=p_shop AND c.app=s.ref)
  WHEN 'webhook' THEN NOT EXISTS(SELECT 1 FROM webhook_subscriptions w WHERE w.tenant=p_shop AND w.id=s.ref AND w.secret_fingerprint=s.mark)
  WHEN 'key' THEN EXISTS(SELECT 1 FROM integration_keys k WHERE k.tenant=p_shop AND k.name=s.ref)
  WHEN 'client' THEN EXISTS(SELECT 1 FROM oauth_clients o WHERE o.tenant=p_shop AND o.name=s.ref)
  WHEN 'person' THEN EXISTS(SELECT 1 FROM memberships m JOIN merchant_users u ON u.id=m.user_id WHERE m.tenant=p_shop AND lower(u.email)=lower(s.ref))
  WHEN 'mandate' THEN NOT EXISTS(SELECT 1 FROM kernel_mandates n WHERE n.tenant=p_shop AND n.id=s.ref AND n.active AND n.principal_id=s.mark)
  WHEN 'page' THEN EXISTS(SELECT 1 FROM glass_deployments g WHERE g.tenant=p_shop AND g.surface=s.ref) END
 FROM (SELECT m.report->'access' AS steps FROM shop_moves m WHERE m.tenant=p_shop AND m.direction='in' AND m.state IN ('arrived','open') ORDER BY m.created_at DESC LIMIT 1) arrival
 CROSS JOIN LATERAL jsonb_to_recordset(arrival.steps) AS s(kind text,ref text,label text,mark text)
$$;

CREATE FUNCTION public.veyndo_shop_row_fence() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE switch text[]:=ARRAY['status','status_revision','status_updated_at'];
BEGIN
 IF OLD.status='moved' AND NEW.status<>'moved' OR OLD.status IN ('moving','moved','arriving') AND to_jsonb(NEW)-switch IS DISTINCT FROM to_jsonb(OLD)-switch THEN
  RAISE EXCEPTION 'Shop % is % and takes no writes',OLD.id,OLD.status USING ERRCODE='VM001';
 END IF;
 RETURN NEW;
END $$;

CREATE FUNCTION public.veyndo_shop_statement(p_shop text) RETURNS TABLE(section text, item text, value text)
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'public', 'pg_temp'
    SET "TimeZone" TO 'UTC'
    SET "DateStyle" TO 'ISO, YMD'
    AS $$
BEGIN
 PERFORM public.veyndo_move_scope(p_shop,ARRAY['moving','moved','arriving']);
 RETURN QUERY SELECT s.section,s.item,s.value FROM (
  SELECT 'balance'::text AS section, a.id||' '||a.unit AS item,
   (SELECT coalesce(sum(n.debit_minor-n.credit_minor),0)::text FROM kernel_ledger_entries n WHERE n.tenant=a.tenant AND n.account_id=a.id) AS value
   FROM kernel_ledger_accounts a WHERE a.tenant=p_shop
  UNION ALL SELECT 'obligation',o.id,jsonb_build_object('agreement',o.agreement_id,'step',o.node_key,'state',o.state,'due',o.due_at,'debtor',o.debtor_party,'creditor',o.creditor_party)::text
   FROM kernel_obligations o WHERE o.tenant=p_shop AND o.state IN ('pending','ready')
  UNION ALL SELECT 'hold','capacity '||k.id,jsonb_build_object('pool',k.pool_id,'state',k.state,'quantity',k.quantity,'from',k.slot_start,'until',k.slot_end,'expires',k.expires_at)::text
   FROM kernel_allocations k WHERE k.tenant=p_shop AND k.state IN ('held','committed')
  UNION ALL SELECT 'hold','place '||c.id,jsonb_build_object('resource',c.resource_key,'state',c.state,'quantity',c.quantity,'from',c.starts_at,'until',c.ends_at,'expires',c.expires_at)::text
   FROM capacity_allocations c WHERE c.tenant=p_shop AND c.state IN ('tentative','committed')
  UNION ALL SELECT 'hold','stock '||i.attempt_id||' '||i.product_id,i.quantity::text FROM inventory_reservations i WHERE i.tenant=p_shop AND NOT i.released
  UNION ALL SELECT 'hold','stock '||i.order_id||' '||i.product_id,i.quantity::text FROM order_inventory_reservations i WHERE i.tenant=p_shop AND i.released_at IS NULL
  UNION ALL SELECT 'booking',r.id,jsonb_build_object('order',r.order_id,'resource',r.resource_key,'state',r.state,'deposit',r.deposit_minor,'captured',r.deposit_captured_minor,'from',r.starts_at,'until',r.ends_at)::text
   FROM order_rentals r WHERE r.tenant=p_shop AND r.state<>'closed'
  UNION ALL SELECT 'payout',p.order_id||' '||p.currency,jsonb_build_object('gross',p.gross_minor,'shares',p.shares,'released',p.released_parties,'refunded',p.refunded_minor)::text
   FROM order_settlement_splits p WHERE p.tenant=p_shop
  UNION ALL SELECT 'payment',j.id,jsonb_build_object('attempt',j.attempt_id,'operation',j.operation,'state',j.state,'request',j.fingerprint)::text
   FROM payment_jobs j WHERE j.tenant=p_shop AND j.state IN ('queued','running','uncertain')
  UNION ALL SELECT 'usage',b.agreement_id||' '||b.period_key,jsonb_build_object('closes',b.close_at,'units',
    (SELECT coalesce(sum(m.quantity),0) FROM kernel_meter_readings m WHERE m.tenant=b.tenant AND m.agreement_id=b.agreement_id AND m.period_key=b.period_key AND NOT m.period_closed))::text
   FROM kernel_billing_schedule b WHERE b.tenant=p_shop
 ) s ORDER BY s.section COLLATE "C",s.item COLLATE "C";
END $$;

CREATE FUNCTION veyndo_authority.mac(payload bytea, secret bytea) RETURNS bytea
    LANGUAGE sql IMMUTABLE STRICT
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$SELECT public.hmac(payload,secret,'sha256')$$;

CREATE FUNCTION veyndo_authority.random_key() RETURNS bytea
    LANGUAGE sql
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$SELECT public.gen_random_bytes(32)$$;

CREATE INDEX agent_link_purchases_order ON public.agent_link_purchases USING btree (tenant, order_id) WHERE (order_id IS NOT NULL);

CREATE INDEX agent_link_purchases_spend ON public.agent_link_purchases USING btree (tenant, link_id, created_at);

CREATE INDEX agent_links_customer ON public.agent_links USING btree (tenant, customer_id, created_at DESC);

CREATE INDEX agent_payment_approvals_recent ON public.agent_payment_approvals USING btree (tenant, state, requested_at DESC);

CREATE INDEX agent_payments_daily ON public.agent_payments USING btree (tenant, agent, created_at);

CREATE INDEX agent_payments_recent ON public.agent_payments USING btree (tenant, created_at DESC);

CREATE INDEX agent_signature_nonces_expiry ON public.agent_signature_nonces USING btree (tenant, expires_at);

CREATE INDEX api_idempotency_keys_expiry ON public.api_idempotency_keys USING btree (tenant, expires_at);

CREATE INDEX app_action_log_cursor ON public.app_action_log USING btree (tenant, app, id DESC);

CREATE INDEX app_deliveries_dispatch ON public.app_deliveries USING btree (state, available_at, tenant, app, event_id) WHERE (state = ANY (ARRAY['queued'::text, 'running'::text]));

CREATE INDEX app_deliveries_event_retention ON public.app_deliveries USING btree (event_id);

CREATE INDEX app_deliveries_tenant_running ON public.app_deliveries USING btree (tenant, lease_until) WHERE (state = 'running'::text);

CREATE INDEX app_delivery_fairness ON public.app_deliveries USING btree (tenant, app, last_attempt_at DESC) WHERE (last_attempt_at IS NOT NULL);

CREATE INDEX app_evidence_search ON public.app_evidence USING gin (to_tsvector('simple'::regconfig, ((title || ' '::text) || body)));

CREATE INDEX app_export_poll ON public.app_export_cursors USING btree (last_poll, tenant, app);

CREATE INDEX app_jobs_active ON public.app_jobs USING btree (tenant, app, created_at DESC);

CREATE INDEX app_record_lookup ON public.app_record_indexes USING btree (tenant, app, entity, field, value_hash, record_id);

CREATE INDEX app_record_reference_asset ON public.app_record_references USING btree (tenant, asset_id) WHERE (asset_id IS NOT NULL);

CREATE INDEX app_record_reference_channel ON public.app_record_references USING btree (tenant, channel_id) WHERE (channel_id IS NOT NULL);

CREATE INDEX app_record_reference_company ON public.app_record_references USING btree (tenant, company_id) WHERE (company_id IS NOT NULL);

CREATE INDEX app_record_reference_customer ON public.app_record_references USING btree (tenant, customer_id) WHERE (customer_id IS NOT NULL);

CREATE INDEX app_record_reference_order ON public.app_record_references USING btree (tenant, order_id) WHERE (order_id IS NOT NULL);

CREATE INDEX app_record_reference_product ON public.app_record_references USING btree (tenant, product_id) WHERE (product_id IS NOT NULL);

CREATE INDEX app_record_reference_target ON public.app_record_references USING btree (tenant, app, target_entity, target_id);

CREATE INDEX app_record_reference_unit ON public.app_record_references USING btree (tenant, unit_id) WHERE (unit_id IS NOT NULL);

CREATE INDEX app_record_versions_retention ON public.app_record_versions USING btree (tenant, app, created_at);

CREATE INDEX app_schedule_runs_event_retention ON public.app_schedule_runs USING btree (event_id);

CREATE INDEX app_schedules_due ON public.app_schedules USING btree (next_run);

CREATE INDEX app_surface_grant_expiry ON public.app_surface_grants USING btree (tenant, app, expires_at);

CREATE INDEX app_webhook_receipts_event_retention ON public.app_webhook_receipts USING btree (event_id);

CREATE INDEX approved_reviews ON public.product_reviews USING btree (tenant, product_id, created_at DESC) WHERE approved;

CREATE INDEX b2b_approval_inbox ON public.b2b_approvals USING btree (tenant, unit_id, state, created_at DESC);

CREATE INDEX b2b_budget_usage ON public.b2b_budget_allocations USING btree (tenant, unit_id, period_start, currency) WHERE (NOT released);

CREATE INDEX b2b_customer_membership ON public.b2b_members USING btree (tenant, customer_id, unit_id);

CREATE INDEX b2b_lists_unit ON public.b2b_lists USING btree (tenant, unit_id, id);

CREATE INDEX b2b_quotes_buyer ON public.b2b_quotes USING btree (tenant, unit_id, buyer_id, created_at DESC);

CREATE INDEX behavior_expiry ON public.session_signal_events USING btree (expires_at) WHERE (purpose = 'analytics'::text);

CREATE INDEX behavior_journey ON public.session_signal_events USING btree (tenant, session, created_at DESC) WHERE (purpose = 'analytics'::text);

CREATE INDEX behavior_window ON public.session_signal_events USING btree (tenant, purpose, created_at DESC) WHERE (purpose = 'analytics'::text);

CREATE INDEX bulk_exports_runnable ON public.bulk_exports USING btree (updated_at) WHERE (state = ANY (ARRAY['queued'::text, 'running'::text]));

CREATE INDEX business_model_agreements_model_page ON public.business_model_agreements USING btree (tenant, model_id, created_at DESC, agreement_id DESC);

CREATE INDEX business_model_agreements_page ON public.business_model_agreements USING btree (tenant, created_at DESC, agreement_id DESC);

CREATE INDEX capacity_allocations_cart ON public.capacity_allocations USING btree (tenant, cart_id) WHERE ((cart_id IS NOT NULL) AND (state <> 'released'::text));

CREATE INDEX capacity_allocations_expiry ON public.capacity_allocations USING btree (expires_at) WHERE ((order_id IS NULL) AND (state <> 'released'::text));

CREATE INDEX capacity_allocations_lookup ON public.capacity_allocations USING btree (tenant, resource_key, state, starts_at, ends_at);

CREATE INDEX capacity_allocations_open ON public.capacity_allocations USING btree (tenant, resource_key, ends_at, starts_at) INCLUDE (id, quantity, order_id, expires_at) WHERE (state <> 'released'::text);

CREATE INDEX capacity_allocations_order ON public.capacity_allocations USING btree (tenant, order_id) WHERE (order_id IS NOT NULL);

CREATE INDEX capacity_allocations_page ON public.capacity_allocations USING btree (tenant, created_at DESC, id DESC);

CREATE INDEX capacity_allocations_visitor ON public.capacity_allocations USING btree (tenant, visitor) WHERE (visitor IS NOT NULL);

CREATE INDEX carts_completed_with_order ON public.carts USING btree (created_at) WHERE ((status = 'completed'::text) AND ((data -> 'order'::text) ? 'cart'::text));

CREATE INDEX carts_sales_channel_lookup ON public.carts USING btree (tenant, sales_channel_id);

CREATE INDEX catalog_import_rows_number ON public.catalog_import_rows USING btree (tenant, import_id, product_number, row_no);

CREATE INDEX catalog_import_rows_product ON public.catalog_import_rows USING btree (tenant, import_id, product_id, row_no);

CREATE INDEX catalog_import_rows_work ON public.catalog_import_rows USING btree (tenant, import_id, state, ((parent_id IS NOT NULL)), row_no);

CREATE INDEX catalog_imports_runnable ON public.catalog_imports USING btree (updated_at) WHERE (state = ANY (ARRAY['validating'::text, 'publishing'::text]));

CREATE INDEX categories_custom ON public.categories USING gin (custom jsonb_path_ops) WHERE (custom IS NOT NULL);

CREATE INDEX category_children ON public.categories USING btree (tenant, parent_id, "position", id);

CREATE INDEX category_name_search ON public.categories USING gin (lower((jsonb_path_query_array(data, '$."translations".*."name"'::jsonpath))::text) public.gin_trgm_ops);

CREATE INDEX category_products ON public.product_categories USING btree (tenant, category_id, product_id);

CREATE INDEX channel_metrics_hourly_time ON public.channel_metrics_hourly USING btree (hour);

CREATE INDEX channel_previews_expiry ON public.channel_previews USING btree (expires_at);

CREATE INDEX chat_history ON public.chat_messages USING btree (tenant, conversation_id, id);

CREATE INDEX checkout_handoff_expiry ON public.checkout_handoffs USING btree (expires_at);

CREATE INDEX cognitive_chunk_keyset ON public.knowledge_chunks USING btree (tenant, (((document_id || ':'::text) || "position")));

CREATE INDEX connector_changes_scope ON public.connector_changes USING btree (tenant, app, seq);

CREATE INDEX connector_job_claim ON public.connector_jobs USING btree (app, available, tenant) WHERE (state = 'queued'::text);

CREATE INDEX connector_job_leases ON public.connector_jobs USING btree (lease_until) WHERE (state = 'running'::text);

CREATE INDEX connector_stripe_accounts_channel ON public.connector_stripe_accounts USING btree (tenant, environment, channel, updated_at);

CREATE INDEX connector_stripe_events_received ON public.connector_stripe_events USING btree (received_at);

CREATE INDEX connector_stripe_instruments_method ON public.connector_stripe_instruments USING btree (environment, account_id, payment_method_id);

CREATE INDEX consumer_requests_scope ON public.consumer_requests USING btree (tenant, created_at DESC, id);

CREATE INDEX conversations_actor ON public.conversations USING btree (tenant, owner_id, created_at DESC);

CREATE INDEX currency_price_work ON public.currency_price_jobs USING btree (created_at) WHERE (state = 'queued'::text);

CREATE INDEX custom_types_resource ON public.custom_types USING gin (resources);

CREATE INDEX customer_addresses_owner ON public.customer_addresses USING btree (tenant, email, id);

CREATE INDEX customer_directory_text ON public.customers USING gin (lower(((((email || ' '::text) || COALESCE((profile ->> 'name'::text), ''::text)) || ' '::text) || COALESCE(company, ''::text))) public.gin_trgm_ops);

CREATE INDEX customer_order_lookup ON public.carts USING btree (tenant, ((data ->> 'email'::text)), id);

CREATE INDEX customer_sessions_expiry ON public.customer_sessions USING btree (expires_at);

CREATE INDEX customers_custom ON public.customers USING gin (custom jsonb_path_ops) WHERE (custom IS NOT NULL);

CREATE INDEX customers_identity_lookup ON public.customers USING gin (lower(((((((((email || ' '::text) || COALESCE((profile ->> 'name'::text), ''::text)) || ' '::text) || COALESCE((profile ->> 'firstName'::text), ''::text)) || ' '::text) || COALESCE((profile ->> 'lastName'::text), ''::text)) || ' '::text) || COALESCE(customer_number, ''::text))) public.gin_trgm_ops);

CREATE INDEX customers_sales_channel_lookup ON public.customers USING btree (tenant, sales_channel_id);

CREATE INDEX developer_builds_library ON public.developer_builds USING btree (tenant, archived, created_at DESC);

CREATE INDEX developer_jobs_waiting_idx ON public.developer_jobs USING btree (created_at, id) WHERE (state = ANY (ARRAY['queued'::text, 'running'::text]));

CREATE INDEX developer_reviews_build_idx ON public.developer_reviews USING btree (tenant, build_id);

CREATE INDEX developer_reviews_latest_idx ON public.developer_reviews USING btree (tenant, build_digest, role, created_at DESC, id DESC);

CREATE INDEX embedding_generations_pending ON public.embedding_generations USING btree (model, tenant) WHERE (phase <> 'complete'::text);

CREATE INDEX embedding_jobs_diagnostics ON public.embedding_jobs USING btree (tenant, error_code) WHERE (error_code IS NOT NULL);

CREATE INDEX embedding_jobs_ready ON public.embedding_jobs USING btree (available_at, tenant) WHERE (attempts < 8);

CREATE INDEX embedding_jobs_tenant_ready ON public.embedding_jobs USING btree (tenant, available_at) WHERE (attempts < 8);

CREATE INDEX entity_history_lookup ON public.entity_history USING btree (tenant, entity, entity_id, id DESC);

CREATE INDEX environments_live ON public.shop_environments USING btree (live_tenant);

CREATE INDEX failed_builds_recent ON public.failed_builds USING btree (tenant, created_at DESC);

CREATE INDEX flow_jobs_event_retention ON public.flow_jobs USING btree (event_id);

CREATE INDEX flow_jobs_expired_lease ON public.flow_jobs USING btree (lease_until) WHERE (state = 'running'::text);

CREATE INDEX flow_jobs_ready ON public.flow_jobs USING btree (available_at, event_id) WHERE (state = 'queued'::text);

CREATE INDEX flow_jobs_tenant_recent ON public.flow_jobs USING btree (tenant, event_id DESC, id);

CREATE INDEX glass_browser_audits_latest_idx ON public.glass_browser_audits USING btree (tenant, artifact_digest, created_at DESC, id DESC);

CREATE INDEX glass_browser_audits_run_idx ON public.glass_browser_audits USING btree (tenant, build_run_id);

CREATE INDEX glass_build_runs_quality_idx ON public.glass_build_runs USING btree (created_at, id) WHERE (step_cursor = ANY (ARRAY['awaiting_build'::text, 'awaiting_browser_qa'::text]));

CREATE INDEX hosted_frontends_app ON public.hosted_frontends USING btree (tenant, app_id) WHERE (app_id IS NOT NULL);

CREATE INDEX hosted_frontends_tenant ON public.hosted_frontends USING btree (tenant);

CREATE INDEX integration_app_active ON public.integration_keys USING btree (tenant, app_id, expires_at) WHERE (app_id IS NOT NULL);

CREATE INDEX integration_keys_identity ON public.integration_keys USING btree (user_id, tenant);

CREATE INDEX intelligence_assignments_time ON public.intelligence_assignments USING btree (tenant, experiment_id, created_at);

CREATE INDEX intelligence_experiment_goal ON public.intelligence_experiments USING btree (tenant, goal_id) WHERE (goal_id IS NOT NULL);

CREATE INDEX intelligence_experiment_watch ON public.intelligence_experiments USING btree (watch_until) WHERE (watch_until IS NOT NULL);

CREATE INDEX intelligence_live_payment_cart ON public.payment_attempts USING btree (tenant, order_id) WHERE ((environment = 'live'::text) AND (state = ANY (ARRAY['captured'::text, 'captured_late'::text, 'refunded'::text])));

CREATE INDEX kernel_agreement_names_agreement ON public.kernel_agreement_names USING btree (tenant, agreement_id);

CREATE INDEX kernel_agreement_names_order ON public.kernel_agreement_names USING btree (tenant, name) INCLUDE (model_id) WHERE (rank <= 1);

CREATE INDEX kernel_agreements_model_idx ON public.kernel_agreements USING btree (tenant, model_lock_id);

CREATE INDEX kernel_allocations_active_idx ON public.kernel_allocations USING btree (tenant, pool_id, state, expires_at);

CREATE INDEX kernel_attestations_obligation_idx ON public.kernel_attestations USING btree (tenant, agreement_id, obligation_id);

CREATE INDEX kernel_billing_schedule_turn_idx ON public.kernel_billing_schedule USING btree (tenant, available_at);

CREATE INDEX kernel_ledger_entries_transaction_idx ON public.kernel_ledger_entries USING btree (tenant, transaction_id);

CREATE INDEX kernel_ledger_transactions_agreement_idx ON public.kernel_ledger_transactions USING btree (tenant, agreement_id);

CREATE INDEX kernel_mandate_approvals_action_idx ON public.kernel_mandate_approvals USING btree (tenant, mandate_id, action_digest);

CREATE INDEX kernel_mandate_approvals_open_idx ON public.kernel_mandate_approvals USING btree (tenant, expires_at) WHERE (consumed_at IS NULL);

CREATE INDEX kernel_mandate_spend_period ON public.kernel_mandate_spend USING btree (tenant, mandate_id, recorded_at);

CREATE INDEX kernel_mandate_spend_subject ON public.kernel_mandate_spend USING btree (tenant, subject);

CREATE INDEX kernel_obligations_deadline_idx ON public.kernel_obligations USING btree (tenant, due_at) WHERE ((state = 'ready'::text) AND (due_at IS NOT NULL) AND (overdue_at IS NULL));

CREATE INDEX kernel_outbox_effects_open ON public.kernel_outbox_effects USING btree (updated_at) WHERE (state = ANY (ARRAY['dispatched'::text, 'awaiting_reconciliation'::text, 'unknown'::text]));

CREATE INDEX kernel_state_events_agreement_idx ON public.kernel_state_events USING btree (tenant, agreement_id, entity_kind, entity_id) WHERE (agreement_id IS NOT NULL);

CREATE INDEX kernel_state_events_entity_idx ON public.kernel_state_events USING btree (tenant, entity_kind, entity_id, seq);

CREATE INDEX knowledge_chunk_lexemes_source ON public.knowledge_chunk_lexemes USING btree (tenant, document_id, "position");

CREATE INDEX knowledge_chunk_search ON public.knowledge_chunks USING gin (to_tsvector('simple'::regconfig, text));

CREATE INDEX knowledge_chunks_language ON public.knowledge_chunks USING btree (tenant, document_id, locale);

CREATE INDEX knowledge_claim_lookup ON public.knowledge_relations USING btree (tenant, source_id, state) WHERE (kind = 'CLAIMS'::text);

CREATE INDEX knowledge_confirmed_query_text ON public.knowledge_relations USING gin (lower((data ->> 'text'::text)) public.gin_trgm_ops) WHERE ((kind = 'CLAIMS'::text) AND (state = 'confirmed'::text));

CREATE INDEX knowledge_confirmed_query_type ON public.knowledge_relations USING btree (tenant, target_kind, confidence) WHERE ((kind = 'CLAIMS'::text) AND (state = 'confirmed'::text));

CREATE INDEX knowledge_documents_domain ON public.knowledge_documents USING btree (tenant, domain, archived);

CREATE INDEX knowledge_documents_workspace ON public.knowledge_documents USING btree (tenant, archived, id);

CREATE INDEX knowledge_index_deltas_tenant ON public.knowledge_index_deltas USING btree (tenant, id);

CREATE INDEX knowledge_index_error_deltas_tenant ON public.knowledge_index_error_deltas USING btree (tenant, id);

CREATE INDEX knowledge_product_lexemes_source ON public.knowledge_product_lexemes USING btree (tenant, product_id);

CREATE INDEX knowledge_receipts_event_retention ON public.knowledge_receipts USING btree (event_id);

CREATE INDEX knowledge_relations_target ON public.knowledge_relations USING btree (tenant, kind, target_id);

CREATE INDEX knowledge_serves_target ON public.knowledge_relations USING btree (tenant, target_id, source_id) WHERE (kind = 'SERVES'::text);

CREATE INDEX live_sessions ON public.user_sessions USING btree (user_id, expires_at);

CREATE INDEX media_jobs_queue ON public.media_jobs USING btree (created_at) WHERE (state = 'queued'::text);

CREATE INDEX membership_tenant ON public.memberships USING btree (tenant, user_id) WHERE active;

CREATE INDEX merchant_mfa_challenge_expiry ON public.merchant_mfa_challenges USING btree (expires_at);

CREATE INDEX oauth_tokens_client ON public.oauth_tokens USING btree (tenant, client_id);

CREATE INDEX oauth_tokens_expiry ON public.oauth_tokens USING btree (expires_at);

CREATE INDEX observed_pairs_event_retention ON public.observed_pairs USING btree (last_event);

CREATE INDEX onx_deliveries_open ON public.onx_deliveries USING btree (tenant, partner_id, event_id) WHERE (state <> 'acknowledged'::text);

CREATE INDEX order_activity_scope ON public.order_activity USING btree (tenant, order_id, id);

CREATE INDEX order_chronological_page ON public.orders USING btree (tenant, created_at DESC, id DESC);

CREATE INDEX order_customer_rule_history ON public.orders USING btree (tenant, (((data -> 'orderCustomer'::text) ->> 'customerId'::text)), created_at);

CREATE INDEX order_entitlements_holder_idx ON public.order_entitlements USING btree (tenant, holder_id);

CREATE INDEX order_entitlements_order ON public.order_entitlements USING btree (tenant, order_id);

CREATE INDEX order_entitlements_page ON public.order_entitlements USING btree (tenant, created_at DESC, id DESC);

CREATE INDEX order_entitlements_state_page ON public.order_entitlements USING btree (tenant, state, created_at DESC, id DESC);

CREATE INDEX order_guest_contact_text ON public.orders USING gin (lower(((((COALESCE(((data -> 'orderCustomer'::text) ->> 'email'::text), ''::text) || ' '::text) || COALESCE(((
CASE
    WHEN (jsonb_typeof((data -> 'billingAddress'::text)) = 'object'::text) THEN (data -> 'billingAddress'::text)
    ELSE '{}'::jsonb
END || (data -> 'orderCustomer'::text)) ->> 'name'::text), ''::text)) || ' '::text) || COALESCE(((data -> 'billingAddress'::text) ->> 'company'::text), ''::text))) public.gin_trgm_ops) WHERE (((data -> 'orderCustomer'::text) ->> 'guest'::text) = 'true'::text);

CREATE INDEX order_receipts_scope ON public.order_receipts USING btree (tenant, order_id, created_at);

CREATE INDEX order_rentals_order ON public.order_rentals USING btree (tenant, order_id);

CREATE INDEX order_rentals_page ON public.order_rentals USING btree (tenant, created_at DESC, id DESC);

CREATE INDEX order_rentals_state_page ON public.order_rentals USING btree (tenant, state, created_at DESC, id DESC);

CREATE INDEX order_search_text ON public.orders USING gin (lower(((((((((((COALESCE((data ->> 'orderNumber'::text), ''::text) || ' '::text) || COALESCE(((data -> 'orderCustomer'::text) ->> 'email'::text), ''::text)) || ' '::text) || COALESCE(((data -> 'orderCustomer'::text) ->> 'name'::text), ''::text)) || ' '::text) || COALESCE(((data -> 'orderCustomer'::text) ->> 'firstName'::text), ''::text)) || ' '::text) || COALESCE(((data -> 'orderCustomer'::text) ->> 'lastName'::text), ''::text)) || ' '::text) || COALESCE(((data -> 'billingAddress'::text) ->> 'name'::text), ''::text))) public.gin_trgm_ops);

CREATE INDEX order_settlement_repayments_against ON public.order_settlement_repayments USING btree (tenant, set_off_against, party_id) WHERE (set_off_against IS NOT NULL);

CREATE INDEX order_settlement_repayments_split ON public.order_settlement_repayments USING btree (tenant, order_id, party_id, recorded_at DESC);

CREATE INDEX order_settlement_splits_owed ON public.order_settlement_splits USING btree (tenant, created_at, order_id) WHERE jsonb_path_exists(owed_back, '$.*?(@ > 0)'::jsonpath);

CREATE INDEX order_settlement_splits_page ON public.order_settlement_splits USING btree (tenant, created_at DESC, order_id DESC);

CREATE INDEX order_settlement_splits_party ON public.order_settlement_splits USING gin (shares jsonb_path_ops);

CREATE INDEX order_state_page ON public.orders USING btree (tenant, ((data ->> 'state'::text)), created_at DESC, id DESC);

CREATE INDEX order_total_deltas_pending ON public.order_total_deltas USING btree (tenant, id);

CREATE INDEX order_without_email ON public.orders USING btree (tenant, id) WHERE (((data -> 'orderCustomer'::text) ->> 'email'::text) IS NULL);

CREATE INDEX orders_custom ON public.orders USING gin (custom jsonb_path_ops) WHERE (custom IS NOT NULL);

CREATE INDEX orders_customer_id ON public.orders USING btree (tenant, (((data -> 'orderCustomer'::text) ->> 'customerId'::text)), created_at DESC);

CREATE INDEX orders_guest_contact ON public.orders USING btree (tenant, (((data -> 'orderCustomer'::text) ->> 'email'::text)), created_at DESC, id DESC) WHERE (((data -> 'orderCustomer'::text) ->> 'guest'::text) = 'true'::text);

CREATE INDEX outbox_checkpoint_ready ON public.outbox_checkpoints USING btree (subscriber, served_order, tenant);

CREATE INDEX outbox_metadata_expiry ON public.outbox USING btree (delivered_at, id) WHERE (payload_retired_at IS NOT NULL);

CREATE INDEX outbox_pending ON public.outbox USING btree (id) WHERE (delivered_at IS NULL);

CREATE INDEX outbox_pending_apps ON public.outbox USING btree (tenant, id) WHERE ((delivered_at IS NULL) AND (payload_retired_at IS NULL) AND ((subscriber_mask & (2)::smallint) = 0));

CREATE INDEX outbox_pending_audit ON public.outbox USING btree (tenant, id) WHERE ((delivered_at IS NULL) AND (payload_retired_at IS NULL) AND ((subscriber_mask & (8)::smallint) = 0));

CREATE INDEX outbox_pending_cognition ON public.outbox USING btree (tenant, id) WHERE ((delivered_at IS NULL) AND (payload_retired_at IS NULL) AND ((subscriber_mask & (1)::smallint) = 0));

CREATE INDEX outbox_pending_flows ON public.outbox USING btree (tenant, id) WHERE ((delivered_at IS NULL) AND (payload_retired_at IS NULL) AND ((subscriber_mask & (4)::smallint) = 0));

CREATE INDEX outbox_ready ON public.outbox USING btree (available_at, id) WHERE ((delivered_at IS NULL) AND (dead_letter_at IS NULL));

CREATE INDEX outbox_retention ON public.outbox USING btree (delivered_at, id) WHERE ((payload_retired_at IS NULL) AND (delivered_at IS NOT NULL));

CREATE INDEX outbox_tenant_dispatch_order ON public.outbox_tenant_dispatch USING btree (served_order, tenant);

CREATE INDEX outbox_tenant_ready ON public.outbox USING btree (tenant, id) WHERE ((delivered_at IS NULL) AND (dead_letter_at IS NULL));

CREATE INDEX page_media_recent ON public.page_media USING btree (tenant, created_at DESC);

CREATE INDEX pair_evidence_event_retention ON public.pair_evidence USING btree (event_id);

CREATE INDEX payment_consents_instrument ON public.payment_consents USING btree (tenant, instrument_id);

CREATE INDEX payment_disputes_attempt ON public.payment_disputes USING btree (tenant, attempt_id);

CREATE INDEX payment_disputes_open ON public.payment_disputes USING btree (tenant, evidence_due_by) WHERE (closed_at IS NULL);

CREATE INDEX payment_instruments_customer ON public.payment_instruments USING btree (tenant, customer_id, state, created_at);

CREATE INDEX payment_jobs_pending ON public.payment_jobs USING btree (available_at) WHERE (state = ANY (ARRAY['queued'::text, 'running'::text]));

CREATE INDEX payment_jobs_unclear ON public.payment_jobs USING btree (tenant, available_at) WHERE (state = 'uncertain'::text);

CREATE INDEX payment_risk_assessments_agent ON public.payment_risk_assessments USING btree (tenant, agent_key, created_at) WHERE (agent_key IS NOT NULL);

CREATE INDEX payment_risk_assessments_customer ON public.payment_risk_assessments USING btree (tenant, customer_key, created_at) WHERE (customer_key IS NOT NULL);

CREATE INDEX payment_risk_assessments_instrument ON public.payment_risk_assessments USING btree (tenant, instrument_key, created_at) WHERE (instrument_key IS NOT NULL);

CREATE INDEX payment_risk_assessments_open ON public.payment_risk_assessments USING btree (tenant, created_at) WHERE (review = 'open'::text);

CREATE INDEX payment_risk_assessments_recent ON public.payment_risk_assessments USING btree (tenant, created_at DESC);

CREATE INDEX payment_subscription_cycles_attempt ON public.payment_subscription_cycles USING btree (tenant, attempt_id);

CREATE INDEX payment_subscription_cycles_retry ON public.payment_subscription_cycles USING btree (next_retry_at) WHERE (status = 'retrying'::text);

CREATE INDEX payment_subscriptions_customer ON public.payment_subscriptions USING btree (tenant, customer_id, created_at);

CREATE INDEX payment_subscriptions_due ON public.payment_subscriptions USING btree (current_period_end) WHERE (status = ANY (ARRAY['trialing'::text, 'active'::text, 'paused'::text]));

CREATE INDEX payment_terminal_readers_channel ON public.payment_terminal_readers USING btree (tenant, channel) WHERE (removed_at IS NULL);

CREATE INDEX platform_audit_time ON public.platform_audit USING btree (created_at DESC, id DESC);

CREATE INDEX platform_orders_window ON public.orders USING btree (created_at, tenant);

CREATE INDEX privacy_consent_log_scope ON public.privacy_consent_log USING btree (tenant, cart_id, created_at DESC);

CREATE INDEX privacy_consents_source ON public.privacy_consents USING btree (tenant, source_cart_id, channel_id) WHERE (source_cart_id IS NOT NULL);

CREATE INDEX product_admin_name ON public.products USING gin (lower(name) public.gin_trgm_ops);

CREATE INDEX product_admin_number ON public.products USING gin (lower(product_number) public.gin_trgm_ops);

CREATE INDEX product_admin_translation_name ON public.product_translations USING gin (lower(COALESCE(name, ''::text)) public.gin_trgm_ops);

CREATE INDEX product_assets_scope ON public.product_assets USING btree (tenant, product_id, kind);

CREATE INDEX product_category_page ON public.products USING btree (tenant, category, id) WHERE (parent_id IS NULL);

CREATE INDEX product_category_scope ON public.product_categories USING btree (tenant, product_id, category_id);

CREATE INDEX product_channel_hidden ON public.product_channel_visibility USING btree (tenant, channel_id, product_id) WHERE (NOT visible);

CREATE INDEX product_family ON public.products USING btree (tenant, parent_id);

CREATE INDEX product_feed_dirty_queue ON public.product_feed_dirty USING btree (queued_at);

CREATE INDEX product_feed_items_product ON public.product_feed_items USING btree (tenant, feed_id, product_id);

CREATE INDEX product_feed_items_seq ON public.product_feed_items USING btree (tenant, feed_id, seq);

CREATE INDEX product_feed_runs_recent ON public.product_feed_runs USING btree (tenant, feed_id, started_at DESC);

CREATE INDEX product_feeds_channel ON public.product_feeds USING btree (tenant, channel_id);

CREATE INDEX product_option_value_roots ON public.products USING btree (tenant, id) WHERE ((parent_id IS NULL) AND (extra ? 'optionValues'::text));

CREATE INDEX product_root_page ON public.products USING btree (tenant, id) WHERE (parent_id IS NULL);

CREATE INDEX product_search_substring ON public.products USING gin (lower(((name || ' '::text) || description)) public.gin_trgm_ops) WHERE (parent_id IS NULL);

CREATE INDEX product_variant_page ON public.products USING btree (tenant, parent_id, id) WHERE (parent_id IS NOT NULL);

CREATE INDEX products_custom ON public.products USING gin (custom jsonb_path_ops) WHERE (custom IS NOT NULL);

CREATE INDEX products_search ON public.products USING gin (to_tsvector('simple'::regconfig, ((name || ' '::text) || description)));

CREATE INDEX resource_lease_scope ON public.resource_leases USING btree (tenant, class, expires_at);

CREATE INDEX review_customer_rule_history ON public.product_reviews USING btree (tenant, session);

CREATE INDEX shared_capabilities_state_idx ON public.shared_capabilities USING btree (state, offered_at DESC, id);

CREATE INDEX shared_capability_reviews_latest_idx ON public.shared_capability_reviews USING btree (tenant, kind, digest, role, created_at DESC, id DESC);

CREATE INDEX shop_moves_due ON public.shop_moves USING btree (available_at) WHERE (state = ANY (ARRAY['freezing'::text, 'packing'::text, 'checking'::text, 'confirmed'::text, 'deleting'::text]));

CREATE INDEX storefront_listing_bestseller ON public.storefront_listing USING btree (tenant, chain_key, sales DESC, product_id);

CREATE INDEX storefront_listing_categories ON public.storefront_listing USING gin (category_ids);

CREATE INDEX storefront_listing_dirty_queue ON public.storefront_listing_dirty USING btree (queued_at);

CREATE INDEX storefront_listing_document ON public.storefront_listing USING gin (document);

CREATE INDEX storefront_listing_facets ON public.storefront_listing USING gin (facets);

CREATE INDEX storefront_listing_name ON public.storefront_listing USING btree (tenant, chain_key, name_sort, product_id);

CREATE INDEX storefront_listing_name_text ON public.storefront_listing USING gin (name_sort public.gin_trgm_ops);

CREATE INDEX storefront_listing_newest ON public.storefront_listing USING btree (tenant, chain_key, created_at DESC, product_id);

CREATE INDEX storefront_listing_options ON public.storefront_listing USING gin (option_text public.gin_trgm_ops) WHERE (option_text <> ''::text);

CREATE INDEX storefront_listing_price ON public.storefront_listing USING btree (tenant, chain_key, price_min, product_id);

CREATE INDEX storefront_listing_state_building ON public.storefront_listing_state USING btree (started_at) WHERE (status <> 'ready'::text);

CREATE INDEX storefront_listing_text ON public.storefront_listing USING gin (search_text public.gin_trgm_ops);

CREATE INDEX studio_views_owner ON public.studio_views USING btree (tenant, owner_id) WHERE (owner_id IS NOT NULL);

CREATE INDEX studio_views_private ON public.studio_views USING btree (tenant, private_to) WHERE (private_to IS NOT NULL);

CREATE INDEX studio_views_shared ON public.studio_views USING btree (tenant, shared_role) WHERE (shared_role IS NOT NULL);

CREATE INDEX tasks_actor_recent ON public.tasks USING btree (tenant, run_actor, created_at DESC);

CREATE INDEX tasks_run_claim ON public.tasks USING btree (run_updated, tenant, id) WHERE (run_state = ANY (ARRAY['queued'::text, 'running'::text]));

CREATE INDEX tasks_tenant_active_run ON public.tasks USING btree (tenant, run_state) WHERE (run_state = ANY (ARRAY['queued'::text, 'running'::text, 'uncertain'::text]));

CREATE INDEX tenant_exposure_date ON public.exposures USING btree (tenant, created_at);

CREATE INDEX tenant_recent_orders ON public.orders USING btree (tenant, created_at DESC, id);

CREATE INDEX translation_items_ready ON public.translation_items USING btree (tenant, job_id, product_id) WHERE (status = 'ready'::text);

CREATE INDEX translation_jobs_run ON public.translation_jobs USING btree (tenant, run_task) WHERE (run_task IS NOT NULL);

CREATE INDEX translation_jobs_work ON public.translation_jobs USING btree (created_at) WHERE (status = ANY (ARRAY['queued'::text, 'processing'::text]));

CREATE INDEX translation_search_substring ON public.product_translations USING gin (lower(((COALESCE(name, ''::text) || ' '::text) || COALESCE(description, ''::text))) public.gin_trgm_ops);

CREATE INDEX usage_measurements_period_idx ON public.usage_measurements USING btree (tenant, subscription_id, period_key);

CREATE INDEX usage_measurements_period_page ON public.usage_measurements USING btree (tenant, period_key DESC, subscription_id DESC);

CREATE INDEX usage_periods_subscription ON public.usage_periods USING btree (tenant, subscription_id, period_key);

CREATE INDEX webhook_deliveries_due ON public.webhook_deliveries USING btree (available_at) WHERE (state = ANY (ARRAY['queued'::text, 'running'::text]));

CREATE INDEX webhook_deliveries_log ON public.webhook_deliveries USING btree (tenant, subscription_id, event_id DESC);

CREATE POLICY app_record_named_version_scope ON public.app_record_named_versions USING ((tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))) WITH CHECK ((tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)));

CREATE POLICY app_record_version_scope ON public.app_record_versions USING ((tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))) WITH CHECK ((tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)));

CREATE POLICY authenticated_member ON public.merchant_users USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (EXISTS ( SELECT 1
   FROM public.memberships m
  WHERE ((m.user_id = merchant_users.id) AND (m.tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))))))) WITH CHECK (COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false));

CREATE POLICY authenticated_scope ON public.agent_gateway_settings AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.agent_identity_keys AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.agent_link_purchases AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.agent_links AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.agent_payment_approvals AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.agent_payment_policies AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.agent_payments AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.agent_signature_nonces AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.ai_price_budget AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.api_idempotency_keys AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.app_action_log AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.app_deliveries AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.app_evidence AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.app_export_cursors AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.app_jobs AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.app_models AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.app_packages AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.app_record_indexes AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.app_record_named_versions AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.app_record_references AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.app_record_versions AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.app_records AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.app_schedule_runs AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.app_schedules AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.app_schema_history AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.app_service_secrets AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.app_storage_usage AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.app_surface_grants AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.app_versions AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.app_webhook_receipts AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.automation_inputs AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.b2b_approvals AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.b2b_budget_allocations AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.b2b_catalog AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.b2b_companies AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.b2b_lists AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.b2b_members AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.b2b_quotes AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.b2b_units AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.bulk_export_chunks AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.bulk_exports AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.business_model_agreements AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.business_model_definitions AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.business_origins AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.capacity_allocations AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.capacity_pools AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.carts AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.catalog_import_rows AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.catalog_imports AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.categories AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.category_tree AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.channel_metrics AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.channel_metrics_hourly AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.channel_previews AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.chat_messages AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.checkout_handoffs AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.commerce_customer_groups AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.commerce_flows AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.commerce_overrides AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.commerce_promotions AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.commerce_rules AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.commerce_settings AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.commerce_write_authority AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.company_logos AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.company_overrides AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.consumer_request_reviews AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.consumer_requests AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.conversations AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.currency_price_jobs AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.custom_types AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.customer_addresses AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.customer_sessions AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.customers AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.developer_builds AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.developer_drafts AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.developer_jobs AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.developer_modules AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.developer_reviews AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.embedding_generations AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.embedding_jobs AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.embedding_turns AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.entity_history AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.experiences AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.exposures AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.extensions AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.failed_builds AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.flow_jobs AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.glass_audit_screenshots AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.glass_browser_audits AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.glass_build_runs AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.glass_deployments AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.glass_experience_artifacts AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.hosted_frontends AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.integration_keys AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.intelligence_assignments AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.intelligence_experiments AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.intelligence_goals AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.inventory_reservations AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.kernel_agreement_acts AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.kernel_agreement_names AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.kernel_agreement_terms AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.kernel_agreements AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.kernel_allocations AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.kernel_amendments AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.kernel_attestations AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.kernel_billing_schedule AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.kernel_evaluator_registry AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.kernel_ledger_accounts AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.kernel_ledger_entries AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.kernel_ledger_transactions AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.kernel_mandate_approvals AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.kernel_mandate_spend AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.kernel_mandates AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.kernel_meter_readings AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.kernel_model_locks AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.kernel_obligation_edges AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.kernel_obligations AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.kernel_offers AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.kernel_outbox_effects AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.kernel_principals AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.kernel_quotes AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.kernel_resource_pools AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.kernel_state_events AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.knowledge_chunk_lexemes AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.knowledge_chunks AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.knowledge_documents AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.knowledge_hypotheses AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.knowledge_index_deltas AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.knowledge_index_error_deltas AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.knowledge_index_status AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.knowledge_nodes AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.knowledge_product_lexemes AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.knowledge_projections AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.knowledge_receipts AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.knowledge_relation_history AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.knowledge_relations AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.legal_acceptances AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.media_jobs AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.memberships AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.merchant_handoffs AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.merchant_mfa_challenges AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.oauth_clients AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.oauth_tokens AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.observed_pairs AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.onx_deliveries AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.onx_partners AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.onx_receipts AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.order_activity AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.order_daily_totals AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.order_downloads AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.order_entitlements AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.order_inventory_reservations AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.order_product_sales AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.order_projection_state AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.order_receipts AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.order_rentals AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.order_settlement_repayments AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.order_settlement_splits AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.order_state_machines AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.order_total_deltas AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.order_totals AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.order_transition_requests AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.orders AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.outbox AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.outbox_checkpoints AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.outbox_subscriber_failures AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.outbox_tenant_dispatch AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.page_media AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.pair_evidence AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.payment_attempts AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.payment_consents AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.payment_disputes AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.payment_inbox AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.payment_instruments AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.payment_jobs AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.payment_provider_accounts AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.payment_receipt_claims AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.payment_refunds AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.payment_risk_assessments AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.payment_risk_policies AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.payment_subscription_cycles AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.payment_subscription_plans AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.payment_subscriptions AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.payment_terminal_readers AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.personal_agents AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.platform_audit AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.platform_capacity_samples AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.policy AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.privacy_consent_log AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.privacy_consents AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.private_preferences AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.product_assets AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.product_categories AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.product_channel_visibility AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.product_feed_dirty AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.product_feed_items AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.product_feed_products AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.product_feed_runs AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.product_feed_suggestions AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.product_feeds AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.product_review_stats AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.product_reviews AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.product_translations AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.products AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.projections AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.promotion_uses AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.receipt_counters AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.receipt_settings AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.release_manifests AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.release_unit_values AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.resource_leases AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.sales_channels AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.sandbox_clocks AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.semantic_products AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.session_signal_events AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.session_signals AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.shared_capabilities AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.shared_capability_reviews AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.shared_capability_uses AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.shop_environments AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.shop_move_parts AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.shop_moves AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.simulated_bookings AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.simulated_members AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.storefront_listing AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.storefront_listing_dirty AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.storefront_listing_names AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.storefront_listing_sales AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.storefront_listing_state AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.studio_views AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR ((tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))) AND ((private_to IS NULL) OR (private_to = ( SELECT (public.veyndo_scope_guard() ->> 'personalActor'::text))))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR ((tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))) AND ((private_to IS NULL) OR (private_to = ( SELECT (public.veyndo_scope_guard() ->> 'personalActor'::text)))))));

CREATE POLICY authenticated_scope ON public.studio_workspace_versions AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR ((tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))) AND (user_id = ( SELECT (public.veyndo_scope_guard() ->> 'personalActor'::text)))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR ((tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))) AND (user_id = ( SELECT (public.veyndo_scope_guard() ->> 'personalActor'::text))))));

CREATE POLICY authenticated_scope ON public.studio_workspaces AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR ((tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))) AND (user_id = ( SELECT (public.veyndo_scope_guard() ->> 'personalActor'::text)))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR ((tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))) AND (user_id = ( SELECT (public.veyndo_scope_guard() ->> 'personalActor'::text))))));

CREATE POLICY authenticated_scope ON public.tasks AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.tenant_ai_usage AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.tenant_rate_limits AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.tenant_resource_limits AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.translation_items AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.translation_jobs AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.usage_measurements AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.usage_period_ratings AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.usage_periods AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.user_invites AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.vector_index_queue AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.webhook_deliveries AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.webhook_subscriptions AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.workspace_roles AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_tenant ON public.tenants USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (id = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK (COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false));

CREATE POLICY channel_preview_tenant ON public.channel_previews USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = current_setting('rac.tenant'::text, true)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = current_setting('rac.tenant'::text, true))));

CREATE POLICY connector_scope ON public.connector_changes USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY connector_scope ON public.connector_config USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY connector_scope ON public.connector_jobs USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY connector_scope ON public.connector_limits USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY connector_scope ON public.connector_oauth USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY connector_scope ON public.connector_sources USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY connector_scope ON public.connector_stripe_accounts USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY connector_scope ON public.connector_stripe_events USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY connector_scope ON public.connector_stripe_instruments USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY connector_scope ON public.connector_stripe_intents USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY connector_scope ON public.connector_stripe_operations USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.agent_gateway_settings USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.agent_identity_keys USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.agent_link_purchases USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.agent_links USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.agent_payment_approvals USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.agent_payment_policies USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.agent_payments USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.agent_signature_nonces USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.ai_price_budget USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.api_idempotency_keys USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.app_deliveries USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.app_evidence USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.app_export_cursors USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.app_models USING (((tenant = current_setting('rac.tenant'::text, true)) OR (current_setting('rac.system'::text, true) = 'on'::text))) WITH CHECK (((tenant = current_setting('rac.tenant'::text, true)) OR (current_setting('rac.system'::text, true) = 'on'::text)));

CREATE POLICY core_tenant_scope ON public.app_packages USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.app_record_indexes USING (((tenant = current_setting('rac.tenant'::text, true)) OR (current_setting('rac.system'::text, true) = 'on'::text))) WITH CHECK (((tenant = current_setting('rac.tenant'::text, true)) OR (current_setting('rac.system'::text, true) = 'on'::text)));

CREATE POLICY core_tenant_scope ON public.app_record_references USING (((tenant = current_setting('rac.tenant'::text, true)) OR (current_setting('rac.system'::text, true) = 'on'::text))) WITH CHECK (((tenant = current_setting('rac.tenant'::text, true)) OR (current_setting('rac.system'::text, true) = 'on'::text)));

CREATE POLICY core_tenant_scope ON public.app_records USING (((tenant = current_setting('rac.tenant'::text, true)) OR (current_setting('rac.system'::text, true) = 'on'::text))) WITH CHECK (((tenant = current_setting('rac.tenant'::text, true)) OR (current_setting('rac.system'::text, true) = 'on'::text)));

CREATE POLICY core_tenant_scope ON public.app_schedule_runs USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.app_schedules USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.app_versions USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.app_webhook_receipts USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.automation_inputs USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.b2b_approvals USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.b2b_budget_allocations USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.b2b_catalog USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.b2b_companies USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.b2b_lists USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.b2b_members USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.b2b_quotes USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.b2b_units USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.bulk_export_chunks USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.bulk_exports USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.business_model_agreements USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.business_model_definitions USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.business_origins USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.capacity_allocations USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.capacity_pools USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.carts USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.catalog_import_rows USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.catalog_imports USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.categories USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.category_tree USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.channel_metrics USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.channel_metrics_hourly USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.chat_messages USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.checkout_handoffs USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.commerce_customer_groups USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.commerce_flows USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.commerce_overrides USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.commerce_promotions USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.commerce_rules USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.commerce_settings USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.commerce_write_authority USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.company_logos USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.company_overrides USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.consumer_request_reviews USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.consumer_requests USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.conversations USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.custom_types USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.customer_addresses USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.customer_sessions USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.customers USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.developer_builds USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.developer_jobs USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.developer_modules USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.developer_reviews USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.embedding_generations USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.embedding_jobs USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.embedding_turns USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.entity_history USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.experiences USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.exposures USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.extensions USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.failed_builds USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.flow_jobs USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.glass_audit_screenshots USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.glass_browser_audits USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.glass_build_runs USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.glass_deployments USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.glass_experience_artifacts USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.hosted_frontends USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.integration_keys USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.intelligence_assignments USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.intelligence_experiments USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.intelligence_goals USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.inventory_reservations USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.kernel_agreement_acts USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.kernel_agreement_names USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.kernel_agreement_terms USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.kernel_agreements USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.kernel_allocations USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.kernel_amendments USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.kernel_attestations USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.kernel_billing_schedule USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.kernel_evaluator_registry USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.kernel_ledger_accounts USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.kernel_ledger_entries USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.kernel_ledger_transactions USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.kernel_mandate_approvals USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.kernel_mandate_spend USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.kernel_mandates USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.kernel_meter_readings USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.kernel_model_locks USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.kernel_obligation_edges USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.kernel_obligations USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.kernel_offers USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.kernel_outbox_effects USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.kernel_principals USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.kernel_quotes USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.kernel_resource_pools USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.kernel_state_events USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.knowledge_chunk_lexemes USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.knowledge_chunks USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.knowledge_documents USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.knowledge_hypotheses USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.knowledge_index_deltas USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.knowledge_index_error_deltas USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.knowledge_index_status USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.knowledge_nodes USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.knowledge_product_lexemes USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.knowledge_projections USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.knowledge_receipts USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.knowledge_relation_history USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.knowledge_relations USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.legal_acceptances USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.media_jobs USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.memberships USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.merchant_handoffs USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.merchant_mfa_challenges USING ((current_setting('rac.system'::text, true) = 'on'::text)) WITH CHECK ((current_setting('rac.system'::text, true) = 'on'::text));

CREATE POLICY core_tenant_scope ON public.oauth_clients USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.oauth_tokens USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.observed_pairs USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.order_activity USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.order_daily_totals USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.order_downloads USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.order_entitlements USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.order_inventory_reservations USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.order_product_sales USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.order_projection_state USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.order_receipts USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.order_rentals USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.order_settlement_repayments USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.order_settlement_splits USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.order_state_machines USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.order_total_deltas USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.order_totals USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.order_transition_requests USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.orders USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.outbox USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.outbox_checkpoints USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.outbox_subscriber_failures USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.outbox_tenant_dispatch USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.page_media USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.pair_evidence USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.payment_attempts USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.payment_consents USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.payment_disputes USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.payment_inbox USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.payment_instruments USING (((tenant = current_setting('rac.tenant'::text, true)) OR (current_setting('rac.system'::text, true) = 'on'::text))) WITH CHECK (((tenant = current_setting('rac.tenant'::text, true)) OR (current_setting('rac.system'::text, true) = 'on'::text)));

CREATE POLICY core_tenant_scope ON public.payment_jobs USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.payment_provider_accounts USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.payment_receipt_claims USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.payment_refunds USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.payment_risk_assessments USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.payment_risk_policies USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.payment_subscription_cycles USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.payment_subscription_plans USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.payment_subscriptions USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.payment_terminal_readers USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.personal_agents USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.platform_audit USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.platform_capacity_samples USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK ((current_setting('rac.system'::text, true) = 'on'::text));

CREATE POLICY core_tenant_scope ON public.policy USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.privacy_consent_log USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.privacy_consents USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.private_preferences USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.product_assets USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.product_categories USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.product_channel_visibility USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.product_feed_dirty USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.product_feed_items USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.product_feed_products USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.product_feed_runs USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.product_feed_suggestions USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.product_feeds USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.product_review_stats USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.product_reviews USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.product_translations USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.products USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.projections USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.promotion_uses USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.receipt_counters USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.receipt_settings USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.release_manifests USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.release_unit_values USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.resource_leases USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.sales_channels USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.sandbox_clocks USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.semantic_products USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.session_signal_events USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.session_signals USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.shared_capabilities USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.shared_capability_reviews USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.shared_capability_uses USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.shop_environments USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.shop_move_parts USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.shop_moves USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.simulated_bookings USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.simulated_members USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.storefront_listing USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.storefront_listing_dirty USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.storefront_listing_names USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.storefront_listing_sales USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.storefront_listing_state USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.studio_views USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.tasks USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.tenant_ai_usage USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.tenant_rate_limits USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK ((current_setting('rac.system'::text, true) = 'on'::text));

CREATE POLICY core_tenant_scope ON public.tenant_resource_limits USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK ((current_setting('rac.system'::text, true) = 'on'::text));

CREATE POLICY core_tenant_scope ON public.translation_items USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.translation_jobs USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.usage_measurements USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.usage_period_ratings USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.usage_periods USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.user_invites USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.vector_index_queue USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.webhook_deliveries USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.webhook_subscriptions USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.workspace_roles USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY currency_price_scope ON public.currency_price_jobs USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY identity_system ON public.merchant_mfa USING ((current_setting('rac.system'::text, true) = 'on'::text)) WITH CHECK ((current_setting('rac.system'::text, true) = 'on'::text));

CREATE POLICY managed_write_delete ON public.app_models AS RESTRICTIVE FOR DELETE USING (COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false));

CREATE POLICY managed_write_delete ON public.app_record_indexes AS RESTRICTIVE FOR DELETE USING ((pg_trigger_depth() > 0));

CREATE POLICY managed_write_delete ON public.app_record_references AS RESTRICTIVE FOR DELETE USING ((pg_trigger_depth() > 0));

CREATE POLICY managed_write_insert ON public.app_models AS RESTRICTIVE FOR INSERT WITH CHECK (COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false));

CREATE POLICY managed_write_insert ON public.app_record_indexes AS RESTRICTIVE FOR INSERT WITH CHECK ((pg_trigger_depth() > 0));

CREATE POLICY managed_write_insert ON public.app_record_references AS RESTRICTIVE FOR INSERT WITH CHECK ((pg_trigger_depth() > 0));

CREATE POLICY managed_write_update ON public.app_models AS RESTRICTIVE FOR UPDATE USING (COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false)) WITH CHECK (COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false));

CREATE POLICY managed_write_update ON public.app_record_indexes AS RESTRICTIVE FOR UPDATE USING ((pg_trigger_depth() > 0)) WITH CHECK ((pg_trigger_depth() > 0));

CREATE POLICY managed_write_update ON public.app_record_references AS RESTRICTIVE FOR UPDATE USING ((pg_trigger_depth() > 0)) WITH CHECK ((pg_trigger_depth() > 0));

CREATE POLICY onx_delivery_scope ON public.onx_deliveries USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY onx_partner_scope ON public.onx_partners USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY onx_receipt_scope ON public.onx_receipts USING ((tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))) WITH CHECK ((tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)));

CREATE POLICY personal_workspace ON public.studio_workspaces USING (((tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)) AND (user_id = NULLIF(current_setting('rac.actor'::text, true), ''::text)))) WITH CHECK (((tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)) AND (user_id = NULLIF(current_setting('rac.actor'::text, true), ''::text))));

CREATE POLICY personal_workspace_version ON public.studio_workspace_versions USING (((tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)) AND (user_id = NULLIF(current_setting('rac.actor'::text, true), ''::text)))) WITH CHECK (((tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)) AND (user_id = NULLIF(current_setting('rac.actor'::text, true), ''::text))));

CREATE POLICY shop_registry_owner ON public.tenants FOR SELECT USING ((CURRENT_USER = ( SELECT pg_get_userbyid(c.relowner) AS pg_get_userbyid
   FROM pg_class c
  WHERE (c.oid = ('public.tenants'::regclass)::oid))));

CREATE POLICY tenant_scope ON public.app_action_log USING (((tenant = current_setting('rac.tenant'::text, true)) OR (current_setting('rac.system'::text, true) = 'on'::text))) WITH CHECK (((tenant = current_setting('rac.tenant'::text, true)) OR (current_setting('rac.system'::text, true) = 'on'::text)));

CREATE POLICY tenant_scope ON public.app_jobs USING ((tenant = current_setting('rac.tenant'::text, true))) WITH CHECK ((tenant = current_setting('rac.tenant'::text, true)));

CREATE POLICY tenant_scope ON public.app_schema_history USING ((tenant = current_setting('rac.tenant'::text, true))) WITH CHECK ((tenant = current_setting('rac.tenant'::text, true)));

CREATE POLICY tenant_scope ON public.app_service_secrets USING (((tenant = current_setting('rac.tenant'::text, true)) OR (current_setting('rac.system'::text, true) = 'on'::text))) WITH CHECK (((tenant = current_setting('rac.tenant'::text, true)) OR (current_setting('rac.system'::text, true) = 'on'::text)));

CREATE POLICY tenant_scope ON public.app_storage_usage USING (((tenant = current_setting('rac.tenant'::text, true)) OR (current_setting('rac.system'::text, true) = 'on'::text))) WITH CHECK (((tenant = current_setting('rac.tenant'::text, true)) OR (current_setting('rac.system'::text, true) = 'on'::text)));

CREATE POLICY tenant_scope ON public.app_surface_grants USING (((tenant = current_setting('rac.tenant'::text, true)) OR (current_setting('rac.system'::text, true) = 'on'::text))) WITH CHECK (((tenant = current_setting('rac.tenant'::text, true)) OR (current_setting('rac.system'::text, true) = 'on'::text)));

CREATE POLICY tenant_scope ON public.developer_drafts USING (((tenant = current_setting('rac.tenant'::text, true)) OR (current_setting('rac.system'::text, true) = 'on'::text))) WITH CHECK (((tenant = current_setting('rac.tenant'::text, true)) OR (current_setting('rac.system'::text, true) = 'on'::text)));

CREATE SCHEMA veyndo_authority;

CREATE SEQUENCE public.app_action_log_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;

CREATE SEQUENCE public.chat_messages_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;

CREATE SEQUENCE public.entity_history_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;

CREATE SEQUENCE public.order_activity_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;

CREATE SEQUENCE public.order_product_sales_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;

CREATE SEQUENCE public.order_total_deltas_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;

CREATE SEQUENCE public.outbox_dispatch_sequence
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;

CREATE SEQUENCE public.outbox_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;

CREATE SEQUENCE public.platform_audit_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;

CREATE SEQUENCE public.product_feed_item_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;

CREATE TABLE public.agent_gateway_settings (
    tenant text NOT NULL,
    linking boolean DEFAULT false NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    updated_by text,
    updated_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE public.agent_identity_keys (
    tenant text NOT NULL,
    scheme text NOT NULL,
    key_id text NOT NULL,
    name text NOT NULL,
    jwk jsonb NOT NULL,
    active boolean DEFAULT true NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_by text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT agent_identity_keys_check CHECK ((((char_length(key_id) >= 1) AND (char_length(key_id) <= 200)) AND ((char_length(name) >= 1) AND (char_length(name) <= 120)) AND (jsonb_typeof(jwk) = 'object'::text))),
    CONSTRAINT agent_identity_keys_scheme_check CHECK ((scheme = ANY (ARRAY['visa_tap'::text, 'web_bot_auth'::text, 'ap2_platform'::text])))
);

CREATE TABLE public.agent_link_purchases (
    tenant text NOT NULL,
    id text NOT NULL,
    link_id text NOT NULL,
    cart_id text NOT NULL,
    cart_revision bigint NOT NULL,
    amount_minor bigint NOT NULL,
    currency text NOT NULL,
    status text NOT NULL,
    reason text,
    summary jsonb DEFAULT '[]'::jsonb NOT NULL,
    order_id text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    decided_at timestamp with time zone,
    CONSTRAINT agent_link_purchases_amount_check CHECK ((amount_minor >= 0)),
    CONSTRAINT agent_link_purchases_bounded_check CHECK (((COALESCE(char_length(reason), 0) <= 80) AND (jsonb_typeof(summary) = 'array'::text) AND (jsonb_array_length(summary) <= 50))),
    CONSTRAINT agent_link_purchases_currency_check CHECK ((currency ~ '^[A-Z]{3}$'::text)),
    CONSTRAINT agent_link_purchases_status_check CHECK ((status = ANY (ARRAY['awaiting_approval'::text, 'approved'::text, 'declined'::text, 'reserved'::text, 'placed'::text, 'released'::text])))
);

CREATE TABLE public.agent_links (
    tenant text NOT NULL,
    id text NOT NULL,
    agent_id text NOT NULL,
    customer_id text,
    status text DEFAULT 'requested'::text NOT NULL,
    requested_scopes text[] NOT NULL,
    scopes text[] DEFAULT '{}'::text[] NOT NULL,
    redirect_uri text NOT NULL,
    client_state text,
    code_challenge text NOT NULL,
    code_digest text,
    code_expires_at timestamp with time zone,
    access_digest text,
    access_expires_at timestamp with time zone,
    refresh_digest text,
    session_digest text,
    order_limit_minor bigint,
    period text DEFAULT 'month'::text NOT NULL,
    period_limit_minor bigint,
    currency text,
    approval_mode text DEFAULT 'always'::text NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    request_expires_at timestamp with time zone NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    linked_at timestamp with time zone,
    last_used_at timestamp with time zone,
    revoked_at timestamp with time zone,
    CONSTRAINT agent_links_amount_check CHECK (((COALESCE(order_limit_minor, (0)::bigint) >= 0) AND (COALESCE(period_limit_minor, (0)::bigint) >= 0))),
    CONSTRAINT agent_links_bounded_check CHECK (((char_length(redirect_uri) <= 512) AND (COALESCE(char_length(client_state), 0) <= 512) AND ((char_length(code_challenge) >= 43) AND (char_length(code_challenge) <= 128)) AND (cardinality(requested_scopes) <= 8) AND (cardinality(scopes) <= 8))),
    CONSTRAINT agent_links_currency_check CHECK (((currency IS NULL) OR (currency ~ '^[A-Z]{3}$'::text))),
    CONSTRAINT agent_links_customer_check CHECK (((status = 'requested'::text) OR (customer_id IS NOT NULL))),
    CONSTRAINT agent_links_mode_check CHECK ((approval_mode = ANY (ARRAY['always'::text, 'over_limit'::text, 'never'::text]))),
    CONSTRAINT agent_links_period_check CHECK ((period = ANY (ARRAY['day'::text, 'week'::text, 'month'::text]))),
    CONSTRAINT agent_links_status_check CHECK ((status = ANY (ARRAY['requested'::text, 'active'::text, 'revoked'::text])))
);

CREATE TABLE public.agent_payment_approvals (
    tenant text NOT NULL,
    id text NOT NULL,
    cart_id text NOT NULL,
    cart_revision bigint NOT NULL,
    agent text NOT NULL,
    amount_minor bigint NOT NULL,
    currency text NOT NULL,
    reason text NOT NULL,
    state text DEFAULT 'pending'::text NOT NULL,
    requested_at timestamp with time zone DEFAULT now() NOT NULL,
    decided_by text,
    decided_at timestamp with time zone,
    CONSTRAINT agent_payment_approvals_amount_check CHECK ((amount_minor > 0)),
    CONSTRAINT agent_payment_approvals_bounded_check CHECK (((char_length(agent) <= 220) AND (char_length(reason) <= 80))),
    CONSTRAINT agent_payment_approvals_state_check CHECK ((state = ANY (ARRAY['pending'::text, 'approved'::text, 'denied'::text, 'used'::text])))
);

CREATE TABLE public.agent_payment_policies (
    tenant text NOT NULL,
    agent text NOT NULL,
    allowed boolean DEFAULT true NOT NULL,
    max_order_minor bigint,
    max_day_minor bigint,
    mandate_required boolean DEFAULT false NOT NULL,
    approval_threshold_minor bigint,
    blocked_categories jsonb DEFAULT '[]'::jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    updated_by text,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT agent_payment_policies_agent_check CHECK (((char_length(agent) >= 1) AND (char_length(agent) <= 220))),
    CONSTRAINT agent_payment_policies_amount_check CHECK (((COALESCE(max_order_minor, (0)::bigint) >= 0) AND (COALESCE(max_day_minor, (0)::bigint) >= 0) AND (COALESCE(approval_threshold_minor, (0)::bigint) >= 0))),
    CONSTRAINT agent_payment_policies_categories_check CHECK (((jsonb_typeof(blocked_categories) = 'array'::text) AND (jsonb_array_length(blocked_categories) <= 200)))
);

CREATE TABLE public.agent_payments (
    tenant text NOT NULL,
    id text NOT NULL,
    cart_id text NOT NULL,
    order_id text NOT NULL,
    attempt_id text,
    agent text NOT NULL,
    identity jsonb,
    protocol text NOT NULL,
    amount_minor bigint NOT NULL,
    currency text NOT NULL,
    credential_kind text,
    credential_scheme text,
    token_digest text,
    constraints jsonb,
    mandate_id text,
    mandates jsonb,
    approval_id text,
    state text DEFAULT 'bound'::text NOT NULL,
    refusal text,
    provider_ref text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT agent_payments_amount_check CHECK ((amount_minor > 0)),
    CONSTRAINT agent_payments_bounded_check CHECK (((char_length(agent) <= 220) AND (COALESCE(char_length(refusal), 0) <= 80) AND (COALESCE(char_length(provider_ref), 0) <= 200))),
    CONSTRAINT agent_payments_currency_check CHECK ((currency ~ '^[A-Z]{3}$'::text)),
    CONSTRAINT agent_payments_protocol_check CHECK ((protocol = ANY (ARRAY['acp'::text, 'ucp'::text, 'mcp'::text]))),
    CONSTRAINT agent_payments_state_check CHECK ((state = ANY (ARRAY['placed'::text, 'bound'::text, 'consumed'::text, 'refused'::text])))
);

CREATE TABLE public.agent_signature_nonces (
    tenant text NOT NULL,
    scheme text NOT NULL,
    key_id text NOT NULL,
    nonce text NOT NULL,
    expires_at timestamp with time zone NOT NULL,
    CONSTRAINT agent_signature_nonces_nonce_check CHECK (((char_length(nonce) >= 1) AND (char_length(nonce) <= 256)))
);

CREATE TABLE public.ai_price_budget (
    tenant text NOT NULL,
    day date NOT NULL,
    product_id text NOT NULL,
    baseline_minor bigint NOT NULL,
    currency text NOT NULL,
    task_id text NOT NULL,
    actor text NOT NULL,
    CONSTRAINT ai_price_budget_baseline_minor_check CHECK ((baseline_minor >= 0))
);

CREATE TABLE public.api_idempotency_keys (
    tenant text NOT NULL,
    scope text NOT NULL,
    key text NOT NULL,
    route text NOT NULL,
    fingerprint text NOT NULL,
    status integer,
    content_type text,
    response text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    expires_at timestamp with time zone DEFAULT (now() + '24:00:00'::interval) NOT NULL,
    CONSTRAINT api_idempotency_keys_key_check CHECK (((char_length(key) >= 1) AND (char_length(key) <= 200))),
    CONSTRAINT api_idempotency_keys_response_check CHECK (((status IS NULL) = (response IS NULL))),
    CONSTRAINT api_idempotency_keys_status_check CHECK (((status IS NULL) OR ((status >= 200) AND (status <= 499))))
);

CREATE TABLE public.app_action_log (
    id bigint NOT NULL,
    tenant text NOT NULL,
    app text NOT NULL,
    action text NOT NULL,
    actor text NOT NULL,
    status integer NOT NULL,
    duration_ms bigint NOT NULL,
    input_digest text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE public.app_deliveries (
    tenant text NOT NULL,
    app text NOT NULL,
    event_id bigint NOT NULL,
    state text DEFAULT 'queued'::text NOT NULL,
    attempts integer DEFAULT 0 NOT NULL,
    lease_until timestamp with time zone,
    available_at timestamp with time zone DEFAULT now() NOT NULL,
    error text,
    lease_token uuid,
    last_attempt_at timestamp with time zone
);

CREATE TABLE public.app_evidence (
    tenant text NOT NULL,
    app text NOT NULL,
    source_id text NOT NULL,
    kind text NOT NULL,
    title text NOT NULL,
    body text NOT NULL,
    source_url text NOT NULL,
    metadata jsonb DEFAULT '{}'::jsonb NOT NULL,
    digest text NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE public.app_export_cursors (
    tenant text NOT NULL,
    app text NOT NULL,
    cursor bigint DEFAULT 0 NOT NULL,
    last_poll timestamp with time zone DEFAULT '1970-01-01 00:00:00+00'::timestamp with time zone NOT NULL
);

CREATE TABLE public.app_jobs (
    tenant text NOT NULL,
    app text NOT NULL,
    id text NOT NULL,
    action text NOT NULL,
    actor text NOT NULL,
    permission text NOT NULL,
    package_digest text NOT NULL,
    request_key text NOT NULL,
    input_digest text NOT NULL,
    input jsonb NOT NULL,
    result jsonb,
    status text DEFAULT 'queued'::text NOT NULL,
    progress integer DEFAULT 0 NOT NULL,
    message jsonb DEFAULT '{}'::jsonb NOT NULL,
    lease text,
    lease_until timestamp with time zone,
    started_at timestamp with time zone,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    CONSTRAINT app_jobs_input_check CHECK ((octet_length((input)::text) <= 20000)),
    CONSTRAINT app_jobs_progress_check CHECK (((progress >= 0) AND (progress <= 100))),
    CONSTRAINT app_jobs_result_check CHECK (((result IS NULL) OR (octet_length((result)::text) <= 40000))),
    CONSTRAINT app_jobs_status_check CHECK ((status = ANY (ARRAY['queued'::text, 'running'::text, 'succeeded'::text, 'failed'::text, 'uncertain'::text, 'cancel_requested'::text, 'cancelled'::text])))
);

CREATE TABLE public.app_models (
    tenant text NOT NULL,
    app text NOT NULL,
    entity text NOT NULL,
    version text NOT NULL,
    definition jsonb NOT NULL
);

CREATE TABLE public.app_packages (
    tenant text NOT NULL,
    id text NOT NULL,
    version text NOT NULL,
    manifest jsonb NOT NULL,
    digest text NOT NULL,
    active boolean DEFAULT true NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    installed_at timestamp with time zone DEFAULT now() NOT NULL,
    contract jsonb
);

CREATE TABLE public.app_record_indexes (
    tenant text NOT NULL,
    app text NOT NULL,
    entity text NOT NULL,
    field text NOT NULL,
    record_id text NOT NULL,
    value jsonb NOT NULL,
    value_hash bytea GENERATED ALWAYS AS (sha256(jsonb_send(value))) STORED,
    is_unique boolean NOT NULL
);

CREATE TABLE public.app_record_named_versions (
    tenant text NOT NULL,
    app text NOT NULL,
    entity text NOT NULL,
    record_id text NOT NULL,
    revision bigint NOT NULL,
    label text NOT NULL,
    fields jsonb NOT NULL,
    read_scopes jsonb NOT NULL,
    actor text,
    source text NOT NULL,
    created_at timestamp with time zone NOT NULL,
    named_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT app_record_named_versions_label_check CHECK (((char_length(label) >= 1) AND (char_length(label) <= 80)))
);

CREATE TABLE public.app_record_references (
    tenant text NOT NULL,
    app text NOT NULL,
    entity text NOT NULL,
    record_id text NOT NULL,
    field text NOT NULL,
    "position" integer NOT NULL,
    target_entity text,
    target_id text,
    product_id text,
    customer_id text,
    order_id text,
    channel_id text,
    company_id text,
    unit_id text,
    asset_id text,
    CONSTRAINT app_record_references_check CHECK ((num_nonnulls(target_id, product_id, customer_id, order_id, channel_id, company_id, unit_id, asset_id) = 1)),
    CONSTRAINT app_record_references_check1 CHECK (((target_entity IS NULL) = (target_id IS NULL))),
    CONSTRAINT app_record_references_position_check CHECK ((("position" >= 1) AND ("position" <= 100)))
);

CREATE TABLE public.app_record_versions (
    tenant text NOT NULL,
    app text NOT NULL,
    entity text NOT NULL,
    record_id text NOT NULL,
    revision bigint NOT NULL,
    fields jsonb NOT NULL,
    read_scopes jsonb NOT NULL,
    actor text,
    source text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE public.app_records (
    tenant text NOT NULL,
    app text NOT NULL,
    entity text NOT NULL,
    id text NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    version text NOT NULL,
    fields jsonb NOT NULL,
    storage_rows bigint DEFAULT 1 NOT NULL,
    storage_bytes bigint DEFAULT 0 NOT NULL,
    CONSTRAINT app_records_fields_check CHECK ((jsonb_typeof(fields) = 'object'::text)),
    CONSTRAINT app_records_revision_check CHECK ((revision > 0))
);

CREATE TABLE public.app_schedule_runs (
    tenant text NOT NULL,
    app text NOT NULL,
    schedule text NOT NULL,
    due timestamp with time zone NOT NULL,
    event_id bigint NOT NULL
);

CREATE TABLE public.app_schedules (
    tenant text NOT NULL,
    app text NOT NULL,
    id text NOT NULL,
    definition jsonb NOT NULL,
    next_run timestamp with time zone NOT NULL
);

CREATE TABLE public.app_schema_history (
    tenant text NOT NULL,
    app text NOT NULL,
    to_version text NOT NULL,
    from_version text NOT NULL,
    old_manifest jsonb NOT NULL,
    records jsonb NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT app_schema_history_records_check CHECK ((octet_length((records)::text) <= 4194304))
);

CREATE TABLE public.app_service_secrets (
    tenant text NOT NULL,
    app text NOT NULL,
    kind text NOT NULL,
    ciphertext text NOT NULL,
    package_digest text NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    actor text NOT NULL,
    rotated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT app_service_secrets_kind_check CHECK ((kind = ANY (ARRAY['service'::text, 'webhook'::text, 'outbound'::text, 'settings'::text]))),
    CONSTRAINT app_service_secrets_package_digest_check CHECK ((package_digest ~ '^[a-f0-9]{64}$'::text))
);

CREATE TABLE public.app_storage_usage (
    tenant text NOT NULL,
    app text NOT NULL,
    rows bigint DEFAULT 0 NOT NULL,
    bytes bigint DEFAULT 0 NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT app_storage_usage_bytes_check CHECK (((bytes >= 0) AND (bytes <= 67108864))),
    CONSTRAINT app_storage_usage_rows_check CHECK (((rows >= 0) AND (rows <= 100000)))
);

CREATE TABLE public.app_surface_grants (
    tenant text NOT NULL,
    token_hash text NOT NULL,
    app text NOT NULL,
    surface text NOT NULL,
    actor_hash text NOT NULL,
    package_digest text NOT NULL,
    actions jsonb NOT NULL,
    context jsonb NOT NULL,
    expires_at timestamp with time zone NOT NULL
);

CREATE TABLE public.app_versions (
    tenant text NOT NULL,
    app text NOT NULL,
    version text NOT NULL,
    digest text NOT NULL,
    manifest jsonb NOT NULL,
    installed_at timestamp with time zone DEFAULT now() NOT NULL,
    contract jsonb
);

CREATE TABLE public.app_webhook_receipts (
    tenant text NOT NULL,
    app text NOT NULL,
    webhook text NOT NULL,
    request_key text NOT NULL,
    digest text NOT NULL,
    event_id bigint NOT NULL
);

CREATE TABLE public.auth_attempt_buckets (
    key text NOT NULL,
    window_at timestamp with time zone DEFAULT now() NOT NULL,
    attempts integer DEFAULT 0 NOT NULL,
    blocked_until timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE public.automation_inputs (
    tenant text NOT NULL,
    id text NOT NULL,
    data jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    CONSTRAINT automation_inputs_data_chk CHECK (((jsonb_typeof(data) = 'object'::text) AND (data ? 'kind'::text)))
);

CREATE TABLE public.b2b_approvals (
    tenant text NOT NULL,
    id text NOT NULL,
    unit_id text NOT NULL,
    buyer_id text NOT NULL,
    cart_id text NOT NULL,
    fingerprint text NOT NULL,
    data jsonb NOT NULL,
    state text DEFAULT 'pending'::text NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT b2b_approvals_revision_check CHECK ((revision > 0)),
    CONSTRAINT b2b_approvals_state_check CHECK ((state = ANY (ARRAY['pending'::text, 'approved'::text, 'rejected'::text, 'consumed'::text])))
);

CREATE TABLE public.b2b_budget_allocations (
    tenant text NOT NULL,
    order_id text NOT NULL,
    unit_id text NOT NULL,
    period_start date NOT NULL,
    currency text NOT NULL,
    amount_minor bigint NOT NULL,
    released boolean DEFAULT false NOT NULL,
    CONSTRAINT b2b_budget_allocations_amount_minor_check CHECK ((amount_minor >= 0))
);

CREATE TABLE public.b2b_catalog (
    tenant text NOT NULL,
    unit_id text NOT NULL,
    product_id text NOT NULL
);

CREATE TABLE public.b2b_companies (
    tenant text NOT NULL,
    id text NOT NULL,
    data jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT b2b_companies_revision_check CHECK ((revision > 0))
);

CREATE TABLE public.b2b_lists (
    tenant text NOT NULL,
    id text NOT NULL,
    unit_id text NOT NULL,
    owner_id text NOT NULL,
    data jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    CONSTRAINT b2b_lists_revision_check CHECK ((revision > 0))
);

CREATE TABLE public.b2b_members (
    tenant text NOT NULL,
    unit_id text NOT NULL,
    customer_id text NOT NULL,
    data jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    CONSTRAINT b2b_members_revision_check CHECK ((revision > 0))
);

CREATE TABLE public.b2b_quotes (
    tenant text NOT NULL,
    id text NOT NULL,
    unit_id text NOT NULL,
    buyer_id text NOT NULL,
    cart_id text NOT NULL,
    state text DEFAULT 'requested'::text NOT NULL,
    data jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT public.economic_now() NOT NULL,
    CONSTRAINT b2b_quotes_revision_check CHECK ((revision > 0)),
    CONSTRAINT b2b_quotes_state_check CHECK (((state = ANY (ARRAY['requested'::text, 'offered'::text, 'accepted'::text, 'ordered'::text, 'rejected'::text])) OR (state ~ '^a[0-9a-f]{8}_[a-z][a-z0-9_]{0,15}$'::text)))
);

CREATE TABLE public.b2b_units (
    tenant text NOT NULL,
    id text NOT NULL,
    company_id text NOT NULL,
    parent_id text,
    data jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    CONSTRAINT b2b_units_check CHECK ((parent_id IS DISTINCT FROM id)),
    CONSTRAINT b2b_units_revision_check CHECK ((revision > 0))
);

CREATE TABLE public.bulk_export_chunks (
    tenant text NOT NULL,
    export_id text NOT NULL,
    seq integer NOT NULL,
    rows integer NOT NULL,
    body text NOT NULL,
    CONSTRAINT bulk_export_chunks_rows_check CHECK ((rows >= 0)),
    CONSTRAINT bulk_export_chunks_seq_check CHECK ((seq >= 0))
);

CREATE TABLE public.bulk_exports (
    tenant text NOT NULL,
    id text NOT NULL,
    resource text NOT NULL,
    format text NOT NULL,
    state text DEFAULT 'queued'::text NOT NULL,
    actor text NOT NULL,
    filter jsonb DEFAULT '{}'::jsonb NOT NULL,
    cursor text,
    rows_written bigint DEFAULT 0 NOT NULL,
    chunks integer DEFAULT 0 NOT NULL,
    bytes bigint DEFAULT 0 NOT NULL,
    lease text,
    lease_until timestamp with time zone,
    error text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    finished_at timestamp with time zone,
    expires_at timestamp with time zone DEFAULT (now() + '7 days'::interval) NOT NULL,
    CONSTRAINT bulk_exports_counts_check CHECK (((rows_written >= 0) AND (chunks >= 0) AND (bytes >= 0))),
    CONSTRAINT bulk_exports_format_check CHECK ((format = ANY (ARRAY['ndjson'::text, 'csv'::text]))),
    CONSTRAINT bulk_exports_resource_check CHECK ((resource = ANY (ARRAY['products'::text, 'variants'::text, 'categories'::text, 'customers'::text, 'orders'::text]))),
    CONSTRAINT bulk_exports_state_check CHECK ((state = ANY (ARRAY['queued'::text, 'running'::text, 'completed'::text, 'failed'::text, 'cancelled'::text])))
);

CREATE TABLE public.business_model_agreements (
    tenant text NOT NULL,
    agreement_id text NOT NULL,
    model_id text NOT NULL,
    model_version text NOT NULL,
    compiled_digest text NOT NULL,
    providers jsonb DEFAULT '{}'::jsonb NOT NULL,
    obligations jsonb DEFAULT '[]'::jsonb NOT NULL,
    open_obligations bigint DEFAULT 0 NOT NULL,
    status text DEFAULT 'open'::text NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT public.economic_now() NOT NULL,
    CONSTRAINT business_model_agreements_open_check CHECK ((open_obligations >= 0)),
    CONSTRAINT business_model_agreements_status_check CHECK ((status = ANY (ARRAY['open'::text, 'settled'::text, 'cancelled'::text])))
);

CREATE TABLE public.business_model_definitions (
    tenant text NOT NULL,
    model_id text NOT NULL,
    version text NOT NULL,
    compiled_digest text NOT NULL,
    definition jsonb NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE public.business_origins (
    tenant text NOT NULL,
    publisher text NOT NULL,
    name text NOT NULL,
    version text NOT NULL,
    digest text NOT NULL,
    head text NOT NULL,
    signature jsonb NOT NULL,
    actor text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT business_origins_digest_check CHECK ((digest = encode(sha256(convert_to(head, 'UTF8'::name)), 'hex'::text)))
);

CREATE TABLE public.capacity_allocations (
    tenant text NOT NULL,
    id text NOT NULL,
    resource_key text NOT NULL,
    order_id text,
    starts_at bigint NOT NULL,
    ends_at bigint NOT NULL,
    quantity integer NOT NULL,
    state text NOT NULL,
    created_at timestamp with time zone DEFAULT public.economic_now() NOT NULL,
    cart_id text,
    visitor text,
    expires_at timestamp with time zone DEFAULT (public.economic_now() + '24:00:00'::interval),
    CONSTRAINT capacity_allocations_quantity_check CHECK ((quantity > 0)),
    CONSTRAINT capacity_allocations_state_check CHECK ((state = ANY (ARRAY['tentative'::text, 'committed'::text, 'consumed'::text, 'released'::text]))),
    CONSTRAINT capacity_allocations_window_check CHECK ((ends_at > starts_at))
);

CREATE TABLE public.capacity_pools (
    tenant text NOT NULL,
    resource_key text NOT NULL,
    total_capacity integer NOT NULL,
    unit text DEFAULT 'unit'::text NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT capacity_pools_capacity_check CHECK ((total_capacity > 0))
);

CREATE TABLE public.carts (
    id text NOT NULL,
    tenant text NOT NULL,
    token text NOT NULL,
    data jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    status text DEFAULT 'open'::text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    sales_channel_id text GENERATED ALWAYS AS (COALESCE((data ->> 'sales_channel'::text), 'default'::text)) STORED,
    custom jsonb
);

CREATE TABLE public.catalog_import_rows (
    tenant text NOT NULL,
    import_id text NOT NULL,
    row_no integer NOT NULL,
    product_id text,
    product_number text,
    parent_id text,
    payload jsonb NOT NULL,
    state text DEFAULT 'staged'::text NOT NULL,
    errors jsonb,
    CONSTRAINT catalog_import_rows_row_check CHECK ((row_no >= 0)),
    CONSTRAINT catalog_import_rows_state_check CHECK ((state = ANY (ARRAY['staged'::text, 'valid'::text, 'invalid'::text])))
);

CREATE TABLE public.catalog_imports (
    tenant text NOT NULL,
    id text NOT NULL,
    state text DEFAULT 'uploading'::text NOT NULL,
    source text,
    actor text,
    approved_by text,
    rows_total integer DEFAULT 0 NOT NULL,
    rows_valid integer DEFAULT 0 NOT NULL,
    rows_invalid integer DEFAULT 0 NOT NULL,
    rows_published integer DEFAULT 0 NOT NULL,
    reported_percent integer DEFAULT 0 NOT NULL,
    lease text,
    lease_until timestamp with time zone,
    error text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    finished_at timestamp with time zone,
    attempts integer DEFAULT 0 NOT NULL,
    CONSTRAINT catalog_imports_counts_check CHECK (((rows_total >= 0) AND (rows_valid >= 0) AND (rows_invalid >= 0) AND (rows_published >= 0))),
    CONSTRAINT catalog_imports_state_check CHECK ((state = ANY (ARRAY['uploading'::text, 'validating'::text, 'prepared'::text, 'publishing'::text, 'published'::text, 'failed'::text, 'cancelled'::text])))
);

CREATE TABLE public.categories (
    tenant text NOT NULL,
    id text NOT NULL,
    parent_id text,
    "position" integer DEFAULT 0 NOT NULL,
    data jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    custom jsonb,
    CONSTRAINT categories_check CHECK (((parent_id IS NULL) OR (parent_id <> id)))
);

CREATE TABLE public.category_tree (
    tenant text NOT NULL,
    id text NOT NULL,
    parent_id text,
    path text[] NOT NULL,
    depth integer NOT NULL,
    child_count integer DEFAULT 0 NOT NULL,
    active_child_count integer DEFAULT 0 NOT NULL,
    CONSTRAINT category_tree_depth_check CHECK ((depth = (cardinality(path) - 1)))
);

CREATE TABLE public.channel_metrics (
    tenant text NOT NULL,
    channel text NOT NULL,
    calls bigint DEFAULT 0 NOT NULL,
    failures bigint DEFAULT 0 NOT NULL,
    last_seen timestamp with time zone DEFAULT now() NOT NULL,
    total_ms bigint DEFAULT 0 NOT NULL,
    max_ms bigint DEFAULT 0 NOT NULL,
    timed_calls bigint DEFAULT 0 NOT NULL,
    response_counts jsonb DEFAULT '{}'::jsonb NOT NULL
);

CREATE TABLE public.channel_metrics_hourly (
    tenant text NOT NULL,
    channel text NOT NULL,
    hour timestamp with time zone NOT NULL,
    calls bigint DEFAULT 0 NOT NULL,
    failures bigint DEFAULT 0 NOT NULL,
    timed_calls bigint DEFAULT 0 NOT NULL,
    total_ms bigint DEFAULT 0 NOT NULL,
    max_ms bigint DEFAULT 0 NOT NULL,
    response_counts jsonb DEFAULT '{}'::jsonb NOT NULL
);

CREATE TABLE public.channel_previews (
    digest text NOT NULL,
    tenant text NOT NULL,
    channel text NOT NULL,
    session_digest text NOT NULL,
    channel_revision bigint NOT NULL,
    alias text,
    redeemed boolean DEFAULT false NOT NULL,
    expires_at timestamp with time zone NOT NULL
);

CREATE TABLE public.chat_messages (
    id bigint NOT NULL,
    tenant text NOT NULL,
    conversation_id text NOT NULL,
    role text NOT NULL,
    content text NOT NULL,
    data jsonb DEFAULT '{}'::jsonb NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT chat_messages_role_check CHECK ((role = ANY (ARRAY['user'::text, 'assistant'::text, 'system'::text])))
);

CREATE TABLE public.checkout_handoffs (
    digest text NOT NULL,
    tenant text NOT NULL,
    cart_id text NOT NULL,
    expires_at timestamp with time zone NOT NULL,
    recovery_digest text,
    recovery_origin text,
    recovery_expires_at timestamp with time zone,
    consumed_at timestamp with time zone
);

CREATE TABLE public.commerce_customer_groups (
    tenant text NOT NULL,
    id text NOT NULL,
    data jsonb DEFAULT '{}'::jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL
);

CREATE TABLE public.commerce_flows (
    tenant text NOT NULL,
    id text NOT NULL,
    data jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL
);

CREATE TABLE public.commerce_migrations (
    version text NOT NULL,
    checksum text NOT NULL,
    applied_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE public.commerce_overrides (
    tenant text NOT NULL,
    channel_id text NOT NULL,
    data jsonb DEFAULT '[]'::jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    cache_version uuid DEFAULT gen_random_uuid() NOT NULL,
    CONSTRAINT commerce_overrides_data_check CHECK ((jsonb_typeof(data) = 'array'::text))
);

CREATE TABLE public.commerce_promotions (
    tenant text NOT NULL,
    id text NOT NULL,
    data jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL
);

CREATE TABLE public.commerce_rules (
    tenant text NOT NULL,
    id text NOT NULL,
    name jsonb NOT NULL,
    condition jsonb NOT NULL,
    active boolean DEFAULT true NOT NULL,
    revision bigint DEFAULT 1 NOT NULL
);

CREATE TABLE public.commerce_settings (
    tenant text NOT NULL,
    data jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    cache_version uuid DEFAULT gen_random_uuid() NOT NULL
);

CREATE TABLE public.commerce_write_authority (
    tenant text NOT NULL,
    strict boolean NOT NULL,
    changed_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE public.company_logos (
    tenant text NOT NULL,
    id text NOT NULL,
    content bytea NOT NULL,
    digest text NOT NULL,
    mime text NOT NULL,
    width integer NOT NULL,
    height integer NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT company_logos_check CHECK ((((width >= 1) AND (width <= 4096)) AND ((height >= 1) AND (height <= 4096)))),
    CONSTRAINT company_logos_content_check CHECK (((octet_length(content) >= 1) AND (octet_length(content) <= 2097152))),
    CONSTRAINT company_logos_mime_check CHECK ((mime = 'image/png'::text))
);

CREATE TABLE public.company_overrides (
    tenant text NOT NULL,
    channel_id text NOT NULL,
    data jsonb DEFAULT '{}'::jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    CONSTRAINT company_overrides_data_check CHECK ((jsonb_typeof(data) = 'object'::text))
);

CREATE TABLE public.connector_changes (
    seq bigint NOT NULL,
    tenant text NOT NULL,
    app text NOT NULL,
    data bytea NOT NULL
);

CREATE TABLE public.connector_config (
    tenant text NOT NULL,
    app text NOT NULL,
    data bytea NOT NULL
);

CREATE TABLE public.connector_jobs (
    tenant text NOT NULL,
    app text NOT NULL,
    id text NOT NULL,
    fingerprint text NOT NULL,
    state text NOT NULL,
    payload bytea NOT NULL,
    result bytea,
    available timestamp with time zone DEFAULT now() NOT NULL,
    attempts integer DEFAULT 0 NOT NULL,
    lease_id uuid,
    lease_until timestamp with time zone,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT connector_jobs_state_check CHECK ((state = ANY (ARRAY['queued'::text, 'running'::text, 'completed'::text, 'failed'::text, 'uncertain'::text])))
);

CREATE TABLE public.connector_limits (
    tenant text NOT NULL,
    app text NOT NULL,
    day date DEFAULT CURRENT_DATE NOT NULL,
    enqueued bigint DEFAULT 0 NOT NULL,
    minute timestamp with time zone DEFAULT date_trunc('minute'::text, now()) NOT NULL,
    dispatched bigint DEFAULT 0 NOT NULL,
    last_started timestamp with time zone DEFAULT '1970-01-01 00:00:00+00'::timestamp with time zone NOT NULL
);

CREATE TABLE public.connector_oauth (
    digest text NOT NULL,
    tenant text NOT NULL,
    app text NOT NULL,
    data bytea NOT NULL,
    expires_at timestamp with time zone NOT NULL
);

CREATE TABLE public.connector_sources (
    tenant text NOT NULL,
    app text NOT NULL,
    id text NOT NULL,
    data bytea NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE public.connector_stripe_accounts (
    tenant text NOT NULL,
    environment text NOT NULL,
    ref text NOT NULL,
    channel text NOT NULL,
    account_id text,
    onboarding text NOT NULL,
    state text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT connector_stripe_accounts_onboarding_check CHECK ((onboarding = ANY (ARRAY['express'::text, 'standard'::text, 'oauth'::text]))),
    CONSTRAINT connector_stripe_accounts_state_check CHECK ((state = ANY (ARRAY['pending'::text, 'connected'::text, 'disconnected'::text])))
);

CREATE TABLE public.connector_stripe_events (
    tenant text NOT NULL,
    environment text NOT NULL,
    event_id text NOT NULL,
    type text NOT NULL,
    account_id text NOT NULL,
    outcome text,
    received_at timestamp with time zone DEFAULT now() NOT NULL,
    forwarded_at timestamp with time zone
);

CREATE TABLE public.connector_stripe_instruments (
    tenant text NOT NULL,
    environment text NOT NULL,
    reference text NOT NULL,
    account_id text NOT NULL,
    customer_id text NOT NULL,
    payment_method_id text NOT NULL,
    consent_id text NOT NULL,
    state text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT connector_stripe_instruments_state_check CHECK ((state = ANY (ARRAY['active'::text, 'revoked'::text])))
);

CREATE TABLE public.connector_stripe_intents (
    tenant text NOT NULL,
    environment text NOT NULL,
    attempt_id text NOT NULL,
    intent_id text NOT NULL,
    account_ref text NOT NULL,
    account_id text NOT NULL,
    adapter_version text NOT NULL,
    data jsonb DEFAULT '{}'::jsonb NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE public.connector_stripe_operations (
    tenant text NOT NULL,
    environment text NOT NULL,
    attempt_id text NOT NULL,
    kind text NOT NULL,
    request_key text NOT NULL,
    object_id text NOT NULL,
    amount_minor bigint NOT NULL,
    seq integer NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT connector_stripe_operations_amount_check CHECK ((amount_minor > 0)),
    CONSTRAINT connector_stripe_operations_kind_check CHECK ((kind = ANY (ARRAY['capture'::text, 'refund'::text])))
);

CREATE TABLE public.consumer_request_reviews (
    tenant text NOT NULL,
    request_id text NOT NULL,
    revision bigint NOT NULL,
    actor text NOT NULL,
    state text NOT NULL,
    note text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE public.consumer_requests (
    tenant text NOT NULL,
    id text NOT NULL,
    cart_id text NOT NULL,
    channel_id text NOT NULL,
    kind text NOT NULL,
    data jsonb NOT NULL,
    state text DEFAULT 'received'::text NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT consumer_requests_kind_check CHECK ((kind = ANY (ARRAY['withdrawal'::text, 'access'::text, 'erase'::text, 'correct'::text, 'portability'::text, 'objection'::text]))),
    CONSTRAINT consumer_requests_state_check CHECK ((state = ANY (ARRAY['received'::text, 'in_review'::text, 'completed'::text, 'declined'::text])))
);

CREATE TABLE public.conversations (
    tenant text NOT NULL,
    id text NOT NULL,
    title text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    turn_owner text,
    turn_until timestamp with time zone,
    owner_id text
);

CREATE TABLE public.currency_price_jobs (
    tenant text NOT NULL,
    id text NOT NULL,
    data jsonb NOT NULL,
    state text DEFAULT 'queued'::text NOT NULL,
    cursor text DEFAULT ''::text NOT NULL,
    ceiling text DEFAULT ''::text NOT NULL,
    processed bigint DEFAULT 0 NOT NULL,
    created_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT currency_price_jobs_state_check CHECK ((state = ANY (ARRAY['queued'::text, 'completed'::text, 'failed'::text])))
);

CREATE TABLE public.custom_types (
    tenant text NOT NULL,
    id text NOT NULL,
    resources text[] NOT NULL,
    definition jsonb NOT NULL,
    source text DEFAULT 'api'::text NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_by text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT custom_types_definition_check CHECK ((jsonb_typeof(definition) = 'object'::text)),
    CONSTRAINT custom_types_id_check CHECK ((id ~ '^[a-z][a-z0-9-]{0,62}$'::text)),
    CONSTRAINT custom_types_resources_check CHECK (((cardinality(resources) >= 1) AND (resources <@ ARRAY['product'::text, 'variant'::text, 'category'::text, 'customer'::text, 'cart'::text, 'line-item'::text, 'order'::text]))),
    CONSTRAINT custom_types_revision_check CHECK ((revision >= 1)),
    CONSTRAINT custom_types_source_check CHECK ((source = ANY (ARRAY['api'::text, 'studio'::text, 'mcp'::text])))
);

CREATE TABLE public.customer_addresses (
    tenant text NOT NULL,
    email text NOT NULL,
    id text NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    data jsonb NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE public.customer_sessions (
    digest text NOT NULL,
    tenant text NOT NULL,
    email text NOT NULL,
    expires_at timestamp with time zone DEFAULT (now() + '7 days'::interval) NOT NULL
);

CREATE TABLE public.customers (
    tenant text NOT NULL,
    email text NOT NULL,
    password_hash text NOT NULL,
    company text,
    group_name text DEFAULT 'consumer'::text NOT NULL,
    profile jsonb DEFAULT '{}'::jsonb NOT NULL,
    active boolean DEFAULT true NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    id text DEFAULT replace((gen_random_uuid())::text, '-'::text, ''::text) NOT NULL,
    customer_number text DEFAULT ('C-'::text || upper(substr(md5(((random())::text || (clock_timestamp())::text)), 1, 12))) NOT NULL,
    default_billing_address_id text,
    default_shipping_address_id text,
    sales_channel_id text DEFAULT 'default'::text NOT NULL,
    language_id text DEFAULT 'en-GB'::text NOT NULL,
    first_login timestamp with time zone,
    last_login timestamp with time zone,
    last_payment_method_id text,
    automation jsonb DEFAULT '{}'::jsonb NOT NULL,
    custom jsonb
);

CREATE TABLE public.developer_builds (
    id text NOT NULL,
    tenant text NOT NULL,
    environment text NOT NULL,
    app text NOT NULL,
    version text NOT NULL,
    digest text NOT NULL,
    manifest jsonb NOT NULL,
    prompt text NOT NULL,
    provider text NOT NULL,
    model text,
    summary jsonb NOT NULL,
    state text DEFAULT 'draft'::text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    archived boolean DEFAULT false NOT NULL,
    archived_at timestamp with time zone,
    origin text,
    parent_digest text,
    lineage jsonb,
    CONSTRAINT developer_builds_state_check CHECK ((state = ANY (ARRAY['draft'::text, 'staged'::text])))
);

CREATE TABLE public.developer_drafts (
    tenant text NOT NULL,
    actor_key text NOT NULL,
    id text NOT NULL,
    manifest jsonb NOT NULL,
    environment text,
    revision bigint DEFAULT 1 NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    lineage jsonb
);

CREATE TABLE public.developer_jobs (
    tenant text NOT NULL,
    id text NOT NULL,
    kind text NOT NULL,
    subject text NOT NULL,
    request jsonb NOT NULL,
    state text DEFAULT 'queued'::text NOT NULL,
    attempts integer DEFAULT 0 NOT NULL,
    lease_owner text,
    lease_until timestamp with time zone,
    result jsonb,
    error text,
    runner_id text,
    runner_signature text,
    created_by text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT developer_jobs_kind_check CHECK ((kind = ANY (ARRAY['hook_build'::text, 'interface_review'::text]))),
    CONSTRAINT developer_jobs_result_check CHECK (((state = 'done'::text) = (result IS NOT NULL))),
    CONSTRAINT developer_jobs_state_check CHECK ((state = ANY (ARRAY['queued'::text, 'running'::text, 'done'::text, 'failed'::text]))),
    CONSTRAINT developer_jobs_subject_check CHECK ((subject ~ '^[0-9a-f]{64}$'::text))
);

CREATE TABLE public.developer_modules (
    tenant text NOT NULL,
    module text NOT NULL,
    source_sha256 text NOT NULL,
    contract_digest text NOT NULL,
    descriptor jsonb NOT NULL,
    created_by text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT developer_modules_source_check CHECK ((source_sha256 ~ '^[0-9a-f]{64}$'::text))
);

CREATE TABLE public.developer_reviews (
    tenant text NOT NULL,
    id text NOT NULL,
    build_id text NOT NULL,
    build_digest text NOT NULL,
    app text NOT NULL,
    role text NOT NULL,
    outcome text NOT NULL,
    judged_by text NOT NULL,
    reviewer text NOT NULL,
    author text NOT NULL,
    instruction text NOT NULL,
    instruction_sha256 text NOT NULL,
    findings jsonb NOT NULL,
    evidence jsonb NOT NULL,
    requested_by text NOT NULL,
    created_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT developer_reviews_judge_check CHECK ((judged_by = ANY (ARRAY['rules'::text, 'browser'::text, 'model'::text]))),
    CONSTRAINT developer_reviews_outcome_check CHECK ((outcome = ANY (ARRAY['passed'::text, 'failed'::text, 'not_applicable'::text]))),
    CONSTRAINT developer_reviews_reviewer_check CHECK ((reviewer <> author)),
    CONSTRAINT developer_reviews_role_check CHECK ((role = ANY (ARRAY['architecture'::text, 'security'::text, 'behaviour'::text, 'interface'::text, 'economics'::text])))
);

CREATE TABLE public.embedding_generations (
    tenant text NOT NULL,
    model text NOT NULL,
    phase text DEFAULT 'product'::text NOT NULL,
    cursor text DEFAULT ''::text NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    model_revision bigint DEFAULT 0 NOT NULL,
    CONSTRAINT embedding_generations_model_check CHECK (((length(model) >= 1) AND (length(model) <= 256))),
    CONSTRAINT embedding_generations_model_revision_check CHECK ((model_revision >= 0)),
    CONSTRAINT embedding_generations_phase_check CHECK ((phase = ANY (ARRAY['product'::text, 'document'::text, 'complete'::text])))
);

CREATE TABLE public.embedding_jobs (
    tenant text NOT NULL,
    kind text NOT NULL,
    object_id text NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    attempts integer DEFAULT 0 NOT NULL,
    available_at timestamp with time zone DEFAULT now() NOT NULL,
    lease text,
    lease_until timestamp with time zone,
    error_code text,
    CONSTRAINT embedding_jobs_kind_check CHECK ((kind = ANY (ARRAY['product'::text, 'document'::text])))
);

CREATE TABLE public.embedding_turns (
    tenant text NOT NULL,
    claimed_at timestamp with time zone NOT NULL
);

CREATE TABLE public.entity_history (
    id bigint NOT NULL,
    tenant text NOT NULL,
    entity text NOT NULL,
    entity_id text NOT NULL,
    transaction_id bigint NOT NULL,
    actor text,
    source text DEFAULT 'system'::text NOT NULL,
    reason text,
    before_state jsonb,
    after_state jsonb,
    created_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    finalized boolean DEFAULT false NOT NULL,
    compact boolean DEFAULT false NOT NULL,
    before_patch jsonb,
    batch_id text
);

CREATE TABLE public.experiences (
    tenant text NOT NULL,
    data jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL
);

CREATE TABLE public.exposures (
    tenant text NOT NULL,
    session text NOT NULL,
    variant text NOT NULL,
    propensity double precision NOT NULL,
    rewarded boolean DEFAULT false NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    rewarded_order text
);

CREATE TABLE public.extensions (
    tenant text NOT NULL,
    wat text NOT NULL,
    digest text NOT NULL,
    revision bigint DEFAULT 1 NOT NULL
);

CREATE TABLE public.failed_builds (
    tenant text NOT NULL,
    id text NOT NULL,
    run_id text,
    app text,
    brief_digest text NOT NULL,
    status integer NOT NULL,
    kind text NOT NULL,
    pointer text,
    detail text,
    cost jsonb DEFAULT '{}'::jsonb NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT failed_builds_app_check CHECK ((app ~ '^[a-z][a-z0-9_]{0,31}$'::text)),
    CONSTRAINT failed_builds_cost_check CHECK ((jsonb_typeof(cost) = 'object'::text))
);

CREATE TABLE public.flow_jobs (
    id text NOT NULL,
    tenant text NOT NULL,
    flow text NOT NULL,
    event_id bigint NOT NULL,
    definition jsonb NOT NULL,
    state text DEFAULT 'queued'::text NOT NULL,
    lease_until timestamp with time zone,
    attempts integer DEFAULT 0 NOT NULL,
    result jsonb,
    error text,
    available_at timestamp with time zone DEFAULT now() NOT NULL,
    cursor text,
    execution jsonb DEFAULT '{}'::jsonb NOT NULL
);

CREATE TABLE public.flow_steps (
    job text NOT NULL,
    node text NOT NULL,
    state text DEFAULT 'running'::text NOT NULL,
    result jsonb,
    error text,
    started_at timestamp with time zone DEFAULT now() NOT NULL,
    finished_at timestamp with time zone
);

CREATE TABLE public.glass_audit_screenshots (
    tenant text NOT NULL,
    audit_id text NOT NULL,
    viewport text NOT NULL,
    sha256 text NOT NULL,
    width_px integer NOT NULL,
    height_px integer NOT NULL,
    image bytea NOT NULL,
    CONSTRAINT glass_audit_screenshots_sha256_check CHECK ((sha256 ~ '^[0-9a-f]{64}$'::text)),
    CONSTRAINT glass_audit_screenshots_size_check CHECK (((octet_length(image) >= 1) AND (octet_length(image) <= 4194304))),
    CONSTRAINT glass_audit_screenshots_viewport_check CHECK ((viewport = ANY (ARRAY['desktop'::text, 'tablet'::text, 'mobile'::text])))
);

CREATE TABLE public.glass_browser_audits (
    tenant text NOT NULL,
    id text NOT NULL,
    artifact_digest text NOT NULL,
    build_run_id text NOT NULL,
    passed boolean NOT NULL,
    report jsonb NOT NULL,
    payload_sha256 text NOT NULL,
    runner_signature text NOT NULL,
    runner_id text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT glass_browser_audits_payload_check CHECK ((payload_sha256 ~ '^[0-9a-f]{64}$'::text))
);

CREATE TABLE public.glass_build_runs (
    tenant text NOT NULL,
    id text NOT NULL,
    role text NOT NULL,
    state text DEFAULT 'queued'::text NOT NULL,
    step_cursor text DEFAULT 'planned'::text NOT NULL,
    lease_owner text,
    lease_until timestamp with time zone,
    model_lock_id text NOT NULL,
    model_lock_digest text NOT NULL,
    project_lock_digest text NOT NULL,
    contract_digest text NOT NULL,
    direction_id text NOT NULL,
    surface text NOT NULL,
    sandbox_driver text DEFAULT 'none'::text NOT NULL,
    checks jsonb DEFAULT '{}'::jsonb NOT NULL,
    candidate_digest text,
    error text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    attempts integer DEFAULT 0 NOT NULL,
    CONSTRAINT glass_build_runs_role_check CHECK ((role = ANY (ARRAY['builder'::text, 'operator'::text]))),
    CONSTRAINT glass_build_runs_state_check CHECK ((state = ANY (ARRAY['queued'::text, 'running'::text, 'verified'::text, 'failed'::text, 'cancelled'::text]))),
    CONSTRAINT glass_build_runs_surface_check CHECK ((surface = ANY (ARRAY['storefront'::text, 'admin'::text, 'embed'::text])))
);

CREATE TABLE public.glass_deployments (
    tenant text NOT NULL,
    surface text NOT NULL,
    active_digest text NOT NULL,
    previous_digest text,
    promoted_by text NOT NULL,
    promoted_at timestamp with time zone DEFAULT now() NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    CONSTRAINT glass_deployments_surface_check CHECK ((surface = ANY (ARRAY['storefront'::text, 'admin'::text, 'embed'::text])))
);

CREATE TABLE public.glass_experience_artifacts (
    tenant text NOT NULL,
    digest text NOT NULL,
    build_run_id text NOT NULL,
    project_lock_digest text NOT NULL,
    model_lock_digest text NOT NULL,
    contract_digest text NOT NULL,
    sdk_version text NOT NULL,
    surface text NOT NULL,
    direction_id text NOT NULL,
    locked_regions jsonb DEFAULT '{}'::jsonb NOT NULL,
    source_files jsonb DEFAULT '{}'::jsonb NOT NULL,
    sbom jsonb DEFAULT '{}'::jsonb NOT NULL,
    audit_report jsonb DEFAULT '{}'::jsonb NOT NULL,
    signature text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT glass_experience_artifacts_surface_check CHECK ((surface = ANY (ARRAY['storefront'::text, 'admin'::text, 'embed'::text])))
);

CREATE TABLE public.hosted_frontends (
    alias text NOT NULL,
    tenant text NOT NULL,
    channel text NOT NULL,
    origin text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    experience_alias text NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    app_id text
);

CREATE TABLE public.identity_inference_daily (
    email text NOT NULL,
    day date NOT NULL,
    calls integer NOT NULL
);

CREATE TABLE public.identity_nonces (
    digest text NOT NULL,
    expires_at timestamp with time zone NOT NULL
);

CREATE TABLE public.integration_keys (
    id text NOT NULL,
    tenant text NOT NULL,
    user_id text NOT NULL,
    digest text NOT NULL,
    name text NOT NULL,
    permissions jsonb NOT NULL,
    expires_at timestamp with time zone NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    app_id text,
    package_digest text,
    app_permissions jsonb DEFAULT '[]'::jsonb NOT NULL,
    agent_budget jsonb,
    agent_tokens_allocated bigint DEFAULT 0 NOT NULL,
    agent_cost_allocated bigint DEFAULT 0 NOT NULL,
    CONSTRAINT agent_budget_shape CHECK (((agent_budget IS NULL) OR ((jsonb_typeof(agent_budget) = 'object'::text) AND (agent_budget ?& ARRAY['provider'::text, 'model'::text, 'tokens'::text, 'costMicros'::text, 'pricePerMillionMicros'::text]) AND ((agent_budget ->> 'provider'::text) = ANY (ARRAY['openai'::text, 'anthropic'::text, 'ollama'::text])) AND (jsonb_typeof((agent_budget -> 'model'::text)) = 'string'::text) AND ((length((agent_budget ->> 'model'::text)) >= 1) AND (length((agent_budget ->> 'model'::text)) <= 128)) AND (jsonb_typeof((agent_budget -> 'tokens'::text)) = 'number'::text) AND (jsonb_typeof((agent_budget -> 'costMicros'::text)) = 'number'::text) AND (jsonb_typeof((agent_budget -> 'pricePerMillionMicros'::text)) = 'number'::text) AND ((((agent_budget ->> 'tokens'::text))::bigint >= 1) AND (((agent_budget ->> 'tokens'::text))::bigint <= '1000000000000'::bigint)) AND ((((agent_budget ->> 'costMicros'::text))::bigint >= 1) AND (((agent_budget ->> 'costMicros'::text))::bigint <= '1000000000000'::bigint)) AND ((((agent_budget ->> 'pricePerMillionMicros'::text))::bigint >= 1) AND (((agent_budget ->> 'pricePerMillionMicros'::text))::bigint <= '1000000000000'::bigint)) AND (app_id IS NULL)))),
    CONSTRAINT integration_app_digest CHECK ((((app_id IS NULL) AND (package_digest IS NULL)) OR ((app_id IS NOT NULL) AND (package_digest ~ '^[a-f0-9]{64}$'::text)))),
    CONSTRAINT integration_keys_agent_cost_allocated_check CHECK ((agent_cost_allocated >= 0)),
    CONSTRAINT integration_keys_agent_tokens_allocated_check CHECK ((agent_tokens_allocated >= 0)),
    CONSTRAINT integration_keys_app_permissions_check CHECK ((jsonb_typeof(app_permissions) = 'array'::text))
);

CREATE TABLE public.intelligence_assignments (
    tenant text NOT NULL,
    experiment_id text NOT NULL,
    cart_id text NOT NULL,
    arm integer NOT NULL,
    baseline double precision NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT intelligence_assignments_arm_check CHECK ((arm = ANY (ARRAY[0, 1]))),
    CONSTRAINT intelligence_assignments_baseline_check CHECK (((baseline >= (0)::double precision) AND (baseline <= (1)::double precision)))
);

CREATE TABLE public.intelligence_experiments (
    tenant text NOT NULL,
    id text NOT NULL,
    channel text NOT NULL,
    data jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    state text NOT NULL,
    withdrawn integer DEFAULT 0 NOT NULL,
    actor text NOT NULL,
    started_at timestamp with time zone,
    ends_at timestamp with time zone,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    final_report jsonb,
    goal_id text,
    course jsonb DEFAULT '{}'::jsonb NOT NULL,
    watch_until timestamp with time zone,
    CONSTRAINT intelligence_experiments_state_check CHECK ((state = ANY (ARRAY['draft'::text, 'running'::text, 'stopped'::text, 'completed'::text]))),
    CONSTRAINT intelligence_experiments_withdrawn_check CHECK ((withdrawn >= 0))
);

CREATE TABLE public.intelligence_goals (
    tenant text NOT NULL,
    id text NOT NULL,
    channel text NOT NULL,
    data jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    state text NOT NULL,
    mandate_id text NOT NULL,
    actor text NOT NULL,
    ends_at timestamp with time zone NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    closed_at timestamp with time zone,
    CONSTRAINT intelligence_goals_state_check CHECK ((state = ANY (ARRAY['open'::text, 'closed'::text])))
);

CREATE TABLE public.inventory_reservations (
    tenant text NOT NULL,
    attempt_id text NOT NULL,
    product_id text NOT NULL,
    quantity integer NOT NULL,
    released boolean DEFAULT false NOT NULL,
    CONSTRAINT inventory_reservations_quantity_check CHECK ((quantity > 0))
);

CREATE TABLE public.kernel_agreement_acts (
    tenant text NOT NULL,
    agreement_id text NOT NULL,
    verb text NOT NULL,
    reference text NOT NULL,
    principal_id text NOT NULL,
    person_ref text NOT NULL,
    acted_at timestamp with time zone DEFAULT public.economic_now() NOT NULL
);

CREATE TABLE public.kernel_agreement_names (
    tenant text NOT NULL,
    name text NOT NULL,
    agreement_id text NOT NULL,
    model_id text NOT NULL,
    rank smallint NOT NULL,
    CONSTRAINT kernel_agreement_names_rank_check CHECK (((rank >= 0) AND (rank <= 3)))
);

CREATE TABLE public.kernel_agreement_terms (
    tenant text NOT NULL,
    agreement_id text NOT NULL,
    terms_seq integer NOT NULL,
    amendment_id text NOT NULL,
    terms jsonb NOT NULL,
    effective_from timestamp with time zone DEFAULT public.economic_now() NOT NULL,
    created_at timestamp with time zone DEFAULT public.economic_now() NOT NULL,
    CONSTRAINT kernel_agreement_terms_seq_chk CHECK ((terms_seq > 0)),
    CONSTRAINT kernel_agreement_terms_terms_chk CHECK (((jsonb_typeof(terms) = 'object'::text) AND (terms ? 'positions'::text)))
);

CREATE TABLE public.kernel_agreements (
    tenant text NOT NULL,
    id text NOT NULL,
    quote_id text NOT NULL,
    offer_id text NOT NULL,
    offer_version integer NOT NULL,
    offer_digest text NOT NULL,
    model_lock_id text NOT NULL,
    model_lock_digest text NOT NULL,
    quote_digest text NOT NULL,
    pinned_provider_digests jsonb DEFAULT '{}'::jsonb NOT NULL,
    agreement_digest text NOT NULL,
    parties jsonb DEFAULT '[]'::jsonb NOT NULL,
    terms jsonb DEFAULT '{}'::jsonb NOT NULL,
    state text DEFAULT 'active'::text NOT NULL,
    idempotency_key text NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT public.economic_now() NOT NULL
);

CREATE TABLE public.kernel_allocations (
    tenant text NOT NULL,
    id text NOT NULL,
    pool_id text NOT NULL,
    holder_principal_id text NOT NULL,
    agreement_id text,
    state text NOT NULL,
    quantity bigint NOT NULL,
    slot_start timestamp with time zone,
    slot_end timestamp with time zone,
    idempotency_key text NOT NULL,
    expires_at timestamp with time zone,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT public.economic_now() NOT NULL,
    CONSTRAINT kernel_allocations_pos_qty CHECK ((quantity > 0)),
    CONSTRAINT kernel_allocations_slot_chk CHECK (((slot_end IS NULL) OR (slot_start IS NULL) OR (slot_end > slot_start))),
    CONSTRAINT kernel_allocations_state_chk CHECK ((state = ANY (ARRAY['held'::text, 'committed'::text, 'released'::text])))
);

CREATE TABLE public.kernel_amendments (
    tenant text NOT NULL,
    id text NOT NULL,
    agreement_id text NOT NULL,
    amendment_seq integer NOT NULL,
    delta_dag jsonb DEFAULT '{}'::jsonb NOT NULL,
    delta_ledger jsonb DEFAULT '{}'::jsonb NOT NULL,
    state text NOT NULL,
    proposer_principal_id text NOT NULL,
    approved_by_principal_id text,
    digest text NOT NULL,
    idempotency_key text NOT NULL,
    created_at timestamp with time zone DEFAULT public.economic_now() NOT NULL,
    proposer_party text,
    CONSTRAINT kernel_amendments_state_chk CHECK ((state = ANY (ARRAY['proposed'::text, 'accepted'::text, 'rejected'::text])))
);

CREATE TABLE public.kernel_attestations (
    tenant text NOT NULL,
    id text NOT NULL,
    agreement_id text NOT NULL,
    obligation_id text NOT NULL,
    attester_principal_id text NOT NULL,
    attestation_type text NOT NULL,
    proof_digest text NOT NULL,
    evidence jsonb DEFAULT '{}'::jsonb NOT NULL,
    idempotency_key text NOT NULL,
    created_at timestamp with time zone DEFAULT public.economic_now() NOT NULL,
    satisfies boolean DEFAULT true NOT NULL
);

CREATE TABLE public.kernel_billing_schedule (
    tenant text NOT NULL,
    agreement_id text NOT NULL,
    period_key text NOT NULL,
    close_at timestamp with time zone NOT NULL,
    available_at timestamp with time zone NOT NULL,
    attempts integer DEFAULT 0 NOT NULL,
    last_error text,
    CONSTRAINT kernel_billing_schedule_attempts_chk CHECK ((attempts >= 0))
);

CREATE TABLE public.kernel_evaluator_registry (
    tenant text NOT NULL,
    id text NOT NULL,
    port_id text NOT NULL,
    version text NOT NULL,
    runtime_kind text NOT NULL,
    artifact_digest text NOT NULL,
    unit_schema jsonb DEFAULT '{}'::jsonb NOT NULL,
    status text DEFAULT 'active'::text NOT NULL,
    metadata jsonb DEFAULT '{}'::jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT kernel_evaluator_runtime_chk CHECK ((runtime_kind = ANY (ARRAY['rust'::text, 'wasm'::text]))),
    CONSTRAINT kernel_evaluator_status_chk CHECK ((status = ANY (ARRAY['active'::text, 'retired'::text])))
);

CREATE TABLE public.kernel_ledger_accounts (
    tenant text NOT NULL,
    id text NOT NULL,
    agreement_id text,
    holder_ref text NOT NULL,
    account_kind text NOT NULL,
    unit text NOT NULL,
    balance_minor bigint DEFAULT 0 NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT public.economic_now() NOT NULL
);

CREATE TABLE public.kernel_ledger_entries (
    tenant text NOT NULL,
    id text NOT NULL,
    transaction_id text NOT NULL,
    account_id text NOT NULL,
    unit text NOT NULL,
    debit_minor bigint NOT NULL,
    credit_minor bigint NOT NULL,
    created_at timestamp with time zone DEFAULT public.economic_now() NOT NULL,
    CONSTRAINT kernel_ledger_entries_leg_chk CHECK (((debit_minor >= 0) AND (credit_minor >= 0) AND ((debit_minor > 0) OR (credit_minor > 0)) AND (NOT ((debit_minor > 0) AND (credit_minor > 0)))))
);

CREATE TABLE public.kernel_ledger_transactions (
    tenant text NOT NULL,
    id text NOT NULL,
    agreement_id text,
    idempotency_key text NOT NULL,
    description text DEFAULT ''::text NOT NULL,
    reversals_tx_id text,
    created_at timestamp with time zone DEFAULT public.economic_now() NOT NULL
);

CREATE TABLE public.kernel_mandate_approvals (
    tenant text NOT NULL,
    id text NOT NULL,
    mandate_id text NOT NULL,
    holder_principal_id text NOT NULL,
    verb text NOT NULL,
    subject text NOT NULL,
    unit text NOT NULL,
    amount_minor bigint NOT NULL,
    action_digest text NOT NULL,
    requested_at timestamp with time zone DEFAULT now() NOT NULL,
    approver_principal_id text,
    approver_mandate_id text,
    approved_at timestamp with time zone,
    approved_reference text,
    expires_at timestamp with time zone NOT NULL,
    consumed_at timestamp with time zone,
    consumed_reference text,
    CONSTRAINT kernel_mandate_approvals_amount_chk CHECK ((amount_minor > 0)),
    CONSTRAINT kernel_mandate_approvals_consumed_chk CHECK ((((consumed_at IS NULL) = (consumed_reference IS NULL)) AND ((consumed_at IS NULL) OR (approved_at IS NOT NULL)))),
    CONSTRAINT kernel_mandate_approvals_granted_chk CHECK ((((approved_at IS NULL) = (approver_principal_id IS NULL)) AND ((approved_at IS NULL) = (approver_mandate_id IS NULL)) AND ((approved_at IS NULL) = (approved_reference IS NULL)))),
    CONSTRAINT kernel_mandate_approvals_other_person_chk CHECK ((approver_principal_id <> holder_principal_id))
);

CREATE TABLE public.kernel_mandate_spend (
    tenant text NOT NULL,
    id text NOT NULL,
    mandate_id text NOT NULL,
    acting_mandate_id text NOT NULL,
    verb text NOT NULL,
    reference text NOT NULL,
    subject text NOT NULL,
    unit text NOT NULL,
    amount_minor bigint NOT NULL,
    approval_id text,
    recorded_at timestamp with time zone DEFAULT public.economic_now() NOT NULL,
    returns_id text,
    CONSTRAINT kernel_mandate_spend_amount_chk CHECK (
CASE
    WHEN (returns_id IS NULL) THEN (amount_minor > 0)
    ELSE (amount_minor < 0)
END)
);

CREATE TABLE public.kernel_mandates (
    tenant text NOT NULL,
    id text NOT NULL,
    principal_id text NOT NULL,
    role text NOT NULL,
    scope jsonb DEFAULT '{}'::jsonb NOT NULL,
    delegated_from text,
    approval_threshold_minor bigint,
    budget_ceiling_minor bigint,
    budget_unit text,
    spent_minor bigint DEFAULT 0 NOT NULL,
    expires_at timestamp with time zone,
    active boolean DEFAULT true NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    action_ceiling_minor bigint,
    budget_period text,
    CONSTRAINT kernel_mandates_nonneg_spent CHECK ((spent_minor >= 0)),
    CONSTRAINT kernel_mandates_period_chk CHECK ((budget_period = ANY (ARRAY['day'::text, 'week'::text, 'month'::text, 'quarter'::text, 'year'::text])))
);

CREATE TABLE public.kernel_meter_readings (
    tenant text NOT NULL,
    id text NOT NULL,
    agreement_id text NOT NULL,
    period_key text NOT NULL,
    meter_key text NOT NULL,
    quantity bigint NOT NULL,
    unit text NOT NULL,
    idempotency_key text NOT NULL,
    recorded_at timestamp with time zone DEFAULT public.economic_now() NOT NULL,
    period_closed boolean DEFAULT false NOT NULL,
    CONSTRAINT kernel_meter_readings_nonneg CHECK ((quantity >= 0))
);

CREATE TABLE public.kernel_model_locks (
    tenant text NOT NULL,
    id text NOT NULL,
    model_id text NOT NULL,
    version text NOT NULL,
    digest text NOT NULL,
    project_lock_digest text NOT NULL,
    canonical_json jsonb NOT NULL,
    status text DEFAULT 'published'::text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT kernel_model_locks_status_chk CHECK ((status = ANY (ARRAY['published'::text, 'retired'::text])))
);

CREATE TABLE public.kernel_obligation_edges (
    tenant text NOT NULL,
    agreement_id text NOT NULL,
    from_node_id text NOT NULL,
    to_node_id text NOT NULL,
    edge_kind text DEFAULT 'precondition'::text NOT NULL,
    CONSTRAINT kernel_obligation_edges_no_self CHECK ((from_node_id <> to_node_id))
);

CREATE TABLE public.kernel_obligations (
    tenant text NOT NULL,
    id text NOT NULL,
    agreement_id text NOT NULL,
    node_key text NOT NULL,
    debtor_party text NOT NULL,
    creditor_party text NOT NULL,
    type_uri text NOT NULL,
    payload jsonb DEFAULT '{}'::jsonb NOT NULL,
    state text DEFAULT 'pending'::text NOT NULL,
    due_at timestamp with time zone,
    trigger_kind text DEFAULT 'manual'::text NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT public.economic_now() NOT NULL,
    overdue_at timestamp with time zone,
    CONSTRAINT kernel_obligations_state_chk CHECK ((state = ANY (ARRAY['pending'::text, 'ready'::text, 'satisfied'::text, 'cancelled'::text])))
);

CREATE TABLE public.kernel_offers (
    tenant text NOT NULL,
    id text NOT NULL,
    model_lock_id text NOT NULL,
    offer_version integer NOT NULL,
    digest text NOT NULL,
    parameters jsonb DEFAULT '{}'::jsonb NOT NULL,
    active boolean DEFAULT true NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE public.kernel_outbox_effects (
    tenant text NOT NULL,
    id text NOT NULL,
    agreement_id text,
    obligation_id text,
    adapter_id text NOT NULL,
    action text NOT NULL,
    payload jsonb DEFAULT '{}'::jsonb NOT NULL,
    idempotency_key text NOT NULL,
    state text DEFAULT 'pending'::text NOT NULL,
    external_ref text,
    attempts integer DEFAULT 0 NOT NULL,
    last_error text,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT kernel_outbox_effects_state_chk CHECK ((state = ANY (ARRAY['pending'::text, 'dispatched'::text, 'confirmed'::text, 'failed'::text, 'awaiting_reconciliation'::text, 'unknown'::text])))
);

CREATE TABLE public.kernel_principals (
    tenant text NOT NULL,
    id text NOT NULL,
    party_ref text NOT NULL,
    display_kind text DEFAULT 'external'::text NOT NULL,
    metadata jsonb DEFAULT '{}'::jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    active boolean DEFAULT true NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE public.kernel_quotes (
    tenant text NOT NULL,
    id text NOT NULL,
    offer_id text NOT NULL,
    offer_version integer NOT NULL,
    principal_id text NOT NULL,
    digest text NOT NULL,
    valuation_output jsonb NOT NULL,
    currency text NOT NULL,
    total_minor bigint NOT NULL,
    expires_at timestamp with time zone NOT NULL,
    consumed boolean DEFAULT false NOT NULL,
    created_at timestamp with time zone DEFAULT public.economic_now() NOT NULL
);

CREATE TABLE public.kernel_resource_pools (
    tenant text NOT NULL,
    id text NOT NULL,
    owner text NOT NULL,
    kind text NOT NULL,
    resource_id text NOT NULL,
    capacity bigint NOT NULL,
    unit text DEFAULT 'unit'::text NOT NULL,
    metadata jsonb DEFAULT '{}'::jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT kernel_resource_pools_nonneg_cap CHECK ((capacity >= 0))
);

CREATE TABLE public.kernel_state_events (
    tenant text NOT NULL,
    seq bigint NOT NULL,
    entity_kind text NOT NULL,
    entity_id text NOT NULL,
    agreement_id text,
    event_type text NOT NULL,
    payload jsonb NOT NULL,
    recorded_at timestamp with time zone DEFAULT public.economic_now() NOT NULL,
    actor text,
    CONSTRAINT kernel_state_events_kind_chk CHECK ((entity_kind = ANY (ARRAY['agreement'::text, 'agreement_terms'::text, 'allocation'::text, 'amendment'::text, 'effect'::text, 'evaluator'::text, 'ledger_account'::text, 'mandate'::text, 'mandate_approval'::text, 'mandate_spend'::text, 'meter_period'::text, 'model_lock'::text, 'obligation'::text, 'offer'::text, 'principal'::text, 'quote'::text, 'resource_pool'::text]))),
    CONSTRAINT kernel_state_events_payload_chk CHECK ((jsonb_typeof(payload) = 'object'::text))
);

CREATE TABLE public.knowledge_chunk_lexemes (
    tenant text NOT NULL,
    document_id text NOT NULL,
    "position" integer NOT NULL,
    lexeme text NOT NULL
);

CREATE TABLE public.knowledge_chunks (
    tenant text NOT NULL,
    document_id text NOT NULL,
    "position" integer NOT NULL,
    text text NOT NULL,
    embedding real[],
    embedding_model text,
    locale text DEFAULT ''::text NOT NULL,
    CONSTRAINT cognitive_chunk_geometry CHECK (((embedding IS NULL) OR ((cardinality(embedding) >= 1) AND (cardinality(embedding) <= 8192))))
);

CREATE TABLE public.knowledge_documents (
    tenant text NOT NULL,
    id text NOT NULL,
    product_id text,
    title text NOT NULL,
    content_hash text NOT NULL,
    content text NOT NULL,
    visibility text DEFAULT 'private'::text NOT NULL,
    source_type text NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    kind text DEFAULT 'document'::text NOT NULL,
    locale text DEFAULT 'en-GB'::text NOT NULL,
    translations jsonb DEFAULT '{}'::jsonb NOT NULL,
    archived boolean DEFAULT false NOT NULL,
    domain text DEFAULT 'enterprise'::text NOT NULL,
    origin_kind text,
    origin_id text,
    origin_digest text,
    updated_at timestamp with time zone DEFAULT now(),
    CONSTRAINT knowledge_documents_domain_check CHECK ((domain = ANY (ARRAY['enterprise'::text, 'business_model'::text, 'software_architecture'::text, 'experience'::text]))),
    CONSTRAINT knowledge_documents_origin_check CHECK ((((origin_kind IS NULL) AND (origin_id IS NULL) AND (origin_digest IS NULL)) OR ((origin_kind IS NOT NULL) AND (origin_id IS NOT NULL) AND (origin_digest IS NOT NULL) AND (visibility = 'private'::text) AND (product_id IS NULL)))),
    CONSTRAINT knowledge_documents_visibility_check CHECK ((visibility = ANY (ARRAY['private'::text, 'public'::text])))
);

CREATE TABLE public.knowledge_hypotheses (
    tenant text NOT NULL,
    id text NOT NULL,
    kind text NOT NULL,
    evidence jsonb NOT NULL,
    state text DEFAULT 'proposed'::text NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT knowledge_hypotheses_state_check CHECK ((state = ANY (ARRAY['proposed'::text, 'dismissed'::text, 'experiment'::text, 'published'::text])))
);

CREATE TABLE public.knowledge_index_deltas (
    id bigint NOT NULL,
    tenant text NOT NULL,
    indexed_products bigint DEFAULT 0 NOT NULL,
    pending_jobs bigint DEFAULT 0 NOT NULL
);

CREATE TABLE public.knowledge_index_error_deltas (
    id bigint NOT NULL,
    tenant text NOT NULL,
    code text NOT NULL,
    jobs bigint NOT NULL
);

CREATE TABLE public.knowledge_index_status (
    tenant text NOT NULL,
    indexed_products bigint DEFAULT 0 NOT NULL,
    pending_jobs bigint DEFAULT 0 NOT NULL,
    errors jsonb DEFAULT '{}'::jsonb NOT NULL,
    CONSTRAINT knowledge_index_status_indexed_products_check CHECK ((indexed_products >= 0)),
    CONSTRAINT knowledge_index_status_pending_jobs_check CHECK ((pending_jobs >= 0))
);

CREATE TABLE public.knowledge_nodes (
    tenant text NOT NULL,
    kind text NOT NULL,
    id text NOT NULL,
    data jsonb DEFAULT '{}'::jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    CONSTRAINT knowledge_nodes_check CHECK (((length(kind) <= 80) AND (length(id) <= 240)))
);

CREATE TABLE public.knowledge_product_lexemes (
    tenant text NOT NULL,
    product_id text NOT NULL,
    lexeme text NOT NULL
);

CREATE TABLE public.knowledge_projections (
    tenant text NOT NULL,
    version integer NOT NULL,
    requested_at timestamp with time zone DEFAULT now() NOT NULL,
    completed_at timestamp with time zone
);

CREATE TABLE public.knowledge_receipts (
    tenant text NOT NULL,
    event_id bigint NOT NULL
);

CREATE TABLE public.knowledge_relation_history (
    tenant text NOT NULL,
    kind text NOT NULL,
    source_id text NOT NULL,
    target_id text NOT NULL,
    revision bigint NOT NULL,
    snapshot jsonb NOT NULL,
    recorded_from timestamp with time zone NOT NULL,
    recorded_until timestamp with time zone NOT NULL
);

CREATE TABLE public.knowledge_relations (
    tenant text NOT NULL,
    kind text NOT NULL,
    source_id text NOT NULL,
    target_id text NOT NULL,
    data jsonb DEFAULT '{}'::jsonb NOT NULL,
    source_kind text DEFAULT 'product'::text NOT NULL,
    target_kind text DEFAULT 'intent'::text NOT NULL,
    state text DEFAULT 'evidenced'::text NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    confidence numeric DEFAULT 1 NOT NULL,
    valid_from timestamp with time zone DEFAULT now() NOT NULL,
    valid_until timestamp with time zone,
    recorded_from timestamp with time zone DEFAULT now() NOT NULL,
    actor text DEFAULT 'system'::text NOT NULL,
    CONSTRAINT knowledge_relations_confidence_check CHECK (((confidence >= (0)::numeric) AND (confidence <= (1)::numeric))),
    CONSTRAINT knowledge_relations_state_check CHECK ((state = ANY (ARRAY['proposed'::text, 'evidenced'::text, 'confirmed'::text, 'rejected'::text]))),
    CONSTRAINT knowledge_relations_valid_time CHECK (((valid_until IS NULL) OR (valid_until > valid_from)))
);

CREATE TABLE public.languages (
    id text NOT NULL,
    locale text NOT NULL,
    parent_id text
);

CREATE TABLE public.legal_acceptances (
    tenant text NOT NULL,
    cart_id text NOT NULL,
    data jsonb NOT NULL
);

CREATE TABLE public.media_jobs (
    tenant text NOT NULL,
    id text NOT NULL,
    product_id text NOT NULL,
    product_revision bigint NOT NULL,
    request jsonb NOT NULL,
    state text DEFAULT 'queued'::text NOT NULL,
    asset_id text,
    error text,
    started_at timestamp with time zone,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT media_jobs_state_check CHECK ((state = ANY (ARRAY['queued'::text, 'processing'::text, 'ready'::text, 'failed'::text, 'applied'::text])))
);

CREATE TABLE public.memberships (
    user_id text NOT NULL,
    tenant text NOT NULL,
    role text NOT NULL,
    active boolean DEFAULT true NOT NULL,
    permissions jsonb DEFAULT 'null'::jsonb NOT NULL
);

CREATE TABLE public.merchant_handoffs (
    digest text NOT NULL,
    user_id text NOT NULL,
    tenant text NOT NULL,
    expires_at timestamp with time zone NOT NULL,
    session_digest text
);

CREATE TABLE public.merchant_identities (
    issuer text NOT NULL,
    subject text NOT NULL,
    user_id text NOT NULL
);

CREATE TABLE public.merchant_mfa (
    user_id text NOT NULL,
    ciphertext text,
    enabled boolean DEFAULT false NOT NULL,
    pending_ciphertext text,
    pending_expires_at timestamp with time zone,
    revision bigint DEFAULT 0 NOT NULL,
    last_step bigint DEFAULT '-1'::integer NOT NULL,
    recovery_digests jsonb DEFAULT '[]'::jsonb NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT merchant_mfa_check CHECK (((NOT enabled) OR (ciphertext IS NOT NULL)))
);

CREATE TABLE public.merchant_mfa_challenges (
    digest text NOT NULL,
    user_id text NOT NULL,
    tenant text NOT NULL,
    attempts integer DEFAULT 0 NOT NULL,
    expires_at timestamp with time zone DEFAULT (now() + '00:05:00'::interval) NOT NULL
);

CREATE TABLE public.merchant_users (
    id text NOT NULL,
    email text NOT NULL,
    name text NOT NULL,
    password_hash text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    password_initialized boolean DEFAULT true NOT NULL,
    email_verified_at timestamp with time zone,
    credential_revision bigint DEFAULT 0 NOT NULL
);

CREATE TABLE public.oauth_clients (
    tenant text NOT NULL,
    id text NOT NULL,
    name text NOT NULL,
    user_id text NOT NULL,
    scopes jsonb NOT NULL,
    secret_digest text NOT NULL,
    previous_secret_digest text,
    previous_expires_at timestamp with time zone,
    token_lifetime_seconds integer DEFAULT 3600 NOT NULL,
    expires_at timestamp with time zone NOT NULL,
    revoked_at timestamp with time zone,
    revision bigint DEFAULT 1 NOT NULL,
    last_used_at timestamp with time zone,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT oauth_clients_lifetime_check CHECK (((token_lifetime_seconds >= 60) AND (token_lifetime_seconds <= 86400))),
    CONSTRAINT oauth_clients_name_check CHECK (((char_length(name) >= 1) AND (char_length(name) <= 100))),
    CONSTRAINT oauth_clients_revision_check CHECK ((revision >= 1)),
    CONSTRAINT oauth_clients_scopes_check CHECK ((jsonb_typeof(scopes) = 'array'::text))
);

CREATE TABLE public.oauth_tokens (
    digest text NOT NULL,
    tenant text NOT NULL,
    client_id text NOT NULL,
    user_id text NOT NULL,
    scopes jsonb NOT NULL,
    expires_at timestamp with time zone NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT oauth_tokens_scopes_check CHECK ((jsonb_typeof(scopes) = 'array'::text))
);

CREATE TABLE public.observed_pairs (
    tenant text NOT NULL,
    left_id text NOT NULL,
    right_id text NOT NULL,
    orders bigint NOT NULL,
    last_event bigint NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT observed_pairs_check CHECK ((left_id < right_id))
);

CREATE TABLE public.onx_deliveries (
    tenant text NOT NULL,
    partner_id text NOT NULL,
    event_id bigint NOT NULL,
    type text NOT NULL,
    order_id text,
    state text DEFAULT 'pending'::text NOT NULL,
    attempts integer DEFAULT 0 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    delivered_at timestamp with time zone,
    acknowledged_at timestamp with time zone,
    CONSTRAINT onx_deliveries_attempts_check CHECK ((attempts >= 0)),
    CONSTRAINT onx_deliveries_state_check CHECK ((state = ANY (ARRAY['pending'::text, 'delivered'::text, 'acknowledged'::text])))
);

CREATE TABLE public.onx_partners (
    tenant text NOT NULL,
    id text NOT NULL,
    name text NOT NULL,
    capabilities jsonb NOT NULL,
    events jsonb DEFAULT '[]'::jsonb NOT NULL,
    sales_channel_id text,
    locale text,
    key_id text NOT NULL,
    credential_digest text NOT NULL,
    active boolean DEFAULT true NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT onx_partners_capabilities_check CHECK ((jsonb_typeof(capabilities) = 'array'::text)),
    CONSTRAINT onx_partners_events_check CHECK ((jsonb_typeof(events) = 'array'::text)),
    CONSTRAINT onx_partners_name_check CHECK (((char_length(name) >= 1) AND (char_length(name) <= 100))),
    CONSTRAINT onx_partners_revision_check CHECK ((revision >= 1))
);

CREATE TABLE public.onx_receipts (
    tenant text NOT NULL,
    partner_id text NOT NULL,
    tool text NOT NULL,
    request_key text NOT NULL,
    fingerprint text NOT NULL,
    response jsonb NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT onx_receipts_key_check CHECK (((char_length(request_key) >= 1) AND (char_length(request_key) <= 200)))
);

CREATE TABLE public.order_activity (
    id bigint NOT NULL,
    tenant text NOT NULL,
    order_id text NOT NULL,
    actor text NOT NULL,
    kind text NOT NULL,
    data jsonb NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE public.order_daily_totals (
    tenant text NOT NULL,
    day date NOT NULL,
    currency text NOT NULL,
    orders bigint DEFAULT 0 NOT NULL,
    revenue numeric DEFAULT 0 NOT NULL
);

CREATE TABLE public.order_downloads (
    tenant text NOT NULL,
    order_id text NOT NULL,
    asset_id text NOT NULL
);

CREATE TABLE public.order_entitlements (
    tenant text NOT NULL,
    id text NOT NULL,
    order_id text NOT NULL,
    subject_id text NOT NULL,
    holder_id text NOT NULL,
    state text NOT NULL,
    valid_from bigint,
    valid_until bigint,
    max_uses bigint,
    used_count bigint DEFAULT 0 NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT public.economic_now() NOT NULL,
    CONSTRAINT order_entitlements_state_check CHECK ((state = ANY (ARRAY['pending'::text, 'active'::text, 'suspended'::text, 'revoked'::text, 'expired'::text])))
);

CREATE TABLE public.order_inventory_reservations (
    tenant text NOT NULL,
    order_id text NOT NULL,
    product_id text NOT NULL,
    quantity integer NOT NULL,
    released_at timestamp with time zone,
    CONSTRAINT order_inventory_reservations_quantity_check CHECK ((quantity > 0))
);

CREATE TABLE public.order_product_sales (
    id bigint NOT NULL,
    tenant text NOT NULL,
    product_id text NOT NULL,
    units bigint NOT NULL
);

CREATE TABLE public.order_projection_state (
    tenant text NOT NULL,
    status text NOT NULL,
    cursor_created_at timestamp with time zone,
    cursor_id text,
    started_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT order_projection_state_status_check CHECK ((status = ANY (ARRAY['ready'::text, 'rebuilding'::text])))
);

CREATE TABLE public.order_receipts (
    id text NOT NULL,
    tenant text NOT NULL,
    order_id text NOT NULL,
    kind text NOT NULL,
    number text NOT NULL,
    locale text NOT NULL,
    snapshot jsonb NOT NULL,
    request_key text NOT NULL,
    fingerprint text NOT NULL,
    created_at timestamp with time zone DEFAULT public.economic_now() NOT NULL,
    content bytea,
    source_app text,
    customer_visible boolean DEFAULT true NOT NULL,
    CONSTRAINT order_document_size CHECK (((content IS NULL) OR ((octet_length(content) >= 5) AND (octet_length(content) <= 2097152))))
);

CREATE TABLE public.order_rentals (
    tenant text NOT NULL,
    id text NOT NULL,
    order_id text NOT NULL,
    resource_key text NOT NULL,
    allocation_id text,
    state text NOT NULL,
    deposit_minor bigint DEFAULT 0 NOT NULL,
    deposit_captured_minor bigint DEFAULT 0 NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT public.economic_now() NOT NULL,
    starts_at bigint,
    ends_at bigint,
    CONSTRAINT order_rentals_deposit_check CHECK (((deposit_minor >= 0) AND (deposit_captured_minor >= 0))),
    CONSTRAINT order_rentals_state_check CHECK ((state = ANY (ARRAY['reserved'::text, 'handed_over'::text, 'returned'::text, 'closed'::text, 'damaged'::text])))
);

CREATE TABLE public.order_settlement_repayments (
    tenant text NOT NULL,
    id text NOT NULL,
    order_id text NOT NULL,
    party_id text NOT NULL,
    currency text NOT NULL,
    currency_scale smallint NOT NULL,
    amount_minor bigint NOT NULL,
    reference text,
    set_off_against text,
    recorded_by text NOT NULL,
    recorded_at timestamp with time zone DEFAULT public.economic_now() NOT NULL,
    CONSTRAINT order_settlement_repayments_amount_check CHECK ((amount_minor > 0))
);

CREATE TABLE public.order_settlement_splits (
    tenant text NOT NULL,
    order_id text NOT NULL,
    currency text NOT NULL,
    currency_scale smallint NOT NULL,
    gross_minor bigint NOT NULL,
    shares jsonb NOT NULL,
    released_parties jsonb DEFAULT '[]'::jsonb NOT NULL,
    refunded_minor bigint DEFAULT 0 NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    created_at timestamp with time zone DEFAULT public.economic_now() NOT NULL,
    owed_back jsonb DEFAULT '{}'::jsonb NOT NULL,
    CONSTRAINT order_settlement_splits_gross_check CHECK ((gross_minor >= 0))
);

CREATE TABLE public.order_state_machines (
    tenant text NOT NULL,
    data jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL
);

CREATE TABLE public.order_total_deltas (
    id bigint NOT NULL,
    tenant text NOT NULL,
    order_id text NOT NULL,
    order_created_at timestamp with time zone NOT NULL,
    day date NOT NULL,
    currency text NOT NULL,
    orders integer NOT NULL,
    revenue numeric NOT NULL
);

CREATE TABLE public.order_totals (
    tenant text NOT NULL,
    currency text NOT NULL,
    orders bigint DEFAULT 0 NOT NULL,
    revenue numeric DEFAULT 0 NOT NULL
);

CREATE TABLE public.order_transition_requests (
    tenant text NOT NULL,
    request_key text NOT NULL,
    order_id text NOT NULL,
    fingerprint text NOT NULL,
    response jsonb NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE public.orders (
    id text NOT NULL,
    tenant text NOT NULL,
    cart_id text NOT NULL,
    idempotency_key text NOT NULL,
    fingerprint text NOT NULL,
    data jsonb NOT NULL,
    created_at timestamp with time zone DEFAULT public.economic_now() NOT NULL,
    custom jsonb
);

CREATE TABLE public.outbox (
    id bigint NOT NULL,
    tenant text NOT NULL,
    kind text NOT NULL,
    data jsonb NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    delivered_at timestamp with time zone,
    attempts integer DEFAULT 0 NOT NULL,
    available_at timestamp with time zone DEFAULT now() NOT NULL,
    dead_letter_at timestamp with time zone,
    error_code text,
    payload_retired_at timestamp with time zone,
    subscriber_mask smallint DEFAULT 0 NOT NULL,
    dispatch_not_before timestamp with time zone DEFAULT '-infinity'::timestamp with time zone NOT NULL,
    dispatch_requires_retry boolean DEFAULT false NOT NULL,
    trace_id text DEFAULT COALESCE(NULLIF(current_setting('veyndo.trace_id'::text, true), ''::text), replace((gen_random_uuid())::text, '-'::text, ''::text)) NOT NULL,
    first_id bigint,
    CONSTRAINT outbox_attempts_check CHECK ((attempts >= 0)),
    CONSTRAINT outbox_subscriber_mask_check CHECK (((subscriber_mask >= 0) AND (subscriber_mask <= 15))),
    CONSTRAINT outbox_trace_id_check CHECK ((trace_id ~ '^[a-f0-9]{32}$'::text))
);

CREATE TABLE public.outbox_checkpoints (
    tenant text NOT NULL,
    subscriber text NOT NULL,
    last_event_id bigint DEFAULT 0 NOT NULL,
    served_order bigint DEFAULT 0 NOT NULL,
    CONSTRAINT outbox_checkpoints_last_event_id_check CHECK ((last_event_id >= 0)),
    CONSTRAINT outbox_checkpoints_served_order_check CHECK ((served_order >= 0)),
    CONSTRAINT outbox_checkpoints_subscriber_check CHECK ((subscriber = ANY (ARRAY['cognition'::text, 'apps'::text, 'flows'::text, 'audit'::text])))
);

CREATE TABLE public.outbox_subscriber_failures (
    tenant text NOT NULL,
    event_id bigint NOT NULL,
    subscriber text NOT NULL,
    attempts integer DEFAULT 1 NOT NULL,
    available_at timestamp with time zone DEFAULT now() NOT NULL,
    dead_letter_at timestamp with time zone,
    CONSTRAINT outbox_subscriber_failures_attempts_check CHECK ((attempts >= 0)),
    CONSTRAINT outbox_subscriber_failures_subscriber_check CHECK ((subscriber = ANY (ARRAY['cognition'::text, 'apps'::text, 'flows'::text, 'audit'::text])))
);

CREATE TABLE public.outbox_tenant_dispatch (
    tenant text NOT NULL,
    served_order bigint DEFAULT 0 NOT NULL,
    CONSTRAINT outbox_tenant_dispatch_served_order_check CHECK ((served_order >= 0))
);

CREATE TABLE public.page_media (
    tenant text NOT NULL,
    id text NOT NULL,
    filename text NOT NULL,
    mime text NOT NULL,
    content bytea NOT NULL,
    digest text NOT NULL,
    created_by text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    object_key text,
    CONSTRAINT page_media_mime_check CHECK ((mime = ANY (ARRAY['image/png'::text, 'image/jpeg'::text, 'image/webp'::text]))),
    CONSTRAINT page_media_size_check CHECK (((octet_length(content) >= 1) AND (octet_length(content) <= 8388608)))
);

CREATE TABLE public.pair_evidence (
    tenant text NOT NULL,
    left_id text NOT NULL,
    right_id text NOT NULL,
    order_id text NOT NULL,
    event_id bigint NOT NULL,
    simulated boolean NOT NULL
);

CREATE TABLE public.payment_attempts (
    id text NOT NULL,
    tenant text NOT NULL,
    order_id text NOT NULL,
    provider text NOT NULL,
    adapter_version text NOT NULL,
    amount_minor bigint NOT NULL,
    currency text NOT NULL,
    state text DEFAULT 'pending'::text NOT NULL,
    provider_order text,
    approval_url text,
    capture_id text,
    refunded_minor bigint DEFAULT 0 NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    expires_at timestamp with time zone DEFAULT (now() + '00:15:00'::interval) NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    environment text DEFAULT 'sandbox'::text NOT NULL,
    bn_code text NOT NULL,
    provider_context jsonb DEFAULT '{}'::jsonb NOT NULL,
    currency_scale smallint DEFAULT 2 NOT NULL,
    capture_confirmed_at timestamp with time zone,
    CONSTRAINT payment_attempts_amount_minor_check CHECK ((amount_minor > 0)),
    CONSTRAINT payment_attempts_currency_check CHECK ((currency ~ '^[A-Z]{3}$'::text)),
    CONSTRAINT payment_attempts_currency_scale_check CHECK ((currency_scale =
CASE
    WHEN (currency = ANY (ARRAY['JPY'::text, 'KRW'::text, 'CLP'::text])) THEN 0
    WHEN (currency = ANY (ARRAY['BHD'::text, 'KWD'::text, 'OMR'::text, 'JOD'::text, 'TND'::text])) THEN 3
    ELSE 2
END))
);

CREATE TABLE public.payment_consents (
    tenant text NOT NULL,
    id text NOT NULL,
    customer_id text NOT NULL,
    instrument_id text,
    scope text NOT NULL,
    text_version text NOT NULL,
    channel text NOT NULL,
    subscription_id text,
    granted_at timestamp with time zone DEFAULT now() NOT NULL,
    revoked_at timestamp with time zone,
    CONSTRAINT payment_consents_scope_check CHECK ((scope = ANY (ARRAY['on_session'::text, 'off_session'::text]))),
    CONSTRAINT payment_consents_version_check CHECK (((char_length(text_version) >= 1) AND (char_length(text_version) <= 50)))
);

CREATE TABLE public.payment_disputes (
    tenant text NOT NULL,
    id text NOT NULL,
    attempt_id text NOT NULL,
    provider text NOT NULL,
    environment text NOT NULL,
    account_ref text NOT NULL,
    provider_dispute_id text NOT NULL,
    status text NOT NULL,
    reason text NOT NULL,
    amount_minor bigint NOT NULL,
    currency text NOT NULL,
    currency_scale smallint NOT NULL,
    capture_id text,
    withdrawn_minor bigint DEFAULT 0 NOT NULL,
    reinstated_minor bigint DEFAULT 0 NOT NULL,
    fees jsonb DEFAULT '[]'::jsonb NOT NULL,
    evidence_due_by timestamp with time zone,
    network_reason_code text,
    evidence jsonb DEFAULT '{}'::jsonb NOT NULL,
    evidence_revision bigint DEFAULT 0 NOT NULL,
    evidence_submitted_at timestamp with time zone,
    opened_at timestamp with time zone NOT NULL,
    closed_at timestamp with time zone,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT payment_disputes_currency_check CHECK ((currency ~ '^[A-Z]{3}$'::text)),
    CONSTRAINT payment_disputes_money_check CHECK (((amount_minor > 0) AND (withdrawn_minor >= 0) AND (reinstated_minor >= 0) AND (reinstated_minor <= withdrawn_minor) AND (withdrawn_minor <= amount_minor))),
    CONSTRAINT payment_disputes_reason_check CHECK ((reason = ANY (ARRAY['fraudulent'::text, 'duplicate'::text, 'product_not_received'::text, 'product_unacceptable'::text, 'subscription_canceled'::text, 'credit_not_processed'::text, 'unrecognized'::text, 'general'::text]))),
    CONSTRAINT payment_disputes_status_check CHECK ((status = ANY (ARRAY['warning_needs_response'::text, 'warning_under_review'::text, 'warning_closed'::text, 'needs_response'::text, 'under_review'::text, 'won'::text, 'lost'::text])))
);

CREATE TABLE public.payment_inbox (
    tenant text NOT NULL,
    provider text NOT NULL,
    event_id text NOT NULL,
    data jsonb NOT NULL,
    received_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE public.payment_instruments (
    tenant text NOT NULL,
    id text NOT NULL,
    customer_id text NOT NULL,
    provider text NOT NULL,
    adapter_version text NOT NULL,
    account_ref text NOT NULL,
    environment text NOT NULL,
    method text NOT NULL,
    reference text NOT NULL,
    attempt_id text NOT NULL,
    metadata jsonb DEFAULT '{}'::jsonb NOT NULL,
    consent_version text NOT NULL,
    state text DEFAULT 'active'::text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    revoked_at timestamp with time zone,
    CONSTRAINT payment_instruments_check CHECK ((((length(reference) >= 1) AND (length(reference) <= 200)) AND ((length(consent_version) >= 1) AND (length(consent_version) <= 50)))),
    CONSTRAINT payment_instruments_environment_check CHECK ((environment = ANY (ARRAY['sandbox'::text, 'live'::text, 'simulation'::text, 'contract-fixture'::text]))),
    CONSTRAINT payment_instruments_state_check CHECK ((state = ANY (ARRAY['active'::text, 'revoked'::text])))
);

CREATE TABLE public.payment_jobs (
    id text NOT NULL,
    tenant text NOT NULL,
    attempt_id text NOT NULL,
    operation text NOT NULL,
    request jsonb DEFAULT '{}'::jsonb NOT NULL,
    fingerprint text NOT NULL,
    state text DEFAULT 'queued'::text NOT NULL,
    lease_until timestamp with time zone,
    attempts integer DEFAULT 0 NOT NULL,
    available_at timestamp with time zone DEFAULT now() NOT NULL,
    response jsonb,
    error text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    unclear_since timestamp with time zone,
    checks integer DEFAULT 0 NOT NULL,
    refused boolean DEFAULT false NOT NULL,
    review_since timestamp with time zone
);

CREATE TABLE public.payment_provider_accounts (
    tenant text NOT NULL,
    app text NOT NULL,
    channel text DEFAULT 'default'::text NOT NULL,
    account_ref text NOT NULL,
    environment text NOT NULL,
    ready boolean DEFAULT false NOT NULL,
    data jsonb DEFAULT '{}'::jsonb NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT payment_provider_accounts_environment_check CHECK ((environment = ANY (ARRAY['sandbox'::text, 'live'::text, 'simulation'::text, 'contract-fixture'::text])))
);

CREATE TABLE public.payment_receipt_claims (
    provider text NOT NULL,
    environment text NOT NULL,
    account_ref text NOT NULL,
    kind text NOT NULL,
    receipt_ref text NOT NULL,
    tenant text NOT NULL,
    attempt_id text NOT NULL,
    job_key text NOT NULL
);

CREATE TABLE public.payment_refunds (
    tenant text NOT NULL,
    job_id text NOT NULL,
    attempt_id text NOT NULL,
    provider_id text NOT NULL,
    status text NOT NULL,
    amount_minor bigint NOT NULL
);

CREATE TABLE public.payment_risk_assessments (
    tenant text NOT NULL,
    id text NOT NULL,
    attempt_id text NOT NULL,
    order_id text NOT NULL,
    status text DEFAULT 'pending'::text NOT NULL,
    decision text,
    review text,
    action text,
    score smallint,
    reasons jsonb DEFAULT '[]'::jsonb NOT NULL,
    signals jsonb DEFAULT '{}'::jsonb NOT NULL,
    sources jsonb DEFAULT '[]'::jsonb NOT NULL,
    guarantee jsonb,
    outcome text,
    claim jsonb,
    amount_minor bigint NOT NULL,
    currency text NOT NULL,
    currency_scale smallint NOT NULL,
    agent_key text,
    instrument_key text,
    customer_key text,
    held_operation text,
    revision bigint DEFAULT 1 NOT NULL,
    decided_by text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    decided_at timestamp with time zone,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT payment_risk_assessments_action_check CHECK (((action IS NULL) OR (action = ANY (ARRAY['proceed'::text, 'hold'::text, 'cancel'::text, 'void'::text, 'refund'::text, 'none'::text])))),
    CONSTRAINT payment_risk_assessments_amount_check CHECK ((amount_minor > 0)),
    CONSTRAINT payment_risk_assessments_bounded_check CHECK (((COALESCE(char_length(agent_key), 0) <= 220) AND (COALESCE(char_length(instrument_key), 0) <= 220) AND (COALESCE(char_length(customer_key), 0) <= 220) AND (jsonb_typeof(reasons) = 'array'::text) AND (jsonb_array_length(reasons) <= 64) AND (jsonb_typeof(sources) = 'array'::text) AND (jsonb_array_length(sources) <= 16) AND (octet_length((signals)::text) <= 16384))),
    CONSTRAINT payment_risk_assessments_currency_check CHECK ((currency ~ '^[A-Z]{3}$'::text)),
    CONSTRAINT payment_risk_assessments_decision_check CHECK (((decision IS NULL) OR (decision = ANY (ARRAY['approve'::text, 'review'::text, 'decline'::text])))),
    CONSTRAINT payment_risk_assessments_held_check CHECK (((held_operation IS NULL) OR (held_operation = ANY (ARRAY['capture'::text, 'authorize'::text])))),
    CONSTRAINT payment_risk_assessments_outcome_check CHECK (((outcome IS NULL) OR (outcome = ANY (ARRAY['fraud_warning'::text, 'chargeback'::text, 'chargeback_won'::text, 'chargeback_lost'::text])))),
    CONSTRAINT payment_risk_assessments_review_check CHECK (((review IS NULL) OR (review = ANY (ARRAY['open'::text, 'approved'::text, 'declined'::text])))),
    CONSTRAINT payment_risk_assessments_score_check CHECK (((score IS NULL) OR ((score >= 0) AND (score <= 100)))),
    CONSTRAINT payment_risk_assessments_status_check CHECK ((status = ANY (ARRAY['pending'::text, 'decided'::text])))
);

CREATE TABLE public.payment_risk_policies (
    tenant text NOT NULL,
    data jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    updated_by text,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT payment_risk_policies_data_check CHECK (((jsonb_typeof(data) = 'object'::text) AND (octet_length((data)::text) <= 65536)))
);

CREATE TABLE public.payment_subscription_cycles (
    tenant text NOT NULL,
    subscription_id text NOT NULL,
    sequence integer NOT NULL,
    period_start timestamp with time zone NOT NULL,
    period_end timestamp with time zone NOT NULL,
    amount_minor bigint NOT NULL,
    status text DEFAULT 'pending'::text NOT NULL,
    order_id text,
    attempt_id text,
    attempts integer DEFAULT 0 NOT NULL,
    next_retry_at timestamp with time zone,
    decline_code text,
    action_url text,
    created_at timestamp with time zone DEFAULT public.economic_now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT payment_subscription_cycles_money_check CHECK ((amount_minor >= 0)),
    CONSTRAINT payment_subscription_cycles_status_check CHECK ((status = ANY (ARRAY['pending'::text, 'charging'::text, 'paid'::text, 'retrying'::text, 'action_required'::text, 'failed'::text, 'void'::text])))
);

CREATE TABLE public.payment_subscription_plans (
    tenant text NOT NULL,
    product_id text NOT NULL,
    interval_unit text NOT NULL,
    interval_count integer DEFAULT 1 NOT NULL,
    trial_days integer DEFAULT 0 NOT NULL,
    retry_days integer[] DEFAULT ARRAY[1, 3, 5, 7] NOT NULL,
    final_status text DEFAULT 'cancelled'::text NOT NULL,
    active boolean DEFAULT true NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT payment_subscription_plans_final_check CHECK ((final_status = ANY (ARRAY['cancelled'::text, 'unpaid'::text]))),
    CONSTRAINT payment_subscription_plans_interval_check CHECK (((interval_unit = ANY (ARRAY['day'::text, 'week'::text, 'month'::text, 'year'::text])) AND (interval_count >= 1) AND (interval_count <= 36))),
    CONSTRAINT payment_subscription_plans_retry_check CHECK (((cardinality(retry_days) <= 8) AND (0 < ALL (retry_days)) AND (31 >= ALL (retry_days)))),
    CONSTRAINT payment_subscription_plans_trial_check CHECK (((trial_days >= 0) AND (trial_days <= 365)))
);

CREATE TABLE public.payment_subscriptions (
    tenant text NOT NULL,
    id text NOT NULL,
    customer_id text NOT NULL,
    instrument_id text NOT NULL,
    consent_id text NOT NULL,
    initial_order_id text NOT NULL,
    initial_attempt_id text NOT NULL,
    product_id text NOT NULL,
    plan jsonb NOT NULL,
    status text DEFAULT 'active'::text NOT NULL,
    amount_minor bigint NOT NULL,
    currency text NOT NULL,
    currency_scale smallint NOT NULL,
    interval_unit text NOT NULL,
    interval_count integer NOT NULL,
    current_period_start timestamp with time zone NOT NULL,
    current_period_end timestamp with time zone NOT NULL,
    trial_end timestamp with time zone,
    cancel_at_period_end boolean DEFAULT false NOT NULL,
    paused_at timestamp with time zone,
    resume_at timestamp with time zone,
    cancelled_at timestamp with time zone,
    sequence integer DEFAULT 1 NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT public.economic_now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT payment_subscriptions_interval_check CHECK (((interval_unit = ANY (ARRAY['day'::text, 'week'::text, 'month'::text, 'year'::text])) AND (interval_count >= 1) AND (interval_count <= 36))),
    CONSTRAINT payment_subscriptions_money_check CHECK (((amount_minor > 0) AND (currency ~ '^[A-Z]{3}$'::text))),
    CONSTRAINT payment_subscriptions_period_check CHECK ((current_period_end > current_period_start)),
    CONSTRAINT payment_subscriptions_status_check CHECK ((status = ANY (ARRAY['trialing'::text, 'active'::text, 'past_due'::text, 'action_required'::text, 'paused'::text, 'cancelled'::text, 'unpaid'::text])))
);

CREATE TABLE public.payment_terminal_readers (
    tenant text NOT NULL,
    id text NOT NULL,
    provider text NOT NULL,
    adapter_version text NOT NULL,
    environment text NOT NULL,
    account_ref text NOT NULL,
    channel text NOT NULL,
    reader_ref text NOT NULL,
    label text NOT NULL,
    device_type text NOT NULL,
    status text DEFAULT 'offline'::text NOT NULL,
    serial_number text,
    removed_at timestamp with time zone,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT payment_terminal_readers_label_check CHECK (((char_length(label) >= 1) AND (char_length(label) <= 100))),
    CONSTRAINT payment_terminal_readers_status_check CHECK ((status = ANY (ARRAY['online'::text, 'offline'::text])))
);

CREATE TABLE public.personal_agents (
    tenant text NOT NULL,
    id text NOT NULL,
    name text NOT NULL,
    client_id text NOT NULL,
    redirect_uris jsonb DEFAULT '[]'::jsonb NOT NULL,
    identity text,
    active boolean DEFAULT true NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_by text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT personal_agents_check CHECK ((((char_length(id) >= 1) AND (char_length(id) <= 64)) AND ((char_length(name) >= 1) AND (char_length(name) <= 120)) AND ((char_length(client_id) >= 1) AND (char_length(client_id) <= 512)) AND ((COALESCE(char_length(identity), 1) >= 1) AND (COALESCE(char_length(identity), 1) <= 220)) AND (jsonb_typeof(redirect_uris) = 'array'::text) AND ((jsonb_array_length(redirect_uris) >= 1) AND (jsonb_array_length(redirect_uris) <= 10))))
);

CREATE TABLE public.platform_ai (
    id boolean DEFAULT true NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    data jsonb DEFAULT '{}'::jsonb NOT NULL,
    secrets jsonb DEFAULT '{}'::jsonb NOT NULL,
    updated_by text,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT platform_ai_id_check CHECK (id)
);

CREATE TABLE public.platform_audit (
    id bigint NOT NULL,
    actor text,
    action text NOT NULL,
    tenant text,
    data jsonb DEFAULT '{}'::jsonb NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE public.platform_capacity_samples (
    tenant text DEFAULT '__runtime'::text NOT NULL,
    hour timestamp with time zone NOT NULL,
    database_bytes bigint NOT NULL,
    processes integer DEFAULT 0 NOT NULL,
    process_slots integer DEFAULT 0 NOT NULL,
    http_replicas integer DEFAULT 0 NOT NULL
);

CREATE TABLE public.platform_operators (
    user_id text NOT NULL,
    active boolean DEFAULT true NOT NULL,
    granted_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE public.policy (
    tenant text NOT NULL,
    variant text NOT NULL,
    views bigint DEFAULT 0 NOT NULL,
    purchases bigint DEFAULT 0 NOT NULL
);

CREATE TABLE public.privacy_consent_log (
    id bigint NOT NULL,
    tenant text NOT NULL,
    cart_id text NOT NULL,
    channel_id text NOT NULL,
    data jsonb NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE public.privacy_consents (
    tenant text NOT NULL,
    cart_id text NOT NULL,
    channel_id text NOT NULL,
    policy_version text NOT NULL,
    data jsonb NOT NULL,
    expires_at timestamp with time zone NOT NULL,
    source_cart_id text,
    CONSTRAINT privacy_consents_source_distinct CHECK (((source_cart_id IS NULL) OR (source_cart_id <> cart_id)))
);

CREATE TABLE public.private_preferences (
    tenant text NOT NULL,
    cart_id text NOT NULL,
    data jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE public.product_assets (
    tenant text NOT NULL,
    id text NOT NULL,
    product_id text NOT NULL,
    title jsonb NOT NULL,
    filename text NOT NULL,
    mime text NOT NULL,
    kind text NOT NULL,
    public boolean DEFAULT false NOT NULL,
    content bytea NOT NULL,
    digest text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    object_key text,
    CONSTRAINT product_assets_kind_check CHECK ((kind = ANY (ARRAY['attachment'::text, 'download'::text])))
);

CREATE TABLE public.product_categories (
    tenant text NOT NULL,
    product_id text NOT NULL,
    category_id text NOT NULL
);

CREATE TABLE public.product_channel_visibility (
    tenant text NOT NULL,
    product_id text NOT NULL,
    channel_id text NOT NULL,
    visible boolean NOT NULL
);

CREATE TABLE public.product_feed_dirty (
    tenant text NOT NULL,
    product_id text NOT NULL,
    queued_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    writer xid8 DEFAULT pg_current_xact_id() NOT NULL
);

CREATE TABLE public.product_feed_items (
    tenant text NOT NULL,
    feed_id text NOT NULL,
    item_id text NOT NULL,
    product_id text NOT NULL,
    seq bigint DEFAULT nextval('public.product_feed_item_seq'::regclass) NOT NULL,
    hash text NOT NULL,
    item jsonb NOT NULL,
    valid boolean NOT NULL,
    errors jsonb DEFAULT '[]'::jsonb NOT NULL,
    deleted boolean DEFAULT false NOT NULL,
    mapped_hash text,
    mapped_row text,
    mapped_errors jsonb DEFAULT '[]'::jsonb NOT NULL,
    issues jsonb DEFAULT '[]'::jsonb NOT NULL,
    issues_at timestamp with time zone,
    updated_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL
);

CREATE TABLE public.product_feed_products (
    tenant text NOT NULL,
    feed_id text NOT NULL,
    product_id text NOT NULL,
    included boolean,
    enable_search boolean,
    enable_checkout boolean,
    attributes jsonb DEFAULT '{}'::jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    updated_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT product_feed_products_attributes_budget CHECK (((jsonb_typeof(attributes) = 'object'::text) AND (octet_length((attributes)::text) <= 8192)))
);

CREATE TABLE public.product_feed_runs (
    tenant text NOT NULL,
    feed_id text NOT NULL,
    id bigint DEFAULT nextval('public.product_feed_item_seq'::regclass) NOT NULL,
    kind text NOT NULL,
    status text NOT NULL,
    from_seq bigint DEFAULT 0 NOT NULL,
    to_seq bigint DEFAULT 0 NOT NULL,
    counts jsonb DEFAULT '{}'::jsonb NOT NULL,
    message text,
    started_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    finished_at timestamp with time zone,
    CONSTRAINT product_feed_runs_kind_check CHECK ((kind = ANY (ARRAY['full'::text, 'delta'::text, 'diagnostics'::text]))),
    CONSTRAINT product_feed_runs_status_check CHECK ((status = ANY (ARRAY['accepted'::text, 'completed'::text, 'failed'::text, 'skipped'::text])))
);

CREATE TABLE public.product_feed_suggestions (
    tenant text NOT NULL,
    feed_id text NOT NULL,
    product_id text NOT NULL,
    field text NOT NULL,
    value text NOT NULL,
    evidence text DEFAULT ''::text NOT NULL,
    source text NOT NULL,
    status text DEFAULT 'pending'::text NOT NULL,
    created_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    decided_at timestamp with time zone,
    CONSTRAINT product_feed_suggestions_field_check CHECK ((field = ANY (ARRAY['googleProductCategory'::text, 'brand'::text, 'color'::text, 'material'::text, 'gender'::text, 'ageGroup'::text, 'gtin'::text]))),
    CONSTRAINT product_feed_suggestions_status_check CHECK ((status = ANY (ARRAY['pending'::text, 'approved'::text, 'rejected'::text]))),
    CONSTRAINT product_feed_suggestions_value_budget CHECK (((length(value) <= 500) AND (length(evidence) <= 2000)))
);

CREATE TABLE public.product_feeds (
    tenant text NOT NULL,
    id text NOT NULL,
    channel_id text NOT NULL,
    surface text NOT NULL,
    name text NOT NULL,
    enabled boolean DEFAULT false NOT NULL,
    config jsonb DEFAULT '{}'::jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    digest text DEFAULT ''::text NOT NULL,
    status text DEFAULT 'building'::text NOT NULL,
    rebuild_cursor text DEFAULT ''::text NOT NULL,
    url_secret text DEFAULT encode(public.gen_random_bytes(32), 'hex'::text) NOT NULL,
    mapped_seq bigint DEFAULT 0 NOT NULL,
    pushed_seq bigint DEFAULT 0 NOT NULL,
    full_cursor bigint,
    file_frame jsonb DEFAULT '{}'::jsonb NOT NULL,
    last_full_at timestamp with time zone,
    last_delta_at timestamp with time zone,
    last_diagnostics_at timestamp with time zone,
    last_error text,
    retry_at timestamp with time zone,
    created_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    updated_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT product_feeds_config_budget CHECK (((jsonb_typeof(config) = 'object'::text) AND (octet_length((config)::text) <= 32768))),
    CONSTRAINT product_feeds_status_check CHECK ((status = ANY (ARRAY['building'::text, 'ready'::text]))),
    CONSTRAINT product_feeds_surface_check CHECK ((surface = ANY (ARRAY['google_merchant'::text, 'meta_catalog'::text, 'openai_feed'::text])))
);

CREATE TABLE public.product_review_stats (
    tenant text NOT NULL,
    family_id text NOT NULL,
    reviews bigint DEFAULT 0 NOT NULL,
    rating_sum bigint DEFAULT 0 NOT NULL
);

CREATE TABLE public.product_reviews (
    id text NOT NULL,
    tenant text NOT NULL,
    product_id text NOT NULL,
    session text NOT NULL,
    author text NOT NULL,
    rating integer NOT NULL,
    title text NOT NULL,
    content text NOT NULL,
    approved boolean DEFAULT false NOT NULL,
    verified boolean DEFAULT false NOT NULL,
    demo boolean DEFAULT false NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    source_import jsonb,
    CONSTRAINT product_reviews_author_check CHECK (((length(author) >= 1) AND (length(author) <= 80))),
    CONSTRAINT product_reviews_content_check CHECK (((length(content) >= 1) AND (length(content) <= 3000))),
    CONSTRAINT product_reviews_rating_check CHECK (((rating >= 1) AND (rating <= 5))),
    CONSTRAINT product_reviews_title_check CHECK (((length(title) >= 1) AND (length(title) <= 120))),
    CONSTRAINT review_source_provenance CHECK (((source_import IS NULL) OR ((jsonb_typeof(source_import) = 'object'::text) AND (octet_length((source_import)::text) <= 8192) AND (NOT verified))))
);

CREATE TABLE public.product_translations (
    tenant text NOT NULL,
    product_id text NOT NULL,
    language_id text NOT NULL,
    name text,
    description text
);

CREATE TABLE public.products (
    tenant text NOT NULL,
    id text NOT NULL,
    name text NOT NULL,
    category text NOT NULL,
    description text NOT NULL,
    price double precision NOT NULL,
    tax_rate double precision NOT NULL,
    stock integer NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    list_price double precision,
    regulation_price double precision,
    reference_price jsonb,
    advanced_prices jsonb DEFAULT '[]'::jsonb NOT NULL,
    min_purchase integer DEFAULT 1 NOT NULL,
    purchase_steps integer DEFAULT 1 NOT NULL,
    max_purchase integer,
    parent_id text,
    options jsonb DEFAULT '{}'::jsonb NOT NULL,
    media jsonb DEFAULT '[]'::jsonb NOT NULL,
    properties jsonb DEFAULT '{}'::jsonb NOT NULL,
    delivery_days integer DEFAULT 2 NOT NULL,
    extra jsonb DEFAULT '{}'::jsonb NOT NULL,
    active boolean DEFAULT true NOT NULL,
    product_number text,
    created_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    content_revision bigint DEFAULT 1 NOT NULL,
    price_decimal numeric,
    tax_rate_decimal numeric,
    list_price_decimal numeric,
    regulation_price_decimal numeric,
    custom jsonb,
    CONSTRAINT products_content_revision_check CHECK ((content_revision >= 0)),
    CONSTRAINT products_delivery_days_check CHECK (((delivery_days >= 0) AND (delivery_days <= 365))),
    CONSTRAINT products_max_purchase_check CHECK ((max_purchase > 0)),
    CONSTRAINT products_min_purchase_check CHECK ((min_purchase > 0)),
    CONSTRAINT products_price_check CHECK ((price >= (0)::double precision)),
    CONSTRAINT products_purchase_steps_check CHECK ((purchase_steps > 0)),
    CONSTRAINT products_stock_check CHECK ((stock >= 0))
);

CREATE TABLE public.projections (
    event_id bigint NOT NULL,
    tenant text NOT NULL,
    kind text NOT NULL,
    data jsonb NOT NULL,
    projected_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE public.promotion_uses (
    tenant text NOT NULL,
    promotion text NOT NULL,
    order_id text NOT NULL
);

CREATE TABLE public.read_context_versions (
    namespace text NOT NULL,
    version uuid DEFAULT gen_random_uuid() NOT NULL
);

CREATE TABLE public.receipt_counters (
    tenant text NOT NULL,
    kind text NOT NULL,
    next_number bigint DEFAULT 1 NOT NULL
);

CREATE TABLE public.receipt_settings (
    tenant text NOT NULL,
    data jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL
);

CREATE TABLE public.release_manifests (
    tenant text NOT NULL,
    id text NOT NULL,
    "position" bigint NOT NULL,
    origin text NOT NULL,
    digest text NOT NULL,
    document text NOT NULL,
    actor text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT release_manifests_digest_check CHECK ((digest = encode(sha256(convert_to(document, 'UTF8'::name)), 'hex'::text))),
    CONSTRAINT release_manifests_origin_check CHECK ((origin = ANY (ARRAY['live'::text, 'release'::text]))),
    CONSTRAINT release_manifests_position_check CHECK (("position" > 0))
);

CREATE TABLE public.release_unit_values (
    tenant text NOT NULL,
    digest text NOT NULL,
    value text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT release_unit_values_digest_check CHECK ((digest = encode(sha256(convert_to(value, 'UTF8'::name)), 'hex'::text)))
);

CREATE TABLE public.resource_leases (
    id text NOT NULL,
    tenant text NOT NULL,
    class text NOT NULL,
    slots integer DEFAULT 1 NOT NULL,
    expires_at timestamp with time zone NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT resource_leases_slots_check CHECK ((slots > 0))
);

CREATE TABLE public.sales_channels (
    tenant text NOT NULL,
    id text NOT NULL,
    data jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL
);

CREATE TABLE public.sandbox_clocks (
    tenant text NOT NULL,
    stands_at timestamp with time zone NOT NULL,
    set_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT sandbox_clocks_name_check CHECK ((tenant ~~ 'stage-%'::text)),
    CONSTRAINT sandbox_clocks_range_check CHECK (((stands_at >= '2020-01-01 00:00:00+00'::timestamp with time zone) AND (stands_at < '2100-01-01 00:00:00+00'::timestamp with time zone)))
);

CREATE TABLE public.semantic_products (
    tenant text NOT NULL,
    product_id text NOT NULL,
    revision bigint NOT NULL,
    embedding real[] NOT NULL,
    embedding_model text NOT NULL,
    content_hash text NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    vector_digest text,
    CONSTRAINT cognitive_product_geometry CHECK (((cardinality(embedding) >= 1) AND (cardinality(embedding) <= 8192)))
);

CREATE TABLE public.session_signal_events (
    tenant text NOT NULL,
    id text NOT NULL,
    session text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    purpose text DEFAULT 'personalization'::text NOT NULL,
    kind text DEFAULT 'signal'::text NOT NULL,
    cart_id text,
    channel_id text,
    product_id text,
    customer_id text,
    dimensions jsonb DEFAULT '{}'::jsonb NOT NULL,
    expires_at timestamp with time zone DEFAULT (now() + '30 days'::interval) NOT NULL,
    CONSTRAINT behavior_dimensions_bound CHECK ((octet_length((dimensions)::text) <= 2048)),
    CONSTRAINT session_signal_events_purpose_check CHECK ((purpose = ANY (ARRAY['personalization'::text, 'analytics'::text])))
);

CREATE TABLE public.session_signals (
    tenant text NOT NULL,
    session text NOT NULL,
    product_id text NOT NULL,
    views integer DEFAULT 0 NOT NULL,
    cart_adds integer DEFAULT 0 NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE public.shared_capabilities (
    tenant text NOT NULL,
    id text NOT NULL,
    kind text NOT NULL,
    source_id text NOT NULL,
    source_version text NOT NULL,
    source_digest text NOT NULL,
    name text NOT NULL,
    version text NOT NULL,
    digest text NOT NULL,
    publisher text NOT NULL,
    license text NOT NULL,
    title jsonb NOT NULL,
    description jsonb NOT NULL,
    inputs jsonb NOT NULL,
    decisions jsonb NOT NULL,
    sentences text[] NOT NULL,
    languages text[],
    state text DEFAULT 'shared'::text NOT NULL,
    offered_by text NOT NULL,
    offered_at timestamp with time zone DEFAULT now() NOT NULL,
    withdrawn_by text,
    withdrawn_at timestamp with time zone,
    index_model text,
    index_state text DEFAULT 'waiting'::text NOT NULL,
    index_attempts integer DEFAULT 0 NOT NULL,
    index_after timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT shared_capabilities_digest_check CHECK (((digest ~ '^[0-9a-f]{64}$'::text) AND (source_digest ~ '^[0-9a-f]{64}$'::text))),
    CONSTRAINT shared_capabilities_index_state_check CHECK ((index_state = ANY (ARRAY['waiting'::text, 'published'::text, 'removed'::text]))),
    CONSTRAINT shared_capabilities_kind_check CHECK ((kind = ANY (ARRAY['app'::text, 'flow'::text, 'model'::text]))),
    CONSTRAINT shared_capabilities_state_check CHECK ((state = ANY (ARRAY['shared'::text, 'withdrawn'::text]))),
    CONSTRAINT shared_capabilities_withdrawn_check CHECK (((state = 'withdrawn'::text) = (withdrawn_at IS NOT NULL)))
);

CREATE TABLE public.shared_capability_reviews (
    tenant text NOT NULL,
    id text NOT NULL,
    kind text NOT NULL,
    source_id text NOT NULL,
    source_version text NOT NULL,
    digest text NOT NULL,
    role text NOT NULL,
    outcome text NOT NULL,
    judged_by text NOT NULL,
    reviewer text NOT NULL,
    author text NOT NULL,
    instruction text NOT NULL,
    instruction_sha256 text NOT NULL,
    findings jsonb NOT NULL,
    evidence jsonb NOT NULL,
    requested_by text NOT NULL,
    created_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT shared_capability_reviews_kind_check CHECK ((kind = ANY (ARRAY['flow'::text, 'model'::text]))),
    CONSTRAINT shared_capability_reviews_outcome_check CHECK ((outcome = ANY (ARRAY['passed'::text, 'failed'::text, 'not_applicable'::text]))),
    CONSTRAINT shared_capability_reviews_reviewer_check CHECK ((reviewer <> author)),
    CONSTRAINT shared_capability_reviews_role_check CHECK ((role = ANY (ARRAY['architecture'::text, 'security'::text, 'behaviour'::text, 'interface'::text, 'economics'::text])))
);

CREATE TABLE public.shared_capability_uses (
    tenant text NOT NULL,
    id text NOT NULL,
    capability text NOT NULL,
    kind text NOT NULL,
    name text NOT NULL,
    version text NOT NULL,
    digest text NOT NULL,
    publisher text NOT NULL,
    license text NOT NULL,
    title jsonb NOT NULL,
    environment text NOT NULL,
    target_id text NOT NULL,
    target_digest text NOT NULL,
    open_inputs jsonb NOT NULL,
    taken_by text NOT NULL,
    taken_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT shared_capability_uses_digest_check CHECK (((digest ~ '^[0-9a-f]{64}$'::text) AND (target_digest ~ '^[0-9a-f]{64}$'::text))),
    CONSTRAINT shared_capability_uses_kind_check CHECK ((kind = ANY (ARRAY['app'::text, 'flow'::text, 'model'::text])))
);

CREATE TABLE public.shop_environments (
    tenant text NOT NULL,
    live_tenant text NOT NULL,
    name text NOT NULL,
    baseline jsonb NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    preview_owner text,
    preview_until timestamp with time zone,
    CONSTRAINT preview_owner_expiry CHECK (((preview_owner IS NULL) = (preview_until IS NULL))),
    CONSTRAINT shop_environments_check CHECK ((tenant <> live_tenant))
);

CREATE TABLE public.shop_move_parts (
    tenant text NOT NULL,
    move_id text NOT NULL,
    direction text NOT NULL,
    seq integer NOT NULL,
    content bytea NOT NULL,
    CONSTRAINT shop_move_parts_content_check CHECK (((octet_length(content) >= 1) AND (octet_length(content) <= 4194304))),
    CONSTRAINT shop_move_parts_seq_check CHECK ((seq >= 0))
);

CREATE TABLE public.shop_moves (
    tenant text NOT NULL,
    id text NOT NULL,
    direction text NOT NULL,
    state text NOT NULL,
    target_key text DEFAULT ''::text NOT NULL,
    digest text,
    size bigint DEFAULT 0 NOT NULL,
    fence bigint,
    status_before text DEFAULT 'active'::text NOT NULL,
    owner_account text,
    retention_days integer DEFAULT 30 NOT NULL,
    report jsonb DEFAULT '{}'::jsonb NOT NULL,
    pages jsonb,
    error text,
    created_by text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    confirmed_at timestamp with time zone,
    opened_at timestamp with time zone,
    delete_after timestamp with time zone,
    deleted_at timestamp with time zone,
    available_at timestamp with time zone DEFAULT now() NOT NULL,
    attempts integer DEFAULT 0 NOT NULL,
    lease uuid,
    lease_until timestamp with time zone,
    CONSTRAINT shop_moves_direction_check CHECK ((((direction = 'out'::text) AND (state = ANY (ARRAY['freezing'::text, 'packing'::text, 'ready'::text, 'confirmed'::text, 'deleting'::text, 'deleted'::text, 'cancelled'::text, 'failed'::text]))) OR ((direction = 'in'::text) AND (state = ANY (ARRAY['receiving'::text, 'checking'::text, 'arrived'::text, 'open'::text, 'refused'::text]))))),
    CONSTRAINT shop_moves_id_check CHECK ((id ~ '^[a-f0-9]{32}$'::text)),
    CONSTRAINT shop_moves_retention_check CHECK (((retention_days >= 1) AND (retention_days <= 365))),
    CONSTRAINT shop_moves_size_check CHECK ((size >= 0))
);

CREATE TABLE public.shop_releases (
    id text NOT NULL,
    live_tenant text NOT NULL,
    environment text NOT NULL,
    selections jsonb NOT NULL,
    actor text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE public.simulated_bookings (
    tenant text NOT NULL,
    run_id text NOT NULL,
    number integer NOT NULL,
    record jsonb NOT NULL,
    work jsonb,
    CONSTRAINT simulated_bookings_number_check CHECK ((number > 0)),
    CONSTRAINT simulated_bookings_record_check CHECK ((jsonb_typeof(record) = 'object'::text))
);

CREATE TABLE public.simulated_members (
    tenant text NOT NULL,
    id text NOT NULL,
    run_id text NOT NULL,
    role text NOT NULL,
    digest text NOT NULL,
    permissions jsonb,
    expires_at timestamp with time zone NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT simulated_members_digest_check CHECK ((digest ~ '^[a-f0-9]{64}$'::text)),
    CONSTRAINT simulated_members_permissions_check CHECK (((permissions IS NULL) OR (jsonb_typeof(permissions) = 'array'::text))),
    CONSTRAINT simulated_members_role_check CHECK ((role ~ '^[a-z][a-z_]{0,31}$'::text))
);

CREATE TABLE public.storefront_listing (
    tenant text NOT NULL,
    chain_key text NOT NULL,
    product_id text NOT NULL,
    hidden_channels text[] DEFAULT '{}'::text[] NOT NULL,
    category text NOT NULL,
    category_ids text[] DEFAULT '{}'::text[] NOT NULL,
    name_sort text NOT NULL,
    search_text text NOT NULL,
    option_text text DEFAULT ''::text NOT NULL,
    document tsvector NOT NULL,
    prices jsonb DEFAULT '{}'::jsonb NOT NULL,
    price_min numeric,
    price_max numeric,
    available boolean NOT NULL,
    facets text[] DEFAULT '{}'::text[] NOT NULL,
    created_at timestamp with time zone NOT NULL,
    sales bigint DEFAULT 0 NOT NULL,
    source_revision bigint NOT NULL,
    projected_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL
);

CREATE TABLE public.storefront_listing_dirty (
    tenant text NOT NULL,
    product_id text NOT NULL,
    queued_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    writer xid8 DEFAULT pg_current_xact_id() NOT NULL
);

CREATE TABLE public.storefront_listing_names (
    tenant text NOT NULL,
    chain_key text NOT NULL,
    facet_key text NOT NULL,
    name text NOT NULL
);

CREATE TABLE public.storefront_listing_sales (
    tenant text NOT NULL,
    product_id text NOT NULL,
    units bigint DEFAULT 0 NOT NULL
);

CREATE TABLE public.storefront_listing_state (
    tenant text NOT NULL,
    digest text NOT NULL,
    status text NOT NULL,
    chains jsonb DEFAULT '[]'::jsonb NOT NULL,
    served_chains jsonb DEFAULT '[]'::jsonb NOT NULL,
    cursor text DEFAULT ''::text NOT NULL,
    started_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    ready_at timestamp with time zone,
    CONSTRAINT storefront_listing_state_status_check CHECK ((status = ANY (ARRAY['building'::text, 'sweeping'::text, 'ready'::text])))
);

CREATE TABLE public.studio_views (
    tenant text NOT NULL,
    id text NOT NULL,
    owner_id text,
    private_to text,
    shared_role text,
    titles jsonb NOT NULL,
    definition jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT studio_views_audience_check CHECK (((shared_role IS NULL) = (private_to IS NOT NULL))),
    CONSTRAINT studio_views_revision_check CHECK ((revision > 0)),
    CONSTRAINT studio_views_size_check CHECK (((pg_column_size(definition) <= 16384) AND (pg_column_size(titles) <= 8192)))
);

CREATE TABLE public.studio_workspace_versions (
    tenant text NOT NULL,
    user_id text NOT NULL,
    revision bigint NOT NULL,
    data jsonb NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE public.studio_workspaces (
    tenant text NOT NULL,
    user_id text NOT NULL,
    revision bigint NOT NULL,
    data jsonb NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT studio_workspaces_data_check CHECK ((pg_column_size(data) <= 32768)),
    CONSTRAINT studio_workspaces_revision_check CHECK ((revision > 0))
);

CREATE TABLE public.tasks (
    id text NOT NULL,
    tenant text NOT NULL,
    proposal jsonb NOT NULL,
    applied boolean DEFAULT false NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    applied_at timestamp with time zone,
    run_state text,
    run_request jsonb,
    run_actor text,
    run_key text,
    run_fingerprint text,
    run_scopes jsonb,
    run_credential text,
    run_personal boolean DEFAULT false NOT NULL,
    run_checkpoint jsonb DEFAULT '{}'::jsonb NOT NULL,
    run_pending text,
    run_lease text,
    run_until timestamp with time zone,
    run_revision bigint DEFAULT 1 NOT NULL,
    run_error jsonb,
    run_updated timestamp with time zone DEFAULT now() NOT NULL,
    conversation_id text,
    run_trace text DEFAULT COALESCE(NULLIF(current_setting('veyndo.trace_id'::text, true), ''::text), replace((gen_random_uuid())::text, '-'::text, ''::text)) NOT NULL,
    run_after timestamp with time zone DEFAULT now() NOT NULL,
    run_pause boolean DEFAULT false NOT NULL,
    CONSTRAINT tasks_run_checkpoint_limit CHECK ((octet_length((run_checkpoint)::text) <= 1048576)),
    CONSTRAINT tasks_run_request_limit CHECK ((octet_length((run_request)::text) <= 32768)),
    CONSTRAINT tasks_run_state_check CHECK ((run_state = ANY (ARRAY['queued'::text, 'running'::text, 'paused'::text, 'ready'::text, 'failed'::text, 'uncertain'::text, 'cancelled'::text]))),
    CONSTRAINT tasks_run_trace_check CHECK ((run_trace ~ '^[a-f0-9]{32}$'::text))
);

CREATE TABLE public.tenant_ai_usage (
    tenant text NOT NULL,
    day date NOT NULL,
    attempts bigint NOT NULL,
    CONSTRAINT tenant_ai_usage_attempts_check CHECK ((attempts > 0))
);

CREATE TABLE public.tenant_rate_limits (
    tenant text NOT NULL,
    plan text DEFAULT 'standard'::text NOT NULL,
    overrides jsonb DEFAULT '{}'::jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    overrides_expire_at timestamp with time zone,
    CONSTRAINT tenant_rate_limits_overrides_check CHECK ((jsonb_typeof(overrides) = 'object'::text)),
    CONSTRAINT tenant_rate_limits_plan_check CHECK ((plan = ANY (ARRAY['starter'::text, 'standard'::text, 'growth'::text, 'enterprise'::text]))),
    CONSTRAINT tenant_rate_limits_revision_check CHECK ((revision > 0))
);

CREATE TABLE public.tenant_resource_limits (
    tenant text NOT NULL,
    daily_ai bigint NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    import_rows bigint,
    CONSTRAINT tenant_resource_limits_daily_ai_check CHECK (((daily_ai >= 1) AND (daily_ai <= 1000000))),
    CONSTRAINT tenant_resource_limits_revision_check CHECK ((revision > 0))
);

CREATE TABLE public.tenants (
    id text NOT NULL,
    name text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    status text DEFAULT 'active'::text NOT NULL,
    status_revision bigint DEFAULT 1 NOT NULL,
    status_updated_at timestamp with time zone DEFAULT now() NOT NULL,
    agents_stopped boolean DEFAULT false NOT NULL,
    agents_revision bigint DEFAULT 1 NOT NULL,
    CONSTRAINT tenants_agents_revision_check CHECK ((agents_revision > 0)),
    CONSTRAINT tenants_id_check CHECK ((id ~ '^[a-z0-9][a-z0-9-]{1,47}$'::text)),
    CONSTRAINT tenants_status_check CHECK ((status = ANY (ARRAY['active'::text, 'paused'::text, 'archived'::text, 'leaving'::text, 'moving'::text, 'moved'::text, 'arriving'::text])))
);

CREATE TABLE public.translation_items (
    tenant text NOT NULL,
    job_id text NOT NULL,
    product_id text NOT NULL,
    revision bigint NOT NULL,
    source jsonb NOT NULL,
    result jsonb NOT NULL,
    status text DEFAULT 'ready'::text NOT NULL,
    evidence jsonb,
    CONSTRAINT translation_evidence_budget CHECK (((evidence IS NULL) OR ((jsonb_typeof(evidence) = 'object'::text) AND (octet_length((evidence)::text) <= 8192))))
);

CREATE TABLE public.translation_jobs (
    tenant text NOT NULL,
    id text NOT NULL,
    source_locale text NOT NULL,
    target_locale text NOT NULL,
    choice jsonb NOT NULL,
    overwrite boolean DEFAULT false NOT NULL,
    status text DEFAULT 'queued'::text NOT NULL,
    cursor text DEFAULT ''::text NOT NULL,
    highwater text DEFAULT ''::text NOT NULL,
    total bigint NOT NULL,
    processed bigint DEFAULT 0 NOT NULL,
    lease text,
    lease_until timestamp with time zone,
    error text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    product_ids text[],
    run_task text,
    error_code text,
    CONSTRAINT translation_jobs_error_code_check CHECK (((error_code IS NULL) OR (error_code = 'call_interrupted'::text))),
    CONSTRAINT translation_selection_budget CHECK (((product_ids IS NULL) OR (((cardinality(product_ids) >= 1) AND (cardinality(product_ids) <= 1000)) AND (array_position(product_ids, NULL::text) IS NULL))))
);

CREATE TABLE public.usage_measurements (
    tenant text NOT NULL,
    subscription_id text NOT NULL,
    external_event_id text NOT NULL,
    source text NOT NULL,
    meter_unit text NOT NULL,
    quantity bigint NOT NULL,
    period_key text NOT NULL,
    recorded_at timestamp with time zone DEFAULT public.economic_now() NOT NULL,
    CONSTRAINT usage_measurements_quantity_check CHECK ((quantity >= 0))
);

CREATE TABLE public.usage_period_ratings (
    tenant text NOT NULL,
    subscription_id text NOT NULL,
    period_key text NOT NULL,
    tariff_version text NOT NULL,
    currency text NOT NULL,
    base_minor bigint NOT NULL,
    total_units bigint NOT NULL,
    included_units bigint NOT NULL,
    overage_units bigint NOT NULL,
    overage_minor bigint NOT NULL,
    total_minor bigint NOT NULL,
    rated_at timestamp with time zone DEFAULT public.economic_now() NOT NULL,
    pricing_terms jsonb
);

CREATE TABLE public.usage_periods (
    tenant text NOT NULL,
    period_key text NOT NULL,
    subscription_id text NOT NULL,
    rated boolean DEFAULT false NOT NULL
);

CREATE TABLE public.user_invites (
    id text NOT NULL,
    digest text NOT NULL,
    tenant text NOT NULL,
    email text NOT NULL,
    role text NOT NULL,
    created_by text NOT NULL,
    expires_at timestamp with time zone DEFAULT (now() + '24:00:00'::interval) NOT NULL,
    redeemed_at timestamp with time zone
);

CREATE TABLE public.user_sessions (
    digest text NOT NULL,
    user_id text NOT NULL,
    default_tenant text NOT NULL,
    expires_at timestamp with time zone DEFAULT (now() + '12:00:00'::interval) NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE public.vector_index_queue (
    tenant text NOT NULL,
    kind text NOT NULL,
    object_id text NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    lease text,
    lease_until timestamp with time zone,
    attempts integer DEFAULT 0 NOT NULL,
    available_at timestamp with time zone DEFAULT now() NOT NULL,
    error_code text
);

CREATE TABLE public.webhook_deliveries (
    tenant text NOT NULL,
    subscription_id text NOT NULL,
    event_id bigint NOT NULL,
    kind text NOT NULL,
    state text DEFAULT 'queued'::text NOT NULL,
    attempts integer DEFAULT 0 NOT NULL,
    lease_token uuid,
    lease_until timestamp with time zone,
    available_at timestamp with time zone DEFAULT now() NOT NULL,
    error text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    handed_off_at timestamp with time zone,
    CONSTRAINT webhook_deliveries_attempts_check CHECK ((attempts >= 0)),
    CONSTRAINT webhook_deliveries_state_check CHECK ((state = ANY (ARRAY['queued'::text, 'running'::text, 'handed_off'::text, 'skipped'::text, 'failed'::text])))
);

CREATE TABLE public.webhook_subscriptions (
    tenant text NOT NULL,
    id text NOT NULL,
    name text NOT NULL,
    url text NOT NULL,
    events jsonb NOT NULL,
    created_by text NOT NULL,
    secret_fingerprint text NOT NULL,
    active boolean DEFAULT true NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT webhook_subscriptions_events_check CHECK ((jsonb_typeof(events) = 'array'::text)),
    CONSTRAINT webhook_subscriptions_name_check CHECK (((char_length(name) >= 1) AND (char_length(name) <= 100))),
    CONSTRAINT webhook_subscriptions_revision_check CHECK ((revision >= 1)),
    CONSTRAINT webhook_subscriptions_url_check CHECK (((char_length(url) >= 8) AND (char_length(url) <= 2000)))
);

CREATE TABLE public.workspace_roles (
    tenant text NOT NULL,
    id text NOT NULL,
    data jsonb NOT NULL,
    builtin boolean DEFAULT false NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    CONSTRAINT workspace_roles_id_check CHECK ((id ~ '^[a-z][a-z0-9_]{0,31}$'::text)),
    CONSTRAINT workspace_roles_revision_check CHECK ((revision > 0))
);

CREATE TABLE veyndo_authority.configuration (
    id boolean DEFAULT true NOT NULL,
    enforced boolean DEFAULT false NOT NULL,
    system_role name,
    migration_role name NOT NULL,
    tenant_login name,
    CONSTRAINT configuration_id_check CHECK (id)
);

CREATE TABLE veyndo_authority.keys (
    id text NOT NULL,
    secret bytea NOT NULL,
    active boolean NOT NULL,
    verify_until timestamp with time zone,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT keys_secret_check CHECK ((octet_length(secret) = 32))
);

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.agent_gateway_settings FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.agent_identity_keys FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.agent_link_purchases FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.agent_links FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.agent_payment_approvals FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.agent_payment_policies FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.agent_payments FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.ai_price_budget FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.api_idempotency_keys FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.app_action_log FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.app_deliveries FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.app_evidence FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.app_jobs FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.app_models FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.app_packages FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.app_record_named_versions FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.app_record_versions FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.app_records FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.app_schedule_runs FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.app_schedules FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.app_schema_history FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.app_storage_usage FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.app_versions FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.app_webhook_receipts FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.automation_inputs FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.b2b_approvals FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.b2b_budget_allocations FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.b2b_catalog FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.b2b_companies FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.b2b_lists FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.b2b_members FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.b2b_quotes FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.b2b_units FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.business_model_agreements FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.business_model_definitions FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.business_origins FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.capacity_allocations FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.capacity_pools FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.carts FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.catalog_import_rows FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.catalog_imports FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.categories FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.chat_messages FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.commerce_customer_groups FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.commerce_flows FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.commerce_overrides FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.commerce_promotions FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.commerce_rules FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.commerce_settings FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.commerce_write_authority FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.company_logos FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.company_overrides FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.connector_stripe_accounts FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.connector_stripe_events FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.connector_stripe_instruments FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.connector_stripe_intents FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.connector_stripe_operations FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.consumer_request_reviews FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.consumer_requests FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.conversations FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.currency_price_jobs FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.custom_types FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.customer_addresses FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.customers FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.developer_modules FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.entity_history FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.experiences FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.exposures FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.extensions FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.failed_builds FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.flow_jobs FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.flow_steps FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence('job', 'flow_jobs', 'id');

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.glass_audit_screenshots FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.glass_browser_audits FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.glass_build_runs FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.glass_deployments FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.glass_experience_artifacts FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.hosted_frontends FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.intelligence_assignments FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.intelligence_experiments FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.intelligence_goals FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.inventory_reservations FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.kernel_agreement_acts FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.kernel_agreement_terms FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.kernel_agreements FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.kernel_allocations FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.kernel_amendments FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.kernel_attestations FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.kernel_billing_schedule FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.kernel_evaluator_registry FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.kernel_ledger_accounts FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.kernel_ledger_entries FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.kernel_ledger_transactions FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.kernel_mandate_approvals FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.kernel_mandate_spend FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.kernel_mandates FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.kernel_meter_readings FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.kernel_model_locks FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.kernel_obligation_edges FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.kernel_obligations FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.kernel_offers FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.kernel_outbox_effects FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.kernel_principals FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.kernel_quotes FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.kernel_resource_pools FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.kernel_state_events FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.knowledge_chunks FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.knowledge_documents FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.knowledge_hypotheses FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.knowledge_nodes FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.knowledge_receipts FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.knowledge_relation_history FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.knowledge_relations FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.legal_acceptances FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.media_jobs FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.observed_pairs FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.onx_deliveries FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.onx_partners FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.onx_receipts FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.order_activity FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.order_downloads FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.order_entitlements FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.order_inventory_reservations FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.order_receipts FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.order_rentals FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.order_settlement_repayments FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.order_settlement_splits FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.order_state_machines FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.order_transition_requests FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.orders FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.outbox FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.outbox_checkpoints FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.outbox_subscriber_failures FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.page_media FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.pair_evidence FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.payment_attempts FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.payment_consents FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.payment_disputes FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.payment_inbox FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.payment_instruments FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.payment_jobs FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.payment_provider_accounts FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.payment_receipt_claims FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.payment_refunds FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.payment_risk_assessments FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.payment_risk_policies FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.payment_subscription_cycles FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.payment_subscription_plans FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.payment_subscriptions FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.payment_terminal_readers FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.personal_agents FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.policy FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.privacy_consent_log FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.privacy_consents FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.private_preferences FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.product_assets FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.product_categories FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.product_channel_visibility FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.product_feed_products FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.product_feed_suggestions FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.product_feeds FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.product_reviews FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.product_translations FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.products FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.projections FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.promotion_uses FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.receipt_counters FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.receipt_settings FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.release_manifests FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.release_unit_values FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.sales_channels FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.session_signal_events FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.session_signals FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.shared_capability_uses FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.tasks FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.translation_items FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.translation_jobs FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.usage_measurements FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.usage_period_ratings FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.webhook_deliveries FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.webhook_subscriptions FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE INSERT OR DELETE OR UPDATE ON public.workspace_roles FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_fence();

CREATE TRIGGER a_shop_fence BEFORE UPDATE ON public.tenants FOR EACH ROW EXECUTE FUNCTION public.veyndo_shop_row_fence();

CREATE TRIGGER agent_link_purchases_limit AFTER INSERT OR UPDATE OF status ON public.agent_link_purchases FOR EACH ROW EXECUTE FUNCTION public.customers_adopt_link_purchase();

CREATE TRIGGER agent_links_limit AFTER INSERT OR DELETE OR UPDATE OF status, order_limit_minor, period, period_limit_minor, currency, approval_mode ON public.agent_links FOR EACH ROW EXECUTE FUNCTION public.customers_link_changed();

CREATE TRIGGER app_record_prepare BEFORE INSERT OR UPDATE ON public.app_records FOR EACH ROW EXECUTE FUNCTION public.app_record_prepare();

CREATE TRIGGER app_record_project AFTER INSERT OR DELETE OR UPDATE ON public.app_records FOR EACH ROW EXECUTE FUNCTION public.app_record_project();

CREATE TRIGGER b2b_budget_allocations_limit AFTER INSERT OR UPDATE OF released ON public.b2b_budget_allocations FOR EACH ROW EXECUTE FUNCTION public.b2b_adopt_allocation();

CREATE TRIGGER b2b_units_limit AFTER INSERT OR UPDATE OF data ON public.b2b_units FOR EACH ROW EXECUTE FUNCTION public.b2b_unit_changed();

CREATE TRIGGER category_tree_sync AFTER INSERT OR DELETE OR UPDATE ON public.categories FOR EACH ROW EXECUTE FUNCTION public.category_tree_sync();

CREATE TRIGGER cognitive_document_intake AFTER INSERT OR UPDATE ON public.knowledge_chunks FOR EACH ROW EXECUTE FUNCTION public.cognitive_source_changed('document');

CREATE TRIGGER cognitive_product_insert AFTER INSERT ON public.products REFERENCING NEW TABLE AS changed_new FOR EACH STATEMENT EXECUTE FUNCTION public.cognitive_products_changed();

CREATE TRIGGER cognitive_product_update AFTER UPDATE ON public.products REFERENCING OLD TABLE AS changed_old NEW TABLE AS changed_new FOR EACH STATEMENT EXECUTE FUNCTION public.cognitive_products_changed();

CREATE TRIGGER cognitive_relation_write BEFORE INSERT OR DELETE OR UPDATE ON public.knowledge_relations FOR EACH ROW EXECUTE FUNCTION public.cognitive_relation_write();

CREATE TRIGGER cognitive_status_errors AFTER INSERT OR DELETE OR UPDATE OF error_code, tenant ON public.embedding_jobs FOR EACH ROW EXECUTE FUNCTION public.cognitive_error_delta();

CREATE TRIGGER cognitive_status_index_delete AFTER DELETE ON public.semantic_products REFERENCING OLD TABLE AS changed FOR EACH STATEMENT EXECUTE FUNCTION public.cognitive_status_batch();

CREATE TRIGGER cognitive_status_index_insert AFTER INSERT ON public.semantic_products REFERENCING NEW TABLE AS changed FOR EACH STATEMENT EXECUTE FUNCTION public.cognitive_status_batch();

CREATE TRIGGER cognitive_status_pending_delete AFTER DELETE ON public.embedding_jobs REFERENCING OLD TABLE AS changed FOR EACH STATEMENT EXECUTE FUNCTION public.cognitive_status_batch();

CREATE TRIGGER cognitive_status_pending_insert AFTER INSERT ON public.embedding_jobs REFERENCING NEW TABLE AS changed FOR EACH STATEMENT EXECUTE FUNCTION public.cognitive_status_batch();

CREATE TRIGGER cognitive_vector_digest BEFORE INSERT OR UPDATE OF embedding ON public.semantic_products FOR EACH ROW EXECUTE FUNCTION public.cognitive_vector_digest();

CREATE TRIGGER commerce_overrides_cache_version BEFORE INSERT OR UPDATE ON public.commerce_overrides FOR EACH ROW EXECUTE FUNCTION public.stamp_read_context();

CREATE TRIGGER commerce_settings_cache_version BEFORE INSERT OR UPDATE ON public.commerce_settings FOR EACH ROW EXECUTE FUNCTION public.stamp_read_context();

CREATE TRIGGER document_index_outbox AFTER INSERT OR DELETE OR UPDATE ON public.knowledge_chunks FOR EACH ROW EXECUTE FUNCTION public.queue_vector_index('document');

CREATE TRIGGER exact_prices_sync BEFORE INSERT OR UPDATE ON public.products FOR EACH ROW EXECUTE FUNCTION public.products_exact_prices();

CREATE TRIGGER forget_steps AFTER UPDATE OF definition ON public.flow_jobs FOR EACH ROW EXECUTE FUNCTION public.forget_flow_steps();

CREATE TRIGGER guard_sandbox_clock BEFORE INSERT OR DELETE OR UPDATE ON public.sandbox_clocks FOR EACH ROW EXECUTE FUNCTION public.guard_sandbox_clock();

CREATE TRIGGER history_after AFTER INSERT OR DELETE OR UPDATE ON public.b2b_approvals FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('b2bApproval', 'id');

CREATE TRIGGER history_after AFTER INSERT OR DELETE OR UPDATE ON public.b2b_catalog FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('b2bUnit', 'unit_id');

CREATE TRIGGER history_after AFTER INSERT OR DELETE OR UPDATE ON public.b2b_companies FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('b2bCompany', 'id');

CREATE TRIGGER history_after AFTER INSERT OR DELETE OR UPDATE ON public.b2b_lists FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('b2bList', 'id');

CREATE TRIGGER history_after AFTER INSERT OR DELETE OR UPDATE ON public.b2b_members FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('b2bUnit', 'unit_id');

CREATE TRIGGER history_after AFTER INSERT OR DELETE OR UPDATE ON public.b2b_quotes FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('b2bQuote', 'id');

CREATE TRIGGER history_after AFTER INSERT OR DELETE OR UPDATE ON public.b2b_units FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('b2bUnit', 'id');

CREATE TRIGGER history_after AFTER INSERT OR DELETE OR UPDATE ON public.workspace_roles FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('role', 'id');

CREATE TRIGGER history_before BEFORE INSERT OR DELETE OR UPDATE ON public.automation_inputs FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('input', 'id');

CREATE TRIGGER history_before BEFORE INSERT OR DELETE OR UPDATE ON public.b2b_approvals FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('b2bApproval', 'id');

CREATE TRIGGER history_before BEFORE INSERT OR DELETE OR UPDATE ON public.b2b_catalog FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('b2bUnit', 'unit_id');

CREATE TRIGGER history_before BEFORE INSERT OR DELETE OR UPDATE ON public.b2b_companies FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('b2bCompany', 'id');

CREATE TRIGGER history_before BEFORE INSERT OR DELETE OR UPDATE ON public.b2b_lists FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('b2bList', 'id');

CREATE TRIGGER history_before BEFORE INSERT OR DELETE OR UPDATE ON public.b2b_members FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('b2bUnit', 'unit_id');

CREATE TRIGGER history_before BEFORE INSERT OR DELETE OR UPDATE ON public.b2b_quotes FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('b2bQuote', 'id');

CREATE TRIGGER history_before BEFORE INSERT OR DELETE OR UPDATE ON public.b2b_units FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('b2bUnit', 'id');

CREATE TRIGGER history_before BEFORE INSERT OR DELETE OR UPDATE ON public.categories FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('category', 'id');

CREATE TRIGGER history_before BEFORE INSERT OR DELETE OR UPDATE ON public.commerce_flows FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('flow', 'id');

CREATE TRIGGER history_before BEFORE INSERT OR DELETE OR UPDATE ON public.commerce_overrides FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('checkoutChannel', 'channel_id');

CREATE TRIGGER history_before BEFORE INSERT OR DELETE OR UPDATE ON public.commerce_promotions FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('promotion', 'id');

CREATE TRIGGER history_before BEFORE INSERT OR DELETE OR UPDATE ON public.commerce_rules FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('rule', 'id');

CREATE TRIGGER history_before BEFORE INSERT OR DELETE OR UPDATE ON public.commerce_settings FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('settings', 'tenant');

CREATE TRIGGER history_before BEFORE INSERT OR DELETE OR UPDATE ON public.company_overrides FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('companyChannel', 'channel_id');

CREATE TRIGGER history_before BEFORE INSERT OR DELETE OR UPDATE ON public.customer_addresses FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('customer', 'email');

CREATE TRIGGER history_before BEFORE INSERT OR DELETE OR UPDATE ON public.customers FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('customer', 'email');

CREATE TRIGGER history_before BEFORE INSERT OR DELETE OR UPDATE ON public.orders FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('order', 'id');

CREATE TRIGGER history_before BEFORE INSERT OR DELETE OR UPDATE ON public.product_categories FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('product', 'product_id');

CREATE TRIGGER history_before BEFORE INSERT OR DELETE OR UPDATE ON public.product_channel_visibility FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('product', 'product_id');

CREATE TRIGGER history_before BEFORE INSERT OR DELETE OR UPDATE ON public.product_translations FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('product', 'product_id');

CREATE TRIGGER history_before BEFORE INSERT OR DELETE OR UPDATE ON public.products FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('product', 'id');

CREATE TRIGGER history_before BEFORE INSERT OR DELETE OR UPDATE ON public.receipt_settings FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('company', 'tenant');

CREATE TRIGGER history_before BEFORE INSERT OR DELETE OR UPDATE ON public.sales_channels FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('channel', 'id');

CREATE TRIGGER history_before BEFORE INSERT OR DELETE OR UPDATE ON public.workspace_roles FOR EACH ROW EXECUTE FUNCTION public.capture_entity_history('role', 'id');

CREATE TRIGGER history_before BEFORE INSERT OR UPDATE ON public.knowledge_documents FOR EACH ROW WHEN ((new.origin_kind IS NULL)) EXECUTE FUNCTION public.capture_entity_history('source', 'id');

CREATE TRIGGER history_before_delete BEFORE DELETE ON public.knowledge_documents FOR EACH ROW WHEN ((old.origin_kind IS NULL)) EXECUTE FUNCTION public.capture_entity_history('source', 'id');

CREATE TRIGGER intelligence_capture_clock BEFORE INSERT OR UPDATE ON public.payment_attempts FOR EACH ROW EXECUTE FUNCTION public.intelligence_capture_clock();

CREATE TRIGGER kernel_agreement_terms_history AFTER INSERT ON public.kernel_agreement_terms FOR EACH ROW EXECUTE FUNCTION public.kernel_record_amended_terms();

CREATE TRIGGER kernel_agreements_names AFTER INSERT ON public.kernel_agreements FOR EACH ROW EXECUTE FUNCTION public.kernel_keep_agreement_names();

CREATE TRIGGER knowledge_chunk_words_changed AFTER INSERT OR UPDATE OF text ON public.knowledge_chunks FOR EACH ROW EXECUTE FUNCTION public.knowledge_chunk_words();

CREATE TRIGGER knowledge_product_words_changed AFTER INSERT OR UPDATE OF name, description ON public.products FOR EACH ROW EXECUTE FUNCTION public.knowledge_product_words();

CREATE TRIGGER languages_cache_version AFTER DELETE OR UPDATE OR TRUNCATE ON public.languages FOR EACH STATEMENT EXECUTE FUNCTION public.stamp_language_registry();

CREATE TRIGGER languages_insert_cache_version AFTER INSERT ON public.languages REFERENCING NEW TABLE AS changed_languages FOR EACH STATEMENT EXECUTE FUNCTION public.stamp_new_languages();

CREATE TRIGGER order_document_quota AFTER INSERT OR DELETE OR UPDATE ON public.order_receipts FOR EACH ROW EXECUTE FUNCTION public.order_document_accounting();

CREATE TRIGGER order_product_sales AFTER INSERT ON public.orders REFERENCING NEW TABLE AS new_rows FOR EACH STATEMENT EXECUTE FUNCTION public.order_product_sales_log();

CREATE TRIGGER order_totals_capture AFTER INSERT OR DELETE OR UPDATE ON public.orders FOR EACH ROW EXECUTE FUNCTION public.order_totals_capture();

CREATE TRIGGER outbox_cache_notification AFTER INSERT ON public.outbox FOR EACH ROW EXECUTE FUNCTION public.notify_outbox_cache();

CREATE TRIGGER overrides_cache_event AFTER INSERT OR UPDATE ON public.commerce_overrides FOR EACH ROW EXECUTE FUNCTION public.emit_read_cache_event();

CREATE TRIGGER prepare_outbox_delivery BEFORE INSERT ON public.outbox FOR EACH ROW EXECUTE FUNCTION public.prepare_outbox_delivery();

CREATE TRIGGER product_content_clock BEFORE UPDATE ON public.products FOR EACH ROW EXECUTE FUNCTION public.product_content_clock();

CREATE TRIGGER product_feed_delete AFTER DELETE ON public.product_categories REFERENCING OLD TABLE AS old_rows FOR EACH STATEMENT EXECUTE FUNCTION public.product_feed_mark_related();

CREATE TRIGGER product_feed_delete AFTER DELETE ON public.product_channel_visibility REFERENCING OLD TABLE AS old_rows FOR EACH STATEMENT EXECUTE FUNCTION public.product_feed_mark_related();

CREATE TRIGGER product_feed_delete AFTER DELETE ON public.product_translations REFERENCING OLD TABLE AS old_rows FOR EACH STATEMENT EXECUTE FUNCTION public.product_feed_mark_related();

CREATE TRIGGER product_feed_delete AFTER DELETE ON public.products REFERENCING OLD TABLE AS old_rows FOR EACH STATEMENT EXECUTE FUNCTION public.product_feed_mark_products();

CREATE TRIGGER product_feed_insert AFTER INSERT ON public.product_categories REFERENCING NEW TABLE AS new_rows FOR EACH STATEMENT EXECUTE FUNCTION public.product_feed_mark_related();

CREATE TRIGGER product_feed_insert AFTER INSERT ON public.product_channel_visibility REFERENCING NEW TABLE AS new_rows FOR EACH STATEMENT EXECUTE FUNCTION public.product_feed_mark_related();

CREATE TRIGGER product_feed_insert AFTER INSERT ON public.product_translations REFERENCING NEW TABLE AS new_rows FOR EACH STATEMENT EXECUTE FUNCTION public.product_feed_mark_related();

CREATE TRIGGER product_feed_insert AFTER INSERT ON public.products REFERENCING NEW TABLE AS new_rows FOR EACH STATEMENT EXECUTE FUNCTION public.product_feed_mark_products();

CREATE TRIGGER product_feed_update AFTER UPDATE ON public.product_categories REFERENCING OLD TABLE AS old_rows NEW TABLE AS new_rows FOR EACH STATEMENT EXECUTE FUNCTION public.product_feed_mark_related();

CREATE TRIGGER product_feed_update AFTER UPDATE ON public.product_channel_visibility REFERENCING OLD TABLE AS old_rows NEW TABLE AS new_rows FOR EACH STATEMENT EXECUTE FUNCTION public.product_feed_mark_related();

CREATE TRIGGER product_feed_update AFTER UPDATE ON public.product_translations REFERENCING OLD TABLE AS old_rows NEW TABLE AS new_rows FOR EACH STATEMENT EXECUTE FUNCTION public.product_feed_mark_related();

CREATE TRIGGER product_feed_update AFTER UPDATE ON public.products REFERENCING OLD TABLE AS old_rows NEW TABLE AS new_rows FOR EACH STATEMENT EXECUTE FUNCTION public.product_feed_mark_products();

CREATE TRIGGER product_review_stats_capture AFTER INSERT OR DELETE OR UPDATE ON public.product_reviews FOR EACH ROW EXECUTE FUNCTION public.product_review_stats_capture();

CREATE TRIGGER product_review_stats_regroup AFTER UPDATE OF parent_id ON public.products FOR EACH ROW WHEN ((old.parent_id IS DISTINCT FROM new.parent_id)) EXECUTE FUNCTION public.product_review_stats_regroup();

CREATE TRIGGER register_outbox_subscribers AFTER INSERT ON public.tenants FOR EACH ROW EXECUTE FUNCTION public.register_outbox_subscribers();

CREATE TRIGGER register_outbox_tenant AFTER INSERT ON public.outbox FOR EACH ROW EXECUTE FUNCTION public.register_outbox_tenant();

CREATE TRIGGER semantic_index_outbox AFTER INSERT OR DELETE OR UPDATE ON public.semantic_products FOR EACH ROW EXECUTE FUNCTION public.queue_vector_index('product');

CREATE TRIGGER settings_cache_event AFTER INSERT OR UPDATE ON public.commerce_settings FOR EACH ROW EXECUTE FUNCTION public.emit_read_cache_event();

CREATE TRIGGER storefront_listing_delete AFTER DELETE ON public.product_categories REFERENCING OLD TABLE AS old_rows FOR EACH STATEMENT EXECUTE FUNCTION public.storefront_listing_mark_related();

CREATE TRIGGER storefront_listing_delete AFTER DELETE ON public.product_channel_visibility REFERENCING OLD TABLE AS old_rows FOR EACH STATEMENT EXECUTE FUNCTION public.storefront_listing_mark_related();

CREATE TRIGGER storefront_listing_delete AFTER DELETE ON public.product_translations REFERENCING OLD TABLE AS old_rows FOR EACH STATEMENT EXECUTE FUNCTION public.storefront_listing_mark_related();

CREATE TRIGGER storefront_listing_delete AFTER DELETE ON public.products REFERENCING OLD TABLE AS old_rows FOR EACH STATEMENT EXECUTE FUNCTION public.storefront_listing_mark_products();

CREATE TRIGGER storefront_listing_insert AFTER INSERT ON public.product_categories REFERENCING NEW TABLE AS new_rows FOR EACH STATEMENT EXECUTE FUNCTION public.storefront_listing_mark_related();

CREATE TRIGGER storefront_listing_insert AFTER INSERT ON public.product_channel_visibility REFERENCING NEW TABLE AS new_rows FOR EACH STATEMENT EXECUTE FUNCTION public.storefront_listing_mark_related();

CREATE TRIGGER storefront_listing_insert AFTER INSERT ON public.product_translations REFERENCING NEW TABLE AS new_rows FOR EACH STATEMENT EXECUTE FUNCTION public.storefront_listing_mark_related();

CREATE TRIGGER storefront_listing_insert AFTER INSERT ON public.products REFERENCING NEW TABLE AS new_rows FOR EACH STATEMENT EXECUTE FUNCTION public.storefront_listing_mark_products();

CREATE TRIGGER storefront_listing_update AFTER UPDATE ON public.product_categories REFERENCING OLD TABLE AS old_rows NEW TABLE AS new_rows FOR EACH STATEMENT EXECUTE FUNCTION public.storefront_listing_mark_related();

CREATE TRIGGER storefront_listing_update AFTER UPDATE ON public.product_channel_visibility REFERENCING OLD TABLE AS old_rows NEW TABLE AS new_rows FOR EACH STATEMENT EXECUTE FUNCTION public.storefront_listing_mark_related();

CREATE TRIGGER storefront_listing_update AFTER UPDATE ON public.product_translations REFERENCING OLD TABLE AS old_rows NEW TABLE AS new_rows FOR EACH STATEMENT EXECUTE FUNCTION public.storefront_listing_mark_related();

CREATE TRIGGER storefront_listing_update AFTER UPDATE ON public.products REFERENCING OLD TABLE AS old_rows NEW TABLE AS new_rows FOR EACH STATEMENT EXECUTE FUNCTION public.storefront_listing_mark_products();

CREATE TRIGGER tasks_run_progress AFTER INSERT OR UPDATE OF run_state ON public.tasks FOR EACH ROW EXECUTE FUNCTION public.emit_agent_run_state();

CREATE TRIGGER trg_kernel_agreement_acts_immutable BEFORE DELETE OR UPDATE ON public.kernel_agreement_acts FOR EACH ROW EXECUTE FUNCTION public.kernel_reject_mutation();

CREATE TRIGGER trg_kernel_agreement_terms_immutable BEFORE DELETE OR UPDATE ON public.kernel_agreement_terms FOR EACH ROW EXECUTE FUNCTION public.kernel_reject_mutation();

CREATE TRIGGER trg_kernel_agreements_terms_fixed BEFORE UPDATE ON public.kernel_agreements FOR EACH ROW WHEN ((old.terms IS DISTINCT FROM new.terms)) EXECUTE FUNCTION public.kernel_guard_agreed_terms();

CREATE TRIGGER trg_kernel_attestations_immutable BEFORE DELETE OR UPDATE ON public.kernel_attestations FOR EACH ROW EXECUTE FUNCTION public.kernel_reject_mutation();

CREATE TRIGGER trg_kernel_ledger_entries_immutable BEFORE DELETE OR UPDATE ON public.kernel_ledger_entries FOR EACH ROW EXECUTE FUNCTION public.kernel_reject_mutation();

CREATE TRIGGER trg_kernel_ledger_tx_immutable BEFORE DELETE OR UPDATE ON public.kernel_ledger_transactions FOR EACH ROW EXECUTE FUNCTION public.kernel_reject_mutation();

CREATE TRIGGER trg_kernel_mandate_approvals_guard BEFORE DELETE OR UPDATE ON public.kernel_mandate_approvals FOR EACH ROW EXECUTE FUNCTION public.kernel_guard_mandate_approval();

CREATE TRIGGER trg_kernel_mandate_spend_immutable BEFORE DELETE OR UPDATE ON public.kernel_mandate_spend FOR EACH ROW EXECUTE FUNCTION public.kernel_reject_mutation();

CREATE TRIGGER trg_kernel_meter_readings_guard BEFORE DELETE OR UPDATE ON public.kernel_meter_readings FOR EACH ROW EXECUTE FUNCTION public.kernel_guard_meter_reading();

CREATE TRIGGER trg_kernel_obligation_edges_immutable BEFORE DELETE OR UPDATE ON public.kernel_obligation_edges FOR EACH ROW EXECUTE FUNCTION public.kernel_reject_mutation();

CREATE TRIGGER trg_kernel_obligations_due_fixed BEFORE UPDATE ON public.kernel_obligations FOR EACH ROW WHEN ((old.due_at IS DISTINCT FROM new.due_at)) EXECUTE FUNCTION public.kernel_guard_agreed_terms();

CREATE TRIGGER trg_kernel_state_events_immutable BEFORE DELETE OR UPDATE ON public.kernel_state_events FOR EACH ROW EXECUTE FUNCTION public.kernel_guard_state_event();

CREATE TRIGGER trg_kernel_state_events_publish AFTER INSERT ON public.kernel_state_events FOR EACH ROW WHEN ((new.event_type = ANY (ARRAY['agreement.committed'::text, 'obligation.satisfied'::text, 'obligation.overdue'::text, 'meter.closed'::text]))) EXECUTE FUNCTION public.publish_kernel_event();

CREATE TRIGGER trg_published_model_version_kept BEFORE UPDATE ON public.business_model_definitions FOR EACH ROW EXECUTE FUNCTION public.keep_published_model_version();

CREATE TRIGGER usage_measurements_period AFTER INSERT ON public.usage_measurements FOR EACH ROW EXECUTE FUNCTION public.pricing_keep_usage_period();

CREATE TRIGGER usage_period_ratings_period AFTER INSERT ON public.usage_period_ratings FOR EACH ROW EXECUTE FUNCTION public.pricing_keep_usage_period();

CREATE TRIGGER work_ready AFTER INSERT ON public.outbox FOR EACH ROW EXECUTE FUNCTION public.notify_work_ready();

CREATE TRIGGER work_ready AFTER INSERT OR UPDATE ON public.app_deliveries FOR EACH ROW EXECUTE FUNCTION public.notify_work_ready();

CREATE TRIGGER work_ready AFTER INSERT OR UPDATE ON public.currency_price_jobs FOR EACH ROW EXECUTE FUNCTION public.notify_work_ready();

CREATE TRIGGER work_ready AFTER INSERT OR UPDATE ON public.flow_jobs FOR EACH ROW EXECUTE FUNCTION public.notify_work_ready();

CREATE TRIGGER work_ready AFTER INSERT OR UPDATE ON public.media_jobs FOR EACH ROW EXECUTE FUNCTION public.notify_work_ready();

CREATE TRIGGER work_ready AFTER INSERT OR UPDATE ON public.payment_jobs FOR EACH ROW EXECUTE FUNCTION public.notify_work_ready();

CREATE TRIGGER work_ready AFTER INSERT OR UPDATE ON public.translation_jobs FOR EACH ROW EXECUTE FUNCTION public.notify_work_ready();

CREATE TRIGGER workspace_role_defaults AFTER INSERT ON public.tenants FOR EACH ROW EXECUTE FUNCTION public.initialize_workspace_roles();

CREATE UNIQUE INDEX agent_link_purchases_cart ON public.agent_link_purchases USING btree (tenant, link_id, cart_id, cart_revision);

CREATE UNIQUE INDEX agent_links_access ON public.agent_links USING btree (tenant, access_digest) WHERE (access_digest IS NOT NULL);

CREATE UNIQUE INDEX agent_links_code ON public.agent_links USING btree (tenant, code_digest) WHERE (code_digest IS NOT NULL);

CREATE UNIQUE INDEX agent_links_refresh ON public.agent_links USING btree (tenant, refresh_digest) WHERE (refresh_digest IS NOT NULL);

CREATE UNIQUE INDEX agent_payment_approvals_open ON public.agent_payment_approvals USING btree (tenant, cart_id, cart_revision, agent, amount_minor) WHERE (state = ANY (ARRAY['pending'::text, 'approved'::text]));

CREATE UNIQUE INDEX agent_payments_attempt ON public.agent_payments USING btree (tenant, attempt_id) WHERE (attempt_id IS NOT NULL);

CREATE UNIQUE INDEX agent_payments_mandate_once ON public.agent_payments USING btree (tenant, mandate_id) WHERE (mandate_id IS NOT NULL);

CREATE UNIQUE INDEX agent_payments_single_use ON public.agent_payments USING btree (credential_scheme, token_digest) WHERE (token_digest IS NOT NULL);

CREATE UNIQUE INDEX app_preview_owner ON public.shop_environments USING btree (live_tenant, preview_owner) WHERE (preview_owner IS NOT NULL);

CREATE UNIQUE INDEX app_record_unique ON public.app_record_indexes USING btree (tenant, app, entity, field, value_hash) WHERE is_unique;

CREATE UNIQUE INDEX connector_stripe_accounts_exclusive ON public.connector_stripe_accounts USING btree (environment, account_id) WHERE ((account_id IS NOT NULL) AND (state <> 'disconnected'::text));

CREATE UNIQUE INDEX connector_stripe_intents_remote ON public.connector_stripe_intents USING btree (environment, intent_id);

CREATE UNIQUE INDEX connector_stripe_operations_sequence ON public.connector_stripe_operations USING btree (tenant, environment, attempt_id, kind, seq);

CREATE UNIQUE INDEX developer_builds_tenant_id_key ON public.developer_builds USING btree (tenant, id);

CREATE UNIQUE INDEX intelligence_one_experiment ON public.intelligence_experiments USING btree (tenant, channel) WHERE (state = 'running'::text);

CREATE UNIQUE INDEX kernel_mandate_approvals_command_idx ON public.kernel_mandate_approvals USING btree (tenant, approver_principal_id, approved_reference) WHERE (approved_reference IS NOT NULL);

CREATE UNIQUE INDEX kernel_mandate_spend_returned ON public.kernel_mandate_spend USING btree (tenant, returns_id) WHERE (returns_id IS NOT NULL);

CREATE UNIQUE INDEX kernel_offers_on_sale ON public.kernel_offers USING btree (tenant, id) WHERE active;

CREATE UNIQUE INDEX knowledge_documents_origin ON public.knowledge_documents USING btree (tenant, origin_kind, origin_id) WHERE (origin_kind IS NOT NULL);

CREATE UNIQUE INDEX product_number_unique ON public.products USING btree (tenant, product_number);

CREATE UNIQUE INDEX scope_active_key ON veyndo_authority.keys USING btree (active) WHERE active;

CREATE UNIQUE INDEX shared_capabilities_offer_key ON public.shared_capabilities USING btree (tenant, kind, digest) WHERE (state = 'shared'::text);

CREATE UNIQUE INDEX shop_moves_leaving ON public.shop_moves USING btree (tenant) WHERE ((direction = 'out'::text) AND (state <> ALL (ARRAY['cancelled'::text, 'deleted'::text])));

CREATE UNIQUE INDEX tasks_one_conversation_run ON public.tasks USING btree (tenant, conversation_id) WHERE ((conversation_id IS NOT NULL) AND (run_state = ANY (ARRAY['queued'::text, 'running'::text, 'uncertain'::text])));

CREATE UNIQUE INDEX tasks_run_request_key ON public.tasks USING btree (tenant, run_actor, COALESCE((run_request ->> 'agentId'::text), ''::text), run_key) WHERE (run_key IS NOT NULL);

CREATE VIEW public.membership_grants WITH (security_invoker='true') AS
 SELECT m.user_id,
    m.tenant,
    m.role,
    (m.active AND COALESCE(((r.data ->> 'active'::text))::boolean, false)) AS active,
        CASE
            WHEN (m.role = 'owner'::text) THEN 'null'::jsonb
            ELSE COALESCE(NULLIF(m.permissions, 'null'::jsonb), (r.data -> 'permissions'::text), '[]'::jsonb)
        END AS permissions
   FROM (public.memberships m
     JOIN public.workspace_roles r ON (((r.tenant = m.tenant) AND (r.id = m.role))));

REVOKE ALL ON FUNCTION public.app_record_prepare() FROM PUBLIC;

REVOKE ALL ON FUNCTION public.app_record_project() FROM PUBLIC;

-- rows
COPY public.agent_gateway_settings (tenant, linking, revision, updated_by, updated_at) FROM stdin;


COPY public.agent_identity_keys (tenant, scheme, key_id, name, jwk, active, revision, created_by, created_at, updated_at) FROM stdin;


COPY public.agent_link_purchases (tenant, id, link_id, cart_id, cart_revision, amount_minor, currency, status, reason, summary, order_id, created_at, updated_at, decided_at) FROM stdin;


COPY public.agent_links (tenant, id, agent_id, customer_id, status, requested_scopes, scopes, redirect_uri, client_state, code_challenge, code_digest, code_expires_at, access_digest, access_expires_at, refresh_digest, session_digest, order_limit_minor, period, period_limit_minor, currency, approval_mode, revision, request_expires_at, created_at, updated_at, linked_at, last_used_at, revoked_at) FROM stdin;


COPY public.agent_payment_approvals (tenant, id, cart_id, cart_revision, agent, amount_minor, currency, reason, state, requested_at, decided_by, decided_at) FROM stdin;


COPY public.agent_payment_policies (tenant, agent, allowed, max_order_minor, max_day_minor, mandate_required, approval_threshold_minor, blocked_categories, revision, updated_by, updated_at) FROM stdin;


COPY public.agent_payments (tenant, id, cart_id, order_id, attempt_id, agent, identity, protocol, amount_minor, currency, credential_kind, credential_scheme, token_digest, constraints, mandate_id, mandates, approval_id, state, refusal, provider_ref, created_at, updated_at) FROM stdin;


COPY public.agent_signature_nonces (tenant, scheme, key_id, nonce, expires_at) FROM stdin;


COPY public.ai_price_budget (tenant, day, product_id, baseline_minor, currency, task_id, actor) FROM stdin;


COPY public.api_idempotency_keys (tenant, scope, key, route, fingerprint, status, content_type, response, created_at, expires_at) FROM stdin;


COPY public.app_action_log (id, tenant, app, action, actor, status, duration_ms, input_digest, created_at) FROM stdin;


COPY public.app_deliveries (tenant, app, event_id, state, attempts, lease_until, available_at, error, lease_token, last_attempt_at) FROM stdin;


COPY public.app_evidence (tenant, app, source_id, kind, title, body, source_url, metadata, digest, updated_at) FROM stdin;


COPY public.app_export_cursors (tenant, app, cursor, last_poll) FROM stdin;


COPY public.app_jobs (tenant, app, id, action, actor, permission, package_digest, request_key, input_digest, input, result, status, progress, message, lease, lease_until, started_at, created_at, updated_at, revision) FROM stdin;


COPY public.app_models (tenant, app, entity, version, definition) FROM stdin;


COPY public.app_packages (tenant, id, version, manifest, digest, active, revision, installed_at, contract) FROM stdin;


COPY public.app_record_indexes (tenant, app, entity, field, record_id, value, is_unique) FROM stdin;


COPY public.app_record_named_versions (tenant, app, entity, record_id, revision, label, fields, read_scopes, actor, source, created_at, named_at) FROM stdin;


COPY public.app_record_references (tenant, app, entity, record_id, field, "position", target_entity, target_id, product_id, customer_id, order_id, channel_id, company_id, unit_id, asset_id) FROM stdin;


COPY public.app_record_versions (tenant, app, entity, record_id, revision, fields, read_scopes, actor, source, created_at) FROM stdin;


COPY public.app_records (tenant, app, entity, id, revision, version, fields, storage_rows, storage_bytes) FROM stdin;


COPY public.app_schedule_runs (tenant, app, schedule, due, event_id) FROM stdin;


COPY public.app_schedules (tenant, app, id, definition, next_run) FROM stdin;


COPY public.app_schema_history (tenant, app, to_version, from_version, old_manifest, records, created_at) FROM stdin;


COPY public.app_service_secrets (tenant, app, kind, ciphertext, package_digest, revision, actor, rotated_at) FROM stdin;


COPY public.app_storage_usage (tenant, app, rows, bytes, updated_at) FROM stdin;


COPY public.app_surface_grants (tenant, token_hash, app, surface, actor_hash, package_digest, actions, context, expires_at) FROM stdin;


COPY public.app_versions (tenant, app, version, digest, manifest, installed_at, contract) FROM stdin;


COPY public.app_webhook_receipts (tenant, app, webhook, request_key, digest, event_id) FROM stdin;


COPY public.auth_attempt_buckets (key, window_at, attempts, blocked_until, updated_at) FROM stdin;


COPY public.automation_inputs (tenant, id, data, revision) FROM stdin;


COPY public.b2b_approvals (tenant, id, unit_id, buyer_id, cart_id, fingerprint, data, state, revision, created_at) FROM stdin;


COPY public.b2b_budget_allocations (tenant, order_id, unit_id, period_start, currency, amount_minor, released) FROM stdin;


COPY public.b2b_catalog (tenant, unit_id, product_id) FROM stdin;


COPY public.b2b_companies (tenant, id, data, revision, created_at) FROM stdin;


COPY public.b2b_lists (tenant, id, unit_id, owner_id, data, revision) FROM stdin;


COPY public.b2b_members (tenant, unit_id, customer_id, data, revision) FROM stdin;


COPY public.b2b_quotes (tenant, id, unit_id, buyer_id, cart_id, state, data, revision, created_at) FROM stdin;


COPY public.b2b_units (tenant, id, company_id, parent_id, data, revision) FROM stdin;


COPY public.bulk_export_chunks (tenant, export_id, seq, rows, body) FROM stdin;


COPY public.bulk_exports (tenant, id, resource, format, state, actor, filter, cursor, rows_written, chunks, bytes, lease, lease_until, error, created_at, updated_at, finished_at, expires_at) FROM stdin;


COPY public.business_model_agreements (tenant, agreement_id, model_id, model_version, compiled_digest, providers, obligations, open_obligations, status, revision, created_at) FROM stdin;


COPY public.business_model_definitions (tenant, model_id, version, compiled_digest, definition, created_at) FROM stdin;


COPY public.business_origins (tenant, publisher, name, version, digest, head, signature, actor, created_at) FROM stdin;


COPY public.capacity_allocations (tenant, id, resource_key, order_id, starts_at, ends_at, quantity, state, created_at, cart_id, visitor, expires_at) FROM stdin;


COPY public.capacity_pools (tenant, resource_key, total_capacity, unit, updated_at) FROM stdin;


COPY public.carts (id, tenant, token, data, revision, status, created_at, custom) FROM stdin;


COPY public.catalog_import_rows (tenant, import_id, row_no, product_id, product_number, parent_id, payload, state, errors) FROM stdin;


COPY public.catalog_imports (tenant, id, state, source, actor, approved_by, rows_total, rows_valid, rows_invalid, rows_published, reported_percent, lease, lease_until, error, created_at, updated_at, finished_at, attempts) FROM stdin;


COPY public.categories (tenant, id, parent_id, "position", data, revision, custom) FROM stdin;


COPY public.category_tree (tenant, id, parent_id, path, depth, child_count, active_child_count) FROM stdin;


COPY public.channel_metrics (tenant, channel, calls, failures, last_seen, total_ms, max_ms, timed_calls, response_counts) FROM stdin;


COPY public.channel_metrics_hourly (tenant, channel, hour, calls, failures, timed_calls, total_ms, max_ms, response_counts) FROM stdin;


COPY public.channel_previews (digest, tenant, channel, session_digest, channel_revision, alias, redeemed, expires_at) FROM stdin;


COPY public.chat_messages (id, tenant, conversation_id, role, content, data, created_at) FROM stdin;


COPY public.checkout_handoffs (digest, tenant, cart_id, expires_at, recovery_digest, recovery_origin, recovery_expires_at, consumed_at) FROM stdin;


COPY public.commerce_customer_groups (tenant, id, data, revision) FROM stdin;


COPY public.commerce_flows (tenant, id, data, revision) FROM stdin;


COPY public.commerce_overrides (tenant, channel_id, data, revision, cache_version) FROM stdin;


COPY public.commerce_promotions (tenant, id, data, revision) FROM stdin;


COPY public.commerce_rules (tenant, id, name, condition, active, revision) FROM stdin;


COPY public.commerce_settings (tenant, data, revision, cache_version) FROM stdin;


COPY public.commerce_write_authority (tenant, strict, changed_at) FROM stdin;
atelier	f	<timestamp>
workshop	f	<timestamp>

COPY public.company_logos (tenant, id, content, digest, mime, width, height, created_at) FROM stdin;


COPY public.company_overrides (tenant, channel_id, data, revision) FROM stdin;


COPY public.connector_changes (seq, tenant, app, data) FROM stdin;


COPY public.connector_config (tenant, app, data) FROM stdin;


COPY public.connector_jobs (tenant, app, id, fingerprint, state, payload, result, available, attempts, lease_id, lease_until, created_at) FROM stdin;


COPY public.connector_limits (tenant, app, day, enqueued, minute, dispatched, last_started) FROM stdin;


COPY public.connector_oauth (digest, tenant, app, data, expires_at) FROM stdin;


COPY public.connector_sources (tenant, app, id, data, updated_at) FROM stdin;


COPY public.connector_stripe_accounts (tenant, environment, ref, channel, account_id, onboarding, state, created_at, updated_at) FROM stdin;


COPY public.connector_stripe_events (tenant, environment, event_id, type, account_id, outcome, received_at, forwarded_at) FROM stdin;


COPY public.connector_stripe_instruments (tenant, environment, reference, account_id, customer_id, payment_method_id, consent_id, state, created_at) FROM stdin;


COPY public.connector_stripe_intents (tenant, environment, attempt_id, intent_id, account_ref, account_id, adapter_version, data, created_at) FROM stdin;


COPY public.connector_stripe_operations (tenant, environment, attempt_id, kind, request_key, object_id, amount_minor, seq, created_at) FROM stdin;


COPY public.consumer_request_reviews (tenant, request_id, revision, actor, state, note, created_at) FROM stdin;


COPY public.consumer_requests (tenant, id, cart_id, channel_id, kind, data, state, revision, created_at) FROM stdin;


COPY public.conversations (tenant, id, title, created_at, turn_owner, turn_until, owner_id) FROM stdin;


COPY public.currency_price_jobs (tenant, id, data, state, cursor, ceiling, processed, created_at) FROM stdin;


COPY public.custom_types (tenant, id, resources, definition, source, revision, created_by, created_at, updated_at) FROM stdin;


COPY public.customer_addresses (tenant, email, id, revision, data, created_at, updated_at) FROM stdin;


COPY public.customer_sessions (digest, tenant, email, expires_at) FROM stdin;


COPY public.customers (tenant, email, password_hash, company, group_name, profile, active, revision, created_at, id, customer_number, default_billing_address_id, default_shipping_address_id, sales_channel_id, language_id, first_login, last_login, last_payment_method_id, automation, custom) FROM stdin;


COPY public.developer_builds (id, tenant, environment, app, version, digest, manifest, prompt, provider, model, summary, state, created_at, archived, archived_at, origin, parent_digest, lineage) FROM stdin;


COPY public.developer_drafts (tenant, actor_key, id, manifest, environment, revision, updated_at, lineage) FROM stdin;


COPY public.developer_jobs (tenant, id, kind, subject, request, state, attempts, lease_owner, lease_until, result, error, runner_id, runner_signature, created_by, created_at, updated_at) FROM stdin;


COPY public.developer_modules (tenant, module, source_sha256, contract_digest, descriptor, created_by, created_at) FROM stdin;


COPY public.developer_reviews (tenant, id, build_id, build_digest, app, role, outcome, judged_by, reviewer, author, instruction, instruction_sha256, findings, evidence, requested_by, created_at) FROM stdin;


COPY public.embedding_generations (tenant, model, phase, cursor, updated_at, model_revision) FROM stdin;


COPY public.embedding_jobs (tenant, kind, object_id, revision, attempts, available_at, lease, lease_until, error_code) FROM stdin;


COPY public.embedding_turns (tenant, claimed_at) FROM stdin;


COPY public.entity_history (id, tenant, entity, entity_id, transaction_id, actor, source, reason, before_state, after_state, created_at, finalized, compact, before_patch, batch_id) FROM stdin;


COPY public.experiences (tenant, data, revision) FROM stdin;


COPY public.exposures (tenant, session, variant, propensity, rewarded, created_at, rewarded_order) FROM stdin;


COPY public.extensions (tenant, wat, digest, revision) FROM stdin;


COPY public.failed_builds (tenant, id, run_id, app, brief_digest, status, kind, pointer, detail, cost, created_at) FROM stdin;


COPY public.flow_jobs (id, tenant, flow, event_id, definition, state, lease_until, attempts, result, error, available_at, cursor, execution) FROM stdin;


COPY public.flow_steps (job, node, state, result, error, started_at, finished_at) FROM stdin;


COPY public.glass_audit_screenshots (tenant, audit_id, viewport, sha256, width_px, height_px, image) FROM stdin;


COPY public.glass_browser_audits (tenant, id, artifact_digest, build_run_id, passed, report, payload_sha256, runner_signature, runner_id, created_at) FROM stdin;


COPY public.glass_build_runs (tenant, id, role, state, step_cursor, lease_owner, lease_until, model_lock_id, model_lock_digest, project_lock_digest, contract_digest, direction_id, surface, sandbox_driver, checks, candidate_digest, error, created_at, updated_at, attempts) FROM stdin;


COPY public.glass_deployments (tenant, surface, active_digest, previous_digest, promoted_by, promoted_at, revision) FROM stdin;


COPY public.glass_experience_artifacts (tenant, digest, build_run_id, project_lock_digest, model_lock_digest, contract_digest, sdk_version, surface, direction_id, locked_regions, source_files, sbom, audit_report, signature, created_at) FROM stdin;


COPY public.hosted_frontends (alias, tenant, channel, origin, created_at, experience_alias, revision, app_id) FROM stdin;


COPY public.identity_inference_daily (email, day, calls) FROM stdin;


COPY public.identity_nonces (digest, expires_at) FROM stdin;


COPY public.integration_keys (id, tenant, user_id, digest, name, permissions, expires_at, created_at, app_id, package_digest, app_permissions, agent_budget, agent_tokens_allocated, agent_cost_allocated) FROM stdin;


COPY public.intelligence_assignments (tenant, experiment_id, cart_id, arm, baseline, created_at) FROM stdin;


COPY public.intelligence_experiments (tenant, id, channel, data, revision, state, withdrawn, actor, started_at, ends_at, created_at, final_report, goal_id, course, watch_until) FROM stdin;


COPY public.intelligence_goals (tenant, id, channel, data, revision, state, mandate_id, actor, ends_at, created_at, closed_at) FROM stdin;


COPY public.inventory_reservations (tenant, attempt_id, product_id, quantity, released) FROM stdin;


COPY public.kernel_agreement_acts (tenant, agreement_id, verb, reference, principal_id, person_ref, acted_at) FROM stdin;


COPY public.kernel_agreement_names (tenant, name, agreement_id, model_id, rank) FROM stdin;


COPY public.kernel_agreement_terms (tenant, agreement_id, terms_seq, amendment_id, terms, effective_from, created_at) FROM stdin;


COPY public.kernel_agreements (tenant, id, quote_id, offer_id, offer_version, offer_digest, model_lock_id, model_lock_digest, quote_digest, pinned_provider_digests, agreement_digest, parties, terms, state, idempotency_key, revision, created_at) FROM stdin;


COPY public.kernel_allocations (tenant, id, pool_id, holder_principal_id, agreement_id, state, quantity, slot_start, slot_end, idempotency_key, expires_at, revision, created_at) FROM stdin;


COPY public.kernel_amendments (tenant, id, agreement_id, amendment_seq, delta_dag, delta_ledger, state, proposer_principal_id, approved_by_principal_id, digest, idempotency_key, created_at, proposer_party) FROM stdin;


COPY public.kernel_attestations (tenant, id, agreement_id, obligation_id, attester_principal_id, attestation_type, proof_digest, evidence, idempotency_key, created_at, satisfies) FROM stdin;


COPY public.kernel_billing_schedule (tenant, agreement_id, period_key, close_at, available_at, attempts, last_error) FROM stdin;


COPY public.kernel_evaluator_registry (tenant, id, port_id, version, runtime_kind, artifact_digest, unit_schema, status, metadata, revision, created_at) FROM stdin;


COPY public.kernel_ledger_accounts (tenant, id, agreement_id, holder_ref, account_kind, unit, balance_minor, revision, created_at) FROM stdin;


COPY public.kernel_ledger_entries (tenant, id, transaction_id, account_id, unit, debit_minor, credit_minor, created_at) FROM stdin;


COPY public.kernel_ledger_transactions (tenant, id, agreement_id, idempotency_key, description, reversals_tx_id, created_at) FROM stdin;


COPY public.kernel_mandate_approvals (tenant, id, mandate_id, holder_principal_id, verb, subject, unit, amount_minor, action_digest, requested_at, approver_principal_id, approver_mandate_id, approved_at, approved_reference, expires_at, consumed_at, consumed_reference) FROM stdin;


COPY public.kernel_mandate_spend (tenant, id, mandate_id, acting_mandate_id, verb, reference, subject, unit, amount_minor, approval_id, recorded_at, returns_id) FROM stdin;


COPY public.kernel_mandates (tenant, id, principal_id, role, scope, delegated_from, approval_threshold_minor, budget_ceiling_minor, budget_unit, spent_minor, expires_at, active, revision, created_at, action_ceiling_minor, budget_period) FROM stdin;


COPY public.kernel_meter_readings (tenant, id, agreement_id, period_key, meter_key, quantity, unit, idempotency_key, recorded_at, period_closed) FROM stdin;


COPY public.kernel_model_locks (tenant, id, model_id, version, digest, project_lock_digest, canonical_json, status, created_at) FROM stdin;


COPY public.kernel_obligation_edges (tenant, agreement_id, from_node_id, to_node_id, edge_kind) FROM stdin;


COPY public.kernel_obligations (tenant, id, agreement_id, node_key, debtor_party, creditor_party, type_uri, payload, state, due_at, trigger_kind, revision, created_at, overdue_at) FROM stdin;


COPY public.kernel_offers (tenant, id, model_lock_id, offer_version, digest, parameters, active, created_at) FROM stdin;


COPY public.kernel_outbox_effects (tenant, id, agreement_id, obligation_id, adapter_id, action, payload, idempotency_key, state, external_ref, attempts, last_error, updated_at, created_at) FROM stdin;


COPY public.kernel_principals (tenant, id, party_ref, display_kind, metadata, revision, active, created_at) FROM stdin;


COPY public.kernel_quotes (tenant, id, offer_id, offer_version, principal_id, digest, valuation_output, currency, total_minor, expires_at, consumed, created_at) FROM stdin;


COPY public.kernel_resource_pools (tenant, id, owner, kind, resource_id, capacity, unit, metadata, revision, created_at) FROM stdin;


COPY public.kernel_state_events (tenant, seq, entity_kind, entity_id, agreement_id, event_type, payload, recorded_at, actor) FROM stdin;


COPY public.knowledge_chunk_lexemes (tenant, document_id, "position", lexeme) FROM stdin;


COPY public.knowledge_chunks (tenant, document_id, "position", text, embedding, embedding_model, locale) FROM stdin;


COPY public.knowledge_documents (tenant, id, product_id, title, content_hash, content, visibility, source_type, revision, created_at, kind, locale, translations, archived, domain, origin_kind, origin_id, origin_digest, updated_at) FROM stdin;


COPY public.knowledge_hypotheses (tenant, id, kind, evidence, state, revision, updated_at) FROM stdin;


COPY public.knowledge_index_deltas (id, tenant, indexed_products, pending_jobs) FROM stdin;


COPY public.knowledge_index_error_deltas (id, tenant, code, jobs) FROM stdin;


COPY public.knowledge_index_status (tenant, indexed_products, pending_jobs, errors) FROM stdin;
atelier	0	0	{}
workshop	0	0	{}

COPY public.knowledge_nodes (tenant, kind, id, data, revision) FROM stdin;


COPY public.knowledge_product_lexemes (tenant, product_id, lexeme) FROM stdin;


COPY public.knowledge_projections (tenant, version, requested_at, completed_at) FROM stdin;


COPY public.knowledge_receipts (tenant, event_id) FROM stdin;


COPY public.knowledge_relation_history (tenant, kind, source_id, target_id, revision, snapshot, recorded_from, recorded_until) FROM stdin;


COPY public.knowledge_relations (tenant, kind, source_id, target_id, data, source_kind, target_kind, state, revision, confidence, valid_from, valid_until, recorded_from, actor) FROM stdin;


COPY public.languages (id, locale, parent_id) FROM stdin;
11111111111111111111111111111111	de-DE	\N
22222222222222222222222222222222	fr-FR	\N
2fbb5fe2e29a4d70aa5854ce7ce3e20b	en-GB	\N
33333333333333333333333333333333	es-ES	\N
44444444444444444444444444444444	de-CH	11111111111111111111111111111111

COPY public.legal_acceptances (tenant, cart_id, data) FROM stdin;


COPY public.media_jobs (tenant, id, product_id, product_revision, request, state, asset_id, error, started_at, created_at) FROM stdin;


COPY public.memberships (user_id, tenant, role, active, permissions) FROM stdin;


COPY public.merchant_handoffs (digest, user_id, tenant, expires_at, session_digest) FROM stdin;


COPY public.merchant_identities (issuer, subject, user_id) FROM stdin;


COPY public.merchant_mfa (user_id, ciphertext, enabled, pending_ciphertext, pending_expires_at, revision, last_step, recovery_digests, updated_at) FROM stdin;


COPY public.merchant_mfa_challenges (digest, user_id, tenant, attempts, expires_at) FROM stdin;


COPY public.merchant_users (id, email, name, password_hash, created_at, password_initialized, email_verified_at, credential_revision) FROM stdin;


COPY public.oauth_clients (tenant, id, name, user_id, scopes, secret_digest, previous_secret_digest, previous_expires_at, token_lifetime_seconds, expires_at, revoked_at, revision, last_used_at, created_at) FROM stdin;


COPY public.oauth_tokens (digest, tenant, client_id, user_id, scopes, expires_at, created_at) FROM stdin;


COPY public.observed_pairs (tenant, left_id, right_id, orders, last_event, updated_at) FROM stdin;


COPY public.onx_deliveries (tenant, partner_id, event_id, type, order_id, state, attempts, created_at, delivered_at, acknowledged_at) FROM stdin;


COPY public.onx_partners (tenant, id, name, capabilities, events, sales_channel_id, locale, key_id, credential_digest, active, revision, created_at, updated_at) FROM stdin;


COPY public.onx_receipts (tenant, partner_id, tool, request_key, fingerprint, response, created_at) FROM stdin;


COPY public.order_activity (id, tenant, order_id, actor, kind, data, created_at) FROM stdin;


COPY public.order_daily_totals (tenant, day, currency, orders, revenue) FROM stdin;


COPY public.order_downloads (tenant, order_id, asset_id) FROM stdin;


COPY public.order_entitlements (tenant, id, order_id, subject_id, holder_id, state, valid_from, valid_until, max_uses, used_count, revision, created_at) FROM stdin;


COPY public.order_inventory_reservations (tenant, order_id, product_id, quantity, released_at) FROM stdin;


COPY public.order_product_sales (id, tenant, product_id, units) FROM stdin;


COPY public.order_projection_state (tenant, status, cursor_created_at, cursor_id, started_at, updated_at) FROM stdin;


COPY public.order_receipts (id, tenant, order_id, kind, number, locale, snapshot, request_key, fingerprint, created_at, content, source_app, customer_visible) FROM stdin;


COPY public.order_rentals (tenant, id, order_id, resource_key, allocation_id, state, deposit_minor, deposit_captured_minor, revision, created_at, starts_at, ends_at) FROM stdin;


COPY public.order_settlement_repayments (tenant, id, order_id, party_id, currency, currency_scale, amount_minor, reference, set_off_against, recorded_by, recorded_at) FROM stdin;


COPY public.order_settlement_splits (tenant, order_id, currency, currency_scale, gross_minor, shares, released_parties, refunded_minor, revision, updated_at, created_at, owed_back) FROM stdin;


COPY public.order_state_machines (tenant, data, revision) FROM stdin;


COPY public.order_total_deltas (id, tenant, order_id, order_created_at, day, currency, orders, revenue) FROM stdin;


COPY public.order_totals (tenant, currency, orders, revenue) FROM stdin;


COPY public.order_transition_requests (tenant, request_key, order_id, fingerprint, response, created_at) FROM stdin;


COPY public.orders (id, tenant, cart_id, idempotency_key, fingerprint, data, created_at, custom) FROM stdin;


COPY public.outbox (id, tenant, kind, data, created_at, delivered_at, attempts, available_at, dead_letter_at, error_code, payload_retired_at, subscriber_mask, dispatch_not_before, dispatch_requires_retry, trace_id, first_id) FROM stdin;


COPY public.outbox_checkpoints (tenant, subscriber, last_event_id, served_order) FROM stdin;
atelier	apps	0	0
atelier	audit	0	0
atelier	cognition	0	0
atelier	flows	0	0
workshop	apps	0	0
workshop	audit	0	0
workshop	cognition	0	0
workshop	flows	0	0

COPY public.outbox_subscriber_failures (tenant, event_id, subscriber, attempts, available_at, dead_letter_at) FROM stdin;


COPY public.outbox_tenant_dispatch (tenant, served_order) FROM stdin;


COPY public.page_media (tenant, id, filename, mime, content, digest, created_by, created_at, object_key) FROM stdin;


COPY public.pair_evidence (tenant, left_id, right_id, order_id, event_id, simulated) FROM stdin;


COPY public.payment_attempts (id, tenant, order_id, provider, adapter_version, amount_minor, currency, state, provider_order, approval_url, capture_id, refunded_minor, revision, expires_at, created_at, environment, bn_code, provider_context, currency_scale, capture_confirmed_at) FROM stdin;


COPY public.payment_consents (tenant, id, customer_id, instrument_id, scope, text_version, channel, subscription_id, granted_at, revoked_at) FROM stdin;


COPY public.payment_disputes (tenant, id, attempt_id, provider, environment, account_ref, provider_dispute_id, status, reason, amount_minor, currency, currency_scale, capture_id, withdrawn_minor, reinstated_minor, fees, evidence_due_by, network_reason_code, evidence, evidence_revision, evidence_submitted_at, opened_at, closed_at, created_at, updated_at) FROM stdin;


COPY public.payment_inbox (tenant, provider, event_id, data, received_at) FROM stdin;


COPY public.payment_instruments (tenant, id, customer_id, provider, adapter_version, account_ref, environment, method, reference, attempt_id, metadata, consent_version, state, created_at, revoked_at) FROM stdin;


COPY public.payment_jobs (id, tenant, attempt_id, operation, request, fingerprint, state, lease_until, attempts, available_at, response, error, created_at, unclear_since, checks, refused, review_since) FROM stdin;


COPY public.payment_provider_accounts (tenant, app, channel, account_ref, environment, ready, data, updated_at) FROM stdin;


COPY public.payment_receipt_claims (provider, environment, account_ref, kind, receipt_ref, tenant, attempt_id, job_key) FROM stdin;


COPY public.payment_refunds (tenant, job_id, attempt_id, provider_id, status, amount_minor) FROM stdin;


COPY public.payment_risk_assessments (tenant, id, attempt_id, order_id, status, decision, review, action, score, reasons, signals, sources, guarantee, outcome, claim, amount_minor, currency, currency_scale, agent_key, instrument_key, customer_key, held_operation, revision, decided_by, created_at, decided_at, updated_at) FROM stdin;


COPY public.payment_risk_policies (tenant, data, revision, updated_by, updated_at) FROM stdin;


COPY public.payment_subscription_cycles (tenant, subscription_id, sequence, period_start, period_end, amount_minor, status, order_id, attempt_id, attempts, next_retry_at, decline_code, action_url, created_at, updated_at) FROM stdin;


COPY public.payment_subscription_plans (tenant, product_id, interval_unit, interval_count, trial_days, retry_days, final_status, active, revision, updated_at) FROM stdin;


COPY public.payment_subscriptions (tenant, id, customer_id, instrument_id, consent_id, initial_order_id, initial_attempt_id, product_id, plan, status, amount_minor, currency, currency_scale, interval_unit, interval_count, current_period_start, current_period_end, trial_end, cancel_at_period_end, paused_at, resume_at, cancelled_at, sequence, revision, created_at, updated_at) FROM stdin;


COPY public.payment_terminal_readers (tenant, id, provider, adapter_version, environment, account_ref, channel, reader_ref, label, device_type, status, serial_number, removed_at, created_at, updated_at) FROM stdin;


COPY public.personal_agents (tenant, id, name, client_id, redirect_uris, identity, active, revision, created_by, created_at, updated_at) FROM stdin;


COPY public.platform_ai (id, revision, data, secrets, updated_by, updated_at) FROM stdin;
t	1	{}	{}	\N	<timestamp>

COPY public.platform_audit (id, actor, action, tenant, data, created_at) FROM stdin;


COPY public.platform_capacity_samples (tenant, hour, database_bytes, processes, process_slots, http_replicas) FROM stdin;


COPY public.platform_operators (user_id, active, granted_at) FROM stdin;


COPY public.policy (tenant, variant, views, purchases) FROM stdin;


COPY public.privacy_consent_log (id, tenant, cart_id, channel_id, data, created_at) FROM stdin;


COPY public.privacy_consents (tenant, cart_id, channel_id, policy_version, data, expires_at, source_cart_id) FROM stdin;


COPY public.private_preferences (tenant, cart_id, data, revision, updated_at) FROM stdin;


COPY public.product_assets (tenant, id, product_id, title, filename, mime, kind, public, content, digest, created_at, object_key) FROM stdin;


COPY public.product_categories (tenant, product_id, category_id) FROM stdin;


COPY public.product_channel_visibility (tenant, product_id, channel_id, visible) FROM stdin;


COPY public.product_feed_dirty (tenant, product_id, queued_at, writer) FROM stdin;


COPY public.product_feed_items (tenant, feed_id, item_id, product_id, seq, hash, item, valid, errors, deleted, mapped_hash, mapped_row, mapped_errors, issues, issues_at, updated_at) FROM stdin;


COPY public.product_feed_products (tenant, feed_id, product_id, included, enable_search, enable_checkout, attributes, revision, updated_at) FROM stdin;


COPY public.product_feed_runs (tenant, feed_id, id, kind, status, from_seq, to_seq, counts, message, started_at, finished_at) FROM stdin;


COPY public.product_feed_suggestions (tenant, feed_id, product_id, field, value, evidence, source, status, created_at, decided_at) FROM stdin;


COPY public.product_feeds (tenant, id, channel_id, surface, name, enabled, config, revision, digest, status, rebuild_cursor, url_secret, mapped_seq, pushed_seq, full_cursor, file_frame, last_full_at, last_delta_at, last_diagnostics_at, last_error, retry_at, created_at, updated_at) FROM stdin;


COPY public.product_review_stats (tenant, family_id, reviews, rating_sum) FROM stdin;


COPY public.product_reviews (id, tenant, product_id, session, author, rating, title, content, approved, verified, demo, created_at, source_import) FROM stdin;


COPY public.product_translations (tenant, product_id, language_id, name, description) FROM stdin;


COPY public.products (tenant, id, name, category, description, price, tax_rate, stock, revision, list_price, regulation_price, reference_price, advanced_prices, min_purchase, purchase_steps, max_purchase, parent_id, options, media, properties, delivery_days, extra, active, product_number, created_at, content_revision, price_decimal, tax_rate_decimal, list_price_decimal, regulation_price_decimal, custom) FROM stdin;


COPY public.projections (event_id, tenant, kind, data, projected_at) FROM stdin;


COPY public.promotion_uses (tenant, promotion, order_id) FROM stdin;


COPY public.read_context_versions (namespace, version) FROM stdin;
languages	<uuid>

COPY public.receipt_counters (tenant, kind, next_number) FROM stdin;


COPY public.receipt_settings (tenant, data, revision) FROM stdin;


COPY public.release_manifests (tenant, id, "position", origin, digest, document, actor, created_at) FROM stdin;


COPY public.release_unit_values (tenant, digest, value, created_at) FROM stdin;


COPY public.resource_leases (id, tenant, class, slots, expires_at, created_at) FROM stdin;


COPY public.sales_channels (tenant, id, data, revision) FROM stdin;


COPY public.sandbox_clocks (tenant, stands_at, set_at) FROM stdin;


COPY public.semantic_products (tenant, product_id, revision, embedding, embedding_model, content_hash, updated_at, vector_digest) FROM stdin;


COPY public.session_signal_events (tenant, id, session, created_at, purpose, kind, cart_id, channel_id, product_id, customer_id, dimensions, expires_at) FROM stdin;


COPY public.session_signals (tenant, session, product_id, views, cart_adds, updated_at) FROM stdin;


COPY public.shared_capabilities (tenant, id, kind, source_id, source_version, source_digest, name, version, digest, publisher, license, title, description, inputs, decisions, sentences, languages, state, offered_by, offered_at, withdrawn_by, withdrawn_at, index_model, index_state, index_attempts, index_after) FROM stdin;


COPY public.shared_capability_reviews (tenant, id, kind, source_id, source_version, digest, role, outcome, judged_by, reviewer, author, instruction, instruction_sha256, findings, evidence, requested_by, created_at) FROM stdin;


COPY public.shared_capability_uses (tenant, id, capability, kind, name, version, digest, publisher, license, title, environment, target_id, target_digest, open_inputs, taken_by, taken_at) FROM stdin;


COPY public.shop_environments (tenant, live_tenant, name, baseline, created_at, preview_owner, preview_until) FROM stdin;


COPY public.shop_move_parts (tenant, move_id, direction, seq, content) FROM stdin;


COPY public.shop_moves (tenant, id, direction, state, target_key, digest, size, fence, status_before, owner_account, retention_days, report, pages, error, created_by, created_at, updated_at, confirmed_at, opened_at, delete_after, deleted_at, available_at, attempts, lease, lease_until) FROM stdin;


COPY public.shop_releases (id, live_tenant, environment, selections, actor, created_at) FROM stdin;


COPY public.simulated_bookings (tenant, run_id, number, record, work) FROM stdin;


COPY public.simulated_members (tenant, id, run_id, role, digest, permissions, expires_at, created_at) FROM stdin;


COPY public.storefront_listing (tenant, chain_key, product_id, hidden_channels, category, category_ids, name_sort, search_text, option_text, document, prices, price_min, price_max, available, facets, created_at, sales, source_revision, projected_at) FROM stdin;


COPY public.storefront_listing_dirty (tenant, product_id, queued_at, writer) FROM stdin;


COPY public.storefront_listing_names (tenant, chain_key, facet_key, name) FROM stdin;


COPY public.storefront_listing_sales (tenant, product_id, units) FROM stdin;


COPY public.storefront_listing_state (tenant, digest, status, chains, served_chains, cursor, started_at, ready_at) FROM stdin;


COPY public.studio_views (tenant, id, owner_id, private_to, shared_role, titles, definition, revision, created_at, updated_at) FROM stdin;


COPY public.studio_workspace_versions (tenant, user_id, revision, data, created_at) FROM stdin;


COPY public.studio_workspaces (tenant, user_id, revision, data, updated_at) FROM stdin;


COPY public.tasks (id, tenant, proposal, applied, created_at, applied_at, run_state, run_request, run_actor, run_key, run_fingerprint, run_scopes, run_credential, run_personal, run_checkpoint, run_pending, run_lease, run_until, run_revision, run_error, run_updated, conversation_id, run_trace, run_after, run_pause) FROM stdin;


COPY public.tenant_ai_usage (tenant, day, attempts) FROM stdin;


COPY public.tenant_rate_limits (tenant, plan, overrides, revision, updated_at, overrides_expire_at) FROM stdin;


COPY public.tenant_resource_limits (tenant, daily_ai, revision, import_rows) FROM stdin;


COPY public.tenants (id, name, created_at, status, status_revision, status_updated_at, agents_stopped, agents_revision) FROM stdin;
atelier	Atelier	<timestamp>	active	1	<timestamp>	f	1
workshop	Workshop	<timestamp>	active	1	<timestamp>	f	1

COPY public.translation_items (tenant, job_id, product_id, revision, source, result, status, evidence) FROM stdin;


COPY public.translation_jobs (tenant, id, source_locale, target_locale, choice, overwrite, status, cursor, highwater, total, processed, lease, lease_until, error, created_at, product_ids, run_task, error_code) FROM stdin;


COPY public.usage_measurements (tenant, subscription_id, external_event_id, source, meter_unit, quantity, period_key, recorded_at) FROM stdin;


COPY public.usage_period_ratings (tenant, subscription_id, period_key, tariff_version, currency, base_minor, total_units, included_units, overage_units, overage_minor, total_minor, rated_at, pricing_terms) FROM stdin;


COPY public.usage_periods (tenant, period_key, subscription_id, rated) FROM stdin;


COPY public.user_invites (id, digest, tenant, email, role, created_by, expires_at, redeemed_at) FROM stdin;


COPY public.user_sessions (digest, user_id, default_tenant, expires_at, created_at) FROM stdin;


COPY public.vector_index_queue (tenant, kind, object_id, updated_at, revision, lease, lease_until, attempts, available_at, error_code) FROM stdin;


COPY public.webhook_deliveries (tenant, subscription_id, event_id, kind, state, attempts, lease_token, lease_until, available_at, error, created_at, handed_off_at) FROM stdin;


COPY public.webhook_subscriptions (tenant, id, name, url, events, created_by, secret_fingerprint, active, revision, created_at, updated_at) FROM stdin;


COPY public.workspace_roles (tenant, id, data, builtin, revision) FROM stdin;
atelier	admin	{"name": {"de-DE": "Administrator", "en-GB": "Admin", "es-ES": "Administrador", "fr-FR": "Administrateur"}, "active": true, "permissions": ["overview.read", "assistant.use", "automation.read", "automation.manage", "channels.read", "channels.manage", "developer.read", "developer.manage", "environments.read", "environments.manage", "knowledge.write", "ai.manage", "apps.read", "pos.use", "b2b.read", "b2b.manage", "catalog.read", "catalog.write", "orders.read", "orders.write", "customers.read", "customers.pii", "customers.write", "documents.read", "documents.create", "payments.read", "payments.manage", "team.manage", "settings.read", "settings.write", "apps.manage", "knowledge.read"]}	t	1
atelier	editor	{"name": {"de-DE": "Redakteur", "en-GB": "Editor", "es-ES": "Editor", "fr-FR": "Éditeur"}, "active": true, "permissions": ["catalog.read", "orders.read", "payments.read", "settings.read", "knowledge.read", "overview.read", "assistant.use", "automation.read", "channels.read", "environments.read", "apps.read", "catalog.write", "knowledge.write"]}	t	1
atelier	owner	{"name": {"de-DE": "Inhaber", "en-GB": "Owner", "es-ES": "Propietario", "fr-FR": "Propriétaire"}, "active": true, "permissions": ["overview.read", "assistant.use", "automation.read", "automation.manage", "channels.read", "channels.manage", "developer.read", "developer.manage", "environments.read", "environments.manage", "knowledge.write", "ai.manage", "apps.read", "pos.use", "b2b.read", "b2b.manage", "catalog.read", "catalog.write", "orders.read", "orders.write", "customers.read", "customers.pii", "customers.write", "documents.read", "documents.create", "payments.read", "payments.manage", "team.manage", "settings.read", "settings.write", "apps.manage", "knowledge.read"]}	t	1
atelier	viewer	{"name": {"de-DE": "Leser", "en-GB": "Viewer", "es-ES": "Lector", "fr-FR": "Lecteur"}, "active": true, "permissions": ["catalog.read", "orders.read", "payments.read", "settings.read", "knowledge.read", "overview.read", "assistant.use", "automation.read", "channels.read", "environments.read", "apps.read"]}	t	1
workshop	admin	{"name": {"de-DE": "Administrator", "en-GB": "Admin", "es-ES": "Administrador", "fr-FR": "Administrateur"}, "active": true, "permissions": ["overview.read", "assistant.use", "automation.read", "automation.manage", "channels.read", "channels.manage", "developer.read", "developer.manage", "environments.read", "environments.manage", "knowledge.write", "ai.manage", "apps.read", "pos.use", "b2b.read", "b2b.manage", "catalog.read", "catalog.write", "orders.read", "orders.write", "customers.read", "customers.pii", "customers.write", "documents.read", "documents.create", "payments.read", "payments.manage", "team.manage", "settings.read", "settings.write", "apps.manage", "knowledge.read"]}	t	1
workshop	editor	{"name": {"de-DE": "Redakteur", "en-GB": "Editor", "es-ES": "Editor", "fr-FR": "Éditeur"}, "active": true, "permissions": ["catalog.read", "orders.read", "payments.read", "settings.read", "knowledge.read", "overview.read", "assistant.use", "automation.read", "channels.read", "environments.read", "apps.read", "catalog.write", "knowledge.write"]}	t	1
workshop	owner	{"name": {"de-DE": "Inhaber", "en-GB": "Owner", "es-ES": "Propietario", "fr-FR": "Propriétaire"}, "active": true, "permissions": ["overview.read", "assistant.use", "automation.read", "automation.manage", "channels.read", "channels.manage", "developer.read", "developer.manage", "environments.read", "environments.manage", "knowledge.write", "ai.manage", "apps.read", "pos.use", "b2b.read", "b2b.manage", "catalog.read", "catalog.write", "orders.read", "orders.write", "customers.read", "customers.pii", "customers.write", "documents.read", "documents.create", "payments.read", "payments.manage", "team.manage", "settings.read", "settings.write", "apps.manage", "knowledge.read"]}	t	1
workshop	viewer	{"name": {"de-DE": "Leser", "en-GB": "Viewer", "es-ES": "Lector", "fr-FR": "Lecteur"}, "active": true, "permissions": ["catalog.read", "orders.read", "payments.read", "settings.read", "knowledge.read", "overview.read", "assistant.use", "automation.read", "channels.read", "environments.read", "apps.read"]}	t	1

COPY veyndo_authority.configuration (id, enforced, system_role, migration_role, tenant_login) FROM stdin;
t	f	\N	commerce	\N

veyndo_authority.keys: 1/1 active random 32-byte keys
