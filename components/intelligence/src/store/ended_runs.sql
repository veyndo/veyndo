-- Runs that did not simply succeed, newest first; $3 adds customer scenarios and repaired proposals.
-- Only the models, their usage and the development outcome leave a checkpoint, and only what an experience says
-- about a run leaves its proposal.
SELECT id AS "id!", run_state AS "state!", run_request AS "request!", run_error,
       jsonb_build_object('verdict', proposal->'verdict', 'cost', proposal->'cost',
                          'proposalRepair', proposal->'proposalRepair', 'scenario', proposal->'scenario') AS "proposal!",
       (SELECT jsonb_object_agg(k, CASE WHEN k LIKE 'model-%' THEN jsonb_build_object('model', v->'model', 'usage', v->'usage') ELSE v END)
        FROM jsonb_each(run_checkpoint) AS saved(k, v)
        WHERE k LIKE 'model-%' OR k LIKE 'unusable-%' OR k LIKE 'development%') AS checkpoint
FROM tasks
WHERE tenant = ANY($1)
  AND ($2::text IS NULL OR id = $2)
  AND run_state IS NOT NULL
  AND run_request IS NOT NULL
  AND ($2 IS NOT NULL
       OR run_state IN ('failed', 'uncertain', 'cancelled')
       OR (run_state = 'ready'
           AND (proposal->'verdict'->>'kind' = 'refuse'
                OR run_checkpoint->'development'->>'outcome' IN ('exists', 'notPossible')
                OR run_checkpoint ? 'development-reverted'
                OR ($3 AND (run_request ? 'scenario' OR jsonb_typeof(proposal->'proposalRepair') = 'object')))))
ORDER BY run_updated DESC, id
LIMIT $4
