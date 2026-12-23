-- A release states how many agreements are open on the model version it replaces.
CREATE INDEX IF NOT EXISTS kernel_agreements_model_idx ON public.kernel_agreements (tenant, model_lock_id);
