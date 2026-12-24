-- veyndo:no-transaction
-- A release states how many agreements are open on the model version it replaces.
CREATE INDEX CONCURRENTLY IF NOT EXISTS kernel_agreements_model_idx ON public.kernel_agreements USING btree (tenant, model_lock_id);
