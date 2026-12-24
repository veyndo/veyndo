-- veyndo:no-transaction
-- Pause as a real state of a durable agent run (expand, V5 INT2).
--
-- * `paused` joins the allowed run states. A paused run keeps its completed checkpoints and its
--   conversation turn, holds no lease and is never claimed by a worker; only an explicit resume
--   queues it again.
-- * `run_pause` records the request while a worker still holds the run. The worker honours it at
--   its next checkpoint boundary, so a paid provider result that is already on its way is saved
--   first and never requested twice.
-- Compatibility: widening the check accepts every value the previous release writes. A worker of
-- the previous release ignores the request and finishes the run. Contract: none.
ALTER TABLE public.tasks
    ADD COLUMN IF NOT EXISTS run_pause boolean DEFAULT false NOT NULL,
    DROP CONSTRAINT IF EXISTS tasks_run_state_check,
    ADD CONSTRAINT tasks_run_state_check CHECK ((run_state = ANY (ARRAY['queued'::text, 'running'::text, 'paused'::text, 'ready'::text, 'failed'::text, 'uncertain'::text, 'cancelled'::text]))) NOT VALID;
-- veyndo:step
ALTER TABLE public.tasks VALIDATE CONSTRAINT tasks_run_state_check;
