-- Outbox wake-ups on new events only (expand, R3 background processing).
--
-- Before: `work_ready` fired on every INSERT and UPDATE of an outbox row that was not fully
-- delivered. Each of the four subscriber lanes acknowledges an event with an UPDATE, so one order
-- produced four extra `pg_notify` calls. Every notification wakes every worker of every process
-- (one LISTEN connection, broadcast), which then polls its queue for nothing, and each notifying
-- commit takes PostgreSQL's cluster-wide notification lock.
-- Now: only a new event wakes the workers. A lane acknowledgement has nothing new for anyone; a
-- failed projection waits for its backoff, which the workers' polling covers; the explicit
-- release of a quarantined event (`outbox_control::release`) already notifies itself.
-- Compatibility: the previous release relies on the same paths, so it keeps working. Contract:
-- none.
DROP TRIGGER IF EXISTS work_ready ON public.outbox;
CREATE TRIGGER work_ready AFTER INSERT ON public.outbox FOR EACH ROW EXECUTE FUNCTION public.notify_work_ready();
