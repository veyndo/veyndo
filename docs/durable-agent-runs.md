# Saved agent work: resume without losing control

Merchant conversations submit work to the existing PostgreSQL `tasks` owner.
The Rust worker prepares the same revision-bound proposal as before. Closing the
browser or losing its HTTP response does not delete the task. A proposal still
needs native approval. Planning continuation prepares a proposal; an explicitly approved private work sequence can execute its already-reviewed native steps. [Connected work guide](agentic-workspace.md).

PR 135 passed both exact-head verification runs and is publicly deployed on
15 October. A hosted read-only task completed after browser reload and reopening
its saved conversation, reporting the actual post-purchase stock (18 and 20).
The [release evidence](evidence/database-enforcement-2026-10-15.json) records this
separately from the local worker-kill test. It does not claim unrestricted autonomous goals,
general app-write checkpoints or exactly-once model billing.

## What the merchant sees

Send an instruction in Studio. The conversation and message are saved immediately;
a compact card shows queued, running, paused, ready, stopped or uncertain progress.
Reloading the conversation restores its saved run. Completed model-step counts
report stored responses, not invented percentages or internal reasoning.

The personal workspace uses this same card after approving a saved task. Its
bounded task list retains approved work while queued, running or stopped; the
read-only `executionStarted` marker reconnects progress after a reload without
sending another approval. Original actor, tenant and current-scope checks still
filter every list result. Planning runs without a finished proposal remain in
their original conversation until ready. A
`queued` approval response is an acknowledgement, not a completed change. It
observes the original run until completion or interruption and exposes the
existing revision-checked continue/cancel actions. A status outage remains an
error with explicit refresh; it never becomes a success or another approval.

An interrupted in-flight provider call is **uncertain**: the provider may have
accepted or charged it. Veyndo does not automatically repeat that call. Continue
explicitly to permit another attempt, or cancel. Completed earlier responses are
reused. Changing account, shop, sandbox or conversation fences late UI responses.

**Pause run** stops a run without losing it. A queued run pauses at once. A running
one first finishes and saves its current step, then pauses before the next one; the
card says so until then. A paused run holds no worker, is not claimed after a restart
and keeps its place in the conversation. **Continue saved run** checks access and
every source again and goes on from the saved steps. It uses no further attempt of
the daily quota, because the pause interrupted no call. The shop-wide agent stop
also cancels paused runs.

```mermaid
flowchart LR
    UI[Studio / HTTP / MCP] --> ADMIT[Current actor, scopes, channel and quota]
    ADMIT --> TASK[(Existing tasks and conversations)]
    TASK --> CLAIM[Bounded Rust worker / fenced lease]
    CLAIM --> READ[Current authorized native reads]
    READ --> MODEL[Central inference]
    MODEL --> CHECKPOINT[(Private completed checkpoints)]
    CHECKPOINT --> CLAIM
    CLAIM --> PROPOSAL[Revision-bound proposal]
    PROPOSAL --> REVIEW[Original native approval]
    REVIEW --> CORE[Commerce operations]
    CLAIM --> UNKNOWN[Interrupted call: explicit continue or cancel]
```

## One native contract

| Operation | HTTP | Behavior |
| --- | --- | --- |
| `merchant.run.create` | `POST /api/agent/runs` | Save an instruction; optional `requestId` deduplicates retries. |
| `merchant.run.status` | `GET /api/agent/runs/{id}` | Safe progress and completed preview, with current original scopes. |
| `merchant.run.explain` | `GET /api/agent/runs/{id}/explanation` | Rationale and source references of each action, plus the [twin simulation](shop-twin.md#simulate-agent-proposals-before-you-approve-them). |
| `merchant.run.pause` | `POST /api/agent/runs/{id}/pause` | Require `approve: true` and current `revision`; `paused` at once when queued, else `pauseRequested: true` until the current step is saved. |
| `merchant.run.cancel` | `POST /api/agent/runs/{id}/cancel` | Require `approve: true` and current `revision`; fence the worker. |
| `merchant.run.resume` | `POST /api/agent/runs/{id}/resume` | Explicitly continue paused, failed or uncertain work using the same credential kind. |
| `merchant.run.develop` | `POST /api/agent/runs/{id}/develop` | Approve the development a run's verdict proposed: `approve: true`, current `revision` and a private `environment` of the shop. Only the person who asked, never an agent key. |

These operations use the common capability registry. Studio submits native chat
with `background: true` to the same queue. Legacy planning calls wait for a bounded
interval and retain synchronous failure responses. A pending run can outlive that
wait; no second planner is introduced.

`requestId` belongs to tenant, original human actor and authenticated agent identity (or personal identity). An identical accepted retry
returns its original task, conversation and message, including at the daily quota.
Changed input with the same ID conflicts. Only new work consumes the shared attempt
quota; explicit continuation of a failed or uncertain run consumes another attempt, that of a paused run does not. This is not token/spend accounting.
Native create/resume admission commits the shared live-shop quota and saved work
in one system transaction after checking the actor and permissions. It never
holds a tenant transaction while waiting for a second database connection, so
one-backend transaction poolers remain supported. Rejected or rolled-back work
does not consume an attempt; admitted provider failures still do.

## One entrance for every need

A merchant states a need in the workspace chat. The planner ends it with one
**verdict**. For a greeting or a request for facts the model has to answer
`question`; such a message carries no verdict.

| Verdict | Means | Next step (`nextStep.kind`) |
| --- | --- | --- |
| `use` | One entry of the shop does it | `review` the proposed change, or `open` its editor |
| `combine` | Several entries do it together | `review` the composed draft; live leads to a private `workspace` first |
| `install` | An app is missing or switched off | `install` or `activate`, through the installation review |
| `reuse` | Another shop of this installation offers it | `reuse` opens the offer; [taking it over](shared-capabilities.md#find-and-take-over) is a decision of its own |
| `build` | Nothing available does it | `develop`: approve the work, see below |
| `refuse` | It ends here | `none`; `refusal` is `notPossible`, `missingRight`, `unsafe`, `unclear` or `outOfScope` |

The model searches the **system index** of the asking person in this order: native
modules, active apps, inactive apps, installable apps, [offers of other
shops](shared-capabilities.md). The server then checks the answer (`components/intelligence/src/domain/verdict.rs`):

- Every named entry must be in that person's index. An app they may not install is
  not listed, only counted as `restricted`; a verdict that names one is refused.
- `build` needs a readable index, names the closest existing entries, needs
  `developer.manage` and is refused for an app that already exists.
- A refused verdict is corrected once like every invalid proposal (below). A second one
  ends the run, unless the proposal carries admitted changes: these wait for a person
  either way, so the contradicting verdict is dropped. Changes without a verdict of
  their own count as `use` or `combine` and are marked `derived`.

`preview.verdict` holds kind, reason, entries and next step; `cost` counts the model
calls and tokens of the run, never money. An answer that could not be used was paid
for and counts too. The explanation of the run lists the entries
as sources. The reason is model text and is shown as such.

**Development inside the run.** Approving `develop` queues the same run again, with
its approval, brief and workspace bound to it. The worker builds one reviewable
version; staging and release stay separate decisions in App Studio. The approval of
proposed changes (`/api/agent/tasks/{id}/apply`) does not cover a build and answers 409. The shop stop, the
daily AI limit, pause, cancel and continue apply as to planning. A stopped run saves
no version. A build whose worker died is uncertain; continuing first looks for a
version that attempt already saved. If the need is met by an entry that appeared since
the plan, the run ends with it and calls no model. While two releases serve at once,
only a worker that can build takes such a run.

**Take a released result back.** `knowledge.autonomy.revert` with `taskId` takes a
version out of the live shop that the run built and a person released. The previous
version returns, or the app is switched off. A version from App Studio declares no
[rollback steps](app-platform.md#signed-packages-versions-and-rollback), so the server
derives them: it renames back what the upgrade renamed and drops the fields it added,
after saving the usual recovery snapshot. The version is kept, with a reason, if it was
never released, was changed since, is already off or holds records the previous one
cannot take over, such as a new model. Result and note are saved together. This needs
`apps.manage`.

**What failed is remembered.** `failed_builds` keeps rejected versions, from runs and
from App Studio: app, status, problem without free text, a digest of the brief and the
cost. With refused, cancelled and failed runs they form the
[experience](cognitive-commerce.md#knowledge-domains-and-projections-of-the-shops-own-records)
of the shop. The next plan of the shop and of its private workspaces reads the latest
twelve as `recentAttempts`. The words of the merchant and the brief are not kept there.
An attempt names an app of the index only to a reader who may see that app.

**Limits.** Whether a model picks the right verdict is a question of its quality; the
server only guarantees that a verdict names what exists for this person. The
[evaluation](agent-evaluation.md) has scenarios for each verdict. A development run holds one of the worker's two lanes
for at most ten minutes. The suite `need_verdicts` proves the five verdicts, a hidden
index, missing rights and the development run over HTTP with recorded model answers.

## Authority and operation

- Store only the credential digest, personal/integration kind and initial scope
  ceiling. Recheck current session/key, membership, shop and private-preview owner
  and expiry on continuation. Broader later grants never widen the saved run.
- Conversations and checkpoints are actor-private. Original evidence scopes apply
  to history reads and new turns. A current personal owner can stop a colleague's
  run without reading its private continuation. Proposal approval retains existing
  collaboration and current domain rights.
- Reauthorize previously read evidence before reuse. Withdrawn/changed sources or
  app context stop continuation before more inference. Model output cannot grant
  its own permissions or expected revisions.
- Revalidate the exact document chunks actually supplied to the model against their
  current tenant, revision, hash, product association, locale and text. This covers
  all four [knowledge domains](cognitive-commerce.md#knowledge-domains-and-projections-of-the-shops-own-records),
  the app index and the experiment results a plan was given. Search/index
  readiness or changed ranking alone does not invalidate frozen evidence. An archived
  source still stops the run; omitted prompt-budget records disclose no source text.
  If withdrawal prevents checkpointing an already called provider, retain explicit
  uncertainty and no executable proposal; never automatically repeat that call.
- Runs use the intelligence tables `tasks` and `conversations` under forced RLS and signed
  SQL policies. Runs are operational, never configuration releases.
- `PROCESS_ROLE=agent-worker` starts a separate Rust worker; `all` includes these
  loops. Two loops per process, one running task per tenant, twenty active, paused or
  uncertain tasks per tenant and bounded requests/checkpoints limit execution. Existing central
  inference admission still applies. Worker-only roles expose no HTTP listener.
- Claim/checkpoint/final writes require the current unexpired lease. No SQL
  transaction stays open during a model call. A dead worker between calls can
  requeue, or pauses if that was requested; a pending call needs explicit review. `intelligence.run.changed` outbox
  progress contains IDs/state, never private context.

The planner supports bounded read-tool rounds and one native proposal. This is
not a general durable executor for arbitrary writes/external effects. Lean proofs
remain separate from SQL, authorization and provider integration. Purpose-separated
keys now have [planning-only identities, explicit model allocations and live-shop stop](agent-authority-controls.md). Historical business replay and general external-effect execution remain tracked work.

## Actual acceptance

`durable_agents` uses real PostgreSQL, HTTP/MCP and two Rust process roles with a
synthetic local provider. It kills the worker during inference, starts another,
checks uncertainty, resumes explicitly and proves only native approval changes
price. The disposable job and killed worker's model lease clocks are advanced to keep the test short; this
is not a measured 240-second recovery SLA.

It also pauses a run between two model calls, restarts the server and the worker and
continues it, and withdraws only an architecture source before a continuation, which
stops the run before another model call.

Cases cover parallel retries, quota-bound retries, HTTP restart, tenant/same-shop
actor isolation, credential/role withdrawal, cancellation, withdrawal of a separately
discovered source and synchronous HTTP/MCP errors. Frontend tests cover late
responses, retained conversations, revision controls and send-success/refresh-failure.
Approved private work also runs through a real one-backend PgBouncer fixture.
Paused native category writes exercise cancellation and lease expiry: completed
effects retain their receipts, cancelled work cannot start step two, and explicit
continuation does not duplicate step one. A killed managed-save worker verifies
the atomic app-write/receipt boundary. The signed-runtime fixture repeats these
paths with separate restricted tenant/system logins.
No real paid provider, mail, payment or private customer data is used by these tests.

## Correcting invalid proposals

The planner supplies the current installed managed-save fields, required flags,
localization, choices and validation constraints separately from sampled app records.
Shop-page nested content/theme guidance stays with the site-builder package and is
shared with external coding-agent handoffs. App contracts contain no settings or secrets.

If native proposal admission returns invalid input (HTTP 400), the same saved run
can request **one** correction under `merchant-repair@1`. It receives the original
instruction, completed authorized reads, rejected candidate and native validation
error. It uses the same provider choice, central budget and checkpoint owner.
Every corrected proposal traverses the complete original native admission again.
Permission failures, revision conflicts and ambiguous provider effects are not
validation retries. A second invalid candidate stops the task; a failed correction
can be explicitly resumed, reusing completed model calls. Nothing is written to
commerce or app records before ordinary personal approval.

Earlier saved prompts and read-response shapes remain unchanged, so an existing
failed task can reach this correction without replaying its completed model calls.
The proposal evidence identifies the repair prompt, original provider/model/usage
and validation error. This is bounded correction, not unrestricted autonomous execution.

## Reading saved-work progress

Approval can return queued work before any changes complete. Studio reports that
the work was accepted and shows the persisted step progress; only a confirmed
applied result reports completed changes. Native operation failures are shown as
execution interruptions, separately from model failures. Explicit continuation
uses the existing saved work and retains confirmed completed steps. A late
approval response cannot update the conversation or notice in another shop.

Translation draft navigation stays inside the current Studio session and private
environment. It does not reload the page into the live shop.

## Review work prepared by a Flow

The direct Flow history uses the same native task progress and explicit continuation
as the personal workspace. A completed Flow proposal is distinct from completed
approved work: queued/running work stays visible, and only its native completion
receipt marks the operation finished. Reloading the history retains that state
without another approval. Current `automation.manage` controls approval, continuation
and cancellation; the task owner still rechecks original identity and domain rights.
Translation results open their existing editor in the selected environment. Older
immediate proposals remain reviewable without requiring a durable run endpoint.


The personal workspace loads tasks and sends approvals in the selected environment.
Its saved layout belongs to the parent shop, so changing the sandbox keeps your
arrangement while changing the actual work under review. A late response from a
previously selected environment is discarded.

The **AI proposal** action, both directly and inside a graphical pipeline, saves
its result as a ready task in the same merchant work area. Open the task, inspect
the proposed changes and approve them using your personal session. In a private
environment, approved native steps use the existing durable executor, revision
checks and replay receipts. Preparation alone never changes shop data.

The Flow retains its current owner's identity and initial permission ceiling.
Membership, private workspace access and the live shop's emergency stop are checked
before inference and again before storing its result. The task contains no invented
personal session or execution credential; approval binds the real current session.
The stop also applies to scheduled proposals in the shop's private environments.
The task records its originating Flow job. Saving the result locks that job in the
same transaction and requires an unexpired running lease. A delayed model response
cannot create a ready task after expiry or after another worker marks the job
uncertain; recovery does not silently repeat the inference.

The registered `durable_agents` test follows an actual product update through the
outbox and Flow worker, opens its task, approves it and confirms one private category
write, replay protection and unchanged live data. It also covers the graphical
pipeline, a stop before/during inference, permission withdrawal during inference,
and expired direct/pipeline jobs with and without a second recovery worker.
These are local HTTP/PostgreSQL tests with a synthetic model, not public acceptance.
Separately, [public browser acceptance on 21 October](evidence/flow-native-work-2026-10-21.md)
uses the configured OpenAI provider and original saved proposal on `09b1aa35`:
one explicitly approved private category write, revision one, completed progress
retained after reload and unchanged parent live categories.
Flow inference still follows its existing job/uncertainty handling; this connection
does not add durable model checkpoints to legacy Flow calls or turn arbitrary
accepted work into a parameterized automation automatically.

## Reuse a completed native plan

The direct `work_proposal` Flow action accepts a bounded `workTemplate` containing
`taskId`, `bindings` (`step`, JSON `pointer`, `source`) and `dailyLimit`. It uses the
existing automation save/revision owner, outbox job and native ready-task persistence.
Source lookup requires an applied, completed native work task in the same private
workspace, its original actor and current coverage of its original run scopes. The
Flow configuration contains no copy of source arguments; the editor reads those
through the existing protected `merchant.run.status` contract.

Sources are explicit scalar event fields (`productId`, `revision`, `orderId`,
`documentId`) or stable `run.key:<identifier>` values scoped to the original Flow job.
There is no text interpolation, model-produced SQL or new executor. The existing
work binder revalidates native schemas, app packages, rights and expected revisions
before the new proposal becomes ready. Explicit personal approval binds the actual
session before any write, and the original worker retains its checkpoint/replay fences.

Saving, restoring or publishing a template goes through the same Flow validator.
Tasks are not cloned or published; a missing/different-workspace source is rejected.
The current template action is direct/private, not a generic live scheduler or a
new graphical pipeline node. Preparation uses zero model calls. Translation steps,
once approved, retain their normal provider and usage path. The shared live-shop
lock serializes the 1–100 daily Flow limit and 100-per-workspace UTC limit. All
asynchronous SQL/authorization code remains outside the extracted formal proof.

The actual HTTP/PostgreSQL suite `durable_agents` exercises completed work → template
save → native product event → review → approval → private write, current-source-right
withdrawal, wrong/missing event mappings, foreign workspace denial, emergency stop,
zero new inference and two workers competing for the last daily proposal slot.
[Merchant steps](personal-workspace-and-shop-design.md#repeat-completed-work-as-a-flow).
